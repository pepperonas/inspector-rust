//! Dictation at the cursor: where the text of a hotkey dictation goes, typing
//! it there sentence by sentence, and replacing it with the corrected version
//! afterwards.
//!
//! **Where.** With an editable field in focus the text is typed there
//! ([`Place::Cursor`]); otherwise it collects in the overlay card
//! ([`Place::Card`]). Never into a password field or our own popup.
//!
//! **How.** Finished sentences are typed as Unicode key events, so the
//! clipboard stays the user's. Only finals are typed — the words still being
//! spoken change with every pass and are shown in the overlay. When another
//! app comes to the front the text waits until the first one is back.
//!
//! **Correcting typed text** means deleting characters in someone else's
//! window, so [`Insertion::revise`] only does it when nothing else can have
//! moved: no key or click since the text went in ([`InputWatch`]), the same
//! app in front, and — where the app shows its text — exactly our text before
//! the cursor. Otherwise the text stays and the caller offers the corrected
//! version on the clipboard.
//!
//! Our key events are posted at the *session* tap: events posted there don't
//! count as hardware input (measured 2026-12-31), so the watch sees the
//! user's keys only.

use crate::db::DbHandle;
use crate::settings;
use std::time::Instant;

/// Marks key events typed by the dictation (`kCGEventSourceUserData`).
pub const EVENT_TAG: i64 = 0x4952_4449;

/// Names and terms the user says often, one text; given to Whisper and to
/// the AI correction.
pub const KEY_VOCABULARY: &str = "transcribe.vocabulary";
/// Language of the hotkey dictation: `de` (default), `en` or `auto`.
pub const KEY_LANG: &str = "transcribe.dictation_lang";

pub fn vocabulary(db: &DbHandle) -> String {
    settings::get(db, KEY_VOCABULARY).ok().flatten().unwrap_or_default().trim().to_string()
}

/// The stored language, `de` for anything unknown.
pub fn lang_setting(db: &DbHandle) -> String {
    normalize_lang(settings::get(db, KEY_LANG).ok().flatten().as_deref()).to_string()
}

