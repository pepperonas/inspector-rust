//! Keyboard rules: a shortcut runs an action — everywhere, or only while one
//! app is in front.
//!
//! A rule is `shortcut + action (+ app)`; the action is the same
//! [`BindingAction`] gestures and mouse buttons use. Rules that apply
//! everywhere are registered as global shortcuts. A rule for one app must not
//! take the keys away from every other app, so it is matched in the keyboard
//! tap (`auto_expand`, macOS) and swallowed only while that app is in front.
//!
//! Rules cannot trigger each other: a rule that sends a shortcut which is
//! itself the trigger of a rule is refused when saving (a registered shortcut
//! also fires for a synthetic key press, so two such rules would loop).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};

use parking_lot::{Mutex, RwLock};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

use crate::db::DbHandle;
use crate::gestures::bindings::{self, BindingAction, Mods};
use crate::i18n::{t, tf};

/// Setting that holds the saved list (JSON).
pub const KEY_RULES: &str = "keys.rules";
pub const MAX_RULES: usize = 64;

fn yes() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyRule {
    #[serde(default)]
    pub id: String,
    /// The shortcut, in the hotkey-field format (`Ctrl+Alt+KeyK`).
    pub keys: String,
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

/// Function keys may be bound without a modifier; every other key types
/// something on its own (or with Shift) and needs Ctrl, Alt or Cmd.
pub fn is_function_key(code: &str) -> bool {
    code.strip_prefix('F').is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

pub fn chord_allowed(mods: Mods, code: &str) -> bool {
    mods.ctrl || mods.alt || mods.meta || is_function_key(code)
}

/// A rule's shortcut, read once: the registered form and the tap's form.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Chord {
    pub shortcut: Shortcut,
    pub keycode: u16,
    pub mods: Mods,
}

pub fn parse(keys: &str) -> Result<Chord, String> {
    let bad = || tf("keys.err.chord", &[("keys", keys.trim())]);
    let (mods, code) = bindings::parse_chord(keys).map_err(|_| bad())?;
    let shortcut = crate::hotkey::parse_shortcut(keys).map_err(|_| bad())?;
    let keycode = bindings::mac_keycode(&code).ok_or_else(bad)?;
    if !chord_allowed(mods, &code) {
        return Err(tf("keys.err.modifier", &[("keys", keys.trim())]));
    }
    Ok(Chord { shortcut, keycode, mods })
}

/// Every shortcut an action sends (sequence steps included).
fn sent_chords(action: &BindingAction) -> Vec<Shortcut> {
    match action {
        BindingAction::Shortcut { keys } => crate::hotkey::parse_shortcut(keys).ok().into_iter().collect(),
        BindingAction::Sequence { steps, .. } => steps.iter().flat_map(sent_chords).collect(),
        _ => Vec::new(),
    }
}

/// Actions that type through the clipboard: a modifier still held from the
/// rule's own shortcut would turn the paste into something else.
pub fn needs_released_modifiers(action: &BindingAction) -> bool {
    match action {
        BindingAction::Text { .. } | BindingAction::Snippet { .. } => true,
        BindingAction::Sequence { steps, .. } => steps.iter().any(needs_released_modifiers),
        _ => false,
    }
}

fn same_scope(a: &Option<String>, b: &Option<String>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(x), Some(y)) => x.eq_ignore_ascii_case(y),
        _ => false,
    }
}

