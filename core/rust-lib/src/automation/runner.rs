//! Drives one automation run. The decisions come from `super::next_decision`;
//! everything that touches the system goes through the `Executor` trait, so
//! the whole loop — order, waits, Escape mid-pause, pointer guard — is tested
//! with a fake executor and a virtual clock.
//!
//! One run at a time. Escape is caught by `esc_watch` while a run is active
//! and swallowed there, so it never reaches the target app.

use std::sync::atomic::{AtomicBool, Ordering};

use parking_lot::Mutex;
use serde::Serialize;

use super::{
    display_of, mouse_moved, next_decision, resolve_anchor, Automation, Button, Decision, Display, Observed, Point,
    Reason, Rect, RunState, ScreenPoint, Step,
};

/// Waits are cut into slices this long so Escape is noticed quickly.
pub const SLICE_MS: u64 = 50;
/// Pause after hiding the popup, so the target app has the focus.
pub const START_DELAY_MS: u64 = 600;
/// Pause after moving the pointer before clicking (apps track hover).
const SETTLE_MS: u64 = 40;
/// How long `ActivateApp` waits for the app to come to the front (a cold
/// launch included).
pub const ACTIVATE_TIMEOUT_MS: u64 = 8000;
/// Pause after the app is in front, so its window can take key input.
const ACTIVATE_SETTLE_MS: u64 = 250;

/// Everything a run does to the system.
pub trait Executor {
    fn now_ms(&self) -> u64;
    fn sleep(&mut self, ms: u64);
    fn cursor(&self) -> Option<Point>;
    fn displays(&self) -> Vec<Display>;
    /// Bundle id of the frontmost app.
    fn frontmost(&self) -> Option<String>;
    fn move_to(&mut self, p: Point) -> Result<(), String>;
    fn click(&mut self, p: Point, button: Button, clicks: u8) -> Result<(), String>;
    fn paste(&mut self, text: &str) -> Result<(), String>;
    fn key(&mut self, keys: &str) -> Result<(), String>;
    fn action(&mut self, action: &crate::gestures::bindings::BindingAction) -> Result<(), String>;
    /// Frame of the app's front window (focused, else main), `None` when it
    /// has none or is not running.
    fn window_frame(&self, app: &str) -> Option<Rect>;
    /// Ask the app to come to the front (launching it if needed). Returns
    /// at once; the runner waits until it is frontmost.
    fn activate(&mut self, app: &str) -> Result<(), String>;
}

