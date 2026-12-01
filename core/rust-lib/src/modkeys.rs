//! Modifier keys (stage 6 of the BetterTouchTool programme, macOS):
//!
//! * **Double-tap a modifier** — tap ⌘, ⌥, ⌃ or ⇧ twice quickly (alone, no
//!   other key in between) to run an action, everywhere or in one app.
//! * **Hyper key** — Caps Lock becomes ⌃⌥⇧⌘ while held (alone: Esc, if
//!   wanted). Caps Lock is remapped to F18 with `hidutil` (user level, gone
//!   at the next login or when switched off); an event tap turns F18 into the
//!   four modifiers on every key pressed while it is held.
//! * **Move windows with modifiers** — hold a combination and move the mouse
//!   (no click) to move the window under the pointer; a second combination
//!   resizes it.
//!
//! One event tap (`ir-modkeys`) serves all three; it exists only while one is
//! switched on. The pure rules are tested; the tap and `hidutil` need a Mac.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};

use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::db::DbHandle;
use crate::gestures::bindings::{self, BindingAction, Mods};
use crate::i18n::{t, tf};
use crate::mouse::RuleMods;

/// Setting that holds the configuration (JSON).
pub const MODKEYS: &str = "modkeys.config";
pub const MAX_TAP_RULES: usize = 16;
/// The first press of a double tap is a tap: released within this time.
pub const TAP_HOLD_MAX_MS: u64 = 300;
/// The second press must follow the first release within this time.
pub const TAP_GAP_MAX_MS: u64 = 350;
/// The smallest size a window is resized to.
pub const MIN_WINDOW_W: f64 = 160.0;
pub const MIN_WINDOW_H: f64 = 100.0;
/// macOS virtual key code of F18 (what Caps Lock becomes).
pub const KEY_F18: i64 = 79;
pub const KEY_ESCAPE: u16 = 53;
/// HID usages for `hidutil` (page 7 = keyboard).
pub const HID_CAPS_LOCK: u64 = 0x7_0000_0039;
pub const HID_F18: u64 = 0x7_0000_006D;

const FLAG_SHIFT: u64 = 0x0002_0000;
const FLAG_CTRL: u64 = 0x0004_0000;
const FLAG_ALT: u64 = 0x0008_0000;
const FLAG_CMD: u64 = 0x0010_0000;
/// The four modifiers a hyper key adds.
pub const HYPER_FLAGS: u64 = FLAG_SHIFT | FLAG_CTRL | FLAG_ALT | FLAG_CMD;

