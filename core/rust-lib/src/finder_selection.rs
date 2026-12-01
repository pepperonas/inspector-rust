//! Read the current Finder selection via AppleScript (`osascript`).
//!
//! macOS Finder exposes its selection through AppleEvents. We shell
//! out to `/usr/bin/osascript` rather than linking ScriptingBridge —
//! the script is 6 lines, the round-trip is ~30 ms cold, and we sidestep
//! every objc / runtime quirk.
//!
//! ## TCC requirements
//!
//! For osascript to actually drive Finder from a Hardened-Runtime app,
//! three things must align:
//!
//! 1. The bundle has the `com.apple.security.automation.apple-events`
//!    entitlement (declared in `entitlements.plist`).
//! 2. `Info.plist` carries `NSAppleEventsUsageDescription` — the
//!    permission-prompt copy macOS shows the user. We inject this in
//!    `scripts/install-macos.sh` post-build, since the Tauri bundler
//!    has no first-class field for arbitrary Info.plist keys.
//! 3. The user grants Automation → Finder in System Settings → Privacy
//!    & Security → Automation. The TCC prompt fires on the first call.
//!
//! When the user denies (or hasn't been prompted yet on a stale grant),
//! osascript returns errno -1743 ("not authorized to send AppleEvents
//! to Finder"). We translate that to [`ERR_AUTOMATION_DENIED`] so the
//! frontend can show a tailored "open System Settings" banner instead
//! of a generic error.

use std::path::PathBuf;

/// Sentinel returned to the frontend when Automation→Finder is not
/// authorised. Mirrors the existing `ax.permission_denied` /
/// `screen.permission_denied` sentinels (expander, OCR).
pub const ERR_AUTOMATION_DENIED: &str = "finder.automation_denied";

/// Read the current Finder selection. Returns the list of POSIX
/// paths of every selected item (files + folders), or an empty list
/// when nothing is selected. v0.35.2+: a 2-second watchdog kills the
/// osascript process if Finder is hung, so the Ctrl+Shift+F hotkey
/// can't wedge the popup indefinitely on a frozen Finder.
#[cfg(target_os = "macos")]
pub fn read() -> Result<Vec<PathBuf>, String> {
    use crate::osascript_util::{run_osascript, OsaResult};
    use std::time::Duration;

    // The script iterates Finder's selection, coerces each item to an
    // `alias` (works for both files and folders, fails silently for
    // weird items like network mount placeholders), and emits the
    // POSIX path, each followed by NUL. ⚠️ NOT a newline: a macOS file name
    // may itself contain a line break, and a crafted name would split into a
    // fake second path. NUL is the one byte a path can never contain.
    const SCRIPT: &str = r#"set z to (character id 0)
tell application "Finder"
    set sel to selection
    set out to ""
    repeat with x in sel
        try
            set out to out & POSIX path of (x as alias) & z
        end try
    end repeat
    return out
end tell"#;

    // 2 s — more headroom than the frontmost-app probe because
    // Finder genuinely can take ~100-300 ms when a large selection
    // is open + a slow network volume is mounted, but still well
    // below the user's patience threshold for "hotkey did nothing".
    let output = match run_osascript(SCRIPT, Duration::from_secs(2)) {
        OsaResult::Done(out) => out,
        OsaResult::TimedOut => {
            return Err(
                "finder selection: osascript timed out after 2 s (Finder hung?)".into(),
            );
        }
        OsaResult::SpawnFailed(e) => return Err(format!("osascript spawn failed: {e}")),
    };

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        // -1743 = errAEEventNotPermitted (TCC Automation denied)
        // -600 = procNotFound (Finder isn't running — basically never
        //        happens, but treat it as "no selection" rather than an
        //        error so the popup just shows nothing).
        if stderr.contains("-1743")
            || stderr.contains("not allowed")
            || stderr.contains("not authorized")
        {
            return Err(ERR_AUTOMATION_DENIED.into());
        }
        if stderr.contains("-600") {
            return Ok(Vec::new());
        }
        return Err(format!("osascript: {}", stderr.trim()));
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    Ok(split_nul_paths(&stdout).into_iter().filter(|p| p.symlink_metadata().is_ok()).collect())
}

#[cfg(not(target_os = "macos"))]
pub fn read() -> Result<Vec<PathBuf>, String> {
    Err("finder selection: only supported on macOS".into())
}

// ── Working folder: one source for touch/echo/mkdir/terminal/daisy + footer ──

/// What the file-manager commands will act on, shown in the popup footer.
/// `dir` is the working folder; `selected` the first few selected items;
/// `selected_count` how many are selected in total.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct FinderContext {
    pub dir: String,
    pub selected: Vec<String>,
    pub selected_count: usize,
    /// The folder comes from the selection (not from the window/Desktop).
    pub from_selection: bool,
}

/// How many selected paths the context reads (a 5 000-item selection must
/// not turn the footer probe into a slow AppleScript loop).
#[cfg(target_os = "macos")]
const CONTEXT_MAX_SELECTED: usize = 20;

