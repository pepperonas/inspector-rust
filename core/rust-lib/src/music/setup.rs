//! First-use setup of the music environment.
//!
//! Layout under `…/InspectorRust/music/`: `bin/uv`, `python/` (uv-managed
//! CPython), `env/` (the venv), `src/` (ACE-Step tarball), `cache/`, `logs/`.
//! Weights live in `…/InspectorRust/models/music/checkpoints` (reused from the
//! spike when present — hashed, not downloaded again).
//!
//! The pure part — what is missing → which steps, how much space — is
//! [`SetupPlan::from_probe`] and [`space_needed`]; the runner below executes
//! the steps one by one, each child process in its own process group so a
//! cancel stops everything it started. Nothing outside `music/` and
//! `models/music/` is ever touched.

use super::{pin_value, ABORT_FREE, ACESTEP_PIN, MIN_FREE_RESERVE, REQUIREMENTS_LOCK, UV_PIN, WEIGHTS_MANIFEST};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::{Duration, Instant};

// ---------------------------------------------------------------------------
// Pure model
// ---------------------------------------------------------------------------

/// One file of the weights manifest.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ManifestFile {
    pub path: String,
    pub size: u64,
    pub sha256: String,
    /// Other accepted contents (ACE-Step overwrites its two model-code files
    /// with its own copies at load time).
    #[serde(default)]
    pub alt: Vec<AltHash>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AltHash {
    pub size: u64,
    pub sha256: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Manifest {
    pub repo: String,
    pub revision: String,
    pub files: Vec<ManifestFile>,
}

impl ManifestFile {
    pub fn accepts(&self, size: u64, sha256: &str) -> bool {
        (size == self.size && sha256 == self.sha256) || self.alt.iter().any(|a| a.size == size && a.sha256 == sha256)
    }
    fn accepts_size(&self, size: u64) -> bool {
        size == self.size || self.alt.iter().any(|a| a.size == size)
    }
}

pub fn manifest() -> Manifest {
    serde_json::from_str(WEIGHTS_MANIFEST).expect("weights.manifest.json is valid (pinned by a test)")
}

/// What a weight file looks like on disk.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WeightPresence {
    /// Not there (or the wrong size): needs a download.
    Missing,
    /// Right size but never hashed by us: needs a hash check (a download only
    /// if the hash is wrong).
    Unverified,
    /// Hashed and recorded in the verified marker.
    Ok,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WeightState {
    pub path: String,
    pub size: u64,
    pub presence: WeightPresence,
}

/// What is there. Built by [`inspect`] from the disk; pure input of the plan.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Probe {
    pub uv_ok: bool,
    pub python_ok: bool,
    /// venv + locked packages + ACE-Step installed (marker matches the lock).
    pub env_ok: bool,
    /// `ir_music` installed in the version this app ships.
    pub helper_version_ok: bool,
    pub weights: Vec<WeightState>,
    /// A probe with this env and helper confirmed MPS (and no CUDA).
    pub mps_ok: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "step", rename_all = "snake_case")]
pub enum Step {
    Uv,
    Python,
    Venv,
    Packages,
    #[serde(rename = "acestep")]
    Acestep,
    Helper,
    /// Weight files to check/download (manifest paths).
    Weights { files: Vec<String>, download_bytes: u64 },
    Probe,
}

impl Step {
    pub fn id(&self) -> &'static str {
        match self {
            Step::Uv => "uv",
            Step::Python => "python",
            Step::Venv => "venv",
            Step::Packages => "packages",
            Step::Acestep => "acestep",
            Step::Helper => "helper",
            Step::Weights { .. } => "weights",
            Step::Probe => "probe",
        }
    }
}

pub struct SetupPlan;

impl SetupPlan {
    /// The steps that turn `p` into a ready environment, in order. Empty when
    /// everything is there and confirmed.
    pub fn from_probe(p: &Probe) -> Vec<Step> {
        let mut steps = Vec::new();
        if !p.uv_ok {
            steps.push(Step::Uv);
        }
        if !p.python_ok {
            steps.push(Step::Python);
        }
        if !p.env_ok {
            steps.extend([Step::Venv, Step::Packages, Step::Acestep, Step::Helper]);
        } else if !p.helper_version_ok {
            steps.push(Step::Helper);
        }
        let todo: Vec<&WeightState> = p.weights.iter().filter(|w| w.presence != WeightPresence::Ok).collect();
        if !todo.is_empty() {
            steps.push(Step::Weights {
                files: todo.iter().map(|w| w.path.clone()).collect(),
                download_bytes: todo.iter().filter(|w| w.presence == WeightPresence::Missing).map(|w| w.size).sum(),
            });
        }
        if !steps.is_empty() || !p.mps_ok {
            steps.push(Step::Probe);
        }
        steps
    }
}

/// Disk a step needs while it runs (downloads + what it leaves on disk).
pub fn step_need(step: &Step) -> u64 {
    const MB: u64 = 1_000_000;
    match step {
        Step::Uv => 60 * MB,
        Step::Python => 120 * MB,
        Step::Venv => 10 * MB,
        // Measured: the locked env is 0.84 GB; uv's wheel cache holds ~0.45 GB
        // until it is cleaned at the end.
        Step::Packages => 1_400 * MB,
        Step::Acestep => 80 * MB,
        Step::Helper => 5 * MB,
        Step::Weights { download_bytes, .. } => *download_bytes,
        Step::Probe => 0,
    }
}