/// Clean up and check a list before it is saved. `taken` = the app's other
/// shortcuts (popup, expander, built-in functions) with a label each.
pub fn validate(mut list: Vec<KeyRule>, taken: &[(Shortcut, String)]) -> Result<Vec<KeyRule>, String> {
    if list.len() > MAX_RULES {
        return Err(tf("keys.err.too_many", &[("n", &MAX_RULES.to_string())]));
    }
    let mut chords = Vec::with_capacity(list.len());
    for r in &mut list {
        r.id = r.id.trim().to_string();
        r.keys = r.keys.trim().to_string();
        r.app = r.app.take().map(|a| a.trim().to_string()).filter(|a| !a.is_empty());
        r.app_name = if r.app.is_some() {
            r.app_name.take().map(|a| a.trim().to_string()).filter(|a| !a.is_empty())
        } else {
            None
        };
        if r.app.is_some() && !cfg!(target_os = "macos") {
            return Err(t("keys.err.per_app"));
        }
        let chord = parse(&r.keys)?;
        r.action.check()?;
        if r.enabled {
            if let Some(label) = crate::hotkey::find_conflict(chord.shortcut, taken) {
                return Err(tf("keys.err.taken", &[("keys", &r.keys), ("by", label)]));
            }
        }
        chords.push(chord);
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
            while seen.contains(&format!("k{next}")) {
                next += 1;
            }
            r.id = format!("k{next}");
            seen.insert(r.id.clone());
        }
    }
    for (i, a) in list.iter().enumerate() {
        for (j, b) in list.iter().enumerate().skip(i + 1) {
            if a.enabled && b.enabled && chords[i].shortcut == chords[j].shortcut && same_scope(&a.app, &b.app) {
                return Err(tf("keys.err.duplicate", &[("keys", &a.keys)]));
            }
        }
    }
    // No rule may send the trigger of a rule.
    for r in list.iter().filter(|r| r.enabled) {
        for sent in sent_chords(&r.action) {
            if list.iter().zip(&chords).any(|(o, c)| o.enabled && c.shortcut == sent) {
                return Err(tf("keys.err.chain", &[("keys", &r.keys)]));
            }
        }
    }
    Ok(list)
}

/// The rule a pressed shortcut runs: one for the app in front wins over one
/// that applies everywhere.
pub fn resolve<'a>(rules: &'a [Compiled], shortcut: Shortcut, frontmost: Option<&str>) -> Option<&'a Compiled> {
    let hits = || rules.iter().filter(move |c| c.rule.enabled && c.chord.shortcut == shortcut);
    hits()
        .find(|c| c.rule.app.as_deref().is_some_and(|a| bindings::app_matches(a, frontmost)))
        .or_else(|| hits().find(|c| c.rule.app.is_none()))
}

/// The four modifiers of a key event's flags (CoreGraphics bits).
pub fn mods_from_flags(flags: u64) -> Mods {
    Mods {
        shift: flags & 0x0002_0000 != 0,
        ctrl: flags & 0x0004_0000 != 0,
        alt: flags & 0x0008_0000 != 0,
        meta: flags & 0x0010_0000 != 0,
    }
}

/// The rule for one app that a key press in the tap belongs to.
pub fn tap_match<'a>(rules: &'a [Compiled], keycode: u16, mods: Mods, frontmost: Option<&str>) -> Option<&'a Compiled> {
    rules.iter().find(|c| {
        c.rule.enabled
            && c.chord.keycode == keycode
            && c.chord.mods == mods
            && c.rule.app.as_deref().is_some_and(|a| bindings::app_matches(a, frontmost))
    })
}

// ── Persistence ──────────────────────────────────────────────────────────────

/// The saved list. An unreadable value yields no rules (logged).
pub fn load(db: &DbHandle) -> Vec<KeyRule> {
    let Some(json) = crate::settings::get(db, KEY_RULES).ok().flatten() else {
        return Vec::new();
    };
    match serde_json::from_str::<Vec<KeyRule>>(&json).map_err(|e| e.to_string()).and_then(|l| validate(l, &[])) {
        Ok(list) => list,
        Err(e) => {
            tracing::warn!("keys: saved rules unreadable ({e}) — none active");
            Vec::new()
        }
    }
}

pub fn save(db: &DbHandle, list: Vec<KeyRule>, taken: &[(Shortcut, String)]) -> Result<Vec<KeyRule>, String> {
    let list = validate(list, taken)?;
    let json = serde_json::to_string(&list).map_err(|e| e.to_string())?;
    crate::settings::set(db, KEY_RULES, &json).map_err(|e| e.to_string())?;
    Ok(list)
}

// ── Running state ────────────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Compiled {
    pub chord: Chord,
    pub rule: KeyRule,
}

