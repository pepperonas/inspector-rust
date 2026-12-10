//! Local audio/video → sibling TXT, selected in Finder or passed explicitly.
//! The files are transcribed one after another by the `ir-transcribe` helper
//! (whisper.cpp on Metal, the model chosen for `meeting`); this module keeps
//! the per-file job the panel shows.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use transcribe_protocol::{Event, Lang};

/// The helper's error when a file job was cancelled.
pub const ERR_FILE_CANCELLED: &str = "transcribe.file_cancelled";
const EXTENSIONS: &[&str] = &[
    "mp4", "mp3", "m4a", "wav", "aac", "flac", "ogg", "opus", "webm", "mov", "mkv", "avi",
];

#[derive(Debug, Default, PartialEq)]
pub struct Args {
    pub path: Option<String>,
    pub language: Option<String>,
    /// `--start` / `--stop`: live dictation from the microphone instead of a file.
    pub live: Option<LiveAction>,
    /// `--song` (`--lyrics`, `--system`): listen to what this Mac plays
    /// instead of the microphone — lyrics from a song. Implies `--start`.
    pub song: bool,
    /// `--room` (`--raum`, or `--song --mic`): a song playing on ANOTHER
    /// device, heard through the microphone. Implies `--song`.
    pub room: bool,
    /// `--format txt|srt|vtt|md` (repeatable, `srt,vtt` too). Empty = TXT.
    pub formats: Vec<crate::transcribe_out::Format>,
    /// `--copy`: the finished text also goes to the clipboard.
    pub copy: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LiveAction {
    Start,
    Stop,
}

/// Preserve literal path spaces/backslashes. Only a quote at a token's start
/// opens a quoted token (an apostrophe in `martin's video.mp4` is literal).
pub fn parse_args(arg: &str) -> Result<Args, String> {
    let mut tokens = Vec::new();
    let mut chars = arg.char_indices().peekable();
    while let Some((start, ch)) = chars.next() {
        if ch.is_whitespace() {
            continue;
        }
        let quoted = ch == '"' || ch == '\'';
        let end = if quoted {
            let mut closing = None;
            for (i, c) in chars.by_ref() {
                if c == ch {
                    closing = Some(i + c.len_utf8());
                    break;
                }
            }
            let end = closing.ok_or("Nicht geschlossenes Anführungszeichen im Pfad")?;
            if chars.peek().is_some_and(|(_, c)| !c.is_whitespace()) {
                return Err("Nach einem zitierten Pfad muss ein Leerzeichen stehen".into());
            }
            end
        } else {
            let mut end = start + ch.len_utf8();
            while let Some(&(i, c)) = chars.peek() {
                if c.is_whitespace() {
                    break;
                }
                chars.next();
                end = i + c.len_utf8();
            }
            end
        };
        tokens.push((start, end, quoted));
    }
    let mut result = Args::default();
    let mut path_tokens = Vec::new();
    let mut language_seen = false;
    let mut flags_done = false;
    let mut mic = false;
    let mut i = 0;
    while i < tokens.len() {
        let (start, end, quoted) = tokens[i];
        let token = &arg[start..end];
        if !quoted && !flags_done && token == "--" {
            flags_done = true;
        } else if !quoted
            && !flags_done
            && (token == "--language" || token == "-l" || token.starts_with("--language="))
        {
            if language_seen {
                return Err(crate::i18n::t("trx.lang_once"));
            }
            language_seen = true;
            let value = if let Some(value) = token.strip_prefix("--language=") {
                value
            } else {
                i += 1;
                let &(s, e, _) = tokens.get(i).ok_or_else(|| crate::i18n::t("trx.lang_missing"))?;
                &arg[s..e]
            };
            let value = value.trim_matches(['"', '\'']).to_lowercase();
            if value.is_empty() || !value.chars().all(|c| c.is_ascii_alphabetic()) {
                return Err(crate::i18n::t("trx.lang_invalid"));
            }
            result.language = Some(value);
        } else if !quoted && !flags_done && (token == "--format" || token.starts_with("--format=")) {
            let value = if let Some(value) = token.strip_prefix("--format=") {
                value
            } else {
                i += 1;
                let &(s, e, _) = tokens.get(i).ok_or_else(|| crate::i18n::t("trx.format_missing"))?;
                &arg[s..e]
            };
            crate::transcribe_out::add_formats(value.trim_matches(['"', '\'']), &mut result.formats)?;
        } else if !quoted && !flags_done && token == "--copy" {
            result.copy = true;
        } else if !quoted && !flags_done && (token == "--start" || token == "--stop") {
            let action = if token == "--start" { LiveAction::Start } else { LiveAction::Stop };
            if result.live.is_some_and(|a| a != action) {
                return Err(crate::i18n::t("trx.live_both"));
            }
            result.live = Some(action);
        } else if !quoted && !flags_done && matches!(token, "--song" | "--lyrics" | "--system") {
            result.song = true;
        } else if !quoted && !flags_done && matches!(token, "--room" | "--raum") {
            result.song = true;
            result.room = true;
        } else if !quoted && !flags_done && token == "--mic" {
            mic = true;
        } else if !quoted && !flags_done && token.starts_with('-') {
            return Err(crate::i18n::tf("trx.unknown_param", &[("token", token)]));
        } else {
            path_tokens.push(i);
        }
        i += 1;
    }
    if let (Some(&first), Some(&last)) = (path_tokens.first(), path_tokens.last()) {
        if path_tokens.len() != last - first + 1 {
            return Err(crate::i18n::t("trx.lang_pos"));
        }
        if path_tokens.len() > 1 && path_tokens.iter().any(|&i| tokens[i].2) {
            return Err(crate::i18n::t("trx.one_path"));
        }
        let path = arg[tokens[first].0..tokens[last].1].to_string();
        if path.trim_matches(['"', '\'']).is_empty() {
            return Err(crate::i18n::t("trx.empty_path"));
        }
        result.path = Some(path);
    }
    // `--mic` only means something together with `--song`: the microphone is
    // already the source of a plain dictation.
    if result.song && mic {
        result.room = true;
    }
    if result.song {
        if result.live == Some(LiveAction::Stop) {
            return Err(crate::i18n::t("trx.song_with_stop"));
        }
        result.live = Some(LiveAction::Start);
    }
    if result.live.is_some() && result.path.is_some() {
        return Err(crate::i18n::t("trx.live_with_path"));
    }
    if result.live.is_some() && (!result.formats.is_empty() || result.copy) {
        // Dictation copies its text anyway and writes no files.
        return Err(crate::i18n::t("trx.file_flags_live"));
    }
    if result.live == Some(LiveAction::Stop) && result.language.is_some() {
        return Err(crate::i18n::t("trx.live_stop_lang"));
    }
    Ok(result)
}

/// One thing to transcribe: a local file, or a video/audio link that yt-dlp
/// fetches first (the results then go to `~/Downloads`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Input {
    File(PathBuf),
    Url(String),
}

