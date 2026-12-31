//! The floating window of a hotkey dictation.
//!
//! One window, four looks ([`Mode`]): a pill with level, time and the words
//! being spoken while the text goes in at the cursor; a card that collects the
//! text when there is no field for it; the same card as an editor afterwards;
//! and a short note about how it ended.
//!
//! It sits at the bottom centre of the monitor under the pointer and never
//! takes the focus — except as an editor, where the user is about to type. It
//! is click-through unless the pointer is over it (same gate as the
//! transcription ticker). A fresh window label per show, like the status
//! toast — a hidden-then-reshown webview can stay blank.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use parking_lot::Mutex;
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};

pub const LABEL_PREFIX: &str = "dictation-overlay-";
/// Tauri event with the [`View`] after every change.
pub const EVENT: &str = "dictation-overlay";
/// Distance from the bottom of the work area, in points.
pub const BOTTOM_PT: f64 = 72.0;
const GATE_MS: u64 = 50;

static SEQ: AtomicU64 = AtomicU64::new(1);
static CURRENT: Mutex<Option<String>> = Mutex::new(None);
/// `x, y, width, height` in physical pixels.
type Area = (i32, i32, u32, u32);

/// Work area and scale of the monitor the window was opened on.
static AREA: Mutex<Option<(Area, f64)>> = Mutex::new(None);
static VIEW: Mutex<View> = Mutex::new(View { mode: Mode::Pill, text: String::new(), note: None, ok: true });
/// Counts view changes, so a note's timer never closes what came after it.
static GEN: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    /// Recording, the text goes in at the cursor.
    Pill,
    /// Recording, the text collects here.
    Card,
    /// Finished: edit, then copy.
    Edit,
    /// How it ended.
    Note,
}

impl Mode {
    /// Window size in points.
    pub fn size(self) -> (f64, f64) {
        match self {
            Mode::Pill => (440.0, 84.0),
            Mode::Card => (520.0, 220.0),
            Mode::Edit => (520.0, 280.0),
            Mode::Note => (440.0, 60.0),
        }
    }
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct View {
    pub mode: Mode,
    /// The editor's text (its draft while the user edits).
    pub text: String,
    /// The note, or a problem to show above the editor.
    pub note: Option<String>,
    pub ok: bool,
}
static GATE_RUNNING: AtomicBool = AtomicBool::new(false);

/// Where the pill goes: centred horizontally, `BOTTOM_PT` above the bottom of
/// the work area. `work` is physical pixels; the result is physical
/// `(x, y, w, h)`. Pure.
pub fn overlay_rect(work: Area, scale: f64, size: (f64, f64)) -> Area {
    let scale = if scale.is_finite() && scale > 0.0 { scale } else { 1.0 };
    let w = (size.0 * scale).round() as u32;
    let h = (size.1 * scale).round() as u32;
    let x = work.0 + (i64::from(work.2) - i64::from(w)).max(0) as i32 / 2;
    let bottom = (BOTTOM_PT * scale).round() as i64;
    let y = (i64::from(work.1) + i64::from(work.3) - bottom - i64::from(h)).max(i64::from(work.1)) as i32;
    (x, y, w, h)
}

fn set_view(app: &AppHandle, view: View) -> u64 {
    let gen = GEN.fetch_add(1, Ordering::SeqCst) + 1;
    *VIEW.lock() = view.clone();
    let _ = app.emit(EVENT, view);
    gen
}

/// Open the pill for a new dictation. Safe from any thread, like all below.
pub fn show(app: &AppHandle) {
    set_view(app, View { mode: Mode::Pill, text: String::new(), note: None, ok: true });
    apply(app);
}

/// The text has no field to go to: collect it here.
pub fn show_card(app: &AppHandle) {
    set_view(app, View { mode: Mode::Card, text: String::new(), note: None, ok: true });
    apply(app);
}

/// Let the user edit and copy `text`.
pub fn edit(app: &AppHandle, text: &str, problem: Option<String>) {
    let ok = problem.is_none();
    set_view(app, View { mode: Mode::Edit, text: text.to_string(), note: problem, ok });
    apply(app);
}

/// Say how it ended, then disappear (problems stay readable longer).
pub fn note(app: &AppHandle, ok: bool, text: String) {
    let hold = std::time::Duration::from_millis(note_ms(ok, &text));
    let gen = set_view(app, View { mode: Mode::Note, text: String::new(), note: Some(text), ok });
    apply(app);
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(hold);
        if GEN.load(Ordering::SeqCst) == gen {
            close(&app);
        }
    });
}

