//! Automations: a list of steps (click a point on the screen, paste a text,
//! press a key, wait, run a library action) that repeats until a stop rule
//! fires. Escape ends a run at any time.
//!
//! This module is the pure part — the model, the checks and the decision what
//! to do next — and is fully unit-tested. `runner` drives a run through an
//! `Executor` (the real Mac or a fake), `macos` holds the system calls.
//!
//! Extending: a new step or condition is ONE variant here, ONE arm in
//! `runner::run_step` (or `condition_reason`) and ONE editor entry + label in
//! `lib/automation.ts` / the locale files. Tests read the sources and fail
//! when one of the three is missing.

pub mod runner;
#[cfg(target_os = "macos")]
pub mod macos;

use serde::{Deserialize, Serialize};

use crate::db::DbHandle;
use crate::gestures::bindings::BindingAction;

/// Never repeat faster than this — a typo in the interval must not hammer
/// another app with hundreds of clicks a second.
pub const MIN_INTERVAL_MS: u32 = 200;
/// Longest wait a single `Wait` step or interval may ask for (1 hour).
pub const MAX_WAIT_MS: u32 = 3_600_000;
/// Most steps in one automation.
pub const MAX_STEPS: usize = 50;
/// Longest text a `Paste` step carries.
pub const MAX_TEXT_CHARS: usize = 20_000;
/// The pointer counts as moved by the user when it is this far (points) from
/// where the run left it.
pub const MOUSE_TOLERANCE_PT: f64 = 8.0;
/// Most automations stored.
pub const MAX_AUTOMATIONS: usize = 100;
/// Longest own keyword an automation may carry (`wa`, `send`, …).
pub const MAX_KEYWORD_CHARS: usize = 16;
/// Placeholder in a `Paste` step that takes the text typed after the
/// automation's keyword (`wa hello` → `hello`).
pub const TEXT_PLACEHOLDER: &str = "{text}";

const SETTINGS_KEY: &str = "automation.list";

/// A point on the screen in global top-left points (the space of
/// `CGEventGetLocation` and `CGWarpMouseCursorPosition`), plus the display it
/// was picked on — so a run never clicks into a display that is gone.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScreenPoint {
    pub x: f64,
    pub y: f64,
    /// Stable display id (CG display UUID on macOS); `None` = any display.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display: Option<String>,
    /// Pinned to a window: the run finds that app's window and computes the
    /// point from it, so moving or resizing the window does not break the
    /// step. `x`/`y` stay as where it was picked (shown in the editor).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window: Option<WindowAnchor>,
}

/// A window rectangle in global top-left points.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Rect {
    pub fn contains(&self, p: Point) -> bool {
        p.x >= self.x && p.x < self.x + self.w && p.y >= self.y && p.y < self.y + self.h
    }
}

/// The window corner a point is measured from — the nearest one when it was
/// picked, so a message field at the bottom of a chat window stays at the
/// bottom when the window grows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Corner {
    #[default]
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

/// Where a point sits in a window of an app.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WindowAnchor {
    /// Bundle id of the app whose window it is.
    pub app: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app_name: Option<String>,
    #[serde(default)]
    pub corner: Corner,
    /// Offset from that corner (signed: right/bottom corners give negatives).
    pub dx: f64,
    pub dy: f64,
}

/// Anchor `p` to the nearest corner of `frame`, per axis.
pub fn anchor_in(p: Point, frame: Rect) -> (Corner, f64, f64) {
    let left = p.x - frame.x <= frame.x + frame.w - p.x;
    let top = p.y - frame.y <= frame.y + frame.h - p.y;
    let cx = if left { frame.x } else { frame.x + frame.w };
    let cy = if top { frame.y } else { frame.y + frame.h };
    let corner = match (top, left) {
        (true, true) => Corner::TopLeft,
        (true, false) => Corner::TopRight,
        (false, true) => Corner::BottomLeft,
        (false, false) => Corner::BottomRight,
    };
    (corner, p.x - cx, p.y - cy)
}

/// The point an anchor names in `frame` — `None` when it would fall outside
/// the window (the window got too small); a run never clicks beside it.
pub fn resolve_anchor(a: &WindowAnchor, frame: Rect) -> Option<Point> {
    let (cx, cy) = match a.corner {
        Corner::TopLeft => (frame.x, frame.y),
        Corner::TopRight => (frame.x + frame.w, frame.y),
        Corner::BottomLeft => (frame.x, frame.y + frame.h),
        Corner::BottomRight => (frame.x + frame.w, frame.y + frame.h),
    };
    let p = Point { x: cx + a.dx, y: cy + a.dy };
    frame.contains(p).then_some(p)
}

/// A bundle id we hand to `open -b`: letters, digits, dots, dashes, underscores.
pub fn valid_bundle_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 255
        && !id.starts_with('-')
        && id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
}

impl ScreenPoint {
    pub fn point(&self) -> Point {
        Point { x: self.x, y: self.y }
    }
}