/// A link yt-dlp can fetch (the same hosts as the social download), or
/// `None` for anything else. Pure.
pub fn link_of(arg: &str) -> Option<String> {
    let u = arg.trim().trim_matches(['"', '\'']);
    crate::social_dl::detect_platform(u).map(|_| u.to_string())
}

pub(crate) fn supported(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|ext| EXTENSIONS.contains(&ext.to_ascii_lowercase().as_str()))
}

pub fn choose_inputs(
    path: Option<PathBuf>,
    selection: Result<Vec<PathBuf>, String>,
    is_file: impl Fn(&Path) -> bool,
) -> Result<Vec<PathBuf>, String> {
    if let Some(path) = path {
        if !supported(&path) {
            return Err(crate::i18n::tf("trx.unsupported", &[("path", &path.display().to_string())]));
        }
        if !is_file(&path) {
            return Err(crate::i18n::tf("trx.not_found", &[("path", &path.display().to_string())]));
        }
        return Ok(vec![path]);
    }
    let files: Vec<_> = selection?
        .into_iter()
        .filter(|p| supported(p) && is_file(p))
        .collect();
    if files.is_empty() {
        return Err(crate::i18n::t("trx.no_selection"));
    }
    Ok(files)
}

/// Files dropped onto the panel: the audio/video ones that exist, in drop
/// order. Nothing usable is an error that names the formats.
pub fn dropped_inputs(paths: &[String], is_file: impl Fn(&Path) -> bool) -> Result<Vec<Input>, String> {
    let files: Vec<Input> = paths
        .iter()
        .map(PathBuf::from)
        .filter(|p| supported(p) && is_file(p))
        .map(Input::File)
        .collect();
    if files.is_empty() {
        return Err(crate::i18n::t("trx.drop_none"));
    }
    Ok(files)
}

/// The languages the engine transcribes: German, English or automatic.
/// Without `--language` it is German (user decision 2026-11-03); `auto`
/// detects German or English per segment.
pub fn lang_of(language: Option<&str>) -> Result<Lang, String> {
    match language.map(|l| l.trim().to_ascii_lowercase()).as_deref() {
        None | Some("") => Ok(Lang::De),
        Some("auto") => Ok(Lang::Auto),
        Some("de" | "german" | "deutsch" | "ger" | "deu") => Ok(Lang::De),
        Some("en" | "english" | "englisch" | "eng") => Ok(Lang::En),
        Some(_) => Err(crate::i18n::t("trx.lang_de_en")),
    }
}

// ---------------------------------------------------------------------------
// Background job. The worker prints one JSON event per line (model / start /
// progress / done / failed); the state below folds them into a `Job` that the
// preview panel renders per file. The job lives in the backend, so closing the
// overlay never stops it — reopening `transcribe` reconnects via `status()`.
// ---------------------------------------------------------------------------