/// The working folder. The FIRST selected item decides: a folder is the
/// working folder itself, a file means the folder it sits in. Nothing usable
/// selected → Finder's insertion location (front window, else Desktop). Pure:
/// `is_dir` is injected so the rule is testable without a filesystem.
pub fn work_dir(
    selection: &[PathBuf],
    insertion: &std::path::Path,
    is_dir: impl Fn(&std::path::Path) -> bool,
) -> (PathBuf, bool) {
    for p in selection {
        if is_dir(p) {
            return (p.clone(), true);
        }
        if let Some(parent) = p.parent().filter(|d| !d.as_os_str().is_empty() && is_dir(d)) {
            return (parent.to_path_buf(), true);
        }
    }
    (insertion.to_path_buf(), false)
}

/// Split NUL-terminated paths (osascript appends one `\n` to the output).
/// Each field is taken verbatim — no trimming, a path may end in a space.
pub fn split_nul_paths(out: &str) -> Vec<PathBuf> {
    out.strip_suffix('\n')
        .unwrap_or(out)
        .split('\0')
        .filter(|f| !f.is_empty())
        .map(PathBuf::from)
        .collect()
}

/// Parse the context script's output, NUL-separated (see `read` for why not
/// newlines): the insertion location, the selection count, then up to
/// `CONTEXT_MAX_SELECTED` paths. A count that doesn't parse means the output
/// isn't what the script writes → reject it rather than guess.
pub fn parse_context_output(out: &str) -> Option<(PathBuf, usize, Vec<PathBuf>)> {
    let body = out.strip_suffix('\n').unwrap_or(out);
    let mut fields = body.split('\0');
    let insertion = fields.next().filter(|f| !f.is_empty())?;
    let count = fields.next()?.parse().ok()?;
    let sel = fields.filter(|f| !f.is_empty()).map(PathBuf::from).collect();
    Some((PathBuf::from(insertion), count, sel))
}

/// One Finder round trip: insertion location + selection → `FinderContext`.
#[cfg(target_os = "macos")]
pub fn context() -> Result<FinderContext, String> {
    use crate::osascript_util::{run_osascript, OsaResult};
    use std::time::Duration;
    let script = format!(
        r#"set z to (character id 0)
tell application "Finder"
    -- Virtual windows (Computer, Recents, a search) have no real folder:
    -- the insertion location can't become an alias there → the Desktop.
    try
        set ins to POSIX path of (insertion location as alias)
    on error
        set ins to POSIX path of (path to desktop folder)
    end try
    set out to ins & z
    set sel to selection
    set n to count of sel
    set out to out & n & z
    set m to n
    if m > {max} then set m to {max}
    repeat with i from 1 to m
        try
            set out to out & POSIX path of ((item i of sel) as alias) & z
        end try
    end repeat
    return out
end tell"#,
        max = CONTEXT_MAX_SELECTED
    );
    let output = match run_osascript(&script, Duration::from_secs(2)) {
        OsaResult::Done(o) => o,
        OsaResult::TimedOut => return Err("finder context: osascript timed out (Finder hung?)".into()),
        OsaResult::SpawnFailed(e) => return Err(format!("osascript spawn failed: {e}")),
    };
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        if stderr.contains("-1743") || stderr.contains("not allowed") || stderr.contains("not authorized") {
            return Err(ERR_AUTOMATION_DENIED.into());
        }
        return Err(format!("osascript: {}", stderr.trim()));
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let (insertion, count, sel) =
        parse_context_output(&text).ok_or("finder context: unexpected Finder output")?;
    // Only paths that really exist count — never a folder that a parse quirk
    // made up. The insertion location must be an existing folder.
    if !insertion.is_dir() {
        return Err(format!("finder context: not a folder: {}", insertion.display()));
    }
    let sel: Vec<PathBuf> = sel.into_iter().filter(|p| p.symlink_metadata().is_ok()).collect();
    let (dir, from_selection) = work_dir(&sel, &insertion, |p| p.is_dir());
    Ok(FinderContext {
        dir: dir.display().to_string(),
        selected: sel.iter().map(|p| p.display().to_string()).collect(),
        selected_count: count,
        from_selection,
    })
}

/// Windows: the front Explorer folder (no selection read yet).
#[cfg(target_os = "windows")]
pub fn context() -> Result<FinderContext, String> {
    Ok(FinderContext {
        dir: front_dir()?.display().to_string(),
        selected: Vec::new(),
        selected_count: 0,
        from_selection: false,
    })
}

// ── touch / mkdir in the front Finder window's folder ────────────────────────

/// Validate a user-supplied **relative path** for file/folder creation and
/// return it as a safe `PathBuf` relative to the target folder. Allows nested
/// structure (`a/b/c.txt`, `mkdir a/b`) but can never escape the target folder:
/// absolute paths, `..` traversal, NUL, and shell/Windows-reserved characters
/// are rejected. `/` is the separator everywhere; `\` is also a separator on
/// Windows. Empty components (`a//b`, trailing slash) are skipped. Pure +
/// unit-tested.
#[cfg(any(target_os = "macos", target_os = "windows", test))]
fn sanitize_relpath(name: &str) -> Result<std::path::PathBuf, String> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err("name is empty".into());
    }
    if trimmed.contains('\0') {
        return Err("name contains a NUL byte".into());
    }
    if trimmed.starts_with('/') || trimmed.starts_with('\\') {
        return Err("path must be relative (no leading '/')".into());
    }
    let split = |c: char| c == '/' || (cfg!(target_os = "windows") && c == '\\');
    let mut rel = std::path::PathBuf::new();
    for raw in trimmed.split(split) {
        let comp = raw.trim();
        if comp.is_empty() {
            continue; // skip a//b, trailing slash, etc.
        }
        if comp == "." || comp == ".." {
            return Err("path components can't be '.' or '..'".into());
        }
        if comp
            .chars()
            .any(|c| matches!(c, ':' | '*' | '?' | '"' | '<' | '>' | '|'))
        {
            return Err(r#"name contains an invalid character (: * ? " < > |)"#.into());
        }
        rel.push(comp);
    }
    if rel.as_os_str().is_empty() {
        return Err("name is empty".into());
    }
    Ok(rel)
}

