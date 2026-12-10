//! Subtitle and Markdown files from a finished file transcription (v0.294.0).
//!
//! Pure renderers (`render_srt`, `render_vtt`, `render_md`) plus a writer that
//! never overwrites: the name comes from the TXT the helper wrote
//! (`Rede.txt` → `Rede.srt`, or `Rede 2.srt` when that is taken), so the
//! files of one run sit side by side. Lives in the protocol crate because
//! both the app and the helper's live test use it, and it needs nothing
//! platform-specific.

use crate::Segment;
use std::io::Write;
use std::path::{Path, PathBuf};

/// No usable segment — nothing to put in a subtitle file.
pub const ERR_NO_SEGMENTS: &str = "transcribe.no_segments";
/// Every candidate name up to 10 000 is taken.
pub const ERR_TOO_MANY: &str = "transcribe.file_too_many";
/// The shortest cue a player shows (a segment with no length gets this).
pub const MIN_CUE_MS: u64 = 500;

/// `HH:MM:SS<sep>mmm` — hours keep counting past 99.
fn clock(ms: u64, sep: char) -> String {
    let h = ms / 3_600_000;
    let m = ms / 60_000 % 60;
    let s = ms / 1000 % 60;
    let milli = ms % 1000;
    format!("{h:02}:{m:02}:{s:02}{sep}{milli:03}")
}

/// SRT time: `00:01:02,345` (comma before the milliseconds).
pub fn srt_time(ms: u64) -> String {
    clock(ms, ',')
}

/// WebVTT time: `00:01:02.345` (dot before the milliseconds).
pub fn vtt_time(ms: u64) -> String {
    clock(ms, '.')
}

/// The cues a subtitle file gets: empty text dropped, blank lines inside a
/// text closed up (a blank line ends a cue in both formats), `-->` defused
/// (it would read as a timing line), a cue without length stretched to
/// `MIN_CUE_MS`, and a cue never starting before the previous one ended.
pub fn cues(segments: &[Segment]) -> Vec<Segment> {
    let mut out: Vec<Segment> = Vec::new();
    for s in segments {
        let text = s
            .text
            .lines()
            .map(|l| l.trim().replace("-->", "->"))
            .filter(|l| !l.is_empty())
            .collect::<Vec<_>>()
            .join("\n");
        if text.is_empty() {
            continue;
        }
        let start = out.last().map_or(s.start_ms, |p| s.start_ms.max(p.end_ms));
        let end = s.end_ms.max(start + MIN_CUE_MS);
        out.push(Segment { start_ms: start, end_ms: end, text });
    }
    out
}

/// A SubRip file: numbered cues, `start --> end` with commas.
pub fn render_srt(segments: &[Segment]) -> String {
    let mut out = String::new();
    for (i, c) in cues(segments).iter().enumerate() {
        out.push_str(&format!("{}\n{} --> {}\n{}\n\n", i + 1, srt_time(c.start_ms), srt_time(c.end_ms), c.text));
    }
    out
}

/// A WebVTT file: the `WEBVTT` header, then cues with dots.
pub fn render_vtt(segments: &[Segment]) -> String {
    let mut out = String::from("WEBVTT\n\n");
    for c in cues(segments) {
        out.push_str(&format!("{} --> {}\n{}\n\n", vtt_time(c.start_ms), vtt_time(c.end_ms), c.text));
    }
    out
}

/// A line that would turn into Markdown structure (heading, quote, list,
/// table) gets a backslash, so the transcript reads as the text it is.
fn md_line(line: &str) -> String {
    let l = line.trim();
    let starts_block = l.starts_with(['#', '>', '-', '*', '+', '|', '='])
        || l.find(|c: char| !c.is_ascii_digit()).is_some_and(|i| i > 0 && l[i..].starts_with(['.', ')']));
    if starts_block {
        format!("\\{l}")
    } else {
        l.to_string()
    }
}

/// A Markdown transcript: title, one meta line (language, length — written
/// by the caller in the app's language), then the text one paragraph per
/// line. Built from the TXT text, so it carries the AI correction.
pub fn render_md(title: &str, meta: &str, text: &str) -> String {
    let title = title.trim().replace(['\n', '\r'], " ");
    let mut out = format!("# {}\n\n", if title.is_empty() { "Transcript" } else { &title });
    if !meta.trim().is_empty() {
        out.push_str(&format!("_{}_\n\n", meta.trim()));
    }
    let paras: Vec<String> = text.lines().map(md_line).filter(|l| !l.is_empty()).collect();
    out.push_str(&paras.join("\n\n"));
    out.push('\n');
    out
}

/// `stem.ext`, `stem 2.ext`, … next to `beside` (whose stem names them).
pub fn candidates<'a>(beside: &'a Path, ext: &'a str) -> impl Iterator<Item = PathBuf> + 'a {
    let stem = beside.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "transcript".into());
    (1..=10_000).map(move |n| {
        let name = if n == 1 { format!("{stem}.{ext}") } else { format!("{stem} {n}.{ext}") };
        beside.with_file_name(name)
    })
}