fn yes() -> bool {
    true
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModKey {
    Ctrl,
    Alt,
    Shift,
    Meta,
}

impl ModKey {
    fn flag(self) -> u64 {
        match self {
            ModKey::Ctrl => FLAG_CTRL,
            ModKey::Alt => FLAG_ALT,
            ModKey::Shift => FLAG_SHIFT,
            ModKey::Meta => FLAG_CMD,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModTapRule {
    #[serde(default)]
    pub id: String,
    pub key: ModKey,
    pub action: BindingAction,
    #[serde(default)]
    pub app: Option<String>,
    #[serde(default)]
    pub app_name: Option<String>,
    #[serde(default = "yes")]
    pub enabled: bool,
}

fn default_drag() -> RuleMods {
    RuleMods { ctrl: true, meta: true, ..RuleMods::default() }
}

fn default_resize() -> RuleMods {
    RuleMods { ctrl: true, alt: true, ..RuleMods::default() }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModKeysConfig {
    #[serde(default)]
    pub hyper: bool,
    /// Caps Lock pressed alone sends Esc.
    #[serde(default = "yes")]
    pub hyper_escape: bool,
    #[serde(default)]
    pub drag: bool,
    #[serde(default = "default_drag")]
    pub drag_mods: RuleMods,
    #[serde(default = "default_resize")]
    pub resize_mods: RuleMods,
    #[serde(default)]
    pub taps: Vec<ModTapRule>,
}

impl Default for ModKeysConfig {
    fn default() -> Self {
        ModKeysConfig { hyper: false, hyper_escape: true, drag: false, drag_mods: default_drag(), resize_mods: default_resize(), taps: Vec::new() }
    }
}

impl ModKeysConfig {
    /// The event tap is needed.
    pub fn wants_tap(&self) -> bool {
        self.hyper || self.drag || self.taps.iter().any(|r| r.enabled)
    }
}

// ── Pure rules ───────────────────────────────────────────────────────────────

fn mods_of(m: RuleMods) -> Mods {
    m.as_mods()
}

/// A combination for moving windows holds Ctrl, Alt or Cmd (Shift alone
/// would act on every capital letter typed while the mouse moves).
fn drag_mods_ok(m: RuleMods) -> bool {
    m.ctrl || m.alt || m.meta
}

pub fn validate(mut cfg: ModKeysConfig) -> Result<ModKeysConfig, String> {
    if cfg.taps.len() > MAX_TAP_RULES {
        return Err(tf("modkeys.err.too_many", &[("n", &MAX_TAP_RULES.to_string())]));
    }
    if !drag_mods_ok(cfg.drag_mods) || !drag_mods_ok(cfg.resize_mods) {
        return Err(t("modkeys.err.drag_mods"));
    }
    if cfg.drag_mods == cfg.resize_mods {
        return Err(t("modkeys.err.drag_same"));
    }
    for r in &mut cfg.taps {
        r.id = r.id.trim().to_string();
        r.app = r.app.take().map(|a| a.trim().to_string()).filter(|a| !a.is_empty());
        r.app_name = if r.app.is_some() { r.app_name.take().map(|a| a.trim().to_string()).filter(|a| !a.is_empty()) } else { None };
        r.action.check()?;
    }
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut keep = vec![false; cfg.taps.len()];
    for (i, r) in cfg.taps.iter().enumerate() {
        if !r.id.is_empty() && seen.insert(r.id.clone()) {
            keep[i] = true;
        }
    }
    let mut next = 1;
    for (i, r) in cfg.taps.iter_mut().enumerate() {
        if !keep[i] {
            while seen.contains(&format!("d{next}")) {
                next += 1;
            }
            r.id = format!("d{next}");
            seen.insert(r.id.clone());
        }
    }
    for (i, a) in cfg.taps.iter().enumerate() {
        for b in cfg.taps.iter().skip(i + 1) {
            let same_scope = match (&a.app, &b.app) {
                (None, None) => true,
                (Some(x), Some(y)) => x.eq_ignore_ascii_case(y),
                _ => false,
            };
            if a.enabled && b.enabled && a.key == b.key && same_scope {
                return Err(t("modkeys.err.duplicate"));
            }
        }
    }
    Ok(cfg)
}

/// The modifier a `flagsChanged` key code belongs to (left and right keys).
pub fn modifier_key(keycode: i64) -> Option<ModKey> {
    match keycode {
        54 | 55 => Some(ModKey::Meta),
        56 | 60 => Some(ModKey::Shift),
        58 | 61 => Some(ModKey::Alt),
        59 | 62 => Some(ModKey::Ctrl),
        _ => None,
    }
}

/// One keyboard event as the double-tap detector sees it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TapInput {
    /// A modifier went down; `alone` = no other of the four is held.
    Down { key: ModKey, t_ms: u64, alone: bool },
    Up { key: ModKey, t_ms: u64 },
    /// Any other key, a click — breaks a double tap.
    Other,
}

/// Recognises a modifier tapped twice quickly. Fires on the second press.
#[derive(Debug, Default)]
pub struct ModTapDetector {
    /// The last tap: key, down, up (None while still held).
    last: Option<(ModKey, u64, Option<u64>)>,
    /// The second press that fired: its release is not a new first tap.
    fired: Option<ModKey>,
}

impl ModTapDetector {
    pub fn feed(&mut self, input: TapInput) -> Option<ModKey> {
        match input {
            TapInput::Other => {
                self.last = None;
                None
            }
            TapInput::Down { key, t_ms, alone } => {
                if !alone {
                    self.last = None;
                    return None;
                }
                if let Some((k, down, Some(up))) = self.last {
                    if k == key && up.saturating_sub(down) <= TAP_HOLD_MAX_MS && t_ms.saturating_sub(up) <= TAP_GAP_MAX_MS {
                        self.last = None;
                        self.fired = Some(key);
                        return Some(key);
                    }
                }
                self.last = Some((key, t_ms, None));
                None
            }
            TapInput::Up { key, t_ms } => {
                if self.fired == Some(key) {
                    self.fired = None;
                    self.last = None;
                    return None;
                }
                match self.last {
                    Some((k, down, None)) if k == key => self.last = Some((k, down, Some(t_ms))),
                    _ => self.last = None,
                }
                None
            }
        }
    }
}

/// Turn a `flagsChanged` event into detector input.
pub fn tap_input(keycode: i64, flags: u64, t_ms: u64) -> TapInput {
    let Some(key) = modifier_key(keycode) else {
        return TapInput::Other;
    };
    if flags & key.flag() != 0 {
        let others = HYPER_FLAGS & !key.flag();
        TapInput::Down { key, t_ms, alone: flags & others == 0 }
    } else {
        TapInput::Up { key, t_ms }
    }
}

/// The rule a double tap runs: one for the app in front wins.
pub fn resolve_tap<'a>(rules: &'a [ModTapRule], key: ModKey, frontmost: Option<&str>) -> Option<&'a ModTapRule> {
    let hits = || rules.iter().filter(move |r| r.enabled && r.key == key);
    hits()
        .find(|r| r.app.as_deref().is_some_and(|a| bindings::app_matches(a, frontmost)))
        .or_else(|| hits().find(|r| r.app.is_none()))
}

/// The four modifiers held exactly as in `want`.
pub fn mods_match(flags: u64, want: RuleMods) -> bool {
    crate::keys::mods_from_flags(flags) == mods_of(want)
}

/// Where a window goes while it is dragged with the modifiers.
pub fn drag_target(start: crate::window_snap::Rect, from: (f64, f64), to: (f64, f64), resize: bool) -> crate::window_snap::Rect {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    if resize {
        crate::window_snap::Rect::new(start.x, start.y, (start.w + dx).max(MIN_WINDOW_W), (start.h + dy).max(MIN_WINDOW_H))
    } else {
        crate::window_snap::Rect::new(start.x + dx, start.y + dy, start.w, start.h)
    }
}

/// The key mappings `hidutil property --get UserKeyMapping` prints. It
/// prints one table row per input device (often over a hundred), each with
/// the same list — so pairs are collected once, in their first order.
pub fn parse_mappings(text: &str) -> Vec<(u64, u64)> {
    let mut out = Vec::new();
    let mut src: Option<u64> = None;
    let mut dst: Option<u64> = None;
    for line in text.lines() {
        let l = line.trim().trim_end_matches(';');
        let value = |name: &str| l.strip_prefix(name).map(|r| r.trim_start().trim_start_matches('=').trim()).and_then(parse_number);
        if let Some(v) = value("HIDKeyboardModifierMappingSrc") {
            src = Some(v);
        } else if let Some(v) = value("HIDKeyboardModifierMappingDst") {
            dst = Some(v);
        }
        if let (Some(s), Some(d)) = (src, dst) {
            if !out.contains(&(s, d)) {
                out.push((s, d));
            }
            src = None;
            dst = None;
        }
    }
    out
}

fn parse_number(s: &str) -> Option<u64> {
    let s = s.trim();
    match s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        Some(hex) => u64::from_str_radix(hex, 16).ok(),
        None => s.parse().ok(),
    }
}

/// The mappings with ours (Caps Lock → F18) added or removed; others stay.
pub fn with_hyper_mapping(list: &[(u64, u64)], on: bool) -> Vec<(u64, u64)> {
    let mut out: Vec<(u64, u64)> = list.iter().copied().filter(|(s, _)| *s != HID_CAPS_LOCK).collect();
    if on {
        out.push((HID_CAPS_LOCK, HID_F18));
    } else if let Some(keep) = list.iter().find(|(s, d)| *s == HID_CAPS_LOCK && *d != HID_F18) {
        // Caps Lock mapped by someone else: theirs stays.
        out.push(*keep);
    }
    out
}

/// The `hidutil property --set` argument for a mapping list.
pub fn mapping_json(list: &[(u64, u64)]) -> String {
    let items: Vec<String> = list
        .iter()
        .map(|(s, d)| format!("{{\"HIDKeyboardModifierMappingSrc\":{s},\"HIDKeyboardModifierMappingDst\":{d}}}"))
        .collect();
    format!("{{\"UserKeyMapping\":[{}]}}", items.join(","))
}

// ── Persistence ──────────────────────────────────────────────────────────────

pub fn load(db: &DbHandle) -> ModKeysConfig {
    let Some(json) = crate::settings::get(db, MODKEYS).ok().flatten() else {
        return ModKeysConfig::default();
    };
    match serde_json::from_str::<ModKeysConfig>(&json).map_err(|e| e.to_string()).and_then(validate) {
        Ok(c) => c,
        Err(e) => {
            tracing::warn!("modkeys: saved configuration unreadable ({e}) — all off");
            ModKeysConfig::default()
        }
    }
}

pub fn save(db: &DbHandle, cfg: ModKeysConfig) -> Result<ModKeysConfig, String> {
    let cfg = validate(cfg)?;
    let json = serde_json::to_string(&cfg).map_err(|e| e.to_string())?;
    crate::settings::set(db, MODKEYS, &json).map_err(|e| e.to_string())?;
    Ok(cfg)
}

// ── Running state ────────────────────────────────────────────────────────────

static LIVE: RwLock<Option<Arc<ModKeysConfig>>> = RwLock::new(None);
static APP: OnceLock<AppHandle> = OnceLock::new();
static TAP_OK: AtomicBool = AtomicBool::new(false);

fn live() -> Arc<ModKeysConfig> {
    LIVE.read().clone().unwrap_or_default()
}

pub fn tap_ok() -> bool {
    TAP_OK.load(Ordering::Relaxed)
}

pub fn supported() -> bool {
    cfg!(target_os = "macos")
}

/// Bring the running app in line with the saved configuration.
pub fn apply(app: &AppHandle) {
    let _ = APP.set(app.clone());
    let Some(db) = app.try_state::<DbHandle>() else {
        return;
    };
    let cfg = load(&db);
    let wants = cfg.wants_tap();
    let hyper = cfg.hyper;
    *LIVE.write() = Some(Arc::new(cfg));
    #[cfg(target_os = "macos")]
    {
        macos::set_hyper_mapping(hyper);
        macos::set_active(wants);
    }
    #[cfg(not(target_os = "macos"))]
    let _ = (wants, hyper);
}

/// App quit: Caps Lock goes back to Caps Lock.
pub fn shutdown() {
    #[cfg(target_os = "macos")]
    if live().hyper {
        macos::set_hyper_mapping(false);
    }
}

fn run_tap(key: ModKey) {
    let cfg = live();
    let frontmost = if cfg.taps.iter().any(|r| r.enabled && r.key == key && r.app.is_some()) {
        crate::gestures::frontmost_app_id()
    } else {
        None
    };
    let Some(rule) = resolve_tap(&cfg.taps, key, frontmost.as_deref()) else {
        return;
    };
    let Some(app) = APP.get() else { return };
    tracing::info!("modkeys: double {:?} → rule {} ({:?})", key, rule.id, rule.action.kind());
    let (app, action) = (app.clone(), rule.action.clone());
    std::thread::spawn(move || {
        if crate::keys::needs_released_modifiers(&action) {
            crate::keys::wait_for_modifiers_released();
        }
        crate::gestures::perform_action(&app, &action);
    });
}

#[cfg(target_os = "macos")]
mod macos {
    use super::*;
    use crate::window_snap::Rect;
    use parking_lot::{Condvar, Mutex};
    use std::ffi::c_void;
    use std::sync::atomic::AtomicIsize;

    type CFMachPortRef = *mut c_void;
    type CFRunLoopRef = *mut c_void;
    type CFRunLoopSourceRef = *mut c_void;
    type CFStringRef = *const c_void;
    type CGEventRef = *mut c_void;
    type CGEventTapProxy = *mut c_void;
    type Callback = extern "C" fn(CGEventTapProxy, u32, CGEventRef, *mut c_void) -> CGEventRef;

    const LEFT_DOWN: u32 = 1;
    const RIGHT_DOWN: u32 = 3;
    const MOUSE_MOVED: u32 = 5;
    const KEY_DOWN: u32 = 10;
    const KEY_UP: u32 = 11;
    const FLAGS_CHANGED: u32 = 12;
    const OTHER_DOWN: u32 = 25;
    const DISABLED_BY_TIMEOUT: u32 = 0xFFFF_FFFE;
    const DISABLED_BY_USER_INPUT: u32 = 0xFFFF_FFFF;
    const FIELD_KEYCODE: u32 = 9;
    const FIELD_SOURCE_PID: u32 = 41;

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct CGPoint {
        x: f64,
        y: f64,
    }

    #[link(name = "CoreFoundation", kind = "framework")]
    extern "C" {
        static kCFRunLoopCommonModes: CFStringRef;
        static kCFRunLoopDefaultMode: CFStringRef;
        fn CFRunLoopGetCurrent() -> CFRunLoopRef;
        fn CFRunLoopRunInMode(mode: CFStringRef, seconds: f64, return_after_source_handled: bool) -> i32;
        fn CFRunLoopStop(rl: CFRunLoopRef);
        fn CFMachPortCreateRunLoopSource(allocator: *mut c_void, port: CFMachPortRef, order: isize) -> CFRunLoopSourceRef;
        fn CFRunLoopAddSource(rl: CFRunLoopRef, src: CFRunLoopSourceRef, mode: CFStringRef);
    }

    #[link(name = "ApplicationServices", kind = "framework")]
    extern "C" {
        fn CGEventTapCreate(tap: u32, place: u32, options: u32, mask: u64, callback: Callback, info: *mut c_void) -> CFMachPortRef;
        fn CGEventTapEnable(tap: CFMachPortRef, enable: bool);
        fn CGEventGetIntegerValueField(event: CGEventRef, field: u32) -> i64;
        fn CGEventGetFlags(event: CGEventRef) -> u64;
        fn CGEventSetFlags(event: CGEventRef, flags: u64);
        fn CGEventGetLocation(event: CGEventRef) -> CGPoint;
        fn CGEventCreateKeyboardEvent(source: *mut c_void, key: u16, down: bool) -> CGEventRef;
        fn CGEventPost(tap: u32, event: CGEventRef);
        fn CFRelease(cf: *const c_void);
    }

    static RUNNING: AtomicBool = AtomicBool::new(false);
    static TAP_PORT: AtomicIsize = AtomicIsize::new(0);
    static RUN_LOOP: AtomicIsize = AtomicIsize::new(0);
    static HYPER_HELD: AtomicBool = AtomicBool::new(false);
    static HYPER_USED: AtomicBool = AtomicBool::new(false);
    static DETECTOR: Mutex<ModTapDetector> = Mutex::new(ModTapDetector { last: None, fired: None });

    /// A drag in progress: the window (retained), its frame and the pointer
    /// at the start, and whether it resizes.
    struct Drag {
        win: usize,
        start: Rect,
        from: (f64, f64),
        resize: bool,
    }
    static DRAG: Mutex<Option<Drag>> = Mutex::new(None);
    /// The newest frame to apply (window retained for the worker).
    static MOVE_JOB: Mutex<Option<(usize, Rect, bool)>> = Mutex::new(None);
    static MOVE_WAKE: Condvar = Condvar::new();

    fn now_ms() -> u64 {
        static START: OnceLock<std::time::Instant> = OnceLock::new();
        START.get_or_init(std::time::Instant::now).elapsed().as_millis() as u64
    }

    fn end_drag() {
        if let Some(d) = DRAG.lock().take() {
            // SAFETY: the window was retained when the drag started.
            unsafe { crate::window_palette::macos::release_window(d.win as *const c_void) };
        }
    }

    fn queue_move(win: usize, frame: Rect, resize: bool) {
        // SAFETY: `win` is a live, retained window; the worker releases the
        // extra reference after applying (or when replaced).
        unsafe { crate::window_palette::macos::retain_window(win as *const c_void) };
        let old = MOVE_JOB.lock().replace((win, frame, resize));
        if let Some((w, _, _)) = old {
            unsafe { crate::window_palette::macos::release_window(w as *const c_void) };
        }
        MOVE_WAKE.notify_one();
    }

    fn start_mover() {
        static STARTED: AtomicBool = AtomicBool::new(false);
        if STARTED.swap(true, Ordering::SeqCst) {
            return;
        }
        let _ = std::thread::Builder::new().name("ir-modkeys-move".into()).spawn(|| loop {
            let job = {
                let mut g = MOVE_JOB.lock();
                while g.is_none() {
                    MOVE_WAKE.wait(&mut g);
                }
                g.take()
            };
            if let Some((win, f, resize)) = job {
                // SAFETY: the job holds its own reference to the window.
                unsafe {
                    let w = win as *const c_void;
                    if resize {
                        crate::window_palette::macos::set_window_size(w, f.w, f.h);
                    } else {
                        crate::window_palette::macos::set_window_position(w, f.x, f.y);
                    }
                    crate::window_palette::macos::release_window(w);
                }
            }
        });
    }

    fn on_mouse_moved(event: CGEventRef, cfg: &ModKeysConfig) {
        if !cfg.drag {
            return;
        }
        // SAFETY: the live event of this callback.
        let flags = unsafe { CGEventGetFlags(event) };
        let resize = mods_match(flags, cfg.resize_mods);
        if !resize && !mods_match(flags, cfg.drag_mods) {
            end_drag();
            return;
        }
        let p = unsafe { CGEventGetLocation(event) };
        let at = (p.x, p.y);
        let mut drag = DRAG.lock();
        if drag.as_ref().is_some_and(|d| d.resize != resize) {
            let d = drag.take().expect("checked");
            unsafe { crate::window_palette::macos::release_window(d.win as *const c_void) };
        }
        if drag.is_none() {
            // SAFETY: AX hit test; the window comes back retained.
            match unsafe { crate::window_palette::macos::window_at(at) } {
                Some((win, frame)) => *drag = Some(Drag { win: win as usize, start: frame, from: at, resize }),
                None => return,
            }
        }
        let d = drag.as_ref().expect("set above");
        queue_move(d.win, drag_target(d.start, d.from, at, d.resize), d.resize);
    }

    extern "C" fn callback(_proxy: CGEventTapProxy, kind: u32, event: CGEventRef, _info: *mut c_void) -> CGEventRef {
        if kind == DISABLED_BY_TIMEOUT || kind == DISABLED_BY_USER_INPUT {
            let port = TAP_PORT.load(Ordering::SeqCst) as CFMachPortRef;
            if !port.is_null() {
                // SAFETY: our own tap, never released while the process runs.
                unsafe { CGEventTapEnable(port, true) };
            }
            return event;
        }
        if !RUNNING.load(Ordering::Relaxed) || event.is_null() {
            return event;
        }
        // SAFETY (reads below): the live event the system hands this callback.
        let field = |f: u32| unsafe { CGEventGetIntegerValueField(event, f) };
        if field(FIELD_SOURCE_PID) == i64::from(std::process::id()) {
            return event;
        }
        let cfg = live();
        match kind {
            KEY_DOWN | KEY_UP => {
                let code = field(FIELD_KEYCODE);
                if cfg.hyper && code == KEY_F18 {
                    if kind == KEY_DOWN {
                        if !HYPER_HELD.swap(true, Ordering::SeqCst) {
                            HYPER_USED.store(false, Ordering::SeqCst);
                        }
                    } else {
                        HYPER_HELD.store(false, Ordering::SeqCst);
                        if !HYPER_USED.load(Ordering::SeqCst) && cfg.hyper_escape {
                            post_escape();
                        }
                    }
                    return std::ptr::null_mut();
                }
                if kind == KEY_DOWN {
                    DETECTOR.lock().feed(TapInput::Other);
                }
                if cfg.hyper && HYPER_HELD.load(Ordering::SeqCst) {
                    HYPER_USED.store(true, Ordering::SeqCst);
                    unsafe { CGEventSetFlags(event, CGEventGetFlags(event) | HYPER_FLAGS) };
                }
                event
            }
            FLAGS_CHANGED => {
                if cfg.taps.iter().any(|r| r.enabled) {
                    let flags = unsafe { CGEventGetFlags(event) };
                    let fired = DETECTOR.lock().feed(tap_input(field(FIELD_KEYCODE), flags, now_ms()));
                    if let Some(key) = fired {
                        run_tap(key);
                    }
                }
                if cfg.drag {
                    let flags = unsafe { CGEventGetFlags(event) };
                    if !mods_match(flags, cfg.drag_mods) && !mods_match(flags, cfg.resize_mods) {
                        end_drag();
                    }
                }
                event
            }
            MOUSE_MOVED => {
                on_mouse_moved(event, &cfg);
                event
            }
            LEFT_DOWN | RIGHT_DOWN | OTHER_DOWN => {
                DETECTOR.lock().feed(TapInput::Other);
                end_drag();
                event
            }
            _ => event,
        }
    }

    fn post_escape() {
        // SAFETY: two keyboard events created and posted, then released.
        // They carry our pid, so this tap passes them through.
        unsafe {
            for down in [true, false] {
                let e = CGEventCreateKeyboardEvent(std::ptr::null_mut(), KEY_ESCAPE, down);
                if !e.is_null() {
                    CGEventPost(0, e);
                    CFRelease(e as *const c_void);
                }
            }
        }
    }

    fn install() {
        let spawned = std::thread::Builder::new().name("ir-modkeys".into()).spawn(|| {
            let mask = [LEFT_DOWN, RIGHT_DOWN, MOUSE_MOVED, KEY_DOWN, KEY_UP, FLAGS_CHANGED, OTHER_DOWN]
                .iter()
                .fold(0u64, |m, k| m | (1u64 << k));
            // SAFETY: CoreGraphics/CoreFoundation calls on this thread's own
            // run loop; the tap lives as long as the process.
            unsafe {
                let tap = CGEventTapCreate(1, 0, 0, mask, callback, std::ptr::null_mut());
                if tap.is_null() {
                    tracing::warn!("modkeys: event tap unavailable (Accessibility permission missing?)");
                    RUNNING.store(false, Ordering::SeqCst);
                    TAP_OK.store(false, Ordering::Relaxed);
                    return;
                }
                TAP_PORT.store(tap as isize, Ordering::SeqCst);
                let src = CFMachPortCreateRunLoopSource(std::ptr::null_mut(), tap, 0);
                CFRunLoopAddSource(CFRunLoopGetCurrent(), src, kCFRunLoopCommonModes);
                CGEventTapEnable(tap, true);
                RUN_LOOP.store(CFRunLoopGetCurrent() as isize, Ordering::SeqCst);
                TAP_OK.store(true, Ordering::Relaxed);
                tracing::info!("modkeys: tap armed");
                while RUNNING.load(Ordering::SeqCst) {
                    CFRunLoopRunInMode(kCFRunLoopDefaultMode, 1.0, false);
                }
                CGEventTapEnable(tap, false);
                RUN_LOOP.store(0, Ordering::SeqCst);
                TAP_OK.store(false, Ordering::Relaxed);
                HYPER_HELD.store(false, Ordering::SeqCst);
                end_drag();
            }
        });
        if spawned.is_err() {
            RUNNING.store(false, Ordering::SeqCst);
        }
    }

    pub fn set_active(on: bool) {
        if on {
            start_mover();
            if !RUNNING.swap(true, Ordering::SeqCst) {
                install();
            }
        } else if RUNNING.swap(false, Ordering::SeqCst) {
            let rl = RUN_LOOP.load(Ordering::SeqCst);
            if rl != 0 {
                // SAFETY: the tap thread's run loop, still alive (cleared
                // only after its loop ends).
                unsafe { CFRunLoopStop(rl as CFRunLoopRef) };
            }
        }
    }

    fn hidutil(args: &[&str]) -> Option<String> {
        let out = std::process::Command::new("/usr/bin/hidutil").args(args).output().ok()?;
        out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned())
    }

    /// Add or remove the Caps Lock → F18 mapping; other mappings stay.
    pub fn set_hyper_mapping(on: bool) {
        let current = hidutil(&["property", "--get", "UserKeyMapping"]).map(|s| parse_mappings(&s)).unwrap_or_default();
        let next = with_hyper_mapping(&current, on);
        if next == current {
            return;
        }
        let json = mapping_json(&next);
        match hidutil(&["property", "--set", &json]) {
            Some(_) => tracing::info!("modkeys: Caps Lock {}", if on { "is the hyper key" } else { "is Caps Lock again" }),
            None => tracing::warn!("modkeys: hidutil refused the key mapping"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::window_snap::Rect;

    fn down(key: ModKey, t: u64) -> TapInput {
        TapInput::Down { key, t_ms: t, alone: true }
    }
    fn up(key: ModKey, t: u64) -> TapInput {
        TapInput::Up { key, t_ms: t }
    }
    fn run(inputs: &[TapInput]) -> Vec<ModKey> {
        let mut d = ModTapDetector::default();
        inputs.iter().filter_map(|i| d.feed(*i)).collect()
    }

    #[test]
    fn a_modifier_tapped_twice_quickly_fires_on_the_second_press() {
        let m = ModKey::Meta;
        assert_eq!(run(&[down(m, 0), up(m, 80), down(m, 200), up(m, 260)]), [m]);
        // Triple tap: one result (the third press starts afresh).
        assert_eq!(run(&[down(m, 0), up(m, 80), down(m, 200), up(m, 260), down(m, 400), up(m, 450)]), [m]);
        // Two pairs: two results.
        let pairs = [down(m, 0), up(m, 80), down(m, 200), up(m, 260), down(m, 2000), up(m, 2050), down(m, 2200), up(m, 2250)];
        assert_eq!(run(&pairs), [m, m]);
    }

    #[test]
    fn slow_held_mixed_or_interrupted_taps_do_not_fire() {
        let m = ModKey::Alt;
        // Too slow.
        assert!(run(&[down(m, 0), up(m, 80), down(m, 80 + TAP_GAP_MAX_MS + 1)]).is_empty());
        // First press held (⌘ for a shortcut).
        assert!(run(&[down(m, 0), up(m, TAP_HOLD_MAX_MS + 1), down(m, TAP_HOLD_MAX_MS + 100)]).is_empty());
        // Another key in between (⌥ then a letter then ⌥).
        assert!(run(&[down(m, 0), up(m, 60), TapInput::Other, down(m, 200)]).is_empty());
        // Two different modifiers.
        assert!(run(&[down(m, 0), up(m, 60), down(ModKey::Shift, 150)]).is_empty());
        // Pressed together with another modifier.
        assert!(run(&[down(m, 0), up(m, 60), TapInput::Down { key: m, t_ms: 150, alone: false }]).is_empty());
    }

    #[test]
    fn flags_changed_events_become_presses_and_releases() {
        // Left ⌘ (55) going down alone, then up.
        assert_eq!(tap_input(55, FLAG_CMD, 10), TapInput::Down { key: ModKey::Meta, t_ms: 10, alone: true });
        assert_eq!(tap_input(55, 0, 20), TapInput::Up { key: ModKey::Meta, t_ms: 20 });
        // Right ⇧ (60) while ⌃ is held.
        assert_eq!(tap_input(60, FLAG_SHIFT | FLAG_CTRL, 5), TapInput::Down { key: ModKey::Shift, t_ms: 5, alone: false });
        // Caps Lock / fn are no tap keys.
        assert_eq!(tap_input(57, 0x1_0000, 5), TapInput::Other);
        assert_eq!(modifier_key(58), Some(ModKey::Alt));
        assert_eq!(modifier_key(62), Some(ModKey::Ctrl));
    }

    fn rule(key: ModKey, app: Option<&str>, id: &str) -> ModTapRule {
        ModTapRule { id: id.into(), key, action: BindingAction::MuteToggle, app: app.map(Into::into), app_name: None, enabled: true }
    }

    #[test]
    fn the_rule_for_the_app_in_front_wins() {
        let rules = vec![rule(ModKey::Meta, None, "all"), rule(ModKey::Meta, Some("com.apple.Safari"), "safari")];
        assert_eq!(resolve_tap(&rules, ModKey::Meta, Some("com.apple.Safari")).unwrap().id, "safari");
        assert_eq!(resolve_tap(&rules, ModKey::Meta, Some("com.apple.finder")).unwrap().id, "all");
        assert!(resolve_tap(&rules, ModKey::Alt, None).is_none());
    }

    #[test]
    fn validation_names_ids_and_refuses_twins_and_shift_only_dragging() {
        let mut cfg = ModKeysConfig { taps: vec![rule(ModKey::Meta, None, ""), rule(ModKey::Alt, None, "")], ..ModKeysConfig::default() };
        let ok = validate(cfg.clone()).unwrap();
        assert_eq!((ok.taps[0].id.as_str(), ok.taps[1].id.as_str()), ("d1", "d2"));
        cfg.taps = vec![rule(ModKey::Meta, None, ""), rule(ModKey::Meta, None, "")];
        assert!(validate(cfg.clone()).is_err());
        cfg.taps = vec![rule(ModKey::Meta, None, ""), rule(ModKey::Meta, Some("com.apple.Safari"), "")];
        assert!(validate(cfg.clone()).is_ok());
        let shift_only = ModKeysConfig { drag_mods: RuleMods { shift: true, ..RuleMods::default() }, ..ModKeysConfig::default() };
        assert!(validate(shift_only).is_err());
        let same = ModKeysConfig { resize_mods: default_drag(), ..ModKeysConfig::default() };
        assert!(validate(same).is_err());
    }

    #[test]
    fn only_switched_on_parts_need_the_tap() {
        assert!(!ModKeysConfig::default().wants_tap());
        assert!(ModKeysConfig { hyper: true, ..ModKeysConfig::default() }.wants_tap());
        assert!(ModKeysConfig { drag: true, ..ModKeysConfig::default() }.wants_tap());
        let mut off = rule(ModKey::Meta, None, "d1");
        off.enabled = false;
        assert!(!ModKeysConfig { taps: vec![off.clone()], ..ModKeysConfig::default() }.wants_tap());
        off.enabled = true;
        assert!(ModKeysConfig { taps: vec![off], ..ModKeysConfig::default() }.wants_tap());
        // An old or empty JSON keeps the defaults.
        let c: ModKeysConfig = serde_json::from_str("{}").unwrap();
        assert_eq!(c, ModKeysConfig::default());
        assert!(c.hyper_escape && !c.hyper && !c.drag);
    }

    #[test]
    fn dragging_moves_or_resizes_with_a_minimum_size() {
        let start = Rect::new(100.0, 50.0, 800.0, 600.0);
        assert_eq!(drag_target(start, (10.0, 10.0), (40.0, -20.0), false), Rect::new(130.0, 20.0, 800.0, 600.0));
        assert_eq!(drag_target(start, (10.0, 10.0), (60.0, 30.0), true), Rect::new(100.0, 50.0, 850.0, 620.0));
        let tiny = drag_target(start, (0.0, 0.0), (-2000.0, -2000.0), true);
        assert_eq!((tiny.w, tiny.h), (MIN_WINDOW_W, MIN_WINDOW_H));
        assert!(mods_match(FLAG_CTRL | FLAG_CMD, default_drag()));
        assert!(!mods_match(FLAG_CTRL | FLAG_CMD | FLAG_SHIFT, default_drag()), "exactly these");
    }

    #[test]
    fn the_caps_lock_mapping_is_added_and_removed_without_touching_others() {
        let printed = "(\n        {\n        HIDKeyboardModifierMappingDst = 30064771181;\n        HIDKeyboardModifierMappingSrc = 30064771129;\n    },\n        {\n        HIDKeyboardModifierMappingDst = 30064771300;\n        HIDKeyboardModifierMappingSrc = 30064771299;\n    }\n)\n";
        let list = parse_mappings(printed);
        assert_eq!(list, [(HID_CAPS_LOCK, HID_F18), (30_064_771_299, 30_064_771_300)]);
        assert!(parse_mappings("(null)\n").is_empty());
        // The real output: a row per device, each repeating the list.
        let table = "RegistryID  Key                   Value\n10000093c   UserKeyMapping   (\n        {\n        HIDKeyboardModifierMappingDst = 30064771181;\n        HIDKeyboardModifierMappingSrc = 30064771129;\n    }\n)\n10000090e   UserKeyMapping   (\n        {\n        HIDKeyboardModifierMappingDst = 30064771181;\n        HIDKeyboardModifierMappingSrc = 30064771129;\n    }\n)\n1000007d8   UserKeyMapping   (null)\n";
        assert_eq!(parse_mappings(table), [(HID_CAPS_LOCK, HID_F18)]);
        assert!(parse_mappings("RegistryID  Key                   Value\n10000093c   UserKeyMapping   (\n)\n").is_empty());
        let off = with_hyper_mapping(&list, false);
        assert_eq!(off, [(30_064_771_299, 30_064_771_300)]);
        let on = with_hyper_mapping(&off, true);
        assert!(on.contains(&(HID_CAPS_LOCK, HID_F18)) && on.contains(&(30_064_771_299, 30_064_771_300)));
        assert_eq!(with_hyper_mapping(&on, true).len(), 2, "not added twice");
        // Caps Lock mapped by another tool stays when ours is switched off.
        let theirs = [(HID_CAPS_LOCK, 30_064_771_300)];
        assert_eq!(with_hyper_mapping(&theirs, false), theirs);
        assert_eq!(
            mapping_json(&[(HID_CAPS_LOCK, HID_F18)]),
            "{\"UserKeyMapping\":[{\"HIDKeyboardModifierMappingSrc\":30064771129,\"HIDKeyboardModifierMappingDst\":30064771181}]}"
        );
        assert_eq!(mapping_json(&[]), "{\"UserKeyMapping\":[]}");
        assert_eq!(parse_number("0x700000039"), Some(HID_CAPS_LOCK));
    }

    #[test]
    fn the_tap_skips_its_own_events_and_swallows_f18() {
        let src = include_str!("modkeys.rs");
        let cb = src.split("extern \"C\" fn callback(").nth(1).unwrap().split("fn post_escape()").next().unwrap();
        let own = cb.find("FIELD_SOURCE_PID) == i64::from(std::process::id())").expect("own events pass");
        assert!(own < cb.find("KEY_DOWN | KEY_UP").unwrap());
        assert!(cb.contains("if cfg.hyper && code == KEY_F18 {"));
        assert!(cb.contains("CGEventSetFlags(event, CGEventGetFlags(event) | HYPER_FLAGS)"));
    }
}