/// POSIX path of the folder where Finder would create a new item — the
/// frontmost window's target, or the Desktop if no window is open
/// (`insertion location`). Needs the Automation→Finder TCC grant.
/// The working folder for touch/echo/mkdir/terminal: the selected folder, the
/// folder of a selected file, else Finder's insertion location (see
/// `work_dir`). The same source the popup footer shows.
#[cfg(target_os = "macos")]
fn front_dir() -> Result<PathBuf, String> {
    context().map(|c| PathBuf::from(c.dir))
}

/// Best-effort: select the freshly-created item in Finder so the user
/// sees it appear. Failures are ignored (the file/folder already exists).
#[cfg(target_os = "macos")]
fn reveal_in_finder(path: &std::path::Path) {
    use crate::osascript_util::run_osascript;
    use std::time::Duration;
    let escaped = path
        .display()
        .to_string()
        .replace('\\', "\\\\")
        .replace('"', "\\\"");
    let script = format!(
        r#"tell application "Finder" to reveal (POSIX file "{escaped}" as alias)"#,
    );
    let _ = run_osascript(&script, Duration::from_secs(2));
}

/// Prefix of the error for a `>` onto an existing file (the frontend shows a
/// hint to use `>>`).
pub const ERR_EXISTS: &str = "touch.exists:";

/// Write `content` to `path`, or add it to the end with `append` (`>>`).
#[cfg(any(target_os = "macos", target_os = "windows", test))]
fn write_or_append(path: &std::path::Path, content: &str, append: bool) -> Result<(), String> {
    use std::io::Write;
    if append {
        let mut f = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
            .map_err(|e| format!("open for append failed: {e}"))?;
        f.write_all(content.as_bytes()).map_err(|e| format!("append failed: {e}"))
    } else {
        std::fs::write(path, content).map_err(|e| format!("create file failed: {e}"))
    }
}

/// Create a file at relative path `name` in the front Finder folder, creating
/// any intermediate directories (`touch a/b/c.txt`). Errors if the file already
/// exists. Returns the absolute path created.
#[cfg(target_os = "macos")]
pub fn create_file(name: &str, content: &str, append: bool) -> Result<PathBuf, String> {
    let rel = sanitize_relpath(name)?;
    let path = front_dir()?.join(&rel);
    // `>` never overwrites an existing file (that would silently destroy it);
    // `>>` adds to it, like the shell.
    if path.exists() && !append {
        return Err(format!("{ERR_EXISTS}{}", path.display()));
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("create parent folders failed: {e}"))?;
    }
    // `content` is empty for a plain `touch <name>`; non-empty when the user
    // wrote `touch <name> > <text>`.
    write_or_append(&path, content, append)?;
    reveal_in_finder(&path);
    Ok(path)
}

/// Create a folder at relative path `name` in the front Finder folder, creating
/// any intermediate directories (`mkdir a/b`). Idempotent (no error if it
/// already exists). Returns the absolute path created.
#[cfg(target_os = "macos")]
pub fn create_dir(name: &str) -> Result<PathBuf, String> {
    let rel = sanitize_relpath(name)?;
    let path = front_dir()?.join(&rel);
    std::fs::create_dir_all(&path).map_err(|e| format!("create folder failed: {e}"))?;
    reveal_in_finder(&path);
    Ok(path)
}

// ── touch / mkdir in the front Explorer window's folder (Windows) ─────────────
//
// Windows analog of the macOS Finder path above. macOS asks Finder for its
// `insertion location` via osascript; Windows has no equivalent single query,
// so we (1) find the frontmost File Explorer window natively by walking the
// top-level z-order for the first `CabinetWClass` window, then (2) resolve
// that window's current folder to a filesystem path via the `Shell.Application`
// COM object — driven from PowerShell, mirroring the osascript shell-out. If
// no Explorer window is open we fall back to the Desktop, exactly like Finder's
// insertion-location → Desktop behaviour.

/// HWND (as `isize`) of the frontmost File Explorer window, or `None` when
/// no Explorer window is open. Walks the top-level z-order from the top and
/// returns the first visible window whose class is `CabinetWClass` (the
/// standard File Explorer window class). Our own popup sits above it in the
/// z-order but has a different class, so it's skipped.
#[cfg(target_os = "windows")]
fn topmost_explorer_hwnd() -> Option<isize> {
    use windows::Win32::UI::WindowsAndMessaging::{
        GetClassNameW, GetTopWindow, GetWindow, IsWindowVisible, GW_HWNDNEXT,
    };
    unsafe {
        let mut h = GetTopWindow(None).ok()?;
        loop {
            if h.0.is_null() {
                break;
            }
            if IsWindowVisible(h).as_bool() {
                let mut buf = [0u16; 256];
                let n = GetClassNameW(h, &mut buf);
                if n > 0 {
                    let class = String::from_utf16_lossy(&buf[..n as usize]);
                    if class == "CabinetWClass" {
                        return Some(h.0 as isize);
                    }
                }
            }
            h = match GetWindow(h, GW_HWNDNEXT) {
                Ok(next) => next,
                Err(_) => break,
            };
        }
    }
    None
}

