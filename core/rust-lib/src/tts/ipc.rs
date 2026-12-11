//! Tauri commands for `vorlesen`. Rendering calls the network or `say` and
//! takes seconds, so every command that renders runs on the blocking pool.

use super::engine::EngineId;
use super::lang::TtsLang;
use super::{TtsConfig, TtsPlan};
use crate::db::DbHandle;
use serde::Serialize;
use tauri::{AppHandle, Emitter, State};

pub const STATE_EVENT: &str = "tts-state";

#[derive(Debug, Clone, Serialize)]
pub struct TtsState {
    /// "rendering", "playing" or "idle".
    pub state: &'static str,
    pub engine: Option<EngineId>,
    pub note: Option<String>,
    pub error: Option<String>,
}

fn emit(app: &AppHandle, state: &'static str, engine: Option<EngineId>, note: Option<String>, error: Option<String>) {
    let _ = app.emit(STATE_EVENT, TtsState { state, engine, note, error });
}

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> Result<T, String> + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| e.to_string())?
}

/// The typed text, or the clipboard when nothing was typed.
fn source(text: &str) -> (String, &'static str) {
    if !text.trim().is_empty() {
        return (text.to_string(), "text");
    }
    use clipboard_rs::{Clipboard, ClipboardContext};
    let clip = ClipboardContext::new().ok().and_then(|c| c.get_text().ok()).unwrap_or_default();
    (clip, "clipboard")
}

/// `lang` = the language `vorlesen --de` / `--en` forces ("de" / "en");
/// absent or anything else = detect per paragraph.
fn prepare(db: &DbHandle, text: &str, lang: Option<&str>) -> super::Prepared {
    let (input, src) = source(text);
    let cfg = TtsConfig::load(db);
    // The key is only read when the cloud could be used.
    let key = if cfg.engine == "local" { None } else { super::openai_key() };
    super::prepare_forced(
        &input,
        src,
        cfg,
        key,
        &super::installed_voices(),
        TtsLang::from_app(crate::i18n::current()),
        lang.and_then(TtsLang::from_code),
        super::ffmpeg_path().is_some(),
    )
}

#[tauri::command]
pub async fn tts_prepare(db: State<'_, DbHandle>, text: String, lang: Option<String>) -> Result<TtsPlan, String> {
    let db = (*db).clone();
    blocking(move || Ok(prepare(&db, &text, lang.as_deref()).plan)).await
}

#[derive(Serialize)]
pub struct PlayOutcome {
    pub engine: EngineId,
    pub note: Option<String>,
}

/// Render (or reuse) and play. A running playback is replaced.
#[tauri::command]
pub async fn tts_play(
    app: AppHandle,
    db: State<'_, DbHandle>,
    text: String,
    lang: Option<String>,
) -> Result<PlayOutcome, String> {
    let db = (*db).clone();
    super::stop();
    emit(&app, "rendering", None, None, None);
    let a = app.clone();
    let result = blocking(move || {
        let p = prepare(&db, &text, lang.as_deref());
        let r = super::render(&p)?;
        let end = a.clone();
        super::play(&r.path, move || emit(&end, "idle", None, None, None))?;
        Ok(PlayOutcome { engine: r.engine, note: r.note })
    })
    .await;
    match &result {
        Ok(o) => emit(&app, "playing", Some(o.engine), o.note.clone(), None),
        Err(e) => emit(&app, "idle", None, None, Some(e.clone())),
    }
    result
}

#[tauri::command]
pub fn tts_stop(app: AppHandle) {
    super::stop();
    emit(&app, "idle", None, None, None);
}

#[tauri::command]
pub fn tts_status() -> bool {
    super::is_playing()
}

#[derive(Serialize)]
pub struct SaveOutcome {
    pub path: String,
    pub engine: EngineId,
    pub note: Option<String>,
}

/// Render and save as `format` ("m4a" | "mp3") in Downloads, shown in Finder.
#[tauri::command]
pub async fn tts_save(
    db: State<'_, DbHandle>,
    text: String,
    format: String,
    lang: Option<String>,
) -> Result<SaveOutcome, String> {
    let db = (*db).clone();
    blocking(move || {
        if !matches!(format.as_str(), "m4a" | "mp3") {
            return Err("tts.err.format".into());
        }
        let p = prepare(&db, &text, lang.as_deref());
        let r = super::render(&p)?;
        let dir = dirs::download_dir().ok_or("tts.err.write")?;
        let stamp = chrono::Local::now().format("%Y%m%d-%H%M").to_string();
        let joined: String = p.segments.iter().map(|s| s.text.as_str()).collect::<Vec<_>>().join(" ");
        let out = super::target_path(&dir, &super::file_stem(&joined, &stamp), &format);
        super::convert(&r, &format, &out)?;
        #[cfg(target_os = "macos")]
        let _ = std::process::Command::new("/usr/bin/open").arg("-R").arg(&out).spawn();
        Ok(SaveOutcome { path: out.display().to_string(), engine: r.engine, note: r.note })
    })
    .await
}

#[tauri::command]
pub fn get_tts_config(db: State<'_, DbHandle>) -> TtsConfig {
    TtsConfig::load(&db)
}

#[tauri::command]
pub fn set_tts_config(db: State<'_, DbHandle>, config: TtsConfig) -> Result<TtsConfig, String> {
    config.save(&db)?;
    Ok(TtsConfig::load(&db))
}

#[derive(Serialize)]
pub struct VoiceList {
    pub de: Vec<super::voices::Voice>,
    pub en: Vec<super::voices::Voice>,
    pub cloud: Vec<&'static str>,
    pub key_present: bool,
    pub ffmpeg: bool,
}

#[tauri::command]
pub async fn tts_voices() -> Result<VoiceList, String> {
    blocking(|| {
        let all = super::installed_voices();
        let of = |l: TtsLang| all.iter().filter(|v| v.lang() == Some(l)).cloned().collect::<Vec<_>>();
        Ok(VoiceList {
            de: of(TtsLang::De),
            en: of(TtsLang::En),
            cloud: super::engine::OPENAI_VOICES.to_vec(),
            key_present: super::openai_key().is_some(),
            ffmpeg: super::ffmpeg_path().is_some(),
        })
    })
    .await
}

/// System Settings → Accessibility → Spoken Content, where better voices
/// are downloaded.
#[tauri::command]
pub fn tts_open_voice_settings() -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("/usr/bin/open")
            .arg("x-apple.systempreferences:com.apple.preference.universalaccess?SpokenContent")
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}
