//! What a finished file transcription becomes (v0.294.0): TXT, SRT, VTT and
//! Markdown, written side by side under ONE name, never overwriting.
//!
//! The helper always writes `<name>.txt` (and the AI correction works on that
//! file). Afterwards `finish` picks a stem that is free for EVERY requested
//! format in the target folder — next to the source, or `~/Downloads` for a
//! link — writes the other formats there, moves the TXT along and removes it
//! again when TXT wasn't asked for. Which text goes where:
//!
//! * **TXT, MD** carry the AI-corrected text (MD is built from the TXT).
//! * **SRT, VTT** keep the helper's raw segment text on the helper's
//!   timeline. Correcting cue by cue would let the model move words across
//!   cue borders (it sees chunks of ~6000 characters), and a cue whose text
//!   doesn't match its time is worse than an uncorrected one.

use std::path::{Path, PathBuf};
use transcribe_protocol::{subtitles, Segment};

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    Txt,
    Srt,
    Vtt,
    Md,
}

impl Format {
    pub fn ext(self) -> &'static str {
        match self {
            Format::Txt => "txt",
            Format::Srt => "srt",
            Format::Vtt => "vtt",
            Format::Md => "md",
        }
    }

    fn parse(word: &str) -> Option<Format> {
        match word.trim().trim_start_matches('.').to_ascii_lowercase().as_str() {
            "txt" | "text" => Some(Format::Txt),
            "srt" => Some(Format::Srt),
            "vtt" | "webvtt" => Some(Format::Vtt),
            "md" | "markdown" => Some(Format::Md),
            _ => None,
        }
    }
}

/// Add the formats in one `--format` value (`srt`, `srt,vtt`) to `into`,
/// keeping the first mention's order and dropping repeats. Pure.
pub fn add_formats(value: &str, into: &mut Vec<Format>) -> Result<(), String> {
    let mut any = false;
    for word in value.split([',', '+']) {
        if word.trim().is_empty() {
            continue;
        }
        let f = Format::parse(word).ok_or_else(|| crate::i18n::tf("trx.format_invalid", &[("format", word.trim())]))?;
        any = true;
        if !into.contains(&f) {
            into.push(f);
        }
    }
    if !any {
        return Err(crate::i18n::t("trx.format_missing"));
    }
    Ok(())
}

/// The formats of a run: what `--format` named, TXT when nothing was named.
pub fn effective(formats: &[Format]) -> Vec<Format> {
    if formats.is_empty() {
        vec![Format::Txt]
    } else {
        formats.to_vec()
    }
}

/// `stem`, `stem 2`, … — the first for which `stem.<ext>` is free in `dir`
/// for every extension (files in `ours` don't count as taken: they are this
/// run's own TXT). Pure apart from the existence checks.
pub fn free_stem(dir: &Path, stem: &str, exts: &[&str], ours: &[PathBuf]) -> Option<String> {
    (1..=10_000).find_map(|n| {
        let s = if n == 1 { stem.to_string() } else { format!("{stem} {n}") };
        let free = exts.iter().all(|ext| {
            let p = dir.join(format!("{s}.{ext}"));
            ours.contains(&p) || std::fs::symlink_metadata(&p).is_err()
        });
        free.then_some(s)
    })
}

/// Move `src` to `dst` without ever replacing a file at `dst` (a hard link
/// fails on an existing target; across volumes it falls back to an exclusive
/// copy).
pub fn move_new(src: &Path, dst: &Path) -> Result<(), String> {
    if src == dst {
        return Ok(());
    }
    match std::fs::hard_link(src, dst) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => return Err(format!("{}: {e}", dst.display())),
        Err(_) => {
            let mut from = std::fs::File::open(src).map_err(|e| e.to_string())?;
            let mut to = std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(dst)
                .map_err(|e| format!("{}: {e}", dst.display()))?;
            if let Err(e) = std::io::copy(&mut from, &mut to) {
                let _ = std::fs::remove_file(dst);
                return Err(e.to_string());
            }
        }
    }
    std::fs::remove_file(src).map_err(|e| e.to_string())
}

/// What `finish` produced.
#[derive(Debug, Default, PartialEq)]
pub struct Outputs {
    /// Written files in format order.
    pub files: Vec<PathBuf>,
    /// The final (corrected) text — for `--copy` and the copy button.
    pub text: String,
    /// One line per format that could not be written.
    pub errors: Vec<String>,
}