/// One connected display.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Display {
    pub id: String,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Display {
    pub fn contains(&self, p: Point) -> bool {
        p.x >= self.x && p.x < self.x + self.w && p.y >= self.y && p.y < self.y + self.h
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Button {
    #[default]
    Left,
    Right,
    Middle,
}

/// What a run does, one after another. Tag `type` — the TS editor mirrors it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Step {
    /// Move the pointer there and click.
    ClickAt {
        at: ScreenPoint,
        #[serde(default)]
        button: Button,
        #[serde(default = "one")]
        clicks: u8,
    },
    /// Move the pointer there.
    MoveTo { at: ScreenPoint },
    /// Paste the text (through the clipboard, which is restored).
    Paste { text: String },
    /// Press a key chord in the hotkey spec format (`Enter`, `Meta+KeyV`).
    Key { keys: String },
    /// Wait.
    Wait { ms: u32 },
    /// Any action of the library (`gestures::bindings::BindingAction`).
    Action { action: BindingAction },
    /// Bring an app to the front (launching it if needed) and wait until it
    /// is there.
    ActivateApp {
        app: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        name: Option<String>,
    },
}

fn one() -> u8 {
    1
}

impl Step {
    /// The serde tag — the editor and the labels are keyed by it.
    pub fn kind(&self) -> &'static str {
        match self {
            Step::ClickAt { .. } => "click_at",
            Step::MoveTo { .. } => "move_to",
            Step::Paste { .. } => "paste",
            Step::Key { .. } => "key",
            Step::Wait { .. } => "wait",
            Step::Action { .. } => "action",
            Step::ActivateApp { .. } => "activate_app",
        }
    }

    fn point(&self) -> Option<&ScreenPoint> {
        match self {
            Step::ClickAt { at, .. } | Step::MoveTo { at } => Some(at),
            _ => None,
        }
    }
}

/// Every step tag, in editor order. Pinned against `lib/automation.ts`.
#[cfg(test)]
pub const STEP_KINDS: &[&str] = &["activate_app", "click_at", "move_to", "paste", "key", "wait", "action"];

/// How often a run repeats.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Repeat {
    /// `None` = until a stop rule fires (Escape at the latest).
    #[serde(default)]
    pub times: Option<u32>,
    /// Pause between two runs of the steps.
    #[serde(default = "default_interval")]
    pub interval_ms: u32,
}

fn default_interval() -> u32 {
    1000
}

impl Default for Repeat {
    fn default() -> Self {
        Repeat { times: Some(1), interval_ms: default_interval() }
    }
}

/// A condition that ends a run. None exist yet — this is where OCR text,
/// a frontmost window or a pixel colour plug in.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Condition {}

/// Every condition tag. Empty for now; pinned like `STEP_KINDS`.
#[cfg(test)]
pub const CONDITION_KINDS: &[&str] = &[];

/// When a run ends on its own. Escape always ends it and is not listed here,
/// because it cannot be switched off.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StopRules {
    /// End after this many seconds (`None` = no limit).
    #[serde(default)]
    pub max_duration_s: Option<u32>,
    /// End when the user moves the pointer.
    #[serde(default = "yes")]
    pub on_mouse_move: bool,
    #[serde(default)]
    pub conditions: Vec<Condition>,
}

fn yes() -> bool {
    true
}

impl Default for StopRules {
    fn default() -> Self {
        StopRules { max_duration_s: None, on_mouse_move: true, conditions: Vec::new() }
    }
}

/// Run only while this app is in front.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AppGuard {
    pub bundle_id: String,
    #[serde(default)]
    pub name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Automation {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub steps: Vec<Step>,
    #[serde(default)]
    pub repeat: Repeat,
    #[serde(default)]
    pub stop: StopRules,
    #[serde(default)]
    pub guard: Option<AppGuard>,
    /// Own search-bar keyword: `wa hello` runs this automation with `hello`
    /// as `{text}`. Lower-case letters and digits, never a built-in command.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keyword: Option<String>,
}

/// Is `kw` a usable keyword shape: 1–16 characters, `a`–`z` and `0`–`9`.
/// Collisions are checked separately (`keyword_problem`).
pub fn valid_keyword(kw: &str) -> bool {
    let n = kw.chars().count();
    (1..=MAX_KEYWORD_CHARS).contains(&n) && kw.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
}

/// What is wrong with `kw` as the keyword of automation `self_id`, or `None`.
/// `builtins` are the search bar's own keywords (aliases and hidden triggers
/// included) — the frontend sends them, Rust only compares.
pub fn keyword_problem(kw: &str, list: &[Automation], self_id: &str, builtins: &[String]) -> Option<String> {
    if !valid_keyword(kw) {
        return Some(crate::i18n::tf("auto.err.keyword_form", &[("n", &MAX_KEYWORD_CHARS.to_string())]));
    }
    if builtins.iter().any(|b| b.trim().eq_ignore_ascii_case(kw)) {
        return Some(crate::i18n::tf("auto.err.keyword_builtin", &[("kw", kw)]));
    }
    if let Some(other) = list.iter().find(|a| a.id != self_id && a.keyword.as_deref() == Some(kw)) {
        return Some(crate::i18n::tf("auto.err.keyword_taken", &[("kw", kw), ("name", &other.name)]));
    }
    None
}

