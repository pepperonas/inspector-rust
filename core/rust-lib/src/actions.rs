//! The action library: what a gesture, a mouse button or a keyboard shortcut
//! can do beyond the built-ins of `gestures::bindings::BindingAction`.
//!
//! The types and rules here are pure and tested (window rectangles, the
//! menu path, script approval); `macos` at the bottom carries them out.
//!
//! ⚠️ Scripts: bindings travel between Macs (device sync, backups). A shell
//! command or AppleScript therefore only runs on a Mac where it was SAVED IN
//! THE EDITOR — the save records the script's hash in `actions.approved`
//! (never synced, never in a backup). A script that arrived any other way is
//! refused until the user opens the rule and saves it here.

use crate::db::DbHandle;
use crate::window_snap::Rect;
use serde::{Deserialize, Serialize};

/// Where a window goes on its screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WindowLayout {
    Maximize,
    Left,
    Right,
    Top,
    Bottom,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
    LeftThird,
    CenterThird,
    RightThird,
    LeftTwoThirds,
    RightTwoThirds,
    /// Same size, middle of the screen.
    Center,
    /// Same relative place on the next display.
    NextDisplay,
    /// Back to where it was before the last layout action.
    Restore,
}

impl WindowLayout {
    #[cfg(test)]
    pub const ALL: [WindowLayout; 17] = [
        WindowLayout::Maximize,
        WindowLayout::Left,
        WindowLayout::Right,
        WindowLayout::Top,
        WindowLayout::Bottom,
        WindowLayout::TopLeft,
        WindowLayout::TopRight,
        WindowLayout::BottomLeft,
        WindowLayout::BottomRight,
        WindowLayout::LeftThird,
        WindowLayout::CenterThird,
        WindowLayout::RightThird,
        WindowLayout::LeftTwoThirds,
        WindowLayout::RightTwoThirds,
        WindowLayout::Center,
        WindowLayout::NextDisplay,
        WindowLayout::Restore,
    ];

    /// The layout as fractions of the screen (x, y, w, h); `None` for the
    /// layouts that depend on the window (centre, next display, restore).
    pub fn fraction(self) -> Option<(f64, f64, f64, f64)> {
        const T: f64 = 1.0 / 3.0;
        Some(match self {
            WindowLayout::Maximize => (0.0, 0.0, 1.0, 1.0),
            WindowLayout::Left => (0.0, 0.0, 0.5, 1.0),
            WindowLayout::Right => (0.5, 0.0, 0.5, 1.0),
            WindowLayout::Top => (0.0, 0.0, 1.0, 0.5),
            WindowLayout::Bottom => (0.0, 0.5, 1.0, 0.5),
            WindowLayout::TopLeft => (0.0, 0.0, 0.5, 0.5),
            WindowLayout::TopRight => (0.5, 0.0, 0.5, 0.5),
            WindowLayout::BottomLeft => (0.0, 0.5, 0.5, 0.5),
            WindowLayout::BottomRight => (0.5, 0.5, 0.5, 0.5),
            WindowLayout::LeftThird => (0.0, 0.0, T, 1.0),
            WindowLayout::CenterThird => (T, 0.0, T, 1.0),
            WindowLayout::RightThird => (2.0 * T, 0.0, T, 1.0),
            WindowLayout::LeftTwoThirds => (0.0, 0.0, 2.0 * T, 1.0),
            WindowLayout::RightTwoThirds => (T, 0.0, 2.0 * T, 1.0),
            WindowLayout::Center | WindowLayout::NextDisplay | WindowLayout::Restore => return None,
        })
    }
}

fn center_of(r: Rect) -> (f64, f64) {
    (r.x + r.w / 2.0, r.y + r.h / 2.0)
}

/// The screen a window is on: the one holding its centre, else the one it
/// overlaps most, else the first. Pure.
pub fn screen_of(window: Rect, screens: &[Rect]) -> Option<usize> {
    let (cx, cy) = center_of(window);
    if let Some(i) = screens.iter().position(|s| cx >= s.x && cx < s.x + s.w && cy >= s.y && cy < s.y + s.h) {
        return Some(i);
    }
    let overlap = |s: &Rect| {
        let w = (window.x + window.w).min(s.x + s.w) - window.x.max(s.x);
        let h = (window.y + window.h).min(s.y + s.h) - window.y.max(s.y);
        if w > 0.0 && h > 0.0 {
            w * h
        } else {
            0.0
        }
    };
    screens
        .iter()
        .enumerate()
        .max_by(|a, b| overlap(a.1).total_cmp(&overlap(b.1)))
        .map(|(i, _)| i)
}