/// Tauri event carrying the full `Job` snapshot after every change.
pub const PROGRESS_EVENT: &str = "transcribe-progress";
/// Tauri event fired once when a job ends (`DoneEvent`).
pub const DONE_EVENT: &str = "transcribe-done";
/// Error sentinel: a job is already running (the panel just reconnects).
pub const ERR_BUSY: &str = "transcribe.busy";

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FileState {
    Queued,
    Running,
    Done,
    Failed,
    Cancelled,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct FileJob {
    pub path: String,
    pub name: String,
    pub state: FileState,
    /// 0..=1 — frames decoded / frames total, as reported by Whisper.
    pub progress: f64,
    pub output: Option<String>,
    pub language: Option<String>,
    pub error: Option<String>,
    pub started_ms: Option<u64>,
    pub finished_ms: Option<u64>,
    /// The AI is correcting the finished text (v0.285.0).
    pub fixing: bool,
    /// What the AI correction did ("3 passages corrected", "no provider", …).
    pub fix_note: Option<String>,
    /// Audio processed so far / the file's length, in ms (real-time factor
    /// and remaining time in the panel). `total_ms` 0 = unknown.
    pub done_ms: u64,
    pub total_ms: u64,
    /// Every file written for this input (TXT, SRT, VTT, MD).
    pub outputs: Vec<String>,
    /// A format that could not be written ("SRT: …").
    pub out_note: Option<String>,
    /// yt-dlp is fetching the audio of a link.
    pub downloading: bool,
    /// `--copy` put the text in the clipboard.
    pub copied: bool,
    /// The final text, for the copy button — kept out of the 10-per-second
    /// progress events.
    #[serde(skip)]
    pub text: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    /// Worker spawned, Whisper still importing.
    Starting,
    LoadingModel,
    Running,
    Finished,
    Cancelled,
    /// The worker itself failed (Whisper missing, ffmpeg missing, no input…).
    Failed,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct Job {
    pub id: u64,
    pub phase: Phase,
    pub language: Option<String>,
    pub files: Vec<FileJob>,
    pub error: Option<String>,
    pub started_ms: u64,
    pub finished_ms: Option<u64>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct DoneEvent {
    pub id: u64,
    pub ok: bool,
    pub message: String,
}

/// One line of worker output.
#[derive(Debug, serde::Deserialize, PartialEq)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum WorkerEvent {
    Model,
    Start {
        index: usize,
    },
    Progress {
        index: usize,
        done: u64,
        total: u64,
    },
    Done {
        index: usize,
        output: String,
        #[serde(default)]
        language: Option<String>,
    },
    Failed {
        index: usize,
        error: String,
    },
}

/// How the worker process ended.
#[derive(Debug, PartialEq)]
pub enum Exit {
    /// Every file was sent and answered.
    Ok,
    /// The user cancelled.
    Cancelled,
}

impl Job {
    pub fn new(id: u64, paths: &[PathBuf], language: Option<String>, now: u64) -> Self {
        let inputs: Vec<Input> = paths.iter().cloned().map(Input::File).collect();
        Self::for_inputs(id, &inputs, language, now)
    }

    pub fn for_inputs(id: u64, inputs: &[Input], language: Option<String>, now: u64) -> Self {
        Self {
            id,
            phase: Phase::Starting,
            language,
            files: inputs
                .iter()
                .map(|input| FileJob {
                    path: match input {
                        Input::File(p) => p.to_string_lossy().into_owned(),
                        Input::Url(u) => u.clone(),
                    },
                    name: match input {
                        Input::File(p) => p
                            .file_name()
                            .map(|n| n.to_string_lossy().into_owned())
                            .unwrap_or_else(|| p.to_string_lossy().into_owned()),
                        Input::Url(u) => u.clone(),
                    },
                    state: FileState::Queued,
                    progress: 0.0,
                    output: None,
                    language: None,
                    error: None,
                    started_ms: None,
                    finished_ms: None,
                    fixing: false,
                    fix_note: None,
                    done_ms: 0,
                    total_ms: 0,
                    outputs: Vec::new(),
                    out_note: None,
                    downloading: false,
                    copied: false,
                    text: None,
                })
                .collect(),
            error: None,
            started_ms: now,
            finished_ms: None,
        }
    }

    /// A job that never got going (no input, ffmpeg missing, …).
    pub fn failed(id: u64, error: String, now: u64) -> Self {
        let mut job = Self::new(id, &[], None, now);
        job.phase = Phase::Failed;
        job.error = Some(error);
        job.finished_ms = Some(now);
        job
    }

    pub fn is_active(&self) -> bool {
        matches!(
            self.phase,
            Phase::Starting | Phase::LoadingModel | Phase::Running
        )
    }

    /// Fold one worker event in. Out-of-range indices are ignored (a worker
    /// bug must never panic the backend).
    pub fn apply(&mut self, event: WorkerEvent, now: u64) {
        match event {
            WorkerEvent::Model => {
                if self.phase == Phase::Starting {
                    self.phase = Phase::LoadingModel;
                }
            }
            WorkerEvent::Start { index } => {
                self.phase = Phase::Running;
                if let Some(f) = self.files.get_mut(index) {
                    f.state = FileState::Running;
                    f.progress = 0.0;
                    f.started_ms = Some(now);
                }
            }
            WorkerEvent::Progress { index, done, total } => {
                if let Some(f) = self.files.get_mut(index) {
                    f.done_ms = f.done_ms.max(done);
                    f.total_ms = f.total_ms.max(total);
                    if total > 0 {
                        // Never let a stray event move a bar backwards.
                        f.progress = f.progress.max((done as f64 / total as f64).clamp(0.0, 1.0));
                    }
                }
            }
            WorkerEvent::Done {
                index,
                output,
                language,
            } => {
                if let Some(f) = self.files.get_mut(index) {
                    f.state = FileState::Done;
                    f.progress = 1.0;
                    f.done_ms = f.done_ms.max(f.total_ms);
                    f.output = Some(output);
                    f.language = language;
                    f.finished_ms = Some(now);
                }
            }
            WorkerEvent::Failed { index, error } => {
                if let Some(f) = self.files.get_mut(index) {
                    f.state = FileState::Failed;
                    f.error = Some(user_error(&error));
                    f.finished_ms = Some(now);
                }
            }
        }
    }

    /// Close the job once the worker process is gone. Files the worker never
    /// reported on are marked so no row stays "running" forever.
    pub fn finish(&mut self, exit: Exit, now: u64) {
        let (phase, leftover, reason) = match exit {
            Exit::Cancelled => (Phase::Cancelled, FileState::Cancelled, None),
            Exit::Ok => (
                Phase::Finished,
                FileState::Failed,
                Some(crate::i18n::t("trx.worker_silent")),
            ),
        };
        for f in &mut self.files {
            if matches!(f.state, FileState::Queued | FileState::Running) {
                f.state = leftover;
                if leftover == FileState::Failed {
                    f.error = reason.clone();
                }
                f.finished_ms = Some(now);
            }
        }
        if phase == Phase::Failed {
            self.error = reason;
        }
        self.phase = phase;
        self.finished_ms = Some(now);
    }

    pub fn summary(&self) -> Summary {
        let mut summary = Summary::default();
        for f in &self.files {
            match f.state {
                FileState::Done => summary
                    .outputs
                    .push(PathBuf::from(f.output.clone().unwrap_or_default())),
                FileState::Failed => summary
                    .failed
                    .push((PathBuf::from(&f.path), f.error.clone().unwrap_or_default())),
                _ => {}
            }
        }
        summary
    }

    /// The one-line result for the toast / notification.
    pub fn message(&self) -> String {
        match self.phase {
            Phase::Failed if self.files.iter().all(|f| f.state != FileState::Done) => self
                .error
                .clone()
                .unwrap_or_else(|| crate::i18n::t("trx.failed")),
            Phase::Cancelled => {
                let done = self
                    .files
                    .iter()
                    .filter(|f| f.state == FileState::Done)
                    .count();
                crate::i18n::tf("trx.cancelled", &[("done", &done.to_string()), ("total", &self.files.len().to_string())])
            }
            _ => self.summary().message(),
        }
    }

    pub fn ok(&self) -> bool {
        self.phase == Phase::Finished && self.files.iter().all(|f| f.state == FileState::Done)
    }
}

/// A helper event for the file at `index`. `None` = not about files (or the
/// cancel answer, which `finish(Cancelled)` handles). Pure.
pub fn file_event(index: usize, ev: &Event) -> Option<WorkerEvent> {
    match ev {
        Event::FileProgress { done_ms, total_ms } => Some(WorkerEvent::Progress { index, done: *done_ms, total: *total_ms }),
        Event::FileDone { txt, lang, .. } => Some(WorkerEvent::Done {
            index,
            output: txt.to_string_lossy().into_owned(),
            language: lang.clone(),
        }),
        Event::FileError { error } if error != ERR_FILE_CANCELLED => Some(WorkerEvent::Failed { index, error: error.clone() }),
        _ => None,
    }
}

/// The helper's answer that ends the file: done, failed or cancelled.
pub fn ends_file(ev: &Event) -> bool {
    matches!(ev, Event::FileDone { .. } | Event::FileError { .. })
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

static NEXT_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
static JOB: parking_lot::Mutex<Option<Job>> = parking_lot::Mutex::new(None);
static CANCELLED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The current (or last) job — for a panel that opens after the start.
pub fn status() -> Option<Job> {
    JOB.lock().clone()
}

fn publish(app: &tauri::AppHandle, job: &Job) {
    use tauri::Emitter;
    let _ = app.emit(PROGRESS_EVENT, job);
}

fn update(app: &tauri::AppHandle, f: impl FnOnce(&mut Job)) {
    let snapshot = {
        let mut guard = JOB.lock();
        let Some(job) = guard.as_mut() else { return };
        f(job);
        job.clone()
    };
    publish(app, &snapshot);
}

/// Record a job that failed before it started, so the panel shows the reason
/// in the same place as every other outcome. Never replaces a running job.
pub fn record_failure(app: &tauri::AppHandle, error: String) -> Job {
    let mut guard = JOB.lock();
    if let Some(job) = guard.as_ref().filter(|j| j.is_active()) {
        return job.clone();
    }
    let job = Job::failed(
        NEXT_ID.fetch_add(1, std::sync::atomic::Ordering::SeqCst),
        error,
        now_ms(),
    );
    *guard = Some(job.clone());
    drop(guard);
    publish(app, &job);
    job
}

/// What a run produces besides the TXT.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RunOpts {
    /// `--format …`; empty = TXT.
    pub formats: Vec<crate::transcribe_out::Format>,
    /// `--copy`: the text of every finished file also goes to the clipboard.
    pub copy: bool,
}

/// Start a job in the background. Errors with `ERR_BUSY` while one runs.
pub fn start(
    app: tauri::AppHandle,
    paths: Vec<PathBuf>,
    language: Option<String>,
    model: String,
) -> Result<Job, String> {
    let inputs = paths.into_iter().map(Input::File).collect();
    start_inputs(app, inputs, language, model, RunOpts::default())
}

/// `start` for files and links, with output options.
pub fn start_inputs(
    app: tauri::AppHandle,
    inputs: Vec<Input>,
    language: Option<String>,
    model: String,
    opts: RunOpts,
) -> Result<Job, String> {
    let job = {
        let mut guard = JOB.lock();
        if guard.as_ref().is_some_and(Job::is_active) {
            return Err(ERR_BUSY.into());
        }
        let job = Job::for_inputs(
            NEXT_ID.fetch_add(1, std::sync::atomic::Ordering::SeqCst),
            &inputs,
            language.clone(),
            now_ms(),
        );
        *guard = Some(job.clone());
        job
    };
    CANCELLED.store(false, std::sync::atomic::Ordering::SeqCst);
    publish(&app, &job);
    let lang = lang_of(language.as_deref()).unwrap_or(Lang::De);
    std::thread::Builder::new()
        .name("ir-transcribe".into())
        .spawn(move || run_job(app, inputs, lang, model, opts))
        .map_err(|e| format!("transcribe: {e}"))?;
    Ok(job)
}

/// Copy the finished text of file `index` (the panel's button). False when
/// there is no such text.
pub fn copy_text(app: &tauri::AppHandle, index: usize) -> bool {
    let text = JOB.lock().as_ref().and_then(|j| j.files.get(index)).and_then(|f| f.text.clone());
    match text.filter(|t| !t.trim().is_empty()) {
        Some(t) => crate::commands::commit_transformed_text(app.clone(), t, None, None).is_ok(),
        None => false,
    }
}

/// Stop the running job. Returns false when nothing was running.
pub fn cancel() -> bool {
    if !JOB.lock().as_ref().is_some_and(Job::is_active) {
        return false;
    }
    CANCELLED.store(true, std::sync::atomic::Ordering::SeqCst);
    let _ = crate::transcribe_client::send(&transcribe_protocol::Command::CancelFile);
    true
}

/// Longest silence from the helper before a file counts as lost (model
/// load and a long segment on a slow Mac stay far below this).
const FILE_SILENCE: std::time::Duration = std::time::Duration::from_secs(600);

/// Transcribe one file through the helper, folding its events into the job.
/// Returns false when the file can't continue (cancelled).
fn run_file(app: &tauri::AppHandle, index: usize, path: &Path, lang: Lang, model: &str, out: &Output) -> bool {
    use std::sync::atomic::Ordering;
    let now = now_ms();
    update(app, |job| job.apply(WorkerEvent::Start { index }, now));
    let (tx, rx) = std::sync::mpsc::channel::<Event>();
    let tx = parking_lot::Mutex::new(tx);
    let sub = crate::transcribe_client::subscribe(move |ev| {
        if matches!(ev, Event::FileProgress { .. } | Event::FileDone { .. } | Event::FileError { .. }) {
            let _ = tx.lock().send(ev.clone());
        }
    });
    let cmd = transcribe_protocol::Command::TranscribeFile { path: path.to_path_buf(), lang, model: model.to_string() };
    let mut go_on = true;
    if let Err(error) = crate::transcribe_client::send(&cmd) {
        let now = now_ms();
        update(app, |job| job.apply(WorkerEvent::Failed { index, error }, now));
    } else {
        loop {
            match rx.recv_timeout(FILE_SILENCE) {
                Ok(ev) => {
                    let mut finished = None;
                    if let Event::FileDone { txt, lang, segments } = &ev {
                        correct_file(app, index, txt, lang.as_deref());
                        finished = Some(write_outputs(app, index, path, txt, lang.as_deref(), segments, out));
                    }
                    if let Some(we) = file_event(index, &ev) {
                        let now = now_ms();
                        update(app, |job| {
                            job.apply(we, now);
                            if let (Some(o), Some(f)) = (finished.take(), job.files.get_mut(index)) {
                                o.apply_to(f);
                            }
                        });
                    }
                    if ends_file(&ev) {
                        break;
                    }
                }
                Err(_) => {
                    let now = now_ms();
                    let error = crate::transcribe_client::ERR_HELPER_DIED.to_string();
                    update(app, |job| job.apply(WorkerEvent::Failed { index, error }, now));
                    let _ = crate::transcribe_client::send(&transcribe_protocol::Command::CancelFile);
                    break;
                }
            }
        }
    }
    crate::transcribe_client::unsubscribe(sub);
    if CANCELLED.load(Ordering::SeqCst) {
        go_on = false;
    }
    go_on
}

/// The AI correction of a finished file (the row shows "AI is correcting…"
/// meanwhile). Never fails the file: the raw transcript stays when the
/// provider is missing or down, and the row says why.
fn correct_file(app: &tauri::AppHandle, index: usize, txt: &Path, lang: Option<&str>) {
    use tauri::Manager;
    let Some(db) = app.try_state::<crate::db::DbHandle>() else { return };
    let db = db.inner().clone();
    if !crate::transcript_fix::enabled(&db) {
        return;
    }
    update(app, |job| {
        if let Some(f) = job.files.get_mut(index) {
            f.fixing = true;
        }
    });
    let note = fix_note(crate::transcript_fix::fix_file(&db, txt, lang));
    update(app, |job| {
        if let Some(f) = job.files.get_mut(index) {
            f.fixing = false;
            f.fix_note = note;
        }
    });
}

/// The row's note for a correction result. Pure.
pub fn fix_note(res: Result<Option<crate::transcript_fix::FixReport>, String>) -> Option<String> {
    use crate::i18n::{t, tf};
    match res {
        Ok(None) => None,
        Ok(Some(r)) if r.changed == 0 => Some(t("trx.ai.unchanged")),
        Ok(Some(r)) => Some(tf("trx.ai.fixed", &[("n", &r.changed.to_string())])),
        Err(e) if e == "transcribe.ai_fix.no_provider" => Some(t("trx.ai.no_provider")),
        Err(e) => Some(tf("trx.ai.failed", &[("error", &user_error(&e))])),
    }
}

/// Where a file's results go and what else happens to them.
pub struct Output {
    pub formats: Vec<crate::transcribe_out::Format>,
    pub copy: bool,
    /// `None` = next to the TXT (the source's folder); a link's results go
    /// to `~/Downloads`.
    pub dest: Option<PathBuf>,
}

/// The finished file's outputs, ready to fold into its row.
struct Finished {
    files: Vec<PathBuf>,
    text: String,
    note: Option<String>,
    copied: bool,
}

impl Finished {
    fn apply_to(self, f: &mut FileJob) {
        if let Some(first) = self.files.first() {
            f.output = Some(first.to_string_lossy().into_owned());
        }
        f.outputs = self.files.iter().map(|p| p.to_string_lossy().into_owned()).collect();
        f.out_note = self.note;
        f.copied = self.copied;
        f.text = Some(self.text);
    }
}

/// The Markdown subtitle line: language and length.
pub fn md_meta(lang: Option<&str>, total_ms: u64) -> String {
    let mut parts = vec![crate::i18n::t("trx.md.transcript")];
    if let Some(l) = lang.filter(|l| !l.is_empty()) {
        parts.push(l.to_string());
    }
    if total_ms > 0 {
        let s = total_ms / 1000;
        parts.push(if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) });
    }
    parts.join(" · ")
}

