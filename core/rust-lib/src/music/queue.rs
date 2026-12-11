//! The generation queue: one job at a time (a job peaks at ~11.5 GB on a
//! 16 GB Mac), at most `MAX_WAITING` waiting, FIFO, one worker thread
//! `ir-music`. The worker checks the start guards, starts one helper process
//! per job (the process exit frees the model), watches disk and footprint
//! every 0.5 s while it runs, stores finished variants in the library and
//! emits `music-progress` (throttled ~8/s) and `music-done`.
//!
//! File modes ("like"/"meta"): after the generate process has ended, every
//! finished variant is measured by an analyze helper (on the template's tempo
//! grid) and compared with the template's features (`similarity.rs`). The
//! template's path is never part of the job and never reaches the generate
//! process — the job carries only the analysed numbers (`Job::check`).

use super::guards;
use super::job::{Exit, Job, JobState, VariantState};
use super::library;
use super::setup::{Control, Layout};
use crate::db::DbHandle;
use music_protocol::{Event, GenerateJob};
use serde::Serialize;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};

pub const MAX_WAITING: usize = 3;
pub const PROGRESS_EVENT: &str = "music-progress";
pub const DONE_EVENT: &str = "music-done";
/// Finished jobs kept for reconnecting (`music_jobs`).
pub const KEEP_RECENT: usize = 5;
/// Settings keys of the last job's speed (seconds per second of music beyond
/// the fixed cost per variant) and model load time — local to this Mac.
pub const SLOPE_KEY: &str = "musicgen.last_slope";
pub const LOAD_KEY: &str = "musicgen.last_load_s";

#[derive(Default)]
struct State {
    running: Option<Job>,
    waiting: VecDeque<Job>,
    recent: VecDeque<Job>,
    worker: bool,
}

static STATE: Mutex<State> =
    Mutex::new(State { running: None, waiting: VecDeque::new(), recent: VecDeque::new(), worker: false });
static WAKE: Condvar = Condvar::new();
static CONTROL: Control = Control::new();
static ABORT: Mutex<Option<&'static str>> = Mutex::new(None);
static APP: OnceLock<AppHandle> = OnceLock::new();

#[derive(Debug, Clone, Serialize)]
pub struct JobsView {
    pub running: Option<Job>,
    pub waiting: Vec<Job>,
    pub recent: Vec<Job>,
}

/// May one more job join? `busy` = something runs or waits already.
pub fn admit(waiting: usize, busy: bool) -> Result<(), &'static str> {
    if busy && waiting >= MAX_WAITING {
        return Err("music.queue_full");
    }
    Ok(())
}

pub fn is_running() -> bool {
    STATE.lock().map(|s| s.running.is_some()).unwrap_or(true)
}

pub fn snapshot() -> JobsView {
    let s = STATE.lock().unwrap_or_else(|p| p.into_inner());
    JobsView {
        running: s.running.clone(),
        waiting: s.waiting.iter().cloned().collect(),
        recent: s.recent.iter().cloned().collect(),
    }
}

fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

/// Queues a validated job. Refuses at once when it could not start right now
/// (so the panel can say why) or the queue is full.
pub fn enqueue(
    app: &AppHandle,
    job: GenerateJob,
    mode: &str,
    template: Option<Arc<super::template::Template>>,
    start_check: Result<(), &'static str>,
) -> Result<String, String> {
    job.validate().map_err(str::to_string)?;
    if (mode == "text") != template.is_none() {
        return Err("music.no_template".into());
    }
    let _ = APP.set(app.clone());
    let mut s = STATE.lock().map_err(|_| "music.busy".to_string())?;
    let busy = s.running.is_some() || !s.waiting.is_empty();
    admit(s.waiting.len(), busy).map_err(str::to_string)?;
    if !busy {
        start_check.map_err(str::to_string)?;
    }
    let id = job.job_id.clone();
    let mut queued = Job::new(job, mode, now_ms());
    if let Some(t) = template {
        queued = queued.with_template(t);
    }
    s.waiting.push_back(queued);
    if !s.worker {
        s.worker = true;
        std::thread::Builder::new()
            .name("ir-music".into())
            .spawn(worker)
            .map_err(|_| "music.spawn_failed".to_string())?;
    }
    drop(s);
    WAKE.notify_all();
    Ok(id)
}

