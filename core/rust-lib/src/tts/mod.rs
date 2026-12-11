//! `vorlesen` — read a text aloud and save it as M4A or MP3.
//!
//! Text preparation (`text`), language detection (`lang`), voice choice
//! (`voices`), audio joining (`audio`) and the engines (`engine`) are pure or
//! behind traits and tested. This file holds the settings, the plan the panel
//! shows, the render cache, saving and playback; `ipc` the Tauri commands.
//! Reference: docs/tts.md.

pub mod audio;
pub mod engine;
pub mod ipc;
pub mod lang;
pub mod text;
pub mod voices;

use crate::db::DbHandle;
use crate::settings;
use engine::{AudioKind, EngineId};
use lang::TtsLang;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::Child;
use std::sync::Mutex;
use text::Segment;

/// gpt-4o-mini-tts: about $0.015 per minute of audio (OpenAI pricing,
/// checked 2026-12). Only for the estimate in the panel.
pub const PRICE_USD_PER_MINUTE: f32 = 0.015;
/// Spoken characters per second at speed 1.0 (both languages, roughly).
pub const CHARS_PER_SECOND: f32 = 14.0;
/// Texts longer than this are refused — about an hour of audio.
pub const MAX_CHARS: usize = 60_000;
/// Rendered files kept in the cache.
const CACHE_KEEP: usize = 8;

pub const DEFAULT_VOICE_DE: &str = "nova";
pub const DEFAULT_VOICE_EN: &str = "alloy";

// ── Settings ─────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TtsConfig {
    /// "auto" (cloud when an OpenAI key is stored), "local" or "cloud".
    pub engine: String,
    pub cloud_voice_de: String,
    pub cloud_voice_en: String,
    /// Empty = the best installed voice.
    pub local_voice_de: String,
    pub local_voice_en: String,
    /// 0.5–2.0.
    pub speed: f32,
    /// "m4a" or "mp3" — what Enter-saving and the panel's first button use.
    pub format: String,
}

impl Default for TtsConfig {
    fn default() -> Self {
        Self {
            engine: "auto".into(),
            cloud_voice_de: DEFAULT_VOICE_DE.into(),
            cloud_voice_en: DEFAULT_VOICE_EN.into(),
            local_voice_de: String::new(),
            local_voice_en: String::new(),
            speed: 1.0,
            format: "m4a".into(),
        }
    }
}

impl TtsConfig {
    pub fn normalized(mut self) -> Self {
        if !matches!(self.engine.as_str(), "auto" | "local" | "cloud") {
            self.engine = "auto".into();
        }
        if !engine::OPENAI_VOICES.contains(&self.cloud_voice_de.as_str()) {
            self.cloud_voice_de = DEFAULT_VOICE_DE.into();
        }
        if !engine::OPENAI_VOICES.contains(&self.cloud_voice_en.as_str()) {
            self.cloud_voice_en = DEFAULT_VOICE_EN.into();
        }
        self.local_voice_de = self.local_voice_de.trim().to_string();
        self.local_voice_en = self.local_voice_en.trim().to_string();
        self.speed = if self.speed.is_finite() { (self.speed * 20.0).round() / 20.0 } else { 1.0 };
        self.speed = self.speed.clamp(0.5, 2.0);
        if !matches!(self.format.as_str(), "m4a" | "mp3") {
            self.format = "m4a".into();
        }
        self
    }

    pub fn load(db: &DbHandle) -> Self {
        let g = |k: &str| settings::get(db, k).ok().flatten();
        let d = Self::default();
        Self {
            engine: g("tts.engine").unwrap_or(d.engine),
            cloud_voice_de: g("tts.cloud_voice_de").unwrap_or(d.cloud_voice_de),
            cloud_voice_en: g("tts.cloud_voice_en").unwrap_or(d.cloud_voice_en),
            local_voice_de: g("tts.local_voice_de").unwrap_or(d.local_voice_de),
            local_voice_en: g("tts.local_voice_en").unwrap_or(d.local_voice_en),
            speed: g("tts.speed").and_then(|s| s.parse().ok()).unwrap_or(d.speed),
            format: g("tts.format").unwrap_or(d.format),
        }
        .normalized()
    }

