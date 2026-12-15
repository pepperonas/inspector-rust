//! Export of generated music: WAV (48 kHz, 24-bit, stereo), M4A (AAC 256
//! kbit/s) or MP3 (320 kbit/s) into `~/Downloads`, normalised to −14 LUFS
//! with the true peak at or below −1 dBTP, optionally a seamless loop on bar
//! boundaries (WAV only), always with a licence receipt next to it.
//!
//! **Never overwriting:** the stem is chosen with `transcribe_out::free_stem`
//! over every file the export writes (audio, `.license.json`, the optional
//! report), each file is written in a private scratch folder first and moved
//! with `transcribe_out::move_new`, which refuses an existing target.
//!
//! **Fail closed:** a variant made from a template ("like"/"meta") is
//! exportable only with a similarity result that says `clear`. No result (the
//! check failed or has not run), `too_close` and `unverified` (the check
//! cannot vouch for it — see `similarity::CALIBRATED`) all refuse. Only text
//! mode — where the spec accepts the residual risk and says so in the panel
//! and the receipt — needs no check. An unknown mode counts as a file mode.
//! [`export_variant`] calls the gate as its first statement (pinned).

use super::library::{Beats, LibraryRow};
use super::loops;
use super::loudness::{self, Normalised};
use super::receipt::{self, LoopRef, Receipt};
use super::similarity::{Similarity, Verdict};
use super::wav_io::{self, Pcm};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub fn export_allowed(mode: &str, similarity: Option<&Similarity>) -> Result<(), &'static str> {
    if mode == "text" {
        return Ok(());
    }
    match similarity.map(|s| s.verdict) {
        Some(Verdict::Clear) => Ok(()),
        Some(Verdict::TooClose) => Err("music.too_close"),
        Some(Verdict::Unverified) | None => Err("music.not_checked"),
    }
}

/// The gate for a stored variant.
fn gate(row: &LibraryRow) -> Result<(), String> {
    export_allowed(&row.mode, row.similarity.as_ref()).map_err(str::to_string)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    Wav,
    M4a,
    Mp3,
}

impl Format {
    pub fn ext(self) -> &'static str {
        match self {
            Format::Wav => "wav",
            Format::M4a => "m4a",
            Format::Mp3 => "mp3",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Report {
    #[default]
    None,
    Html,
    Pdf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct LoopReq {
    pub bars: u32,
    pub start_bar: usize,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct ExportRequest {
    pub job_id: String,
    pub variant: u8,
    pub format: Format,
    #[serde(default, rename = "loop")]
    pub loop_: Option<LoopReq>,
    #[serde(default)]
    pub report: Report,
    /// Limiter on: full gain to −14 LUFS, peaks held at −1 dBTP (at most
    /// `loudness::MAX_LIMIT_DB`). Off: one gain, lowered by the peak.
    #[serde(default = "limiter_default")]
    pub limiter: bool,
}

fn limiter_default() -> bool {
    true
}

/// The bar grid the loop section offers for one variant.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LoopGrid {
    pub bpm: f64,
    /// Bar starts in seconds.
    pub bars_s: Vec<f32>,
    pub duration_s: f64,
    pub xfade_ms: u32,
    /// For every loop length in `loops::LOOP_BARS`: how many start bars fit.
    pub starts: Vec<(u32, usize)>,
}

/// The grid from a variant's beats; `job_bpm` is the tempo the job asked for.
pub fn grid_of(b: &Beats, job_bpm: Option<u16>, duration_s: f64, rate: u32) -> Result<LoopGrid, &'static str> {
    let bpm = loops::loop_bpm(job_bpm, b.bpm).ok_or("music.no_beats")?;
    let bars_s = loops::bar_grid(&b.beats_s, b.downbeat_phase);
    if bars_s.len() < 2 {
        return Err("music.no_beats");
    }
    let frames = (duration_s * rate as f64).floor() as usize;
    let xf = xfade_frames(rate);
    let starts = loops::LOOP_BARS
        .iter()
        .map(|&bars| (bars, (0..bars_s.len()).filter(|&i| loops::plan(&bars_s, i, bars, bpm, rate, frames, xf).is_ok()).count()))
        .collect();
    Ok(LoopGrid { bpm, bars_s, duration_s, xfade_ms: loops::XFADE_MS, starts })
}

fn xfade_frames(rate: u32) -> usize {
    (rate as u64 * loops::XFADE_MS as u64 / 1000) as usize
}

/// `deep house, warm` → `deep-house-warm` (ASCII, ≤ 40 chars, never empty).
pub fn slug(caption: &str) -> String {
    let mut out = String::new();
    let mut dash = true;
    for c in caption.chars() {
        if out.len() >= 40 {
            break;
        }
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
            dash = false;
        } else if !dash {
            out.push('-');
            dash = true;
        }
    }
    let s = out.trim_matches('-').to_string();
    if s.is_empty() { "music".into() } else { s }
}

/// `<slug>-<seed>`, with `-loop<bars>` for a loop.
pub fn stem_for(row: &LibraryRow, lp: Option<LoopReq>) -> String {
    let base = format!("{}-{}", slug(&row.caption), row.seed);
    match lp {
        Some(l) => format!("{base}-loop{}", l.bars),
        None => base,
    }
}

/// Every extension the export writes (all of them must be free).
pub fn extensions(format: Format, report: Report) -> Vec<&'static str> {
    let mut v = vec![format.ext(), "license.json"];
    match report {
        Report::Html => v.push("license.html"),
        Report::Pdf => v.push("license.pdf"),
        Report::None => {}
    }
    v
}