/// Where `window` goes for `layout`. `previous` is its frame before the last
/// layout action (for `Restore`). `None` = nothing to do (no screen, no
/// second display, nothing to restore). Pure.
pub fn target_rect(layout: WindowLayout, window: Rect, screens: &[Rect], previous: Option<Rect>) -> Option<Rect> {
    let at = screen_of(window, screens)?;
    let screen = screens[at];
    if let Some((fx, fy, fw, fh)) = layout.fraction() {
        return Some(crate::window_palette::fraction_to_rect(fx, fy, fw, fh, screen));
    }
    match layout {
        WindowLayout::Center => {
            let (w, h) = (window.w.min(screen.w), window.h.min(screen.h));
            Some(Rect::new(screen.x + (screen.w - w) / 2.0, screen.y + (screen.h - h) / 2.0, w, h))
        }
        WindowLayout::NextDisplay => {
            if screens.len() < 2 {
                return None;
            }
            let to = screens[(at + 1) % screens.len()];
            // Same place and share of the screen, measured from its corner.
            let (rx, ry) = ((window.x - screen.x) / screen.w, (window.y - screen.y) / screen.h);
            let (rw, rh) = ((window.w / screen.w).min(1.0), (window.h / screen.h).min(1.0));
            let (w, h) = (rw * to.w, rh * to.h);
            let x = (to.x + rx * to.w).clamp(to.x, to.x + to.w - w);
            let y = (to.y + ry * to.h).clamp(to.y, to.y + to.h - h);
            Some(Rect::new(x, y, w, h))
        }
        WindowLayout::Restore => previous,
        _ => None,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SystemAction {
    MissionControl,
    AppExpose,
    ShowDesktop,
    Launchpad,
    Lock,
    DisplaySleep,
    PlayPause,
    NextTrack,
    PrevTrack,
    BrightnessUp,
    BrightnessDown,
}

impl SystemAction {
    #[cfg(test)]
    pub const ALL: [SystemAction; 11] = [
        SystemAction::MissionControl,
        SystemAction::AppExpose,
        SystemAction::ShowDesktop,
        SystemAction::Launchpad,
        SystemAction::Lock,
        SystemAction::DisplaySleep,
        SystemAction::PlayPause,
        SystemAction::NextTrack,
        SystemAction::PrevTrack,
        SystemAction::BrightnessUp,
        SystemAction::BrightnessDown,
    ];

    /// The system-defined key (`NX_KEYTYPE_*`) of a media or brightness action.
    pub fn media_key(self) -> Option<i64> {
        Some(match self {
            SystemAction::BrightnessUp => 2,
            SystemAction::BrightnessDown => 3,
            SystemAction::PlayPause => 16,
            SystemAction::NextTrack => 17,
            SystemAction::PrevTrack => 18,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClickButton {
    Middle,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AppAction {
    /// Hide the frontmost app.
    Hide,
    /// Quit the frontmost app.
    Quit,
    /// Switch to the app used before (⌘Tab).
    LastApp,
}

pub const MAX_SCRIPT_CHARS: usize = 4000;
pub const MAX_TEXT_CHARS: usize = 4000;
pub const MAX_SEQUENCE_STEPS: usize = 8;
pub const MAX_PAUSE_MS: u32 = 5000;
/// A script that runs longer is ended.
pub const SCRIPT_TIMEOUT_S: u64 = 30;

/// `Datei > Exportieren > PDF …` → its parts. At least a menu and an item,
/// at most five levels; `>` or `→` separate. Pure.
pub fn parse_menu_path(path: &str) -> Result<Vec<String>, String> {
    let parts: Vec<String> = path.split(['>', '→']).map(|p| p.trim().to_string()).collect();
    // A name starting with `-` would reach osascript as an option.
    if parts.len() < 2 || parts.iter().any(|p| p.is_empty() || p.starts_with('-')) {
        return Err(crate::i18n::t("act.err.menu_path"));
    }
    if parts.len() > 5 {
        return Err(crate::i18n::t("act.err.menu_depth"));
    }
    Ok(parts)
}

/// The AppleScript that clicks a menu item of the frontmost app. The path
/// parts are passed as ARGUMENTS (`on run argv`), never spliced into the
/// script text. Pure.
pub fn menu_script(depth: usize) -> String {
    // item 1 = menu bar item, item 2..n-1 = submenus, item n = the entry.
    let mut target = String::from("menu bar item (item 1 of argv) of menu bar 1");
    for i in 2..=depth {
        target = format!("menu item (item {i} of argv) of menu 1 of {target}");
    }
    format!(
        "on run argv\ntell application \"System Events\" to tell (first application process whose frontmost is true)\nclick {target}\nend tell\nend run"
    )
}

/// The fingerprint a script is approved under: its kind and its exact text.
pub fn script_hash(kind: &str, text: &str) -> String {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    h.update(kind.as_bytes());
    h.update([0]);
    h.update(text.as_bytes());
    format!("{:x}", h.finalize())
}

/// Setting with the approved script hashes, one per line. Bound to this Mac.
pub const KEY_APPROVED: &str = "actions.approved";
const MAX_APPROVED: usize = 400;

pub fn parse_approved(stored: &str) -> Vec<String> {
    stored
        .lines()
        .map(str::trim)
        .filter(|l| l.len() == 64 && l.chars().all(|c| c.is_ascii_hexdigit()))
        .map(str::to_string)
        .collect()
}

/// `current` plus `add`, newest last, without doubles, capped. Pure.
pub fn with_approved(current: Vec<String>, add: &[String]) -> Vec<String> {
    let mut out: Vec<String> = current.into_iter().filter(|h| !add.contains(h)).collect();
    for h in add {
        if !out.contains(h) {
            out.push(h.clone());
        }
    }
    let skip = out.len().saturating_sub(MAX_APPROVED);
    out.split_off(skip)
}

/// Record these scripts as written by the user on this Mac.
pub fn approve(db: &DbHandle, hashes: &[String]) {
    if hashes.is_empty() {
        return;
    }
    let stored = crate::settings::get(db, KEY_APPROVED).ok().flatten().unwrap_or_default();
    let next = with_approved(parse_approved(&stored), hashes).join("\n");
    if next != stored {
        let _ = crate::settings::set(db, KEY_APPROVED, &next);
    }
}

/// The scripts a save WROTE: in the new list and not in the stored one. Only
/// these were typed (or changed) by the user just now; a script that was
/// already stored — maybe from a sync or a backup — is not approved by
/// saving something else. Pure.
pub fn newly_written(before: &[String], after: &[String]) -> Vec<String> {
    after.iter().filter(|h| !before.contains(h)).cloned().collect()
}

/// Which of `hashes` are not approved on this Mac.
pub fn unapproved(db: &DbHandle, hashes: &[String]) -> bool {
    !hashes.is_empty() && {
        let stored = crate::settings::get(db, KEY_APPROVED).ok().flatten().unwrap_or_default();
        let ok = parse_approved(&stored);
        hashes.iter().any(|h| !ok.contains(h))
    }
}

pub fn is_approved(db: &DbHandle, hash: &str) -> bool {
    let stored = crate::settings::get(db, KEY_APPROVED).ok().flatten().unwrap_or_default();
    parse_approved(&stored).iter().any(|h| h == hash)
}

#[cfg(target_os = "macos")]
pub mod macos {
    use super::*;
    use std::ffi::c_void;
    use std::sync::Mutex;

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct CGPoint {
        x: f64,
        y: f64,
    }

    #[link(name = "CoreFoundation", kind = "framework")]
    extern "C" {
        fn CFRelease(cf: *const c_void);
        fn CFRetain(cf: *const c_void) -> *const c_void;
        fn CFEqual(a: *const c_void, b: *const c_void) -> u8;
    }
    #[link(name = "CoreGraphics", kind = "framework")]
    extern "C" {
        fn CGEventCreate(source: *mut c_void) -> *mut c_void;
        fn CGEventGetLocation(event: *mut c_void) -> CGPoint;
        fn CGEventCreateMouseEvent(source: *mut c_void, mouse_type: u32, pos: CGPoint, button: u32) -> *mut c_void;
        fn CGEventPost(tap: u32, event: *mut c_void);
    }

    /// The window the last layout action moved, and where it was before.
    struct Previous {
        window: usize,
        frame: Rect,
    }
    static PREVIOUS: Mutex<Option<Previous>> = Mutex::new(None);

    /// Arrange the focused window. Needs Accessibility. `Err` says why
    /// nothing happened.
    pub fn arrange(layout: WindowLayout) -> Result<(), String> {
        // SAFETY: the focused window is a retained AX element we release (or
        // hand to PREVIOUS, which releases the one it replaces).
        unsafe {
            let win = crate::window_snap::macos::focused_window().ok_or_else(|| crate::i18n::t("act.err.no_window"))?;
            let Some(frame) = crate::window_snap::macos::window_frame(win) else {
                CFRelease(win);
                return Err(crate::i18n::t("act.err.no_window"));
            };
            let screens = crate::window_snap::macos::screens_topleft();
            let mut prev = PREVIOUS.lock().unwrap_or_else(|e| e.into_inner());
            let before = prev
                .as_ref()
                .filter(|p| CFEqual(p.window as *const c_void, win) != 0)
                .map(|p| p.frame);
            let Some(target) = target_rect(layout, frame, &screens, before) else {
                CFRelease(win);
                return Err(crate::i18n::t(match layout {
                    WindowLayout::NextDisplay => "act.err.one_display",
                    WindowLayout::Restore => "act.err.nothing_to_restore",
                    _ => "act.err.no_window",
                }));
            };
            crate::window_palette::macos::set_window_frame(win, target);
            if layout == WindowLayout::Restore {
                if let Some(p) = prev.take() {
                    CFRelease(p.window as *const c_void);
                }
                CFRelease(win);
            } else if before.is_some() {
                // A second layout in a row: the frame to go back to stays the
                // one from before the first.
                CFRelease(win);
            } else {
                if let Some(p) = prev.replace(Previous { window: CFRetain(win) as usize, frame }) {
                    CFRelease(p.window as *const c_void);
                }
                CFRelease(win);
            }
        }
        Ok(())
    }

    /// A click of the middle or right button where the pointer is.
    pub fn click(button: ClickButton) {
        let (down, up, number) = match button {
            ClickButton::Right => (3, 4, 1),
            ClickButton::Middle => (25, 26, 2),
        };
        // SAFETY: every created event is released; null results are checked.
        unsafe {
            let probe = CGEventCreate(std::ptr::null_mut());
            if probe.is_null() {
                return;
            }
            let pos = CGEventGetLocation(probe);
            CFRelease(probe as *const c_void);
            for ty in [down, up] {
                let e = CGEventCreateMouseEvent(std::ptr::null_mut(), ty, pos, number);
                if e.is_null() {
                    return;
                }
                CGEventPost(0, e);
                CFRelease(e as *const c_void);
            }
        }
    }

    /// Press and release a system-defined key (media, brightness).
    pub fn media_key(key: i64) {
        use objc2::runtime::{AnyClass, AnyObject};
        use objc2::{msg_send, MainThreadMarker};
        let _ = MainThreadMarker::new();
        #[repr(C)]
        #[derive(Clone, Copy)]
        struct NSPoint {
            x: f64,
            y: f64,
        }
        // SAFETY: `NSPoint` is two f64, the layout of CGPoint/NSPoint.
        unsafe impl objc2::Encode for NSPoint {
            const ENCODING: objc2::Encoding = objc2::Encoding::Struct("CGPoint", &[objc2::Encoding::Double, objc2::Encoding::Double]);
        }
        let Some(cls) = AnyClass::get(c"NSEvent") else { return };
        for down in [true, false] {
            let flags: usize = if down { 0xa00 } else { 0xb00 };
            let data1: isize = ((key << 16) | (if down { 0xa } else { 0xb } << 8)) as isize;
            // SAFETY: NSEvent's documented class constructor; the returned
            // event and its CGEvent are autoreleased / owned by the event.
            unsafe {
                let ev: *mut AnyObject = msg_send![cls,
                    otherEventWithType: 14usize,
                    location: NSPoint { x: 0.0, y: 0.0 },
                    modifierFlags: flags,
                    timestamp: 0.0f64,
                    windowNumber: 0isize,
                    context: std::ptr::null::<AnyObject>(),
                    subtype: 8i16,
                    data1: data1,
                    data2: -1isize];
                if ev.is_null() {
                    return;
                }
                let cg: *mut c_void = msg_send![ev, CGEvent];
                if !cg.is_null() {
                    CGEventPost(0, cg);
                }
            }
        }
    }

    fn spawn_quiet(program: &str, args: &[&str]) {
        let _ = std::process::Command::new(program)
            .args(args)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn();
    }

    pub fn system(action: SystemAction) -> Result<(), String> {
        const MC: &str = "/System/Applications/Mission Control.app/Contents/MacOS/Mission Control";
        if let Some(key) = action.media_key() {
            media_key(key);
            return Ok(());
        }
        match action {
            SystemAction::MissionControl => spawn_quiet(MC, &[]),
            SystemAction::ShowDesktop => spawn_quiet(MC, &["1"]),
            SystemAction::AppExpose => spawn_quiet(MC, &["2"]),
            SystemAction::Launchpad => {
                // macOS 26 replaced Launchpad with the Apps view.
                let app = ["/System/Applications/Launchpad.app", "/System/Applications/Apps.app"]
                    .into_iter()
                    .find(|p| std::path::Path::new(p).exists())
                    .ok_or_else(|| crate::i18n::t("act.err.no_launchpad"))?;
                spawn_quiet("/usr/bin/open", &[app]);
            }
            SystemAction::Lock => crate::system_commands::system_lock().map_err(|e| e.to_string())?,
            SystemAction::DisplaySleep => spawn_quiet("/usr/bin/pmset", &["displaysleepnow"]),
            _ => {}
        }
        Ok(())
    }

    /// Hide or quit the frontmost app.
    pub fn frontmost(quit: bool) {
        use objc2::msg_send;
        use objc2::runtime::{AnyClass, AnyObject};
        // SAFETY: plain AppKit getters on the shared workspace; nulls checked.
        unsafe {
            let Some(cls) = AnyClass::get(c"NSWorkspace") else { return };
            let ws: *mut AnyObject = msg_send![cls, sharedWorkspace];
            if ws.is_null() {
                return;
            }
            let app: *mut AnyObject = msg_send![ws, frontmostApplication];
            if app.is_null() {
                return;
            }
            let _: bool = if quit { msg_send![app, terminate] } else { msg_send![app, hide] };
        }
    }

    /// Click a menu item of the frontmost app by its path.
    pub fn menu(parts: &[String]) -> Result<(), String> {
        let out = std::process::Command::new("/usr/bin/osascript")
            .arg("-e")
            .arg(menu_script(parts.len()))
            .args(parts)
            .stdin(std::process::Stdio::null())
            .output()
            .map_err(|e| e.to_string())?;
        if out.status.success() {
            Ok(())
        } else {
            let err = String::from_utf8_lossy(&out.stderr);
            tracing::warn!("menu action failed: {}", err.trim());
            Err(crate::i18n::tf("act.err.menu_missing", &[("path", &parts.join(" > "))]))
        }
    }

    /// Run a script with a time limit. `shell` = zsh, else AppleScript.
    pub fn script(text: &str, shell: bool) -> Result<(), String> {
        use std::io::Read;
        let mut cmd = if shell {
            let mut c = std::process::Command::new("/bin/zsh");
            c.arg("-lc").arg(text);
            c
        } else {
            let mut c = std::process::Command::new("/usr/bin/osascript");
            c.arg("-e").arg(text);
            c
        };
        let mut child = cmd
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .map_err(|e| e.to_string())?;
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(SCRIPT_TIMEOUT_S);
        loop {
            match child.try_wait().map_err(|e| e.to_string())? {
                Some(status) if status.success() => return Ok(()),
                Some(_) => {
                    let mut err = String::new();
                    if let Some(mut s) = child.stderr.take() {
                        let _ = s.read_to_string(&mut err);
                    }
                    return Err(err.lines().last().unwrap_or("exit ≠ 0").trim().chars().take(160).collect());
                }
                None if std::time::Instant::now() >= deadline => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(crate::i18n::tf("act.err.timeout", &[("s", &SCRIPT_TIMEOUT_S.to_string())]));
                }
                None => std::thread::sleep(std::time::Duration::from_millis(40)),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn screen() -> Rect {
        Rect::new(0.0, 25.0, 1500.0, 900.0)
    }

    #[test]
    fn every_fixed_layout_stays_on_its_screen() {
        let s = screen();
        for l in WindowLayout::ALL {
            let Some((fx, fy, fw, fh)) = l.fraction() else { continue };
            assert!(fx >= 0.0 && fy >= 0.0 && fx + fw <= 1.0 + 1e-9 && fy + fh <= 1.0 + 1e-9, "{l:?}");
            let r = target_rect(l, Rect::new(100.0, 100.0, 400.0, 300.0), &[s], None).unwrap();
            assert!(r.x >= s.x - 0.01 && r.y >= s.y - 0.01 && r.x + r.w <= s.x + s.w + 0.01 && r.y + r.h <= s.y + s.h + 0.01, "{l:?} → {r:?}");
        }
    }

    #[test]
    fn halves_quarters_and_thirds_are_what_they_say() {
        let s = screen();
        let at = |l| target_rect(l, Rect::new(10.0, 40.0, 300.0, 200.0), &[s], None).unwrap();
        assert_eq!(at(WindowLayout::Maximize), s);
        assert_eq!(at(WindowLayout::Right), Rect::new(750.0, 25.0, 750.0, 900.0));
        assert_eq!(at(WindowLayout::BottomLeft), Rect::new(0.0, 475.0, 750.0, 450.0));
        let (l, c, r) = (at(WindowLayout::LeftThird), at(WindowLayout::CenterThird), at(WindowLayout::RightThird));
        assert!((l.w - 500.0).abs() < 0.01 && (c.x - 500.0).abs() < 0.01 && (r.x - 1000.0).abs() < 0.01);
        // The two-thirds layouts together with the opposite third fill the screen.
        let two = at(WindowLayout::LeftTwoThirds);
        assert!((two.w + r.w - s.w).abs() < 0.01 && (two.x + two.w - r.x).abs() < 0.01);
    }

    #[test]
    fn centre_keeps_the_size_and_shrinks_what_is_too_large() {
        let s = screen();
        let r = target_rect(WindowLayout::Center, Rect::new(0.0, 25.0, 500.0, 300.0), &[s], None).unwrap();
        assert_eq!(r, Rect::new(500.0, 325.0, 500.0, 300.0));
        let big = target_rect(WindowLayout::Center, Rect::new(0.0, 25.0, 4000.0, 300.0), &[s], None).unwrap();
        assert_eq!((big.x, big.w), (0.0, 1500.0));
    }

    #[test]
    fn the_next_display_gets_the_same_place_and_share() {
        let a = Rect::new(0.0, 0.0, 1000.0, 800.0);
        let b = Rect::new(1000.0, -200.0, 2000.0, 1200.0);
        let win = Rect::new(500.0, 400.0, 500.0, 400.0);
        let r = target_rect(WindowLayout::NextDisplay, win, &[a, b], None).unwrap();
        assert_eq!(r, Rect::new(2000.0, 400.0, 1000.0, 600.0));
        // From the last display it wraps to the first.
        let back = target_rect(WindowLayout::NextDisplay, r, &[a, b], None).unwrap();
        assert_eq!(back, win);
        assert!(target_rect(WindowLayout::NextDisplay, win, &[a], None).is_none(), "one display: nowhere to go");
        // A window larger than the target still lands inside it.
        let wide = target_rect(WindowLayout::NextDisplay, Rect::new(1000.0, -200.0, 2000.0, 1200.0), &[b, a], None).unwrap();
        assert_eq!(wide, a);
    }

    #[test]
    fn restore_needs_a_remembered_frame() {
        let s = screen();
        let was = Rect::new(40.0, 60.0, 640.0, 480.0);
        assert_eq!(target_rect(WindowLayout::Restore, s, &[s], Some(was)), Some(was));
        assert_eq!(target_rect(WindowLayout::Restore, s, &[s], None), None);
    }

    #[test]
    fn a_window_belongs_to_the_screen_holding_its_centre() {
        let a = Rect::new(0.0, 0.0, 1000.0, 800.0);
        let b = Rect::new(1000.0, 0.0, 1000.0, 800.0);
        assert_eq!(screen_of(Rect::new(900.0, 100.0, 300.0, 200.0), &[a, b]), Some(1));
        assert_eq!(screen_of(Rect::new(600.0, 100.0, 300.0, 200.0), &[a, b]), Some(0));
        // Off every screen: still one of them, never a panic; no screens → none.
        assert!(screen_of(Rect::new(9000.0, 9000.0, 10.0, 10.0), &[a, b]).is_some());
        assert_eq!(screen_of(Rect::new(0.0, 0.0, 10.0, 10.0), &[]), None);
        assert_eq!(screen_of(Rect::new(0.0, 0.0, 10.0, 10.0), &[]), None);
    }

    fn names<T: Serialize>(all: &[T]) -> Vec<String> {
        all.iter().map(|v| serde_json::to_value(v).unwrap().as_str().unwrap().to_string()).collect()
    }

    #[test]
    fn the_editor_lists_every_layout_and_system_action_with_a_text_in_both_languages() {
        let ts = include_str!("../../frontend/src/lib/gesture-bindings.ts");
        let list = |name: &str| -> Vec<String> {
            let from = ts.find(&format!("export const {name} = [")).unwrap_or_else(|| panic!("{name} missing"));
            let body = &ts[from..from + ts[from..].find("] as const").unwrap()];
            body.split('"').skip(1).step_by(2).map(str::to_string).collect()
        };
        assert_eq!(list("WINDOW_LAYOUTS"), names(&WindowLayout::ALL));
        assert_eq!(list("SYSTEM_ACTIONS"), names(&SystemAction::ALL));
        assert_eq!(list("CLICK_BUTTONS"), names(&[ClickButton::Middle, ClickButton::Right]));
        assert_eq!(list("APP_ACTIONS"), names(&[AppAction::Hide, AppAction::Quit, AppAction::LastApp]));
        for (lang, json) in [("en", include_str!("../../frontend/src/locales/en.json")), ("de", include_str!("../../frontend/src/locales/de.json"))] {
            for (prefix, keys) in [("act.window", names(&WindowLayout::ALL)), ("act.system", names(&SystemAction::ALL))] {
                for k in keys {
                    assert!(json.contains(&format!("\"{prefix}.{k}\":")), "{lang}: {prefix}.{k}");
                }
            }
        }
        for c in [("MAX_SEQUENCE_STEPS", MAX_SEQUENCE_STEPS), ("MAX_PAUSE_MS", MAX_PAUSE_MS as usize), ("MAX_SCRIPT_CHARS", MAX_SCRIPT_CHARS)] {
            assert!(ts.contains(&format!("export const {} = {};", c.0, c.1)), "{}", c.0);
        }
    }

    #[test]
    fn a_menu_path_needs_a_menu_and_an_item() {
        assert_eq!(parse_menu_path("Datei > Exportieren > PDF …").unwrap(), ["Datei", "Exportieren", "PDF …"]);
        assert_eq!(parse_menu_path("View→Zoom In").unwrap(), ["View", "Zoom In"]);
        assert!(parse_menu_path("Datei").is_err());
        assert!(parse_menu_path("Datei > ").is_err());
        assert!(parse_menu_path("a>b>c>d>e>f").is_err());
    }

    #[test]
    fn the_menu_script_takes_names_as_arguments_only() {
        let two = menu_script(2);
        assert!(two.contains("click menu item (item 2 of argv) of menu 1 of menu bar item (item 1 of argv) of menu bar 1"));
        let three = menu_script(3);
        assert!(three.contains("menu item (item 3 of argv) of menu 1 of menu item (item 2 of argv) of menu 1 of menu bar item (item 1 of argv)"));
        assert!(three.starts_with("on run argv"));
    }

    #[test]
    fn media_keys_are_the_system_ones() {
        assert_eq!(SystemAction::PlayPause.media_key(), Some(16));
        assert_eq!(SystemAction::NextTrack.media_key(), Some(17));
        assert_eq!(SystemAction::PrevTrack.media_key(), Some(18));
        assert_eq!(SystemAction::BrightnessUp.media_key(), Some(2));
        assert_eq!(SystemAction::Lock.media_key(), None);
    }

    #[test]
    fn a_script_is_approved_by_its_exact_text_and_kind() {
        let a = script_hash("shell", "echo hi");
        assert_eq!(a.len(), 64);
        assert_ne!(a, script_hash("shell", "echo hi "));
        assert_ne!(a, script_hash("applescript", "echo hi"));
        let list = with_approved(vec![], std::slice::from_ref(&a));
        assert_eq!(parse_approved(&list.join("\n")), vec![a.clone()]);
        // Again: no double. Junk lines in the setting are ignored.
        assert_eq!(with_approved(list.clone(), std::slice::from_ref(&a)).len(), 1);
        assert_eq!(parse_approved(&format!("junk\n{a}\n\n123")), vec![a]);
    }

    #[test]
    fn saving_approves_only_what_was_written_in_that_save() {
        let (old, new) = (script_hash("shell", "planted"), script_hash("shell", "typed now"));
        // The stored list already held `old` (say, from a sync): saving a list
        // that still holds it and adds `new` approves `new` alone.
        assert_eq!(newly_written(std::slice::from_ref(&old), &[old.clone(), new.clone()]), vec![new.clone()]);
        assert!(newly_written(std::slice::from_ref(&old), std::slice::from_ref(&old)).is_empty());
        // An edited script is a new text, so it counts as written.
        assert_eq!(newly_written(&[old], std::slice::from_ref(&new)), vec![new]);
    }

    #[test]
    fn a_menu_name_cannot_be_an_option() {
        assert!(parse_menu_path("File > -e").is_err());
        assert!(parse_menu_path("-s > Save").is_err());
        assert!(parse_menu_path("File > Save – as").is_ok());
    }

    #[test]
    fn the_approved_list_is_capped_and_keeps_the_newest() {
        let many: Vec<String> = (0..MAX_APPROVED + 5).map(|i| script_hash("shell", &i.to_string())).collect();
        let out = with_approved(vec![], &many);
        assert_eq!(out.len(), MAX_APPROVED);
        assert_eq!(out.last(), many.last());
        assert!(!out.contains(&many[0]));
    }

    #[test]
    fn approval_lives_in_a_setting_that_never_leaves_this_mac() {
        assert!(!crate::settings_sync::syncable(KEY_APPROVED), "an approval that syncs approves foreign scripts");
        assert!(crate::backup::machine_bound_setting(KEY_APPROVED), "nor may a backup carry it");
    }

    #[test]
    fn approval_round_trips_through_the_database() {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        conn.execute_batch("CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT NOT NULL, updated_at INTEGER NOT NULL DEFAULT 0);").unwrap();
        let db: DbHandle = std::sync::Arc::new(parking_lot::Mutex::new(conn));
        let h = script_hash("shell", "say hi");
        assert!(!is_approved(&db, &h));
        approve(&db, std::slice::from_ref(&h));
        assert!(is_approved(&db, &h));
        assert!(!is_approved(&db, &script_hash("shell", "say bye")));
    }

    /// Live: the focused window goes to the left half and back. Needs
    /// Accessibility for the test binary.
    /// `cargo test -p inspector-rust-core --lib arrange_live -- --ignored --nocapture`
    #[cfg(target_os = "macos")]
    #[test]
    #[ignore]
    fn arrange_live() {
        let frame = || unsafe {
            let w = crate::window_snap::macos::focused_window()?;
            crate::window_snap::macos::window_frame(w)
        };
        let Some(before) = frame() else {
            println!("no focused window readable (Accessibility for this binary?)");
            return;
        };
        macos::arrange(WindowLayout::Left).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(300));
        let left = frame().unwrap();
        macos::arrange(WindowLayout::Restore).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(300));
        let after = frame().unwrap();
        println!("before {before:?}\nleft   {left:?}\nafter  {after:?}");
        assert!((after.x - before.x).abs() < 2.0 && (after.w - before.w).abs() < 2.0, "the window is back where it was");
        assert!(left.x < before.x + 1.0 || (left.w - before.w).abs() > 1.0 || left == before);
    }
}