/// Bytes downloaded by a step (shown before the start).
pub fn step_download(step: &Step) -> u64 {
    const MB: u64 = 1_000_000;
    match step {
        Step::Uv => 16 * MB,
        Step::Python => 20 * MB,
        Step::Packages => 450 * MB,
        Step::Acestep => 9 * MB,
        Step::Weights { download_bytes, .. } => *download_bytes,
        _ => 0,
    }
}

/// Total disk the whole plan needs (the start also asks for
/// `MIN_FREE_RESERVE` on top).
pub fn space_needed(plan: &[Step]) -> u64 {
    plan.iter().map(step_need).sum()
}

pub fn download_needed(plan: &[Step]) -> u64 {
    plan.iter().map(step_download).sum()
}

/// Whether a plan may start with `free` bytes available.
pub fn may_start(plan: &[Step], free: u64) -> bool {
    free >= space_needed(plan).saturating_add(MIN_FREE_RESERVE)
}

/// The probe's answer must say: MPS yes, CUDA no, the locked torch. A CPU or
/// CUDA torch is never used.
pub fn check_ready(mps: bool, cuda: bool, torch: &str, locked: &str) -> Result<(), &'static str> {
    if !mps || cuda {
        return Err("music.mps_unavailable");
    }
    if torch.split('+').next().unwrap_or("") != locked {
        return Err("music.wrong_torch");
    }
    Ok(())
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// The verified-weights marker: one line per file, `path\tsize\tmtime`.
pub fn verified_marker(entries: &[(String, u64, u64)]) -> String {
    entries.iter().map(|(p, s, m)| format!("{p}\t{s}\t{m}\n")).collect()
}

pub fn parse_verified(text: &str) -> Vec<(String, u64, u64)> {
    text.lines()
        .filter_map(|l| {
            let mut it = l.split('\t');
            Some((it.next()?.to_string(), it.next()?.parse().ok()?, it.next()?.parse().ok()?))
        })
        .collect()
}

/// Presence of one manifest file from its size, mtime and the marker.
pub fn presence(file: &ManifestFile, on_disk: Option<(u64, u64)>, verified: &[(String, u64, u64)]) -> WeightPresence {
    match on_disk {
        None => WeightPresence::Missing,
        Some((size, _)) if !file.accepts_size(size) => WeightPresence::Missing,
        Some((size, mtime)) => {
            if verified.iter().any(|(p, s, m)| *p == file.path && *s == size && *m == mtime) {
                WeightPresence::Ok
            } else {
                WeightPresence::Unverified
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Disk layout + inspection
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct Layout {
    pub root: PathBuf,
    pub checkpoints: PathBuf,
    pub helper: Option<PathBuf>,
}

impl Layout {
    pub fn current() -> Option<Layout> {
        Some(Layout { root: super::music_root()?, checkpoints: super::checkpoints()?, helper: super::helper_dir() })
    }
    pub fn uv(&self) -> PathBuf {
        match std::env::var("IR_MUSIC_UV") {
            Ok(p) if !p.trim().is_empty() => PathBuf::from(p),
            _ => self.root.join("bin").join("uv"),
        }
    }
    pub fn env(&self) -> PathBuf {
        self.root.join("env")
    }
    pub fn python(&self) -> PathBuf {
        self.env().join("bin").join("python")
    }
    fn marker(&self, name: &str) -> PathBuf {
        self.env().join(name)
    }
    fn verified_path(&self) -> PathBuf {
        self.checkpoints.parent().unwrap_or(&self.checkpoints).join(".ir-weights-verified")
    }
}

/// What the env marker must say: the lock and the ACE-Step commit.
pub fn env_marker() -> String {
    format!("{} {}", sha256_hex(REQUIREMENTS_LOCK.as_bytes()), pin_value(ACESTEP_PIN, "commit").unwrap_or_default())
}

fn probe_marker() -> String {
    format!("{} {}", super::helper_version(), env_marker())
}

fn read(p: &Path) -> String {
    std::fs::read_to_string(p).unwrap_or_default().trim().to_string()
}

fn mtime(meta: &std::fs::Metadata) -> u64 {
    meta.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0)
}

/// Looks at the disk (cheap: no hashing).
pub fn inspect(l: &Layout) -> Probe {
    let python_dir = l.root.join("python");
    let want_python = pin_value(UV_PIN, "python").unwrap_or_default();
    let python_ok = std::fs::read_dir(&python_dir)
        .map(|rd| rd.flatten().any(|e| e.file_name().to_string_lossy().contains(&format!("cpython-{want_python}"))))
        .unwrap_or(false);
    let env_ok = l.python().exists() && read(&l.marker(".ir-env")) == env_marker();
    let verified = parse_verified(&std::fs::read_to_string(l.verified_path()).unwrap_or_default());
    let weights = manifest()
        .files
        .iter()
        .map(|f| {
            let on_disk = std::fs::metadata(l.checkpoints.join(&f.path)).ok().filter(|m| m.is_file()).map(|m| (m.len(), mtime(&m)));
            WeightState { path: f.path.clone(), size: f.size, presence: presence(f, on_disk, &verified) }
        })
        .collect();
    Probe {
        uv_ok: l.uv().is_file(),
        python_ok,
        env_ok,
        helper_version_ok: env_ok && read(&l.marker(".ir-helper")) == super::helper_version(),
        weights,
        mps_ok: env_ok && read(&l.marker(".ir-probe")) == probe_marker(),
    }
}

// ---------------------------------------------------------------------------
// Runner
// ---------------------------------------------------------------------------

/// Progress of the running setup, sent as the `music-setup` event.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct SetupProgress {
    /// Step id (`uv`, `packages`, `weights` …).
    pub step: String,
    /// 0-based index of the step and the number of steps.
    pub index: u32,
    pub steps: u32,
    /// Bytes (downloads) or 0/1 (process steps) within the step.
    pub done: u64,
    pub total: u64,
    /// `running`, `done`, `failed`, `cancelled`.
    pub state: String,
    pub error: Option<String>,
}

/// Cancel + the process group of the running child.
pub struct Control {
    pub cancel: AtomicBool,
    pub child: AtomicU32,
}

impl Control {
    pub const fn new() -> Self {
        Control { cancel: AtomicBool::new(false), child: AtomicU32::new(0) }
    }
    pub fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::SeqCst)
    }
    /// SIGKILL to the child's process group at once.
    pub fn stop_child_now(&self) {
        let pid = self.child.load(Ordering::SeqCst);
        if pid != 0 {
            signal_group(pid, 9);
        }
    }
    /// SIGTERM to the child's process group, SIGKILL 2 s later.
    pub fn stop_child(&self) {
        let pid = self.child.load(Ordering::SeqCst);
        if pid == 0 {
            return;
        }
        signal_group(pid, 15);
        let deadline = Instant::now() + Duration::from_secs(2);
        while Instant::now() < deadline && self.child.load(Ordering::SeqCst) == pid {
            std::thread::sleep(Duration::from_millis(50));
        }
        if self.child.load(Ordering::SeqCst) == pid {
            signal_group(pid, 9);
        }
    }
}

