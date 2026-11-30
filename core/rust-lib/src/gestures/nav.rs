//! Back / forward navigation as an action (mouse side buttons, gestures).
//!
//! macOS gives the side buttons of a mouse no meaning: Finder, Safari, Xcode
//! and most AppKit apps ignore mouse buttons 4 and 5. What those apps DO
//! follow is the trackpad's "swipe between pages" gesture, so the action
//! sends that gesture as a synthetic event (the technique of
//! SensibleSideButtons and Mac Mouse Fix). Apps that read the mouse buttons
//! themselves (Chromium browsers, Firefox, Electron apps, JetBrains IDEs) get
//! the buttons instead — a swipe there would do nothing or act twice.
//!
//! Checked on macOS 27.2 (2026-11-30): the swipe event reaches an
//! `NSResponder.swipe(with:)` with `deltaX` +1 for [`SWIPE_BACK`] and −1 for
//! [`SWIPE_FORWARD`], and Finder navigates on it.

#![cfg_attr(not(target_os = "macos"), allow(dead_code))]

/// How one app is told to go back or forward.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavMethod {
    /// The trackpad's navigation swipe.
    Swipe,
    /// Mouse buttons 4 (back) and 5 (forward).
    MouseButton,
}

/// Bundle-id prefixes of apps that handle mouse buttons 4/5 on their own.
const MOUSE_BUTTON_APPS: &[&str] = &[
    "com.google.Chrome",
    "org.chromium.",
    "com.brave.Browser",
    "com.microsoft.edgemac",
    "com.vivaldi.Vivaldi",
    "com.operasoftware.",
    "company.thebrowser.",
    "org.mozilla.",
    "app.zen-browser.",
    "com.microsoft.VSCode",
    "com.vscodium",
    "com.todesktop.",
    "com.jetbrains.",
    "com.google.android.studio",
    "com.sublimetext.",
    "com.tinyspeck.slackmacgap",
    "com.hnc.Discord",
    "com.spotify.client",
    "md.obsidian",
    "com.figma.Desktop",
    "notion.id",
];

/// Which way `bundle_id` (the frontmost app) navigates. Unknown apps get the
/// swipe: that is what AppKit apps understand. Pure.
pub fn nav_method(bundle_id: &str) -> NavMethod {
    if MOUSE_BUTTON_APPS.iter().any(|p| bundle_id.starts_with(p)) {
        NavMethod::MouseButton
    } else {
        NavMethod::Swipe
    }
}

/// `IOHIDSwipeMask`: a swipe to the left goes back.
pub const SWIPE_BACK: i64 = 4;
pub const SWIPE_FORWARD: i64 = 8;

pub fn swipe_mask(forward: bool) -> i64 {
    if forward {
        SWIPE_FORWARD
    } else {
        SWIPE_BACK
    }
}

/// Mouse button numbers as CoreGraphics counts them (0 = left).
pub fn mouse_button(forward: bool) -> u32 {
    if forward {
        4
    } else {
        3
    }
}

/// Marks our own gesture events (`kCGEventSourceUserData`), so the gesture
/// capture's event tap does not take them for a finger on the trackpad.
pub const EVENT_TAG: i64 = 0x4952_4E41;

/// Go back or forward in the frontmost app. Thread-safe (raw event posts).
#[cfg(target_os = "macos")]
pub fn go(forward: bool, bundle_id: &str) {
    match nav_method(bundle_id) {
        NavMethod::Swipe => macos::post_swipe(swipe_mask(forward)),
        NavMethod::MouseButton => macos::post_button(mouse_button(forward)),
    }
}

#[cfg(target_os = "macos")]
mod macos {
    use std::ffi::c_void;

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct CGPoint {
        x: f64,
        y: f64,
    }

    #[link(name = "CoreGraphics", kind = "framework")]
    extern "C" {
        fn CGEventCreate(source: *mut c_void) -> *mut c_void;
        fn CGEventGetLocation(event: *mut c_void) -> CGPoint;
        fn CGEventCreateMouseEvent(source: *mut c_void, mouse_type: u32, pos: CGPoint, button: u32) -> *mut c_void;
        fn CGEventSetIntegerValueField(event: *mut c_void, field: u32, value: i64);
        fn CGEventPost(tap: u32, event: *mut c_void);
    }
    #[link(name = "CoreFoundation", kind = "framework")]
    extern "C" {
        fn CFRelease(cf: *const c_void);
    }