/// How long a note stays. Pure.
fn note_ms(ok: bool, text: &str) -> u64 {
    let reading = 900 + text.chars().count() as u64 * 35;
    if ok { reading.min(5000) } else { (reading * 2).clamp(2500, 8000) }
}

/// The editor is open: copy its draft and close it.
pub fn accept_open_draft(app: &AppHandle) {
    let view = VIEW.lock().clone();
    if view.mode == Mode::Edit && CURRENT.lock().is_some() {
        if !view.text.trim().is_empty() {
            let _ = crate::commands::commit_transformed_text(app.clone(), view.text, None, None);
        }
        dismiss(app);
        // The app underneath gets the keyboard back before anyone asks for it.
        std::thread::sleep(std::time::Duration::from_millis(150));
    }
}

/// Close the editor and hand the keyboard back.
fn dismiss(app: &AppHandle) {
    close(app);
    let app2 = app.clone();
    let _ = app.run_on_main_thread(move || crate::status_toast::release_focus(&app2));
}

fn apply(app: &AppHandle) {
    let app2 = app.clone();
    let _ = app.run_on_main_thread(move || {
        show_on_main(&app2);
        fit_on_main(&app2);
    });
}

/// Remove the window.
pub fn close(app: &AppHandle) {
    GEN.fetch_add(1, Ordering::SeqCst);
    let app2 = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Some(label) = CURRENT.lock().take() {
            if let Some(w) = app2.get_webview_window(&label) {
                let _ = w.close();
            }
        }
    });
}

/// Size and focus for the current mode.
fn fit_on_main(app: &AppHandle) {
    let (Some(label), Some((work, scale))) = (CURRENT.lock().clone(), *AREA.lock()) else { return };
    let Some(w) = app.get_webview_window(&label) else { return };
    let mode = VIEW.lock().mode;
    let rect = overlay_rect(work, scale, mode.size());
    let _ = w.set_size(tauri::PhysicalSize::new(rect.2, rect.3));
    let _ = w.set_position(tauri::PhysicalPosition::new(rect.0, rect.1));
    if mode == Mode::Edit {
        let _ = w.set_ignore_cursor_events(false);
        let _ = w.set_focus();
    }
}

fn show_on_main(app: &AppHandle) {
    if let Some(label) = CURRENT.lock().clone() {
        if app.get_webview_window(&label).is_some() {
            return;
        }
    }
    let Some(anchor) = app.get_webview_window(crate::hotkey::POPUP_LABEL) else { return };
    let Ok(monitors) = anchor.available_monitors() else { return };
    let Some(m) = crate::screenshot_preview::pick_cursor_monitor_globally(&monitors).or_else(|| monitors.into_iter().next())
    else {
        return;
    };
    let wa = m.work_area();
    let sf = m.scale_factor();
    let size = VIEW.lock().mode.size();
    let rect = overlay_rect((wa.position.x, wa.position.y, wa.size.width, wa.size.height), sf, size);
    *AREA.lock() = Some(((wa.position.x, wa.position.y, wa.size.width, wa.size.height), sf));
    let label = format!("{LABEL_PREFIX}{}", SEQ.fetch_add(1, Ordering::SeqCst));
    let built = WebviewWindowBuilder::new(app, &label, WebviewUrl::App("index.html".into()))
        .title("Diktat")
        .inner_size(size.0, size.1)
        .position(f64::from(rect.0) / sf, f64::from(rect.1) / sf)
        .resizable(false)
        .decorations(false)
        .transparent(true)
        .always_on_top(true)
        .skip_taskbar(true)
        .shadow(false)
        .focused(false)
        .accept_first_mouse(true)
        .visible(false)
        .build();
    match built {
        Ok(w) => {
            let _ = w.set_ignore_cursor_events(true);
            let _ = w.set_visible_on_all_workspaces(true);
            let _ = w.set_position(tauri::PhysicalPosition::new(rect.0, rect.1));
            let _ = w.set_size(tauri::PhysicalSize::new(rect.2, rect.3));
            crate::ticker::float_above_everything(&w);
            *CURRENT.lock() = Some(label);
            start_gate(app);
        }
        Err(e) => tracing::warn!("dictation overlay: window build failed: {e:#}"),
    }
}