/// Create the first free `stem.ext` exclusively (never overwrites, a run in
/// parallel can't take the same name) and write `body`.
pub fn write_new(beside: &Path, ext: &str, body: &str) -> Result<PathBuf, String> {
    for target in candidates(beside, ext) {
        let mut f = match std::fs::OpenOptions::new().write(true).create_new(true).open(&target) {
            Ok(f) => f,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(format!("{}: {e}", target.display())),
        };
        if let Err(e) = f.write_all(body.as_bytes()).and_then(|_| f.sync_data()) {
            let _ = std::fs::remove_file(&target);
            return Err(format!("{}: {e}", target.display()));
        }
        return Ok(target);
    }
    Err(ERR_TOO_MANY.into())
}

/// `<txt stem>.srt` from the segments.
pub fn write_srt(txt: &Path, segments: &[Segment]) -> Result<PathBuf, String> {
    if cues(segments).is_empty() {
        return Err(ERR_NO_SEGMENTS.into());
    }
    write_new(txt, "srt", &render_srt(segments))
}

/// `<txt stem>.vtt` from the segments.
pub fn write_vtt(txt: &Path, segments: &[Segment]) -> Result<PathBuf, String> {
    if cues(segments).is_empty() {
        return Err(ERR_NO_SEGMENTS.into());
    }
    write_new(txt, "vtt", &render_vtt(segments))
}

/// `<txt stem>.md` from the (corrected) text.
pub fn write_md(txt: &Path, title: &str, meta: &str, text: &str) -> Result<PathBuf, String> {
    write_new(txt, "md", &render_md(title, meta, text))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seg(a: u64, b: u64, t: &str) -> Segment {
        Segment { start_ms: a, end_ms: b, text: t.into() }
    }

    #[test]
    fn times_use_the_separator_of_each_format() {
        assert_eq!(srt_time(0), "00:00:00,000");
        assert_eq!(srt_time(62_345), "00:01:02,345");
        assert_eq!(vtt_time(62_345), "00:01:02.345");
        assert_eq!(srt_time(3_599_999), "00:59:59,999");
        assert_eq!(srt_time(3_600_000), "01:00:00,000");
        assert_eq!(vtt_time(360_000_001), "100:00:00.001", "hours keep counting");
    }

    #[test]
    fn srt_numbers_its_cues_and_uses_commas() {
        let s = render_srt(&[seg(500, 2100, "Hallo"), seg(4000, 6250, "Welt")]);
        assert_eq!(s, "1\n00:00:00,500 --> 00:00:02,100\nHallo\n\n2\n00:00:04,000 --> 00:00:06,250\nWelt\n\n");
    }

    #[test]
    fn vtt_has_its_header_and_dots() {
        let s = render_vtt(&[seg(500, 2100, "Hallo")]);
        assert_eq!(s, "WEBVTT\n\n00:00:00.500 --> 00:00:02.100\nHallo\n\n");
    }

    #[test]
    fn cues_never_break_the_format() {
        let c = cues(&[
            seg(0, 1000, "  "),
            seg(1000, 1000, "a\n\nb"),
            seg(1200, 3000, "x --> y"),
        ]);
        assert_eq!(c.len(), 2, "empty text dropped");
        assert_eq!(c[0].text, "a\nb", "no blank line inside a cue");
        assert_eq!(c[0].end_ms, 1000 + MIN_CUE_MS, "no zero-length cue");
        assert_eq!(c[1].start_ms, 1500, "never before the previous cue ends");
        assert_eq!(c[1].text, "x -> y");
    }

    #[test]
    fn markdown_keeps_text_as_text() {
        let md = render_md("Rede", "Deutsch · 3:05 min", "# kein Titel\n- kein Punkt\n2. kein Listenpunkt\nnormaler Satz");
        assert_eq!(
            md,
            "# Rede\n\n_Deutsch · 3:05 min_\n\n\\# kein Titel\n\n\\- kein Punkt\n\n\\2. kein Listenpunkt\n\nnormaler Satz\n"
        );
        assert!(render_md("", "", "a").starts_with("# Transcript\n\na"));
    }

    #[test]
    fn files_take_the_txt_name_and_never_overwrite() {
        let dir = tempfile::tempdir().unwrap();
        let txt = dir.path().join("Rede 2.txt");
        let segs = [seg(0, 900, "eins")];
        let a = write_srt(&txt, &segs).unwrap();
        let b = write_srt(&txt, &segs).unwrap();
        assert_eq!(a.file_name().unwrap(), "Rede 2.srt");
        assert_eq!(b.file_name().unwrap(), "Rede 2 2.srt");
        assert_eq!(write_vtt(&txt, &segs).unwrap().file_name().unwrap(), "Rede 2.vtt");
        assert_eq!(write_md(&txt, "Rede", "", "x").unwrap().file_name().unwrap(), "Rede 2.md");
        assert_eq!(write_srt(&txt, &[]).unwrap_err(), ERR_NO_SEGMENTS);
        assert_eq!(std::fs::read_to_string(&a).unwrap(), render_srt(&segs));
    }
}