    pub fn save(&self, db: &DbHandle) -> Result<(), String> {
        let c = self.clone().normalized();
        for (k, v) in [
            ("tts.engine", c.engine.clone()),
            ("tts.cloud_voice_de", c.cloud_voice_de.clone()),
            ("tts.cloud_voice_en", c.cloud_voice_en.clone()),
            ("tts.local_voice_de", c.local_voice_de.clone()),
            ("tts.local_voice_en", c.local_voice_en.clone()),
            ("tts.speed", format!("{}", c.speed)),
            ("tts.format", c.format.clone()),
        ] {
            settings::set(db, k, &v).map_err(|e| e.to_string())?;
        }
        Ok(())
    }
}

/// Which engine runs, and a note when the setting can't be honoured.
pub fn choose_engine(setting: &str, key_present: bool) -> (EngineId, Option<&'static str>) {
    match (setting, key_present) {
        ("local", _) => (EngineId::Local, None),
        (_, true) => (EngineId::Cloud, None),
        ("cloud", false) => (EngineId::Local, Some("tts.err.no_key")),
        _ => (EngineId::Local, None),
    }
}

pub fn openai_key() -> Option<String> {
    crate::ai_tasks::provider::get_key(crate::ai_tasks::provider::ProviderId::OpenAi)
}

// ── Plan (what the panel shows) ──────────────────────────────────────────────

