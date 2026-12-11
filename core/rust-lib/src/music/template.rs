//! A template file for the file modes ("similar to" / "only key figures").
//!
//! The template is **read once, by an analyze helper, and only measured**:
//! its path goes to [`client::spawn_analyze`](super::client::spawn_analyze)
//! and nowhere else; what the app keeps is the file name, its SHA-256 and the
//! measured numbers (tempo, key, energy, brightness, sections and the
//! beat-synchronous features for the similarity check). Generation never sees
//! any of it except the caption built from those numbers (`prompt.rs`) and
//! tempo/key as job fields.
//!
//! Formats: the helper decodes WAV, AIFF, FLAC, OGG/Opus and MP3 directly
//! (libsndfile). AAC/M4A/MP4/ALAC files are first converted with macOS's own
//! `afconvert` into the analysis's private folder — locally, nothing leaves
//! the Mac.

use super::client;
use super::prompt::{self, Mode};
use super::sections::{label_sections, Section};
use super::setup::{Control, Layout};
use music_protocol::{Analysis, Event, Features};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::collections::VecDeque;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Templates kept for a later `music_generate` (by token).
pub const KEEP: usize = 8;
/// Largest template file accepted.
pub const MAX_BYTES: u64 = 2_000_000_000;
/// An analysis that takes longer than this is stopped.
pub const TIMEOUT: Duration = Duration::from_secs(300);

/// Formats libsndfile does not read; `afconvert` turns them into WAV first.
const CONVERT: [&str; 6] = ["m4a", "aac", "mp4", "m4v", "alac", "caf"];

#[derive(Debug, Clone, PartialEq)]
pub struct Template {
    pub token: String,
    pub file_name: String,
    pub sha256: String,
    /// With `features` (the similarity check needs them).
    pub analysis: Analysis,
    pub sections: Vec<Section>,
}

impl Template {
    pub fn new(token: String, file_name: String, sha256: String, analysis: Analysis) -> Template {
        let sections =
            label_sections(&analysis.boundaries_s, &analysis.section_energy, analysis.duration_s, analysis.bpm);
        Template { token, file_name, sha256, analysis, sections }
    }

    #[cfg(test)]
    pub fn for_test(file_name: &str, analysis: Analysis) -> Template {
        Template::new("t".into(), file_name.into(), "0".repeat(64), analysis)
    }

    pub fn features(&self) -> Option<&Features> {
        self.analysis.features.as_ref()
    }

}

/// The caption for a template — built from measured numbers only, never from
/// the template's name (pinned in `prompt.rs`).
pub fn caption_for(t: &Template, style: &str, mode: Mode) -> String {
    prompt::build_caption(style, &t.analysis, &t.sections, mode)
}

/// What the panel sees of a template: no path, no features.
#[derive(Debug, Clone, Serialize)]
pub struct TemplateView {
    pub token: String,
    pub file_name: String,
    pub duration_s: f32,
    pub bpm: f32,
    pub bpm_confidence: f32,
    pub key: Option<music_protocol::Key>,
    pub key_confidence: f32,
    pub lufs: f32,
    pub energy: f32,
    pub brightness_hz: f32,
    pub sections: Vec<Section>,
    pub caption_like: String,
    pub caption_meta: String,
    /// Enough beats for the similarity check.
    pub checkable: bool,
}

pub fn view(t: &Template, style: &str) -> TemplateView {
    let a = &t.analysis;
    TemplateView {
        token: t.token.clone(),
        file_name: t.file_name.clone(),
        duration_s: a.duration_s,
        bpm: a.bpm,
        bpm_confidence: a.bpm_confidence,
        key: a.key,
        key_confidence: a.key_confidence,
        lufs: a.lufs,
        energy: a.energy,
        brightness_hz: a.brightness_hz,
        sections: t.sections.clone(),
        caption_like: caption_for(t, style, Mode::Like),
        caption_meta: caption_for(t, style, Mode::Meta),
        checkable: t.features().is_some_and(|f| f.chroma.len() >= super::similarity::MIN_BEATS),
    }
}

static CACHE: Mutex<VecDeque<Arc<Template>>> = Mutex::new(VecDeque::new());

/// Keeps a template for a later job; the oldest beyond `KEEP` is dropped.
pub fn remember(t: Template) -> Arc<Template> {
    let t = Arc::new(t);
    if let Ok(mut c) = CACHE.lock() {
        c.retain(|x| x.token != t.token);
        c.push_front(t.clone());
        c.truncate(KEEP);
    }
    t
}

pub fn get(token: &str) -> Option<Arc<Template>> {
    CACHE.lock().ok()?.iter().find(|t| t.token == token).cloned()
}

pub fn needs_conversion(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| CONVERT.contains(&e.to_ascii_lowercase().as_str()))
        .unwrap_or(false)
}

/// Lowercase hex SHA-256 of a file.
pub fn sha256_file(path: &Path) -> Result<String, String> {
    let mut f = std::fs::File::open(path).map_err(|_| "music.template_unreadable".to_string())?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 16];
    loop {
        let n = f.read(&mut buf).map_err(|_| "music.template_unreadable".to_string())?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(format!("{:x}", h.finalize()))
}

/// A private folder (0700) for one analysis or export under `music/cache`,
/// removed when dropped.
pub(super) struct Scratch(pub(super) PathBuf);