/// Run a PowerShell snippet with a watchdog timeout, returning trimmed
/// stdout on success. Windows analog of `osascript_util::run_osascript`:
/// a hung Shell COM call can't wedge the popup indefinitely.
#[cfg(target_os = "windows")]
fn run_powershell(script: &str, timeout: std::time::Duration) -> Option<String> {
    use std::io::Read;
    use std::process::{Command, Stdio};
    use std::time::Instant;

    let mut child = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;

    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_status)) => {
                let mut stdout = String::new();
                if let Some(mut s) = child.stdout.take() {
                    let _ = s.read_to_string(&mut stdout);
                }
                return Some(stdout);
            }
            Ok(None) => {
                if start.elapsed() >= timeout {
                    let _ = child.kill();
                    let _ = child.wait();
                    tracing::warn!("finder(win): powershell timed out after {timeout:?}");
                    return None;
                }
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            Err(_) => {
                let _ = child.kill();
                return None;
            }
        }
    }
}

/// Read the window title for an HWND. Used to detect the active tab in
/// Windows 11 tabbed Explorer (the title shows the active tab's name).
#[cfg(target_os = "windows")]
fn explorer_window_title(hwnd: isize) -> Option<String> {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::GetWindowTextW;
    unsafe {
        let h = HWND(hwnd as *mut _);
        let mut buf = [0u16; 512];
        let n = GetWindowTextW(h, &mut buf);
        if n > 0 {
            Some(String::from_utf16_lossy(&buf[..n as usize]))
        } else {
            None
        }
    }
}

/// Extract the active tab's display name from a Windows 11 Explorer title.
///
/// Formats observed (note: the separator is EN DASH U+2013, not ASCII hyphen):
/// - Single tab:  `Downloads \u{2013} Explorer`
/// - Multi tab:   `Downloads und 2 weitere Registerkarten \u{2013} Explorer`
/// - English:     `Downloads and 2 more tabs \u{2013} File Explorer`
/// - Older Win10: `Downloads - File Explorer` (ASCII hyphen)
///
/// Returns `None` if the title cannot be parsed.
#[cfg(any(target_os = "windows", test))]
fn active_tab_name_from_title(title: &str) -> Option<String> {
    // The separator between the tab name and "Explorer" can be:
    //   " \u{2013} " (EN DASH, Win11)  or  " - " (ASCII hyphen, Win10).
    // Find the LAST occurrence of either separator followed by an Explorer
    // suffix. We search right-to-left so folder names that happen to
    // contain " - " (rare but possible) are handled correctly.
    let separators: &[&str] = &[" \u{2013} ", " - "];
    let mut best_split: Option<usize> = None;

    for sep in separators {
        if let Some(idx) = title.rfind(sep) {
            let after = &title[idx + sep.len()..];
            // Suffix must be one of: "Explorer", "File Explorer", "Datei-Explorer"
            let after_trimmed = after.trim_end();
            if after_trimmed == "Explorer"
                || after_trimmed == "File Explorer"
                || after_trimmed == "Datei-Explorer"
            {
                // Pick the rightmost separator (largest idx).
                if best_split.is_none_or(|prev| idx > prev) {
                    best_split = Some(idx);
                }
            }
        }
    }

    let name = best_split.map(|idx| title[..idx].trim_end())?;
    if name.is_empty() {
        return None;
    }

    // Strip the tab-count suffix: " und N weitere Registerkarte[n]" (German)
    // or " and N more tab[s]" (English).
    let tab_name = strip_tab_count_suffix(name);
    if tab_name.is_empty() {
        None
    } else {
        Some(tab_name.to_string())
    }
}

/// Strip " und N weitere Registerkarte[n]" / " and N more tab[s]" from the end.
#[cfg(any(target_os = "windows", test))]
fn strip_tab_count_suffix(s: &str) -> &str {
    // Look for " und " or " and " followed by a digit — simple scan.
    // German: " und 2 weitere Registerkarten"
    if let Some(idx) = s.rfind(" und ") {
        let after = &s[idx + 5..];
        if after.starts_with(|c: char| c.is_ascii_digit())
            && (after.contains("weitere Registerkarte"))
        {
            return s[..idx].trim_end();
        }
    }
    // English: " and 2 more tabs"
    if let Some(idx) = s.rfind(" and ") {
        let after = &s[idx + 5..];
        if after.starts_with(|c: char| c.is_ascii_digit()) && after.contains("more tab") {
            return s[..idx].trim_end();
        }
    }
    s
}