/// One pass over a paste template: `{text}` → `arg`, `{{` → `{`, `}}` → `}`,
/// everything else verbatim. Returns the text and whether `{text}` occurred.
fn scan_template(template: &str, arg: &str) -> (String, bool) {
    let mut out = String::with_capacity(template.len() + arg.len());
    let mut found = false;
    let mut rest = template;
    while let Some(c) = rest.chars().next() {
        if rest.starts_with("{{") {
            out.push('{');
            rest = &rest[2..];
        } else if rest.starts_with("}}") {
            out.push('}');
            rest = &rest[2..];
        } else if rest.starts_with(TEXT_PLACEHOLDER) {
            out.push_str(arg);
            found = true;
            rest = &rest[TEXT_PLACEHOLDER.len()..];
        } else {
            out.push(c);
            rest = &rest[c.len_utf8()..];
        }
    }
    (out, found)
}

/// The paste text with `{text}` filled in. A template without the
/// placeholder stays as it is — the typed text never replaces a fixed text.
pub fn render_text(template: &str, arg: &str) -> String {
    scan_template(template, arg).0
}

/// Does any paste step of `a` take the typed text?
pub fn uses_text(a: &Automation) -> bool {
    a.steps.iter().any(|s| matches!(s, Step::Paste { text } if scan_template(text, "").1))
}

/// A COPY of `a` with the typed text in its paste steps — the stored
/// automation never changes. An automation that takes a text refuses to
/// run without one.
pub fn render(a: &Automation, arg: Option<&str>) -> Result<Automation, String> {
    let arg = arg.map(str::trim).unwrap_or("");
    if arg.is_empty() && uses_text(a) {
        return Err(crate::i18n::t("auto.err.needs_text"));
    }
    let mut copy = a.clone();
    for s in &mut copy.steps {
        if let Step::Paste { text } = s {
            *text = render_text(text, arg);
        }
    }
    Ok(copy)
}

/// Why a run ended. Serialised as a code the frontend translates.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "code", content = "detail", rename_all = "snake_case")]
pub enum Reason {
    Esc,
    Stopped,
    Done,
    MaxDuration,
    MouseMoved,
    AppLeft,
    DisplayGone,
    WindowGone,
    StepFailed(String),
    Condition(String),
}

/// Every reason code. Pinned against the locale keys `auto.reason.*`.
#[cfg(test)]
pub const REASON_CODES: &[&str] = &[
    "esc",
    "stopped",
    "done",
    "max_duration",
    "mouse_moved",
    "app_left",
    "display_gone",
    "window_gone",
    "step_failed",
    "condition",
];

/// Check and tidy an automation. `displays` are the connected ones.
pub fn validate(a: &mut Automation, displays: &[Display]) -> Result<(), String> {
    a.name = a.name.trim().chars().take(80).collect();
    if a.name.is_empty() {
        return Err(crate::i18n::t("auto.err.no_name"));
    }
    if a.steps.is_empty() {
        return Err(crate::i18n::t("auto.err.no_steps"));
    }
    if a.steps.len() > MAX_STEPS {
        return Err(crate::i18n::tf("auto.err.too_many_steps", &[("n", &MAX_STEPS.to_string())]));
    }
    if a.repeat.interval_ms < MIN_INTERVAL_MS {
        return Err(crate::i18n::tf("auto.err.interval", &[("ms", &MIN_INTERVAL_MS.to_string())]));
    }
    if a.repeat.interval_ms > MAX_WAIT_MS {
        return Err(crate::i18n::t("auto.err.wait_too_long"));
    }
    if a.repeat.times == Some(0) {
        return Err(crate::i18n::t("auto.err.times"));
    }
    if a.stop.max_duration_s == Some(0) {
        a.stop.max_duration_s = None;
    }
    a.keyword = a.keyword.as_deref().map(|k| k.trim().to_lowercase()).filter(|k| !k.is_empty());
    if let Some(kw) = &a.keyword {
        if !valid_keyword(kw) {
            return Err(crate::i18n::tf("auto.err.keyword_form", &[("n", &MAX_KEYWORD_CHARS.to_string())]));
        }
    }
    if let Some(g) = &mut a.guard {
        g.bundle_id = g.bundle_id.trim().to_string();
        if g.bundle_id.is_empty() {
            a.guard = None;
        }
    }
    for (i, step) in a.steps.iter_mut().enumerate() {
        let n = (i + 1).to_string();
        let at = |e: String| crate::i18n::tf("auto.err.step", &[("n", &n), ("err", &e)]);
        match step {
            Step::ClickAt { clicks, .. } => {
                *clicks = (*clicks).clamp(1, 3);
            }
            Step::Paste { text } => {
                if text.is_empty() {
                    return Err(at(crate::i18n::t("auto.err.no_text")));
                }
                if text.chars().count() > MAX_TEXT_CHARS {
                    return Err(at(crate::i18n::t("auto.err.text_too_long")));
                }
            }
            Step::Key { keys } => {
                *keys = keys.trim().to_string();
                crate::gestures::bindings::parse_chord(keys).map_err(at)?;
            }
            Step::Wait { ms } => {
                if *ms == 0 || *ms > MAX_WAIT_MS {
                    return Err(at(crate::i18n::t("auto.err.wait_too_long")));
                }
            }
            Step::Action { action } => {
                action.check().map_err(at)?;
            }
            Step::MoveTo { .. } => {}
            Step::ActivateApp { app, name } => {
                *app = app.trim().to_string();
                if !valid_bundle_id(app) {
                    return Err(at(crate::i18n::t("auto.err.no_app")));
                }
                if name.as_deref().is_some_and(|n| n.trim().is_empty()) {
                    *name = None;
                }
            }
        }
        if let Some(p) = step.point() {
            if !(p.x.is_finite() && p.y.is_finite()) {
                return Err(at(crate::i18n::t("auto.err.no_display")));
            }
            match &p.window {
                // The window may sit anywhere at run time; only its app counts.
                Some(w) => {
                    if !valid_bundle_id(&w.app) || !(w.dx.is_finite() && w.dy.is_finite()) {
                        return Err(at(crate::i18n::t("auto.err.no_app")));
                    }
                }
                None => {
                    if display_of(p, displays).is_none() {
                        return Err(at(crate::i18n::t("auto.err.no_display")));
                    }
                }
            }
        }
    }
    Ok(())
}