impl Scratch {
    fn new(l: &Layout) -> Result<Scratch, String> {
        Scratch::named(l, "analyze").map_err(|_| "music.analysis_failed".to_string())
    }

    pub(super) fn named(l: &Layout, prefix: &str) -> Result<Scratch, String> {
        let base = l.root.join("cache");
        std::fs::create_dir_all(&base).map_err(|_| "music.export_failed".to_string())?;
        let name = format!("{prefix}-{}-{}", std::process::id(), rand::random::<u32>());
        let dir = base.join(name);
        std::fs::create_dir(&dir).map_err(|_| "music.export_failed".to_string())?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700));
        }
        Ok(Scratch(dir))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Measures `file` with an analyze helper (blocking). `tempo_hint` = the
/// template's tempo when a variant is checked against it.
pub fn analyze_file(
    l: &Layout,
    file: &Path,
    want_features: bool,
    tempo_hint: Option<f32>,
    ctl: &Control,
) -> Result<Analysis, String> {
    let meta = std::fs::metadata(file).map_err(|_| "music.template_unreadable".to_string())?;
    if !meta.is_file() || meta.len() == 0 || meta.len() > MAX_BYTES {
        return Err("music.template_unreadable".into());
    }
    let scratch = Scratch::new(l)?;
    let mut input = file.to_path_buf();
    if needs_conversion(file) {
        let out = scratch.0.join("input.wav");
        let ok = std::process::Command::new("/usr/bin/afconvert")
            .args(["-f", "WAVE", "-d", "LEI16"])
            .arg(file)
            .arg(&out)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if !ok || !out.is_file() {
            return Err("music.template_unreadable".into());
        }
        input = out;
    }
    let running = client::spawn_analyze(l, &input, want_features, tempo_hint, &scratch.0, ctl)?;
    let deadline = Instant::now() + TIMEOUT;
    let mut result = None;
    let mut error = None;
    loop {
        if ctl.cancelled() {
            ctl.stop_child_now();
            error = Some("music.cancelled".to_string());
            break;
        }
        match running.events.recv_timeout(Duration::from_millis(200)) {
            Ok(Event::Analysis(a)) => result = Some(a),
            Ok(Event::Done) => break,
            Ok(Event::Error { error: e }) => {
                error = Some(e);
                break;
            }
            Ok(_) => {}
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                if Instant::now() > deadline {
                    ctl.stop_child_now();
                    error = Some("music.analysis_failed".to_string());
                    break;
                }
            }
            Err(_) => break,
        }
    }
    let mut child = running.child;
    let _ = child.wait();
    ctl.child.store(0, std::sync::atomic::Ordering::SeqCst);
    if let Some(e) = error {
        return Err(e);
    }
    result.ok_or_else(|| "music.analysis_failed".to_string())
}

/// Analyses a template file and keeps it (features included) for a job.
pub fn load(l: &Layout, file: &Path, ctl: &Control) -> Result<Arc<Template>, String> {
    let file_name = file
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .ok_or_else(|| "music.template_unreadable".to_string())?;
    let sha256 = sha256_file(file)?;
    let analysis = analyze_file(l, file, true, None, ctl)?;
    let token = format!("t{:016x}", rand::random::<u64>());
    Ok(remember(Template::new(token, file_name, sha256, analysis)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn analysis() -> Analysis {
        Analysis {
            duration_s: 60.0,
            bpm: 121.6,
            bpm_confidence: 0.7,
            key: None,
            key_confidence: 0.0,
            lufs: -10.0,
            energy: -12.0,
            brightness_hz: 2000.0,
            beats_s: vec![],
            downbeat_phase: 0,
            boundaries_s: vec![0.0, 30.0],
            section_energy: vec![0.3, 0.6],
            features: None,
        }
    }

    #[test]
    fn the_view_carries_no_path_and_no_features() {
        let t = Template::for_test("my song.flac", analysis());
        let v = serde_json::to_value(view(&t, "lofi")).unwrap();
        let text = v.to_string();
        assert!(!text.contains("chroma") && !text.contains("melody") && !text.contains('/'), "{text}");
        assert_eq!(v["file_name"], "my song.flac");
        assert_eq!(v["checkable"], false);
    }

    #[test]
    fn the_cache_keeps_the_newest() {
        for i in 0..(KEEP + 2) {
            let mut t = Template::for_test("x.wav", analysis());
            t.token = format!("tok{i}");
            remember(t);
        }
        assert!(get("tok0").is_none());
        assert!(get(&format!("tok{}", KEEP + 1)).is_some());
    }

    #[test]
    fn aac_family_is_converted_first() {
        assert!(needs_conversion(Path::new("/a/b.M4A")));
        assert!(needs_conversion(Path::new("x.aac")));
        assert!(!needs_conversion(Path::new("x.wav")));
        assert!(!needs_conversion(Path::new("x.mp3")));
        assert!(!needs_conversion(Path::new("noext")));
    }

    #[test]
    fn sha256_of_a_file() {
        let p = std::env::temp_dir().join(format!("ir-music-sha-{}", std::process::id()));
        std::fs::write(&p, b"abc").unwrap();
        assert_eq!(sha256_file(&p).unwrap(), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        let _ = std::fs::remove_file(&p);
    }
}