pub fn compile(list: Vec<KeyRule>) -> Vec<Compiled> {
    list.into_iter().filter_map(|rule| parse(&rule.keys).ok().map(|chord| Compiled { chord, rule })).collect()
}

static LIVE: RwLock<Option<Arc<Vec<Compiled>>>> = RwLock::new(None);
/// At least one enabled rule for a single app exists — the tap is needed.
static TAP_WANTED: AtomicBool = AtomicBool::new(false);
static APP: OnceLock<AppHandle> = OnceLock::new();

fn live() -> Arc<Vec<Compiled>> {
    LIVE.read().clone().unwrap_or_default()
}

pub fn wants_tap() -> bool {
    TAP_WANTED.load(Ordering::Relaxed)
}

/// Shortcuts of the enabled rules, for the collision check of every other
/// shortcut field in the app.
pub fn live_chords() -> Vec<(Shortcut, String)> {
    live()
        .iter()
        .filter(|c| c.rule.enabled)
        .map(|c| (c.chord.shortcut, format!("a keyboard rule ({})", c.rule.keys)))
        .collect()
}

/// Registered global shortcuts and the ids of rules the system refused.
#[derive(Default)]
pub struct KeyRuleState {
    registered: Mutex<Vec<Shortcut>>,
    failed: Mutex<Vec<String>>,
}

impl KeyRuleState {
    pub fn failed(&self) -> Vec<String> {
        self.failed.lock().clone()
    }
}

/// Bring the running app in line with the saved rules: the live copy, the
/// global shortcuts and the keyboard tap. Call on the main thread.
pub fn apply(app: &AppHandle) {
    let _ = APP.set(app.clone());
    let Some(db) = app.try_state::<DbHandle>() else {
        return;
    };
    let Some(state) = app.try_state::<KeyRuleState>() else {
        return;
    };
    let rules = compile(load(&db));
    let mut reg = state.registered.lock();
    for sc in reg.drain(..) {
        let _ = app.global_shortcut().unregister(sc);
    }
    let mut failed = Vec::new();
    for c in rules.iter().filter(|c| c.rule.enabled && c.rule.app.is_none()) {
        let shortcut = c.chord.shortcut;
        let appc = app.clone();
        let result = app.global_shortcut().on_shortcut(shortcut, move |_a, sc, ev| {
            if ev.state == ShortcutState::Pressed && *sc == shortcut {
                on_global(&appc, shortcut);
            }
        });
        match result {
            Ok(()) => reg.push(shortcut),
            Err(e) => {
                tracing::warn!("keys: rule {} ({}) not registered: {e}", c.rule.id, c.rule.keys);
                failed.push(c.rule.id.clone());
            }
        }
    }
    drop(reg);
    *state.failed.lock() = failed;
    TAP_WANTED.store(rules.iter().any(|c| c.rule.enabled && c.rule.app.is_some()), Ordering::Relaxed);
    tracing::info!("keys: {} rule(s) active", rules.iter().filter(|c| c.rule.enabled).count());
    *LIVE.write() = Some(Arc::new(rules));
    if let Some(s) = app.try_state::<crate::auto_expand::AutoExpandState>() {
        crate::auto_expand::apply(app, &db, &s);
    }
}

fn on_global(app: &AppHandle, shortcut: Shortcut) {
    let rules = live();
    let has_app_rule = rules.iter().any(|c| c.rule.enabled && c.rule.app.is_some() && c.chord.shortcut == shortcut);
    let frontmost = if has_app_rule { crate::gestures::frontmost_app_id() } else { None };
    if let Some(c) = resolve(&rules, shortcut, frontmost.as_deref()) {
        run(app, &c.rule);
    }
}