impl Default for Control {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(unix)]
fn signal_group(pid: u32, sig: i32) {
    extern "C" {
        fn kill(pid: i32, sig: i32) -> i32;
    }
    // Negative pid = the whole process group (each child gets its own).
    unsafe {
        kill(-(pid as i32), sig);
    }
}
#[cfg(not(unix))]
fn signal_group(_pid: u32, _sig: i32) {}

type Report<'a> = &'a mut dyn FnMut(u64, u64);

/// Runs the whole plan. `on` gets every progress update. Returns the final
/// sentinel on failure (`music.cancelled` on cancel).
pub fn run(l: &Layout, plan: &[Step], ctl: &Control, on: &mut dyn FnMut(SetupProgress)) -> Result<(), String> {
    for dir in ["bin", "cache", "logs", "src"] {
        std::fs::create_dir_all(l.root.join(dir)).map_err(|_| "music.no_data_dir".to_string())?;
    }
    let steps = plan.len() as u32;
    for (i, step) in plan.iter().enumerate() {
        let mut base = SetupProgress { step: step.id().into(), index: i as u32, steps, state: "running".into(), ..Default::default() };
        on(base.clone());
        if ctl.cancelled() {
            return Err("music.cancelled".into());
        }
        let free = super::free_bytes().unwrap_or(u64::MAX);
        if free < step_need(step).saturating_add(MIN_FREE_RESERVE) {
            return Err("music.disk_low".into());
        }
        let mut report = |done: u64, total: u64| {
            base.done = done;
            base.total = total;
            on(base.clone());
        };
        run_step(l, step, ctl, &mut report)?;
    }
    // Downloads are installed; the wheel cache only costs disk now.
    let _ = uv_cmd(l, ctl, &["cache", "clean"]);
    let _ = std::fs::remove_dir_all(l.root.join("cache").join("helper-src"));
    Ok(())
}

fn run_step(l: &Layout, step: &Step, ctl: &Control, report: Report) -> Result<(), String> {
    match step {
        Step::Uv => install_uv(l, ctl, report),
        Step::Python => {
            let py = pin_value(UV_PIN, "python").unwrap_or_default();
            uv_cmd(l, ctl, &["python", "install", &py]).map_err(|e| err_or("music.python_failed", e))
        }
        Step::Venv => {
            let env = l.env();
            if env.exists() {
                std::fs::remove_dir_all(&env).map_err(|_| "music.venv_failed".to_string())?;
            }
            let py = pin_value(UV_PIN, "python").unwrap_or_default();
            let env_s = env.to_string_lossy().into_owned();
            uv_cmd(l, ctl, &["venv", &env_s, "--python", &py]).map_err(|e| err_or("music.venv_failed", e))
        }
        Step::Packages => {
            let lock = l.root.join("cache").join("requirements.lock");
            std::fs::write(&lock, REQUIREMENTS_LOCK).map_err(|_| "music.packages_failed".to_string())?;
            let py = l.python().to_string_lossy().into_owned();
            let lock_s = lock.to_string_lossy().into_owned();
            uv_cmd(l, ctl, &["pip", "install", "--python", &py, "--require-hashes", "-r", &lock_s])
                .map_err(|e| err_or("music.packages_failed", e))
        }
        Step::Acestep => install_acestep(l, ctl, report),
        Step::Helper => install_helper(l, ctl),
        Step::Weights { files, .. } => fetch_weights(l, files, ctl, report),
        Step::Probe => probe(l, ctl),
    }
}

fn err_or(fallback: &str, e: String) -> String {
    if e == "music.cancelled" {
        e
    } else {
        fallback.to_string()
    }
}

fn log_file(l: &Layout) -> Option<std::fs::File> {
    let name = format!("setup-{}.log", chrono::Local::now().format("%Y-%m-%d"));
    std::fs::OpenOptions::new().create(true).append(true).open(l.root.join("logs").join(name)).ok()
}