/// The display a point belongs to: the one it was picked on, which must
/// still contain it; without a stored display, any that contains it.
pub fn display_of<'a>(p: &ScreenPoint, displays: &'a [Display]) -> Option<&'a Display> {
    match &p.display {
        Some(id) => displays.iter().find(|d| &d.id == id && d.contains(p.point())),
        None => displays.iter().find(|d| d.contains(p.point())),
    }
}

/// Did the user move the pointer away from where the run left it?
pub fn mouse_moved(expected: Point, actual: Point) -> bool {
    let (dx, dy) = (actual.x - expected.x, actual.y - expected.y);
    (dx * dx + dy * dy).sqrt() > MOUSE_TOLERANCE_PT
}

/// What the runner knows when it asks what to do next.
#[derive(Debug, Clone, Default)]
pub struct RunState {
    pub started_ms: u64,
    /// Runs of the step list finished.
    pub runs: u32,
    /// When the last run of the step list finished.
    pub last_end_ms: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    /// Start the next run of the steps now.
    Run,
    /// Wait this long, then ask again.
    Wait(u64),
    Stop(Reason),
}

/// What the world looks like at the moment of asking.
#[derive(Debug, Clone, Copy)]
pub struct Observed {
    pub now_ms: u64,
    pub cancelled: bool,
    pub user_moved_mouse: bool,
    /// `false` when an app guard is set and another app is in front.
    pub app_ok: bool,
}

/// The one place that decides whether a run goes on.
pub fn next_decision(a: &Automation, st: &RunState, obs: Observed) -> Decision {
    if obs.cancelled {
        return Decision::Stop(Reason::Esc);
    }
    if obs.user_moved_mouse && a.stop.on_mouse_move {
        return Decision::Stop(Reason::MouseMoved);
    }
    if !obs.app_ok {
        return Decision::Stop(Reason::AppLeft);
    }
    if let Some(limit) = a.stop.max_duration_s {
        if obs.now_ms.saturating_sub(st.started_ms) >= u64::from(limit) * 1000 {
            return Decision::Stop(Reason::MaxDuration);
        }
    }
    if let Some(times) = a.repeat.times {
        if st.runs >= times {
            return Decision::Stop(Reason::Done);
        }
    }
    match st.last_end_ms {
        None => Decision::Run,
        Some(end) => {
            let due = end + u64::from(a.repeat.interval_ms);
            if obs.now_ms >= due {
                Decision::Run
            } else {
                Decision::Wait(due - obs.now_ms)
            }
        }
    }
}

/// A fresh id that no stored automation has.
pub fn fresh_id(existing: &[Automation]) -> String {
    (1..)
        .map(|n| format!("a{n}"))
        .find(|id| !existing.iter().any(|a| &a.id == id))
        .unwrap_or_else(|| "a0".into())
}

/// Parse the stored list; a broken entry drops out, the rest survives.
pub fn parse_list(stored: &str) -> Vec<Automation> {
    let Ok(values) = serde_json::from_str::<Vec<serde_json::Value>>(stored) else {
        return Vec::new();
    };
    values.into_iter().filter_map(|v| serde_json::from_value(v).ok()).collect()
}

pub fn load(db: &DbHandle) -> Vec<Automation> {
    crate::settings::get(db, SETTINGS_KEY).ok().flatten().map(|s| parse_list(&s)).unwrap_or_default()
}

fn store(db: &DbHandle, list: &[Automation]) -> Result<(), String> {
    let json = serde_json::to_string(list).map_err(|e| e.to_string())?;
    crate::settings::set(db, SETTINGS_KEY, &json).map_err(|e| e.to_string())
}

/// Every script hash a list carries (shell / AppleScript actions).
pub fn script_hashes(list: &[Automation]) -> Vec<String> {
    list.iter()
        .flat_map(|a| a.steps.iter())
        .filter_map(|s| match s {
            Step::Action { action } => Some(action.script_hashes()),
            _ => None,
        })
        .flatten()
        .collect()
}

