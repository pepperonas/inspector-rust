//! Mouse rules: a mouse button or a wheel step — alone or with modifier keys —
//! runs an action, everywhere or only while one app is in front.
//!
//! Works with any mouse: the rules are matched in an event tap on mouse
//! buttons and the scroll wheel (macOS). A press that belongs to a rule is
//! swallowed together with its release. Scrolling on a trackpad never counts
//! (those events carry a scroll phase; a wheel's do not).
//!
//! The action is the same [`BindingAction`] gestures and keyboard rules use.
//! Events this process posts itself (the `click` action, back/forward) are
//! skipped, so a rule cannot trigger a rule.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};

use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::db::DbHandle;
use crate::gestures::bindings::{self, BindingAction, Mods};
use crate::i18n::{t, tf};

/// Setting that holds the saved list (JSON).
pub const MOUSE_RULES: &str = "mouse.rules";
pub const MAX_RULES: usize = 64;
/// Highest button number a rule may name (0 = left, 1 = right, 2 = middle).
pub const MAX_BUTTON: u8 = 31;
/// A wheel rule runs at most this often; steps in between are swallowed.
pub const WHEEL_MIN_GAP_MS: u64 = 90;

fn yes() -> bool {
    true
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WheelDir {
    Up,
    Down,
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum MouseTrigger {
    Button { button: u8 },
    Wheel { dir: WheelDir },
}

/// Modifier keys that must be held — exactly these, no others.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct RuleMods {
    #[serde(default)]
    pub ctrl: bool,
    #[serde(default)]
    pub shift: bool,
    #[serde(default)]
    pub alt: bool,
    #[serde(default)]
    pub meta: bool,
}

impl RuleMods {
    pub fn as_mods(self) -> Mods {
        Mods { ctrl: self.ctrl, shift: self.shift, alt: self.alt, meta: self.meta }
    }
    fn any(self) -> bool {
        self.ctrl || self.shift || self.alt || self.meta
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MouseRule {
    #[serde(default)]
    pub id: String,
    pub trigger: MouseTrigger,
    #[serde(default)]
    pub mods: RuleMods,
    pub action: BindingAction,
    /// Only while this app is in front (bundle id). `None` = everywhere.
    #[serde(default)]
    pub app: Option<String>,
    #[serde(default)]
    pub app_name: Option<String>,
    #[serde(default = "yes")]
    pub enabled: bool,
}

// ── Pure rules ───────────────────────────────────────────────────────────────

/// Triggers that do everyday work on their own and therefore need Ctrl, Alt
/// or Cmd: the left and right button, and the vertical wheel. (Shift alone is
/// not enough — Shift+click selects, Shift+wheel scrolls sideways.)
pub fn needs_modifier(trigger: MouseTrigger) -> bool {
    match trigger {
        MouseTrigger::Button { button } => button <= 1,
        MouseTrigger::Wheel { dir } => matches!(dir, WheelDir::Up | WheelDir::Down),
    }
}

pub fn trigger_allowed(trigger: MouseTrigger, mods: RuleMods) -> bool {
    !needs_modifier(trigger) || mods.ctrl || mods.alt || mods.meta
}

fn same_scope(a: &Option<String>, b: &Option<String>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(x), Some(y)) => x.eq_ignore_ascii_case(y),
        _ => false,
    }
}

/// Clean up and check a list before it is saved.
pub fn validate(mut list: Vec<MouseRule>) -> Result<Vec<MouseRule>, String> {
    if list.len() > MAX_RULES {
        return Err(tf("mouse.err.too_many", &[("n", &MAX_RULES.to_string())]));
    }
    for r in &mut list {
        r.id = r.id.trim().to_string();
        r.app = r.app.take().map(|a| a.trim().to_string()).filter(|a| !a.is_empty());
        r.app_name = if r.app.is_some() {
            r.app_name.take().map(|a| a.trim().to_string()).filter(|a| !a.is_empty())
        } else {
            None
        };
        if let MouseTrigger::Button { button } = r.trigger {
            if button > MAX_BUTTON {
                return Err(t("mouse.err.button"));
            }
        }
        if !trigger_allowed(r.trigger, r.mods) {
            return Err(t("mouse.err.modifier"));
        }
        r.action.check()?;
    }
    // Ids: unique and present (a new row from the editor carries none).
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut keep = vec![false; list.len()];
    for (i, r) in list.iter().enumerate() {
        if !r.id.is_empty() && seen.insert(r.id.clone()) {
            keep[i] = true;
        }
    }
    let mut next = 1;
    for (i, r) in list.iter_mut().enumerate() {
        if !keep[i] {
            while seen.contains(&format!("m{next}")) {
                next += 1;
            }
            r.id = format!("m{next}");
            seen.insert(r.id.clone());
        }
    }
    for (i, a) in list.iter().enumerate() {
        for b in list.iter().skip(i + 1) {
            if a.enabled && b.enabled && a.trigger == b.trigger && a.mods == b.mods && same_scope(&a.app, &b.app) {
                return Err(t("mouse.err.duplicate"));
            }
        }
    }
    Ok(list)
}

/// Does any enabled rule use this trigger with these modifiers, and does one
/// of them belong to a single app (then the app in front must be looked up)?
pub fn candidates(rules: &[MouseRule], trigger: MouseTrigger, mods: Mods) -> (bool, bool) {
    let mut any = false;
    let mut scoped = false;
    for r in rules.iter().filter(|r| r.enabled && r.trigger == trigger && r.mods.as_mods() == mods) {
        any = true;
        scoped |= r.app.is_some();
    }
    (any, scoped)
}

/// The rule an event runs: one for the app in front wins over one that
/// applies everywhere.
pub fn resolve<'a>(rules: &'a [MouseRule], trigger: MouseTrigger, mods: Mods, frontmost: Option<&str>) -> Option<&'a MouseRule> {
    let hits = || rules.iter().filter(move |r| r.enabled && r.trigger == trigger && r.mods.as_mods() == mods);
    hits()
        .find(|r| r.app.as_deref().is_some_and(|a| bindings::app_matches(a, frontmost)))
        .or_else(|| hits().find(|r| r.app.is_none()))
}