fn uv_env(l: &Layout, cmd: &mut Command) {
    cmd.env("UV_CACHE_DIR", l.root.join("cache").join("uv"))
        .env("UV_PYTHON_INSTALL_DIR", l.root.join("python"))
        .env("UV_PYTHON_PREFERENCE", "only-managed")
        .env("UV_NO_CONFIG", "1")
        .env("UV_NO_PROGRESS", "1");
}

fn uv_cmd(l: &Layout, ctl: &Control, args: &[&str]) -> Result<(), String> {
    let mut cmd = Command::new(l.uv());
    cmd.args(args);
    uv_env(l, &mut cmd);
    run_child(l, ctl, cmd, None)
}

/// Runs a child in its own process group, stdout/stderr into the setup log,
/// polling for cancel. `stdin` (if any) is written first.
fn run_child(l: &Layout, ctl: &Control, mut cmd: Command, stdin: Option<&str>) -> Result<(), String> {
    let log = log_file(l);
    let (out, err) = match &log {
        Some(f) => (f.try_clone().map(Stdio::from).unwrap_or_else(|_| Stdio::null()), f.try_clone().map(Stdio::from).unwrap_or_else(|_| Stdio::null())),
        None => (Stdio::null(), Stdio::null()),
    };
    cmd.stdout(out).stderr(err).stdin(if stdin.is_some() { Stdio::piped() } else { Stdio::null() });
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }
    let mut child = cmd.spawn().map_err(|_| "music.spawn_failed".to_string())?;
    ctl.child.store(child.id(), Ordering::SeqCst);
    if let (Some(s), Some(mut pipe)) = (stdin, child.stdin.take()) {
        let _ = pipe.write_all(s.as_bytes());
    }
    let status = loop {
        if ctl.cancelled() {
            // `stop_child` (from the cancel IPC) signals the group; wait for it.
            if let Ok(Some(s)) = child.try_wait() {
                break s;
            }
        }
        match child.try_wait() {
            Ok(Some(s)) => break s,
            Ok(None) => std::thread::sleep(Duration::from_millis(100)),
            Err(_) => {
                ctl.child.store(0, Ordering::SeqCst);
                return Err("music.spawn_failed".into());
            }
        }
    };
    ctl.child.store(0, Ordering::SeqCst);
    if ctl.cancelled() {
        return Err("music.cancelled".into());
    }
    if status.success() {
        Ok(())
    } else {
        Err("music.step_failed".into())
    }
}

/// Downloads `url` to `dest` (via `dest.part`, resumed with a Range request),
/// checks the sha256, renames. An existing `dest` with the right hash is kept.
fn download(url: &str, dest: &Path, sha: &str, size: u64, ctl: &Control, report: Report) -> Result<(), String> {
    if dest.is_file() && file_sha256(dest, ctl).as_deref() == Some(sha) {
        report(size, size);
        return Ok(());
    }
    if let Some(dir) = dest.parent() {
        std::fs::create_dir_all(dir).map_err(|_| "music.download_failed".to_string())?;
    }
    let part = {
        let mut s = dest.as_os_str().to_owned();
        s.push(".part");
        PathBuf::from(s)
    };
    let have = std::fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
    let have = if have > size { 0 } else { have };
    let agent = ureq::AgentBuilder::new().timeout_connect(Duration::from_secs(20)).timeout_read(Duration::from_secs(60)).build();
    let mut req = agent.get(url).set("User-Agent", "inspector-rust-music");
    if have > 0 && have < size {
        req = req.set("Range", &format!("bytes={have}-"));
    }
    let mut done = have;
    if have < size {
        let resp = req.call().map_err(|_| "music.download_failed".to_string())?;
        let resumed = resp.status() == 206;
        let mut file = std::fs::OpenOptions::new()
            .create(true)
            .write(true)
            .append(resumed)
            .truncate(!resumed)
            .open(&part)
            .map_err(|_| "music.download_failed".to_string())?;
        if !resumed {
            done = 0;
        }
        let mut body = resp.into_reader();
        let mut buf = vec![0u8; 1 << 16];
        let mut last_disk_check = Instant::now();
        loop {
            if ctl.cancelled() {
                return Err("music.cancelled".into());
            }
            let n = body.read(&mut buf).map_err(|_| "music.download_failed".to_string())?;
            if n == 0 {
                break;
            }
            file.write_all(&buf[..n]).map_err(|_| "music.download_failed".to_string())?;
            done += n as u64;
            report(done, size);
            if last_disk_check.elapsed() > Duration::from_secs(1) {
                last_disk_check = Instant::now();
                if super::free_bytes().is_some_and(|f| f < ABORT_FREE) {
                    return Err("music.disk_abort".into());
                }
            }
        }
    }
    if file_sha256(&part, ctl).as_deref() != Some(sha) {
        let _ = std::fs::remove_file(&part);
        return Err("music.hash_mismatch".into());
    }
    std::fs::rename(&part, dest).map_err(|_| "music.download_failed".to_string())?;
    Ok(())
}

fn file_sha256(p: &Path, ctl: &Control) -> Option<String> {
    let mut f = std::fs::File::open(p).ok()?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        if ctl.cancelled() {
            return None;
        }
        let n = f.read(&mut buf).ok()?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Some(hex(&h.finalize()))
}

fn pin(text: &str, key: &str) -> Result<String, String> {
    pin_value(text, key).ok_or_else(|| "music.pin_missing".to_string())
}

