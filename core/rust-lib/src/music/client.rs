//! Starting the `ir_music` helper: one process per job.
//!
//! [`spawn_generate`] is the **only** way to start a generation process and
//! takes nothing but the job (text, numbers, seeds), the folder it writes into
//! and the environment layout — no template path can reach it (spec, "Die
//! Vorlage geht nie in die Erzeugung"). Each helper runs in its own process
//! group (cancel = SIGTERM to the group, SIGKILL 2 s later, via
//! `setup::Control::stop_child`); stderr goes to `music/logs/helper-<date>.log`
//! (torch is loud, the app log stays clean); the newest 7 logs are kept.

use super::setup::{Control, Layout};
use music_protocol::{Command as HelperCommand, Event, GenerateJob};
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{channel, Receiver};

/// How many helper logs stay.
pub const KEEP_LOGS: usize = 7;

/// A running helper: its events and the child.
pub struct Running {
    pub child: Child,
    pub events: Receiver<Event>,
}

fn helper_log(l: &Layout) -> Stdio {
    let dir = l.root.join("logs");
    let _ = std::fs::create_dir_all(&dir);
    prune_logs(&dir);
    let name = format!("helper-{}.log", chrono::Local::now().format("%Y-%m-%d"));
    std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join(name))
        .map(Stdio::from)
        .unwrap_or_else(|_| Stdio::null())
}

/// Removes all but the newest `KEEP_LOGS` helper logs.
fn prune_logs(dir: &Path) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut logs: Vec<String> = rd
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.starts_with("helper-") && n.ends_with(".log"))
        .collect();
    for old in logs_to_delete(&mut logs, KEEP_LOGS) {
        let _ = std::fs::remove_file(dir.join(old));
    }
}

/// Dated names sort by date; everything but the newest `keep` goes.
pub fn logs_to_delete(names: &mut [String], keep: usize) -> Vec<String> {
    names.sort();
    let n = names.len();
    names[..n.saturating_sub(keep)].to_vec()
}

/// Starts `python -I -m ir_music --mode generate` in `dir`, sends the job and
/// returns the event stream. The stream always ends with `Done` or `Error`
/// (a synthetic `music.helper_died` when stdout closes without one).
pub fn spawn_generate(l: &Layout, job: &GenerateJob, dir: &Path, ctl: &Control) -> Result<Running, String> {
    let line = music_protocol::encode(&HelperCommand::Generate(job.clone()));
    start(l, Mode::Generate, dir, &line, ctl)
}

/// Starts `python -I -m ir_music --mode analyze` in the private folder `dir`
/// and asks it to measure `file` (a template, or a variant for the
/// similarity check). **The only place a template path is handed to a
/// helper** — and an analyze process never loads the model and a generate
/// process refuses `Analyze` (pinned by `template_paths_reach_only_the_analyzer`).
pub fn spawn_analyze(
    l: &Layout,
    file: &Path,
    want_features: bool,
    tempo_hint: Option<f32>,
    dir: &Path,
    ctl: &Control,
) -> Result<Running, String> {
    let cmd = HelperCommand::Analyze { path: file.to_path_buf(), want_features, tempo_hint };
    start(l, Mode::Analyze, dir, &music_protocol::encode(&cmd), ctl)
}

/// The two helper modes the app starts per job.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Mode {
    Generate,
    Analyze,
}