fn write_outputs(
    app: &tauri::AppHandle,
    index: usize,
    source: &Path,
    txt: &Path,
    lang: Option<&str>,
    segments: &[transcribe_protocol::Segment],
    out: &Output,
) -> Finished {
    let total = JOB.lock().as_ref().and_then(|j| j.files.get(index)).map_or(0, |f| f.total_ms);
    let dest = out.dest.clone().or_else(|| txt.parent().map(Path::to_path_buf)).unwrap_or_default();
    let title = source.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let o = crate::transcribe_out::finish(txt, &dest, &out.formats, segments, &title, &md_meta(lang, total));
    for e in &o.errors {
        tracing::warn!("transcribe: {}: {e}", source.display());
    }
    let copied = out.copy && !o.text.is_empty() && crate::commands::commit_transformed_text(app.clone(), o.text.clone(), None, None).is_ok();
    Finished { files: o.files, text: o.text, note: (!o.errors.is_empty()).then(|| o.errors.join(" · ")), copied }
}

/// A private folder for a link's download (0700, removed after the file).
fn download_dir(id: u64) -> Result<PathBuf, String> {
    let base = dirs::cache_dir().ok_or("no cache dir")?.join("InspectorRust").join("transcribe-dl");
    std::fs::create_dir_all(&base).map_err(|e| e.to_string())?;
    let dir = base.join(format!("{id}-{}", now_ms()));
    let mut b = std::fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        b.mode(0o700);
    }
    b.create(&dir).map_err(|e| e.to_string())?;
    Ok(dir)
}