/// Does `ffmpeg -encoders` list `name`?
pub fn has_encoder(listing: &str, name: &str) -> bool {
    listing.lines().any(|l| l.split_whitespace().nth(1) == Some(name))
}

/// The ffmpeg argv for an encoded copy of the normalised WAV.
pub fn ffmpeg_args(format: Format, input: &Path, output: &Path) -> Vec<std::ffi::OsString> {
    let (codec, rate) = match format {
        Format::Mp3 => ("libmp3lame", "320k"),
        _ => ("aac", "256k"),
    };
    let mut v: Vec<std::ffi::OsString> = ["-hide_banner", "-nostdin", "-loglevel", "error", "-i"].iter().map(Into::into).collect();
    v.push(input.into());
    for a in ["-map_metadata", "-1", "-c:a", codec, "-b:a", rate] {
        v.push(a.into());
    }
    if format == Format::M4a {
        v.push("-movflags".into());
        v.push("+faststart".into());
    }
    v.push(output.into());
    v
}

/// What the export machine has.
#[derive(Debug, Clone, Default)]
pub struct Tools {
    pub ffmpeg: Option<PathBuf>,
    pub mp3: bool,
}

/// What was written.
#[derive(Debug, Clone)]
pub struct Written {
    pub audio: PathBuf,
    pub receipt_path: PathBuf,
    pub receipt: Receipt,
    /// Where the report goes (not yet written: it needs the main thread for
    /// a PDF) and its HTML.
    pub report: Option<(PathBuf, String)>,
}

fn sha256_bytes(b: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    format!("{:x}", Sha256::digest(b))
}