#[derive(Debug, Clone, Serialize)]
pub struct SegmentInfo {
    pub lang: TtsLang,
    pub chars: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct TtsPlan {
    /// "text" (typed), "clipboard" or "none".
    pub source: String,
    /// Start of the cleaned text, for the panel.
    pub preview: String,
    pub chars: usize,
    pub too_long: bool,
    pub segments: Vec<SegmentInfo>,
    pub langs: Vec<TtsLang>,
    pub engine: EngineId,
    pub engine_note: Option<String>,
    /// Voice per language actually used (local: the `say` name; cloud: the
    /// OpenAI voice).
    pub voice_de: Option<String>,
    pub voice_en: Option<String>,
    pub est_secs: f32,
    /// Only for the cloud engine.
    pub cost_usd: Option<f32>,
    pub mp3_available: bool,
    /// Languages read locally without a Premium/Enhanced voice.
    pub missing_quality: Vec<TtsLang>,
    pub key_present: bool,
    pub speed: f32,
    pub format: String,
    /// Set when `vorlesen --de` / `--en` forced one language for the whole
    /// text (no detection).
    pub forced: Option<TtsLang>,
}

pub fn estimate_secs(chars: usize, speed: f32) -> f32 {
    chars as f32 / CHARS_PER_SECOND / speed.clamp(0.5, 2.0)
}

pub fn estimate_cost(secs: f32) -> f32 {
    secs / 60.0 * PRICE_USD_PER_MINUTE
}

pub struct Prepared {
    pub plan: TtsPlan,
    pub segments: Vec<Segment>,
    pub local: engine::LocalEngine,
    pub cfg: TtsConfig,
    pub key: Option<String>,
}

/// Everything except the audio: segments, engine, voices, estimate. `voices`
/// is the parsed `say -v ?` list (empty off macOS). Without a forced
/// language — what the tests use; the app goes through `prepare_forced`.
#[cfg(test)]
pub fn prepare_with(
    input: &str,
    source: &str,
    cfg: TtsConfig,
    key: Option<String>,
    voices: &[voices::Voice],
    fallback: TtsLang,
    ffmpeg: bool,
) -> Prepared {
    prepare_forced(input, source, cfg, key, voices, fallback, None, ffmpeg)
}

/// `prepare_with` with an optional forced language: the whole text is read
/// in it, so both engines pick that language's voice (local: the `say`
/// voice; cloud: the OpenAI voice and its instructions).
#[allow(clippy::too_many_arguments)]
pub fn prepare_forced(
    input: &str,
    source: &str,
    cfg: TtsConfig,
    key: Option<String>,
    voices: &[voices::Voice],
    fallback: TtsLang,
    forced: Option<TtsLang>,
    ffmpeg: bool,
) -> Prepared {
    let segments = text::plan_with(input, fallback, forced, text::MAX_CHUNK, text::link_word);
    let chars: usize = segments.iter().map(|s| s.text.chars().count()).sum();
    let mut langs: Vec<TtsLang> = Vec::new();
    for s in &segments {
        if !langs.contains(&s.lang) {
            langs.push(s.lang);
        }
    }
    let (engine, note) = choose_engine(&cfg.engine, key.is_some());
    let local = engine::LocalEngine {
        voice_de: voices::pick(voices, TtsLang::De, &cfg.local_voice_de).cloned(),
        voice_en: voices::pick(voices, TtsLang::En, &cfg.local_voice_en).cloned(),
        speed: cfg.speed,
    };
    let voice_for = |l: TtsLang| -> Option<String> {
        if !langs.contains(&l) {
            return None;
        }
        match engine {
            EngineId::Cloud => Some(match l {
                TtsLang::De => cfg.cloud_voice_de.clone(),
                TtsLang::En => cfg.cloud_voice_en.clone(),
            }),
            EngineId::Local => match l {
                TtsLang::De => local.voice_de.as_ref(),
                TtsLang::En => local.voice_en.as_ref(),
            }
            .map(|v| v.name.clone()),
        }
    };
    let est = estimate_secs(chars, cfg.speed);
    let joined: String = segments.iter().map(|s| s.text.as_str()).collect::<Vec<_>>().join(" ");
    let preview: String = joined.chars().take(400).collect();
    let plan = TtsPlan {
        source: if segments.is_empty() { "none".into() } else { source.into() },
        preview,
        chars,
        too_long: chars > MAX_CHARS,
        segments: segments.iter().map(|s| SegmentInfo { lang: s.lang, chars: s.text.chars().count() }).collect(),
        voice_de: voice_for(TtsLang::De),
        voice_en: voice_for(TtsLang::En),
        missing_quality: if engine == EngineId::Local {
            langs.iter().copied().filter(|l| !voices::has_quality_voice(voices, *l)).collect()
        } else {
            vec![]
        },
        langs,
        engine,
        engine_note: note.map(str::to_string),
        est_secs: est,
        cost_usd: (engine == EngineId::Cloud).then(|| estimate_cost(est)),
        // Cloud renders MP3 itself; local needs ffmpeg.
        mp3_available: engine == EngineId::Cloud || ffmpeg,
        key_present: key.is_some(),
        speed: cfg.speed,
        format: cfg.format.clone(),
        forced,
    };
    Prepared { plan, segments, local, cfg, key }
}

// ── System bits ──────────────────────────────────────────────────────────────

pub fn installed_voices() -> Vec<voices::Voice> {
    if !cfg!(target_os = "macos") {
        return vec![];
    }
    std::process::Command::new("/usr/bin/say")
        .args(["-v", "?"])
        .output()
        .ok()
        .map(|o| voices::parse_say_voices(&String::from_utf8_lossy(&o.stdout)))
        .unwrap_or_default()
}

pub fn ffmpeg_path() -> Option<PathBuf> {
    ["/opt/homebrew/bin/ffmpeg", "/usr/local/bin/ffmpeg", "/usr/bin/ffmpeg"]
        .into_iter()
        .map(PathBuf::from)
        .find(|p| p.is_file())
}

fn cache_dir() -> PathBuf {
    let d = dirs::cache_dir().unwrap_or_else(std::env::temp_dir).join("InspectorRust").join("tts");
    let _ = std::fs::create_dir_all(&d);
    d
}

/// One cache name per text + engine + voices + speed.
pub fn cache_key(segs: &[Segment], engine: EngineId, voices: &[&str], speed: f32) -> String {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    h.update(format!("{engine:?}|{speed}|{}", voices.join(",")));
    for s in segs {
        h.update(s.lang.code());
        h.update([0]);
        h.update(s.text.as_bytes());
        h.update([0]);
    }
    h.finalize().iter().take(12).map(|b| format!("{b:02x}")).collect()
}

fn prune_cache(dir: &Path) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut files: Vec<(std::time::SystemTime, PathBuf)> = rd
        .flatten()
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .filter(|(_, p)| matches!(p.extension().and_then(|e| e.to_str()), Some("mp3" | "wav")))
        .collect();
    files.sort_by_key(|f| std::cmp::Reverse(f.0));
    for (_, p) in files.into_iter().skip(CACHE_KEEP) {
        let _ = std::fs::remove_file(p);
    }
}

