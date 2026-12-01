//! Lyrics for an audio file (the macOS service "IR: Get lyrics").
//!
//! Three sources, in this order:
//! 1. lyrics stored in the file itself,
//! 2. the catalogue (lrclib) for the title and artist in the file's tags,
//! 3. the catalogue for the song Shazam recognises in the audio.
//!
//! Nothing is transcribed here: that takes minutes and is unreliable on
//! music — the result says so and points at "IR: Transcribe".

use std::path::{Path, PathBuf};

/// Sample rate the recogniser wants.
pub const RATE: usize = 16_000;
/// Seconds of audio handed to the recogniser.
pub const EXCERPT_SECS: usize = 12;

const AUDIO_EXTS: &[&str] = &["mp3", "m4a", "m4b", "aac", "flac", "wav", "aif", "aiff", "caf"];

/// Whether the service takes this file (by name).
pub fn is_audio(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| AUDIO_EXTS.iter().any(|a| a.eq_ignore_ascii_case(e)))
}

/// What the file says about itself.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Tags {
    pub title: String,
    pub artist: String,
    pub lyrics: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    /// Stored in the file.
    Embedded,
    /// Catalogue, found by the file's tags.
    Tags,
    /// Catalogue, found by recognising the audio.
    Recognised,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lyrics {
    pub title: String,
    pub artist: String,
    pub text: String,
    pub source: Source,
}

/// Nothing found; title and artist as far as they are known.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NotFound {
    pub title: String,
    pub artist: String,
}

/// Walk the sources. `catalogue(artist, title)` looks a song up,
/// `recognise()` identifies the audio (title, artist) — it is only called
/// when the cheaper sources gave nothing.
pub fn find(
    tags: &Tags,
    catalogue: impl Fn(&str, &str) -> Option<String>,
    recognise: impl FnOnce() -> Option<(String, String)>,
) -> Result<Lyrics, NotFound> {
    let (title, artist) = (tags.title.trim(), tags.artist.trim());
    if !tags.lyrics.trim().is_empty() {
        return Ok(Lyrics {
            title: title.into(),
            artist: artist.into(),
            text: tags.lyrics.trim().into(),
            source: Source::Embedded,
        });
    }
    let hit = |a: &str, t: &str| catalogue(a, t).map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    if !title.is_empty() && !artist.is_empty() {
        if let Some(text) = hit(artist, title) {
            return Ok(Lyrics { title: title.into(), artist: artist.into(), text, source: Source::Tags });
        }
    }
    let Some((r_title, r_artist)) = recognise() else {
        return Err(NotFound { title: title.into(), artist: artist.into() });
    };
    // The same song as the tags named was already asked for.
    let same = r_title.trim().eq_ignore_ascii_case(title) && r_artist.trim().eq_ignore_ascii_case(artist);
    if !same {
        if let Some(text) = hit(r_artist.trim(), r_title.trim()) {
            return Ok(Lyrics { title: r_title.trim().into(), artist: r_artist.trim().into(), text, source: Source::Recognised });
        }
    }
    Err(NotFound { title: r_title.trim().into(), artist: r_artist.trim().into() })
}

/// The stretch of a recording the recogniser gets: `EXCERPT_SECS` from the
/// middle (intros and fade-outs identify badly), the whole of a short one.
pub fn excerpt(total: usize) -> std::ops::Range<usize> {
    let want = EXCERPT_SECS * RATE;
    if total <= want {
        return 0..total;
    }
    let start = (total - want) / 2;
    start..start + want
}

/// The samples of a 16-bit mono WAV file.
pub fn wav_samples(bytes: &[u8]) -> Option<Vec<i16>> {
    if bytes.len() < 12 || &bytes[..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return None;
    }
    let mut at = 12;
    while at + 8 <= bytes.len() {
        let size = u32::from_le_bytes(bytes[at + 4..at + 8].try_into().ok()?) as usize;
        let body = at + 8;
        if &bytes[at..at + 4] == b"data" {
            let end = body.checked_add(size)?.min(bytes.len());
            return Some(bytes[body..end].as_chunks::<2>().0.iter().map(|c| i16::from_le_bytes(*c)).collect());
        }
        // Chunks are padded to an even length.
        at = body.checked_add(size)?.checked_add(size & 1)?;
    }
    None
}