/// Called by the keyboard tap for every real key-down. `true` = the press
/// belongs to a rule for the app in front and must not reach that app.
pub fn on_tap_key(keycode: i64, flags: u64, autorepeat: bool) -> bool {
    if !wants_tap() {
        return false;
    }
    let Ok(keycode) = u16::try_from(keycode) else {
        return false;
    };
    let rules = live();
    let mods = mods_from_flags(flags);
    // Only ask which app is in front when some rule uses these keys at all.
    if !rules.iter().any(|c| c.rule.enabled && c.rule.app.is_some() && c.chord.keycode == keycode && c.chord.mods == mods) {
        return false;
    }
    let frontmost = crate::gestures::frontmost_app_id();
    let Some(c) = tap_match(&rules, keycode, mods, frontmost.as_deref()) else {
        return false;
    };
    if !autorepeat {
        if let Some(app) = APP.get() {
            run(app, &c.rule);
        }
    }
    true
}

fn run(app: &AppHandle, rule: &KeyRule) {
    tracing::info!("keys: rule {} ({}) → {:?}", rule.id, rule.keys, rule.action.kind());
    let (app, action) = (app.clone(), rule.action.clone());
    std::thread::spawn(move || {
        if needs_released_modifiers(&action) {
            wait_for_modifiers_released();
        }
        crate::gestures::perform_action(&app, &action);
    });
}

/// Wait (at most 600 ms) until Ctrl, Alt, Cmd and Shift are up.
pub(crate) fn wait_for_modifiers_released() {
    let start = std::time::Instant::now();
    while modifiers_held() && start.elapsed() < std::time::Duration::from_millis(600) {
        std::thread::sleep(std::time::Duration::from_millis(8));
    }
}

#[cfg(target_os = "macos")]
fn modifiers_held() -> bool {
    #[link(name = "ApplicationServices", kind = "framework")]
    extern "C" {
        fn CGEventSourceFlagsState(state: u32) -> u64;
    }
    const HID_SYSTEM_STATE: u32 = 1;
    // SAFETY: a plain read of the modifier state, no arguments by reference.
    let flags = unsafe { CGEventSourceFlagsState(HID_SYSTEM_STATE) };
    mods_from_flags(flags) != Mods::default()
}