/// Render (or reuse) the audio for a prepared text.
pub fn render(p: &Prepared) -> Result<engine::Rendered, String> {
    if p.segments.is_empty() {
        return Err("tts.err.empty".into());
    }
    if p.plan.too_long {
        return Err("tts.err.too_long".into());
    }
    let dir = cache_dir();
    let transport = engine::UreqTransport;
    let cloud = match (p.plan.engine, &p.key) {
        (EngineId::Cloud, Some(k)) => Some(engine::CloudEngine {
            key: k.clone(),
            voice_de: p.cfg.cloud_voice_de.clone(),
            voice_en: p.cfg.cloud_voice_en.clone(),
            speed: p.cfg.speed,
            transport: &transport,
        }),
        _ => None,
    };
    let names = [p.plan.voice_de.as_deref().unwrap_or(""), p.plan.voice_en.as_deref().unwrap_or("")];
    // A cached file for the wanted engine is reused; a cloud plan that fell
    // back last time renders again (the cloud may work now).
    let key = cache_key(&p.segments, p.plan.engine, &names, p.cfg.speed);
    let ext = if p.plan.engine == EngineId::Cloud { "mp3" } else { "wav" };
    let cached = dir.join(format!("{key}.{ext}"));
    if cached.is_file() {
        let _ = filetime_touch(&cached);
        return Ok(engine::Rendered {
            kind: if ext == "mp3" { AudioKind::Mp3 } else { AudioKind::Wav },
            path: cached,
            engine: p.plan.engine,
            note: p.plan.engine_note.clone(),
        });
    }
    let stem = dir.join(&key);
    let primary = cloud.as_ref().map(|c| c as &dyn engine::TtsEngine);
    let mut r = engine::render(primary, &p.local, &p.segments, &stem)?;
    if r.note.is_none() {
        r.note = p.plan.engine_note.clone();
    }
    prune_cache(&dir);
    Ok(r)
}

fn filetime_touch(p: &Path) -> std::io::Result<()> {
    std::fs::File::options().append(true).open(p)?.set_modified(std::time::SystemTime::now())
}

// ── Saving ───────────────────────────────────────────────────────────────────

/// The first words of the text as a file name, plus the time.
pub fn file_stem(text: &str, stamp: &str) -> String {
    let mut words: Vec<String> = Vec::new();
    let mut len = 0;
    for w in text.split_whitespace() {
        let clean: String = w.chars().filter(|c| c.is_alphanumeric()).collect();
        if clean.is_empty() {
            continue;
        }
        if len + clean.chars().count() > 40 || words.len() == 5 {
            break;
        }
        len += clean.chars().count() + 1;
        words.push(clean);
    }
    if words.is_empty() {
        format!("vorlesen-{stamp}")
    } else {
        format!("{}-{stamp}", words.join("-"))
    }
}

/// Where a new file goes — never over an existing one.
pub fn target_path(dir: &Path, stem: &str, ext: &str) -> PathBuf {
    crate::cheatsheet::free_name(dir, stem, ext, |p| p.exists())
}

/// Convert `r` into `format` at `out`.
pub fn convert(r: &engine::Rendered, format: &str, out: &Path) -> Result<(), String> {
    let status = match (format, r.kind) {
        ("mp3", AudioKind::Mp3) => {
            std::fs::copy(&r.path, out).map_err(|_| "tts.err.write".to_string())?;
            return Ok(());
        }
        ("mp3", AudioKind::Wav) => {
            let ff = ffmpeg_path().ok_or("tts.err.no_ffmpeg")?;
            std::process::Command::new(ff)
                .args(["-nostdin", "-loglevel", "error", "-y", "-i"])
                .arg(&r.path)
                .args(["-codec:a", "libmp3lame", "-q:a", "3"])
                .arg(out)
                .status()
        }
        ("m4a", _) => std::process::Command::new("/usr/bin/afconvert")
            .args(["-f", "m4af", "-d", "aac@44100", "-b", "128000"])
            .arg(&r.path)
            .arg(out)
            .status(),
        _ => return Err("tts.err.format".into()),
    };
    match status {
        Ok(s) if s.success() && out.is_file() => Ok(()),
        _ => {
            let _ = std::fs::remove_file(out);
            Err("tts.err.convert".into())
        }
    }
}