/// The sentence for a failed link download. Pure.
pub fn download_error(e: &str) -> String {
    if e == crate::social_dl::ERR_NO_YTDLP {
        crate::i18n::t("trx.no_ytdlp")
    } else if e == crate::social_dl::ERR_NO_FFMPEG {
        crate::i18n::t("trx.no_ffmpeg")
    } else {
        crate::i18n::tf("trx.download_failed", &[("error", &user_error(e))])
    }
}

/// Fetch a link's audio; marks the row "downloading" meanwhile.
fn fetch_link(app: &tauri::AppHandle, index: usize, url: &str, dir: &Path) -> Option<PathBuf> {
    update(app, |job| {
        if let Some(f) = job.files.get_mut(index) {
            f.downloading = true;
            f.state = FileState::Running;
            f.started_ms = Some(now_ms());
        }
    });
    let res = crate::social_dl::download(url, crate::social_dl::DlMode::Audio, dir, None, None);
    update(app, |job| {
        if let Some(f) = job.files.get_mut(index) {
            f.downloading = false;
            if let Ok(p) = &res {
                if let Some(n) = p.file_name() {
                    f.name = n.to_string_lossy().into_owned();
                }
            }
        }
    });
    match res {
        Ok(p) => Some(p),
        Err(e) => {
            let now = now_ms();
            let error = download_error(&e);
            update(app, |job| job.apply(WorkerEvent::Failed { index, error }, now));
            None
        }
    }
}

fn run_job(app: tauri::AppHandle, inputs: Vec<Input>, lang: Lang, model: String, opts: RunOpts) {
    use std::sync::atomic::Ordering;
    update(&app, |job| job.apply(WorkerEvent::Model, now_ms()));
    let job_id = status().map_or(0, |j| j.id);
    for (index, input) in inputs.iter().enumerate() {
        if CANCELLED.load(Ordering::SeqCst) {
            break;
        }
        let go_on = match input {
            Input::File(path) => {
                let out = Output { formats: opts.formats.clone(), copy: opts.copy, dest: None };
                run_file(&app, index, path, lang, &model, &out)
            }
            Input::Url(url) => {
                let dir = match download_dir(job_id) {
                    Ok(d) => d,
                    Err(e) => {
                        let now = now_ms();
                        update(&app, |job| job.apply(WorkerEvent::Failed { index, error: e }, now));
                        continue;
                    }
                };
                let go_on = match fetch_link(&app, index, url, &dir) {
                    Some(audio) if !CANCELLED.load(Ordering::SeqCst) => {
                        let out = Output { formats: opts.formats.clone(), copy: opts.copy, dest: dirs::download_dir() };
                        run_file(&app, index, &audio, lang, &model, &out)
                    }
                    _ => !CANCELLED.load(Ordering::SeqCst),
                };
                let _ = std::fs::remove_dir_all(&dir);
                go_on
            }
        };
        if !go_on {
            break;
        }
    }
    let exit = if CANCELLED.load(Ordering::SeqCst) { Exit::Cancelled } else { Exit::Ok };
    let now = now_ms();
    update(&app, |job| job.finish(exit, now));
    if let Some(job) = status() {
        for f in job.files.iter().filter(|f| f.state == FileState::Failed) {
            tracing::warn!(
                "transcribe: {}: {}",
                f.path,
                f.error.clone().unwrap_or_default()
            );
        }
        let message = job.message();
        notify_completion(&message);
        use tauri::Emitter;
        let _ = app.emit(
            DONE_EVENT,
            DoneEvent {
                id: job.id,
                ok: job.ok(),
                message,
            },
        );
    }
}