/// Cancels a waiting job at once, or stops the running one.
pub fn cancel(job_id: &str) -> Result<(), String> {
    let mut s = STATE.lock().map_err(|_| "music.busy".to_string())?;
    if let Some(pos) = s.waiting.iter().position(|j| j.id == job_id) {
        let mut j = s.waiting.remove(pos).expect("position is valid");
        j.finish(Exit::Cancelled, now_ms());
        push_recent(&mut s, j.clone());
        drop(s);
        emit(DONE_EVENT, &j);
        return Ok(());
    }
    if s.running.as_ref().is_some_and(|j| j.id == job_id) {
        drop(s);
        CONTROL.cancel.store(true, Ordering::SeqCst);
        std::thread::spawn(|| CONTROL.stop_child());
        return Ok(());
    }
    Err("music.no_job".into())
}

fn push_recent(s: &mut State, j: Job) {
    s.recent.retain(|r| r.id != j.id);
    s.recent.push_front(j);
    s.recent.truncate(KEEP_RECENT);
}

fn emit(name: &str, job: &Job) {
    if let Some(app) = APP.get() {
        let _ = app.emit(name, job);
    }
}

fn worker() {
    loop {
        let mut job = {
            let mut s = STATE.lock().unwrap_or_else(|p| p.into_inner());
            while s.waiting.is_empty() {
                s = WAKE.wait(s).unwrap_or_else(|p| p.into_inner());
            }
            let mut j = s.waiting.pop_front().expect("not empty");
            j.start(now_ms());
            s.running = Some(j.clone());
            j
        };
        run_job(&mut job);
        let mut s = STATE.lock().unwrap_or_else(|p| p.into_inner());
        s.running = None;
        push_recent(&mut s, job);
    }
}

fn set_running(job: &Job) {
    if let Ok(mut s) = STATE.lock() {
        s.running = Some(job.clone());
    }
}

fn fail(job: &mut Job, e: &str) {
    job.finish(Exit::Failed(e.to_string()), now_ms());
    job.message = Some(super::user_error(e));
    set_running(job);
    emit(DONE_EVENT, job);
}

fn run_job(job: &mut Job) {
    let Some(app) = APP.get().cloned() else { return };
    let check = guards::may_start(
        super::free_bytes().unwrap_or(u64::MAX),
        super::pressure(),
        crate::transcribe_client::is_busy(),
        super::ipc::setup_running(),
    );
    if let Err(e) = check {
        return fail(job, e);
    }
    let Some(l) = Layout::current() else { return fail(job, "music.no_data_dir") };
    let library_dir = l.root.join("library");
    let Some(dir) = library::job_dir(&library_dir, &job.id) else { return fail(job, "music.bad_job_id") };
    if std::fs::create_dir_all(&dir).is_err() {
        return fail(job, "music.library_failed");
    }
    CONTROL.cancel.store(false, Ordering::SeqCst);
    if let Ok(mut a) = ABORT.lock() {
        *a = None;
    }
    let running = match super::client::spawn_generate(&l, &job.job, &dir, &CONTROL) {
        Ok(r) => r,
        Err(e) => {
            let _ = std::fs::remove_dir_all(&dir);
            return fail(job, &e);
        }
    };
    let pid = running.child.id() as i32;
    let alive = Arc::new(AtomicBool::new(true));
    spawn_watchdog(pid, alive.clone());
    let db = app.try_state::<DbHandle>().map(|s| s.inner().clone());

    let mut last_emit = Instant::now() - Duration::from_secs(1);
    let mut last_phase = None;
    let mut ended_ok = false;
    while let Ok(ev) = running.events.recv() {
        let final_ev = matches!(ev, Event::Done | Event::Error { .. });
        if matches!(ev, Event::Done) {
            ended_ok = true;
        }
        job.apply(&ev, now_ms());
        if let Event::Variant { index, .. } = &ev {
            if let Some(v) = job.variants.get_mut(*index as usize) {
                if let Some(f) = &v.file {
                    v.path = Some(dir.join(f).to_string_lossy().into_owned());
                }
            }
            if let (Some(db), Some(v)) = (&db, job.variants.get(*index as usize)) {
                store_variant(db, job, v);
            }
        }
        set_running(job);
        let force = final_ev || matches!(ev, Event::Variant { .. }) || job.phase != last_phase;
        if force || last_emit.elapsed() >= Duration::from_millis(125) {
            last_emit = Instant::now();
            last_phase = job.phase;
            emit(PROGRESS_EVENT, job);
        }
        if final_ev {
            break;
        }
    }
    let mut child = running.child;
    // The helper exits right after its last event; a hung one is stopped.
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        match child.try_wait() {
            Ok(Some(_)) | Err(_) => break,
            Ok(None) if Instant::now() > deadline => {
                CONTROL.stop_child_now();
                let _ = child.wait();
                break;
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(50)),
        }
    }
    CONTROL.child.store(0, Ordering::SeqCst);
    alive.store(false, Ordering::SeqCst);

    let abort = ABORT.lock().ok().and_then(|a| *a);
    let exit = exit_of(CONTROL.cancelled(), abort, ended_ok);
    job.finish(exit, now_ms());
    if let Some(e) = &job.error {
        job.message = Some(super::user_error(e));
    }
    clean_job_dir(&dir, job);
    if job.check.is_some() && !CONTROL.cancelled() {
        check_variants(&l, job, &dir, db.as_ref());
    }
    if job.variants.iter().all(|v| v.state != VariantState::Done) {
        let _ = std::fs::remove_dir_all(&dir);
    }
    if let Some(db) = &db {
        if let Some(slope) = job.slope() {
            let _ = crate::settings::set(db, SLOPE_KEY, &format!("{slope:.3}"));
        }
        if let Some(ms) = job.load_ms {
            let _ = crate::settings::set(db, LOAD_KEY, &format!("{:.1}", ms as f32 / 1000.0));
        }
        let conn = db.lock();
        for id in library::prune_plan(&library::entries(&conn, &library_dir), library::CAP_BYTES, &job.id) {
            let _ = library::delete_job(&conn, &library_dir, &id);
        }
    }
    set_running(job);
    emit(DONE_EVENT, job);
    toast_if_hidden(&app, job);
}