/// Insert or replace one automation (by id; an empty id gets a fresh one).
/// Returns the stored list. Scripts newly written by this save are approved
/// on this Mac, the same rule as the gesture and key editors.
/// `builtins` are the search bar's own keywords (see `keyword_problem`).
pub fn save(db: &DbHandle, mut a: Automation, displays: &[Display], builtins: &[String]) -> Result<Vec<Automation>, String> {
    validate(&mut a, displays)?;
    let mut list = load(db);
    let before = script_hashes(&list);
    if a.id.trim().is_empty() || !a.id.chars().all(|c| c.is_ascii_alphanumeric()) {
        a.id = fresh_id(&list);
    }
    if let Some(kw) = &a.keyword {
        if let Some(problem) = keyword_problem(kw, &list, &a.id, builtins) {
            return Err(problem);
        }
    }
    match list.iter_mut().find(|x| x.id == a.id) {
        Some(slot) => *slot = a,
        None => {
            if list.len() >= MAX_AUTOMATIONS {
                return Err(crate::i18n::tf("auto.err.too_many", &[("n", &MAX_AUTOMATIONS.to_string())]));
            }
            list.push(a)
        }
    }
    store(db, &list)?;
    let fresh = crate::actions::newly_written(&before, &script_hashes(&list));
    crate::actions::approve(db, &fresh);
    Ok(list)
}