/// Exports one variant: `wav` is its library file, `scratch` a private
/// folder removed afterwards, `out_dir` the destination.
#[allow(clippy::too_many_arguments)]
pub fn export_variant(
    row: &LibraryRow,
    wav: &Path,
    req: &ExportRequest,
    grid: Option<&LoopGrid>,
    out_dir: &Path,
    scratch: &Path,
    tools: &Tools,
    now: chrono::DateTime<chrono::FixedOffset>,
) -> Result<Written, String> {
    gate(row)?;
    if req.loop_.is_some() && req.format != Format::Wav {
        return Err("music.loop_wav_only".into());
    }
    let ffmpeg = match req.format {
        Format::Wav => None,
        _ => Some(tools.ffmpeg.clone().ok_or("music.no_ffmpeg")?),
    };
    if req.format == Format::Mp3 && !tools.mp3 {
        return Err("music.no_lame".into());
    }
    let src = wav_io::read(wav).map_err(str::to_string)?;
    let (mut pcm, loop_ref) = match req.loop_ {
        None => (src, None),
        Some(lp) => {
            let g = grid.ok_or("music.no_beats")?;
            let xf = xfade_frames(src.rate);
            let (s, e) =
                loops::plan(&g.bars_s, lp.start_bar, lp.bars, g.bpm, src.rate, src.frames(), xf).map_err(str::to_string)?;
            let samples = loops::cut_loop(&src.samples, src.channels, s, e, xf).map_err(str::to_string)?;
            let start_s = s as f64 / src.rate as f64;
            (
                Pcm { rate: src.rate, channels: src.channels, samples },
                Some(LoopRef { bars: lp.bars, start_s: (start_s * 1000.0).round() / 1000.0, crossfade_ms: loops::XFADE_MS }),
            )
        }
    };
    let norm: Normalised = if req.limiter {
        // A loop is limited around its seam so the gain matches at the wrap.
        loudness::normalise_limited(&mut pcm.samples, pcm.channels, pcm.rate, loop_ref.is_some())
    } else {
        loudness::normalise(&mut pcm.samples, pcm.channels, pcm.rate)
    };
    let stem = crate::transcribe_out::free_stem(out_dir, &stem_for(row, req.loop_), &extensions(req.format, req.report), &[])
        .ok_or("music.export_failed")?;
    let ext = req.format.ext();
    let tmp_wav = scratch.join("out.wav");
    wav_io::write_24(&tmp_wav, &pcm).map_err(str::to_string)?;
    let tmp_audio = match ffmpeg {
        None => tmp_wav.clone(),
        Some(ff) => {
            let out = scratch.join(format!("out.{ext}"));
            let ok = std::process::Command::new(ff)
                .args(ffmpeg_args(req.format, &tmp_wav, &out))
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .status()
                .map(|s| s.success())
                .unwrap_or(false);
            if !ok || !out.is_file() {
                return Err("music.encode_failed".into());
            }
            out
        }
    };
    let bytes = std::fs::read(&tmp_audio).map_err(|_| "music.export_failed".to_string())?;
    let file = format!("{stem}.{ext}");
    let rc = receipt::build(&receipt::Input {
        file: &file,
        sha256: &sha256_bytes(&bytes),
        created: now,
        mode: &row.mode,
        prompt: &row.caption,
        bpm: row.bpm,
        key: row.key.as_deref(),
        duration_s: pcm.duration_s(),
        seed: row.seed,
        steps: row.steps,
        template_name: row.template_name.as_deref(),
        template_sha256: row.template_sha256.as_deref(),
        similarity: row.similarity.as_ref(),
        loudness: norm,
        loop_: loop_ref,
    });
    let tmp_receipt = scratch.join("out.license.json");
    let json = serde_json::to_string_pretty(&rc).map_err(|_| "music.export_failed".to_string())?;
    std::fs::write(&tmp_receipt, json + "\n").map_err(|_| "music.export_failed".to_string())?;
    let audio = out_dir.join(&file);
    let receipt_path = out_dir.join(format!("{stem}.license.json"));
    crate::transcribe_out::move_new(&tmp_audio, &audio).map_err(|_| "music.export_failed".to_string())?;
    if crate::transcribe_out::move_new(&tmp_receipt, &receipt_path).is_err() {
        // Never leave audio without its receipt.
        let _ = std::fs::remove_file(&audio);
        return Err("music.export_failed".into());
    }
    let report = match req.report {
        Report::None => None,
        Report::Html => Some((out_dir.join(format!("{stem}.license.html")), receipt::html(&rc))),
        Report::Pdf => Some((out_dir.join(format!("{stem}.license.pdf")), receipt::html(&rc))),
    };
    Ok(Written { audio, receipt_path, receipt: rc, report })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sim(verdict: Verdict, score: f32) -> Similarity {
        Similarity { score, threshold: 1.0, melody: 0.1, harmony: 0.2, window_beat: 0, verdict, calibrated: true }
    }

    #[test]
    fn text_mode_needs_no_check() {
        assert_eq!(export_allowed("text", None), Ok(()));
    }

    #[test]
    fn a_file_mode_without_a_result_is_refused() {
        for mode in ["like", "meta", "something-new", ""] {
            assert_eq!(export_allowed(mode, None), Err("music.not_checked"), "{mode}");
        }
    }

    #[test]
    fn the_verdict_decides_not_the_score() {
        assert_eq!(export_allowed("like", Some(&sim(Verdict::TooClose, 0.2))), Err("music.too_close"));
        assert_eq!(export_allowed("meta", Some(&sim(Verdict::Unverified, 0.1))), Err("music.not_checked"));
        assert_eq!(export_allowed("like", Some(&sim(Verdict::Clear, 0.4))), Ok(()));
    }

    /// The export's first statement is the gate, and the gate is
    /// `export_allowed` — no other path writes a file.
    #[test]
    fn the_export_starts_with_the_gate() {
        let src = include_str!("export.rs");
        let start = src.find("pub fn export_variant(").unwrap();
        let body = &src[start + src[start..].find(") -> Result<Written, String> {").unwrap()..];
        let first = body.lines().nth(1).unwrap().trim();
        assert_eq!(first, "gate(row)?;");
        let g = src.find("fn gate(row: &LibraryRow)").unwrap();
        let gbody = &src[g..g + src[g..].find("\n}\n").unwrap()];
        assert!(gbody.contains("export_allowed(&row.mode, row.similarity.as_ref())"), "{gbody}");
        // The IPC goes through export_variant only.
        let ipc = include_str!("ipc.rs");
        assert!(ipc.contains("export::export_variant("));
        assert!(!ipc.contains("wav_io::write_24"), "the IPC must not write audio itself");
    }

    fn row(mode: &str, similarity: Option<Similarity>) -> LibraryRow {
        LibraryRow {
            id: 1,
            job_id: "m1".into(),
            created_ms: 1,
            mode: mode.into(),
            caption: "Deep house, warm & airy!".into(),
            bpm: Some(120),
            key: Some("a_minor".into()),
            duration_s: 12.0,
            seed: 4711,
            steps: 8,
            variant: 0,
            file: "v0.wav".into(),
            gen_ms: 1,
            starred: false,
            path: None,
            template_name: (mode != "text").then(|| "ref.wav".into()),
            template_sha256: (mode != "text").then(|| "ab".into()),
            similarity,
        }
    }

    struct Tmp(PathBuf);
    impl Tmp {
        fn new(tag: &str) -> Tmp {
            let p = std::env::temp_dir().join(format!("ir-music-export-{tag}-{}-{}", std::process::id(), rand::random::<u32>()));
            std::fs::create_dir_all(&p).unwrap();
            Tmp(p)
        }
    }
    impl Drop for Tmp {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// 12 s of a 120-BPM pulse (a decaying tone every beat) as a 24-bit WAV.
    fn source(dir: &Path) -> PathBuf {
        let rate = 48_000u32;
        let mut s = Vec::new();
        for i in 0..rate as usize * 12 {
            let t = i as f64 / rate as f64;
            let beat = (t * 2.0).fract() / 2.0;
            let v = (0.3 * (2.0 * std::f64::consts::PI * 220.0 * t).sin() * (-beat * 6.0).exp()
                + 0.05 * (2.0 * std::f64::consts::PI * 330.0 * t).sin()) as f32;
            s.push(v);
            s.push(v);
        }
        let p = dir.join("v0.wav");
        wav_io::write_24(&p, &Pcm { rate, channels: 2, samples: s }).unwrap();
        p
    }

    fn grid() -> LoopGrid {
        let beats = Beats { bpm: 119.4, beats_s: (0..24).map(|i| i as f32 * 0.5).collect(), downbeat_phase: 0 };
        grid_of(&beats, Some(120), 12.0, 48_000).unwrap()
    }

    fn now() -> chrono::DateTime<chrono::FixedOffset> {
        chrono::DateTime::parse_from_rfc3339("2026-12-11T14:03:22+01:00").unwrap()
    }

    fn req(format: Format, lp: Option<LoopReq>) -> ExportRequest {
        ExportRequest { job_id: "m1".into(), variant: 0, format, loop_: lp, report: Report::None, limiter: true }
    }

    #[test]
    fn a_wav_export_is_normalised_and_gets_its_receipt() {
        let lib = Tmp::new("lib");
        let out = Tmp::new("out");
        let scratch = Tmp::new("scratch");
        let src = source(&lib.0);
        let w = export_variant(&row("text", None), &src, &req(Format::Wav, None), None, &out.0, &scratch.0, &Tools::default(), now())
            .unwrap();
        assert_eq!(w.audio.file_name().unwrap(), "deep-house-warm-airy-4711.wav");
        assert_eq!(w.receipt_path.file_name().unwrap(), "deep-house-warm-airy-4711.license.json");
        let pcm = wav_io::read(&w.audio).unwrap();
        assert_eq!((pcm.rate, pcm.channels, pcm.frames()), (48_000, 2, 48_000 * 12));
        let l = loudness::integrated(&pcm.samples, 2, 48_000).unwrap();
        let tp = loudness::true_peak_dbtp(&pcm.samples, 2);
        // −14 LUFS unless the ceiling bound; then the peak sits at −1 dBTP.
        assert!((l + 14.0).abs() < 0.3 || (tp + 1.0).abs() < 0.2, "{l} LUFS, {tp} dBTP");
        assert!(tp <= -0.9, "{tp}");
        let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&w.receipt_path).unwrap()).unwrap();
        assert_eq!(v["file"], "deep-house-warm-airy-4711.wav");
        assert_eq!(v["sha256"].as_str().unwrap(), sha256_bytes(&std::fs::read(&w.audio).unwrap()));
        assert_eq!(v["loop"], serde_json::Value::Null);
    }

    #[test]
    fn exports_never_overwrite() {
        let lib = Tmp::new("lib");
        let out = Tmp::new("out");
        let scratch = Tmp::new("scratch");
        let src = source(&lib.0);
        std::fs::write(out.0.join("deep-house-warm-airy-4711.wav"), b"mine").unwrap();
        std::fs::write(out.0.join("deep-house-warm-airy-4711.license.json"), b"mine too").unwrap();
        // Only the receipt name is taken for "… 2": both must be free.
        std::fs::write(out.0.join("deep-house-warm-airy-4711 2.license.json"), b"also mine").unwrap();
        let w = export_variant(&row("text", None), &src, &req(Format::Wav, None), None, &out.0, &scratch.0, &Tools::default(), now())
            .unwrap();
        assert_eq!(w.audio.file_name().unwrap(), "deep-house-warm-airy-4711 3.wav");
        assert_eq!(std::fs::read(out.0.join("deep-house-warm-airy-4711.wav")).unwrap(), b"mine");
        assert_eq!(std::fs::read(out.0.join("deep-house-warm-airy-4711.license.json")).unwrap(), b"mine too");
        assert_eq!(std::fs::read(out.0.join("deep-house-warm-airy-4711 2.license.json")).unwrap(), b"also mine");
    }

    #[test]
    fn a_file_mode_variant_writes_nothing() {
        let lib = Tmp::new("lib");
        let out = Tmp::new("out");
        let scratch = Tmp::new("scratch");
        let src = source(&lib.0);
        for (s, err) in [
            (None, "music.not_checked"),
            (Some(sim(Verdict::Unverified, 0.3)), "music.not_checked"),
            (Some(sim(Verdict::TooClose, 1.4)), "music.too_close"),
        ] {
            let r = export_variant(&row("like", s), &src, &req(Format::Wav, None), None, &out.0, &scratch.0, &Tools::default(), now());
            assert_eq!(r.unwrap_err(), err);
        }
        assert_eq!(std::fs::read_dir(&out.0).unwrap().count(), 0);
    }

    #[test]
    fn a_loop_is_bar_exact_seamless_and_wav_only() {
        let lib = Tmp::new("lib");
        let out = Tmp::new("out");
        let scratch = Tmp::new("scratch");
        let src = source(&lib.0);
        let g = grid();
        assert_eq!(g.bpm, 120.0);
        let lp = Some(LoopReq { bars: 4, start_bar: 1 });
        let w = export_variant(&row("text", None), &src, &req(Format::Wav, lp), Some(&g), &out.0, &scratch.0, &Tools::default(), now())
            .unwrap();
        assert_eq!(w.audio.file_name().unwrap(), "deep-house-warm-airy-4711-loop4.wav");
        let pcm = wav_io::read(&w.audio).unwrap();
        assert_eq!(pcm.frames(), loops::loop_len(4, 120.0, 48_000));
        let orig = wav_io::read(&src).unwrap();
        let (s, e) = (96_000, 96_000 + pcm.frames());
        let ratio = loops::seam_vs_original(&pcm.samples, &orig.samples, 2, 48_000, s, e);
        assert!(ratio <= 1.5, "seam {ratio}");
        assert_eq!(w.receipt.loop_.as_ref().unwrap().start_s, 2.0);
        let r = export_variant(&row("text", None), &src, &req(Format::M4a, lp), Some(&g), &out.0, &scratch.0, &Tools::default(), now());
        assert_eq!(r.unwrap_err(), "music.loop_wav_only");
        // 4 bars at 120 BPM = 8 s; starts at 0 and 2 s leave 30 ms after it.
        assert_eq!(g.starts.iter().find(|(b, _)| *b == 4).unwrap().1, 2);
        assert_eq!(g.starts.iter().find(|(b, _)| *b == 8).unwrap().1, 0);
    }

    #[test]
    fn encoded_formats_need_their_tools() {
        let lib = Tmp::new("lib");
        let out = Tmp::new("out");
        let scratch = Tmp::new("scratch");
        let src = source(&lib.0);
        let none = Tools::default();
        let r = export_variant(&row("text", None), &src, &req(Format::M4a, None), None, &out.0, &scratch.0, &none, now());
        assert_eq!(r.unwrap_err(), "music.no_ffmpeg");
        let no_lame = Tools { ffmpeg: Some("/usr/bin/true".into()), mp3: false };
        let r = export_variant(&row("text", None), &src, &req(Format::Mp3, None), None, &out.0, &scratch.0, &no_lame, now());
        assert_eq!(r.unwrap_err(), "music.no_lame");
    }

    #[test]
    fn small_helpers() {
        assert_eq!(slug("  ¡¡¡ "), "music");
        assert_eq!(slug("Lo-Fi  Hip Hop"), "lo-fi-hip-hop");
        assert!(slug(&"a".repeat(90)).len() <= 40);
        assert_eq!(extensions(Format::M4a, Report::Pdf), ["m4a", "license.json", "license.pdf"]);
        let list = " A....D aac                  AAC (Advanced Audio Coding)\n A....D libmp3lame           libmp3lame MP3\n";
        assert!(has_encoder(list, "libmp3lame"));
        assert!(!has_encoder(" A..... aac_at  aac (AudioToolbox)\n", "libmp3lame"));
        let a = ffmpeg_args(Format::Mp3, Path::new("/s/in.wav"), Path::new("/s/out.mp3"));
        let a: Vec<String> = a.iter().map(|s| s.to_string_lossy().into_owned()).collect();
        assert!(a.windows(2).any(|w| w == ["-c:a", "libmp3lame"]) && a.windows(2).any(|w| w == ["-b:a", "320k"]));
        let m: Vec<String> =
            ffmpeg_args(Format::M4a, Path::new("i"), Path::new("o")).iter().map(|s| s.to_string_lossy().into_owned()).collect();
        assert!(m.windows(2).any(|w| w == ["-c:a", "aac"]) && m.windows(2).any(|w| w == ["-b:a", "256k"]));
    }

    #[test]
    fn a_grid_needs_beats() {
        let b = Beats { bpm: 120.0, beats_s: vec![0.0, 0.5, 1.0], downbeat_phase: 0 };
        assert_eq!(grid_of(&b, None, 10.0, 48_000), Err("music.no_beats"));
        let b = Beats { bpm: f32::NAN, beats_s: (0..20).map(|i| i as f32 * 0.5).collect(), downbeat_phase: 0 };
        assert_eq!(grid_of(&b, None, 10.0, 48_000), Err("music.no_beats"));
    }

    // -----------------------------------------------------------------
    // Live (ignored): a real generated WAV through every export path.
    // Source: the newest library WAV, else `IR_MUSIC_EXPORT_SOURCE`, else
    // the spike's deep-house render. Output: `IR_MUSIC_EXPORT_DIR` (never
    // Downloads). Beats: the analyze helper when an environment exists
    // (`IR_MUSIC_TEST_ROOT` or the app's), else a 122-BPM grid.
    // -----------------------------------------------------------------

    #[test]
    #[ignore]
    fn music_live_export() {
        let out = PathBuf::from(std::env::var("IR_MUSIC_EXPORT_DIR").expect("IR_MUSIC_EXPORT_DIR"));
        std::fs::create_dir_all(&out).unwrap();
        let src = std::env::var("IR_MUSIC_EXPORT_SOURCE").map(PathBuf::from).unwrap_or_else(|_| {
            dirs::data_dir().unwrap().join("InspectorRust/music-spike/out/mps-bf16-deephouse-s1.wav")
        });
        assert!(src.is_file(), "no source WAV at {}", src.display());
        // Work on a copy: the source is never touched.
        let work = Tmp::new("live");
        let wav = work.0.join("v0.wav");
        let pcm = wav_io::read(&src).unwrap();
        wav_io::write_24(&wav, &pcm).unwrap();
        let mut r = row("text", None);
        r.caption = "deep house, 122 BPM, warm analog bass".into();
        r.bpm = Some(122);
        r.key = None;
        r.seed = 1;
        let mut layout = super::super::setup::Layout::current().unwrap();
        if let Ok(root) = std::env::var("IR_MUSIC_TEST_ROOT") {
            layout.root = PathBuf::from(root);
        }
        let beats = if layout.python().is_file() {
            let ctl = super::super::setup::Control::new();
            let t = std::time::Instant::now();
            let a = super::super::template::analyze_file(&layout, &wav, false, Some(122.0), &ctl).unwrap();
            println!("analysis {:.1} s: {:.1} BPM, {} beats, bar phase {}", t.elapsed().as_secs_f32(), a.bpm, a.beats_s.len(), a.downbeat_phase);
            Beats { bpm: a.bpm, beats_s: a.beats_s, downbeat_phase: a.downbeat_phase }
        } else {
            println!("no environment — fixed 122-BPM grid");
            Beats { bpm: 122.0, beats_s: (0..300).map(|i| i as f32 * 60.0 / 122.0).collect(), downbeat_phase: 0 }
        };
        let g = grid_of(&beats, r.bpm, pcm.duration_s(), pcm.rate).unwrap();
        println!("grid: {:.2} BPM, {} bars, starts {:?}", g.bpm, g.bars_s.len(), g.starts);
        let ff = crate::ffmpeg_util::ffmpeg_path();
        let mp3 = ff.as_ref().is_some_and(|f| {
            std::process::Command::new(f)
                .args(["-hide_banner", "-encoders"])
                .output()
                .map(|o| has_encoder(&String::from_utf8_lossy(&o.stdout), "libmp3lame"))
                .unwrap_or(false)
        });
        let tools = Tools { ffmpeg: ff, mp3 };
        let now = chrono::Local::now().fixed_offset();
        for (format, lp) in [
            (Format::Wav, None),
            (Format::M4a, None),
            (Format::Mp3, None),
            (Format::Wav, Some(LoopReq { bars: 8, start_bar: 4 })),
        ] {
            if format == Format::Mp3 && !tools.mp3 {
                println!("mp3 skipped: no libmp3lame");
                continue;
            }
            let scratch = Tmp::new("live-scratch");
            let mut rq = req(format, lp);
            rq.report = Report::Html;
            let t = std::time::Instant::now();
            let w = export_variant(&r, &wav, &rq, Some(&g), &out, &scratch.0, &tools, now).unwrap();
            if let Some((p, html)) = &w.report {
                std::fs::write(p, html).unwrap();
            }
            let ms = t.elapsed().as_millis();
            println!("{} ({ms} ms) → {}", w.audio.display(), w.receipt_path.display());
            if format == Format::Wav {
                let back = wav_io::read(&w.audio).unwrap();
                let l = loudness::integrated(&back.samples, back.channels, back.rate).unwrap();
                let tp = loudness::true_peak_dbtp(&back.samples, back.channels);
                println!("  {l:.2} LUFS, {tp:.2} dBTP, {:.2} s", back.duration_s());
                assert!((l + 14.0).abs() <= 0.5 || (tp + 1.0).abs() < 0.2, "{l} LUFS / {tp} dBTP");
                if lp.is_some() {
                    let s = (g.bars_s[4] as f64 * back.rate as f64).round() as usize;
                    let len = back.frames();
                    let ratio = loops::seam_vs_original(&back.samples, &pcm.samples, 2, back.rate, s, s + len);
                    let naive = loops::seam_vs_original(&pcm.samples[s * 2..(s + len) * 2], &pcm.samples, 2, pcm.rate, s, s + len);
                    let median = loops::seam_click_ratio(&back.samples, back.channels, back.rate);
                    println!("  seam vs original {ratio:.2} (naive cut {naive:.2}); vs median window {median:.2}");
                    assert!(ratio <= 1.5, "{ratio}");
                    assert_eq!(len, loops::loop_len(8, g.bpm, back.rate));
                }
            }
        }
    }
}