fn install_uv(l: &Layout, ctl: &Control, report: Report) -> Result<(), String> {
    let size: u64 = pin(UV_PIN, "size")?.parse().unwrap_or(0);
    let tgz = l.root.join("cache").join("uv.tar.gz");
    download(&pin(UV_PIN, "url")?, &tgz, &pin(UV_PIN, "sha256")?, size, ctl, report)?;
    let out = l.root.join("cache").join("uv-unpack");
    let _ = std::fs::remove_dir_all(&out);
    std::fs::create_dir_all(&out).map_err(|_| "music.uv_failed".to_string())?;
    let mut cmd = Command::new("/usr/bin/tar");
    cmd.arg("xzf").arg(&tgz).arg("-C").arg(&out);
    run_child(l, ctl, cmd, None).map_err(|e| err_or("music.uv_failed", e))?;
    let bin = out.join("uv-aarch64-apple-darwin").join("uv");
    let dest = l.root.join("bin").join("uv");
    std::fs::rename(&bin, &dest).map_err(|_| "music.uv_failed".to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&dest, std::fs::Permissions::from_mode(0o755));
    }
    let _ = std::fs::remove_dir_all(&out);
    let _ = std::fs::remove_file(&tgz);
    Ok(())
}

fn install_acestep(l: &Layout, ctl: &Control, report: Report) -> Result<(), String> {
    let commit = pin(ACESTEP_PIN, "commit")?;
    let size: u64 = pin(ACESTEP_PIN, "size")?.parse().unwrap_or(0);
    let tgz = l.root.join("src").join(format!("acestep-{commit}.tar.gz"));
    download(&pin(ACESTEP_PIN, "url")?, &tgz, &pin(ACESTEP_PIN, "sha256")?, size, ctl, report)?;
    let py = l.python().to_string_lossy().into_owned();
    let tgz_s = tgz.to_string_lossy().into_owned();
    let args = local_install_args(&py, &tgz_s, false);
    let argv: Vec<&str> = args.iter().map(String::as_str).collect();
    uv_cmd(l, ctl, &argv).map_err(|e| err_or("music.acestep_failed", e))?;
    std::fs::write(l.marker(".ir-env"), env_marker()).map_err(|_| "music.acestep_failed".to_string())
}

/// `uv pip install` of a local source (the ACE-Step tarball, the helper copy).
/// **Nothing is fetched here:** `--no-build-isolation` builds with the
/// hatchling/setuptools that the hash-locked packages step already installed
/// into the venv (otherwise uv would download the build backends unhashed),
/// `--no-index` forbids any index lookup, `--no-deps` keeps the dependency set
/// exactly the lock's.
pub fn local_install_args(python: &str, source: &str, reinstall: bool) -> Vec<String> {
    let mut a: Vec<String> =
        ["pip", "install", "--python", python, "--no-deps", "--no-build-isolation", "--no-index"].map(String::from).to_vec();
    if reinstall {
        a.push("--reinstall".into());
    }
    a.push(source.into());
    a
}

/// Copies the helper out of the (signed, read-only) bundle first: building it
/// writes into its source folder.
fn install_helper(l: &Layout, ctl: &Control) -> Result<(), String> {
    let src = l.helper.clone().ok_or_else(|| "music.helper_missing".to_string())?;
    let copy = l.root.join("cache").join("helper-src");
    let _ = std::fs::remove_dir_all(&copy);
    copy_tree(&src, &copy).map_err(|_| "music.helper_failed".to_string())?;
    let py = l.python().to_string_lossy().into_owned();
    let copy_s = copy.to_string_lossy().into_owned();
    let args = local_install_args(&py, &copy_s, true);
    let argv: Vec<&str> = args.iter().map(String::as_str).collect();
    uv_cmd(l, ctl, &argv).map_err(|e| err_or("music.helper_failed", e))?;
    let _ = std::fs::remove_dir_all(&copy);
    std::fs::write(l.marker(".ir-helper"), super::helper_version()).map_err(|_| "music.helper_failed".to_string())
}

fn copy_tree(src: &Path, dst: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dst)?;
    for e in std::fs::read_dir(src)? {
        let e = e?;
        let name = e.file_name();
        let n = name.to_string_lossy();
        if n == "__pycache__" || n == "tools" || n.starts_with('.') || n == "build" || n.ends_with(".egg-info") {
            continue;
        }
        let ty = e.file_type()?;
        if ty.is_dir() {
            copy_tree(&e.path(), &dst.join(&name))?;
        } else if ty.is_file() {
            std::fs::copy(e.path(), dst.join(&name))?;
        }
    }
    Ok(())
}