fn normalize_lang(v: Option<&str>) -> &'static str {
    match v.map(str::trim) {
        Some("en") => "en",
        Some("auto") => "auto",
        _ => "de",
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Place {
    /// Typed where the cursor is.
    Cursor,
    /// Shown in the overlay, to edit and copy.
    Card,
}

// ── Did the user touch anything? ────────────────────────────────────────────

/// The hotkey or the click that ends the dictation is input too; it is seen
/// up to this long before the stop arrives.
const STOP_GRACE_MS: u64 = 600;

/// Notices a key press or click by the user while dictated text stands in
/// their field. Times are milliseconds since the start. Pure.
#[derive(Debug, Default)]
pub struct InputWatch {
    /// The newest input already judged.
    seen: u64,
    /// Input that may turn out to be the stop itself.
    pending: Option<u64>,
    stopped: Option<u64>,
    touched: bool,
}

impl InputWatch {
    /// `age_ms` = how long ago the last hardware key press or click was.
    pub fn observe(&mut self, now: u64, age_ms: u64) {
        if let Some(p) = self.pending {
            if self.stopped.is_none() && now.saturating_sub(p) > STOP_GRACE_MS {
                self.touched = true;
            }
        }
        // Before the start: the hotkey that started it, or older.
        let Some(at) = now.checked_sub(age_ms).filter(|&at| at > STOP_GRACE_MS) else { return };
        // The age is measured in coarse steps; the same event moves a little.
        if at <= self.seen + 20 {
            return;
        }
        self.seen = at;
        match self.stopped {
            // The key repeating while it is still held.
            Some(s) if at <= s + STOP_GRACE_MS => {}
            Some(_) => self.touched = true,
            None => {
                self.touched |= self.pending.is_some();
                self.pending = Some(at);
            }
        }
    }

    pub fn stop(&mut self, now: u64) {
        if self.stopped.is_some() {
            return;
        }
        if self.pending.take().is_some_and(|p| now.saturating_sub(p) > STOP_GRACE_MS) {
            self.touched = true;
        }
        self.stopped = Some(now);
    }

    pub fn touched(&self) -> bool {
        self.touched
    }
}

// ── Text rules ──────────────────────────────────────────────────────────────

/// `piece` as it goes in after `before`: one space between words, none at the
/// start of a line, after an opening bracket or quote. Pure.
pub fn spaced(before: Option<char>, piece: &str) -> String {
    let piece = piece.trim();
    match before {
        Some(c) if !c.is_whitespace() && !"([{„“\"'‚«»/@#".contains(c) => format!(" {piece}"),
        _ => piece.to_string(),
    }
}

/// One line of plain text. A line break typed into a terminal runs the
/// command, in a chat it sends the message — and the corrected text comes from
/// a language model. Every control and line-separator character becomes a
/// space. Pure.
pub fn one_line(text: &str) -> String {
    text.split(|c: char| c.is_control() || matches!(c, '\u{2028}' | '\u{2029}'))
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// The smallest change from `old` to `new` at the end: what to delete before
/// the cursor and what to type then. Pure.
pub fn end_edit<'a>(old: &'a str, new: &'a str) -> (&'a str, &'a str) {
    let same: usize = old.chars().zip(new.chars()).take_while(|(a, b)| a == b).map(|(a, _)| a.len_utf8()).sum();
    (&old[same..], &new[same..])
}

/// Most characters deleted with the backspace key.
pub const MAX_BACKSPACES: usize = 800;

/// Can `text` be deleted with one backspace per character? Pure.
pub fn backspaceable(text: &str) -> bool {
    text.chars().count() <= MAX_BACKSPACES
        && text.chars().all(|c| !c.is_control() && (c as u32) < 0x1_0000 && !(0x300..0x370).contains(&(c as u32)))
}

/// UTF-16 pieces of at most 20 units (the limit of one key event), never
/// splitting a character. Pure.
pub fn key_chunks(text: &str) -> Vec<Vec<u16>> {
    let mut out: Vec<Vec<u16>> = Vec::new();
    let mut buf = [0u16; 2];
    for c in text.chars() {
        let units = c.encode_utf16(&mut buf);
        match out.last_mut() {
            Some(last) if last.len() + units.len() <= 20 => last.extend_from_slice(units),
            _ => out.push(units.to_vec()),
        }
    }
    out
}

/// Apps whose accessible text is the screen, not an input field: the text
/// before the cursor can't be compared there. Pure.
pub fn is_terminal(bundle_id: &str) -> bool {
    [
        "com.googlecode.iterm2",
        "com.apple.Terminal",
        "dev.warp.",
        "net.kovidgoyal.kitty",
        "com.mitchellh.ghostty",
        "com.github.wez.wezterm",
        "org.alacritty",
        "co.zeit.hyper",
    ]
    .iter()
    .any(|p| bundle_id.starts_with(p))
}

/// What the focused element allows. `None` = not known (yet). Pure.
pub fn place_for(app: Option<&str>, focus: Option<(&str, bool, bool)>) -> Option<Place> {
    let Some((role, secure, editable)) = focus else {
        return app.is_some_and(is_terminal).then_some(Place::Cursor);
    };
    if secure {
        return Some(Place::Card);
    }
    if app.is_some_and(is_terminal) {
        return Some(Place::Cursor);
    }
    match role {
        "AXTextField" | "AXTextArea" | "AXComboBox" | "AXSearchField" if editable => Some(Place::Cursor),
        "AXTextField" | "AXTextArea" => Some(Place::Card),
        // A web page or window as "focused element": an app that hasn't built
        // its accessibility tree yet looks like this too.
        "" | "AXWebArea" | "AXGroup" | "AXWindow" | "AXApplication" | "AXUnknown" | "AXScrollArea" => None,
        _ => Some(Place::Card),
    }
}

// ── The insertion ───────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Revised {
    /// The typed text was already right.
    Same,
    Replaced,
    /// Not safe to change — the text stays as typed.
    Refused,
}