/// Click-through except while the pointer is over the window.
fn start_gate(app: &AppHandle) {
    if GATE_RUNNING.swap(true, Ordering::SeqCst) {
        return;
    }
    let app = app.clone();
    let spawned = std::thread::Builder::new().name("ir-dictation-gate".into()).spawn(move || {
        let mut last: Option<(String, bool)> = None;
        loop {
            std::thread::sleep(std::time::Duration::from_millis(GATE_MS));
            let Some(label) = CURRENT.lock().clone() else { break };
            let (tx, rx) = std::sync::mpsc::channel();
            let (app2, l2) = (app.clone(), label.clone());
            let _ = app.run_on_main_thread(move || {
                let r = app2.get_webview_window(&l2).and_then(|w| {
                    let p = crate::status_toast::pointer_local(&w)?;
                    let sf = w.scale_factor().ok()?;
                    let s = w.inner_size().ok()?;
                    Some(crate::ticker::inside(p, (f64::from(s.width) / sf, f64::from(s.height) / sf)))
                });
                let _ = tx.send(r);
            });
            let Ok(Some(now)) = rx.recv_timeout(std::time::Duration::from_millis(500)) else { continue };
            // The editor always takes clicks.
            let now = now || VIEW.lock().mode == Mode::Edit;
            if last.as_ref() != Some(&(label.clone(), now)) {
                if let Some(w) = app.get_webview_window(&label) {
                    let _ = w.set_ignore_cursor_events(!now);
                }
                last = Some((label, now));
            }
        }
        GATE_RUNNING.store(false, Ordering::SeqCst);
        if CURRENT.lock().is_some() {
            start_gate(&app);
        }
    });
    if spawned.is_err() {
        GATE_RUNNING.store(false, Ordering::SeqCst);
    }
}

// ── IPC ─────────────────────────────────────────────────────────────────────

#[tauri::command]
pub fn dictation_overlay_view() -> View {
    VIEW.lock().clone()
}

/// The editor's text as the user changes it, so the hotkey can copy it.
#[tauri::command]
pub fn dictation_overlay_draft(text: String) {
    let mut v = VIEW.lock();
    if v.mode == Mode::Edit {
        v.text = text;
    }
}

/// Copy the edited text (clipboard + history) and close.
#[tauri::command]
pub fn dictation_overlay_accept(app: AppHandle, text: String) -> Result<(), String> {
    if !text.trim().is_empty() {
        crate::commands::commit_transformed_text(app.clone(), text, None, None)?;
    }
    dismiss(&app);
    Ok(())
}

/// Throw the dictation away: the running one, or the text in the editor.
#[tauri::command]
pub fn dictation_overlay_discard(app: AppHandle) {
    // A running one closes the window when it has ended.
    if !crate::live_transcribe::cancel() {
        dismiss(&app);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PILL: (f64, f64) = (232.0, 52.0);

    #[test]
    fn a_note_stays_long_enough_to_read_and_problems_longer() {
        let short = note_ms(true, "Eingefügt");
        assert!((900..1500).contains(&short));
        assert!(note_ms(true, &"x".repeat(80)) > 3000);
        assert!(note_ms(false, "Kein Ton") >= 2500);
        assert!(note_ms(false, &"x".repeat(900)) <= 8000);
    }

    #[test]
    fn the_pill_sits_bottom_centre_of_the_work_area() {
        // 1440×900 pt work area at scale 2, below a 25-pt menu bar.
        let r = overlay_rect((0, 50, 2880, 1750), 2.0, PILL);
        assert_eq!((r.2, r.3), (464, 104));
        assert_eq!(r.0, (2880 - 464) / 2);
        assert_eq!(r.1, 50 + 1750 - 144 - 104);
    }

    #[test]
    fn a_second_monitor_keeps_its_offset() {
        let r = overlay_rect((-1920, -300, 1920, 1080), 1.0, PILL);
        assert_eq!(r.0, -1920 + (1920 - 232) / 2);
        assert_eq!(r.1, -300 + 1080 - 72 - 52);
    }

    #[test]
    fn a_tiny_work_area_never_pushes_it_off_the_top_or_left() {
        let r = overlay_rect((10, 20, 100, 60), 1.0, PILL);
        assert_eq!((r.0, r.1), (10, 20));
    }

    #[test]
    fn a_broken_scale_falls_back_to_one() {
        assert_eq!(overlay_rect((0, 0, 1000, 800), f64::NAN, PILL), overlay_rect((0, 0, 1000, 800), 1.0, PILL));
    }
}