fn fetch_weights(l: &Layout, files: &[String], ctl: &Control, report: Report) -> Result<(), String> {
    let m = manifest();
    let todo: Vec<&ManifestFile> = m.files.iter().filter(|f| files.contains(&f.path)).collect();
    let total: u64 = todo.iter().map(|f| f.size).sum();
    let mut before = 0u64;
    let verified_path = l.verified_path();
    let mut verified = parse_verified(&std::fs::read_to_string(&verified_path).unwrap_or_default());
    for f in todo {
        let dest = l.checkpoints.join(&f.path);
        // An existing file with an accepted hash (main or alt) is reused.
        let existing = std::fs::metadata(&dest).ok().filter(|m| m.is_file()).map(|m| m.len());
        let ok_existing = existing.is_some_and(|s| f.accepts_size(s)) && file_sha256(&dest, ctl).is_some_and(|h| f.accepts(existing.unwrap_or(0), &h));
        if ctl.cancelled() {
            return Err("music.cancelled".into());
        }
        if !ok_existing {
            let url = format!("https://huggingface.co/{}/resolve/{}/{}", m.repo, m.revision, f.path);
            let mut sub = |d: u64, _t: u64| report(before + d, total);
            download(&url, &dest, &f.sha256, f.size, ctl, &mut sub)?;
        }
        before += f.size;
        report(before, total);
        if let Ok(meta) = std::fs::metadata(&dest) {
            verified.retain(|(p, _, _)| *p != f.path);
            verified.push((f.path.clone(), meta.len(), mtime(&meta)));
            let _ = std::fs::write(&verified_path, verified_marker(&verified));
        }
    }
    Ok(())
}

/// Runs `--mode probe` and checks the answer.
pub fn probe(l: &Layout, ctl: &Control) -> Result<(), String> {
    let (mps, cuda, torch) = run_probe(l, ctl)?;
    check_ready(mps, cuda, &torch, &super::locked_torch().unwrap_or_default()).map_err(str::to_string)?;
    std::fs::write(l.marker(".ir-probe"), probe_marker()).map_err(|_| "music.probe_failed".to_string())
}