#[cfg(not(target_os = "macos"))]
fn modifiers_held() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule(keys: &str, action: BindingAction, app: Option<&str>) -> KeyRule {
        KeyRule { id: String::new(), keys: keys.into(), action, app: app.map(Into::into), app_name: None, enabled: true }
    }

    fn sc(keys: &str) -> Shortcut {
        crate::hotkey::parse_shortcut(keys).unwrap()
    }

    #[test]
    fn a_plain_key_needs_a_modifier_but_a_function_key_does_not() {
        assert!(parse("KeyK").is_err());
        assert!(parse("Shift+KeyK").is_err(), "Shift+K types a capital K");
        assert!(parse("Alt+KeyK").is_ok());
        assert!(parse("Ctrl+Shift+KeyK").is_ok());
        assert!(parse("F13").is_ok());
        assert!(parse("Shift+F5").is_ok());
        assert!(!is_function_key("F"));
        assert!(!is_function_key("Fx"));
        assert!(is_function_key("F19"));
    }

    #[test]
    fn a_shortcut_is_read_for_both_paths() {
        let c = parse(" Ctrl+Alt+KeyK ").unwrap();
        assert_eq!(c.shortcut, sc("Ctrl+Alt+KeyK"));
        assert_eq!(c.keycode, 40);
        assert_eq!(c.mods, Mods { ctrl: true, alt: true, shift: false, meta: false });
        assert!(parse("Ctrl+Nonsense").is_err());
        assert!(parse("").is_err());
    }

    #[test]
    fn validate_fills_ids_and_refuses_duplicates_in_one_scope() {
        let ok = validate(
            vec![
                rule("Ctrl+Alt+KeyK", BindingAction::MuteToggle, None),
                rule("Ctrl+Alt+KeyK", BindingAction::VolumeUp, Some("com.apple.Safari")),
            ],
            &[],
        );
        #[cfg(target_os = "macos")]
        {
            let ok = ok.unwrap();
            assert_eq!(ok[0].id, "k1");
            assert_eq!(ok[1].id, "k2");
        }
        #[cfg(not(target_os = "macos"))]
        assert!(ok.is_err(), "rules for one app need the keyboard tap");
        // Same keys, same scope.
        let twice = vec![rule("Ctrl+Alt+KeyK", BindingAction::MuteToggle, None), rule("Alt+Ctrl+KeyK", BindingAction::VolumeUp, None)];
        assert!(validate(twice.clone(), &[]).is_err());
        // A switched-off rule is no conflict.
        let mut one_off = twice;
        one_off[1].enabled = false;
        assert!(validate(one_off, &[]).is_ok());
    }

    #[test]
    fn a_kept_id_is_not_given_away() {
        let mut a = rule("Ctrl+Alt+KeyA", BindingAction::MuteToggle, None);
        let mut b = rule("Ctrl+Alt+KeyB", BindingAction::MuteToggle, None);
        b.id = "k1".into();
        a.id = String::new();
        let out = validate(vec![a, b], &[]).unwrap();
        assert_eq!(out[1].id, "k1");
        assert_eq!(out[0].id, "k2");
    }

    #[test]
    fn a_shortcut_the_app_already_uses_is_refused() {
        let taken = vec![(sc("Ctrl+Space"), "the popup hotkey".to_string())];
        let err = validate(vec![rule("Ctrl+Space", BindingAction::MuteToggle, None)], &taken).unwrap_err();
        assert!(err.contains("the popup hotkey"), "{err}");
        // Switched off, it may stay in the list.
        let mut off = rule("Ctrl+Space", BindingAction::MuteToggle, None);
        off.enabled = false;
        assert!(validate(vec![off], &taken).is_ok());
    }

    #[test]
    fn rules_cannot_trigger_each_other() {
        let send = |keys: &str| BindingAction::Shortcut { keys: keys.into() };
        // A sends B's trigger.
        let chain = vec![rule("Ctrl+Alt+KeyA", send("Ctrl+Alt+KeyB"), None), rule("Ctrl+Alt+KeyB", BindingAction::MuteToggle, None)];
        assert!(validate(chain, &[]).is_err());
        // A rule that sends its own trigger.
        assert!(validate(vec![rule("Ctrl+Alt+KeyA", send("Ctrl+Alt+KeyA"), None)], &[]).is_err());
        // Inside a sequence too.
        let seq = BindingAction::Sequence { steps: vec![BindingAction::MuteToggle, send("Ctrl+Alt+KeyB")], pause_ms: 0 };
        let hidden = vec![rule("Ctrl+Alt+KeyA", seq, None), rule("Ctrl+Alt+KeyB", BindingAction::MuteToggle, None)];
        assert!(validate(hidden, &[]).is_err());
        // Sending keys no rule listens to is the normal remap.
        assert!(validate(vec![rule("Ctrl+Alt+KeyA", send("Meta+KeyT"), None)], &[]).is_ok());
    }

    #[test]
    fn the_action_is_checked_like_everywhere_else() {
        let empty = BindingAction::Shell { command: "  ".into() };
        assert!(validate(vec![rule("Ctrl+Alt+KeyA", empty, None)], &[]).is_err());
    }

    #[test]
    fn the_rule_for_the_app_in_front_wins() {
        let rules = compile(vec![
            KeyRule { id: "all".into(), ..rule("Ctrl+Alt+KeyK", BindingAction::MuteToggle, None) },
            KeyRule { id: "safari".into(), ..rule("Ctrl+Alt+KeyK", BindingAction::VolumeUp, Some("com.apple.Safari")) },
        ]);
        let k = sc("Ctrl+Alt+KeyK");
        assert_eq!(resolve(&rules, k, Some("com.apple.Safari")).unwrap().rule.id, "safari");
        assert_eq!(resolve(&rules, k, Some("com.apple.finder")).unwrap().rule.id, "all");
        assert_eq!(resolve(&rules, k, None).unwrap().rule.id, "all");
        assert!(resolve(&rules, sc("Ctrl+Alt+KeyJ"), None).is_none());
    }

    #[test]
    fn a_rule_for_one_app_does_nothing_elsewhere() {
        let mut off = rule("Ctrl+KeyJ", BindingAction::VolumeDown, Some("com.apple.Terminal"));
        off.enabled = false;
        let rules = compile(vec![rule("Ctrl+KeyJ", BindingAction::VolumeUp, Some("com.googlecode.iterm2")), off]);
        let ctrl = Mods { ctrl: true, ..Mods::default() };
        assert!(tap_match(&rules, 38, ctrl, Some("com.googlecode.iterm2")).is_some());
        assert!(tap_match(&rules, 38, ctrl, Some("com.apple.Safari")).is_none());
        assert!(tap_match(&rules, 38, ctrl, None).is_none());
        // Switched off.
        assert!(tap_match(&rules, 38, ctrl, Some("com.apple.Terminal")).is_none());
        // Other modifiers, other key.
        assert!(tap_match(&rules, 38, Mods { ctrl: true, shift: true, ..Mods::default() }, Some("com.googlecode.iterm2")).is_none());
        assert!(tap_match(&rules, 40, ctrl, Some("com.googlecode.iterm2")).is_none());
        // And the global path never runs it elsewhere either.
        assert!(resolve(&rules, sc("Ctrl+KeyJ"), Some("com.apple.Safari")).is_none());
    }

    #[test]
    fn flags_become_the_four_modifiers() {
        // Caps Lock (0x10000), Fn (0x800000) and the numeric-pad bit are ignored.
        let m = mods_from_flags(0x0004_0000 | 0x0008_0000 | 0x0001_0000 | 0x0080_0000 | 0x0020_0000);
        assert_eq!(m, Mods { ctrl: true, alt: true, shift: false, meta: false });
        assert_eq!(mods_from_flags(0x0010_0000 | 0x0002_0000), Mods { meta: true, shift: true, ctrl: false, alt: false });
        assert_eq!(mods_from_flags(0), Mods::default());
    }

    #[test]
    fn only_pasting_actions_wait_for_the_modifiers() {
        assert!(needs_released_modifiers(&BindingAction::Text { text: "x".into() }));
        assert!(needs_released_modifiers(&BindingAction::Snippet { abbreviation: "sig".into() }));
        assert!(!needs_released_modifiers(&BindingAction::Shortcut { keys: "Meta+KeyT".into() }));
        assert!(!needs_released_modifiers(&BindingAction::MuteToggle));
        let seq = BindingAction::Sequence { steps: vec![BindingAction::MuteToggle, BindingAction::Text { text: "x".into() }], pause_ms: 0 };
        assert!(needs_released_modifiers(&seq));
    }

    #[test]
    fn rules_survive_storage_and_garbage_yields_none() {
        let db: DbHandle = Arc::new(parking_lot::Mutex::new(rusqlite::Connection::open_in_memory().unwrap()));
        crate::settings::init_table(&db).unwrap();
        assert!(load(&db).is_empty());
        let saved = save(&db, vec![rule("Ctrl+Alt+KeyK", BindingAction::MuteToggle, None)], &[]).unwrap();
        assert_eq!(load(&db), saved);
        crate::settings::set(&db, KEY_RULES, "{not json").unwrap();
        assert!(load(&db).is_empty());
        // A refused list changes nothing.
        crate::settings::set(&db, KEY_RULES, "[]").unwrap();
        assert!(save(&db, vec![rule("KeyK", BindingAction::MuteToggle, None)], &[]).is_err());
        assert!(load(&db).is_empty());
    }

    #[test]
    fn the_tap_asks_the_rules_before_anything_else_and_skips_own_events() {
        let src = include_str!("auto_expand.rs");
        let cb = src.split("extern \"C\" fn tap_callback").nth(1).unwrap();
        let ask = cb.find("crate::keys::on_tap_key(").expect("the tap asks the key rules");
        assert!(ask < cb.find("crate::gestures::note_key_down").unwrap(), "a swallowed press is not typing");
        assert!(cb[..ask].contains("own_event"), "our own synthetic keys never run a rule");
        // The tap is armed for rules alone.
        assert!(src.contains("|| crate::keys::wants_tap()"));
    }
}