/// The direction of one wheel event from its two deltas (vertical: positive =
/// up; horizontal: positive = left — as the system reports them, so "natural
/// scrolling" for the mouse turns them round). The larger axis decides.
pub fn wheel_dir(vertical: i64, horizontal: i64) -> Option<WheelDir> {
    if vertical == 0 && horizontal == 0 {
        return None;
    }
    Some(if vertical.abs() >= horizontal.abs() {
        if vertical > 0 { WheelDir::Up } else { WheelDir::Down }
    } else if horizontal > 0 {
        WheelDir::Left
    } else {
        WheelDir::Right
    })
}

/// A scroll event comes from a wheel when it has neither a scroll phase nor
/// a momentum phase (trackpads and the Magic Mouse set them).
pub fn is_wheel(scroll_phase: i64, momentum_phase: i64) -> bool {
    scroll_phase == 0 && momentum_phase == 0
}

/// May a wheel rule run again? (`last_ms` 0 = it never ran.)
pub fn wheel_due(last_ms: u64, now_ms: u64) -> bool {
    last_ms == 0 || now_ms.saturating_sub(last_ms) >= WHEEL_MIN_GAP_MS
}

// ── Persistence ──────────────────────────────────────────────────────────────

/// The saved list. An unreadable value yields no rules (logged).
pub fn load(db: &DbHandle) -> Vec<MouseRule> {
    let Some(json) = crate::settings::get(db, MOUSE_RULES).ok().flatten() else {
        return Vec::new();
    };
    match serde_json::from_str::<Vec<MouseRule>>(&json).map_err(|e| e.to_string()).and_then(validate) {
        Ok(list) => list,
        Err(e) => {
            tracing::warn!("mouse: saved rules unreadable ({e}) — none active");
            Vec::new()
        }
    }
}

pub fn save(db: &DbHandle, list: Vec<MouseRule>) -> Result<Vec<MouseRule>, String> {
    let list = validate(list)?;
    let json = serde_json::to_string(&list).map_err(|e| e.to_string())?;
    crate::settings::set(db, MOUSE_RULES, &json).map_err(|e| e.to_string())?;
    Ok(list)
}

// ── Running state ────────────────────────────────────────────────────────────