/// Resolve an Explorer window HWND to its current folder's filesystem path
/// via `Shell.Application`. For Windows 11 tabbed Explorer we disambiguate
/// by matching the active tab's `LocationName` (derived from the window title)
/// against the COM windows collection. Returns `None` on any failure or for
/// non-filesystem locations (This PC, Control Panel, …) whose `Path` is empty.
#[cfg(target_os = "windows")]
fn explorer_path_for_hwnd(hwnd: isize) -> Option<String> {
    // Determine the active tab name so we can pick the right Shell window
    // when multiple tabs share the same HWND (Windows 11).
    let tab_filter = explorer_window_title(hwnd)
        .as_deref()
        .and_then(active_tab_name_from_title)
        .unwrap_or_default();

    // Build the PowerShell script. If we have a tab name, match by
    // LocationName and take the last hit (handles duplicate tab names —
    // the last instance is typically the most recently focused). Without a
    // tab name we fall back to taking the first path (pre-Win11 behaviour).
    let script = if tab_filter.is_empty() {
        // Legacy / single-tab: take the first window with matching HWND.
        format!(
            "$ErrorActionPreference='SilentlyContinue';\
             $t={hwnd};\
             $sh=New-Object -ComObject Shell.Application;\
             foreach($w in $sh.Windows()){{try{{if([int64]$w.HWND -eq $t)\
             {{$p=$w.Document.Folder.Self.Path;if($p){{Write-Output $p}};break}}}}catch{{}}}}"
        )
    } else {
        // Win11 tabbed: match LocationName to the active tab title.
        // Take the LAST match so duplicate-named tabs resolve to the newest.
        // PowerShell escaping: the tab name comes from GetWindowText and is
        // safe (no user input injection), but we single-quote it anyway.
        let escaped = tab_filter.replace('\'', "''"); // PS single-quote escape
        format!(
            "$ErrorActionPreference='SilentlyContinue';\
             $t={hwnd};$n='{escaped}';\
             $sh=New-Object -ComObject Shell.Application;$r='';\
             foreach($w in $sh.Windows()){{try{{if([int64]$w.HWND -eq $t -and $w.LocationName -eq $n)\
             {{$p=$w.Document.Folder.Self.Path;if($p){{$r=$p}}}}}}catch{{}}}};\
             if($r){{Write-Output $r}}"
        )
    };
    let out = run_powershell(&script, std::time::Duration::from_secs(3))?;
    let p = out.trim().to_string();
    if p.is_empty() {
        None
    } else {
        Some(p)
    }
}

/// First open Explorer window whose folder is a real filesystem path. Used as
/// a fallback when the precise frontmost-HWND/active-tab match misses (some
/// Win11 tab layouts) — better to land in *an* Explorer folder than to dump
/// the new item onto the Desktop.
#[cfg(target_os = "windows")]
fn first_explorer_path() -> Option<String> {
    let script = "$ErrorActionPreference='SilentlyContinue';\
         $sh=New-Object -ComObject Shell.Application;\
         foreach($w in $sh.Windows()){try{$p=$w.Document.Folder.Self.Path;\
         if($p -and (Test-Path -LiteralPath $p)){Write-Output $p;break}}catch{}}";
    let out = run_powershell(script, std::time::Duration::from_secs(3))?;
    let p = out.trim().to_string();
    if p.is_empty() {
        None
    } else {
        Some(p)
    }
}

/// Folder where a new item should be created — the frontmost Explorer
/// window's folder, or the Desktop when no Explorer window is open.
#[cfg(target_os = "windows")]
fn front_dir() -> Result<PathBuf, String> {
    if let Some(hwnd) = topmost_explorer_hwnd() {
        if let Some(p) = explorer_path_for_hwnd(hwnd) {
            return Ok(PathBuf::from(p));
        }
    }
    // The precise match missed — take any open Explorer folder before Desktop.
    if let Some(p) = first_explorer_path() {
        return Ok(PathBuf::from(p));
    }
    dirs::desktop_dir().ok_or_else(|| "no active Explorer window and no Desktop folder".into())
}

/// Best-effort: open Explorer with the freshly-created item selected so the
/// user sees it appear (the Windows analog of Finder reveal). `raw_arg` is
/// used because explorer.exe parses its own command line and is picky about
/// the `/select,"<path>"` form.
#[cfg(target_os = "windows")]
fn reveal_in_explorer(path: &std::path::Path) {
    use std::os::windows::process::CommandExt;
    use std::process::Command;
    let arg = format!("/select,\"{}\"", path.display());
    let _ = Command::new("explorer.exe").raw_arg(arg).spawn();
}

/// Create a file at relative path `name` in the front Explorer folder, creating
/// any intermediate directories (`touch a\b\c.txt`). Errors if the file already
/// exists. Returns the absolute path created.
#[cfg(target_os = "windows")]
pub fn create_file(name: &str, content: &str, append: bool) -> Result<PathBuf, String> {
    let rel = sanitize_relpath(name)?;
    let path = front_dir()?.join(&rel);
    // `>` never overwrites an existing file (that would silently destroy it);
    // `>>` adds to it, like the shell.
    if path.exists() && !append {
        return Err(format!("{ERR_EXISTS}{}", path.display()));
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("create parent folders failed: {e}"))?;
    }
    // `content` is empty for a plain `touch <name>`; non-empty when the user
    // wrote `touch <name> > <text>`.
    write_or_append(&path, content, append)?;
    reveal_in_explorer(&path);
    Ok(path)
}

/// Create a folder at relative path `name` in the front Explorer folder,
/// creating any intermediate directories (`mkdir a\b`). Idempotent (no error if
/// it already exists). Returns the absolute path created.
#[cfg(target_os = "windows")]
pub fn create_dir(name: &str) -> Result<PathBuf, String> {
    let rel = sanitize_relpath(name)?;
    let path = front_dir()?.join(&rel);
    std::fs::create_dir_all(&path).map_err(|e| format!("create folder failed: {e}"))?;
    reveal_in_explorer(&path);
    Ok(path)
}