/// Starts the helper in probe mode; returns `(mps, cuda, torch)`.
pub fn run_probe(l: &Layout, ctl: &Control) -> Result<(bool, bool, String), String> {
    let mut cmd = Command::new(l.python());
    cmd.args(["-I", "-m", "ir_music", "--mode", "probe"])
        .current_dir(l.root.join("cache"))
        .env("HF_HUB_OFFLINE", "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }
    let mut child = cmd.spawn().map_err(|_| "music.probe_failed".to_string())?;
    ctl.child.store(child.id(), Ordering::SeqCst);
    if let Some(mut s) = child.stdin.take() {
        let _ = s.write_all(music_protocol::encode(&music_protocol::Command::Probe).as_bytes());
    }
    let mut out = String::new();
    if let Some(mut so) = child.stdout.take() {
        let _ = so.read_to_string(&mut out);
    }
    let _ = child.wait();
    ctl.child.store(0, Ordering::SeqCst);
    if ctl.cancelled() {
        return Err("music.cancelled".into());
    }
    parse_probe(&out)
}

/// The `Ready` of a probe transcript; a helper `Error` comes back as is.
pub fn parse_probe(out: &str) -> Result<(bool, bool, String), String> {
    let mut ready = None;
    for line in out.lines().filter(|l| !l.trim().is_empty()) {
        match music_protocol::decode_event(line) {
            Ok(music_protocol::Event::Ready { mps, cuda, torch, .. }) => ready = Some((mps, cuda, torch)),
            Ok(music_protocol::Event::Error { error }) if error.starts_with("music.") => return Err(error),
            _ => {}
        }
    }
    ready.ok_or_else(|| "music.probe_failed".to_string())
}

/// `music_env_remove`: the environment only (never weights, never the library).
pub fn remove_env(l: &Layout) -> Result<(), String> {
    for d in ["env", "python", "bin", "src", "cache"] {
        let p = l.root.join(d);
        if p.exists() {
            std::fs::remove_dir_all(&p).map_err(|_| "music.remove_failed".to_string())?;
        }
    }
    Ok(())
}

/// `music_weights_remove`: the music checkpoints and their marker.
pub fn remove_weights(l: &Layout) -> Result<(), String> {
    if l.checkpoints.exists() {
        std::fs::remove_dir_all(&l.checkpoints).map_err(|_| "music.remove_failed".to_string())?;
    }
    let _ = std::fs::remove_file(l.verified_path());
    Ok(())
}

/// Bytes of a directory tree (for the settings' "used space").
pub fn dir_size(p: &Path) -> u64 {
    let Ok(rd) = std::fs::read_dir(p) else { return 0 };
    rd.flatten()
        .map(|e| match e.file_type() {
            Ok(t) if t.is_dir() => dir_size(&e.path()),
            Ok(t) if t.is_file() => e.metadata().map(|m| m.len()).unwrap_or(0),
            _ => 0,
        })
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w(path: &str, size: u64, presence: WeightPresence) -> WeightState {
        WeightState { path: path.into(), size, presence }
    }

    fn ready() -> Probe {
        Probe {
            uv_ok: true,
            python_ok: true,
            env_ok: true,
            helper_version_ok: true,
            weights: vec![w("a", 10, WeightPresence::Ok), w("b", 20, WeightPresence::Ok)],
            mps_ok: true,
        }
    }

    fn ids(plan: &[Step]) -> Vec<&'static str> {
        plan.iter().map(Step::id).collect()
    }

    #[test]
    fn all_present_means_nothing_to_do() {
        assert!(SetupPlan::from_probe(&ready()).is_empty());
        assert_eq!(space_needed(&[]), 0);
    }

    #[test]
    fn nothing_present_means_every_step() {
        let p = Probe {
            weights: vec![w("a", 10, WeightPresence::Missing), w("b", 20, WeightPresence::Missing)],
            ..Default::default()
        };
        let plan = SetupPlan::from_probe(&p);
        assert_eq!(ids(&plan), ["uv", "python", "venv", "packages", "acestep", "helper", "weights", "probe"]);
        assert!(matches!(&plan[6], Step::Weights { files, download_bytes: 30 } if files.len() == 2));
    }

    #[test]
    fn each_missing_piece_maps_to_its_steps() {
        let mut p = ready();
        p.uv_ok = false;
        assert_eq!(ids(&SetupPlan::from_probe(&p)), ["uv", "probe"]);
        let mut p = ready();
        p.python_ok = false;
        assert_eq!(ids(&SetupPlan::from_probe(&p)), ["python", "probe"]);
        let mut p = ready();
        p.env_ok = false;
        p.helper_version_ok = false;
        assert_eq!(ids(&SetupPlan::from_probe(&p)), ["venv", "packages", "acestep", "helper", "probe"]);
        let mut p = ready();
        p.helper_version_ok = false;
        assert_eq!(ids(&SetupPlan::from_probe(&p)), ["helper", "probe"]);
        let mut p = ready();
        p.mps_ok = false;
        assert_eq!(ids(&SetupPlan::from_probe(&p)), ["probe"]);
    }

    #[test]
    fn partially_present_weights_only_fetch_the_missing_files() {
        let mut p = ready();
        p.weights = vec![w("a", 10, WeightPresence::Ok), w("b", 20, WeightPresence::Missing), w("c", 5, WeightPresence::Unverified)];
        let plan = SetupPlan::from_probe(&p);
        assert_eq!(ids(&plan), ["weights", "probe"]);
        match &plan[0] {
            Step::Weights { files, download_bytes } => {
                assert_eq!(files, &["b", "c"]);
                // Unverified files are hashed, not downloaded (unless wrong).
                assert_eq!(*download_bytes, 20);
            }
            _ => unreachable!(),
        }
    }

    #[test]
    fn space_counts_the_weights_download() {
        let mut p = ready();
        p.weights = vec![w("big", 5_000_000_000, WeightPresence::Missing)];
        let plan = SetupPlan::from_probe(&p);
        assert_eq!(space_needed(&plan), 5_000_000_000);
        assert_eq!(download_needed(&plan), 5_000_000_000);
        assert!(!may_start(&plan, 9_000_000_000), "5 GB + 4.5 GB reserve does not fit in 9 GB");
        assert!(may_start(&plan, 9_500_000_000));
    }

    #[test]
    fn a_fresh_install_needs_env_space_too() {
        let p = Probe::default();
        let need = space_needed(&SetupPlan::from_probe(&p));
        assert!(need > 1_400_000_000 && need < 2_000_000_000, "{need}");
    }

    #[test]
    fn the_probe_must_report_mps_without_cuda_and_the_locked_torch() {
        assert_eq!(check_ready(true, false, "2.10.0", "2.10.0"), Ok(()));
        assert_eq!(check_ready(true, false, "2.10.0+cpu", "2.10.0"), Ok(()));
        assert_eq!(check_ready(false, false, "2.10.0", "2.10.0"), Err("music.mps_unavailable"));
        assert_eq!(check_ready(true, true, "2.10.0", "2.10.0"), Err("music.mps_unavailable"));
        assert_eq!(check_ready(true, false, "2.9.1", "2.10.0"), Err("music.wrong_torch"));
    }

    #[test]
    fn probe_transcripts_parse() {
        let ok = "{\"event\":\"ready\",\"helper_version\":\"0.297.0\",\"torch\":\"2.10.0\",\"mps\":true,\"cuda\":false,\"python\":\"3.12.11\"}\n{\"event\":\"done\"}\n";
        assert_eq!(parse_probe(ok), Ok((true, false, "2.10.0".into())));
        assert_eq!(parse_probe("{\"event\":\"error\",\"error\":\"music.wrong_command\"}"), Err("music.wrong_command".into()));
        assert_eq!(parse_probe("garbage"), Err("music.probe_failed".into()));
        assert_eq!(parse_probe(""), Err("music.probe_failed".into()));
    }

    #[test]
    fn presence_needs_the_marker_and_the_size() {
        let f = ManifestFile {
            path: "x/model.bin".into(),
            size: 100,
            sha256: "aa".into(),
            alt: vec![AltHash { size: 7, sha256: "bb".into() }],
        };
        let marker = vec![("x/model.bin".to_string(), 100u64, 55u64)];
        assert_eq!(presence(&f, None, &marker), WeightPresence::Missing);
        assert_eq!(presence(&f, Some((99, 55)), &marker), WeightPresence::Missing);
        assert_eq!(presence(&f, Some((100, 55)), &marker), WeightPresence::Ok);
        assert_eq!(presence(&f, Some((100, 56)), &marker), WeightPresence::Unverified, "a touched file is re-hashed");
        assert_eq!(presence(&f, Some((7, 1)), &[]), WeightPresence::Unverified, "alt size is a candidate");
        assert!(f.accepts(100, "aa") && f.accepts(7, "bb") && !f.accepts(100, "bb"));
        assert_eq!(parse_verified(&verified_marker(&marker)), marker);
    }

    #[test]
    fn the_shipped_manifest_has_no_lm_and_hashes_everything() {
        let m = manifest();
        assert_eq!(m.revision, "19671f406d603126926c1b7e2adc169acbcade22");
        assert!(m.files.len() >= 15);
        for f in &m.files {
            assert_eq!(f.sha256.len(), 64, "{}", f.path);
            assert!(!f.path.contains("lm"), "LM file in manifest: {}", f.path);
            assert!(!f.path.contains(".."), "{}", f.path);
        }
        let total: u64 = m.files.iter().map(|f| f.size).sum();
        assert!(total > 6_000_000_000 && total < 6_600_000_000, "{total}");
    }

    #[test]
    fn download_resumes_and_checks_the_hash() {
        // No network: an existing file with the right hash is kept as is.
        let dir = std::env::temp_dir().join(format!("ir-music-dl-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let dest = dir.join("f.bin");
        std::fs::write(&dest, b"hello").unwrap();
        let ctl = Control::new();
        let mut seen = (0, 0);
        let mut rep = |d: u64, t: u64| seen = (d, t);
        download("http://127.0.0.1:9/never", &dest, &sha256_hex(b"hello"), 5, &ctl, &mut rep).unwrap();
        assert_eq!(seen, (5, 5));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn serialised_step_names_are_the_ids() {
        let all = [
            Step::Uv,
            Step::Python,
            Step::Venv,
            Step::Packages,
            Step::Acestep,
            Step::Helper,
            Step::Weights { files: vec![], download_bytes: 0 },
            Step::Probe,
        ];
        let ts = include_str!("../../../frontend/src/lib/music.ts");
        let list = &ts[ts.find("MUSIC_STEPS = [").unwrap()..];
        let list = &list[..list.find(']').unwrap()];
        for s in all {
            let v = serde_json::to_value(&s).unwrap();
            assert_eq!(v["step"], s.id());
            assert!(list.contains(&format!("\"{}\"", s.id())), "lib/music.ts lacks step {}", s.id());
        }
    }

    #[test]
    fn local_installs_fetch_nothing_and_build_with_the_locked_backends() {
        for reinstall in [false, true] {
            let a = local_install_args("/env/bin/python", "/src/x.tar.gz", reinstall);
            assert!(a.iter().any(|x| x == "--no-build-isolation"), "build backends must come from the lock: {a:?}");
            assert!(a.iter().any(|x| x == "--no-index"), "no index lookup: {a:?}");
            assert!(a.iter().any(|x| x == "--no-deps"), "{a:?}");
            assert!(!a.iter().any(|x| x.contains("index-url") || x.starts_with("http")), "{a:?}");
            assert_eq!(a.last().map(String::as_str), Some("/src/x.tar.gz"));
        }
        // Both build backends are hash-locked (ACE-Step: hatchling, ir_music: setuptools).
        let lock_pkgs: Vec<&str> = REQUIREMENTS_LOCK.lines().filter_map(|l| l.split_once("==").map(|(n, _)| n)).collect();
        for b in ["hatchling", "setuptools"] {
            assert!(lock_pkgs.contains(&b), "{b} is not in requirements.lock");
        }
        assert!(include_str!("../../../../music-helper/pyproject.toml").contains("setuptools.build_meta"));
        // Every local install in this file goes through local_install_args.
        let src = include_str!("setup.rs");
        let body = &src[..src.find("#[cfg(test)]").unwrap()];
        assert_eq!(body.matches("\"--no-deps\"").count(), 1, "a second hand-written install argv");
    }

    #[test]
    fn the_env_marker_follows_the_lock() {
        let m = env_marker();
        assert!(m.starts_with(&sha256_hex(REQUIREMENTS_LOCK.as_bytes())));
        assert!(m.ends_with("ca1e85fe9430179831e6bc6be790c332190a3866"));
    }

    /// The whole setup into a scratch root (`IR_MUSIC_TEST_ROOT`), with the
    /// real weights folder (hashed, reused — nothing downloaded when they
    /// match) and the repo's helper. Network: ~0.5 GB. Skips without the var.
    #[test]
    #[ignore]
    fn music_live_setup_scratch() {
        let Ok(root) = std::env::var("IR_MUSIC_TEST_ROOT") else {
            eprintln!("skipped: set IR_MUSIC_TEST_ROOT");
            return;
        };
        let repo = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../music-helper");
        let l = Layout { root: PathBuf::from(root), checkpoints: crate::music::checkpoints().unwrap(), helper: Some(repo) };
        let plan = SetupPlan::from_probe(&inspect(&l));
        eprintln!("plan: {:?}", plan.iter().map(Step::id).collect::<Vec<_>>());
        let ctl = Control::new();
        let t0 = Instant::now();
        let mut last = String::new();
        let mut on = |p: SetupProgress| {
            if p.step != last {
                eprintln!("[{:>5.1}s] step {}/{} {}", t0.elapsed().as_secs_f32(), p.index + 1, p.steps, p.step);
                last = p.step.clone();
            }
        };
        run(&l, &plan, &ctl, &mut on).expect("setup runs");
        let after = SetupPlan::from_probe(&inspect(&l));
        assert!(after.is_empty(), "still to do: {after:?}");
        eprintln!("done in {:.0}s; env {} bytes", t0.elapsed().as_secs_f32(), dir_size(&l.env()));
    }

    /// Runs only the probe against an environment that is already set up
    /// (`IR_MUSIC_HELPER_DIR` not needed for the probe). Skips when absent.
    #[test]
    #[ignore]
    fn music_live_setup_probe() {
        let Some(l) = Layout::current() else { return };
        if !l.python().exists() {
            eprintln!("skipped: no music environment at {}", l.env().display());
            return;
        }
        let ctl = Control::new();
        let (mps, cuda, torch) = run_probe(&l, &ctl).expect("probe answers");
        eprintln!("probe: mps={mps} cuda={cuda} torch={torch}");
        check_ready(mps, cuda, &torch, &crate::music::locked_torch().unwrap()).expect("ready");
    }
}