/// Starts the helper in `mode` with `dir` as its working directory, writes the
/// one command line and pumps its events. The command travels on stdin only —
/// never as an argument or in the environment.
fn start(l: &Layout, mode: Mode, dir: &Path, line: &str, ctl: &Control) -> Result<Running, String> {
    if !l.python().is_file() {
        return Err("music.not_set_up".into());
    }
    let mut cmd = Command::new(l.python());
    cmd.args(["-I", "-m", "ir_music", "--mode", if mode == Mode::Generate { "generate" } else { "analyze" }])
        .current_dir(dir)
        .env("HF_HUB_OFFLINE", "1")
        .env("TRANSFORMERS_OFFLINE", "1")
        .env("NUMBA_CACHE_DIR", l.root.join("cache").join("numba"))
        .env("IR_MUSIC_CACHE_DIR", l.root.join("cache"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(helper_log(l));
    if mode == Mode::Generate {
        cmd.env("ACESTEP_CHECKPOINTS_DIR", &l.checkpoints)
            .env("HF_HOME", l.checkpoints.parent().unwrap_or(&l.checkpoints).join("hf"));
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }
    let mut child = cmd.spawn().map_err(|_| "music.spawn_failed".to_string())?;
    ctl.child.store(child.id(), std::sync::atomic::Ordering::SeqCst);
    if let Some(mut s) = child.stdin.take() {
        // Dropping the pipe after the one line closes the helper's stdin.
        let _ = s.write_all(line.as_bytes());
    }
    let stdout = child.stdout.take().ok_or_else(|| "music.spawn_failed".to_string())?;
    let (tx, rx) = channel();
    std::thread::Builder::new()
        .name("ir-music-reader".into())
        .spawn(move || {
            pump(BufReader::new(stdout), |ev| tx.send(ev).is_ok());
        })
        .map_err(|_| "music.spawn_failed".to_string())?;
    Ok(Running { child, events: rx })
}

/// Decodes helper lines as they arrive until `Done`/`Error` or EOF; EOF
/// without a final event yields `Error { music.helper_died }`. Undecodable
/// lines are skipped. `on` returning `false` stops reading.
pub fn pump<R: BufRead>(r: R, mut on: impl FnMut(Event) -> bool) {
    for line in r.lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        if let Ok(ev) = music_protocol::decode_event(&line) {
            let last = matches!(ev, Event::Done | Event::Error { .. });
            if !on(ev) || last {
                return;
            }
        }
    }
    on(Event::Error { error: "music.helper_died".into() });
}

#[cfg(test)]
fn read_events<R: BufRead>(r: R) -> Vec<Event> {
    let mut out = Vec::new();
    pump(r, |e| {
        out.push(e);
        true
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stream_without_an_end_gets_a_synthetic_helper_died() {
        let evs = read_events("{\"event\":\"progress\",\"phase\":\"load\",\"variant\":0,\"of\":2,\"done\":0,\"total\":1}\n".as_bytes());
        assert_eq!(evs.len(), 2);
        assert_eq!(evs[1], Event::Error { error: "music.helper_died".into() });
    }

    #[test]
    fn the_stream_stops_at_done_and_skips_noise() {
        let evs = read_events("garbage\n\n{\"event\":\"done\"}\n{\"event\":\"done\"}\n".as_bytes());
        assert_eq!(evs, vec![Event::Done]);
    }

    #[test]
    fn only_the_newest_logs_stay() {
        let mut names: Vec<String> = (1..=9).map(|d| format!("helper-2026-12-0{d}.log")).collect();
        let del = logs_to_delete(&mut names, 7);
        assert_eq!(del, ["helper-2026-12-01.log", "helper-2026-12-02.log"]);
    }

    /// The generate entry takes the job, its output folder and the layout —
    /// nothing named like a template, and the job is the only payload sent.
    #[test]
    fn spawn_generate_signature_carries_no_template() {
        let src = include_str!("client.rs");
        let start = src.find("pub fn spawn_generate(").unwrap();
        let sig = &src[start..start + src[start..].find('{').unwrap()];
        assert!(sig.contains("job: &GenerateJob"));
        for bad in ["template", "src_audio", "reference", "PathBuf", "file"] {
            assert!(!sig.contains(bad), "spawn_generate signature mentions {bad}");
        }
        let body_end = start + src[start..].find("\n}\n").unwrap();
        let body = &src[start..body_end];
        assert_eq!(body.matches("HelperCommand::").count(), 1, "one command only");
        assert!(body.contains("HelperCommand::Generate(job.clone())"));
        assert!(body.contains("Mode::Generate"));
        assert!(!body.contains("Mode::Analyze"));
    }

    // ---------------------------------------------------------------------
    // Live tests (ignored): need a set-up environment. Root: the
    // `IR_MUSIC_TEST_ROOT` scratch root or the app's music folder.
    // ---------------------------------------------------------------------

    fn live_layout() -> Option<Layout> {
        let mut l = Layout::current()?;
        if let Ok(r) = std::env::var("IR_MUSIC_TEST_ROOT") {
            l.root = std::path::PathBuf::from(r);
        }
        if !l.python().is_file() {
            eprintln!("skipped: no music environment at {}", l.env().display());
            return None;
        }
        Some(l)
    }

    /// A 24-bit PCM WAV → (rate, channels, interleaved samples in -1..1).
    fn read_wav24(p: &Path) -> (u32, u16, u16, Vec<f32>) {
        let b = std::fs::read(p).unwrap();
        assert_eq!(&b[0..4], b"RIFF");
        assert_eq!(&b[8..12], b"WAVE");
        let mut i = 12;
        let (mut rate, mut ch, mut bits, mut data) = (0, 0, 0, Vec::new());
        while i + 8 <= b.len() {
            let id = &b[i..i + 4];
            let len = u32::from_le_bytes(b[i + 4..i + 8].try_into().unwrap()) as usize;
            let body = &b[i + 8..(i + 8 + len).min(b.len())];
            if id == b"fmt " {
                ch = u16::from_le_bytes(body[2..4].try_into().unwrap());
                rate = u32::from_le_bytes(body[4..8].try_into().unwrap());
                bits = u16::from_le_bytes(body[14..16].try_into().unwrap());
            } else if id == b"data" {
                data = body
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .map(|c| ((((c[2] as i32) << 24) | ((c[1] as i32) << 16) | ((c[0] as i32) << 8)) >> 8) as f32 / 8_388_608.0)
                    .collect();
            }
            i += 8 + len + (len & 1);
        }
        (rate, ch, bits, data)
    }

    struct LiveRun {
        files: Vec<std::path::PathBuf>,
        gen_ms: Vec<u64>,
        total_s: f32,
        peak_footprint: u64,
        events: Vec<Event>,
    }

    fn live_run(l: &Layout, job: &GenerateJob, dir: &Path) -> LiveRun {
        std::fs::create_dir_all(dir).unwrap();
        let ctl = Control::new();
        let t0 = std::time::Instant::now();
        let r = spawn_generate(l, job, dir, &ctl).expect("helper starts");
        let pid = r.child.id() as i32;
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let stop2 = stop.clone();
        let peak = std::thread::spawn(move || {
            let mut peak = 0u64;
            while !stop2.load(std::sync::atomic::Ordering::SeqCst) {
                #[cfg(target_os = "macos")]
                if let Some(f) = crate::pulse::macos::footprint_of(pid) {
                    peak = peak.max(f);
                }
                std::thread::sleep(std::time::Duration::from_millis(250));
            }
            peak
        });
        let mut events = Vec::new();
        while let Ok(ev) = r.events.recv() {
            let last = matches!(ev, Event::Done | Event::Error { .. });
            events.push(ev);
            if last {
                break;
            }
        }
        let mut child = r.child;
        let _ = child.wait();
        stop.store(true, std::sync::atomic::Ordering::SeqCst);
        let peak_footprint = peak.join().unwrap();
        let mut files = Vec::new();
        let mut gen_ms = Vec::new();
        for e in &events {
            if let Event::Variant { file_name, gen_ms: g, .. } = e {
                files.push(dir.join(file_name));
                gen_ms.push(*g);
            }
        }
        LiveRun { files, gen_ms, total_s: t0.elapsed().as_secs_f32(), peak_footprint, events }
    }

    fn live_guard() -> bool {
        let pressure = super::super::pressure();
        let free = super::super::free_bytes().unwrap_or(0);
        if pressure != Some(1) || free < 8_000_000_000 {
            eprintln!("skipped: pressure {pressure:?}, free {free} (needs normal pressure and 8 GB)");
            return false;
        }
        true
    }

    fn correlation(a: &[f32], b: &[f32]) -> f64 {
        let n = a.len().min(b.len());
        let (ma, mb) = (a[..n].iter().map(|x| *x as f64).sum::<f64>() / n as f64, b[..n].iter().map(|x| *x as f64).sum::<f64>() / n as f64);
        let (mut num, mut da, mut db) = (0.0, 0.0, 0.0);
        for i in 0..n {
            let (x, y) = (a[i] as f64 - ma, b[i] as f64 - mb);
            num += x * y;
            da += x * x;
            db += y * y;
        }
        num / (da.sqrt() * db.sqrt()).max(1e-12)
    }

    /// Generates 2 × 10 s for real, checks the files, then repeats seed 1 in a
    /// second process and prints the correlation (MPS is not bit-exact).
    /// `cargo test --release -p inspector-rust-core --lib music_live_generate -- --ignored --nocapture`
    /// Output folder: `IR_MUSIC_LIVE_OUT` (kept) or a temp folder.
    #[test]
    #[ignore]
    fn music_live_generate() {
        let Some(l) = live_layout() else { return };
        if !live_guard() {
            return;
        }
        let out = std::env::var("IR_MUSIC_LIVE_OUT")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|_| std::env::temp_dir().join("ir-music-live"));
        let job = |id: &str, seeds: Vec<u32>| GenerateJob {
            job_id: id.into(),
            caption: "deep house, warm, chilled, rhodes chords, soft kick".into(),
            bpm: Some(122),
            key: Some(music_protocol::Key::AMinor),
            time_signature: 4,
            duration_s: 10.0,
            seeds,
            steps: music_protocol::STEPS,
        };
        let a = live_run(&l, &job("live-a", vec![1, 2]), &out.join("live-a"));
        assert!(a.events.iter().any(|e| matches!(e, Event::Done)), "events: {:?}", a.events.iter().filter(|e| matches!(e, Event::Error{..})).collect::<Vec<_>>());
        assert_eq!(a.files.len(), 2);
        let mut first = Vec::new();
        for (i, f) in a.files.iter().enumerate() {
            let (rate, ch, bits, s) = read_wav24(f);
            assert_eq!((rate, ch, bits), (48_000, 2, 24), "{f:?}");
            assert!(s.iter().all(|x| x.is_finite()));
            let rms = (s.iter().map(|x| (*x as f64).powi(2)).sum::<f64>() / s.len() as f64).sqrt();
            let secs = s.len() as f32 / 2.0 / 48_000.0;
            eprintln!("v{i}: {secs:.2} s, rms {rms:.4}, gen {} ms, RTF {:.2}", a.gen_ms[i], a.gen_ms[i] as f32 / 1000.0 / secs);
            assert!(rms > 0.01, "silent output");
            assert!((secs - 10.0).abs() < 1.0, "length {secs}");
            if i == 0 {
                first = s;
            }
        }
        eprintln!("job A: {:.1} s end to end, peak footprint {:.2} GB", a.total_s, a.peak_footprint as f64 / 1e9);
        let stray: Vec<String> = std::fs::read_dir(out.join("live-a"))
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| !n.ends_with(".wav"))
            .collect();
        assert!(stray.is_empty(), "the helper left files in its folder: {stray:?}");
        if std::env::var("IR_MUSIC_LIVE_ONCE").is_ok() {
            return;
        }
        let b = live_run(&l, &job("live-b", vec![1, 3]), &out.join("live-b"));
        assert_eq!(b.files.len(), 2);
        let (_, _, _, again) = read_wav24(&b.files[0]);
        eprintln!(
            "same seed in a second process: correlation {:.4}; job B {:.1} s, peak {:.2} GB",
            correlation(&first, &again),
            b.total_s,
            b.peak_footprint as f64 / 1e9
        );
        eprintln!("files: {}", out.display());
    }

    /// A generate process refuses every other command (here `Analyze`).
    #[test]
    #[ignore]
    fn music_live_generate_refuses_analyze() {
        let Some(l) = live_layout() else { return };
        let dir = std::env::temp_dir().join("ir-music-refuse");
        std::fs::create_dir_all(&dir).unwrap();
        let mut child = Command::new(l.python())
            .args(["-I", "-m", "ir_music", "--mode", "generate"])
            .current_dir(&dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let cmd = HelperCommand::Analyze { path: "/tmp/x.wav".into(), want_features: false, tempo_hint: None };
        child.stdin.take().unwrap().write_all(music_protocol::encode(&cmd).as_bytes()).unwrap();
        let out = child.wait_with_output().unwrap();
        let evs = read_events(&out.stdout[..]);
        assert_eq!(evs[0], Event::Error { error: "music.wrong_command".into() });
        assert_eq!(out.status.code(), Some(2));
    }
}