static LIVE: RwLock<Option<Arc<Vec<MouseRule>>>> = RwLock::new(None);
static APP: OnceLock<AppHandle> = OnceLock::new();
static TAP_OK: AtomicBool = AtomicBool::new(false);

fn live() -> Arc<Vec<MouseRule>> {
    LIVE.read().clone().unwrap_or_default()
}

/// The event tap is installed (needs the Accessibility permission).
pub fn tap_ok() -> bool {
    TAP_OK.load(Ordering::Relaxed)
}

pub fn supported() -> bool {
    cfg!(target_os = "macos")
}

/// Bring the running app in line with the saved rules.
pub fn apply(app: &AppHandle) {
    let _ = APP.set(app.clone());
    let Some(db) = app.try_state::<DbHandle>() else {
        return;
    };
    let rules = load(&db);
    let active = rules.iter().filter(|r| r.enabled).count();
    *LIVE.write() = Some(Arc::new(rules));
    tracing::info!("mouse: {active} rule(s) active");
    #[cfg(target_os = "macos")]
    macos::set_active(active > 0);
}

fn run(rule: &MouseRule) {
    let Some(app) = APP.get() else { return };
    tracing::info!("mouse: rule {} → {:?}", rule.id, rule.action.kind());
    let (app, action, held) = (app.clone(), rule.action.clone(), rule.mods.any());
    std::thread::spawn(move || {
        if held && crate::keys::needs_released_modifiers(&action) {
            crate::keys::wait_for_modifiers_released();
        }
        crate::gestures::perform_action(&app, &action);
    });
}

/// One event from the tap. `true` = it belongs to a rule and must not reach
/// the app. `run_it` false = swallow only (a wheel step inside the gap).
fn on_event(trigger: MouseTrigger, flags: u64, run_it: impl FnOnce(&MouseRule) -> bool) -> bool {
    let rules = live();
    let mods = crate::keys::mods_from_flags(flags);
    let (any, scoped) = candidates(&rules, trigger, mods);
    if !any {
        return false;
    }
    let frontmost = if scoped { crate::gestures::frontmost_app_id() } else { None };
    let Some(rule) = resolve(&rules, trigger, mods, frontmost.as_deref()) else {
        return false;
    };
    if run_it(rule) {
        run(rule);
    }
    true
}

#[cfg(target_os = "macos")]
mod macos {
    use super::*;
    use std::ffi::c_void;
    use std::sync::atomic::{AtomicIsize, AtomicU32, AtomicU64};

    type CFMachPortRef = *mut c_void;
    type CFRunLoopRef = *mut c_void;
    type CFRunLoopSourceRef = *mut c_void;
    type CFStringRef = *const c_void;
    type CGEventRef = *mut c_void;
    type CGEventTapProxy = *mut c_void;
    type Callback = extern "C" fn(CGEventTapProxy, u32, CGEventRef, *mut c_void) -> CGEventRef;

    const LEFT_DOWN: u32 = 1;
    const LEFT_UP: u32 = 2;
    const RIGHT_DOWN: u32 = 3;
    const RIGHT_UP: u32 = 4;
    const SCROLL: u32 = 22;
    const OTHER_DOWN: u32 = 25;
    const OTHER_UP: u32 = 26;
    const DISABLED_BY_TIMEOUT: u32 = 0xFFFF_FFFE;
    const DISABLED_BY_USER_INPUT: u32 = 0xFFFF_FFFF;