/// Where a point step acts right now: from its window when it is pinned to
/// one, else the stored screen point on its display.
fn resolve_point(at: &ScreenPoint, ex: &dyn Executor) -> Result<Point, Reason> {
    match &at.window {
        Some(w) => {
            let frame = ex.window_frame(&w.app).ok_or(Reason::WindowGone)?;
            let p = resolve_anchor(w, frame).ok_or(Reason::WindowGone)?;
            // Still on a connected display (a window can hang off-screen).
            let on_screen = ScreenPoint { x: p.x, y: p.y, display: None, window: None };
            if display_of(&on_screen, &ex.displays()).is_none() {
                return Err(Reason::DisplayGone);
            }
            Ok(p)
        }
        None => {
            if display_of(at, &ex.displays()).is_none() {
                return Err(Reason::DisplayGone);
            }
            Ok(at.point())
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Progress {
    pub id: String,
    pub name: String,
    /// Runs of the step list finished so far.
    pub runs: u32,
    /// Total runs, `None` = endless.
    pub total: Option<u32>,
    /// Step (1-based) being done; 0 = waiting between runs.
    pub step: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct Outcome {
    pub id: String,
    pub name: String,
    pub runs: u32,
    pub reason: Reason,
}

/// Where the run left the pointer, and how to ask whether the run may go on.
struct Guard<'a> {
    a: &'a Automation,
    cancel: &'a AtomicBool,
    expected: Option<Point>,
    /// Whether the app guard is checked right now. When the steps bring the
    /// guarded app to the front themselves, the guard protects only the
    /// steps after that — between runs the user may use other apps.
    guard_armed: bool,
}

/// Do the steps bring the guarded app to the front themselves?
fn self_activating(a: &Automation) -> bool {
    a.guard.as_ref().is_some_and(|g| {
        a.steps.iter().any(|s| matches!(s, Step::ActivateApp { app, .. } if *app == g.bundle_id))
    })
}

impl Guard<'_> {
    fn observe(&self, ex: &dyn Executor) -> Observed {
        let user_moved_mouse = match (self.expected, ex.cursor()) {
            (Some(e), Some(c)) => mouse_moved(e, c),
            _ => false,
        };
        let app_ok = match &self.a.guard {
            Some(g) if self.guard_armed => ex.frontmost().as_deref() == Some(g.bundle_id.as_str()),
            _ => true,
        };
        Observed { now_ms: ex.now_ms(), cancelled: self.cancel.load(Ordering::SeqCst), user_moved_mouse, app_ok }
    }

    /// A reason to stop right now (Escape, pointer, app) — independent of the
    /// repeat count, which only matters between runs.
    fn interrupt(&self, ex: &dyn Executor) -> Option<Reason> {
        let o = self.observe(ex);
        if o.cancelled {
            Some(Reason::Esc)
        } else if o.user_moved_mouse && self.a.stop.on_mouse_move {
            Some(Reason::MouseMoved)
        } else if !o.app_ok {
            Some(Reason::AppLeft)
        } else {
            None
        }
    }

    /// Like [`Self::wait`] but without the app guard — used while bringing
    /// the guarded app to the front, when "another app is in front" is the
    /// very thing being fixed.
    fn wait_free(&self, ex: &mut dyn Executor, ms: u64, deadline: Option<u64>) -> Option<Reason> {
        let end = ex.now_ms() + ms;
        loop {
            let o = self.observe(ex);
            if o.cancelled {
                return Some(Reason::Esc);
            }
            if o.user_moved_mouse && self.a.stop.on_mouse_move {
                return Some(Reason::MouseMoved);
            }
            let now = ex.now_ms();
            if deadline.is_some_and(|d| now >= d) {
                return Some(Reason::MaxDuration);
            }
            if now >= end {
                return None;
            }
            ex.sleep((end - now).min(SLICE_MS));
        }
    }

    /// Sleep `ms`, checking for an interrupt every slice.
    fn wait(&self, ex: &mut dyn Executor, ms: u64, deadline: Option<u64>) -> Option<Reason> {
        let end = ex.now_ms() + ms;
        loop {
            if let Some(r) = self.interrupt(ex) {
                return Some(r);
            }
            let now = ex.now_ms();
            if deadline.is_some_and(|d| now >= d) {
                return Some(Reason::MaxDuration);
            }
            if now >= end {
                return None;
            }
            ex.sleep((end - now).min(SLICE_MS));
        }
    }
}

/// Run an automation to its end. `cancel` is set by Escape / the stop button.
pub fn run(a: &Automation, ex: &mut dyn Executor, cancel: &AtomicBool, mut progress: impl FnMut(Progress)) -> Outcome {
    let mut st = RunState { started_ms: ex.now_ms(), ..Default::default() };
    let deadline = a.stop.max_duration_s.map(|s| st.started_ms + u64::from(s) * 1000);
    let rest_armed = !self_activating(a);
    let mut g = Guard { a, cancel, expected: ex.cursor(), guard_armed: rest_armed };
    let report = |st: &RunState, step: usize| Progress {
        id: a.id.clone(),
        name: a.name.clone(),
        runs: st.runs,
        total: a.repeat.times,
        step,
    };
    let reason = 'outer: loop {
        match next_decision(a, &st, g.observe(ex)) {
            Decision::Stop(r) => break r,
            Decision::Wait(ms) => {
                progress(report(&st, 0));
                if let Some(r) = g.wait(ex, ms, deadline) {
                    break r;
                }
            }
            Decision::Run => {
                for (i, step) in a.steps.iter().enumerate() {
                    if let Some(r) = g.interrupt(ex) {
                        break 'outer r;
                    }
                    progress(report(&st, i + 1));
                    if let Err(r) = run_step(step, ex, &mut g, deadline) {
                        break 'outer r;
                    }
                }
                g.guard_armed = rest_armed;
                st.runs += 1;
                st.last_end_ms = Some(ex.now_ms());
                progress(report(&st, 0));
            }
        }
    };
    Outcome { id: a.id.clone(), name: a.name.clone(), runs: st.runs, reason }
}

fn run_step(step: &Step, ex: &mut dyn Executor, g: &mut Guard, deadline: Option<u64>) -> Result<(), Reason> {
    tracing::debug!("automation step: {}", step.kind());
    let failed = |e: String| Reason::StepFailed(e);
    match step {
        Step::ClickAt { at, button, clicks } => {
            let p = resolve_point(at, ex)?;
            ex.move_to(p).map_err(failed)?;
            g.expected = Some(p);
            if let Some(r) = g.wait(ex, SETTLE_MS, deadline) {
                return Err(r);
            }
            ex.click(p, *button, *clicks).map_err(failed)?;
        }
        Step::MoveTo { at } => {
            let p = resolve_point(at, ex)?;
            ex.move_to(p).map_err(failed)?;
            g.expected = Some(p);
        }
        Step::Paste { text } => ex.paste(text).map_err(failed)?,
        Step::Key { keys } => ex.key(keys).map_err(failed)?,
        Step::Wait { ms } => {
            if let Some(r) = g.wait(ex, u64::from(*ms), deadline) {
                return Err(r);
            }
        }
        Step::Action { action } => {
            ex.action(action).map_err(failed)?;
            // An action may legitimately move the pointer; continue from there.
            g.expected = ex.cursor();
        }
        Step::ActivateApp { app, name } => {
            if ex.frontmost().as_deref() != Some(app.as_str()) {
                ex.activate(app).map_err(failed)?;
                let end = ex.now_ms() + ACTIVATE_TIMEOUT_MS;
                while ex.frontmost().as_deref() != Some(app.as_str()) {
                    if ex.now_ms() >= end {
                        let who = name.clone().unwrap_or_else(|| app.clone());
                        return Err(failed(crate::i18n::tf("auto.err.activate", &[("app", &who)])));
                    }
                    if let Some(r) = g.wait_free(ex, SLICE_MS, deadline) {
                        return Err(r);
                    }
                }
            }
            if let Some(r) = g.wait_free(ex, ACTIVATE_SETTLE_MS, deadline) {
                return Err(r);
            }
            if g.a.guard.as_ref().is_some_and(|gd| gd.bundle_id == *app) {
                g.guard_armed = true;
            }
        }
    }
    Ok(())
}

// ── The one active run ────────────────────────────────────────────────────

static RUNNING: AtomicBool = AtomicBool::new(false);
static CANCEL: AtomicBool = AtomicBool::new(false);
static STATUS: Mutex<Option<Progress>> = Mutex::new(None);

#[derive(Debug, Clone, Serialize)]
pub struct Status {
    pub running: bool,
    pub progress: Option<Progress>,
}

pub fn status() -> Status {
    Status { running: RUNNING.load(Ordering::SeqCst), progress: STATUS.lock().clone() }
}

/// Ask the active run to end (Escape, stop button, app exit).
pub fn cancel() {
    if RUNNING.load(Ordering::SeqCst) {
        CANCEL.store(true, Ordering::SeqCst);
    }
}

/// Start a run on its own thread. Refuses while one runs.
pub fn start(app: &tauri::AppHandle, a: Automation) -> Result<(), String> {
    use tauri::Emitter;
    #[cfg(target_os = "macos")]
    if !crate::expander::accessibility_granted() {
        return Err(crate::i18n::t("auto.err.no_accessibility"));
    }
    if RUNNING.swap(true, Ordering::SeqCst) {
        return Err(crate::i18n::t("auto.err.busy"));
    }
    CANCEL.store(false, Ordering::SeqCst);
    *STATUS.lock() = Some(Progress { id: a.id.clone(), name: a.name.clone(), runs: 0, total: a.repeat.times, step: 0 });
    let app = app.clone();
    let spawned = std::thread::Builder::new().name("ir-automation".into()).spawn(move || {
        #[cfg(target_os = "macos")]
        crate::esc_watch::arm_automation(&app);
        let outcome = {
            #[cfg(target_os = "macos")]
            {
                let mut ex = super::macos::MacExecutor::new(app.clone());
                ex.sleep(START_DELAY_MS);
                let app2 = app.clone();
                let mut last_toast = 0u64;
                run(&a, &mut ex, &CANCEL, |p| {
                    *STATUS.lock() = Some(p.clone());
                    let _ = app2.emit("automation-progress", &p);
                    // The toast follows the run count, not every step.
                    if p.step == 0 && u64::from(p.runs) != last_toast {
                        last_toast = u64::from(p.runs);
                        announce_progress(&app2, &p);
                    }
                })
            }
            #[cfg(not(target_os = "macos"))]
            {
                let _ = &a;
                Outcome { id: a.id.clone(), name: a.name.clone(), runs: 0, reason: Reason::StepFailed("macOS only".into()) }
            }
        };
        #[cfg(target_os = "macos")]
        crate::esc_watch::disarm_automation();
        tracing::info!("automation {:?} ended after {} run(s): {:?}", outcome.name, outcome.runs, outcome.reason);
        *STATUS.lock() = None;
        RUNNING.store(false, Ordering::SeqCst);
        announce_end(&app, &outcome);
        let _ = app.emit("automation-done", &outcome);
    });
    if let Err(e) = spawned {
        RUNNING.store(false, Ordering::SeqCst);
        *STATUS.lock() = None;
        return Err(e.to_string());
    }
    Ok(())
}

fn toast(app: &tauri::AppHandle, on: bool, title: String, subtitle: String) {
    let t = crate::status_toast::StatusToast { kind: "automation".into(), on, title, subtitle };
    let app2 = app.clone();
    let _ = app.run_on_main_thread(move || crate::status_toast::show_passive(&app2, t));
}

fn announce_progress(app: &tauri::AppHandle, p: &Progress) {
    let count = match p.total {
        Some(t) => format!("{}/{}", p.runs, t),
        None => p.runs.to_string(),
    };
    toast(app, true, crate::i18n::tf("auto.toast.running", &[("name", &p.name)]), crate::i18n::tf("auto.toast.hint", &[("count", &count)]));
}

/// The sentence for a reason, in the app language.
pub fn reason_text(r: &Reason) -> String {
    match r {
        Reason::StepFailed(e) => crate::i18n::tf("auto.reason.step_failed", &[("err", e)]),
        Reason::Condition(c) => crate::i18n::tf("auto.reason.condition", &[("what", c)]),
        other => {
            let code = serde_json::to_value(other)
                .ok()
                .and_then(|v| v.get("code").and_then(|c| c.as_str()).map(String::from))
                .unwrap_or_default();
            crate::i18n::t(&format!("auto.reason.{code}"))
        }
    }
}

fn announce_end(app: &tauri::AppHandle, o: &Outcome) {
    let ok = matches!(o.reason, Reason::Done);
    let runs = crate::i18n::tf("auto.toast.runs", &[("n", &o.runs.to_string())]);
    toast(app, ok, crate::i18n::tf("auto.toast.ended", &[("name", &o.name)]), format!("{} · {}", reason_text(&o.reason), runs));
}

#[cfg(test)]
mod tests {
    use super::super::{Repeat, ScreenPoint, StopRules};
    use super::*;
    use crate::gestures::bindings::BindingAction;

    /// Records every call; time only moves when the run sleeps.
    struct Fake {
        now: u64,
        cursor: Point,
        front: Option<String>,
        log: Vec<String>,
        /// At this time the "user" does something.
        at: Vec<(u64, Event)>,
        cancel: Option<&'static AtomicBool>,
        fail_paste: bool,
        /// Window of the app (bundle id → frame).
        windows: Vec<(&'static str, Rect)>,
        /// Asking this app to come forward makes it frontmost after this delay.
        launches: Vec<(&'static str, u64)>,
    }

    #[derive(Clone)]
    enum Event {
        Esc,
        MoveMouse(Point),
        SwitchApp(&'static str),
    }

    impl Fake {
        fn new() -> Self {
            Fake {
                now: 0,
                cursor: Point { x: 500.0, y: 500.0 },
                front: Some("com.apple.TextEdit".into()),
                log: Vec::new(),
                at: Vec::new(),
                cancel: None,
                fail_paste: false,
                windows: Vec::new(),
                launches: Vec::new(),
            }
        }
        fn fire(&mut self) {
            let due: Vec<Event> = self.at.iter().filter(|(t, _)| *t <= self.now).map(|(_, e)| e.clone()).collect();
            self.at.retain(|(t, _)| *t > self.now);
            for e in due {
                match e {
                    Event::Esc => self.cancel.unwrap().store(true, Ordering::SeqCst),
                    Event::MoveMouse(p) => self.cursor = p,
                    Event::SwitchApp(b) => self.front = Some(b.into()),
                }
            }
        }
    }

    impl Executor for Fake {
        fn now_ms(&self) -> u64 {
            self.now
        }
        fn sleep(&mut self, ms: u64) {
            self.now += ms;
            self.fire();
        }
        fn cursor(&self) -> Option<Point> {
            Some(self.cursor)
        }
        fn displays(&self) -> Vec<Display> {
            vec![Display { id: "main".into(), x: 0.0, y: 0.0, w: 1000.0, h: 800.0 }]
        }
        fn frontmost(&self) -> Option<String> {
            self.front.clone()
        }
        fn move_to(&mut self, p: Point) -> Result<(), String> {
            self.cursor = p;
            self.log.push(format!("move {} {}", p.x, p.y));
            Ok(())
        }
        fn click(&mut self, p: Point, _b: Button, n: u8) -> Result<(), String> {
            self.log.push(format!("click {} {} x{n}", p.x, p.y));
            Ok(())
        }
        fn paste(&mut self, text: &str) -> Result<(), String> {
            if self.fail_paste {
                return Err("clipboard".into());
            }
            self.log.push(format!("paste {text}"));
            Ok(())
        }
        fn key(&mut self, keys: &str) -> Result<(), String> {
            self.log.push(format!("key {keys}"));
            Ok(())
        }
        fn action(&mut self, _a: &BindingAction) -> Result<(), String> {
            self.log.push("action".into());
            Ok(())
        }
        fn window_frame(&self, app: &str) -> Option<Rect> {
            self.windows.iter().find(|(a, _)| *a == app).map(|(_, r)| *r)
        }
        fn activate(&mut self, app: &str) -> Result<(), String> {
            self.log.push(format!("activate {app}"));
            let Some((name, after)) = self.launches.iter().find(|(a, _)| *a == app).copied() else {
                return Err("not installed".into());
            };
            self.at.push((self.now + after, Event::SwitchApp(name)));
            Ok(())
        }
    }

    fn auto(times: Option<u32>) -> Automation {
        Automation {
            id: "a1".into(),
            name: "t".into(),
            steps: vec![
                Step::Paste { text: "hallo".into() },
                Step::ClickAt {
                    at: ScreenPoint { x: 100.0, y: 200.0, display: Some("main".into()), window: None },
                    button: Button::Left,
                    clicks: 1,
                },
                Step::Key { keys: "Enter".into() },
            ],
            repeat: Repeat { times, interval_ms: 1000 },
            stop: StopRules::default(),
            guard: None,
            keyword: None,
        }
    }

    fn leak() -> &'static AtomicBool {
        Box::leak(Box::new(AtomicBool::new(false)))
    }

    #[test]
    fn the_steps_run_in_order_the_given_number_of_times() {
        let mut ex = Fake::new();
        let cancel = leak();
        let out = run(&auto(Some(2)), &mut ex, cancel, |_| {});
        assert_eq!(out.reason, Reason::Done);
        assert_eq!(out.runs, 2);
        let once = ["paste hallo", "move 100 200", "click 100 200 x1", "key Enter"];
        let expect: Vec<String> = once.iter().chain(once.iter()).map(|s| s.to_string()).collect();
        assert_eq!(ex.log, expect);
        // Interval honoured: the second run started at least 1000 ms later.
        assert!(ex.now >= 1000);
    }

    #[test]
    fn a_keyword_run_pastes_the_typed_text_and_leaves_the_stored_one_alone() {
        let mut stored = auto(Some(1));
        stored.keyword = Some("wa".into());
        stored.steps[0] = Step::Paste { text: "Hi {text}!".into() };
        let snapshot = stored.clone();
        let rendered = super::super::render(&stored, Some("  hallo Welt ")).unwrap();
        let mut ex = Fake::new();
        let out = run(&rendered, &mut ex, leak(), |_| {});
        assert_eq!(out.reason, Reason::Done);
        assert_eq!(ex.log[0], "paste Hi hallo Welt!");
        assert_eq!(stored, snapshot, "rendering must never touch the stored automation");
        // Without a text it does not start at all.
        assert!(super::super::render(&stored, Some("   ")).is_err());
        assert!(super::super::render(&stored, None).is_err());
    }

    #[test]
    fn escape_in_the_pause_ends_at_once_and_nothing_more_runs() {
        let mut ex = Fake::new();
        let cancel = leak();
        ex.cancel = Some(cancel);
        ex.at.push((300, Event::Esc));
        let out = run(&auto(None), &mut ex, cancel, |_| {});
        assert_eq!(out.reason, Reason::Esc);
        assert_eq!(out.runs, 1);
        assert_eq!(ex.log.len(), 4, "no step after Escape: {:?}", ex.log);
        // Noticed within one slice, not at the end of the interval.
        assert!(ex.now < 300 + SLICE_MS + SETTLE_MS, "stopped at {}", ex.now);
    }

    #[test]
    fn escape_inside_a_wait_step_ends_it() {
        let mut ex = Fake::new();
        let cancel = leak();
        ex.cancel = Some(cancel);
        ex.at.push((500, Event::Esc));
        let mut a = auto(Some(1));
        a.steps.insert(1, Step::Wait { ms: 10_000 });
        let out = run(&a, &mut ex, cancel, |_| {});
        assert_eq!(out.reason, Reason::Esc);
        assert_eq!(ex.log, vec!["paste hallo".to_string()]);
        assert!(ex.now < 600);
    }

    #[test]
    fn the_user_moving_the_mouse_stops_but_our_own_moves_do_not() {
        let mut ex = Fake::new();
        let cancel = leak();
        // Our own moves to (100, 200) happen; the user grabs the mouse later.
        ex.at.push((1500, Event::MoveMouse(Point { x: 700.0, y: 50.0 })));
        let out = run(&auto(None), &mut ex, cancel, |_| {});
        assert_eq!(out.reason, Reason::MouseMoved);
        assert!(out.runs >= 1);
    }

    #[test]
    fn mouse_moves_are_ignored_when_the_rule_is_off() {
        let mut ex = Fake::new();
        let cancel = leak();
        ex.at.push((1500, Event::MoveMouse(Point { x: 700.0, y: 50.0 })));
        let mut a = auto(Some(3));
        a.stop.on_mouse_move = false;
        let out = run(&a, &mut ex, cancel, |_| {});
        assert_eq!(out.reason, Reason::Done);
        assert_eq!(out.runs, 3);
    }

    #[test]
    fn the_app_guard_stops_when_another_app_comes_to_the_front() {
        let mut ex = Fake::new();
        let cancel = leak();
        ex.at.push((1200, Event::SwitchApp("com.google.Chrome")));
        let mut a = auto(None);
        a.guard = Some(super::super::AppGuard { bundle_id: "com.apple.TextEdit".into(), name: None });
        let out = run(&a, &mut ex, cancel, |_| {});
        assert_eq!(out.reason, Reason::AppLeft);
    }

    #[test]
    fn the_duration_limit_ends_inside_a_wait() {
        let mut ex = Fake::new();
        let cancel = leak();
        let mut a = auto(None);
        a.repeat.interval_ms = 60_000;
        a.stop.max_duration_s = Some(2);
        let out = run(&a, &mut ex, cancel, |_| {});
        assert_eq!(out.reason, Reason::MaxDuration);
        assert!(ex.now <= 2000 + SLICE_MS, "ended at {}", ex.now);
    }

    #[test]
    fn a_failing_step_ends_the_run_with_its_reason() {
        let mut ex = Fake::new();
        ex.fail_paste = true;
        let out = run(&auto(Some(2)), &mut ex, leak(), |_| {});
        assert_eq!(out.reason, Reason::StepFailed("clipboard".into()));
        assert!(ex.log.is_empty());
    }

    #[test]
    fn a_point_on_a_missing_display_is_never_clicked() {
        let mut ex = Fake::new();
        let mut a = auto(Some(1));
        a.steps[1] = Step::ClickAt {
            at: ScreenPoint { x: 100.0, y: 200.0, display: Some("gone".into()), window: None },
            button: Button::Left,
            clicks: 1,
        };
        let out = run(&a, &mut ex, leak(), |_| {});
        assert_eq!(out.reason, Reason::DisplayGone);
        assert!(!ex.log.iter().any(|l| l.starts_with("click")));
    }

    #[test]
    fn progress_counts_runs() {
        let mut ex = Fake::new();
        let mut seen = Vec::new();
        run(&auto(Some(2)), &mut ex, leak(), |p| seen.push((p.runs, p.step)));
        assert!(seen.contains(&(0, 1)));
        assert!(seen.contains(&(1, 0)));
        assert_eq!(seen.last(), Some(&(2, 0)));
    }

    fn anchored(app: &str, corner: super::super::Corner, dx: f64, dy: f64) -> ScreenPoint {
        ScreenPoint {
            x: 0.0,
            y: 0.0,
            display: None,
            window: Some(super::super::WindowAnchor { app: app.into(), app_name: None, corner, dx, dy }),
        }
    }

    #[test]
    fn an_anchored_point_follows_its_window() {
        use super::super::Corner;
        let mut ex = Fake::new();
        // Chat window: message field 40 pt above the bottom-left corner.
        ex.windows.push(("net.whatsapp.WhatsApp", Rect { x: 100.0, y: 100.0, w: 600.0, h: 500.0 }));
        let mut a = auto(Some(1));
        a.steps[1] = Step::ClickAt { at: anchored("net.whatsapp.WhatsApp", Corner::BottomLeft, 50.0, -40.0), button: Button::Left, clicks: 1 };
        run(&a, &mut ex, leak(), |_| {});
        assert!(ex.log.contains(&"click 150 560 x1".to_string()), "{:?}", ex.log);
        // The window moved and grew: the field moves with its corner.
        let mut ex = Fake::new();
        ex.windows.push(("net.whatsapp.WhatsApp", Rect { x: 200.0, y: 50.0, w: 700.0, h: 700.0 }));
        run(&a, &mut ex, leak(), |_| {});
        assert!(ex.log.contains(&"click 250 710 x1".to_string()), "{:?}", ex.log);
    }

    #[test]
    fn a_missing_window_is_never_clicked() {
        use super::super::Corner;
        let mut ex = Fake::new();
        let mut a = auto(Some(1));
        a.steps[1] = Step::ClickAt { at: anchored("net.whatsapp.WhatsApp", Corner::TopLeft, 10.0, 10.0), button: Button::Left, clicks: 1 };
        let out = run(&a, &mut ex, leak(), |_| {});
        assert_eq!(out.reason, Reason::WindowGone);
        assert!(!ex.log.iter().any(|l| l.starts_with("click")));
        // Too small now: the point would fall outside — no click either.
        let mut ex = Fake::new();
        ex.windows.push(("net.whatsapp.WhatsApp", Rect { x: 0.0, y: 0.0, w: 5.0, h: 5.0 }));
        let out = run(&a, &mut ex, leak(), |_| {});
        assert_eq!(out.reason, Reason::WindowGone);
    }

    #[test]
    fn activate_app_waits_until_the_app_is_in_front() {
        let mut ex = Fake::new();
        ex.launches.push(("net.whatsapp.WhatsApp", 700));
        let mut a = auto(Some(1));
        a.steps.insert(0, Step::ActivateApp { app: "net.whatsapp.WhatsApp".into(), name: None });
        let out = run(&a, &mut ex, leak(), |_| {});
        assert_eq!(out.reason, Reason::Done);
        assert_eq!(ex.log.first().map(String::as_str), Some("activate net.whatsapp.WhatsApp"));
        assert!(ex.now >= 700, "pasted before the app was in front");
        assert_eq!(ex.front.as_deref(), Some("net.whatsapp.WhatsApp"));
    }

    #[test]
    fn activate_app_gives_up_after_the_timeout() {
        let mut ex = Fake::new();
        ex.launches.push(("net.whatsapp.WhatsApp", ACTIVATE_TIMEOUT_MS + 5000));
        let mut a = auto(Some(1));
        a.steps.insert(0, Step::ActivateApp { app: "net.whatsapp.WhatsApp".into(), name: Some("WhatsApp".into()) });
        let out = run(&a, &mut ex, leak(), |_| {});
        assert!(matches!(out.reason, Reason::StepFailed(_)), "{:?}", out.reason);
        assert!(!ex.log.iter().any(|l| l.starts_with("paste")));
    }

    #[test]
    fn escape_while_waiting_for_the_app_ends_the_run() {
        let flag = leak();
        let mut ex = Fake::new();
        ex.cancel = Some(flag);
        ex.launches.push(("net.whatsapp.WhatsApp", 5000));
        ex.at.push((300, Event::Esc));
        let mut a = auto(Some(1));
        a.steps.insert(0, Step::ActivateApp { app: "net.whatsapp.WhatsApp".into(), name: None });
        let out = run(&a, &mut ex, flag, |_| {});
        assert_eq!(out.reason, Reason::Esc);
        assert!(ex.now < 1000);
    }

    #[test]
    fn a_guard_on_the_app_the_steps_activate_protects_only_the_steps() {
        let mut ex = Fake::new();
        ex.launches.push(("net.whatsapp.WhatsApp", 100));
        let mut a = auto(Some(2));
        a.steps.insert(0, Step::ActivateApp { app: "net.whatsapp.WhatsApp".into(), name: None });
        a.guard = Some(super::super::AppGuard { bundle_id: "net.whatsapp.WhatsApp".into(), name: None });
        // Between the runs the user goes back to TextEdit — that is fine,
        // the next run brings WhatsApp forward again.
        ex.at.push((900, Event::SwitchApp("com.apple.TextEdit")));
        let out = run(&a, &mut ex, leak(), |_| {});
        assert_eq!(out.reason, Reason::Done, "{:?}", ex.log);
        assert_eq!(ex.log.iter().filter(|l| l.starts_with("activate")).count(), 2);
    }

    #[test]
    fn a_guard_without_activation_still_stops_when_the_app_is_left() {
        let mut ex = Fake::new();
        let mut a = auto(Some(3));
        a.guard = Some(super::super::AppGuard { bundle_id: "com.apple.TextEdit".into(), name: None });
        ex.at.push((1500, Event::SwitchApp("com.apple.Safari")));
        let out = run(&a, &mut ex, leak(), |_| {});
        assert_eq!(out.reason, Reason::AppLeft);
    }
}