/// How the run ended: cancel beats a guard, a guard beats the helper's word.
pub fn exit_of(cancelled: bool, abort: Option<&'static str>, ended_ok: bool) -> Exit {
    if cancelled {
        Exit::Cancelled
    } else if let Some(a) = abort {
        Exit::Failed(a.to_string())
    } else if ended_ok {
        Exit::Ok
    } else {
        Exit::Died
    }
}

/// Removes half-written files and the files of variants that did not finish.
fn clean_job_dir(dir: &std::path::Path, job: &Job) {
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            let n = e.file_name().to_string_lossy().into_owned();
            if n.ends_with(".part") {
                let _ = std::fs::remove_file(e.path());
            } else if n == ".cache" {
                // Libraries may drop a cache next to their working dir.
                let _ = std::fs::remove_dir_all(e.path());
            }
        }
    }
    for v in &job.variants {
        if v.state != VariantState::Done {
            let _ = std::fs::remove_file(dir.join(format!("v{}.wav", v.index)));
        }
    }
}

/// The similarity check of a file-mode job: each finished variant is
/// measured on the template's tempo grid and compared with the template. A
/// variant whose check fails keeps `similarity: None` (export refused).
fn check_variants(l: &Layout, job: &mut Job, dir: &std::path::Path, db: Option<&DbHandle>) {
    let Some(t) = job.check.clone() else { return };
    let Some(template) = t.features() else { return };
    job.checking = true;
    job.phase = Some(music_protocol::Phase::Analyze);
    set_running(job);
    emit(PROGRESS_EVENT, job);
    for i in 0..job.variants.len() {
        if CONTROL.cancelled() {
            break;
        }
        let Some(file) = job.variants[i].file.clone().filter(|_| job.variants[i].state == VariantState::Done) else {
            continue;
        };
        let path = dir.join(&file);
        match super::template::analyze_file(l, &path, true, Some(t.analysis.bpm), &CONTROL) {
            Ok(a) => {
                if let Some(f) = a.features.as_ref() {
                    let sim = super::similarity::compare(template, f);
                    if let (Some(db), Ok(json)) = (db, serde_json::to_string(&sim)) {
                        let _ = library::set_similarity(&db.lock(), &job.id, job.variants[i].index, &json);
                    }
                    job.variants[i].similarity = Some(sim);
                }
            }
            Err(e) => tracing::warn!("music: similarity check of v{i} failed ({e})"),
        }
        set_running(job);
        emit(PROGRESS_EVENT, job);
    }
    CONTROL.child.store(0, Ordering::SeqCst);
    job.checking = false;
    job.phase = None;
}