#[derive(Debug, Default)]
pub struct Summary {
    pub outputs: Vec<PathBuf>,
    pub failed: Vec<(PathBuf, String)>,
}

impl Summary {
    pub fn message(&self) -> String {
        let success = match self.outputs.as_slice() {
            [path] => crate::i18n::tf(
                "trx.created_one",
                &[("name", &path.file_name().unwrap_or_default().to_string_lossy())],
            ),
            outputs => crate::i18n::tf("trx.created_n", &[("n", &outputs.len().to_string())]),
        };
        if let Some((path, reason)) = self.failed.first() {
            crate::i18n::tf(
                "trx.failed_detail",
                &[
                    ("success", &success),
                    ("n", &self.failed.len().to_string()),
                    ("file", &path.file_name().unwrap_or_default().to_string_lossy()),
                    ("reason", &user_error(reason)),
                ],
            )
        } else {
            success
        }
    }
}

pub fn user_error(error: &str) -> String {
    // A sentinel from the engine (`model.missing`, `transcribe.file_decode` …)
    // becomes the sentence the meeting panel shows for it too.
    let e = error.trim();
    if !e.is_empty() && !e.contains(char::is_whitespace) && e.contains('.') {
        let key = format!("meeting.err.{}", e.replace('.', "_"));
        let s = crate::i18n::t(&key);
        if s != key {
            return s;
        }
    }
    match error
        .lines()
        .rev()
        .find(|line| !line.trim().is_empty())
    {
        Some(line) => line.chars().take(220).collect(),
        None => crate::i18n::t("trx.failed"),
    }
}

