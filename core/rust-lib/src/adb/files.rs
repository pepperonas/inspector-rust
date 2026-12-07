//! File browser of the Android-Werkbank (v0.287.0): list, new folder,
//! rename, delete, download (pull) and upload (push) with progress.
//!
//! Paths only reach the device shell through `sh_quote`; `adb pull/push`
//! get them as plain arguments. With root (`su` present and chosen) the same
//! shell commands run through `su -c`, and a download first copies to
//! `/data/local/tmp` because adb itself cannot read root-only files.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter};

use super::{adb_path, run, sh_quote, valid_serial};

pub const EVENT: &str = "adb-transfer";
pub const ERR_EXISTS: &str = "adb.files.exists";
pub const ERR_NOT_DIR: &str = "adb.files.not_dir";
pub const ERR_DENIED: &str = "adb.files.denied";
pub const ERR_MISSING: &str = "adb.files.missing";
pub const ERR_BAD_NAME: &str = "adb.files.bad_name";
pub const ERR_PROTECTED: &str = "adb.files.protected";
pub const ERR_BUSY: &str = "adb.files.busy";

const T_LIST: Duration = Duration::from_secs(20);
const T_OP: Duration = Duration::from_secs(60);
/// Root downloads are staged in a fresh `mktemp -d` folder under here.
const ROOT_STAGE_PREFIX: &str = "/data/local/tmp/ir-xfer.";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Entry {
    pub name: String,
    /// "dir" | "file" | "link" | "other"
    pub kind: String,
    pub size: u64,
    /// "YYYY-MM-DD HH:MM" as the phone prints it (phone's local time).
    pub modified: String,
    pub perms: String,
    pub target: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Listing {
    pub path: String,
    pub entries: Vec<Entry>,
}

// ── Pure: paths and names ─────────────────────────────────────────────────

/// Absolute, `//` and `.` collapsed, `..` applied textually, no trailing `/`
/// (except the root). None for a relative path or one with NUL/line breaks.
pub fn norm_path(p: &str) -> Option<String> {
    if !p.starts_with('/') || p.contains(['\0', '\n', '\r']) {
        return None;
    }
    let mut parts: Vec<&str> = Vec::new();
    for seg in p.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            s => parts.push(s),
        }
    }
    Some(format!("/{}", parts.join("/")))
}

pub fn join(dir: &str, name: &str) -> String {
    if dir == "/" {
        format!("/{name}")
    } else {
        format!("{dir}/{name}")
    }
}

/// A single path component the user typed (new folder, rename).
pub fn valid_name(n: &str) -> bool {
    !n.is_empty()
        && n.len() <= 255
        && n != "."
        && n != ".."
        && !n.contains(['/', '\0', '\n', '\r'])
}

/// Paths that are never deleted, even after the two-step confirmation:
/// the root and its direct children, and the storage roots.
pub fn deletable(path: &str) -> bool {
    let Some(p) = norm_path(path) else { return false };
    const KEEP: [&str; 6] = [
        "/storage/emulated",
        "/storage/emulated/0",
        "/storage/self/primary",
        "/sdcard/Android",
        "/storage/emulated/0/Android",
        "/data/local",
    ];
    p.matches('/').count() >= 2 && !KEEP.contains(&p.as_str())
}

/// `name`, else `name 2.ext`, `name 3.ext` … — the first not in `taken`.
pub fn free_name(taken: &[String], name: &str) -> String {
    if !taken.iter().any(|t| t == name) {
        return name.to_string();
    }
    let (stem, ext) = match name.rfind('.') {
        Some(i) if i > 0 => (&name[..i], &name[i..]),
        _ => (name, ""),
    };
    (2..)
        .map(|n| format!("{stem} {n}{ext}"))
        .find(|c| !taken.iter().any(|t| t == c))
        .expect("unbounded")
}

/// Wrap a device shell command for root.
pub fn as_root(cmd: &str, root: bool) -> String {
    if root {
        format!("su -c {}", sh_quote(cmd))
    } else {
        cmd.to_string()
    }
}