/// One hotkey dictation's text on its way into another app.
pub struct Insertion {
    app: Option<String>,
    place: Option<Place>,
    typed: String,
    /// Finished text not typed yet (another app is in front, or a card).
    held: String,
    watch: InputWatch,
    begun: Instant,
}

impl Insertion {
    /// Remember what is in front right now — call before any window of ours
    /// appears. Blocking (accessibility calls); worker thread only.
    pub fn begin(own_popup_in_front: bool) -> Self {
        let app = platform::front_app();
        let place = if own_popup_in_front || !crate::expander::accessibility_granted() {
            Some(Place::Card)
        } else {
            platform::place(app.as_deref())
        };
        Insertion { app, place, typed: String::new(), held: String::new(), watch: InputWatch::default(), begun: Instant::now() }
    }

    /// Settle an unknown place: wake the app's accessibility tree and look
    /// again for a moment. No field found = the card.
    pub fn resolve(&mut self) -> Place {
        if self.place.is_none() {
            platform::wake();
            for _ in 0..8 {
                std::thread::sleep(std::time::Duration::from_millis(75));
                self.place = platform::place(self.app.as_deref());
                if self.place.is_some() {
                    break;
                }
            }
        }
        *self.place.get_or_insert(Place::Card)
    }

    fn now(&self) -> u64 {
        self.begun.elapsed().as_millis() as u64
    }

    /// Everything dictated so far, typed or not.
    pub fn all_typed(&self) -> bool {
        self.held.is_empty()
    }

    pub fn push(&mut self, piece: &str) {
        if piece.trim().is_empty() {
            return;
        }
        let gap = if self.held.is_empty() { "" } else { " " };
        self.held = format!("{}{gap}{}", self.held, one_line(piece));
        self.flush();
    }

    /// Called about ten times a second: watch for input, type what waits.
    pub fn tick(&mut self) {
        let now = self.now();
        if let Some(age) = platform::input_age_ms() {
            self.watch.observe(now, age);
        }
        self.flush();
    }

    pub fn stopped(&mut self) {
        let now = self.now();
        self.watch.stop(now);
    }

    fn can_type(&self) -> bool {
        self.app.is_some() && platform::front_app() == self.app && platform::place(self.app.as_deref()) == Some(Place::Cursor)
    }

    /// Type while the target stays in front; returns the bytes typed.
    fn type_here(&self, text: &str) -> usize {
        if !self.can_type() {
            return 0;
        }
        platform::type_text(text, &|| platform::front_app() == self.app)
    }

    fn erase_here(&self, count: usize) -> bool {
        self.can_type() && platform::backspace(count, &|| platform::front_app() == self.app)
    }

    fn flush(&mut self) {
        if self.held.is_empty() || self.place != Some(Place::Cursor) || !self.can_type() {
            return;
        }
        let terminal = self.app.as_deref().is_some_and(is_terminal);
        let before = match self.typed.chars().last() {
            Some(c) if !self.watch.touched() => Some(c),
            last => match (terminal, platform::text_before_cursor()) {
                (false, Some(t)) => t.chars().last(),
                _ => last,
            },
        };
        let text = spaced(before, &self.held);
        crate::keys::wait_for_modifiers_released();
        let done = self.type_here(&text);
        self.typed.push_str(&text[..done]);
        // Interrupted: the rest waits until the app is back.
        self.held = text[done..].trim_start().to_string();
    }