/// Where the lyrics go: `<name>.lyrics.txt` next to the file; a taken name
/// gets a number. Never an existing file.
pub fn lyrics_path(input: &Path, exists: impl Fn(&Path) -> bool) -> PathBuf {
    let dir = input.parent().map(Path::to_path_buf).unwrap_or_default();
    let stem = input.file_stem().and_then(|s| s.to_str()).filter(|s| !s.is_empty()).unwrap_or("lyrics");
    let first = dir.join(format!("{stem}.lyrics.txt"));
    if !exists(&first) {
        return first;
    }
    (2u32..=9999)
        .map(|n| dir.join(format!("{stem}.lyrics {n}.txt")))
        .find(|p| !exists(p))
        .unwrap_or(first)
}

/// The audio as 16 kHz mono samples, through the system's converter.
#[cfg(target_os = "macos")]
pub fn decode(path: &Path) -> Result<Vec<i16>, String> {
    let dir = std::env::temp_dir().join(format!("ir-lyrics-{}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let out = dir.join("excerpt.wav");
    let _ = std::fs::remove_file(&out);
    let status = std::process::Command::new("/usr/bin/afconvert")
        .args(["-f", "WAVE", "-d", "LEI16@16000", "-c", "1"])
        .arg(path)
        .arg(&out)
        .output()
        .map_err(|e| e.to_string())?;
    let bytes = std::fs::read(&out);
    let _ = std::fs::remove_dir_all(&dir);
    if !status.status.success() {
        return Err(String::from_utf8_lossy(&status.stderr).trim().to_string());
    }
    wav_samples(&bytes.map_err(|e| e.to_string())?).ok_or_else(|| "unreadable audio".to_string())
}

/// Title, artist and stored lyrics of an audio file (AVFoundation).
#[cfg(target_os = "macos")]
pub fn read_tags(path: &Path) -> Tags {
    use objc2::msg_send;
    use objc2::runtime::AnyObject;
    use std::ffi::{CStr, CString};

    #[link(name = "AVFoundation", kind = "framework")]
    extern "C" {}

    unsafe fn text(s: *mut AnyObject) -> String {
        if s.is_null() {
            return String::new();
        }
        let c: *const std::ffi::c_char = msg_send![s, UTF8String];
        if c.is_null() {
            String::new()
        } else {
            CStr::from_ptr(c).to_string_lossy().into_owned()
        }
    }

    let mut tags = Tags::default();
    let Ok(cpath) = CString::new(path.to_string_lossy().as_bytes()) else {
        return tags;
    };
    // SAFETY: plain message sends on objects created here; every pointer is
    // checked before use. The asset and its metadata are autoreleased or
    // owned by the pool below.
    objc2::rc::autoreleasepool(|_| unsafe {
        let ns: *mut AnyObject = msg_send![objc2::class!(NSString), stringWithUTF8String: cpath.as_ptr()];
        if ns.is_null() {
            return;
        }
        let url: *mut AnyObject = msg_send![objc2::class!(NSURL), fileURLWithPath: ns];
        if url.is_null() {
            return;
        }
        let nil: *mut AnyObject = std::ptr::null_mut();
        let asset: *mut AnyObject = msg_send![objc2::class!(AVURLAsset), URLAssetWithURL: url, options: nil];
        if asset.is_null() {
            return;
        }
        let lyrics: *mut AnyObject = msg_send![asset, lyrics];
        tags.lyrics = text(lyrics);
        let items: *mut AnyObject = msg_send![asset, commonMetadata];
        if items.is_null() {
            return;
        }
        let count: usize = msg_send![items, count];
        for i in 0..count {
            let item: *mut AnyObject = msg_send![items, objectAtIndex: i];
            let key: *mut AnyObject = msg_send![item, commonKey];
            let value: *mut AnyObject = msg_send![item, stringValue];
            match text(key).as_str() {
                "title" if tags.title.is_empty() => tags.title = text(value),
                "artist" if tags.artist.is_empty() => tags.artist = text(value),
                _ => {}
            }
        }
    });
    tags
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    fn tags(title: &str, artist: &str, lyrics: &str) -> Tags {
        Tags { title: title.into(), artist: artist.into(), lyrics: lyrics.into() }
    }

    #[test]
    fn stored_lyrics_win_and_nothing_else_is_asked() {
        let asked = Cell::new(0);
        let got = find(
            &tags("Song", "Band", "  la la\n"),
            |_, _| {
                asked.set(asked.get() + 1);
                None
            },
            || panic!("the audio is not recognised when the file has lyrics"),
        )
        .unwrap();
        assert_eq!(got, Lyrics { title: "Song".into(), artist: "Band".into(), text: "la la".into(), source: Source::Embedded });
        assert_eq!(asked.get(), 0);
    }

    #[test]
    fn tags_are_tried_before_the_audio_is_recognised() {
        let got = find(
            &tags("Song", "Band", ""),
            |a, t| (a == "Band" && t == "Song").then(|| "text".to_string()),
            || panic!("not needed"),
        )
        .unwrap();
        assert_eq!(got.source, Source::Tags);
    }

    #[test]
    fn the_recognised_song_is_looked_up_when_the_tags_gave_nothing() {
        // No tags at all.
        let got = find(&Tags::default(), |a, t| (a == "Queen" && t == "Jazz").then(|| "x".to_string()), || Some(("Jazz".into(), "Queen".into()))).unwrap();
        assert_eq!((got.title.as_str(), got.artist.as_str(), got.source), ("Jazz", "Queen", Source::Recognised));
        // Wrong tags: the catalogue misses them, the recognised song hits.
        let got = find(&tags("Track 01", "Unknown", ""), |a, _| (a == "Queen").then(|| "x".to_string()), || Some(("Jazz".into(), "Queen".into()))).unwrap();
        assert_eq!(got.source, Source::Recognised);
    }

    #[test]
    fn the_same_song_is_not_asked_for_twice() {
        let asked = Cell::new(0);
        let out = find(
            &tags("Song", "Band", ""),
            |_, _| {
                asked.set(asked.get() + 1);
                None
            },
            || Some(("song".into(), "BAND".into())),
        );
        assert_eq!(asked.get(), 1);
        assert_eq!(out, Err(NotFound { title: "song".into(), artist: "BAND".into() }));
    }

    #[test]
    fn nothing_found_keeps_what_is_known() {
        assert_eq!(find(&tags("Song", "", ""), |_, _| None, || None), Err(NotFound { title: "Song".into(), artist: String::new() }));
        // An empty catalogue answer is no answer.
        assert!(find(&tags("Song", "Band", ""), |_, _| Some("  ".into()), || None).is_err());
    }

    #[test]
    fn the_excerpt_is_twelve_seconds_from_the_middle() {
        let total = 200 * RATE;
        let r = excerpt(total);
        assert_eq!(r.len(), EXCERPT_SECS * RATE);
        assert_eq!(r.start, (total - r.len()) / 2);
        // A short recording goes in whole.
        assert_eq!(excerpt(5 * RATE), 0..5 * RATE);
        assert_eq!(excerpt(0), 0..0);
    }

    #[test]
    fn wav_data_is_found_behind_other_chunks() {
        let mut w = b"RIFF\0\0\0\0WAVE".to_vec();
        w.extend(b"fmt \x10\0\0\0");
        w.extend([0u8; 16]);
        // An odd-sized chunk is padded.
        w.extend(b"LIST\x03\0\0\0abc\0");
        w.extend(b"data\x04\0\0\0");
        w.extend(1i16.to_le_bytes());
        w.extend((-2i16).to_le_bytes());
        assert_eq!(wav_samples(&w), Some(vec![1, -2]));
        // A data size larger than the file (a streamed header) reads what is there.
        let mut cut = b"RIFF\0\0\0\0WAVEdata\xff\xff\xff\x7f".to_vec();
        cut.extend(7i16.to_le_bytes());
        assert_eq!(wav_samples(&cut), Some(vec![7]));
        assert_eq!(wav_samples(b"not a wav file"), None);
        assert_eq!(wav_samples(b"RIFF\0\0\0\0WAVEfmt \x02\0\0\0ab"), None);
    }

    #[test]
    fn the_lyrics_file_never_replaces_one() {
        let p = Path::new("/music/Song.m4a");
        assert_eq!(lyrics_path(p, |_| false), PathBuf::from("/music/Song.lyrics.txt"));
        assert_eq!(lyrics_path(p, |q| q.ends_with("Song.lyrics.txt")), PathBuf::from("/music/Song.lyrics 2.txt"));
        assert_eq!(
            lyrics_path(p, |q| q.ends_with("Song.lyrics.txt") || q.ends_with("Song.lyrics 2.txt")),
            PathBuf::from("/music/Song.lyrics 3.txt")
        );
    }

    #[test]
    fn audio_is_told_by_its_name() {
        for ok in ["a.mp3", "a.M4A", "b.flac", "c.wav", "d.aiff"] {
            assert!(is_audio(Path::new(ok)), "{ok}");
        }
        for no in ["a.txt", "a.mp4", "mp3", "a"] {
            assert!(!is_audio(Path::new(no)), "{no}");
        }
    }
}
