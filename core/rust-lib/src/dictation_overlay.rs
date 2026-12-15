//! The small floating stop button of a hotkey dictation.
//!
//! Shown while a dictation started by the `dictation_toggle` hotkey records:
//! a pill at the bottom centre of the monitor under the pointer with level,
//! time and a stop button. It never takes focus when it appears (the user
//! keeps typing where they were); it is click-through except while the
//! pointer is over it (same gate as the transcription ticker). A fresh window
//! label per show, like the status toast — a hidden-then-reshown webview can
//! stay blank.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use parking_lot::Mutex;
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};

pub const LABEL_PREFIX: &str = "dictation-overlay-";
/// Size of the pill in points.
pub const SIZE_PT: (f64, f64) = (232.0, 52.0);
/// Distance from the bottom of the work area, in points.
pub const BOTTOM_PT: f64 = 72.0;
const GATE_MS: u64 = 50;

static SEQ: AtomicU64 = AtomicU64::new(1);
static CURRENT: Mutex<Option<String>> = Mutex::new(None);
static GATE_RUNNING: AtomicBool = AtomicBool::new(false);

/// Where the pill goes: centred horizontally, `BOTTOM_PT` above the bottom of
/// the work area. `work` is physical pixels; the result is physical
/// `(x, y, w, h)`. Pure.
pub fn overlay_rect(work: (i32, i32, u32, u32), scale: f64) -> (i32, i32, u32, u32) {
    let scale = if scale.is_finite() && scale > 0.0 { scale } else { 1.0 };
    let w = (SIZE_PT.0 * scale).round() as u32;
    let h = (SIZE_PT.1 * scale).round() as u32;
    let x = work.0 + (i64::from(work.2) - i64::from(w)).max(0) as i32 / 2;
    let bottom = (BOTTOM_PT * scale).round() as i64;
    let y = (i64::from(work.1) + i64::from(work.3) - bottom - i64::from(h)).max(i64::from(work.1)) as i32;
    (x, y, w, h)
}

/// Show the pill (no-op when one is up). Safe from any thread.
pub fn show(app: &AppHandle) {
    let app2 = app.clone();
    let _ = app.run_on_main_thread(move || show_on_main(&app2));
}

/// Remove the pill. Safe from any thread.
pub fn close(app: &AppHandle) {
    let app2 = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Some(label) = CURRENT.lock().take() {
            if let Some(w) = app2.get_webview_window(&label) {
                let _ = w.close();
            }
        }
    });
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
    let rect = overlay_rect((wa.position.x, wa.position.y, wa.size.width, wa.size.height), sf);
    let label = format!("{LABEL_PREFIX}{}", SEQ.fetch_add(1, Ordering::SeqCst));
    let built = WebviewWindowBuilder::new(app, &label, WebviewUrl::App("index.html".into()))
        .title("Diktat")
        .inner_size(SIZE_PT.0, SIZE_PT.1)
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

/// Click-through except while the pointer is over the pill.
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pill_sits_bottom_centre_of_the_work_area() {
        // 1440×900 pt work area at scale 2, below a 25-pt menu bar.
        let r = overlay_rect((0, 50, 2880, 1750), 2.0);
        assert_eq!((r.2, r.3), (464, 104));
        assert_eq!(r.0, (2880 - 464) / 2);
        assert_eq!(r.1, 50 + 1750 - 144 - 104);
    }

    #[test]
    fn a_second_monitor_keeps_its_offset() {
        let r = overlay_rect((-1920, -300, 1920, 1080), 1.0);
        assert_eq!(r.0, -1920 + (1920 - 232) / 2);
        assert_eq!(r.1, -300 + 1080 - 72 - 52);
    }

    #[test]
    fn a_tiny_work_area_never_pushes_it_off_the_top_or_left() {
        let r = overlay_rect((10, 20, 100, 60), 1.0);
        assert_eq!((r.0, r.1), (10, 20));
    }

    #[test]
    fn a_broken_scale_falls_back_to_one() {
        assert_eq!(overlay_rect((0, 0, 1000, 800), f64::NAN), overlay_rect((0, 0, 1000, 800), 1.0));
    }
}