pub fn notify_completion(message: &str) {
    #[cfg(target_os = "macos")]
    {
        // Message is argv data, including quotes/newlines in filenames.
        let _ = Command::new("/usr/bin/osascript")
            .args(["-e", "on run argv\ndisplay notification (item 1 of argv) with title \"Inspector Rust\" subtitle \"Audio/Video → Text\"\nend run", message])
            .stdout(Stdio::null()).stderr(Stdio::null()).spawn();
    }
    #[cfg(not(target_os = "macos"))]
    let _ = message;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ai_note_says_what_happened() {
        use crate::transcript_fix::FixReport;
        assert_eq!(fix_note(Ok(None)), None, "switched off: no note");
        let r = |changed| Ok(Some(FixReport { chunks: 2, changed, rejected: 0 }));
        assert!(fix_note(r(0)).unwrap().to_lowercase().contains("no"));
        assert!(fix_note(r(3)).unwrap().contains('3'));
        assert!(fix_note(Err("transcribe.ai_fix.no_provider".into())).unwrap().contains("AI"));
        assert!(fix_note(Err("401 bad key".into())).unwrap().contains("401"));
    }

    #[test]
    fn selection_and_language_only() {
        assert_eq!(parse_args("").unwrap(), Args::default());
        assert_eq!(
            parse_args("--language DE").unwrap(),
            Args {
                language: Some("de".into()),
                path: None,
                live: None,
                song: false,
                room: false,
                formats: vec![],
                copy: false,
            }
        );
        assert_eq!(parse_args("-l auto").unwrap().language.as_deref(), Some("auto"));
        assert_eq!(
            parse_args("--language=english")
                .unwrap()
                .language
                .as_deref(),
            Some("english")
        );
    }

    #[test]
    fn preserves_spaces_unicode_and_windows_paths() {
        for path in [
            "~/Videos/Grüße  heute.mp4",
            r"C:\My Videos\clip.MP4",
            "/tmp/martin's video.mp4",
        ] {
            let args = parse_args(&format!("{path} --language de")).unwrap();
            assert_eq!(args.path.as_deref(), Some(path));
            assert_eq!(args.language.as_deref(), Some("de"));
        }
        let args = parse_args("-l en \"~/video --language de.mp4\"").unwrap();
        assert_eq!(args.path.as_deref(), Some("\"~/video --language de.mp4\""));
        assert_eq!(args.language.as_deref(), Some("en"));
        assert_eq!(
            parse_args("-- -clip.mp4").unwrap().path.as_deref(),
            Some("-clip.mp4")
        );
    }

    #[test]
    fn live_flags_start_and_stop_dictation() {
        let a = parse_args("--start").unwrap();
        assert_eq!((a.live, a.path, a.language), (Some(LiveAction::Start), None, None));
        let a = parse_args("--start --language de").unwrap();
        assert_eq!((a.live, a.language.as_deref()), (Some(LiveAction::Start), Some("de")));
        let a = parse_args("-l en --start").unwrap();
        assert_eq!((a.live, a.language.as_deref()), (Some(LiveAction::Start), Some("en")));
        assert_eq!(parse_args("--stop").unwrap().live, Some(LiveAction::Stop));
        // Repeating the same flag is harmless; the two together are not.
        assert_eq!(parse_args("--start --start").unwrap().live, Some(LiveAction::Start));
        assert!(parse_args("--start --stop").is_err());
        // A file and the microphone at once makes no sense.
        assert!(parse_args("--start ~/a.mp3").is_err());
        assert!(parse_args("--stop --language de").is_err());
        let a = parse_args("--start --song").unwrap();
        assert_eq!((a.live, a.song), (Some(LiveAction::Start), true));
        let a = parse_args("--lyrics -l en").unwrap();
        assert_eq!((a.live, a.song, a.language.as_deref()), (Some(LiveAction::Start), true, Some("en")));
        assert!(parse_args("--system").unwrap().song);
        assert!(!parse_args("--start").unwrap().song);
        assert!(parse_args("--stop --song").is_err());
        assert!(parse_args("--song ~/a.mp3").is_err());
        // Another device through the microphone.
        for arg in ["--room", "--raum", "--song --mic", "--mic --song", "--start --room -l de"] {
            let a = parse_args(arg).unwrap();
            assert_eq!((a.live, a.song, a.room), (Some(LiveAction::Start), true, true), "{arg}");
        }
        assert!(!parse_args("--song").unwrap().room);
        let plain = parse_args("--start --mic").unwrap();
        assert_eq!((plain.song, plain.room), (false, false));
        assert!(parse_args("--stop --room").is_err());
        // A file run is unchanged.
        assert_eq!(parse_args("a.mp3").unwrap().live, None);
    }

    #[test]
    fn format_and_copy_flags() {
        use crate::transcribe_out::Format;
        let a = parse_args("--format srt ~/a.mp4 --format=vtt,md --copy").unwrap();
        assert_eq!(a.formats, [Format::Srt, Format::Vtt, Format::Md]);
        assert!(a.copy);
        assert_eq!(a.path.as_deref(), Some("~/a.mp4"));
        assert_eq!(parse_args("--format txt --format txt").unwrap().formats, [Format::Txt], "repeats are harmless");
        assert!(parse_args("").unwrap().formats.is_empty(), "nothing named = TXT later");
        for bad in ["--format", "--format pdf", "--format=", "--start --copy", "--start --format srt"] {
            assert!(parse_args(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn links_are_recognised_by_their_host() {
        let a = parse_args("https://www.youtube.com/watch?v=abc --format srt").unwrap();
        assert_eq!(link_of(a.path.as_deref().unwrap()).as_deref(), Some("https://www.youtube.com/watch?v=abc"));
        assert_eq!(link_of("\"https://youtu.be/x\"").as_deref(), Some("https://youtu.be/x"));
        for not_a_link in ["~/Videos/a.mp4", "https://example.com/a.mp4", "youtube.com.evil.net/x", "/a/youtube.mp4"] {
            assert_eq!(link_of(not_a_link), None, "{not_a_link}");
        }
    }

    #[test]
    fn dropped_files_keep_only_media() {
        let got = dropped_inputs(&["/a/b.mp3".into(), "/a/c.pdf".into(), "/a/gone.wav".into()], |p| p != Path::new("/a/gone.wav")).unwrap();
        assert_eq!(got, [Input::File("/a/b.mp3".into())]);
        assert!(dropped_inputs(&["/a/c.pdf".into()], |_| true).is_err());
    }

    /// A link's audio arrives as a file the helper reads. Network + yt-dlp;
    /// skipped (passes) without yt-dlp.
    #[test]
    #[ignore = "downloads a 19-s video with yt-dlp"]
    fn link_audio_download_live() {
        if crate::social_dl::yt_dlp_path().is_none() {
            eprintln!("yt-dlp missing — skipped");
            return;
        }
        let dir = std::env::temp_dir().join(format!("ir-trx-link-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let url = link_of("https://www.youtube.com/watch?v=jNQXAC9IVRw").unwrap();
        let p = crate::social_dl::download(&url, crate::social_dl::DlMode::Audio, &dir, None, None).unwrap();
        eprintln!("{}", p.display());
        assert!(supported(&p) && p.is_file(), "{}", p.display());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn link_download_errors_say_what_to_do() {
        assert!(download_error(crate::social_dl::ERR_NO_YTDLP).contains("yt-dlp"));
        assert!(download_error("download failed: HTTP 403").contains("403"));
    }

    #[test]
    fn progress_carries_audio_time_and_done_fills_it() {
        let mut job = batch();
        job.apply(WorkerEvent::Start { index: 0 }, 10);
        job.apply(WorkerEvent::Progress { index: 0, done: 30_000, total: 120_000 }, 20);
        job.apply(WorkerEvent::Progress { index: 0, done: 10_000, total: 120_000 }, 21);
        assert_eq!((job.files[0].done_ms, job.files[0].total_ms), (30_000, 120_000), "never backwards");
        job.apply(WorkerEvent::Done { index: 0, output: "/a/eins.txt".into(), language: None }, 30);
        assert_eq!(job.files[0].done_ms, 120_000);
        assert!(md_meta(Some("de"), 185_000).ends_with("de · 3:05"), "{}", md_meta(Some("de"), 185_000));
        assert!(md_meta(None, 3_725_000).ends_with("1:02:05"));
    }

    #[test]
    fn rejects_malformed_flags_and_multiple_paths() {
        for arg in [
            "--language",
            "--language=",
            "-l --bad",
            "--foo de",
            "-l de --language en",
            "-l auto -l de",
            "\"unfinished",
            "\"\"",
            "\"a.mp4\" \"b.mp4\"",
            "my -l de video.mp4",
        ] {
            assert!(parse_args(arg).is_err(), "{arg}");
        }
    }

    #[test]
    fn explicit_input_wins_and_errors_do_not_fall_back() {
        let video = PathBuf::from("/v.MP4");
        assert_eq!(
            choose_inputs(Some(video.clone()), Err("denied".into()), |_| true).unwrap(),
            vec![video]
        );
        assert!(choose_inputs(
            Some("/missing.mp4".into()),
            Ok(vec!["/other.mp4".into()]),
            |_| false
        )
        .unwrap_err()
        .contains("not found"));
        assert!(choose_inputs(Some("/notes.md".into()), Ok(vec![]), |_| true).is_err());
    }

    #[test]
    fn selection_filters_media_and_propagates_permission_errors() {
        let selection = ["a.mp4", "b.mp3", "c.MOV", "d.txt", "gone.wav"];
        assert_eq!(
            choose_inputs(
                None,
                Ok(selection.iter().map(PathBuf::from).collect()),
                |p| p != Path::new("gone.wav")
            )
            .unwrap(),
            vec![PathBuf::from("a.mp4"), "b.mp3".into(), "c.MOV".into()]
        );
        assert_eq!(
            choose_inputs(None, Err("denied".into()), |_| true).unwrap_err(),
            "denied"
        );
        assert!(choose_inputs(None, Ok(vec![]), |_| true)
            .unwrap_err()
            .contains("transcribe <path>"));
    }

    #[test]
    fn summary_names_outputs_and_partial_failures() {
        let mut summary = Summary {
            outputs: vec!["/clip 2.txt".into()],
            failed: vec![],
        };
        assert_eq!(summary.message(), "clip 2.txt created");
        summary
            .failed
            .push(("/broken.mp4".into(), "Keine Tonspur".into()));
        assert!(summary
            .message()
            .contains("1 failed: broken.mp4 — Keine Tonspur"));
    }

    fn batch() -> Job {
        Job::new(
            7,
            &[PathBuf::from("/a/eins.mp4"), PathBuf::from("/a/zwei.mp3")],
            None,
            1000,
        )
    }

    #[test]
    fn file_job_maps_progress_and_done_events() {
        let mut job = batch();
        job.apply(WorkerEvent::Start { index: 1 }, 10);
        for ev in [
            Event::FileProgress { done_ms: 30_000, total_ms: 120_000 },
            Event::Level { source: transcribe_protocol::Source::Mic, rms: 0.1 },
        ] {
            if let Some(we) = file_event(1, &ev) {
                job.apply(we, 20);
            }
        }
        assert_eq!(job.files[1].progress, 0.25);
        assert_eq!(job.files[0].state, FileState::Queued, "events land on their own file");
        let done = Event::FileDone { txt: "/a/zwei.txt".into(), lang: Some("de".into()), segments: vec![] };
        assert!(ends_file(&done));
        job.apply(file_event(1, &done).unwrap(), 30);
        assert_eq!(job.files[1].state, FileState::Done);
        assert_eq!(job.files[1].output.as_deref(), Some("/a/zwei.txt"));
        assert_eq!(job.files[1].language.as_deref(), Some("de"));

        let failed = Event::FileError { error: "transcribe.file_decode".into() };
        job.apply(file_event(0, &failed).unwrap(), 40);
        assert_eq!(job.files[0].state, FileState::Failed);
        assert_ne!(job.files[0].error.as_deref(), Some("transcribe.file_decode"), "a sentinel becomes a sentence");

        // The answer to a cancel ends the file but is no failure.
        let cancelled = Event::FileError { error: ERR_FILE_CANCELLED.into() };
        assert!(ends_file(&cancelled));
        assert_eq!(file_event(0, &cancelled), None);
    }

    #[test]
    fn languages_are_german_english_or_auto() {
        assert_eq!(lang_of(None).unwrap(), Lang::De, "German is the default");
        assert_eq!(lang_of(Some("auto")).unwrap(), Lang::Auto);
        assert_eq!(lang_of(Some("DE")).unwrap(), Lang::De);
        assert_eq!(lang_of(Some("english")).unwrap(), Lang::En);
        assert!(lang_of(Some("fr")).is_err());
    }

    #[test]
    fn a_batch_reports_every_file_on_its_own() {
        let mut job = batch();
        assert_eq!(job.phase, Phase::Starting);
        assert!(job.is_active());
        job.apply(WorkerEvent::Model, 1100);
        assert_eq!(job.phase, Phase::LoadingModel);
        job.apply(WorkerEvent::Start { index: 0 }, 1200);
        assert_eq!(job.phase, Phase::Running);
        assert_eq!(job.files[0].state, FileState::Running);
        assert_eq!(job.files[1].state, FileState::Queued);
        job.apply(
            WorkerEvent::Progress {
                index: 0,
                done: 30,
                total: 120,
            },
            1300,
        );
        assert!((job.files[0].progress - 0.25).abs() < 1e-9);
        assert_eq!(job.files[1].progress, 0.0);
        job.apply(
            WorkerEvent::Done {
                index: 0,
                output: "/a/eins.txt".into(),
                language: Some("de".into()),
            },
            1400,
        );
        job.apply(WorkerEvent::Start { index: 1 }, 1400);
        job.apply(
            WorkerEvent::Failed {
                index: 1,
                error: "trace\nKeine Tonspur".into(),
            },
            1500,
        );
        job.finish(Exit::Ok, 1500);
        assert_eq!(job.phase, Phase::Finished);
        assert!(!job.is_active());
        assert_eq!(job.files[0].state, FileState::Done);
        assert_eq!(job.files[0].progress, 1.0);
        assert_eq!(job.files[0].language.as_deref(), Some("de"));
        assert_eq!(job.files[1].error.as_deref(), Some("Keine Tonspur"));
        assert!(!job.ok());
        assert!(job
            .message()
            .contains("1 failed: zwei.mp3 — Keine Tonspur"));
    }

    #[test]
    fn progress_never_runs_backwards_and_bad_indices_are_ignored() {
        let mut job = batch();
        job.apply(
            WorkerEvent::Progress {
                index: 0,
                done: 80,
                total: 100,
            },
            0,
        );
        job.apply(
            WorkerEvent::Progress {
                index: 0,
                done: 10,
                total: 100,
            },
            0,
        );
        assert!((job.files[0].progress - 0.8).abs() < 1e-9);
        job.apply(
            WorkerEvent::Progress {
                index: 0,
                done: 500,
                total: 100,
            },
            0,
        );
        assert_eq!(job.files[0].progress, 1.0);
        job.apply(
            WorkerEvent::Progress {
                index: 1,
                done: 5,
                total: 0,
            },
            0,
        );
        assert_eq!(job.files[1].progress, 0.0);
        job.apply(WorkerEvent::Start { index: 9 }, 0);
        job.apply(
            WorkerEvent::Failed {
                index: 9,
                error: "x".into(),
            },
            0,
        );
        assert!(job.files.iter().all(|f| f.state == FileState::Queued));
    }

    #[test]
    fn cancel_keeps_finished_files_and_stops_the_rest() {
        let mut job = batch();
        job.apply(WorkerEvent::Start { index: 0 }, 0);
        job.apply(
            WorkerEvent::Done {
                index: 0,
                output: "/a/eins.txt".into(),
                language: None,
            },
            0,
        );
        job.apply(WorkerEvent::Start { index: 1 }, 0);
        job.finish(Exit::Cancelled, 9);
        assert_eq!(job.phase, Phase::Cancelled);
        assert_eq!(job.files[0].state, FileState::Done);
        assert_eq!(job.files[1].state, FileState::Cancelled);
        assert_eq!(job.files[1].error, None);
        assert_eq!(job.message(), "Cancelled — 1 of 2 done");
    }

    #[test]
    fn a_skipped_file_never_leaves_a_row_running() {
        // A clean end that skipped a file still closes that row.
        let mut job = batch();
        job.apply(WorkerEvent::Start { index: 0 }, 0);
        job.apply(
            WorkerEvent::Done {
                index: 0,
                output: "/a/eins.txt".into(),
                language: None,
            },
            0,
        );
        job.finish(Exit::Ok, 1);
        assert_eq!(job.files[1].state, FileState::Failed);
        assert_eq!(job.phase, Phase::Finished);
    }

    #[test]
    fn all_done_is_ok_and_input_errors_become_a_failed_job() {
        let mut job = batch();
        for i in 0..2 {
            job.apply(WorkerEvent::Start { index: i }, 0);
            job.apply(
                WorkerEvent::Done {
                    index: i,
                    output: format!("/a/{i}.txt"),
                    language: None,
                },
                0,
            );
        }
        job.finish(Exit::Ok, 1);
        assert!(job.ok());
        assert_eq!(job.message(), "2 transcripts created");
        let failed = Job::failed(3, "Keine Audio-/Videodatei im Finder ausgewählt".into(), 4);
        assert_eq!(failed.phase, Phase::Failed);
        assert!(failed.files.is_empty());
        assert!(!failed.is_active());
        assert_eq!(
            failed.message(),
            "Keine Audio-/Videodatei im Finder ausgewählt"
        );
    }

    #[test]
    fn hud_errors_keep_last_line_and_cap_unicode_safely() {
        assert_eq!(
            user_error("decoder details\nNo audio track\n"),
            "No audio track"
        );
        assert_eq!(user_error(&"ü".repeat(300)).chars().count(), 220);
        assert_eq!(user_error("\n"), "Transcription failed");
    }
}