    /// Put the corrected text in place of what was typed.
    pub fn revise(&mut self, corrected: &str) -> Revised {
        self.tick();
        let lead: String = self.typed.chars().take_while(|c| c.is_whitespace()).collect();
        let new = format!("{lead}{}", one_line(corrected));
        if new == self.typed {
            return Revised::Same;
        }
        if self.typed.is_empty() || !self.held.is_empty() || self.watch.touched() || !self.can_type() {
            return Revised::Refused;
        }
        let (del, ins) = end_edit(&self.typed, &new);
        crate::keys::wait_for_modifiers_released();
        let mut selected = false;
        if !self.app.as_deref().is_some_and(is_terminal) {
            if let Some(before) = platform::text_before_cursor() {
                if !before.ends_with(&self.typed) {
                    tracing::info!("dictation: the field changed our text — left as it is");
                    return Revised::Refused;
                }
                selected = !del.is_empty() && platform::select_before_cursor(del);
            }
        }
        let cleared = if selected && ins.is_empty() {
            self.erase_here(1)
        } else if selected || del.is_empty() {
            true
        } else {
            backspaceable(del) && self.erase_here(del.chars().count())
        };
        if !cleared {
            return Revised::Refused;
        }
        if self.type_here(ins) != ins.len() {
            return Revised::Refused;
        }
        self.typed = new;
        Revised::Replaced
    }
}

#[cfg(target_os = "macos")]
mod platform {
    use super::{key_chunks, place_for, Place, EVENT_TAG};
    use crate::text_field::macos as ax;
    use std::ffi::c_void;
    use std::time::Duration;

    #[link(name = "ApplicationServices", kind = "framework")]
    extern "C" {
        fn CGEventCreateKeyboardEvent(source: *mut c_void, key: u16, down: bool) -> *mut c_void;
        fn CGEventKeyboardSetUnicodeString(event: *mut c_void, len: usize, s: *const u16);
        fn CGEventSetFlags(event: *mut c_void, flags: u64);
        fn CGEventSetIntegerValueField(event: *mut c_void, field: u32, value: i64);
        fn CGEventPost(tap: u32, event: *mut c_void);
        fn CGEventSourceSecondsSinceLastEventType(state: u32, ty: u32) -> f64;
    }
    #[link(name = "CoreFoundation", kind = "framework")]
    extern "C" {
        fn CFRelease(cf: *const c_void);
    }

    const SESSION_TAP: u32 = 1;
    const USER_DATA_FIELD: u32 = 42;
    const KEY_BACKSPACE: u16 = 51;

    pub fn front_app() -> Option<String> {
        crate::gestures::frontmost_app_id()
    }

    pub fn place(app: Option<&str>) -> Option<Place> {
        let f = ax::focus();
        place_for(app, f.as_ref().map(|f| (f.role.as_str(), f.secure, f.editable)))
    }

    pub fn wake() {
        ax::wake_accessibility();
    }

    pub fn text_before_cursor() -> Option<String> {
        ax::text_before_cursor()
    }

    pub fn select_before_cursor(tail: &str) -> bool {
        ax::select_before_cursor(tail)
    }

    /// Age of the newest key press or click of the hardware.
    pub fn input_age_ms() -> Option<u64> {
        const HID: u32 = 1;
        // Left / right mouse down, key down. SAFETY: plain reads.
        let s = [1u32, 3, 10]
            .into_iter()
            .map(|t| unsafe { CGEventSourceSecondsSinceLastEventType(HID, t) })
            .fold(f64::INFINITY, f64::min);
        (s.is_finite() && s >= 0.0).then_some((s * 1000.0) as u64)
    }

    fn key(code: u16, text: Option<&[u16]>) -> bool {
        for down in [true, false] {
            // SAFETY: the event is ours until the release; `text` outlives the
            // call, which copies it.
            unsafe {
                let e = CGEventCreateKeyboardEvent(std::ptr::null_mut(), code, down);
                if e.is_null() {
                    return false;
                }
                if let Some(t) = text {
                    CGEventKeyboardSetUnicodeString(e, t.len(), t.as_ptr());
                }
                CGEventSetFlags(e, 0);
                CGEventSetIntegerValueField(e, USER_DATA_FIELD, EVENT_TAG);
                CGEventPost(SESSION_TAP, e);
                CFRelease(e);
            }
        }
        true
    }