    const FIELD_BUTTON: u32 = 3;
    const FIELD_WHEEL_V: u32 = 11;
    const FIELD_WHEEL_H: u32 = 12;
    const FIELD_SOURCE_PID: u32 = 41;
    const FIELD_POINT_V: u32 = 96;
    const FIELD_POINT_H: u32 = 97;
    const FIELD_SCROLL_PHASE: u32 = 99;
    const FIELD_MOMENTUM_PHASE: u32 = 123;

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
    }

    static RUNNING: AtomicBool = AtomicBool::new(false);
    static TAP_PORT: AtomicIsize = AtomicIsize::new(0);
    static RUN_LOOP: AtomicIsize = AtomicIsize::new(0);
    /// Buttons whose press a rule took: their release is swallowed too.
    static HELD: AtomicU32 = AtomicU32::new(0);
    static LAST_WHEEL_MS: AtomicU64 = AtomicU64::new(0);

    fn now_ms() -> u64 {
        static START: OnceLock<std::time::Instant> = OnceLock::new();
        START.get_or_init(std::time::Instant::now).elapsed().as_millis() as u64 + 1
    }

    extern "C" fn callback(_proxy: CGEventTapProxy, kind: u32, event: CGEventRef, _info: *mut c_void) -> CGEventRef {
        if kind == DISABLED_BY_TIMEOUT || kind == DISABLED_BY_USER_INPUT {
            let port = TAP_PORT.load(Ordering::SeqCst) as CFMachPortRef;
            if !port.is_null() {
                // SAFETY: the port is the tap this callback belongs to; it is
                // never released while the process runs.
                unsafe { CGEventTapEnable(port, true) };
            }
            return event;
        }
        if !RUNNING.load(Ordering::Relaxed) || event.is_null() {
            return event;
        }
        // SAFETY (all reads below): `event` is the live event the system
        // hands this callback; the fields are plain integers.
        let field = |f: u32| unsafe { CGEventGetIntegerValueField(event, f) };
        if field(FIELD_SOURCE_PID) == i64::from(std::process::id()) {
            return event;
        }
        let swallow = match kind {
            LEFT_DOWN | RIGHT_DOWN | OTHER_DOWN => {
                let Ok(button) = u8::try_from(field(FIELD_BUTTON)) else { return event };
                if button > MAX_BUTTON {
                    return event;
                }
                let flags = unsafe { CGEventGetFlags(event) };
                let hit = on_event(MouseTrigger::Button { button }, flags, |_| true);
                if hit {
                    HELD.fetch_or(1 << button, Ordering::SeqCst);
                }
                hit
            }
            LEFT_UP | RIGHT_UP | OTHER_UP => match u8::try_from(field(FIELD_BUTTON)) {
                Ok(button) if button <= MAX_BUTTON => HELD.fetch_and(!(1 << button), Ordering::SeqCst) & (1 << button) != 0,
                _ => false,
            },
            SCROLL => {
                if !is_wheel(field(FIELD_SCROLL_PHASE), field(FIELD_MOMENTUM_PHASE)) {
                    return event;
                }
                // Line deltas; a smooth-scrolling wheel may report 0 lines
                // and only points.
                let (mut v, mut h) = (field(FIELD_WHEEL_V), field(FIELD_WHEEL_H));
                if v == 0 && h == 0 {
                    (v, h) = (field(FIELD_POINT_V), field(FIELD_POINT_H));
                }
                let Some(dir) = wheel_dir(v, h) else { return event };
                let flags = unsafe { CGEventGetFlags(event) };
                on_event(MouseTrigger::Wheel { dir }, flags, |_| {
                    let now = now_ms();
                    let due = wheel_due(LAST_WHEEL_MS.load(Ordering::Relaxed), now);
                    if due {
                        LAST_WHEEL_MS.store(now, Ordering::Relaxed);
                    }
                    due
                })
            }
            _ => false,
        };
        if swallow {
            std::ptr::null_mut()
        } else {
            event
        }
    }

    fn install() {
        let spawned = std::thread::Builder::new().name("ir-mouse-rules".into()).spawn(|| {
            let mask = [LEFT_DOWN, LEFT_UP, RIGHT_DOWN, RIGHT_UP, OTHER_DOWN, OTHER_UP, SCROLL].iter().fold(0u64, |m, k| m | (1u64 << k));
            // SAFETY: plain CoreGraphics/CoreFoundation calls on this thread's
            // own run loop; the tap and its source live as long as the process.
            unsafe {
                // Session tap, inserted at the head, able to swallow (option 0).
                let tap = CGEventTapCreate(1, 0, 0, mask, callback, std::ptr::null_mut());
                if tap.is_null() {
                    tracing::warn!("mouse: event tap unavailable (Accessibility permission missing?)");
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
                tracing::info!("mouse: tap armed");
                while RUNNING.load(Ordering::SeqCst) {
                    CFRunLoopRunInMode(kCFRunLoopDefaultMode, 1.0, false);
                }
                CGEventTapEnable(tap, false);
                RUN_LOOP.store(0, Ordering::SeqCst);
                TAP_OK.store(false, Ordering::Relaxed);
                HELD.store(0, Ordering::SeqCst);
            }
        });
        if spawned.is_err() {
            RUNNING.store(false, Ordering::SeqCst);
        }
    }

    /// Start or stop the tap (idempotent). It only exists while a rule is on.
    pub fn set_active(on: bool) {
        if on {
            if !RUNNING.swap(true, Ordering::SeqCst) {
                install();
            }
        } else if RUNNING.swap(false, Ordering::SeqCst) {
            let rl = RUN_LOOP.load(Ordering::SeqCst);
            if rl != 0 {
                // SAFETY: the run loop of the tap thread, which is still
                // alive (it clears this value only after its loop ends).
                unsafe { CFRunLoopStop(rl as CFRunLoopRef) };
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NONE: RuleMods = RuleMods { ctrl: false, shift: false, alt: false, meta: false };
    const ALT: RuleMods = RuleMods { ctrl: false, shift: false, alt: true, meta: false };

    fn rule(trigger: MouseTrigger, mods: RuleMods, app: Option<&str>) -> MouseRule {
        MouseRule { id: String::new(), trigger, mods, action: BindingAction::MuteToggle, app: app.map(Into::into), app_name: None, enabled: true }
    }
    fn button(button: u8) -> MouseTrigger {
        MouseTrigger::Button { button }
    }
    fn wheel(dir: WheelDir) -> MouseTrigger {
        MouseTrigger::Wheel { dir }
    }

    #[test]
    fn everyday_triggers_need_ctrl_alt_or_cmd() {
        let shift = RuleMods { shift: true, ..NONE };
        for t in [button(0), button(1), wheel(WheelDir::Up), wheel(WheelDir::Down)] {
            assert!(!trigger_allowed(t, NONE), "{t:?}");
            assert!(!trigger_allowed(t, shift), "{t:?} with Shift alone");
            assert!(trigger_allowed(t, ALT), "{t:?}");
        }
        for t in [button(2), button(3), button(4), wheel(WheelDir::Left), wheel(WheelDir::Right)] {
            assert!(trigger_allowed(t, NONE), "{t:?}");
        }
        assert!(validate(vec![rule(button(0), NONE, None)]).is_err());
        assert!(validate(vec![rule(button(0), ALT, None)]).is_ok());
        assert!(validate(vec![rule(button(MAX_BUTTON + 1), NONE, None)]).is_err());
    }

    #[test]
    fn rows_get_ids_and_duplicates_in_one_place_are_refused() {
        let list = validate(vec![rule(button(2), NONE, None), rule(button(3), NONE, None)]).unwrap();
        assert_eq!((list[0].id.as_str(), list[1].id.as_str()), ("m1", "m2"));
        // A kept id is not handed out again.
        let mut kept = rule(button(2), NONE, None);
        kept.id = "m1".into();
        let list = validate(vec![rule(button(3), NONE, None), kept]).unwrap();
        assert_eq!((list[0].id.as_str(), list[1].id.as_str()), ("m2", "m1"));

        assert!(validate(vec![rule(button(2), NONE, None), rule(button(2), NONE, None)]).is_err());
        // Other modifiers, another app or a switched-off twin are fine.
        assert!(validate(vec![rule(button(2), NONE, None), rule(button(2), ALT, None)]).is_ok());
        assert!(validate(vec![rule(button(2), NONE, None), rule(button(2), NONE, Some("com.apple.Safari"))]).is_ok());
        assert!(validate(vec![rule(button(2), NONE, Some("com.apple.safari")), rule(button(2), NONE, Some("com.apple.Safari"))]).is_err());
        let mut off = rule(button(2), NONE, None);
        off.enabled = false;
        assert!(validate(vec![rule(button(2), NONE, None), off]).is_ok());
    }

    #[test]
    fn an_action_is_checked_and_an_app_name_needs_an_app() {
        let mut bad = rule(button(2), NONE, None);
        bad.action = BindingAction::Shell { command: "  ".into() };
        assert!(validate(vec![bad]).is_err());
        let mut named = rule(button(2), NONE, None);
        named.app_name = Some("Safari".into());
        assert_eq!(validate(vec![named]).unwrap()[0].app_name, None);
        assert!(validate((0..=MAX_RULES).map(|i| rule(button((i % 30) as u8 + 2), NONE, Some(&format!("app.{i}")))).collect()).is_err());
    }

    #[test]
    fn the_rule_for_the_app_in_front_wins() {
        let mut everywhere = rule(button(3), NONE, None);
        everywhere.id = "all".into();
        let mut safari = rule(button(3), NONE, Some("com.apple.Safari"));
        safari.id = "safari".into();
        let rules = vec![everywhere, safari, rule(button(3), ALT, None)];
        let none = Mods::default();
        assert_eq!(resolve(&rules, button(3), none, Some("com.apple.Safari")).unwrap().id, "safari");
        assert_eq!(resolve(&rules, button(3), none, Some("com.apple.finder")).unwrap().id, "all");
        assert_eq!(resolve(&rules, button(3), none, None).unwrap().id, "all");
        // Modifiers must match exactly.
        assert!(resolve(&rules, button(3), Mods { shift: true, ..none }, None).is_none());
        assert!(resolve(&rules, button(4), none, None).is_none());
        // A rule for another app alone does nothing elsewhere.
        let only = vec![rule(button(4), NONE, Some("com.apple.Safari"))];
        assert!(resolve(&only, button(4), none, Some("com.apple.finder")).is_none());
        assert_eq!(candidates(&only, button(4), none), (true, true));
        assert_eq!(candidates(&rules, button(3), ALT.as_mods()), (true, false));
        assert_eq!(candidates(&rules, button(5), none), (false, false));
    }

    #[test]
    fn a_switched_off_rule_takes_no_event() {
        let mut off = rule(button(2), NONE, None);
        off.enabled = false;
        assert!(resolve(&[off.clone()], button(2), Mods::default(), None).is_none());
        assert_eq!(candidates(&[off], button(2), Mods::default()), (false, false));
    }

    #[test]
    fn the_larger_axis_names_the_wheel_direction() {
        assert_eq!(wheel_dir(1, 0), Some(WheelDir::Up));
        assert_eq!(wheel_dir(-3, 1), Some(WheelDir::Down));
        assert_eq!(wheel_dir(0, 2), Some(WheelDir::Left));
        assert_eq!(wheel_dir(1, -2), Some(WheelDir::Right));
        assert_eq!(wheel_dir(0, 0), None);
    }

    #[test]
    fn trackpad_scrolling_is_not_a_wheel_and_wheel_rules_are_paced() {
        assert!(is_wheel(0, 0));
        assert!(!is_wheel(2, 0) && !is_wheel(0, 1));
        assert!(wheel_due(0, 5));
        assert!(!wheel_due(100, 100 + WHEEL_MIN_GAP_MS - 1));
        assert!(wheel_due(100, 100 + WHEEL_MIN_GAP_MS));
    }

    #[test]
    fn rules_survive_the_trip_through_json() {
        let json = r#"[{"trigger":{"type":"wheel","dir":"left"},"action":{"type":"next_tab"}},
                       {"trigger":{"type":"button","button":0},"mods":{"alt":true},"action":{"type":"mute_toggle"},"app":"com.apple.Safari","enabled":false}]"#;
        let list: Vec<MouseRule> = serde_json::from_str(json).unwrap();
        assert_eq!(list[0].trigger, wheel(WheelDir::Left));
        assert!(list[0].enabled && list[0].mods == NONE);
        assert_eq!((list[1].trigger, list[1].mods, list[1].enabled), (button(0), ALT, false));
        let again: Vec<MouseRule> = serde_json::from_str(&serde_json::to_string(&list).unwrap()).unwrap();
        assert_eq!(again, list);
    }

    #[test]
    fn the_tap_skips_its_own_events_and_swallows_the_release() {
        let src = include_str!("mouse.rs");
        let cb = src.split("extern \"C\" fn callback(").nth(1).unwrap().split("fn install()").next().unwrap();
        let own = cb.find("FIELD_SOURCE_PID) == i64::from(std::process::id())").expect("own events are skipped");
        assert!(own < cb.find("on_event(").unwrap(), "… before any rule is looked up");
        assert!(cb.contains("HELD.fetch_or(1 << button"));
        assert!(cb.contains("HELD.fetch_and(!(1 << button)"));
        assert!(cb.contains("is_wheel(field(FIELD_SCROLL_PHASE), field(FIELD_MOMENTUM_PHASE))"));
    }
}