/// Open a terminal at the front Finder folder. Prefers **iTerm2** (the
/// user's terminal) if installed, falling back to Terminal.app. Returns
/// the directory opened.
/// Wrap `s` in POSIX single quotes for safe use in a shell `cd` (handles
/// spaces, `$`, etc.; embedded `'` becomes `'\''`). Pure + unit-tested.
#[cfg(any(target_os = "macos", test))]
pub fn sh_squote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

/// Escape a string for embedding inside an AppleScript double-quoted literal
/// (`"\""` and `"\\"`). Pure + unit-tested.
#[cfg(any(target_os = "macos", test))]
pub fn osa_escape(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

#[cfg(target_os = "macos")]
pub(crate) fn iterm_installed() -> bool {
    if std::path::Path::new("/Applications/iTerm.app").exists() {
        return true;
    }
    dirs::home_dir()
        .map(|h| h.join("Applications/iTerm.app").exists())
        .unwrap_or(false)
}

#[cfg(target_os = "macos")]
pub fn open_terminal() -> Result<PathBuf, String> {
    open_terminal_at(front_dir()?)
}

/// A terminal window in `dir` (iTerm2 when installed, else Terminal).
#[cfg(target_os = "macos")]
pub fn open_terminal_at(dir: PathBuf) -> Result<PathBuf, String> {
    use std::process::Command;
    let dir_str = dir.to_string_lossy().to_string();

    // iTerm2 first, if installed. `open -b … <dir>` opens iTerm but does NOT
    // cd into the folder, so drive it with AppleScript: a new window + an
    // explicit `cd '<dir>'`. (Terminal.app, by contrast, honours the folder
    // arg to `open -a` directly.) Through the run_osascript WATCHDOG like
    // every other osascript call in this file — a raw `.status()` here had no
    // timeout, so a hung/permission-dialog-blocked iTerm wedged the caller
    // indefinitely (the exact scenario the watchdog exists for). iTerm cold
    // launch can exceed the usual 2 s, hence the more generous cap.
    if iterm_installed() {
        use crate::osascript_util::{run_osascript, OsaResult};
        let cd_cmd = format!("cd {}", sh_squote(&dir_str));
        let script = format!(
            "tell application \"iTerm\"\n\
                 activate\n\
                 create window with default profile\n\
                 tell current session of current window to write text \"{}\"\n\
             end tell",
            osa_escape(&cd_cmd)
        );
        let ok = match run_osascript(&script, std::time::Duration::from_secs(8)) {
            OsaResult::Done(out) => out.status.success(),
            OsaResult::TimedOut | OsaResult::SpawnFailed(_) => false,
        };
        if ok {
            return Ok(dir);
        }
        // fall through to Terminal.app on any iTerm failure
    }

    // Terminal.app — `open -a Terminal <dir>` opens a new window already at
    // the directory.
    let status = Command::new("/usr/bin/open")
        .args(["-a", "Terminal"])
        .arg(&dir)
        .status()
        .map_err(|e| format!("open Terminal failed: {e}"))?;
    if !status.success() {
        return Err("failed to open a terminal".into());
    }
    Ok(dir)
}

/// Open a terminal at the front Explorer folder (Windows). Prefers **Windows
/// Terminal** (`wt.exe -d <dir>`, the default on Windows 11), falling back to
/// PowerShell, then `cmd.exe` — each launched in its own console window with
/// the working directory set to the folder. Returns the directory opened.
///
/// **Windows runtime-unverified** — written compile-clean against the std
/// `CommandExt` API; validated for compilation but not yet exercised on a real
/// Windows box.
#[cfg(target_os = "windows")]
pub fn open_terminal() -> Result<PathBuf, String> {
    use std::os::windows::process::CommandExt;
    use std::process::Command;
    // CREATE_NEW_CONSOLE — give the spawned shell its own visible window
    // (a GUI app's children don't inherit a console otherwise).
    const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;

    let dir = front_dir()?;

    // 1) Windows Terminal — its own GUI window, opens directly at `-d <dir>`.
    //    (wt.exe is reachable via the App Execution Alias on Win11.)
    if Command::new("wt.exe").arg("-d").arg(&dir).spawn().is_ok() {
        return Ok(dir);
    }
    // 2) PowerShell in a fresh console, started in the folder.
    if Command::new("powershell.exe")
        .arg("-NoExit")
        .current_dir(&dir)
        .creation_flags(CREATE_NEW_CONSOLE)
        .spawn()
        .is_ok()
    {
        return Ok(dir);
    }
    // 3) cmd.exe fallback.
    Command::new("cmd.exe")
        .arg("/K")
        .current_dir(&dir)
        .creation_flags(CREATE_NEW_CONSOLE)
        .spawn()
        .map_err(|e| format!("open terminal failed: {e}"))?;
    Ok(dir)
}

#[cfg(test)]
mod relpath_tests {
    use super::sanitize_relpath;
    use std::path::PathBuf;

    #[test]
    fn accepts_plain_names_and_trims() {
        assert_eq!(sanitize_relpath("notes.txt").unwrap(), PathBuf::from("notes.txt"));
        assert_eq!(sanitize_relpath("  spaced.md  ").unwrap(), PathBuf::from("spaced.md"));
        assert_eq!(sanitize_relpath("My Folder").unwrap(), PathBuf::from("My Folder"));
        assert_eq!(sanitize_relpath("archive.tar.gz").unwrap(), PathBuf::from("archive.tar.gz"));
        // Leading dot (hidden file) is allowed — it's not "." or "..".
        assert_eq!(sanitize_relpath(".gitignore").unwrap(), PathBuf::from(".gitignore"));
        assert_eq!(sanitize_relpath("Über.txt").unwrap(), PathBuf::from("Über.txt"));
    }

    #[test]
    fn accepts_nested_relative_paths() {
        assert_eq!(
            sanitize_relpath("a/b/c.txt").unwrap(),
            PathBuf::from("a").join("b").join("c.txt")
        );
        assert_eq!(
            sanitize_relpath("neuesVerzeichnis/neuesUnterverzeichnis").unwrap(),
            PathBuf::from("neuesVerzeichnis").join("neuesUnterverzeichnis")
        );
        // Collapses empty components (double slash, trailing slash).
        assert_eq!(sanitize_relpath("a//b/").unwrap(), PathBuf::from("a").join("b"));
        // Per-component trimming.
        assert_eq!(sanitize_relpath("a / b").unwrap(), PathBuf::from("a").join("b"));
    }

    #[test]
    fn rejects_empty_or_whitespace() {
        assert!(sanitize_relpath("").is_err());
        assert!(sanitize_relpath("   ").is_err());
        assert!(sanitize_relpath("\t").is_err());
        assert!(sanitize_relpath("/").is_err());
    }

    #[test]
    fn rejects_absolute_and_traversal_so_creation_cant_escape() {
        assert!(sanitize_relpath("/etc/passwd").is_err()); // absolute
        assert!(sanitize_relpath("\\etc").is_err()); // absolute (backslash root)
        assert!(sanitize_relpath("..").is_err());
        assert!(sanitize_relpath("../secret").is_err());
        assert!(sanitize_relpath("a/../../b").is_err()); // traversal mid-path
        assert!(sanitize_relpath(".").is_err());
        assert!(sanitize_relpath("  ..  ").is_err());
    }

    #[test]
    fn rejects_reserved_characters() {
        assert!(sanitize_relpath("C:evil").is_err()); // drive/stream colon
        assert!(sanitize_relpath("na*me").is_err());
        assert!(sanitize_relpath("na?me").is_err());
        assert!(sanitize_relpath(r#"na"me"#).is_err());
        assert!(sanitize_relpath("na<me").is_err());
        assert!(sanitize_relpath("na>me").is_err());
        assert!(sanitize_relpath("na|me").is_err());
    }

    #[test]
    fn rejects_nul_byte() {
        assert!(sanitize_relpath("evil\0name").is_err());
        assert!(sanitize_relpath("a/ev\0il/b").is_err());
    }
}

#[cfg(test)]
mod quote_tests {
    use super::{osa_escape, sh_squote};

    #[test]
    fn sh_squote_wraps_and_escapes() {
        assert_eq!(sh_squote("/Users/martin"), "'/Users/martin'");
        // Spaces are handled by the surrounding quotes (Google Drive case).
        assert_eq!(sh_squote("/Users/martin/My Drive"), "'/Users/martin/My Drive'");
        // An embedded single quote → '\'' so the shell sees a literal '.
        assert_eq!(sh_squote("a'b"), "'a'\\''b'");
    }

    #[test]
    fn osa_escape_escapes_backslash_and_quote() {
        assert_eq!(osa_escape("cd '/x'"), "cd '/x'");
        assert_eq!(osa_escape(r#"a"b"#), "a\\\"b");
        assert_eq!(osa_escape(r"a\b"), "a\\\\b");
        // Order matters: backslash first, then quote.
        assert_eq!(osa_escape(r#"\""#), "\\\\\\\"");
    }
}

#[cfg(test)]
mod title_parse_tests {
    use super::active_tab_name_from_title;

    #[test]
    fn win11_german_multi_tab_en_dash() {
        // Real-world title observed on Win11 DE with 3 tabs, Desktop active.
        let title = "Desktop und 2 weitere Registerkarten \u{2013} Explorer";
        assert_eq!(
            active_tab_name_from_title(title),
            Some("Desktop".to_string())
        );
    }

    #[test]
    fn win11_german_single_tab_en_dash() {
        let title = "Downloads \u{2013} Explorer";
        assert_eq!(
            active_tab_name_from_title(title),
            Some("Downloads".to_string())
        );
    }

    #[test]
    fn win11_english_multi_tab() {
        let title = "Documents and 3 more tabs \u{2013} File Explorer";
        assert_eq!(
            active_tab_name_from_title(title),
            Some("Documents".to_string())
        );
    }

    #[test]
    fn win10_ascii_hyphen() {
        let title = "Downloads - File Explorer";
        assert_eq!(
            active_tab_name_from_title(title),
            Some("Downloads".to_string())
        );
    }

    #[test]
    fn win11_singular_registerkarte() {
        // 1 additional tab: "Registerkarte" (singular)
        let title = "Projekte und 1 weitere Registerkarte \u{2013} Explorer";
        assert_eq!(
            active_tab_name_from_title(title),
            Some("Projekte".to_string())
        );
    }

    #[test]
    fn folder_name_with_spaces() {
        let title = "My Documents \u{2013} Explorer";
        assert_eq!(
            active_tab_name_from_title(title),
            Some("My Documents".to_string())
        );
    }

    #[test]
    fn datei_explorer_suffix() {
        let title = "Downloads \u{2013} Datei-Explorer";
        assert_eq!(
            active_tab_name_from_title(title),
            Some("Downloads".to_string())
        );
    }

    #[test]
    fn returns_none_for_unparseable() {
        assert_eq!(active_tab_name_from_title(""), None);
        assert_eq!(active_tab_name_from_title("Some Random Window"), None);
    }
}

#[cfg(test)]
mod write_tests {
    use super::write_or_append;

    #[test]
    fn create_writes_exactly_and_append_adds_to_the_end() {
        let dir = std::env::temp_dir().join(format!("ir-touch-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("notiz.md");
        let md = "# Titel\n\n> Zitat mit \"Quotes\"\n    Code\tTab\n";
        write_or_append(&p, md, false).unwrap();
        assert_eq!(std::fs::read_to_string(&p).unwrap(), md);
        write_or_append(&p, "noch eine Zeile\n", true).unwrap();
        assert_eq!(std::fs::read_to_string(&p).unwrap(), format!("{md}noch eine Zeile\n"));
        // `>>` onto a missing file creates it.
        let q = dir.join("neu.txt");
        write_or_append(&q, "a\n", true).unwrap();
        assert_eq!(std::fs::read_to_string(&q).unwrap(), "a\n");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod context_tests {
    use super::{parse_context_output, work_dir};
    use std::path::{Path, PathBuf};

    fn dirs(list: &'static [&'static str]) -> impl Fn(&Path) -> bool {
        move |p: &Path| list.iter().any(|d| Path::new(d) == p)
    }
    const DIRS: &[&str] = &["/Users/m/docs", "/Users/m/docs/sub", "/Users/m/Desktop"];

    #[test]
    fn a_selected_file_means_its_folder() {
        let sel = [PathBuf::from("/Users/m/docs/sub/notiz.md")];
        assert_eq!(work_dir(&sel, Path::new("/Users/m/docs"), dirs(DIRS)), (PathBuf::from("/Users/m/docs/sub"), true));
    }

    #[test]
    fn a_selected_folder_is_the_working_folder_itself() {
        let sel = [PathBuf::from("/Users/m/docs/sub")];
        assert_eq!(work_dir(&sel, Path::new("/Users/m/docs"), dirs(DIRS)), (PathBuf::from("/Users/m/docs/sub"), true));
    }

    #[test]
    fn no_selection_falls_back_to_the_insertion_location() {
        assert_eq!(work_dir(&[], Path::new("/Users/m/Desktop"), dirs(DIRS)), (PathBuf::from("/Users/m/Desktop"), false));
        // A selected item whose folder doesn't exist (gone, unmounted) is skipped.
        let sel = [PathBuf::from("/Volumes/weg/a.md")];
        assert!(!work_dir(&sel, Path::new("/Users/m/docs"), dirs(DIRS)).1);
    }

    #[test]
    fn the_first_selected_item_decides() {
        let sel = [PathBuf::from("/Users/m/docs/a.md"), PathBuf::from("/Users/m/docs/sub")];
        assert_eq!(work_dir(&sel, Path::new("/x"), dirs(DIRS)).0, PathBuf::from("/Users/m/docs"));
    }

    #[test]
    fn the_script_output_is_parsed() {
        let out = "/Users/m/docs/\x003\0/Users/m/docs/a.md\0/Users/m/docs/b.md\0\n";
        let (ins, n, sel) = parse_context_output(out).unwrap();
        assert_eq!(ins, PathBuf::from("/Users/m/docs/"));
        assert_eq!(n, 3);
        assert_eq!(sel, vec![PathBuf::from("/Users/m/docs/a.md"), PathBuf::from("/Users/m/docs/b.md")]);
        assert_eq!(parse_context_output("/Desktop/\x000\0\n").unwrap().2.len(), 0);
        assert!(parse_context_output("").is_none());
    }

    #[test]
    fn a_line_break_in_a_name_cannot_forge_a_second_path() {
        // A crafted file name "x\n/Users/m/Library/LaunchAgents" must stay
        // ONE path — with newline separators it became two, and the forged
        // one could redirect touch/echo.
        let evil = "/Users/m/docs/x\n/Users/m/Library/LaunchAgents";
        let out = format!("/Users/m/docs/\x001\0{evil}\0\n");
        let (_, _, sel) = parse_context_output(&out).unwrap();
        assert_eq!(sel, vec![PathBuf::from(evil)]);
        // The same for a crafted FOLDER name in the window path.
        let out = "/tmp/a\n/Users/m/Library/LaunchAgents/\x000\0\n";
        let (ins, n, _) = parse_context_output(out).unwrap();
        assert_eq!(ins, PathBuf::from("/tmp/a\n/Users/m/Library/LaunchAgents/"));
        assert_eq!(n, 0);
        assert_eq!(super::split_nul_paths(&format!("{evil}\0/a b \0\n")).len(), 2);
    }

    #[test]
    fn output_in_the_old_newline_shape_is_rejected() {
        assert!(parse_context_output("/Users/m/docs/\n3\n/Users/m/docs/a.md\n").is_none());
    }
}

#[cfg(all(test, target_os = "macos"))]
mod context_live {
    /// `cargo test -p inspector-rust-core --lib finder_context_live -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn finder_context_live() {
        let t = std::time::Instant::now();
        let c = super::context();
        println!("{c:?} in {:?}", t.elapsed());
        assert!(c.is_ok());
    }
}