fn store_variant(db: &DbHandle, job: &Job, v: &super::job::VariantRow) {
    let Some(file) = &v.file else { return };
    let analysis_json = job.check.as_ref().and_then(|t| serde_json::to_string(&t.analysis).ok());
    let key = job.job.key.and_then(|k| serde_json::to_value(k).ok()).and_then(|v| v.as_str().map(str::to_string));
    let conn = db.lock();
    let _ = library::insert(
        &conn,
        &library::NewVariant {
            job_id: &job.id,
            created_ms: job.created_ms,
            mode: &job.mode,
            caption: &job.job.caption,
            bpm: job.job.bpm,
            key,
            duration_s: v.duration_s,
            seed: v.seed,
            steps: job.job.steps,
            variant: v.index,
            file,
            gen_ms: v.gen_ms,
            template_name: job.template.as_ref().map(|t| t.file_name.as_str()),
            template_sha256: job.template.as_ref().map(|t| t.sha256.as_str()),
            analysis_json: analysis_json.as_deref(),
        },
    );
}

fn spawn_watchdog(pid: i32, alive: Arc<AtomicBool>) {
    let _ = std::thread::Builder::new().name("ir-music-guard".into()).spawn(move || {
        while alive.load(Ordering::SeqCst) {
            #[cfg(target_os = "macos")]
            let footprint = crate::pulse::macos::footprint_of(pid);
            #[cfg(not(target_os = "macos"))]
            let footprint: Option<u64> = {
                let _ = pid;
                None
            };
            if let Some(reason) = guards::must_abort(super::free_bytes(), footprint) {
                tracing::warn!("music: stopping the helper ({reason})");
                if let Ok(mut a) = ABORT.lock() {
                    *a = Some(reason);
                }
                CONTROL.stop_child();
                return;
            }
            std::thread::sleep(Duration::from_millis(500));
        }
    });
}

fn toast_if_hidden(app: &AppHandle, job: &Job) {
    let visible = app.get_webview_window(crate::hotkey::POPUP_LABEL).and_then(|w| w.is_visible().ok()).unwrap_or(false);
    if visible || job.state == JobState::Cancelled {
        return;
    }
    let ok = job.state == JobState::Done;
    let title = crate::i18n::t(if ok { "music.toast.done" } else { "music.toast.failed" });
    let subtitle = if ok { job.job.caption.chars().take(60).collect() } else { job.message.clone().unwrap_or_default() };
    let t = crate::status_toast::StatusToast { kind: "music".into(), on: ok, title, subtitle };
    let app2 = app.clone();
    let _ = app.run_on_main_thread(move || crate::status_toast::show_passive(&app2, t));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn three_may_wait_behind_a_running_job() {
        assert_eq!(admit(0, false), Ok(()));
        assert_eq!(admit(2, true), Ok(()));
        assert_eq!(admit(3, true), Err("music.queue_full"));
    }

    #[test]
    fn cancel_beats_a_guard_and_a_guard_beats_the_helper() {
        assert_eq!(exit_of(true, Some("music.disk_abort"), true), Exit::Cancelled);
        assert_eq!(exit_of(false, Some("music.disk_abort"), true), Exit::Failed("music.disk_abort".into()));
        assert_eq!(exit_of(false, None, true), Exit::Ok);
        assert_eq!(exit_of(false, None, false), Exit::Died);
    }

    #[test]
    fn half_files_and_unfinished_variants_are_removed() {
        let dir = std::env::temp_dir().join(format!("ir-music-clean-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for n in ["v0.wav", "v1.wav", ".v1.wav.part"] {
            std::fs::write(dir.join(n), b"x").unwrap();
        }
        let g = GenerateJob {
            job_id: "j".into(),
            caption: "c".into(),
            bpm: None,
            key: None,
            time_signature: 4,
            duration_s: 10.0,
            seeds: vec![1, 2],
            steps: music_protocol::STEPS,
        };
        let mut j = Job::new(g, "text", 0);
        j.variants[0].state = VariantState::Done;
        j.variants[1].state = VariantState::Cancelled;
        clean_job_dir(&dir, &j);
        let mut left: Vec<String> =
            std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        left.sort();
        assert_eq!(left, ["v0.wav"]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