// ── Playback ─────────────────────────────────────────────────────────────────

static PLAYER: Mutex<Option<(u64, Child)>> = Mutex::new(None);
static PLAY_GEN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

pub fn is_playing() -> bool {
    let mut g = PLAYER.lock().unwrap_or_else(|e| e.into_inner());
    match g.as_mut() {
        Some((_, c)) => matches!(c.try_wait(), Ok(None)),
        None => false,
    }
}

/// Stop what plays (no-op when nothing does).
pub fn stop() {
    if let Some((_, mut c)) = PLAYER.lock().unwrap_or_else(|e| e.into_inner()).take() {
        let _ = c.kill();
        let _ = c.wait();
    }
}

/// Play `path` with `afplay`; `on_end` runs when it finishes on its own (not
/// after a stop or a newer playback).
pub fn play(path: &Path, on_end: impl FnOnce() + Send + 'static) -> Result<(), String> {
    stop();
    let child = std::process::Command::new("/usr/bin/afplay")
        .arg(path)
        .spawn()
        .map_err(|_| "tts.err.play".to_string())?;
    let gen = PLAY_GEN.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
    *PLAYER.lock().unwrap_or_else(|e| e.into_inner()) = Some((gen, child));
    std::thread::Builder::new()
        .name("ir-tts-play".into())
        .spawn(move || loop {
            std::thread::sleep(std::time::Duration::from_millis(200));
            let mut g = PLAYER.lock().unwrap_or_else(|e| e.into_inner());
            match g.as_mut() {
                Some((gn, c)) if *gn == gen => {
                    if !matches!(c.try_wait(), Ok(None)) {
                        *g = None;
                        drop(g);
                        on_end();
                        return;
                    }
                }
                // Stopped, or replaced by a newer playback.
                _ => return,
            }
        })
        .map_err(|_| "tts.err.play".to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn real_voices() -> Vec<voices::Voice> {
        voices::parse_say_voices(include_str!("fixtures/say-voices.txt"))
    }

    #[test]
    fn engine_choice() {
        assert_eq!(choose_engine("auto", true), (EngineId::Cloud, None));
        assert_eq!(choose_engine("auto", false), (EngineId::Local, None));
        assert_eq!(choose_engine("local", true), (EngineId::Local, None));
        assert_eq!(choose_engine("cloud", true), (EngineId::Cloud, None));
        assert_eq!(choose_engine("cloud", false), (EngineId::Local, Some("tts.err.no_key")));
    }

    #[test]
    fn config_is_normalized() {
        let c = TtsConfig {
            engine: "x".into(),
            cloud_voice_de: "bogus".into(),
            cloud_voice_en: "nova".into(),
            local_voice_de: "  Anna ".into(),
            local_voice_en: String::new(),
            speed: 9.0,
            format: "flac".into(),
        }
        .normalized();
        assert_eq!(c.engine, "auto");
        assert_eq!(c.cloud_voice_de, DEFAULT_VOICE_DE);
        assert_eq!(c.cloud_voice_en, "nova");
        assert_eq!(c.local_voice_de, "Anna");
        assert_eq!(c.speed, 2.0);
        assert_eq!(c.format, "m4a");
        assert_eq!(TtsConfig { speed: f32::NAN, ..TtsConfig::default() }.normalized().speed, 1.0);
    }

    #[test]
    fn config_round_trips_through_settings() {
        let db: DbHandle = std::sync::Arc::new(parking_lot::Mutex::new(rusqlite::Connection::open_in_memory().unwrap()));
        settings::init_table(&db).unwrap();
        assert_eq!(TtsConfig::load(&db), TtsConfig::default());
        let c = TtsConfig { engine: "local".into(), speed: 1.25, format: "mp3".into(), ..TtsConfig::default() };
        c.save(&db).unwrap();
        assert_eq!(TtsConfig::load(&db), c);
    }

    #[test]
    fn plan_for_a_local_mixed_text() {
        let text = "Das ist ein deutscher Absatz, der nicht kurz ist.\n\nThis is an English paragraph and it is long enough.";
        let p = prepare_with(text, "text", TtsConfig::default(), None, &real_voices(), TtsLang::De, false);
        assert_eq!(p.plan.engine, EngineId::Local);
        assert_eq!(p.plan.langs, vec![TtsLang::De, TtsLang::En]);
        assert!(p.plan.voice_de.as_deref().unwrap().starts_with("Anna"));
        assert!(p.plan.voice_en.is_some());
        assert_eq!(p.plan.cost_usd, None);
        assert!(!p.plan.mp3_available, "local MP3 needs ffmpeg");
        assert_eq!(p.plan.missing_quality, vec![TtsLang::De, TtsLang::En]);
        assert_eq!(p.plan.source, "text");
    }

    #[test]
    fn a_forced_language_picks_that_voice_on_both_engines() {
        let text = "Das ist ein deutscher Absatz, der nicht kurz ist.\n\nThis is an English paragraph and it is long enough.";
        // Local: German text forced to English → only the English `say` voice.
        let p = prepare_forced(text, "text", TtsConfig::default(), None, &real_voices(), TtsLang::De, Some(TtsLang::En), false);
        assert_eq!(p.plan.engine, EngineId::Local);
        assert_eq!(p.plan.forced, Some(TtsLang::En));
        assert_eq!(p.plan.langs, vec![TtsLang::En]);
        assert!(p.segments.iter().all(|s| s.lang == TtsLang::En));
        assert_eq!(p.plan.voice_de, None);
        assert_eq!(p.plan.voice_en.as_deref(), p.local.voice_en.as_ref().map(|v| v.name.as_str()));
        assert!(p.plan.voice_en.is_some());
        // Cloud: forced German → the German OpenAI voice and German instructions for every piece.
        let p = prepare_forced(text, "text", TtsConfig::default(), Some("k".into()), &[], TtsLang::En, Some(TtsLang::De), false);
        assert_eq!(p.plan.engine, EngineId::Cloud);
        assert_eq!(p.plan.langs, vec![TtsLang::De]);
        assert_eq!(p.plan.voice_de.as_deref(), Some(DEFAULT_VOICE_DE));
        assert_eq!(p.plan.voice_en, None);
        for seg in &p.segments {
            let req = engine::speech_request("k", &p.cfg.cloud_voice_de, seg, 1.0);
            assert!(req.body["instructions"].as_str().unwrap().contains("Hochdeutsch"));
        }
        // No flag: detection as before, nothing marked forced.
        let p = prepare_with(text, "text", TtsConfig::default(), None, &real_voices(), TtsLang::De, false);
        assert_eq!(p.plan.forced, None);
        assert_eq!(p.plan.langs, vec![TtsLang::De, TtsLang::En]);
    }

    #[test]
    fn plan_for_the_cloud_has_a_cost_and_mp3() {
        let text = "Hallo, das ist ein Test.".repeat(10);
        let p = prepare_with(&text, "clipboard", TtsConfig::default(), Some("k".into()), &[], TtsLang::De, false);
        assert_eq!(p.plan.engine, EngineId::Cloud);
        assert_eq!(p.plan.voice_de.as_deref(), Some(DEFAULT_VOICE_DE));
        assert_eq!(p.plan.voice_en, None);
        assert!(p.plan.cost_usd.unwrap() > 0.0);
        assert!(p.plan.mp3_available);
        assert!(p.plan.missing_quality.is_empty());
    }

    #[test]
    fn empty_text_plans_nothing() {
        let p = prepare_with("```\ncode\n```", "clipboard", TtsConfig::default(), None, &[], TtsLang::De, true);
        assert_eq!(p.plan.source, "none");
        assert!(render(&p).is_err());
    }

    #[test]
    fn estimates() {
        assert!((estimate_secs(1400, 1.0) - 100.0).abs() < 0.01);
        assert!((estimate_secs(1400, 2.0) - 50.0).abs() < 0.01);
        assert!((estimate_cost(60.0) - PRICE_USD_PER_MINUTE).abs() < 1e-6);
    }

    #[test]
    fn file_names_never_overwrite() {
        assert_eq!(file_stem("Hallo, Welt! Das ist ein langer Text hier.", "20261210-1200"), "Hallo-Welt-Das-ist-ein-20261210-1200");
        assert_eq!(file_stem("   ", "t"), "vorlesen-t");
        let dir = std::env::temp_dir().join(format!("ir-tts-names-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let first = target_path(&dir, "a", "m4a");
        assert_eq!(first, dir.join("a.m4a"));
        std::fs::write(&first, b"x").unwrap();
        assert_eq!(target_path(&dir, "a", "m4a"), dir.join("a 2.m4a"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn cache_keys_change_with_engine_voice_and_speed() {
        let segs = vec![Segment { lang: TtsLang::De, text: "Hallo".into() }];
        let a = cache_key(&segs, EngineId::Local, &["Anna", ""], 1.0);
        assert_ne!(a, cache_key(&segs, EngineId::Cloud, &["Anna", ""], 1.0));
        assert_ne!(a, cache_key(&segs, EngineId::Local, &["Petra", ""], 1.0));
        assert_ne!(a, cache_key(&segs, EngineId::Local, &["Anna", ""], 1.5));
        assert_eq!(a, cache_key(&segs, EngineId::Local, &["Anna", ""], 1.0));
    }

    /// Live: local synthesis DE + EN into the scratchpad (no playback).
    /// `IR_TTS_OUT=<dir> cargo test -p inspector-rust-core --lib tts_live -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn tts_live_local() {
        let out = PathBuf::from(std::env::var("IR_TTS_OUT").unwrap_or_else(|_| std::env::temp_dir().display().to_string()));
        let text = "Das ist ein Test der deutschen Stimme. Sie liest zum Beispiel diesen Satz.\n\nThis is a test of the English voice, e.g. this sentence.";
        let cfg = TtsConfig { engine: "local".into(), ..TtsConfig::default() };
        let p = prepare_with(text, "text", cfg, None, &installed_voices(), TtsLang::De, ffmpeg_path().is_some());
        println!("plan: {:?} de={:?} en={:?}", p.plan.langs, p.plan.voice_de, p.plan.voice_en);
        let r = render(&p).expect("render");
        assert_eq!(r.engine, EngineId::Local);
        let m4a = out.join("tts-live.m4a");
        let _ = std::fs::remove_file(&m4a);
        convert(&r, "m4a", &m4a).expect("m4a");
        println!("wrote {}", m4a.display());
        if ffmpeg_path().is_some() {
            let mp3 = out.join("tts-live.mp3");
            let _ = std::fs::remove_file(&mp3);
            convert(&r, "mp3", &mp3).expect("mp3");
            println!("wrote {}", mp3.display());
        }
    }

    /// Live cloud: only with a stored OpenAI key; skipped otherwise. Never
    /// prints the key.
    #[test]
    #[ignore]
    fn tts_live_cloud() {
        let Some(key) = openai_key() else {
            println!("no OpenAI key stored — skipped");
            return;
        };
        let out = PathBuf::from(std::env::var("IR_TTS_OUT").unwrap_or_else(|_| std::env::temp_dir().display().to_string()));
        let text = "Hallo, das ist ein kurzer Test.\n\nHello, this is a short test.";
        let cfg = TtsConfig { engine: "cloud".into(), ..TtsConfig::default() };
        let p = prepare_with(text, "text", cfg, Some(key), &installed_voices(), TtsLang::De, true);
        let r = render(&p).expect("render");
        println!("engine {:?} note {:?}", r.engine, r.note);
        let m4a = out.join("tts-cloud.m4a");
        let _ = std::fs::remove_file(&m4a);
        convert(&r, "m4a", &m4a).expect("m4a");
        println!("wrote {}", m4a.display());
    }
}