    /// `still_there` is asked before every key event: switching apps in the
    /// middle must not send the rest into the next one.
    pub fn type_text(text: &str, still_there: &dyn Fn() -> bool) -> usize {
        let mut done = 0;
        for chunk in key_chunks(text) {
            if !still_there() || !key(0, Some(&chunk)) {
                break;
            }
            done += String::from_utf16_lossy(&chunk).len();
            // Some apps drop events that arrive faster than they read them.
            std::thread::sleep(Duration::from_millis(4));
        }
        done
    }

    pub fn backspace(count: usize, still_there: &dyn Fn() -> bool) -> bool {
        for _ in 0..count {
            if !still_there() || !key(KEY_BACKSPACE, None) {
                return false;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        true
    }
}

/// The hotkey is macOS only; elsewhere everything ends in the card.
#[cfg(not(target_os = "macos"))]
mod platform {
    use super::Place;
    pub fn front_app() -> Option<String> {
        None
    }
    pub fn place(_: Option<&str>) -> Option<Place> {
        Some(Place::Card)
    }
    pub fn wake() {}
    pub fn text_before_cursor() -> Option<String> {
        None
    }
    pub fn select_before_cursor(_: &str) -> bool {
        false
    }
    pub fn input_age_ms() -> Option<u64> {
        None
    }
    pub fn type_text(_: &str, _: &dyn Fn() -> bool) -> usize {
        0
    }
    pub fn backspace(_: usize, _: &dyn Fn() -> bool) -> bool {
        false
    }
}

// ── IPC ─────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct DictationConfig {
    pub vocabulary: String,
    pub lang: String,
}

#[tauri::command]
pub fn dictation_config(db: tauri::State<'_, DbHandle>) -> DictationConfig {
    DictationConfig { vocabulary: vocabulary(&db), lang: lang_setting(&db) }
}

#[tauri::command]
pub fn set_dictation_config(db: tauri::State<'_, DbHandle>, cfg: DictationConfig) -> Result<DictationConfig, String> {
    let vocab: String = cfg.vocabulary.trim().chars().take(4000).collect();
    settings::set(&db, KEY_VOCABULARY, &vocab).map_err(|e| e.to_string())?;
    settings::set(&db, KEY_LANG, normalize_lang(Some(&cfg.lang))).map_err(|e| e.to_string())?;
    Ok(dictation_config(db))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn german_is_the_default_language() {
        for (v, want) in [(None, "de"), (Some(""), "de"), (Some("fr"), "de"), (Some(" en "), "en"), (Some("auto"), "auto")] {
            assert_eq!(normalize_lang(v), want, "{v:?}");
        }
    }

    #[test]
    fn text_goes_into_editable_fields_only() {
        let app = Some("com.apple.TextEdit");
        assert_eq!(place_for(app, Some(("AXTextArea", false, true))), Some(Place::Cursor));
        assert_eq!(place_for(app, Some(("AXTextField", false, true))), Some(Place::Cursor));
        assert_eq!(place_for(app, Some(("AXTextArea", false, false))), Some(Place::Card), "read-only view");
        assert_eq!(place_for(app, Some(("AXTextField", true, true))), Some(Place::Card), "password");
        assert_eq!(place_for(app, Some(("AXButton", false, false))), Some(Place::Card));
        assert_eq!(place_for(Some("com.apple.finder"), Some(("AXOutline", false, false))), Some(Place::Card));
        // Not decided: the tree may still be missing.
        assert_eq!(place_for(app, Some(("AXWebArea", false, false))), None);
        assert_eq!(place_for(app, None), None);
    }

    #[test]
    fn terminals_take_text_although_their_view_is_read_only() {
        let t = Some("com.googlecode.iterm2");
        assert_eq!(place_for(t, Some(("AXTextArea", false, false))), Some(Place::Cursor));
        assert_eq!(place_for(t, None), Some(Place::Cursor));
        assert_eq!(place_for(t, Some(("AXTextField", true, true))), Some(Place::Card), "never a password field");
    }

    #[test]
    fn pieces_are_joined_with_one_space() {
        assert_eq!(spaced(None, " Hallo Welt. "), "Hallo Welt.");
        assert_eq!(spaced(Some('.'), "Hallo"), " Hallo");
        assert_eq!(spaced(Some(' '), "Hallo"), "Hallo");
        assert_eq!(spaced(Some('\n'), "Hallo"), "Hallo");
        assert_eq!(spaced(Some('('), "Hallo"), "Hallo");
        assert_eq!(spaced(Some('„'), "Hallo"), "Hallo");
    }

    #[test]
    fn typed_text_never_carries_a_line_break_or_control_key() {
        assert_eq!(one_line("rm -rf x\n"), "rm -rf x");
        assert_eq!(one_line("Eins.\r\nZwei.\tDrei.\u{2028}Vier.\u{1b}[A \u{85}x"), "Eins. Zwei. Drei. Vier. [A x");
        assert_eq!(one_line("  ganz normal, 3 €  "), "ganz normal, 3 €");
        let src = include_str!("dictation.rs");
        let code = &src[..src.find("#[cfg(test)]").unwrap()];
        assert!(code.contains("one_line(piece)") && code.contains("one_line(corrected)"), "both ways in are cleaned");
        assert_eq!(code.matches("platform::type_text(").count(), 1, "only type_here types, and it checks the target");
    }

    #[test]
    fn only_the_end_that_differs_is_rewritten() {
        assert_eq!(end_edit("Ich nutze Rast heute.", "Ich nutze Rust heute."), ("ast heute.", "ust heute."));
        assert_eq!(end_edit("grün", "grüß"), ("n", "ß"));
        assert_eq!(end_edit("gleich", "gleich"), ("", ""));
        assert_eq!(end_edit("ab", "abc"), ("", "c"));
        assert_eq!(end_edit("abc", "ab"), ("c", ""));
    }

    #[test]
    fn backspacing_is_limited_to_plain_text() {
        assert!(backspaceable("Grüße, ganz normal."));
        assert!(!backspaceable("zwei\nZeilen"));
        assert!(!backspaceable("👍"));
        assert!(!backspaceable("u\u{308}"), "a combining mark may go with its letter");
        assert!(!backspaceable(&"x".repeat(MAX_BACKSPACES + 1)));
    }

    #[test]
    fn key_events_hold_twenty_units_and_whole_characters() {
        let text = "Äpfel und Birnen kosten 3 € 👍👍👍👍👍👍👍👍👍👍👍 fertig";
        let c = key_chunks(text);
        assert!(c.iter().all(|p| p.len() <= 20 && String::from_utf16(p).is_ok()));
        assert_eq!(String::from_utf16(&c.concat()).unwrap(), text);
        assert!(key_chunks("").is_empty());
    }

    /// Poll every 100 ms with key presses at `keys`, stop at `stop`, end at `end`.
    fn touched(keys: &[u64], stop: u64, end: u64) -> bool {
        let mut w = InputWatch::default();
        for now in (0..=end).step_by(100) {
            // Before the start: the hotkey itself, 50 ms earlier.
            let last = keys.iter().copied().filter(|&k| k <= now).max();
            w.observe(now, last.map_or(now + 50, |k| now - k));
            if now == stop {
                w.stop(now);
            }
        }
        w.touched()
    }

    #[test]
    fn the_hotkeys_that_start_and_stop_are_not_touching() {
        assert!(!touched(&[], 5000, 9000));
        assert!(!touched(&[100], 5000, 9000), "still releasing the start hotkey");
        assert!(!touched(&[4950], 5000, 9000), "the stop hotkey");
        assert!(!touched(&[4700], 5000, 9000), "a click on the stop button");
        assert!(!touched(&[4950, 5200], 5000, 9000), "held a little longer");
    }

    #[test]
    fn typing_or_clicking_during_or_after_the_dictation_is() {
        assert!(touched(&[2000], 5000, 9000), "typed while dictating");
        assert!(touched(&[2000, 4950], 5000, 9000));
        assert!(touched(&[4500, 4950], 5000, 9000), "a key right before the stop");
        assert!(touched(&[4950, 7000], 5000, 9000), "typed while the text is being corrected");
    }

    #[test]
    fn typed_text_is_tagged_and_posted_where_it_does_not_count_as_input() {
        let src = include_str!("dictation.rs");
        let code = &src[..src.find("#[cfg(test)]").unwrap()];
        assert!(code.contains("CGEventPost(SESSION_TAP, e)") && code.contains("const SESSION_TAP: u32 = 1;"));
        assert!(code.contains("USER_DATA_FIELD, EVENT_TAG"));
        assert!(include_str!("auto_expand.rs").contains("crate::dictation::EVENT_TAG"), "dictated words never expand a snippet");
    }

    /// What the app in front reports (read only):
    /// `cargo test -p inspector-rust-core --lib dictation_focus_live -- --ignored --nocapture`
    #[test]
    #[ignore = "reads the app in front"]
    #[cfg(target_os = "macos")]
    fn dictation_focus_live() {
        let app = platform::front_app();
        println!("{app:?} focus {:?}", crate::text_field::macos::focus());
        println!("place {:?}, input {:?} ms ago", platform::place(app.as_deref()), platform::input_age_ms());
        println!("text before cursor: {:?} chars", platform::text_before_cursor().map(|t| t.chars().count()));
    }

    /// Types into a TextEdit document it opens itself and corrects the text
    /// there. Brings TextEdit to the front for a few seconds:
    /// `cargo test -p inspector-rust-core --lib dictation_types_live -- --ignored --nocapture --test-threads=1`
    /// (one thread = the main thread, whose run loop the test drives).
    #[test]
    #[ignore = "opens TextEdit and types into it"]
    #[cfg(target_os = "macos")]
    fn dictation_types_live() {
        use std::time::Duration;
        #[link(name = "CoreFoundation", kind = "framework")]
        extern "C" {
            static kCFRunLoopDefaultMode: *const std::ffi::c_void;
            fn CFRunLoopRunInMode(mode: *const std::ffi::c_void, seconds: f64, once: bool) -> i32;
        }
        // App switches only reach NSWorkspace through the main run loop.
        let wait = |ms: u64| {
            let end = Instant::now() + Duration::from_millis(ms);
            while Instant::now() < end {
                // SAFETY: runs the current thread's loop for 10 ms.
                unsafe { CFRunLoopRunInMode(kCFRunLoopDefaultMode, 0.01, false) };
                std::thread::sleep(Duration::from_millis(5));
            }
        };
        let file = std::env::temp_dir().join("diktat-test.txt");
        std::fs::write(&file, "").unwrap();
        std::process::Command::new("open").args(["-a", "TextEdit"]).arg(&file).status().unwrap();
        for _ in 0..50 {
            wait(100);
            if platform::front_app().as_deref() == Some("com.apple.TextEdit") && platform::place(Some("x")) == Some(Place::Cursor) {
                break;
            }
        }
        assert_eq!(platform::front_app().as_deref(), Some("com.apple.TextEdit"), "TextEdit never came to the front");
        let mut ins = Insertion::begin(false);
        assert_eq!(ins.resolve(), Place::Cursor);
        ins.push("Wir haben das Feature in Rast geschrieben.");
        ins.push("Danach größer gemörscht, für 3 €.");
        wait(300);
        let heard = platform::text_before_cursor();
        ins.stopped();
        let fixed = "Wir haben das Feature in Rust geschrieben. Danach größer gemergt, für 3 €.";
        let revised = ins.revise(fixed);
        wait(300);
        let after = platform::text_before_cursor();
        let _ = std::process::Command::new("osascript")
            .args(["-e", "tell application \"TextEdit\" to close (every document whose name starts with \"diktat-test\") saving no"])
            .status();
        let _ = std::fs::remove_file(&file);
        println!("{heard:?}\n{revised:?}\n{after:?}");
        assert_eq!(heard.as_deref(), Some("Wir haben das Feature in Rast geschrieben. Danach größer gemörscht, für 3 €."));
        assert_eq!(revised, Revised::Replaced);
        assert_eq!(after.as_deref(), Some(fixed));
    }
}
