//! Tauri commands for `music`. Every command that touches the disk, the
//! network or a child process runs on the blocking pool. The IPCs exist on
//! every platform and answer `music.unsupported` off Apple Silicon.

use super::setup::{self, Control, Layout, SetupProgress, Step};
use super::{export, library, queue};
use music_protocol::{GenerateJob, Key};
use serde::{Deserialize, Serialize};
use std::sync::atomic::Ordering;
use std::sync::Mutex;
use crate::db::DbHandle;
use tauri::{AppHandle, Emitter, Manager};

pub const SETUP_EVENT: &str = "music-setup";

static CONTROL: Control = Control::new();
/// The running setup's last progress (`None` = none running) and the last
/// failure (kept until the next start).
static RUNNING: Mutex<Option<SetupProgress>> = Mutex::new(None);
static LAST_ERROR: Mutex<Option<String>> = Mutex::new(None);

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum SetupStatus {
    Ready,
    Missing { plan: Vec<Step>, need_bytes: u64, download_bytes: u64 },
    Running { progress: SetupProgress },
    Failed { error: String, message: String, plan: Vec<Step>, need_bytes: u64, download_bytes: u64 },
}

#[derive(Debug, Clone, Serialize)]
pub struct MusicStatus {
    pub supported: bool,
    pub setup: Option<SetupStatus>,
    pub free_bytes: Option<u64>,
    /// 1 normal, 2 warn, 4 critical.
    pub pressure: Option<u8>,
    /// Bytes the start needs free on top of the plan.
    pub reserve_bytes: u64,
    /// Used space (settings): environment and weights.
    pub env_bytes: u64,
    pub weights_bytes: u64,
    /// Bytes in `music/library` (settings only).
    pub library_bytes: u64,
    /// Last job's speed: seconds per second of music beyond the fixed cost
    /// per variant (`job::VARIANT_OVERHEAD_S`), and its model load time.
    pub last_slope: Option<f32>,
    pub last_load_s: Option<f32>,
    pub variant_overhead_s: f32,
}

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> Result<T, String> + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| e.to_string())?
}

fn layout() -> Result<Layout, String> {
    if !super::supported() {
        return Err("music.unsupported".into());
    }
    Layout::current().ok_or_else(|| "music.no_data_dir".into())
}

fn status_now(with_sizes: bool) -> MusicStatus {
    let free = super::free_bytes();
    let mut st = MusicStatus {
        supported: super::supported(),
        setup: None,
        free_bytes: free,
        pressure: super::pressure(),
        reserve_bytes: super::MIN_FREE_RESERVE,
        env_bytes: 0,
        weights_bytes: 0,
        library_bytes: 0,
        last_slope: None,
        last_load_s: None,
        variant_overhead_s: super::job::VARIANT_OVERHEAD_S,
    };
    let Ok(l) = layout() else { return st };
    if with_sizes {
        st.library_bytes = setup::dir_size(&l.root.join("library"));
        st.env_bytes = setup::dir_size(&l.root.join("env")) + setup::dir_size(&l.root.join("python"));
        st.weights_bytes = setup::dir_size(&l.checkpoints);
    }
    if let Some(p) = RUNNING.lock().ok().and_then(|g| g.clone()) {
        st.setup = Some(SetupStatus::Running { progress: p });
        return st;
    }
    let plan = setup::SetupPlan::from_probe(&setup::inspect(&l));
    let need = setup::space_needed(&plan);
    let dl = setup::download_needed(&plan);
    let failed = LAST_ERROR.lock().ok().and_then(|g| g.clone());
    st.setup = Some(match (plan.is_empty(), failed) {
        (true, _) => SetupStatus::Ready,
        (false, Some(error)) => SetupStatus::Failed {
            message: super::user_error(&error),
            error,
            plan,
            need_bytes: need,
            download_bytes: dl,
        },
        (false, None) => SetupStatus::Missing { plan, need_bytes: need, download_bytes: dl },
    });
    st
}

