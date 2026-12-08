//! The real Mac behind `runner::Executor`: pointer, clicks, paste, keys.
//! Needs Accessibility (CGEventPost).

use std::ffi::c_void;
use std::time::{Duration, Instant};

use super::runner::Executor;
use super::{Button, Display, Point};
use crate::gestures::bindings::BindingAction;

#[repr(C)]
#[derive(Clone, Copy)]
struct CGPoint {
    x: f64,
    y: f64,
}
#[repr(C)]
#[derive(Clone, Copy)]
struct CGSize {
    width: f64,
    height: f64,
}
#[repr(C)]
#[derive(Clone, Copy)]
struct CGRect {
    origin: CGPoint,
    size: CGSize,
}

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGEventCreate(source: *mut c_void) -> *mut c_void;
    fn CGEventGetLocation(event: *mut c_void) -> CGPoint;
    fn CGEventCreateMouseEvent(source: *mut c_void, mouse_type: u32, pos: CGPoint, button: u32) -> *mut c_void;
    fn CGEventSetIntegerValueField(event: *mut c_void, field: u32, value: i64);
    fn CGEventPost(tap: u32, event: *mut c_void);
    fn CGWarpMouseCursorPosition(p: CGPoint) -> i32;
    fn CGAssociateMouseAndMouseCursorPosition(connected: bool) -> i32;
    fn CGGetActiveDisplayList(max: u32, displays: *mut u32, count: *mut u32) -> i32;
    fn CGDisplayBounds(display: u32) -> CGRect;
}
#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFRelease(cf: *const c_void);
}

const MOUSE_MOVED: u32 = 5;
/// `kCGMouseEventClickState` — 2 makes the second click a double click.
const FIELD_CLICK_STATE: u32 = 1;

/// The pointer position in global top-left points.
pub fn cursor() -> Option<Point> {
    // SAFETY: a fresh event is created and released; null is checked.
    unsafe {
        let e = CGEventCreate(std::ptr::null_mut());
        if e.is_null() {
            return None;
        }
        let p = CGEventGetLocation(e);
        CFRelease(e as *const c_void);
        Some(Point { x: p.x, y: p.y })
    }
}

/// Connected displays with their stable ids (CG display UUID).
pub fn displays() -> Vec<Display> {
    // SAFETY: two calls of the documented list API into a sized buffer.
    unsafe {
        let mut count = 0u32;
        if CGGetActiveDisplayList(0, std::ptr::null_mut(), &mut count) != 0 || count == 0 {
            return Vec::new();
        }
        let mut ids = vec![0u32; count as usize];
        if CGGetActiveDisplayList(count, ids.as_mut_ptr(), &mut count) != 0 {
            return Vec::new();
        }
        ids.truncate(count as usize);
        ids.into_iter()
            .map(|id| {
                let b = CGDisplayBounds(id);
                Display {
                    id: crate::brightness::macos_gamma::uuid_for(id),
                    x: b.origin.x,
                    y: b.origin.y,
                    w: b.size.width,
                    h: b.size.height,
                }
            })
            .collect()
    }
}

/// The id of the display a point lies on.
pub fn display_at(p: Point) -> Option<String> {
    displays().into_iter().find(|d| d.contains(p)).map(|d| d.id)
}

fn warp(p: Point) {
    // SAFETY: plain CG calls with value arguments. The re-association right
    // after the warp is essential: without it the pointer freezes ~0.25 s.
    unsafe {
        CGWarpMouseCursorPosition(CGPoint { x: p.x, y: p.y });
        CGAssociateMouseAndMouseCursorPosition(true);
        // A moved event so apps that track hover see the pointer arrive.
        let e = CGEventCreateMouseEvent(std::ptr::null_mut(), MOUSE_MOVED, CGPoint { x: p.x, y: p.y }, 0);
        if !e.is_null() {
            CGEventPost(0, e);
            CFRelease(e as *const c_void);
        }
    }
}

fn click_at(p: Point, button: Button, clicks: u8) {
    let (down, up, number) = match button {
        Button::Left => (1, 2, 0),
        Button::Right => (3, 4, 1),
        Button::Middle => (25, 26, 2),
    };
    // SAFETY: every created event is released; null results are checked.
    unsafe {
        for n in 1..=i64::from(clicks.max(1)) {
            for ty in [down, up] {
                let e = CGEventCreateMouseEvent(std::ptr::null_mut(), ty, CGPoint { x: p.x, y: p.y }, number);
                if e.is_null() {
                    return;
                }
                CGEventSetIntegerValueField(e, FIELD_CLICK_STATE, n);
                CGEventPost(0, e);
                CFRelease(e as *const c_void);
            }
        }
    }
}

pub struct MacExecutor {
    app: tauri::AppHandle,
    epoch: Instant,
}

impl MacExecutor {
    pub fn new(app: tauri::AppHandle) -> Self {
        MacExecutor { app, epoch: Instant::now() }
    }

    fn on_main<T: Send + 'static>(&self, f: impl FnOnce() -> T + Send + 'static) -> Result<T, String> {
        let (tx, rx) = std::sync::mpsc::channel();
        self.app
            .run_on_main_thread(move || {
                let _ = tx.send(f());
            })
            .map_err(|e| e.to_string())?;
        rx.recv_timeout(Duration::from_secs(10)).map_err(|e| e.to_string())
    }
}

impl Executor for MacExecutor {
    fn now_ms(&self) -> u64 {
        self.epoch.elapsed().as_millis() as u64
    }
    fn sleep(&mut self, ms: u64) {
        std::thread::sleep(Duration::from_millis(ms));
    }
    fn cursor(&self) -> Option<Point> {
        cursor()
    }
    fn displays(&self) -> Vec<Display> {
        displays()
    }
    fn frontmost(&self) -> Option<String> {
        crate::gestures::frontmost_app_id()
    }
    fn move_to(&mut self, p: Point) -> Result<(), String> {
        warp(p);
        Ok(())
    }
    fn click(&mut self, p: Point, button: Button, clicks: u8) -> Result<(), String> {
        click_at(p, button, clicks);
        Ok(())
    }
    /// Paste through the clipboard and put the user's clipboard back. The
    /// watcher is told about both writes, so nothing lands in the history.
    fn paste(&mut self, text: &str) -> Result<(), String> {
        use clipboard_rs::{Clipboard, ClipboardContext};
        use tauri::Manager;
        let saved = ClipboardContext::new().ok().and_then(|c| c.get_text().ok());
        let watcher = self.app.try_state::<crate::clipboard_watcher::WatcherState>().map(|w| w.inner().clone());
        if let Some(w) = &watcher {
            w.mark_self_write(crate::models::ContentType::Text, text);
        }
        let owned = text.to_string();
        self.on_main(move || crate::paste::paste_text(&owned).map_err(|e| e.to_string()))??;
        // Let the target app read the clipboard before it is restored.
        std::thread::sleep(Duration::from_millis(150));
        if let Some(prev) = saved {
            let still_ours = ClipboardContext::new().ok().and_then(|c| c.get_text().ok()).as_deref() == Some(text);
            if still_ours {
                if let Some(w) = &watcher {
                    w.mark_self_write(crate::models::ContentType::Text, &prev);
                }
                if let Ok(c) = ClipboardContext::new() {
                    let _ = c.set_text(prev);
                }
            }
        }
        Ok(())
    }
    fn key(&mut self, keys: &str) -> Result<(), String> {
        crate::gestures::send_chord(keys)
    }
    fn action(&mut self, action: &BindingAction) -> Result<(), String> {
        crate::gestures::run_action_blocking(&self.app, action)
    }
}