    const HID_TAP: u32 = 0;
    /// Private CGEvent fields of a gesture event.
    const FIELD_EVENT_TYPE: u32 = 55;
    const FIELD_GESTURE_HID_TYPE: u32 = 110;
    const FIELD_GESTURE_SWIPE_MASK: u32 = 115;
    const FIELD_GESTURE_PHASE: u32 = 132;
    const FIELD_USER_DATA: u32 = 42;
    const FIELD_MOUSE_BUTTON: u32 = 3;
    const NS_EVENT_TYPE_GESTURE: i64 = 29;
    const HID_EVENT_NAVIGATION_SWIPE: i64 = 16;
    const PHASE_BEGAN: i64 = 1;
    const PHASE_ENDED: i64 = 4;
    const OTHER_MOUSE_DOWN: u32 = 25;
    const OTHER_MOUSE_UP: u32 = 26;

    /// One navigation swipe: a "began" event carrying the direction, then
    /// "ended".
    pub fn post_swipe(mask: i64) {
        // SAFETY: the event is created, used and released here; a null
        // result (no window server) is checked.
        unsafe {
            let e = CGEventCreate(std::ptr::null_mut());
            if e.is_null() {
                return;
            }
            CGEventSetIntegerValueField(e, FIELD_EVENT_TYPE, NS_EVENT_TYPE_GESTURE);
            CGEventSetIntegerValueField(e, FIELD_GESTURE_HID_TYPE, HID_EVENT_NAVIGATION_SWIPE);
            CGEventSetIntegerValueField(e, FIELD_GESTURE_PHASE, PHASE_BEGAN);
            CGEventSetIntegerValueField(e, FIELD_GESTURE_SWIPE_MASK, mask);
            CGEventSetIntegerValueField(e, FIELD_USER_DATA, super::EVENT_TAG);
            CGEventPost(HID_TAP, e);
            CGEventSetIntegerValueField(e, FIELD_GESTURE_SWIPE_MASK, 0);
            CGEventSetIntegerValueField(e, FIELD_GESTURE_PHASE, PHASE_ENDED);
            CGEventPost(HID_TAP, e);
            CFRelease(e as *const c_void);
        }
    }

    /// A click of mouse button `button` where the pointer is.
    pub fn post_button(button: u32) {
        // SAFETY: as above; every created event is released.
        unsafe {
            let probe = CGEventCreate(std::ptr::null_mut());
            if probe.is_null() {
                return;
            }
            let pos = CGEventGetLocation(probe);
            CFRelease(probe as *const c_void);
            for ty in [OTHER_MOUSE_DOWN, OTHER_MOUSE_UP] {
                let e = CGEventCreateMouseEvent(std::ptr::null_mut(), ty, pos, button);
                if e.is_null() {
                    return;
                }
                CGEventSetIntegerValueField(e, FIELD_MOUSE_BUTTON, i64::from(button));
                CGEventPost(HID_TAP, e);
                CFRelease(e as *const c_void);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn appkit_apps_get_the_swipe() {
        for id in ["com.apple.finder", "com.apple.Safari", "com.apple.dt.Xcode", "com.apple.Preview", ""] {
            assert_eq!(nav_method(id), NavMethod::Swipe, "{id}");
        }
    }

    #[test]
    fn apps_that_read_the_mouse_buttons_get_the_buttons() {
        for id in [
            "com.google.Chrome",
            "com.google.Chrome.canary",
            "org.mozilla.firefox",
            "com.microsoft.VSCode",
            "com.jetbrains.intellij",
            "com.todesktop.230313mzl4w4u92",
        ] {
            assert_eq!(nav_method(id), NavMethod::MouseButton, "{id}");
        }
    }

    #[test]
    fn a_similar_name_is_not_a_match() {
        // Prefix match on the bundle id, never a substring.
        assert_eq!(nav_method("io.example.com.google.Chrome"), NavMethod::Swipe);
    }

    #[test]
    fn back_is_a_swipe_to_the_left_and_button_four() {
        assert_eq!(swipe_mask(false), 4);
        assert_eq!(swipe_mask(true), 8);
        assert_eq!(mouse_button(false), 3);
        assert_eq!(mouse_button(true), 4);
    }
}