// ── Pure: `ls -la` ────────────────────────────────────────────────────────

/// Parse toybox `ls -la` output. The name is everything after the time
/// (exactly one space), so names with spaces survive; `.`/`..`/`total` are
/// dropped. Device files (`239,   4` instead of a size) count as "other".
pub fn parse_ls(out: &str) -> Vec<Entry> {
    let mut v = Vec::new();
    for line in out.lines() {
        if line.starts_with("total ") || line.len() < 10 {
            continue;
        }
        let perms = &line[..10];
        let kind = match perms.as_bytes()[0] {
            b'd' => "dir",
            b'-' => "file",
            b'l' => "link",
            b'c' | b'b' | b'p' | b's' => "other",
            _ => continue,
        };
        // Find "YYYY-MM-DD HH:MM " — the name follows it.
        let Some(at) = find_datetime(line) else { continue };
        let modified = line[at..at + 16].to_string();
        let rest = &line[at + 17..];
        let size = line[10..at]
            .split_whitespace()
            .last()
            .and_then(|s| s.parse::<u64>().ok())
            .unwrap_or(0);
        let (name, target) = if kind == "link" {
            match rest.split_once(" -> ") {
                Some((n, t)) => (n.to_string(), Some(t.to_string())),
                None => (rest.to_string(), None),
            }
        } else {
            (rest.to_string(), None)
        };
        if name == "." || name == ".." || name.is_empty() {
            continue;
        }
        v.push(Entry { name, kind: kind.into(), size, modified, perms: perms.into(), target });
    }
    v
}

fn find_datetime(line: &str) -> Option<usize> {
    let b = line.as_bytes();
    let digit = |i: usize| b.get(i).is_some_and(|c| c.is_ascii_digit());
    (10..b.len().saturating_sub(16)).find(|&i| {
        b[i - 1] == b' '
            && (0..4).all(|k| digit(i + k))
            && b[i + 4] == b'-'
            && digit(i + 5)
            && digit(i + 6)
            && b[i + 7] == b'-'
            && digit(i + 8)
            && digit(i + 9)
            && b[i + 10] == b' '
            && digit(i + 11)
            && digit(i + 12)
            && b[i + 13] == b':'
            && digit(i + 14)
            && digit(i + 15)
            && b.get(i + 16) == Some(&b' ')
    })
}

/// adb/ls error text → a sentinel the UI can explain.
pub fn classify_error(e: &str) -> String {
    let l = e.to_lowercase();
    if l.contains("not a directory") {
        ERR_NOT_DIR.into()
    } else if l.contains("permission denied") {
        ERR_DENIED.into()
    } else if l.contains("no such file") {
        ERR_MISSING.into()
    } else {
        e.to_string()
    }
}

// ── Device operations ─────────────────────────────────────────────────────

fn shell(serial: &str, cmd: &str, root: bool, t: Duration) -> Result<String, String> {
    if !valid_serial(serial) {
        return Err("adb.bad_serial".into());
    }
    run(&["-s", serial, "shell", &as_root(cmd, root)], t)
}