/// Turn the helper's TXT into the requested formats in `dest`. `title` heads
/// the Markdown file, `meta` is its subtitle line.
pub fn finish(
    txt: &Path,
    dest: &Path,
    formats: &[Format],
    segments: &[Segment],
    title: &str,
    meta: &str,
) -> Outputs {
    let mut out = Outputs { text: std::fs::read_to_string(txt).unwrap_or_default().trim().to_string(), ..Default::default() };
    let formats = effective(formats);
    let base = txt.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "transcript".into());
    let exts: Vec<&str> = formats.iter().map(|f| f.ext()).collect();
    let stem = free_stem(dest, &base, &exts, &[txt.to_path_buf()]).unwrap_or(base);
    let target = |f: Format| dest.join(format!("{stem}.{}", f.ext()));
    let raw = crate::transcript_fix::raw_path(txt);
    for &f in &formats {
        let res = match f {
            Format::Txt => {
                let to = target(f);
                move_new(txt, &to).map(|_| {
                    // The AI correction's backup travels with its TXT.
                    if raw.is_file() {
                        let _ = move_new(&raw, &crate::transcript_fix::raw_path(&to));
                    }
                    to
                })
            }
            Format::Md => subtitles::write_md(&target(Format::Txt), title, meta, &out.text),
            Format::Srt => subtitles::write_srt(&target(Format::Txt), segments),
            Format::Vtt => subtitles::write_vtt(&target(Format::Txt), segments),
        };
        match res {
            Ok(p) => out.files.push(p),
            Err(e) => out.errors.push(format!("{}: {}", f.ext().to_uppercase(), crate::transcribe::user_error(&e))),
        }
    }
    if !formats.contains(&Format::Txt) {
        // Only an intermediate here: the text lives on in the other formats.
        let _ = std::fs::remove_file(txt);
        let _ = std::fs::remove_file(&raw);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seg(a: u64, b: u64, t: &str) -> Segment {
        Segment { start_ms: a, end_ms: b, text: t.into() }
    }

    /// A fresh folder, removed when dropped.
    struct Tmp(PathBuf);
    impl Tmp {
        fn path(&self) -> &Path {
            &self.0
        }
    }
    impl Drop for Tmp {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    fn tmp() -> Tmp {
        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let p = std::env::temp_dir().join(format!("ir-trx-out-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        Tmp(p)
    }

    #[test]
    fn formats_parse_in_order_without_repeats() {
        let mut f = Vec::new();
        add_formats("srt,VTT", &mut f).unwrap();
        add_formats(".srt", &mut f).unwrap();
        add_formats("markdown+txt", &mut f).unwrap();
        assert_eq!(f, [Format::Srt, Format::Vtt, Format::Md, Format::Txt]);
        assert!(add_formats("pdf", &mut f).is_err());
        assert!(add_formats(",", &mut f).is_err());
        assert_eq!(effective(&[]), [Format::Txt], "TXT when nothing was named");
    }

    #[test]
    fn one_free_name_for_every_format() {
        let dir = tmp();
        std::fs::write(dir.path().join("Rede.srt"), "x").unwrap();
        // Rede.txt is free but Rede.srt isn't → all of them become "Rede 2".
        assert_eq!(free_stem(dir.path(), "Rede", &["txt", "srt"], &[]).as_deref(), Some("Rede 2"));
        // This run's own TXT doesn't block its name.
        let own = dir.path().join("Neu.txt");
        std::fs::write(&own, "x").unwrap();
        assert_eq!(free_stem(dir.path(), "Neu", &["txt", "vtt"], std::slice::from_ref(&own)).as_deref(), Some("Neu"));
    }

    #[test]
    fn finish_writes_every_format_next_to_the_txt() {
        let dir = tmp();
        let txt = dir.path().join("Rede.txt");
        std::fs::write(&txt, "Hallo Welt\n").unwrap();
        let o = finish(&txt, dir.path(), &[Format::Txt, Format::Srt, Format::Vtt, Format::Md], &[seg(0, 1500, "Hallo Welt")], "Rede", "de");
        let names: Vec<String> = o.files.iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect();
        assert_eq!(names, ["Rede.txt", "Rede.srt", "Rede.vtt", "Rede.md"]);
        assert!(o.errors.is_empty(), "{:?}", o.errors);
        assert_eq!(o.text, "Hallo Welt");
        assert!(std::fs::read_to_string(dir.path().join("Rede.md")).unwrap().contains("Hallo Welt"));
    }

    #[test]
    fn without_txt_the_txt_goes_and_links_land_elsewhere() {
        let src = tmp();
        let dest = tmp();
        let txt = src.path().join("Video.txt");
        std::fs::write(&txt, "Satz\n").unwrap();
        std::fs::write(crate::transcript_fix::raw_path(&txt), "satz").unwrap();
        std::fs::write(dest.path().join("Video.srt"), "alt").unwrap();
        let o = finish(&txt, dest.path(), &[Format::Srt], &[seg(0, 900, "Satz")], "Video", "");
        assert_eq!(o.files, [dest.path().join("Video 2.srt")], "never over the old file");
        assert_eq!(std::fs::read_to_string(dest.path().join("Video.srt")).unwrap(), "alt");
        assert!(!txt.exists() && !crate::transcript_fix::raw_path(&txt).exists(), "TXT was only an intermediate");
        assert_eq!(o.text, "Satz", "the text is still there for --copy");
    }

    #[test]
    fn a_moved_txt_takes_its_ai_backup_along() {
        let src = tmp();
        let dest = tmp();
        let txt = src.path().join("Clip.txt");
        std::fs::write(&txt, "korrigiert").unwrap();
        std::fs::write(crate::transcript_fix::raw_path(&txt), "roh").unwrap();
        let o = finish(&txt, dest.path(), &[], &[], "Clip", "");
        assert_eq!(o.files, [dest.path().join("Clip.txt")]);
        assert_eq!(std::fs::read_to_string(dest.path().join("Clip.raw.txt")).unwrap(), "roh");
    }

    #[test]
    fn subtitles_without_segments_are_reported_not_faked() {
        let dir = tmp();
        let txt = dir.path().join("Alt.txt");
        std::fs::write(&txt, "Text").unwrap();
        // An older helper sends no segments.
        let o = finish(&txt, dir.path(), &[Format::Txt, Format::Srt], &[], "Alt", "");
        assert_eq!(o.files, [dir.path().join("Alt.txt")]);
        assert_eq!(o.errors.len(), 1);
        assert!(!dir.path().join("Alt.srt").exists());
    }

    #[test]
    fn move_new_never_replaces() {
        let dir = tmp();
        let (a, b) = (dir.path().join("a"), dir.path().join("b"));
        std::fs::write(&a, "a").unwrap();
        std::fs::write(&b, "b").unwrap();
        assert!(move_new(&a, &b).is_err());
        assert_eq!(std::fs::read_to_string(&b).unwrap(), "b");
        assert!(a.exists());
    }
}