/// `with_sizes` walks the environment and weights folders (settings only).
#[tauri::command]
pub async fn music_status(app: AppHandle, with_sizes: Option<bool>) -> Result<MusicStatus, String> {
    let db = app.try_state::<DbHandle>().map(|s| s.inner().clone());
    blocking(move || {
        let mut st = status_now(with_sizes.unwrap_or(false));
        let read = |key: &str| {
            db.as_ref()
                .and_then(|db| crate::settings::get(db, key).ok().flatten())
                .and_then(|v| v.parse::<f32>().ok())
                .filter(|v| v.is_finite() && *v > 0.0)
        };
        st.last_slope = read(queue::SLOPE_KEY);
        st.last_load_s = read(queue::LOAD_KEY);
        Ok(st)
    })
    .await
}

/// Starts the setup in the background (`music-setup` events). Refuses while
/// one runs or when the disk is too full.
#[tauri::command]
pub async fn music_setup_start(app: AppHandle) -> Result<(), String> {
    blocking(move || {
        let l = layout()?;
        let mut running = RUNNING.lock().map_err(|_| "music.busy".to_string())?;
        if running.is_some() {
            return Err("music.busy".into());
        }
        let plan = setup::SetupPlan::from_probe(&setup::inspect(&l));
        if plan.is_empty() {
            return Ok(());
        }
        let free = super::free_bytes().unwrap_or(u64::MAX);
        if !setup::may_start(&plan, free) {
            return Err("music.disk_low".into());
        }
        CONTROL.cancel.store(false, Ordering::SeqCst);
        if let Ok(mut e) = LAST_ERROR.lock() {
            *e = None;
        }
        let first = SetupProgress {
            step: plan[0].id().into(),
            steps: plan.len() as u32,
            state: "running".into(),
            ..Default::default()
        };
        *running = Some(first);
        drop(running);
        std::thread::Builder::new()
            .name("ir-music-setup".into())
            .spawn(move || {
                let mut last_emit = std::time::Instant::now() - std::time::Duration::from_secs(1);
                let mut on = |p: SetupProgress| {
                    if let Ok(mut g) = RUNNING.lock() {
                        *g = Some(p.clone());
                    }
                    // Throttle byte progress; a step start always passes.
                    if p.done == 0 || last_emit.elapsed() > std::time::Duration::from_millis(150) {
                        last_emit = std::time::Instant::now();
                        let _ = app.emit(SETUP_EVENT, &p);
                    }
                };
                let result = setup::run(&l, &plan, &CONTROL, &mut on);
                let mut end = RUNNING.lock().ok().and_then(|g| g.clone()).unwrap_or_default();
                match &result {
                    Ok(()) => end.state = "done".into(),
                    Err(e) if e == "music.cancelled" => end.state = "cancelled".into(),
                    Err(e) => {
                        end.state = "failed".into();
                        end.error = Some(super::user_error(e));
                        if let Ok(mut g) = LAST_ERROR.lock() {
                            *g = Some(e.clone());
                        }
                        tracing::warn!("music setup failed at {}: {e}", end.step);
                    }
                }
                if let Ok(mut g) = RUNNING.lock() {
                    *g = None;
                }
                let _ = app.emit(SETUP_EVENT, &end);
            })
            .map_err(|_| "music.spawn_failed".to_string())?;
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn music_setup_cancel() -> Result<(), String> {
    blocking(|| {
        CONTROL.cancel.store(true, Ordering::SeqCst);
        CONTROL.stop_child();
        Ok(())
    })
    .await
}

/// Is a setup running (it starts uv and Python processes of its own)?
pub fn setup_running() -> bool {
    RUNNING.lock().map(|g| g.is_some()).unwrap_or(true)
}

fn refuse_while_running() -> Result<(), String> {
    if RUNNING.lock().map(|g| g.is_some()).unwrap_or(true) || queue::is_running() {
        return Err("music.busy".into());
    }
    Ok(())
}

/// Removes `music/{env,python,bin,src,cache}` — never weights or the library.
#[tauri::command]
pub async fn music_env_remove() -> Result<(), String> {
    blocking(|| {
        refuse_while_running()?;
        setup::remove_env(&layout()?)
    })
    .await
}

#[tauri::command]
pub async fn music_weights_remove() -> Result<(), String> {
    blocking(|| {
        refuse_while_running()?;
        setup::remove_weights(&layout()?)
    })
    .await
}

// ---------------------------------------------------------------------------
// Generation
// ---------------------------------------------------------------------------

/// What the panel asks for. The app adds the job id and the seeds.
#[derive(Debug, Clone, Deserialize)]
pub struct GenerateRequest {
    pub caption: String,
    pub bpm: Option<u16>,
    pub key: Option<Key>,
    pub time_signature: Option<u8>,
    pub duration_s: f32,
    /// 2–4; ignored when `seeds` is given.
    pub variants: Option<u8>,
    /// Fixed seeds ("same seeds again"); random otherwise.
    pub seeds: Option<Vec<u32>>,
    /// `text` (default), `like` or `meta`.
    #[serde(default)]
    pub mode: Option<String>,
    /// The token `music_analyze` returned (file modes only). The template
    /// itself stays in the app — the generate process gets only the job.
    #[serde(default)]
    pub template: Option<String>,
}

/// `text`, `like` or `meta` — anything else is refused.
pub fn request_mode(req: &GenerateRequest) -> Result<&'static str, &'static str> {
    match req.mode.as_deref().unwrap_or("text") {
        "text" => Ok("text"),
        "like" => Ok("like"),
        "meta" => Ok("meta"),
        _ => Err("music.bad_mode"),
    }
}

/// The job for a request (validated). `seed` supplies random seeds.
pub fn build_job(req: &GenerateRequest, job_id: String, mut seed: impl FnMut() -> u32) -> Result<GenerateJob, &'static str> {
    let seeds = match &req.seeds {
        Some(s) => s.clone(),
        None => {
            let n = req.variants.unwrap_or(music_protocol::MIN_VARIANTS as u8) as usize;
            (0..n).map(|_| seed()).collect()
        }
    };
    let job = GenerateJob {
        job_id,
        caption: req.caption.trim().to_string(),
        bpm: req.bpm,
        key: req.key,
        time_signature: req.time_signature.unwrap_or(4),
        duration_s: req.duration_s,
        seeds,
        steps: music_protocol::STEPS,
    };
    job.validate()?;
    Ok(job)
}

/// `m20261211-140322-a3f9`: sortable, path-safe.
pub fn new_job_id(now: chrono::DateTime<chrono::Local>, rnd: u16) -> String {
    format!("m{}-{rnd:04x}", now.format("%Y%m%d-%H%M%S"))
}

/// A random seed in ACE-Step's int range.
fn random_seed() -> u32 {
    rand::random::<u32>() >> 1
}

#[tauri::command]
pub async fn music_generate(app: AppHandle, req: GenerateRequest) -> Result<String, String> {
    blocking(move || {
        let l = layout()?;
        if !setup_ready(&l) {
            return Err("music.not_set_up".into());
        }
        let mode = request_mode(&req).map_err(str::to_string)?;
        let template = match (mode, req.template.as_deref()) {
            ("text", None) => None,
            ("text", Some(_)) => return Err("music.bad_mode".into()),
            (_, Some(token)) => Some(super::template::get(token).ok_or_else(|| "music.no_template".to_string())?),
            (_, None) => return Err("music.no_template".into()),
        };
        let job = build_job(&req, new_job_id(chrono::Local::now(), rand::random::<u16>()), random_seed)
            .map_err(str::to_string)?;
        let check = super::guards::may_start(
            super::free_bytes().unwrap_or(u64::MAX),
            super::pressure(),
            crate::transcribe_client::is_busy(),
            setup_running(),
        );
        queue::enqueue(&app, job, mode, template, check)
    })
    .await
}

fn setup_ready(l: &Layout) -> bool {
    setup::SetupPlan::from_probe(&setup::inspect(l)).is_empty()
}

#[tauri::command]
pub async fn music_cancel(job_id: String) -> Result<(), String> {
    blocking(move || queue::cancel(&job_id)).await
}

#[tauri::command]
pub async fn music_jobs() -> Result<queue::JobsView, String> {
    blocking(|| Ok(queue::snapshot())).await
}

static ANALYZE: Control = Control::new();
static ANALYZING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Measures a template (file modes) and keeps it for `music_generate`.
/// Returns what the panel may see: numbers, sections and the captions built
/// from them — never the path back, never the features. One analysis at a
/// time; refused while a generation runs (it would compete for memory).
#[tauri::command]
pub async fn music_analyze(path: String, style: Option<String>) -> Result<super::template::TemplateView, String> {
    blocking(move || {
        if !super::supported() {
            return Err("music.unsupported".into());
        }
        let l = layout()?;
        if !setup_ready(&l) {
            return Err("music.not_set_up".into());
        }
        if queue::is_running() {
            return Err("music.busy".into());
        }
        let p = crate::path_arg::expand_user(path.trim(), dirs::home_dir().as_deref());
        if !p.is_absolute() || !p.is_file() {
            return Err("music.template_unreadable".into());
        }
        if ANALYZING.swap(true, Ordering::SeqCst) {
            return Err("music.busy".into());
        }
        ANALYZE.cancel.store(false, Ordering::SeqCst);
        let r = super::template::load(&l, &p, &ANALYZE);
        ANALYZING.store(false, Ordering::SeqCst);
        let t = r?;
        Ok(super::template::view(&t, style.as_deref().unwrap_or("")))
    })
    .await
}

#[tauri::command]
pub async fn music_analyze_cancel() -> Result<(), String> {
    blocking(|| {
        ANALYZE.cancel.store(true, Ordering::SeqCst);
        ANALYZE.stop_child_now();
        Ok(())
    })
    .await
}

fn db_of(app: &AppHandle) -> Result<DbHandle, String> {
    app.try_state::<DbHandle>().map(|s| s.inner().clone()).ok_or_else(|| "music.library_failed".to_string())
}

#[tauri::command]
pub async fn music_library(app: AppHandle, limit: Option<usize>) -> Result<Vec<library::LibraryRow>, String> {
    let db = db_of(&app)?;
    blocking(move || {
        let l = layout()?;
        let lib = l.root.join("library");
        let conn = db.lock();
        let mut rows = library::list(&conn, limit.unwrap_or(200).min(2000)).map_err(|_| "music.library_failed".to_string())?;
        for r in &mut rows {
            if let Some(d) = library::job_dir(&lib, &r.job_id) {
                let p = d.join(&r.file);
                r.path = p.is_file().then(|| p.to_string_lossy().into_owned());
            }
        }
        Ok(rows)
    })
    .await
}

#[tauri::command]
pub async fn music_library_delete(app: AppHandle, job_id: String) -> Result<(), String> {
    let db = db_of(&app)?;
    blocking(move || {
        let l = layout()?;
        if queue::snapshot().running.is_some_and(|j| j.id == job_id) {
            return Err("music.busy".into());
        }
        let conn = db.lock();
        library::delete_job(&conn, &l.root.join("library"), &job_id)
    })
    .await
}

#[tauri::command]
pub async fn music_library_star(app: AppHandle, job_id: String, on: bool) -> Result<(), String> {
    let db = db_of(&app)?;
    blocking(move || {
        if !library::valid_job_id(&job_id) {
            return Err("music.bad_job_id".into());
        }
        let conn = db.lock();
        library::set_starred(&conn, &job_id, on).map(|_| ()).map_err(|_| "music.library_failed".to_string())
    })
    .await
}

// ---------------------------------------------------------------------------
// Export (stage 4)
// ---------------------------------------------------------------------------

/// What the export menu may offer on this Mac.
#[derive(Debug, Clone, Serialize)]
pub struct ExportInfo {
    pub ffmpeg: bool,
    pub mp3: bool,
    pub loop_bars: Vec<u32>,
    pub xfade_ms: u32,
    pub target_lufs: f64,
    pub ceiling_dbtp: f64,
}

/// ffmpeg and whether it has `libmp3lame` (asked once per run).
fn tools() -> export::Tools {
    static MP3: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    let ffmpeg = crate::ffmpeg_util::ffmpeg_path();
    let mp3 = ffmpeg.as_ref().is_some_and(|f| {
        *MP3.get_or_init(|| {
            std::process::Command::new(f)
                .args(["-hide_banner", "-encoders"])
                .stdin(std::process::Stdio::null())
                .output()
                .map(|o| export::has_encoder(&String::from_utf8_lossy(&o.stdout), "libmp3lame"))
                .unwrap_or(false)
        })
    });
    export::Tools { ffmpeg, mp3 }
}

#[tauri::command]
pub async fn music_export_info() -> Result<ExportInfo, String> {
    blocking(|| {
        let t = tools();
        Ok(ExportInfo {
            ffmpeg: t.ffmpeg.is_some(),
            mp3: t.mp3,
            loop_bars: super::loops::LOOP_BARS.to_vec(),
            xfade_ms: super::loops::XFADE_MS,
            target_lufs: super::loudness::TARGET_LUFS,
            ceiling_dbtp: super::loudness::CEILING_DBTP,
        })
    })
    .await
}

/// A stored variant and its WAV.
fn variant_of(db: &DbHandle, l: &Layout, job_id: &str, variant: u8) -> Result<(library::LibraryRow, std::path::PathBuf), String> {
    let dir = library::job_dir(&l.root.join("library"), job_id).ok_or_else(|| "music.bad_job_id".to_string())?;
    let row = {
        let conn = db.lock();
        library::get(&conn, job_id, variant).map_err(|_| "music.library_failed".to_string())?
    }
    .ok_or_else(|| "music.no_variant".to_string())?;
    let wav = dir.join(&row.file);
    if row.file.contains('/') || !wav.is_file() {
        return Err("music.no_variant".into());
    }
    Ok((row, wav))
}

static GRID: Control = Control::new();
static GRIDDING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static EXPORTING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The bar grid of a variant: its own beats, measured once by an analyze
/// helper (no model) and kept in the library row.
fn grid_for(db: &DbHandle, l: &Layout, row: &library::LibraryRow, wav: &std::path::Path) -> Result<export::LoopGrid, String> {
    let pcm = super::wav_io::read(wav).map_err(str::to_string)?;
    let cached = library::beats(&db.lock(), &row.job_id, row.variant);
    let beats = match cached {
        Some(b) => b,
        None => {
            if queue::is_running() {
                return Err("music.busy".into());
            }
            if GRIDDING.swap(true, Ordering::SeqCst) {
                return Err("music.busy".into());
            }
            GRID.cancel.store(false, Ordering::SeqCst);
            let r = super::template::analyze_file(l, wav, false, row.bpm.map(f32::from), &GRID);
            GRIDDING.store(false, Ordering::SeqCst);
            let a = r?;
            let b = library::Beats { bpm: a.bpm, beats_s: a.beats_s, downbeat_phase: a.downbeat_phase };
            let _ = library::set_beats(&db.lock(), &row.job_id, row.variant, &b);
            b
        }
    };
    export::grid_of(&beats, row.bpm, pcm.duration_s(), pcm.rate).map_err(str::to_string)
}

#[tauri::command]
pub async fn music_loop_grid(app: AppHandle, job_id: String, variant: u8) -> Result<export::LoopGrid, String> {
    let db = db_of(&app)?;
    blocking(move || {
        let l = layout()?;
        let (row, wav) = variant_of(&db, &l, &job_id, variant)?;
        grid_for(&db, &l, &row, &wav)
    })
    .await
}

#[derive(Debug, Clone, Serialize)]
pub struct ExportResult {
    pub file: String,
    pub path: String,
    pub receipt: String,
    pub report: Option<String>,
    /// The report could not be written (the audio and receipt were).
    pub report_error: Option<String>,
    pub achieved_lufs: Option<f64>,
    pub true_peak_dbtp: f64,
}

/// Exports a variant into `~/Downloads` (never overwriting) and reveals it.
/// Every path goes through `export::export_variant`, whose first statement
/// is the similarity gate.
#[tauri::command]
pub async fn music_export(app: AppHandle, req: export::ExportRequest) -> Result<ExportResult, String> {
    let db = db_of(&app)?;
    let app2 = app.clone();
    blocking(move || {
        if EXPORTING.swap(true, Ordering::SeqCst) {
            return Err("music.busy".into());
        }
        let r = (|| {
            let l = layout()?;
            let (row, wav) = variant_of(&db, &l, &req.job_id, req.variant)?;
            let grid = match req.loop_ {
                Some(_) if row.mode == "text" || export::export_allowed(&row.mode, row.similarity.as_ref()).is_ok() => {
                    Some(grid_for(&db, &l, &row, &wav)?)
                }
                _ => None,
            };
            let out = dirs::download_dir().ok_or_else(|| "music.no_downloads".to_string())?;
            let scratch = super::template::Scratch::named(&l, "export")?;
            let now = chrono::Local::now().fixed_offset();
            let w = export::export_variant(&row, &wav, &req, grid.as_ref(), &out, &scratch.0, &tools(), now)?;
            let mut report = None;
            let mut report_error = None;
            if let Some((dest, html)) = w.report {
                let ext = dest.extension().and_then(|e| e.to_str()).unwrap_or("html").to_string();
                let tmp = scratch.0.join(format!("report.{ext}"));
                match crate::commands::write_report(&app2, html, &tmp)
                    .and_then(|_| crate::transcribe_out::move_new(&tmp, &dest))
                {
                    Ok(()) => report = Some(dest.to_string_lossy().into_owned()),
                    Err(e) => {
                        tracing::warn!("music receipt report failed: {e}");
                        report_error = Some(super::user_error("music.report_failed"));
                    }
                }
            }
            crate::commands::reveal_in_file_manager(&w.audio);
            Ok(ExportResult {
                file: w.audio.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
                path: w.audio.to_string_lossy().into_owned(),
                receipt: w.receipt_path.to_string_lossy().into_owned(),
                report,
                report_error,
                achieved_lufs: w.receipt.loudness.achieved_lufs,
                true_peak_dbtp: w.receipt.loudness.true_peak_dbtp,
            })
        })();
        EXPORTING.store(false, Ordering::SeqCst);
        r
    })
    .await
}

/// "Same seed again" from the library: the stored job's exact parameters as
/// a new job. A file-mode job gets its template back from the stored
/// analysis (numbers and features, never audio) so its variants are checked
/// again.
#[tauri::command]
pub async fn music_again(app: AppHandle, job_id: String) -> Result<String, String> {
    let db = db_of(&app)?;
    blocking(move || {
        let l = layout()?;
        if !setup_ready(&l) {
            return Err("music.not_set_up".into());
        }
        if !library::valid_job_id(&job_id) {
            return Err("music.bad_job_id".into());
        }
        let (rows, stored) = {
            let conn = db.lock();
            let rows = library::job_rows(&conn, &job_id).map_err(|_| "music.library_failed".to_string())?;
            let stored = library::template_of(&conn, &job_id).map_err(|_| "music.library_failed".to_string())?;
            (rows, stored)
        };
        let mode: &'static str = match rows.first().map(|r| r.mode.as_str()) {
            Some("text") => "text",
            Some("like") => "like",
            Some("meta") => "meta",
            _ => return Err("music.no_job".into()),
        };
        let template = if mode == "text" {
            None
        } else {
            let (name, sha, json) = stored.ok_or_else(|| "music.no_template".to_string())?;
            let analysis: music_protocol::Analysis = serde_json::from_str(&json).map_err(|_| "music.no_template".to_string())?;
            let token = format!("t{:016x}", rand::random::<u64>());
            Some(super::template::remember(super::template::Template::new(token, name, sha, analysis)))
        };
        let job = library::same_seed_job(&rows, new_job_id(chrono::Local::now(), rand::random::<u16>())).map_err(str::to_string)?;
        let check = super::guards::may_start(
            super::free_bytes().unwrap_or(u64::MAX),
            super::pressure(),
            crate::transcribe_client::is_busy(),
            setup_running(),
        );
        queue::enqueue(&app, job, mode, template, check)
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn req() -> GenerateRequest {
        GenerateRequest {
            caption: "  deep house, warm  ".into(),
            bpm: Some(122),
            key: Some(Key::AMinor),
            time_signature: None,
            duration_s: 30.0,
            variants: Some(3),
            seeds: None,
            mode: None,
            template: None,
        }
    }

    #[test]
    fn only_three_modes_exist() {
        let mut r = req();
        assert_eq!(request_mode(&r), Ok("text"));
        for m in ["like", "meta", "text"] {
            r.mode = Some(m.into());
            assert_eq!(request_mode(&r), Ok(m));
        }
        r.mode = Some("cover".into());
        assert_eq!(request_mode(&r), Err("music.bad_mode"));
    }

    #[test]
    fn a_request_becomes_a_validated_job_with_random_seeds() {
        let mut n = 0;
        let j = build_job(&req(), "m1".into(), || {
            n += 1;
            n * 10
        })
        .unwrap();
        assert_eq!(j.seeds, [10, 20, 30]);
        assert_eq!(j.caption, "deep house, warm");
        assert_eq!(j.time_signature, 4);
        assert_eq!(j.steps, music_protocol::STEPS);
    }

    #[test]
    fn fixed_seeds_win_and_bad_requests_are_refused() {
        let mut r = req();
        r.seeds = Some(vec![7, 8]);
        assert_eq!(build_job(&r, "m1".into(), || 1).unwrap().seeds, [7, 8]);
        let mut r = req();
        r.variants = Some(5);
        assert_eq!(build_job(&r, "m1".into(), || 1), Err("music.bad_variants"));
        let mut r = req();
        r.caption = "   ".into();
        assert_eq!(build_job(&r, "m1".into(), || 1), Err("music.bad_caption"));
        let mut r = req();
        r.duration_s = 151.0;
        assert_eq!(build_job(&r, "m1".into(), || 1), Err("music.bad_duration"));
    }

    #[test]
    fn job_ids_are_path_safe_and_sortable() {
        use chrono::TimeZone;
        let t = chrono::Local.with_ymd_and_hms(2026, 12, 11, 14, 3, 22).unwrap();
        let id = new_job_id(t, 0xa3f9);
        assert_eq!(id, "m20261211-140322-a3f9");
        assert!(library::valid_job_id(&id));
    }

    #[test]
    fn status_serialises_with_a_state_tag() {
        let s = SetupStatus::Missing { plan: vec![Step::Uv, Step::Probe], need_bytes: 1, download_bytes: 2 };
        let v = serde_json::to_value(s).unwrap();
        assert_eq!(v["state"], "missing");
        assert_eq!(v["plan"][0]["step"], "uv");
        let r = serde_json::to_value(SetupStatus::Ready).unwrap();
        assert_eq!(r["state"], "ready");
    }
}