pub fn delete(db: &DbHandle, id: &str) -> Result<Vec<Automation>, String> {
    let mut list = load(db);
    list.retain(|a| a.id != id);
    store(db, &list)?;
    Ok(list)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn screen() -> Vec<Display> {
        vec![
            Display { id: "main".into(), x: 0.0, y: 0.0, w: 1512.0, h: 982.0 },
            Display { id: "ext".into(), x: -1920.0, y: -100.0, w: 1920.0, h: 1080.0 },
        ]
    }

    fn pt(x: f64, y: f64, d: Option<&str>) -> ScreenPoint {
        ScreenPoint { x, y, display: d.map(String::from), window: None }
    }

    fn basic() -> Automation {
        Automation {
            id: String::new(),
            name: "Senden".into(),
            steps: vec![
                Step::Paste { text: "hallo".into() },
                Step::ClickAt { at: pt(100.0, 200.0, Some("main")), button: Button::Left, clicks: 1 },
                Step::Key { keys: "Enter".into() },
            ],
            repeat: Repeat { times: Some(3), interval_ms: 1000 },
            stop: StopRules::default(),
            guard: None,
            keyword: None,
        }
    }

    fn obs(now: u64) -> Observed {
        Observed { now_ms: now, cancelled: false, user_moved_mouse: false, app_ok: true }
    }

    #[test]
    fn a_plain_automation_validates() {
        let mut a = basic();
        assert_eq!(validate(&mut a, &screen()), Ok(()));
    }

    #[test]
    fn the_interval_has_a_floor() {
        let mut a = basic();
        a.repeat.interval_ms = MIN_INTERVAL_MS - 1;
        assert!(validate(&mut a, &screen()).is_err());
        a.repeat.interval_ms = MIN_INTERVAL_MS;
        assert!(validate(&mut a, &screen()).is_ok());
    }

    #[test]
    fn empty_name_steps_text_and_zero_times_are_refused() {
        let mut a = basic();
        a.name = "  ".into();
        assert!(validate(&mut a, &screen()).is_err());
        let mut a = basic();
        a.steps.clear();
        assert!(validate(&mut a, &screen()).is_err());
        let mut a = basic();
        a.steps[0] = Step::Paste { text: String::new() };
        assert!(validate(&mut a, &screen()).is_err());
        let mut a = basic();
        a.repeat.times = Some(0);
        assert!(validate(&mut a, &screen()).is_err());
    }

    #[test]
    fn a_bad_key_chord_is_refused() {
        let mut a = basic();
        a.steps[2] = Step::Key { keys: "Meta+Nonsense".into() };
        assert!(validate(&mut a, &screen()).is_err());
    }

    #[test]
    fn a_point_must_lie_on_its_own_display() {
        let mut a = basic();
        // On the main display's coordinates but stored for the external one.
        a.steps[1] = Step::ClickAt { at: pt(100.0, 200.0, Some("ext")), button: Button::Left, clicks: 1 };
        assert!(validate(&mut a, &screen()).is_err());
        // A display that is gone.
        a.steps[1] = Step::ClickAt { at: pt(100.0, 200.0, Some("gone")), button: Button::Left, clicks: 1 };
        assert!(validate(&mut a, &screen()).is_err());
        // Negative coordinates on the display left of the main one are fine.
        a.steps[1] = Step::ClickAt { at: pt(-500.0, 0.0, Some("ext")), button: Button::Left, clicks: 1 };
        assert!(validate(&mut a, &screen()).is_ok());
        // Without a stored display any display that contains it counts.
        a.steps[1] = Step::MoveTo { at: pt(-500.0, 0.0, None) };
        assert!(validate(&mut a, &screen()).is_ok());
        a.steps[1] = Step::MoveTo { at: pt(5000.0, 0.0, None) };
        assert!(validate(&mut a, &screen()).is_err());
    }

    #[test]
    fn clicks_are_clamped() {
        let mut a = basic();
        a.steps[1] = Step::ClickAt { at: pt(1.0, 1.0, None), button: Button::Left, clicks: 9 };
        validate(&mut a, &screen()).unwrap();
        assert!(matches!(a.steps[1], Step::ClickAt { clicks: 3, .. }));
    }

    #[test]
    fn the_first_run_starts_at_once_then_waits_the_interval() {
        let a = basic();
        let mut st = RunState { started_ms: 0, ..Default::default() };
        assert_eq!(next_decision(&a, &st, obs(0)), Decision::Run);
        st.runs = 1;
        st.last_end_ms = Some(500);
        assert_eq!(next_decision(&a, &st, obs(600)), Decision::Wait(900));
        assert_eq!(next_decision(&a, &st, obs(1500)), Decision::Run);
    }

    #[test]
    fn it_ends_after_the_given_number_of_runs() {
        let a = basic();
        let st = RunState { started_ms: 0, runs: 3, last_end_ms: Some(10) };
        assert_eq!(next_decision(&a, &st, obs(5000)), Decision::Stop(Reason::Done));
    }

    #[test]
    fn endless_runs_only_end_on_a_stop_rule() {
        let mut a = basic();
        a.repeat.times = None;
        let st = RunState { started_ms: 0, runs: 10_000, last_end_ms: Some(0) };
        assert_eq!(next_decision(&a, &st, obs(5000)), Decision::Run);
        let mut o = obs(5000);
        o.cancelled = true;
        assert_eq!(next_decision(&a, &st, o), Decision::Stop(Reason::Esc));
    }

    #[test]
    fn escape_wins_over_everything_else() {
        let a = basic();
        let st = RunState { started_ms: 0, runs: 3, last_end_ms: Some(0) };
        let o = Observed { now_ms: 1, cancelled: true, user_moved_mouse: true, app_ok: false };
        assert_eq!(next_decision(&a, &st, o), Decision::Stop(Reason::Esc));
    }

    #[test]
    fn moving_the_mouse_stops_unless_switched_off() {
        let mut a = basic();
        let st = RunState::default();
        let mut o = obs(0);
        o.user_moved_mouse = true;
        assert_eq!(next_decision(&a, &st, o), Decision::Stop(Reason::MouseMoved));
        a.stop.on_mouse_move = false;
        assert_eq!(next_decision(&a, &st, o), Decision::Run);
    }

    #[test]
    fn the_duration_limit_and_the_app_guard_stop() {
        let mut a = basic();
        a.repeat.times = None;
        a.stop.max_duration_s = Some(2);
        let st = RunState { started_ms: 1000, runs: 1, last_end_ms: Some(1500) };
        assert_eq!(next_decision(&a, &st, obs(2999)), Decision::Run);
        assert_eq!(next_decision(&a, &st, obs(3000)), Decision::Stop(Reason::MaxDuration));
        let mut o = obs(1600);
        o.app_ok = false;
        assert_eq!(next_decision(&a, &st, o), Decision::Stop(Reason::AppLeft));
    }

    #[test]
    fn mouse_tolerance() {
        let p = Point { x: 10.0, y: 10.0 };
        assert!(!mouse_moved(p, Point { x: 15.0, y: 15.0 }));
        assert!(mouse_moved(p, Point { x: 20.0, y: 10.0 }));
    }

    #[test]
    fn missing_fields_take_their_defaults() {
        let a: Automation = serde_json::from_str(
            r#"{"name":"x","steps":[{"type":"click_at","at":{"x":1,"y":2}},{"type":"wait","ms":300}]}"#,
        )
        .unwrap();
        assert_eq!(a.repeat, Repeat::default());
        assert!(a.stop.on_mouse_move);
        assert!(matches!(a.steps[0], Step::ClickAt { button: Button::Left, clicks: 1, .. }));
    }

    #[test]
    fn a_broken_entry_does_not_take_the_list_down() {
        let list = parse_list(r#"[{"name":"ok","steps":[]},{"name":"bad","steps":[{"type":"nope"}]}]"#);
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].name, "ok");
        assert!(parse_list("garbage").is_empty());
    }

    #[test]
    fn roundtrip() {
        let mut a = basic();
        a.steps.push(Step::Action { action: BindingAction::Shortcut { keys: "Meta+KeyS".into() } });
        a.guard = Some(AppGuard { bundle_id: "com.apple.TextEdit".into(), name: Some("TextEdit".into()) });
        let json = serde_json::to_string(&a).unwrap();
        let back: Automation = serde_json::from_str(&json).unwrap();
        assert_eq!(back, a);
    }

    #[test]
    fn step_kinds_list_every_variant() {
        let samples = [
            Step::ActivateApp { app: "com.apple.TextEdit".into(), name: None },
            Step::ClickAt { at: pt(0.0, 0.0, None), button: Button::Left, clicks: 1 },
            Step::MoveTo { at: pt(0.0, 0.0, None) },
            Step::Paste { text: "x".into() },
            Step::Key { keys: "Enter".into() },
            Step::Wait { ms: 1 },
            Step::Action { action: BindingAction::MuteToggle },
        ];
        let kinds: Vec<&str> = samples.iter().map(|s| s.kind()).collect();
        assert_eq!(kinds, STEP_KINDS);
        for s in &samples {
            let v = serde_json::to_value(s).unwrap();
            assert_eq!(v["type"], s.kind());
        }
    }

    #[test]
    fn fresh_ids_skip_used_ones() {
        let mut a = basic();
        a.id = "a1".into();
        assert_eq!(fresh_id(&[a]), "a2");
        assert_eq!(fresh_id(&[]), "a1");
    }

    #[test]
    fn save_and_delete_in_a_db() {
        let db: DbHandle = std::sync::Arc::new(parking_lot::Mutex::new(rusqlite::Connection::open_in_memory().unwrap()));
        crate::settings::init_table(&db).unwrap();
        let list = save(&db, basic(), &screen(), &[]).unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].id, "a1");
        let mut edited = list[0].clone();
        edited.name = "Neu".into();
        let list = save(&db, edited, &screen(), &[]).unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].name, "Neu");
        assert_eq!(load(&db).len(), 1);
        assert!(delete(&db, "a1").unwrap().is_empty());
    }

    /// The editor (TS), the step arms (runner) and the labels (locales) know
    /// every step kind and every reason.
    #[test]
    fn every_kind_is_known_to_the_runner_the_editor_and_the_labels() {
        let runner = include_str!("runner.rs");
        let ts = include_str!("../../../frontend/src/lib/automation.ts");
        let en = include_str!("../../../frontend/src/locales/en.json");
        let de = include_str!("../../../frontend/src/locales/de.json");
        for k in STEP_KINDS {
            let variant: String = k
                .split('_')
                .map(|p| {
                    let mut c = p.chars();
                    c.next().map(|f| f.to_ascii_uppercase().to_string() + c.as_str()).unwrap_or_default()
                })
                .collect();
            assert!(runner.contains(&format!("Step::{variant}")), "runner has no arm for {k}");
            assert!(ts.contains(&format!("\"{k}\"")), "automation.ts does not list {k}");
            for (name, cat) in [("en", en), ("de", de)] {
                assert!(cat.contains(&format!("\"auto.step.{k}\"")), "{name}.json has no label for {k}");
            }
        }
        // Conditions (none yet): each needs a reason text in the runner and
        // a label in both catalogues.
        for c in CONDITION_KINDS {
            assert!(runner.contains(c), "runner does not handle condition {c}");
            for (name, cat) in [("en", en), ("de", de)] {
                assert!(cat.contains(&format!("\"auto.condition.{c}\"")), "{name}.json has no label for {c}");
            }
        }
        for r in REASON_CODES {
            for (name, cat) in [("en", en), ("de", de)] {
                assert!(cat.contains(&format!("\"auto.reason.{r}\"")), "{name}.json has no text for reason {r}");
            }
        }
    }

    #[test]
    fn a_point_is_anchored_to_its_nearest_corner_and_resolves_back() {
        let f = Rect { x: 100.0, y: 100.0, w: 600.0, h: 500.0 };
        for (p, corner) in [
            (Point { x: 150.0, y: 120.0 }, Corner::TopLeft),
            (Point { x: 650.0, y: 120.0 }, Corner::TopRight),
            (Point { x: 150.0, y: 560.0 }, Corner::BottomLeft),
            (Point { x: 650.0, y: 560.0 }, Corner::BottomRight),
        ] {
            let (c, dx, dy) = anchor_in(p, f);
            assert_eq!(c, corner);
            let a = WindowAnchor { app: "x".into(), app_name: None, corner: c, dx, dy };
            assert_eq!(resolve_anchor(&a, f), Some(p));
        }
        let a = WindowAnchor { app: "x".into(), app_name: None, corner: Corner::BottomRight, dx: -50.0, dy: -40.0 };
        assert_eq!(resolve_anchor(&a, Rect { x: 0.0, y: 0.0, w: 1000.0, h: 900.0 }), Some(Point { x: 950.0, y: 860.0 }));
        assert_eq!(resolve_anchor(&a, Rect { x: 0.0, y: 0.0, w: 30.0, h: 900.0 }), None);
    }

    #[test]
    fn bundle_ids_are_checked_before_they_reach_open() {
        assert!(valid_bundle_id("net.whatsapp.WhatsApp"));
        assert!(valid_bundle_id("com.google.Chrome"));
        for bad in ["", "-a", "a b", "a;rm", "a/b", "$(x)"] {
            assert!(!valid_bundle_id(bad), "{bad}");
        }
    }

    #[test]
    fn an_anchored_point_skips_the_display_check_but_not_the_app_check() {
        let mut a = basic();
        a.steps[1] = Step::ClickAt {
            at: ScreenPoint {
                x: 99999.0,
                y: 99999.0,
                display: Some("gone".into()),
                window: Some(WindowAnchor { app: "net.whatsapp.WhatsApp".into(), app_name: None, corner: Corner::TopLeft, dx: 1.0, dy: 1.0 }),
            },
            button: Button::Left,
            clicks: 1,
        };
        assert_eq!(validate(&mut a, &screen()), Ok(()));
        if let Step::ClickAt { at, .. } = &mut a.steps[1] {
            at.window.as_mut().unwrap().app = "a b".into();
        }
        assert!(validate(&mut a, &screen()).is_err());
    }

    #[test]
    fn activate_app_needs_a_real_bundle_id() {
        let mut a = basic();
        a.steps.insert(0, Step::ActivateApp { app: " net.whatsapp.WhatsApp ".into(), name: Some(" ".into()) });
        assert_eq!(validate(&mut a, &screen()), Ok(()));
        assert_eq!(a.steps[0], Step::ActivateApp { app: "net.whatsapp.WhatsApp".into(), name: None });
        a.steps[0] = Step::ActivateApp { app: "x; rm".into(), name: None };
        assert!(validate(&mut a, &screen()).is_err());
    }

    #[test]
    fn older_points_without_window_still_load() {
        let s = r#"[{"id":"a1","name":"n","steps":[{"type":"click_at","at":{"x":1,"y":2}}]}]"#;
        let list = parse_list(s);
        assert_eq!(list.len(), 1);
        assert!(matches!(&list[0].steps[0], Step::ClickAt { at, .. } if at.window.is_none()));
    }

    fn builtins() -> Vec<String> {
        vec!["auto".into(), "kill".into(), "tr".into()]
    }

    #[test]
    fn keyword_shape() {
        for ok in ["wa", "a", "send2", "x1y2z3", "abcdefghijklmnop"] {
            assert!(valid_keyword(ok), "{ok}");
        }
        for bad in ["", "WA", "w a", "w-a", "wä", "abcdefghijklmnopq", "wa!", " wa"] {
            assert!(!valid_keyword(bad), "{bad}");
        }
    }

    #[test]
    fn keywords_are_normalised_and_checked_in_validate() {
        let mut a = basic();
        a.keyword = Some("  WA ".into());
        assert_eq!(validate(&mut a, &screen()), Ok(()));
        assert_eq!(a.keyword.as_deref(), Some("wa"));
        let mut a = basic();
        a.keyword = Some("   ".into());
        assert_eq!(validate(&mut a, &screen()), Ok(()));
        assert_eq!(a.keyword, None, "a blank keyword means none");
        let mut a = basic();
        a.keyword = Some("w a".into());
        assert!(validate(&mut a, &screen()).is_err());
    }

    #[test]
    fn keyword_collisions_with_builtins_and_other_automations() {
        let mut other = basic();
        other.id = "a1".into();
        other.keyword = Some("wa".into());
        let list = vec![other];
        assert!(keyword_problem("kill", &list, "a2", &builtins()).is_some(), "a built-in keyword is taken");
        assert!(keyword_problem("kill", &[], "a2", &["Kill".into()]).is_some(), "built-ins compare case-insensitively");
        assert!(keyword_problem("wa", &list, "a2", &builtins()).is_some(), "another automation has it");
        assert!(keyword_problem("wa", &list, "a1", &builtins()).is_none(), "its own keyword is fine");
        assert!(keyword_problem("send", &list, "a2", &builtins()).is_none());
    }

    #[test]
    fn save_refuses_a_duplicate_or_builtin_keyword() {
        let db: DbHandle = std::sync::Arc::new(parking_lot::Mutex::new(rusqlite::Connection::open_in_memory().unwrap()));
        crate::settings::init_table(&db).unwrap();
        let mut first = basic();
        first.keyword = Some("wa".into());
        save(&db, first, &screen(), &builtins()).unwrap();
        let mut second = basic();
        second.keyword = Some("wa".into());
        assert!(save(&db, second, &screen(), &builtins()).is_err());
        let mut third = basic();
        third.keyword = Some("auto".into());
        assert!(save(&db, third, &screen(), &builtins()).is_err());
        assert_eq!(load(&db).len(), 1);
    }

    #[test]
    fn render_text_matrix() {
        assert_eq!(render_text("{text}", "hallo"), "hallo");
        assert_eq!(render_text("Hi {text}, {text}", "Ana"), "Hi Ana, Ana");
        assert_eq!(render_text("fixed", "ignored"), "fixed", "no placeholder: the text stays fixed");
        assert_eq!(render_text("{{text}}", "x"), "{text}", "escaped braces are literal");
        assert_eq!(render_text("a {{ b }} c", "x"), "a { b } c");
        assert_eq!(render_text("{other} {text}", "ä"), "{other} ä", "unknown tokens stay");
        assert_eq!(render_text("ünï {text}", "€"), "ünï €");
        assert_eq!(render_text("{text", "x"), "{text");
        assert_eq!(render_text("", "x"), "");
    }

    #[test]
    fn uses_text_only_counts_a_real_placeholder_in_paste_steps() {
        let mut a = basic();
        assert!(!uses_text(&a));
        a.steps[0] = Step::Paste { text: "{{text}}".into() };
        assert!(!uses_text(&a));
        a.steps[0] = Step::Paste { text: "x {text}".into() };
        assert!(uses_text(&a));
    }

    #[test]
    fn render_fills_a_copy_and_a_fixed_text_survives_an_argument() {
        let a = basic();
        let r = render(&a, Some("anything")).unwrap();
        assert_eq!(r, a, "no placeholder: nothing changes");
        let mut a = basic();
        a.steps[0] = Step::Paste { text: "{text}".into() };
        let r = render(&a, Some(" hallo Welt ")).unwrap();
        assert_eq!(r.steps[0], Step::Paste { text: "hallo Welt".into() });
        assert_eq!(a.steps[0], Step::Paste { text: "{text}".into() });
    }

    #[test]
    fn old_lists_without_keyword_load_and_save_without_the_field() {
        let list = parse_list(r#"[{"id":"a1","name":"x","steps":[{"type":"key","keys":"Enter"}]}]"#);
        assert_eq!(list[0].keyword, None);
        let json = serde_json::to_string(&list[0]).unwrap();
        assert!(!json.contains("keyword"));
    }
}