pub fn list(serial: &str, path: &str, root: bool) -> Result<Listing, String> {
    let p = norm_path(path).ok_or(ERR_BAD_NAME)?;
    // Trailing slash follows a link to a folder (/sdcard is one).
    let arg = if p == "/" { "/".to_string() } else { format!("{p}/") };
    let out = shell(serial, &format!("ls -la {}", sh_quote(&arg)), root, T_LIST).map_err(|e| classify_error(&e))?;
    let mut entries = parse_ls(&out);
    if entries.is_empty() && out.lines().any(|l| l.contains("Permission denied")) {
        return Err(ERR_DENIED.into());
    }
    entries.sort_by(|a, b| {
        let da = a.kind == "dir";
        let db = b.kind == "dir";
        db.cmp(&da).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    Ok(Listing { path: p, entries })
}

pub fn has_root(serial: &str) -> bool {
    shell(serial, "su -c id", false, Duration::from_secs(8)).is_ok_and(|o| o.contains("uid=0"))
}

pub fn mkdir(serial: &str, dir: &str, name: &str, root: bool) -> Result<String, String> {
    let d = norm_path(dir).ok_or(ERR_BAD_NAME)?;
    if !valid_name(name) {
        return Err(ERR_BAD_NAME.into());
    }
    let t = join(&d, name);
    let q = sh_quote(&t);
    let out = shell(serial, &format!("[ -e {q} ] && echo IR_EXISTS || mkdir {q}"), root, T_OP)
        .map_err(|e| classify_error(&e))?;
    if out.contains("IR_EXISTS") {
        return Err(ERR_EXISTS.into());
    }
    Ok(t)
}

pub fn rename(serial: &str, path: &str, new_name: &str, root: bool) -> Result<String, String> {
    let p = norm_path(path).ok_or(ERR_BAD_NAME)?;
    if !valid_name(new_name) || !deletable(&p) {
        return Err(if valid_name(new_name) { ERR_PROTECTED } else { ERR_BAD_NAME }.into());
    }
    let parent = match p.rfind('/') {
        Some(0) => "/".to_string(),
        Some(i) => p[..i].to_string(),
        None => return Err(ERR_BAD_NAME.into()),
    };
    let t = join(&parent, new_name);
    let (qf, qt) = (sh_quote(&p), sh_quote(&t));
    let out = shell(serial, &format!("[ -e {qt} ] && echo IR_EXISTS || mv {qf} {qt}"), root, T_OP)
        .map_err(|e| classify_error(&e))?;
    if out.contains("IR_EXISTS") {
        return Err(ERR_EXISTS.into());
    }
    if out.to_lowercase().contains("permission denied") {
        return Err(ERR_DENIED.into());
    }
    Ok(t)
}

pub fn delete(serial: &str, paths: &[String], root: bool) -> Result<(), String> {
    let mut qs = Vec::new();
    for p in paths {
        let n = norm_path(p).ok_or(ERR_BAD_NAME)?;
        if !deletable(&n) {
            return Err(ERR_PROTECTED.into());
        }
        qs.push(sh_quote(&n));
    }
    if qs.is_empty() {
        return Ok(());
    }
    let out = shell(serial, &format!("rm -rf {} 2>&1", qs.join(" ")), root, T_OP).map_err(|e| classify_error(&e))?;
    if out.to_lowercase().contains("permission denied") {
        return Err(ERR_DENIED.into());
    }
    Ok(())
}

/// Total size in bytes on the phone (`du -sk`, so rounded to KiB).
fn remote_size(serial: &str, path: &str, root: bool) -> Option<u64> {
    let out = shell(serial, &format!("du -sk {}", sh_quote(path)), root, Duration::from_secs(15)).ok()?;
    parse_du_k(&out)
}

pub fn parse_du_k(out: &str) -> Option<u64> {
    out.lines().filter_map(|l| l.split_whitespace().next()?.parse::<u64>().ok()).max().map(|k| k * 1024)
}

fn local_size(p: &Path) -> u64 {
    let Ok(m) = std::fs::symlink_metadata(p) else { return 0 };
    if m.is_dir() {
        std::fs::read_dir(p)
            .map(|rd| rd.flatten().map(|e| local_size(&e.path())).sum())
            .unwrap_or(0)
    } else {
        m.len()
    }
}

// ── Transfers ─────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Deserialize)]
pub struct RemoteItem {
    pub path: String,
    pub kind: String,
    pub size: u64,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct Progress {
    pub job: u64,
    /// "download" | "upload" | "open"
    pub kind: String,
    /// "running" | "done" | "failed" | "cancelled"
    pub phase: String,
    pub item: String,
    pub index: usize,
    pub count: usize,
    pub done: u64,
    pub total: u64,
    pub error: Option<String>,
    /// Finished files (local for download/open, remote for upload).
    pub paths: Vec<String>,
}

#[derive(Default)]
pub struct TransferState {
    next: AtomicU64,
    running: Mutex<Option<(u64, Arc<AtomicBool>)>>,
}

impl TransferState {
    pub fn cancel(&self) {
        if let Some((_, c)) = self.running.lock().unwrap().as_ref() {
            c.store(true, Ordering::SeqCst);
        }
    }
    fn begin(&self) -> Result<(u64, Arc<AtomicBool>), String> {
        let mut g = self.running.lock().unwrap();
        if g.is_some() {
            return Err(ERR_BUSY.into());
        }
        let job = self.next.fetch_add(1, Ordering::SeqCst) + 1;
        let c = Arc::new(AtomicBool::new(false));
        *g = Some((job, c.clone()));
        Ok((job, c))
    }
    fn end(&self, job: u64) {
        let mut g = self.running.lock().unwrap();
        if g.as_ref().is_some_and(|(j, _)| *j == job) {
            *g = None;
        }
    }
}

fn spawn_adb(args: &[&str]) -> Result<Child, String> {
    let adb = adb_path().ok_or_else(|| super::ERR_NO_ADB.to_string())?;
    Command::new(adb)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("adb spawn: {e}"))
}

enum Outcome {
    Ok,
    Cancelled,
    Failed(String),
}

/// Run an adb transfer, reporting `size()` every 300 ms until it ends.
fn watch(mut child: Child, cancel: &AtomicBool, mut size: impl FnMut() -> u64, mut report: impl FnMut(u64)) -> Outcome {
    let mut err = child.stderr.take();
    let mut out = child.stdout.take();
    let et = std::thread::spawn(move || {
        let mut s = String::new();
        if let Some(e) = err.as_mut() {
            let _ = e.read_to_string(&mut s);
        }
        if let Some(o) = out.as_mut() {
            let _ = o.read_to_string(&mut s);
        }
        s
    });
    let mut last = Instant::now() - Duration::from_secs(1);
    loop {
        if cancel.load(Ordering::SeqCst) {
            let _ = child.kill();
            let _ = child.wait();
            let _ = et.join();
            return Outcome::Cancelled;
        }
        match child.try_wait() {
            Ok(Some(st)) => {
                let text = et.join().unwrap_or_default();
                return if st.success() { Outcome::Ok } else { Outcome::Failed(classify_error(text.trim())) };
            }
            Ok(None) => {}
            Err(e) => return Outcome::Failed(e.to_string()),
        }
        if last.elapsed() >= Duration::from_millis(300) {
            report(size());
            last = Instant::now();
        }
        std::thread::sleep(Duration::from_millis(60));
    }
}

fn split_name(name: &str) -> (&str, Option<&str>) {
    match name.rfind('.') {
        Some(i) if i > 0 && i < name.len() - 1 => (&name[..i], Some(&name[i + 1..])),
        _ => (name, None),
    }
}

fn base_name(p: &str) -> &str {
    p.rsplit('/').next().unwrap_or(p)
}

/// Download items to `dest` (Downloads, or a cache folder for "open").
#[allow(clippy::too_many_arguments)]
pub fn start_pull(
    app: &AppHandle,
    state: &Arc<TransferState>,
    serial: String,
    items: Vec<RemoteItem>,
    root: bool,
    dest: PathBuf,
    kind: &'static str,
) -> Result<u64, String> {
    if !valid_serial(&serial) {
        return Err("adb.bad_serial".into());
    }
    for it in &items {
        norm_path(&it.path).ok_or(ERR_BAD_NAME)?;
    }
    let (job, cancel) = state.begin()?;
    let app = app.clone();
    let st = state.clone();
    std::thread::Builder::new()
        .name("ir-adb-pull".into())
        .spawn(move || {
            let mut p = Progress { job, kind: kind.into(), phase: "running".into(), count: items.len(), ..Default::default() };
            let _ = std::fs::create_dir_all(&dest);
            for (i, it) in items.iter().enumerate() {
                let src = norm_path(&it.path).unwrap_or_default();
                let name = base_name(&src).to_string();
                p.index = i;
                p.item = name.clone();
                p.done = 0;
                p.total = if it.kind == "dir" { remote_size(&serial, &src, root).unwrap_or(0) } else { it.size };
                let _ = app.emit(EVENT, &p);
                // Root: copy to a readable place first.
                let (from, staged) = if root {
                    let stage = match shell(&serial, &root_stage_command(&src), true, Duration::from_secs(600))
                        .map_err(|e| classify_error(&e))
                        .and_then(|out| parse_stage(&out).ok_or_else(|| ERR_DENIED.to_string()))
                    {
                        Ok(d) => d,
                        Err(e) => {
                            p.phase = "failed".into();
                            p.error = Some(e);
                            break;
                        }
                    };
                    let item = format!("{stage}/x");
                    (item, Some(stage))
                } else {
                    (src.clone(), None)
                };
                let (stem, ext) = split_name(&name);
                let target = if it.kind == "dir" {
                    super::apps::free_path(&dest, &name, None)
                } else {
                    super::apps::free_path(&dest, stem, ext)
                };
                let t_str = target.to_string_lossy().into_owned();
                let outcome = match spawn_adb(&["-s", &serial, "pull", "-a", &from, &t_str]) {
                    Ok(child) => {
                        let tgt = target.clone();
                        let (app2, mut p2) = (app.clone(), p.clone());
                        watch(child, &cancel, || local_size(&tgt), |d| {
                            p2.done = d;
                            let _ = app2.emit(EVENT, &p2);
                        })
                    }
                    Err(e) => Outcome::Failed(e),
                };
                if let Some(s) = staged.filter(|s| parse_stage(&format!("IR_STAGE={s}")).is_some()) {
                    let _ = shell(&serial, &format!("rm -rf {}", sh_quote(&s)), true, T_OP);
                }
                match outcome {
                    Outcome::Ok => {
                        p.done = p.total.max(local_size(&target));
                        p.paths.push(t_str);
                    }
                    Outcome::Cancelled => {
                        remove_local(&target);
                        p.phase = "cancelled".into();
                        break;
                    }
                    Outcome::Failed(e) => {
                        remove_local(&target);
                        p.phase = "failed".into();
                        p.error = Some(e);
                        break;
                    }
                }
            }
            if p.phase == "running" {
                p.phase = "done".into();
                match kind {
                    "open" => {
                        if let Some(f) = p.paths.first() {
                            open_pulled(Path::new(f));
                        }
                    }
                    _ => {
                        if let Some(f) = p.paths.first() {
                            crate::commands::reveal_in_file_manager(Path::new(f));
                        }
                    }
                }
            }
            st.end(job);
            let _ = app.emit(EVENT, &p);
        })
        .map_err(|e| e.to_string())?;
    Ok(job)
}

/// The root download as one device shell script: a private `mktemp -d`
/// folder (0700), the copy inside it, owned by the `shell` user (whom adb
/// runs as) and closed to everyone else; on any failure the folder goes.
/// Prints `IR_STAGE=<dir>` on success.
pub fn root_stage_command(src: &str) -> String {
    format!(
        "d=$(mktemp -d {prefix}XXXXXX) || exit 1; \
         if cp -r {src} \"$d/x\" && chown -R shell:shell \"$d\" && chmod -R u+rwX,go-rwx \"$d\"; \
         then echo \"IR_STAGE=$d\"; else rm -rf \"$d\"; exit 1; fi",
        prefix = ROOT_STAGE_PREFIX,
        src = sh_quote(src)
    )
}

/// The staging folder from the script's output — only one of ours
/// (`/data/local/tmp/ir-xfer.<random>`), so cleanup can never aim elsewhere.
pub fn parse_stage(out: &str) -> Option<String> {
    let d = out.lines().find_map(|l| l.trim().strip_prefix("IR_STAGE="))?;
    let rest = d.strip_prefix(ROOT_STAGE_PREFIX)?;
    (!rest.is_empty() && rest.chars().all(|c| c.is_ascii_alphanumeric())).then(|| d.to_string())
}

/// Files that start something when opened (apps, scripts, installers,
/// links). A file from the phone is never launched blindly: these are only
/// shown in Finder.
pub fn launches_code(name: &str) -> bool {
    const RISKY: [&str; 26] = [
        "app", "command", "tool", "terminal", "sh", "zsh", "bash", "csh", "py", "pl", "rb", "pkg", "mpkg", "dmg",
        "jar", "scpt", "scptd", "applescript", "workflow", "action", "fileloc", "inetloc", "webloc", "url",
        "prefpane", "mobileconfig",
    ];
    let lower = name.to_lowercase();
    // A folder ending in `.app` is a bundle; no extension means a possible binary.
    match lower.rsplit_once('.') {
        Some((_, ext)) => RISKY.contains(&ext),
        None => true,
    }
}

/// Mark a pulled file as downloaded (Gatekeeper treats it like a browser
/// download), then open it — or, for anything that launches code, only show
/// it in Finder.
fn open_pulled(p: &Path) {
    let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
    #[cfg(target_os = "macos")]
    {
        let stamp = format!("0081;{:x};InspectorRust;", chrono::Utc::now().timestamp());
        let _ = Command::new("/usr/bin/xattr")
            .args(["-w", "com.apple.quarantine", &stamp])
            .arg(p)
            .status();
    }
    if p.is_dir() || launches_code(name) {
        crate::commands::reveal_in_file_manager(p);
    } else {
        let _ = Command::new("open").arg(p).spawn();
    }
}

fn remove_local(p: &Path) {
    if p.is_dir() {
        let _ = std::fs::remove_dir_all(p);
    } else {
        let _ = std::fs::remove_file(p);
    }
}

/// Upload local files/folders into `dir` on the phone; a taken name gets
/// `name 2.ext` (nothing on the phone is overwritten).
pub fn start_push(
    app: &AppHandle,
    state: &Arc<TransferState>,
    serial: String,
    locals: Vec<String>,
    dir: String,
) -> Result<u64, String> {
    if !valid_serial(&serial) {
        return Err("adb.bad_serial".into());
    }
    let dir = norm_path(&dir).ok_or(ERR_BAD_NAME)?;
    let mut taken: Vec<String> = list(&serial, &dir, false)?.entries.into_iter().map(|e| e.name).collect();
    let mut plan = Vec::new();
    for l in &locals {
        let path = PathBuf::from(l);
        let name = path.file_name().and_then(|n| n.to_str()).ok_or(ERR_BAD_NAME)?.to_string();
        if !valid_name(&name) || !path.exists() {
            return Err(ERR_MISSING.into());
        }
        let free = free_name(&taken, &name);
        taken.push(free.clone());
        plan.push((path, free));
    }
    let (job, cancel) = state.begin()?;
    let app = app.clone();
    let st = state.clone();
    std::thread::Builder::new()
        .name("ir-adb-push".into())
        .spawn(move || {
            let mut p = Progress { job, kind: "upload".into(), phase: "running".into(), count: plan.len(), ..Default::default() };
            for (i, (local, name)) in plan.iter().enumerate() {
                let remote = join(&dir, name);
                p.index = i;
                p.item = name.clone();
                p.done = 0;
                p.total = local_size(local);
                let _ = app.emit(EVENT, &p);
                let l_str = local.to_string_lossy().into_owned();
                let outcome = match spawn_adb(&["-s", &serial, "push", &l_str, &remote]) {
                    Ok(child) => {
                        let (app2, mut p2, ser, rem) = (app.clone(), p.clone(), serial.clone(), remote.clone());
                        let mut last_poll = Instant::now() - Duration::from_secs(2);
                        let mut cached = 0;
                        watch(
                            child,
                            &cancel,
                            || {
                                // One device call per second at most.
                                if last_poll.elapsed() >= Duration::from_secs(1) {
                                    cached = remote_size(&ser, &rem, false).unwrap_or(cached);
                                    last_poll = Instant::now();
                                }
                                cached
                            },
                            |d| {
                                p2.done = d.min(p2.total);
                                let _ = app2.emit(EVENT, &p2);
                            },
                        )
                    }
                    Err(e) => Outcome::Failed(e),
                };
                match outcome {
                    Outcome::Ok => {
                        p.done = p.total;
                        p.paths.push(remote);
                    }
                    other => {
                        // Our own half-written copy (the name was free).
                        let _ = shell(&serial, &format!("rm -rf {}", sh_quote(&remote)), false, T_OP);
                        if let Outcome::Failed(e) = other {
                            p.phase = "failed".into();
                            p.error = Some(e);
                        } else {
                            p.phase = "cancelled".into();
                        }
                        break;
                    }
                }
            }
            if p.phase == "running" {
                p.phase = "done".into();
            }
            st.end(job);
            let _ = app.emit(EVENT, &p);
        })
        .map_err(|e| e.to_string())?;
    Ok(job)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SDCARD: &str = "total 6774
-rw-rw----  1 u0_a295  media_rw  201235 2024-10-03 03:18 !S_U-Bahn-Liniennetz.pdf
drwxrws---  3 u0_a295  media_rw    3452 2025-06-11 22:29 .$Trash$
drwxrws---  2 u0_a295  media_rw    3452 2023-12-28 06:43 Alarms
-rw-rw----  1 u0_a295  media_rw    1234 2025-01-02 10:00 mit  zwei  Leerzeichen.txt
drwxr-xr-x 28 root        root                     6220 2026-12-07 20:52 .
drwxr-xr-x 32 root        root                      831 2022-01-01 01:00 ..
lrw-r--r--    1 root   root         11 2022-01-01 01:00 bin -> /system/bin
crw-------  1 root        root                 239,   4 2023-11-11 09:26 0:0:0:0
";

    #[test]
    fn ls_keeps_names_with_spaces_and_links() {
        let e = parse_ls(SDCARD);
        let names: Vec<&str> = e.iter().map(|x| x.name.as_str()).collect();
        assert_eq!(names, ["!S_U-Bahn-Liniennetz.pdf", ".$Trash$", "Alarms", "mit  zwei  Leerzeichen.txt", "bin", "0:0:0:0"]);
        assert_eq!(e[0].size, 201235);
        assert_eq!(e[0].modified, "2024-10-03 03:18");
        assert_eq!(e[1].kind, "dir");
        assert_eq!(e[4].kind, "link");
        assert_eq!(e[4].target.as_deref(), Some("/system/bin"));
        assert_eq!(e[5].kind, "other");
    }

    #[test]
    fn paths_normalise_and_refuse_relative() {
        assert_eq!(norm_path("/sdcard//DCIM/./x/../").as_deref(), Some("/sdcard/DCIM"));
        assert_eq!(norm_path("/../..").as_deref(), Some("/"));
        assert_eq!(norm_path("sdcard"), None);
        assert_eq!(norm_path("/a\nb"), None);
        assert_eq!(join("/", "x"), "/x");
        assert_eq!(join("/sdcard", "x"), "/sdcard/x");
    }

    #[test]
    fn protected_paths_are_never_deleted() {
        for p in ["/", "/sdcard", "/system", "/storage/emulated/0", "/sdcard/Android", "/sdcard/x/../..", "rel/x"] {
            assert!(!deletable(p), "{p}");
        }
        for p in ["/sdcard/Download/a.pdf", "/sdcard/DCIM/Camera", "/data/local/tmp/x"] {
            assert!(deletable(p), "{p}");
        }
    }

    #[test]
    fn names_and_free_names() {
        assert!(valid_name("Neuer Ordner"));
        for bad in ["", ".", "..", "a/b", "a\nb"] {
            assert!(!valid_name(bad), "{bad:?}");
        }
        let taken = vec!["a.pdf".to_string(), "a 2.pdf".to_string(), "dir".to_string()];
        assert_eq!(free_name(&taken, "a.pdf"), "a 3.pdf");
        assert_eq!(free_name(&taken, "dir"), "dir 2");
        assert_eq!(free_name(&taken, "b.pdf"), "b.pdf");
        assert_eq!(free_name(&[".bashrc".to_string()], ".bashrc"), ".bashrc 2");
    }

    #[test]
    fn root_wrapping_quotes_the_whole_command() {
        let inner = format!("rm -rf {}", sh_quote("/data/x'y"));
        let w = as_root(&inner, true);
        assert!(w.starts_with("su -c '"));
        assert_eq!(as_root("ls", false), "ls");
        // A real shell unwraps it back to the inner command.
        let out = std::process::Command::new("sh").arg("-c").arg(format!("printf %s {}", sh_quote(&inner))).output().unwrap();
        assert_eq!(String::from_utf8_lossy(&out.stdout), inner);
    }

    #[test]
    fn errors_become_sentinels() {
        assert_eq!(classify_error("ls: /data/: Permission denied"), ERR_DENIED);
        assert_eq!(classify_error("ls: /x/: No such file or directory"), ERR_MISSING);
        assert_eq!(classify_error("ls: /etc/hosts/: Not a directory"), ERR_NOT_DIR);
        assert_eq!(parse_du_k("353639\t/sdcard/Download\n"), Some(353639 * 1024));
        assert_eq!(parse_du_k("du: x: Permission denied\n12\t/x\n"), Some(12 * 1024));
    }

    #[test]
    fn root_staging_is_private_and_cleanup_stays_ours() {
        let c = root_stage_command("/data/x'y");
        assert!(c.contains("mktemp -d /data/local/tmp/ir-xfer.XXXXXX"));
        assert!(c.contains("chmod -R u+rwX,go-rwx"));
        assert!(!c.contains("a+r"));
        assert!(c.contains("rm -rf \"$d\"; exit 1"));
        assert!(c.contains(&sh_quote("/data/x'y")));
        // Valid shell, also after the `su -c '…'` wrapping.
        for script in [c.clone(), as_root(&c, true).trim_start_matches("su -c ").to_string()] {
            let st = std::process::Command::new("sh").args(["-n", "-c", &script]).status().unwrap();
            assert!(st.success(), "{script}");
        }
        assert_eq!(parse_stage("IR_STAGE=/data/local/tmp/ir-xfer.Ab12Cd\n").as_deref(), Some("/data/local/tmp/ir-xfer.Ab12Cd"));
        for bad in ["IR_STAGE=/data", "IR_STAGE=/data/local/tmp/ir-xfer.", "IR_STAGE=/data/local/tmp/ir-xfer.a/../..", "nothing"] {
            assert_eq!(parse_stage(bad), None, "{bad}");
        }
    }

    #[test]
    fn launchers_are_shown_not_opened() {
        for n in ["Run.command", "x.app", "Setup.PKG", "a.webloc", "tool.jar", "script.sh", "binary"] {
            assert!(launches_code(n), "{n}");
        }
        for n in ["photo.jpg", "doc.pdf", "notes.txt", "song.mp3"] {
            assert!(!launches_code(n), "{n}");
        }
    }

    #[test]
    fn only_one_transfer_at_a_time() {
        let s = TransferState::default();
        let (j, _) = s.begin().unwrap();
        assert_eq!(s.begin().unwrap_err(), ERR_BUSY);
        s.end(j);
        assert!(s.begin().is_ok());
    }

    /// Read-only, real phone: `IR_ADB_SERIAL=<serial> cargo test -p inspector-rust-core --lib files_live -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn files_live() {
        let serial = std::env::var("IR_ADB_SERIAL").expect("IR_ADB_SERIAL");
        for p in ["/sdcard", "/", "/sdcard/Download"] {
            let l = list(&serial, p, false).unwrap();
            println!("{p}: {} entries, e.g. {:?}", l.entries.len(), l.entries.iter().take(3).map(|e| &e.name).collect::<Vec<_>>());
            assert!(!l.entries.is_empty());
        }
        assert_eq!(list(&serial, "/data", false).unwrap_err(), ERR_DENIED);
        println!("root: {}", has_root(&serial));
    }
}
