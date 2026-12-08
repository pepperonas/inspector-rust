//! Touchpad gestures (BetterTouchTool-style) → existing volume / mute actions.
//!
//! | Gesture            | Action                          |
//! |--------------------|---------------------------------|
//! | 3-finger swipe up  | volume up   (`adjust_system_volume(+step)`) |
//! | 3-finger swipe down| volume down (`adjust_system_volume(-step)`) |
//! | 3-finger tap       | mute toggle (`toggle_system_mute()`)        |
//! | tip-tap right (2 fingers resting, a 3rd taps to their RIGHT) | next tab (Ctrl+Tab) |
//! | tip-tap left  (2 fingers resting, a 3rd taps to their LEFT)  | previous tab (Ctrl+Shift+Tab) |
//!
//! Design: this module is **platform-independent** and holds the normalized
//! event type, the config, the gesture→action dispatcher, and the pure
//! recognition logic (`classify_swipe`, the per-contact `PalmAwareRecognizer`)
//! that macOS and Windows feed through the guard pipeline. The OS-specific
//! capture lives behind `#[cfg]` submodules (`macos` = MultitouchSupport,
//! `windows` = Raw Input Precision Touchpad, `linux` = libinput), each
//! implementing [`GestureSource`]. Gestures are **opt-in**
//! (off by default) and the daemon runs as a tray-resident background thread —
//! no window, no focus needed — mirroring `auto_expand`/`input_lock`.
//
use crate::db::DbHandle;
use std::sync::atomic::{AtomicU64, Ordering};
use tauri::Manager;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
pub mod bindings;
pub mod extra;
pub mod calibrate;
pub mod guard;
pub mod keys;
pub mod live;
pub mod nav;
pub mod ptp;
pub mod trace;
#[cfg(test)]
mod golden;
#[cfg(target_os = "windows")]
mod windows;

/// The per-contact capture of this platform — the one place that knows which
/// module it is. macOS (MultitouchSupport) and Windows (Precision Touchpad)
/// both run the full pipeline; Linux has libinput recognise gestures itself
/// and hands out no contact data.
#[cfg(any(target_os = "macos", target_os = "windows"))]
mod capture {
    #[cfg(target_os = "macos")]
    use super::macos as imp;
    #[cfg(target_os = "windows")]
    use super::windows as imp;
    use super::trace::{DeviceInfo, KeyDown};

    #[cfg(target_os = "macos")]
    pub(super) const SOURCE: &str = "macos-multitouch";
    #[cfg(target_os = "windows")]
    pub(super) const SOURCE: &str = "windows-ptp";

    pub(super) fn now_ms() -> Option<u64> {
        imp::now_ms()
    }
    pub(super) fn running() -> bool {
        imp::is_running()
    }
    /// Devices for a NEW recording (macOS asks the driver again).
    pub(super) fn fresh_devices() -> Vec<DeviceInfo> {
        #[cfg(target_os = "macos")]
        return imp::device_infos();
        #[cfg(target_os = "windows")]
        return imp::cached_device_infos();
    }
    /// Devices for the live view — the cache, never the driver (30 Hz poll).
    pub(super) fn devices() -> Vec<DeviceInfo> {
        imp::cached_device_infos()
    }
    pub(super) fn note_key(k: KeyDown) {
        imp::note_key(k)
    }
    pub(super) fn typing_state() -> Option<(bool, bool)> {
        imp::typing_state()
    }
    pub(super) fn update_guard(g: super::guard::GuardConfig) -> bool {
        imp::update_guard(g)
    }
}

/// Why recording/calibration aren't offered on this platform.
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
const NO_CONTACTS: &str =
    "Dafür braucht es die einzelnen Kontakte des Touchpads — unter Linux erkennt libinput die Gesten selbst und gibt sie nicht heraus.";

// ── Tuning constants (one place, clearly named) ──────────────────────────────

/// Default finger count the gestures fire on.
pub const DEFAULT_FINGERS: u8 = 3;
/// Default volume step per swipe (matches the `Shift+↑/↓` popup step). Was 6
/// until v0.84.268 — an odd step that never aligned with the 5-% grid people
/// expect from a percent readout; `migrate_volume_step_default` bumps stored
/// un-customised installs.
pub const DEFAULT_VOLUME_STEP: i32 = 5;

/// A tap cluster is FINALISED (emitted) once the pad has had no non-palm contact
/// for this long. It's the coalescing window that turns a light multi-finger tap
/// arriving as sequential single-finger touches into ONE N-finger tap — and the
/// mute's latency, so kept short.
pub const TAP_SETTLE_MS: u64 = 160;
/// All fingers of a multi-finger tap must touch within this overall span; longer
/// is a hold / two separate taps, not one gesture.
pub const TAP_CLUSTER_MAX_MS: u64 = 700;
/// No single finger of a tap may stay down longer than this — a HELD 3-finger
/// chord (fingers resting a while) is not a tap even if the cluster span fits.
/// (A quick tap's fingers are each down well under this, even when staggered.)
pub const TAP_HOLD_MAX_MS: u64 = 350;
/// In a tap cluster each finger may travel at most this far (its own path). More
/// is a drag/scroll — generous (the old centroid recogniser allowed 0.03) to tolerate the small
/// movement of the make/break contact phases + a slightly rolling tap.
pub const TAP_FINGER_MAX_MOVE_NORM: f64 = 0.12;

// Palm rejection (macOS per-contact recogniser). A palm/heel resting on one
// side of the pad must never count toward the 3-finger gestures — without
// this, palm + 2-finger scroll read as a 3-finger swipe (spurious volume) and
// palm + 2-finger tap as mute. Layered like libinput's palm detection:
/// A contact whose driver-reported `size` reaches this is a palm, immediately
/// and stickily (fingertips ~0.5–1.5 on Apple pads; this is the same
/// MultitouchSupport `Finger.size` field + default threshold Karabiner-Elements
/// ships for its palm rejection). Devices reporting 0 sizes degrade gracefully
/// to the rest/movement rules below.
pub const PALM_SIZE: f32 = 2.0;
/// A contact parked (nearly) motionless at least this long is "resting" (palm
/// heel / anchored thumb) and doesn't count as an active gesture finger. Longer
/// than a tap is held (`TAP_HOLD_MAX_MS`), so a slow tap can never rest-out mid-gesture.
pub const PALM_REST_MIN_MS: u64 = 600;
/// "Motionless" = total displacement since touch-down below this (a resting
/// palm wobbles slightly; a scrolling finger travels far past it).
pub const PALM_REST_EPS_NORM: f64 = 0.03;
/// At decision time a swipe finger must itself have moved at least this much —
/// in a real 3-finger swipe every finger travels about the centroid distance
/// (≥ 0.12 of the pad), while a resting palm moves ~0. Half the swipe
/// threshold leaves slack for the outer fingers of a slightly rolling hand.
pub const SWIPE_FINGER_MIN_MOVE_NORM: f64 = 0.06;

/// Directional coherence a multi-finger movement needs to count as a **swipe**
/// (v0.99.0). Coherence = |Σ vᵢ| / Σ |vᵢ| over the moving fingers' travel
/// vectors — `1.0` when all fingers travel the same way, `0` when they cancel.
/// A real 2-/3-finger swipe is near-parallel (≈ 0.9+); a pinch/rotate/spread
/// cancels out (< 0.3). This is the KEY tap-vs-swipe discriminator: it lets the
/// swipe threshold drop to `SWIPE_FINGER_MIN_MOVE_NORM` (so a *weak* 3-finger
/// swipe of ~0.08 is volume, not a mis-fired tap → the accidental-mute bug)
/// while still rejecting divergent movement. A tap where ONE finger drifts has
/// only 1 mover, so it never reaches the ≥2-coherent-movers swipe test and
/// stays a tap.
pub const SWIPE_COHERENCE_MIN: f64 = 0.6;

/// Early swipe emission (v0.110.0): a swipe used to emit only when a finger
/// LIFTED — the whole remainder of the motion after the threshold was pure
/// wait. A swipe whose ≥ 3 movers have each travelled this far (2× the lift
/// bar) with full coherence is unambiguous mid-flight, so it emits while the
/// fingers are still down and the rest of the gesture is consumed. The margin
/// is deliberate: at exactly the lift bar a pinch could still be developing,
/// and 2-finger geometries are excluded entirely (a scroll that later gains a
/// 3rd finger must keep its at-lift decision). Weak swipes (travel between the
/// two bars) keep the old emit-on-lift path unchanged.
pub const EARLY_SWIPE_MIN_MOVE_NORM: f64 = 2.0 * SWIPE_FINGER_MIN_MOVE_NORM;

// Tip-tap (v0.91.6): ONE finger rests on the pad, a SECOND finger taps briefly
// to its left/right → previous/next tab. (This is the one-finger posture the
// user asked to return to; v0.84.266 had switched to a two-finger rest to dodge
// thumb-anchored-cursor false positives — that risk is back with one rest
// finger, mitigated by the settle gate + movement/duration/height guards.)
/// The resting finger must be down at least this long before the tap lands —
/// two fingers landing together are a scroll/swipe, never a tip-tap.
pub const TIPTAP_REST_MIN_MS: u64 = 80;
/// The tapping finger must lift within this window (else it's a two-finger rest).
pub const TIPTAP_TAP_MAX_MS: u64 = 300;
/// …and must be down at least this long. 40 ms also filters MT state flicker
/// (a lightly-resting finger can bounce between touching/hover states frame to
/// frame, which looks like machine-gun micro-taps).
pub const TIPTAP_TAP_MIN_MS: u64 = 40;
/// Max movement (normalized) a resting finger may make during the tap — more is
/// a scroll/swipe, and a drifting rest finger re-arms its settle timer.
/// Measured CUMULATIVELY against an anchor, never frame-to-frame (see
/// [`TtState`]): at 60–125 Hz even a brisk scroll moves each finger well under
/// this per frame.
pub const TIPTAP_MAX_MOVE_NORM: f64 = 0.05;
/// Max movement of the TAPPING finger itself (v0.167.0). A tap is stationary;
/// a finger that travels while the other stays put is a DRAG — the everyday
/// thumb-anchored posture (thumb parked, index dragging to move the cursor or
/// select text), which used to fire a tab switch on every drag because only the
/// resting finger was ever movement-checked. Slightly looser than the rest's
/// bar: a fingertip's centroid rolls a millimetre or two as it flattens on
/// contact, and that roll must not read as travel.
pub const TIPTAP_TAP_MAX_MOVE_NORM: f64 = 0.06;
/// The tap must land at least this far (normalized) beyond the resting finger
/// for the direction decision to be reliable (a tap right on top of the rest
/// finger is ambiguous → rejected). A fingertip's contact patch is ~10–15 mm
/// across; on a ~160 mm-wide pad the old 0.03 was ~5 mm, i.e. the two patches
/// physically OVERLAP and "left or right of it" is below the noise floor —
/// which is what let two fingers resting side by side produce a direction.
/// 0.06 ≈ 1 cm demands a real gap, still far under the ~2 cm between two
/// adjacent fingertips of one hand.
pub const TIPTAP_MIN_SEP_NORM: f64 = 0.06;
/// Refractory period between two tip-tap emits. A physical tap's lift can
/// "bounce" (the contact re-appears for a frame or two) — without this gap one
/// tap could fire several tab switches ("apps jump around wildly"). Bounce is
/// primarily blocked by the deferred lift-confirmation; this gap is
/// belt-and-braces, so it's kept short — 200 ms still allows ~5 deliberate
/// chained taps/s (350 ms swallowed rapid taps and read as "laggy").
pub const TIPTAP_EMIT_GAP_MS: u64 = 200;
/// The tap must land at a roughly similar HEIGHT as the resting finger
/// (|Δy|, 0..1) — two adjacent fingertips of one hand sit in roughly one row.
/// Still generous (0.40 ≈ 4 cm of a MacBook pad's ~10 cm height, so strongly
/// angled hands are fine), but no longer over HALF the pad: at the old 0.55 a
/// thumb parked at the bottom edge and an index finger tapping mid-pad counted
/// as "the same row", which is the thumb-anchored false positive.
pub const TIPTAP_MAX_DY_NORM: f64 = 0.40;
/// …and not implausibly far past the edge sideways (an adjacent fingertip, not
/// a wide reach across the pad).
pub const TIPTAP_MAX_DX_NORM: f64 = 0.40;

// ── Normalized gesture event ─────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GestureKind {
    SwipeUp,
    SwipeDown,
    SwipeLeft,
    SwipeRight,
    Tap,
    /// One finger resting, a second tapped to its LEFT (→ previous tab).
    TipTapLeft,
    /// One finger resting, a second tapped to its RIGHT (→ next tab).
    TipTapRight,
    /// One finger tapped in a corner of the pad (`extra.rs`).
    TapTopLeft,
    TapTopRight,
    TapBottomLeft,
    TapBottomRight,
    /// Two quick taps with the same number of fingers (3–5).
    DoubleTap,
    /// A physical click while 3–5 fingers are on the pad.
    Click,
    /// 2–5 fingers move together / apart, or turn around their centre.
    PinchIn,
    PinchOut,
    RotateLeft,
    RotateRight,
}

impl GestureKind {
    pub fn is_pinch_or_rotate(self) -> bool {
        matches!(self, GestureKind::PinchIn | GestureKind::PinchOut | GestureKind::RotateLeft | GestureKind::RotateRight)
    }

    pub fn is_corner(self) -> bool {
        matches!(self, GestureKind::TapTopLeft | GestureKind::TapTopRight | GestureKind::TapBottomLeft | GestureKind::TapBottomRight)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GestureEvent {
    pub kind: GestureKind,
    pub fingers: u8,
}

// ── Config ───────────────────────────────────────────────────────────────────

const KEY_ENABLED: &str = "gestures.enabled";
const KEY_VOLUME_STEP: &str = "gestures.volume_step";
const KEY_TIPTAP: &str = "gestures.tiptap";
const KEY_TYPING_GUARD: &str = "gestures.typing_guard";
const KEY_VOLUME: &str = "gestures.volume";
const KEY_MUTE: &str = "gestures.mute";
const KEY_GUARD: &str = "gestures.guard";

fn default_false() -> bool {
    false
}

#[derive(Debug, Clone, Copy, serde::Serialize, serde::Deserialize)]
pub struct GestureConfig {
    pub enabled: bool,
    pub fingers: u8,
    pub volume_step: i32,
    /// Tip-tap tab switching: rest TWO fingers, tap a third to their
    /// left/right (v0.84.266). **Opt-in (default off)**. The two-finger rest is
    /// a deliberate posture — unlike the old one-finger version it doesn't
    /// collide with thumb-anchored cursor use — but it stays opt-in so it never
    /// fires for people who don't want it.
    #[serde(default = "default_false")]
    pub tiptap: bool,
    /// Typing guard / disable-while-typing (v0.109.0, default ON): volume and
    /// mute gestures are suppressed for a short window after a real keystroke —
    /// palms brushing the pad WHILE typing were the top misfire source (field
    /// data: 40 of 48 isolated dispatches in one week were volume swipes).
    /// libinput's DWT is the model; tab switching is exempt because it
    /// synthesizes keystrokes itself and is used in rapid bursts.
    #[serde(default = "default_true")]
    pub typing_guard: bool,
    /// Per-gesture switches (v0.109.0, default ON) — the honest escape hatch:
    /// whoever is bitten by ONE gesture can turn exactly that one off.
    #[serde(default = "default_true")]
    pub volume: bool,
    #[serde(default = "default_true")]
    pub mute: bool,
    /// Gesture guard thresholds (all four levels, see `guard.rs`). Defaults
    /// reproduce the historic recogniser; a missing field gets its default.
    #[serde(default)]
    pub guard: guard::GuardConfig,
}

fn default_true() -> bool {
    true
}

impl Default for GestureConfig {
    fn default() -> Self {
        GestureConfig {
            enabled: false, // opt-in
            fingers: DEFAULT_FINGERS,
            volume_step: DEFAULT_VOLUME_STEP,
            tiptap: false, // opt-in (see the field doc — accidental-trigger risk)
            typing_guard: true,
            volume: true,
            mute: true,
            guard: guard::GuardConfig::default(),
        }
    }
}

impl GestureConfig {
    pub fn load(db: &DbHandle) -> GestureConfig {
        let d = GestureConfig::default();
        GestureConfig {
            enabled: crate::settings::get_bool(db, KEY_ENABLED, d.enabled).unwrap_or(d.enabled),
            fingers: d.fingers,
            volume_step: crate::settings::get_or(db, KEY_VOLUME_STEP, &d.volume_step.to_string())
                .ok()
                .and_then(|s| s.parse().ok())
                .filter(|v: &i32| *v > 0 && *v <= 50)
                .unwrap_or(d.volume_step),
            tiptap: crate::settings::get_bool(db, KEY_TIPTAP, d.tiptap).unwrap_or(d.tiptap),
            typing_guard: crate::settings::get_bool(db, KEY_TYPING_GUARD, d.typing_guard)
                .unwrap_or(d.typing_guard),
            volume: crate::settings::get_bool(db, KEY_VOLUME, d.volume).unwrap_or(d.volume),
            mute: crate::settings::get_bool(db, KEY_MUTE, d.mute).unwrap_or(d.mute),
            guard: crate::settings::get(db, KEY_GUARD)
                .ok()
                .flatten()
                .and_then(|j| serde_json::from_str::<guard::GuardConfig>(&j).ok())
                .map(guard::GuardConfig::normalized)
                .unwrap_or_default(),
        }
    }

    pub fn save(&self, db: &DbHandle) -> anyhow::Result<()> {
        crate::settings::set(db, KEY_ENABLED, if self.enabled { "true" } else { "false" })?;
        crate::settings::set(db, KEY_VOLUME_STEP, &self.volume_step.to_string())?;
        crate::settings::set(db, KEY_TIPTAP, if self.tiptap { "true" } else { "false" })?;
        crate::settings::set(db, KEY_TYPING_GUARD, if self.typing_guard { "true" } else { "false" })?;
        crate::settings::set(db, KEY_VOLUME, if self.volume { "true" } else { "false" })?;
        crate::settings::set(db, KEY_MUTE, if self.mute { "true" } else { "false" })?;
        crate::settings::set(db, KEY_GUARD, &serde_json::to_string(&self.guard.normalized())?)?;
        Ok(())
    }
}

// ── Dispatcher: gesture → action ─────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GestureAction {
    VolumeUp,
    VolumeDown,
    MuteToggle,
    NextTab,
    PrevTab,
    /// Back / forward in the frontmost app (`nav`).
    NavBack,
    NavForward,
    /// One of the app's global actions (user binding).
    Hotkey,
    /// A key chord (user binding).
    Shortcut,
    /// Open a URL or path (user binding).
    Open,
    /// Run an approved AI task (user binding).
    Task,
    /// The action library (`actions`): arrange a window, …
    Window,
    System,
    Click,
    App,
    Menu,
    Script,
    Text,
    Sequence,
}

// ── Trace recorder (gesture-guard Phase 1) ──────────────────────────────────
//
// `gestures record` captures the raw touch frames for a while and writes them
// as a trace (see `trace.rs`) — a fixture for the replay tests and the
// evidence for a misfire report. Touch data and key-down TIMES only, never
// which key; files stay in the app data directory.

static RECORDER: parking_lot::Mutex<Option<trace::Recorder>> = parking_lot::Mutex::new(None);

/// The last 3 s of frames for the "that was unintended" hotkey (Phase 5).
/// In memory only, and only while that hotkey is bound ([`set_unintended_armed`]).
static RECENT: parking_lot::Mutex<trace::RecentFrames> = parking_lot::Mutex::new(trace::RecentFrames::new());
static UNINTENDED_ARMED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Bound/unbound "unintended" hotkey → keep/drop the 3-s buffer.
pub(crate) fn set_unintended_armed(on: bool) {
    UNINTENDED_ARMED.store(on, std::sync::atomic::Ordering::Relaxed);
    if !on {
        RECENT.lock().clear();
    }
}

/// Platform hook, called for every frame. Cheap when nothing records (a few
/// uncontended locks). `device` is only evaluated when something keeps it.
#[cfg_attr(not(any(target_os = "macos", target_os = "windows")), allow(dead_code))]
pub(crate) fn record_frame(now_ms: u64, device: impl FnOnce() -> u32, touches: &[trace::Touch]) {
    let armed = UNINTENDED_ARMED.load(std::sync::atomic::Ordering::Relaxed);
    let mut rec = RECORDER.lock();
    let mut cal = CALIBRATION.lock();
    let calibrating = matches!(cal.as_ref(), Some(CalibState::Running { .. }));
    if rec.is_none() && !calibrating && !armed {
        return;
    }
    let device = device();
    // Without the keyboard tap the platform only knows "seconds since the
    // last key-down", so derive that key's time; with the tap every key-down
    // arrives through `note_key_down` and deriving would double them.
    let derived_key = if crate::auto_expand::tap_live() {
        None
    } else {
        let s = seconds_since_last_keydown();
        s.is_finite().then(|| now_ms.saturating_sub((s * 1000.0) as u64))
    };
    if let Some(r) = rec.as_mut() {
        r.push_frame(now_ms, device, touches.to_vec());
        if let Some(k) = derived_key {
            r.note_key(k);
        }
    }
    // A calibration measures touches only — no key times.
    if let Some(CalibState::Running { rec: r, .. }) = cal.as_mut() {
        r.push_frame(now_ms, device, touches.to_vec());
    }
    if armed {
        let mut recent = RECENT.lock();
        recent.push_frame(now_ms, device, touches.to_vec());
        if let Some(k) = derived_key {
            recent.push_key(k, false);
        }
    }
}

/// A key-down from the app's keyboard tap (`auto_expand`): only its time and
/// whether it was a shortcut (Cmd/Ctrl held) — never which key. Feeds the
/// typing level with the complete history and the recorder.
#[cfg_attr(target_os = "linux", allow(dead_code))]
pub(crate) fn note_key_down(shortcut: bool) {
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    {
        let Some(now) = capture::now_ms() else { return };
        capture::note_key(trace::KeyDown { t_ms: now, modifier: shortcut });
        if let Some(rec) = RECORDER.lock().as_mut() {
            rec.push_key(now, shortcut);
        }
        if UNINTENDED_ARMED.load(std::sync::atomic::Ordering::Relaxed) {
            RECENT.lock().push_key(now, shortcut);
        }
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let _ = shortcut;
}

/// State of the recorder for the UI.
#[derive(Debug, Clone, serde::Serialize)]
pub struct RecordStatus {
    pub recording: bool,
    /// Milliseconds left, 0 when idle.
    pub remaining_ms: u64,
    pub frames: usize,
}

/// Folder recordings are written to.
pub fn trace_dir() -> Result<std::path::PathBuf, String> {
    let mut d = dirs::data_dir().ok_or("kein Datenverzeichnis")?;
    d.push("InspectorRust");
    d.push("gesture-traces");
    Ok(d)
}

/// File name for a recording that started at local time `stamp`.
#[cfg_attr(not(any(target_os = "macos", target_os = "windows")), allow(dead_code))]
pub fn trace_file_name(stamp: &str) -> String {
    format!("trace-{stamp}.json")
}

/// Start a recording of `secs` seconds; the file is written when it ends.
/// Fails when the touch capture isn't running (gestures off / no trackpad).
pub fn start_recording(app: &tauri::AppHandle, secs: u64) -> Result<(), String> {
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    {
        use tauri::Emitter;
        if !capture::running() {
            return Err("Touchpad-Gesten sind aus — erst einschalten, dann aufzeichnen.".into());
        }
        let now = capture::now_ms().ok_or("Touch-Erfassung läuft noch nicht")?;
        {
            let mut guard = RECORDER.lock();
            if guard.is_some() {
                return Err("Es läuft bereits eine Aufzeichnung.".into());
            }
            *guard = Some(trace::Recorder::new(capture::SOURCE, capture::fresh_devices(), now, secs));
        }
        let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S").to_string();
        let app = app.clone();
        std::thread::spawn(move || {
            let until = RECORDER.lock().as_ref().map(|r| r.until_ms()).unwrap_or(now);
            loop {
                let t = capture::now_ms().unwrap_or(until);
                if RECORDER.lock().as_ref().is_none_or(|r| r.is_done(t)) {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis((until - t).min(250)));
            }
            let Some(rec) = RECORDER.lock().take() else { return };
            let trace = rec.finish();
            let result = write_trace(&trace_file_name(&stamp), &trace);
            match result {
                Ok(path) => {
                    tracing::info!(
                        "gestures: trace saved ({} frames, {} key-downs) → {}",
                        trace.frames.len(),
                        trace.keys.len(),
                        path.display()
                    );
                    let _ = app.emit("gesture-trace-saved", path.display().to_string());
                }
                Err(e) => tracing::warn!("gestures: writing the trace failed: {e}"),
            }
        });
        Ok(())
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        let _ = (app, secs);
        Err(NO_CONTACTS.into())
    }
}

/// A saved recording.
#[derive(Debug, Clone, serde::Serialize)]
pub struct TraceFile {
    pub name: String,
    pub bytes: u64,
    /// Saved by the "that was unintended" hotkey.
    pub unintended: bool,
}

/// Saved recordings, newest first.
pub fn list_traces() -> Result<Vec<TraceFile>, String> {
    let dir = trace_dir()?;
    let Ok(rd) = std::fs::read_dir(&dir) else { return Ok(Vec::new()) };
    let mut out: Vec<TraceFile> = rd
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            is_trace_name(&name).then(|| TraceFile {
                unintended: name.starts_with(UNINTENDED_PREFIX),
                bytes: e.metadata().map(|m| m.len()).unwrap_or(0),
                name,
            })
        })
        .collect();
    sort_newest_first(&mut out);
    Ok(out)
}

/// Newest first by time stamp, whatever the kind.
pub fn sort_newest_first(traces: &mut [TraceFile]) {
    traces.sort_by(|a, b| trace_stamp(&b.name).cmp(trace_stamp(&a.name)));
}

/// The time stamp of a trace file name (`YYYYmmdd-HHMMSS`), for ordering —
/// sorting by the whole name would put every misfire report first.
pub fn trace_stamp(name: &str) -> &str {
    let rest = name.strip_prefix(UNINTENDED_PREFIX).or_else(|| name.strip_prefix("trace-")).unwrap_or(name);
    rest.strip_suffix(".json").unwrap_or(rest)
}

/// Only our own file names are accepted — the name comes from the UI and must
/// not be able to point outside the trace folder.
pub fn is_trace_name(name: &str) -> bool {
    name.starts_with("trace-")
        && name.ends_with(".json")
        && !name.contains(['/', '\\'])
        && !name.contains("..")
}

/// Replay a saved recording against the current config.
pub fn replay_trace_file(db: &DbHandle, name: &str) -> Result<Vec<trace::ReplayRow>, String> {
    if !is_trace_name(name) {
        return Err("ungültiger Dateiname".into());
    }
    let json = std::fs::read_to_string(trace_dir()?.join(name)).map_err(|e| e.to_string())?;
    let t = trace::Trace::from_json(&json)?;
    let cfg = GestureConfig::load(db);
    Ok(trace::replay_with_bindings(&t, &cfg, bindings::load(db)).iter().map(|o| o.row()).collect())
}

/// Current recorder state.
pub fn record_status() -> RecordStatus {
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    let now = capture::now_ms().unwrap_or(0);
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let now = 0u64;
    match RECORDER.lock().as_ref() {
        Some(r) => RecordStatus {
            recording: true,
            remaining_ms: r.until_ms().saturating_sub(now),
            frames: r.frame_count(),
        },
        None => RecordStatus { recording: false, remaining_ms: 0, frames: 0 },
    }
}

/// Write a trace into the trace folder under `name`.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn write_trace(name: &str, t: &trace::Trace) -> Result<std::path::PathBuf, String> {
    let dir = trace_dir()?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join(name);
    let json = serde_json::to_string_pretty(t).map_err(|e| e.to_string())?;
    std::fs::write(&path, json).map_err(|e| e.to_string())?;
    Ok(path)
}

/// File-name prefix of a misfire report saved by the "unintended" hotkey.
pub const UNINTENDED_PREFIX: &str = "trace-unintended-";

/// Delete one recording (panel). Only our own file names are accepted.
pub fn delete_trace(name: &str) -> Result<(), String> {
    if !is_trace_name(name) {
        return Err("ungültiger Dateiname".into());
    }
    match std::fs::remove_file(trace_dir()?.join(name)) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.to_string()),
    }
}

/// Delete every recording — and nothing else that might sit in the folder.
pub fn delete_all_traces() -> Result<usize, String> {
    let mut n = 0;
    for t in list_traces()? {
        delete_trace(&t.name)?;
        n += 1;
    }
    Ok(n)
}

// ── "That was unintended" (gesture-guard Phase 5) ───────────────────────────

/// One line per gesture the guard let through in the window — the report says
/// what fired, not just what the fingers did.
fn fired_summary(entries: &[live::LogEntry]) -> String {
    let name = |v: serde_json::Value| v.as_str().map(str::to_owned).unwrap_or_default();
    let fired: Vec<String> = entries
        .iter()
        .filter(|e| e.accepted)
        .filter_map(|e| {
            let kind = name(serde_json::to_value(e.kind?).ok()?);
            let action = e.action.and_then(|a| serde_json::to_value(a).ok()).map(name);
            Some(match action {
                Some(a) => format!("{a} ({kind} ×{})", e.fingers.unwrap_or(0)),
                None => format!("{kind} ×{}", e.fingers.unwrap_or(0)),
            })
        })
        .collect();
    if fired.is_empty() {
        "Als ungewollt markiert; in diesem Fenster hat keine Geste ausgelöst.".into()
    } else {
        format!("Als ungewollt markiert. Ausgelöst: {}", fired.join(", "))
    }
}

/// Save the last [`trace::RECENT_WINDOW_MS`] of touch data as a misfire report.
/// Returns the file name.
pub fn mark_unintended() -> Result<String, String> {
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    {
        if !capture::running() {
            return Err("Touchpad-Gesten sind aus.".into());
        }
        if !UNINTENDED_ARMED.load(std::sync::atomic::Ordering::Relaxed) {
            return Err("Der Kurzbefehl ist nicht belegt.".into());
        }
        let now = capture::now_ms().ok_or("Touch-Erfassung läuft noch nicht")?;
        let note = fired_summary(&live::recent(trace::RECENT_WINDOW_MS));
        let t = RECENT
            .lock()
            .snapshot(now, capture::SOURCE, capture::devices(), note)
            .ok_or("In den letzten 3 Sekunden lag nichts auf dem Trackpad.")?;
        let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S").to_string();
        let name = format!("{UNINTENDED_PREFIX}{stamp}.json");
        let path = write_trace(&name, &t)?;
        tracing::info!("gestures: misfire report saved ({} frames) → {}", t.frames.len(), path.display());
        Ok(name)
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    Err(NO_CONTACTS.into())
}

/// The hotkey's handler: save, then say so in a passive toast either way.
pub fn mark_unintended_and_announce(app: &tauri::AppHandle) {
    use tauri::Emitter;
    let result = mark_unintended();
    let toast = match &result {
        Ok(_) => crate::status_toast::StatusToast {
            kind: "gesture".into(),
            on: true,
            title: "Als ungewollt gespeichert".into(),
            subtitle: "Die letzten 3 s — im gestures-Panel".into(),
        },
        Err(e) => crate::status_toast::StatusToast {
            kind: "gesture".into(),
            on: false,
            title: "Nichts gespeichert".into(),
            subtitle: e.clone(),
        },
    };
    if let Ok(name) = &result {
        let _ = app.emit("gesture-trace-saved", name.clone());
    }
    let app2 = app.clone();
    let _ = app.run_on_main_thread(move || crate::status_toast::show_passive(&app2, toast));
}

// ── Calibration (gesture-guard Phase 5) ─────────────────────────────────────

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
enum CalibState {
    Running { started_ms: u64, generation: u64, rec: trace::Recorder },
    Done(Box<calibrate::Proposal>),
    Failed(String),
}

static CALIBRATION: parking_lot::Mutex<Option<CalibState>> = parking_lot::Mutex::new(None);
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
static CALIB_GENERATION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// What the panel shows of a calibration.
#[derive(Debug, Clone, serde::Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum CalibrationStatus {
    Idle,
    Running { phase: calibrate::Phase },
    Done { proposal: Box<calibrate::Proposal> },
    Failed { error: String },
}

pub fn calibration_status() -> CalibrationStatus {
    match CALIBRATION.lock().as_ref() {
        None => CalibrationStatus::Idle,
        Some(CalibState::Running { started_ms, .. }) => {
            #[cfg(any(target_os = "macos", target_os = "windows"))]
            let now = capture::now_ms().unwrap_or(*started_ms);
            #[cfg(not(any(target_os = "macos", target_os = "windows")))]
            let now = *started_ms;
            CalibrationStatus::Running { phase: calibrate::phase_at(now.saturating_sub(*started_ms)) }
        }
        Some(CalibState::Done(p)) => CalibrationStatus::Done { proposal: p.clone() },
        Some(CalibState::Failed(e)) => CalibrationStatus::Failed { error: e.clone() },
    }
}

/// Start the guided calibration (countdown, three steps). The proposal is
/// computed when it ends and waits for [`apply_calibration`] or
/// [`cancel_calibration`]; nothing is written to disk.
pub fn start_calibration(app: &tauri::AppHandle) -> Result<(), String> {
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    {
        if !capture::running() {
            return Err("Touchpad-Gesten sind aus — erst einschalten, dann kalibrieren.".into());
        }
        let now = capture::now_ms().ok_or("Touch-Erfassung läuft noch nicht")?;
        let generation = CALIB_GENERATION.fetch_add(1, Ordering::Relaxed) + 1;
        {
            let mut cal = CALIBRATION.lock();
            if matches!(cal.as_ref(), Some(CalibState::Running { .. })) {
                return Err("Es läuft bereits eine Kalibrierung.".into());
            }
            let secs = calibrate::total_ms() / 1000;
            let rec = trace::Recorder::new("calibration", capture::fresh_devices(), now + calibrate::LEAD_MS, secs);
            *cal = Some(CalibState::Running { started_ms: now, generation, rec });
        }
        let app = app.clone();
        std::thread::spawn(move || {
            let end = now + calibrate::LEAD_MS + calibrate::total_ms();
            loop {
                let t = capture::now_ms().unwrap_or(end);
                if t >= end {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis((end - t).min(200)));
            }
            let mut cal = CALIBRATION.lock();
            // Cancelled, or replaced by a newer run: that one owns the state.
            let ours = matches!(cal.as_ref(), Some(CalibState::Running { generation: g, .. }) if *g == generation);
            if !ours {
                return;
            }
            let Some(CalibState::Running { rec, .. }) = cal.take() else { return };
            let trace = rec.finish();
            let db = app.state::<DbHandle>();
            let current = GestureConfig::load(&db).guard;
            *cal = Some(match calibrate::propose(&trace, &current) {
                Ok(p) => {
                    tracing::info!("gestures: calibration done, {} change(s)", p.changes.len());
                    CalibState::Done(Box::new(p))
                }
                Err(e) => CalibState::Failed(e),
            });
        });
        Ok(())
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        let _ = app;
        Err(NO_CONTACTS.into())
    }
}

/// Stop a running calibration or discard its result.
pub fn cancel_calibration() {
    *CALIBRATION.lock() = None;
}

/// Save the proposal onto the CURRENT thresholds (a slider moved during the
/// calibration keeps its value) and clear the calibration.
pub fn apply_calibration(app: &tauri::AppHandle, db: &DbHandle, state: &GestureState) -> anyhow::Result<GestureConfig> {
    let changes = match CALIBRATION.lock().as_ref() {
        Some(CalibState::Done(p)) => p.changes.clone(),
        _ => anyhow::bail!("Es liegt kein Kalibrierungsergebnis vor."),
    };
    let current = GestureConfig::load(db).guard;
    let cfg = set_guard(app, db, state, calibrate::apply(&current, &changes))?;
    cancel_calibration();
    Ok(cfg)
}

// ── Live view (gesture-guard Phase 4) ───────────────────────────────────────

/// What the `gestures` panel polls (~30 Hz while it is visible).
#[derive(Debug, Clone, serde::Serialize)]
pub struct LiveSnapshot {
    /// The platform delivers raw contacts (macOS) — without them there is no
    /// trackpad view, only the decision log.
    pub contacts_supported: bool,
    /// The capture is running.
    pub running: bool,
    pub now_ms: u64,
    pub frame: Option<live::LiveFrame>,
    /// A touch starting now would be blocked by a recent key-down.
    pub typing_block: bool,
    /// Typing happened; gestures wait for a touch in the centre.
    pub await_center: bool,
    pub devices: Vec<trace::DeviceInfo>,
    /// Newest first, at most [`live::LOG_LEN`].
    pub log: Vec<live::LogEntry>,
    /// A recording in progress (countdown in the panel).
    pub recording: RecordStatus,
    pub calibration: CalibrationStatus,
}

pub fn live_snapshot(state: &GestureState) -> LiveSnapshot {
    let (now_ms, frame, log) = live::poll();
    let running = state.0.lock().is_some();
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    let (contacts_supported, typing, devices) = (
        true,
        if running { capture::typing_state() } else { None },
        if running { capture::devices() } else { Vec::new() },
    );
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let (contacts_supported, typing, devices): (bool, Option<(bool, bool)>, Vec<trace::DeviceInfo>) =
        (false, None, Vec::new());
    let (typing_block, await_center) = typing.unwrap_or((false, false));
    LiveSnapshot {
        contacts_supported,
        running,
        now_ms,
        frame,
        typing_block,
        await_center,
        devices,
        log,
        recording: record_status(),
        calibration: calibration_status(),
    }
}

/// Save new guard thresholds. On macOS they reach the running pipeline in
/// place (the panel's sliders must not tear down the capture per drag);
/// elsewhere — and when nothing runs — the regular `apply` takes over.
pub fn set_guard(app: &tauri::AppHandle, db: &DbHandle, state: &GestureState, g: guard::GuardConfig) -> anyhow::Result<GestureConfig> {
    let mut cfg = GestureConfig::load(db);
    cfg.guard = g.normalized();
    cfg.save(db)?;
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    let applied = capture::update_guard(cfg.guard);
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let applied = false;
    if !applied {
        apply(app, db, state);
    }
    Ok(GestureConfig::load(db))
}

pub fn clear_live_log() {
    live::clear();
}

/// The frontmost app's identifier for app-specific bindings: the bundle id
/// on macOS, the app name elsewhere (best effort).
pub(crate) fn frontmost_app_id() -> Option<String> {
    #[cfg(target_os = "macos")]
    {
        frontmost_bundle_id()
    }
    #[cfg(not(target_os = "macos"))]
    {
        crate::frontmost_app::name()
    }
}

/// Is the default output currently muted? `None` = unknown (no control, no
/// macOS) — the guard then treats the toggle as a MUTE, i.e. still vetoable.
#[cfg(target_os = "macos")]
fn output_muted_now() -> Option<bool> {
    // The whole path, not just the default output (v0.169.1): a mute parked on
    // the real output behind boom Audio made the tap read as a MUTE attempt,
    // which the typing guard then vetoed — the one gesture that could have
    // restored sound was the one being suppressed.
    crate::system_commands::output_muted_anywhere()
}
#[cfg(not(target_os = "macos"))]
fn output_muted_now() -> Option<bool> {
    None
}

/// Pure mapping for the HISTORIC switches (config-gated): the action
/// [`bindings::legacy`] gives `ev`. The live pipeline resolves the user's own
/// binding list instead; this stays as the reference the legacy derivation is
/// pinned against. `None` when gestures are off, the finger count doesn't
/// match, or the gesture is unbound.
#[cfg(test)]
pub fn map_action(ev: &GestureEvent, cfg: &GestureConfig) -> Option<GestureAction> {
    if !cfg.enabled {
        return None;
    }
    // Rules (in `Trigger::score`): tip-taps ignore the count; a tap fires on
    // AT LEAST the configured count (a coalesced cluster can over-count when a
    // finger re-touches); swipes need EXACTLY it (a 2-finger scroll must not
    // change volume).
    bindings::resolve(&bindings::legacy(cfg), ev, None).map(|b| b.action.kind())
}

/// Why a gesture that WOULD dispatch under all-on switches was dropped by
/// THIS config — `None` when it wouldn't dispatch anyway (1-finger taps are
/// constant noise) or when config isn't what dropped it. Powers the
/// dropped-by-config log line at the dispatch chokepoint: exactly this hole
/// cost a field debugging round (2026-09-04 — `gestures.mute` sat `false` in
/// the settings DB for weeks and every recognised 3-finger tap vanished
/// WITHOUT A TRACE between "recognised Tap" and "gesture dispatch"; the
/// typing guard logs its vetoes, the config gate did not).
#[cfg(test)]
pub fn config_drop_reason(ev: &GestureEvent, cfg: &GestureConfig) -> Option<&'static str> {
    if map_action(ev, cfg).is_some() {
        return None; // it dispatched — nothing was dropped
    }
    let all_on = GestureConfig { volume: true, mute: true, tiptap: true, ..*cfg };
    map_action(ev, &all_on)?; // wouldn't dispatch even with every switch on
    Some(match ev.kind {
        GestureKind::Tap => "gestures.mute is off",
        GestureKind::SwipeUp | GestureKind::SwipeDown => "gestures.volume is off",
        GestureKind::TipTapLeft | GestureKind::TipTapRight => "gestures.tiptap is off",
        _ => return None,
    })
}

/// Seconds since the HID system last saw `event_type`. `f64::INFINITY` on
/// error / off macOS, i.e. "as long ago as possible" — every caller treats that
/// as "no recent activity", so a failure can never fabricate a signal.
#[cfg(target_os = "macos")]
fn seconds_since_hid_event(event_type: u32) -> f64 {
    #[link(name = "CoreGraphics", kind = "framework")]
    extern "C" {
        fn CGEventSourceSecondsSinceLastEventType(state: u32, event_type: u32) -> f64;
    }
    // kCGEventSourceStateHIDSystemState = 1
    let s = unsafe { CGEventSourceSecondsSinceLastEventType(1, event_type) };
    if s.is_finite() && s >= 0.0 {
        s
    } else {
        f64::INFINITY
    }
}

/// Milliseconds since the pointer last moved (macOS), `None` when there is no
/// recent movement. The `min` of a plain move and a left-button drag — a
/// one-finger cursor move and a drag are both the trackpad in use. Only
/// consulted by the liveness watchdog when NO external pointing device is
/// present (see `has_external_pointer`), where every pointer move IS the
/// trackpad, so it is a valid "trackpad in use" proof even for a 3-finger
/// gesture that produced no scroll. `f64::INFINITY` → `None`.
#[cfg(target_os = "macos")]
fn ms_since_pointer_move() -> Option<u64> {
    let moved = seconds_since_hid_event(5); // kCGEventMouseMoved
    let dragged = seconds_since_hid_event(6); // kCGEventLeftMouseDragged
    let s = moved.min(dragged);
    s.is_finite().then_some((s * 1000.0) as u64)
}

/// Seconds since the last hardware key-down (macOS). Pure modifier presses are
/// flags-changed events, not key-downs, so they do not reset this clock.
/// `f64::INFINITY` elsewhere / on error = the guard never fires.
#[cfg(target_os = "macos")]
fn seconds_since_last_keydown() -> f64 {
    seconds_since_hid_event(10) // kCGEventKeyDown
}
#[cfg(not(target_os = "macos"))]
fn seconds_since_last_keydown() -> f64 {
    f64::INFINITY
}

/// Perform an action via the existing volume / mute pipeline + show a passive,
/// centred on-screen toast (the gesture's only visible feedback, since macOS
/// shows no HUD for programmatic volume changes). Runs on a worker thread so the
/// capture callback never blocks; the toast is shown on the main thread (window
/// op). Rapid re-triggers reuse the same toast (it updates in place — see
/// `StatusToast.tsx`), they don't re-pop.
/// Run one action outside a gesture (a mouse button, for one) through the
/// same paths a gesture uses.
pub(crate) fn perform_action(app: &tauri::AppHandle, action: &bindings::BindingAction) {
    let binding = bindings::GestureBinding {
        id: String::new(),
        trigger: bindings::Trigger { kind: GestureKind::Tap, fingers: 3 },
        typing_guard: false,
        action: action.clone(),
        app: None,
        app_name: None,
        enabled: true,
    };
    perform(app, &binding, DEFAULT_VOLUME_STEP);
}

/// Run one action and wait for it where that is possible (automations: the
/// next step must come after this one). Library actions, shortcuts and opens
/// run in place; the rest go through `perform_action`.
pub(crate) fn run_action_blocking(app: &tauri::AppHandle, action: &bindings::BindingAction) -> Result<(), String> {
    use bindings::BindingAction as A;
    match action {
        A::Window { .. }
        | A::System { .. }
        | A::Click { .. }
        | A::App { .. }
        | A::Menu { .. }
        | A::Shell { .. }
        | A::Applescript { .. }
        | A::Text { .. }
        | A::Snippet { .. } => run_library_action(app, action),
        A::Shortcut { keys } => send_chord(keys),
        A::Open { target } => open_target(app, target),
        _ => {
            perform_action(app, action);
            Ok(())
        }
    }
}

fn perform(app: &tauri::AppHandle, binding: &bindings::GestureBinding, step: i32) {
    let action = binding.action.kind();
    tracing::debug!("gesture action: {action:?} (step {step})");
    // User-bound targets first; the built-ins below keep their tuned paths.
    match &binding.action {
        bindings::BindingAction::Hotkey { action: key } => {
            // The same entry the global shortcut uses, from the same thread.
            match crate::hotkey::ActionId::from_key(key) {
                Some(id) => {
                    let a = app.clone();
                    let _ = app.run_on_main_thread(move || crate::hotkey::dispatch_action(&a, id));
                }
                None => tracing::warn!("gesture binding: unknown action {key:?}"),
            }
            return;
        }
        bindings::BindingAction::Shortcut { keys } => {
            if let Err(e) = send_chord(keys) {
                tracing::warn!("gesture binding: shortcut {keys:?} failed: {e}");
            }
            return;
        }
        bindings::BindingAction::Open { target } => {
            if let Err(e) = open_target(app, target) {
                tracing::warn!("gesture binding: open {target:?} failed: {e}");
                announce_failure(app, "Öffnen fehlgeschlagen", &e);
            }
            return;
        }
        bindings::BindingAction::Task { id } => {
            let (app, id) = (app.clone(), *id);
            std::thread::spawn(move || {
                let db = app.state::<DbHandle>().inner().clone();
                let result = match crate::ai_tasks::store::get(&db, id) {
                    Ok(Some(task)) => {
                        crate::ai_tasks::scheduler::start_run(Some(app.clone()), db, task, "manual", Vec::new(), false)
                            .map(|_| ())
                    }
                    Ok(None) => Err("Der KI-Task existiert nicht mehr.".to_string()),
                    Err(e) => Err(e.to_string()),
                };
                if let Err(e) = result {
                    tracing::warn!("gesture binding: task {id} not started: {e}");
                    announce_failure(&app, "KI-Task nicht gestartet", &e);
                }
            });
            return;
        }
        bindings::BindingAction::Window { .. }
        | bindings::BindingAction::System { .. }
        | bindings::BindingAction::Click { .. }
        | bindings::BindingAction::App { .. }
        | bindings::BindingAction::Menu { .. }
        | bindings::BindingAction::Shell { .. }
        | bindings::BindingAction::Applescript { .. }
        | bindings::BindingAction::Text { .. }
        | bindings::BindingAction::Snippet { .. } => {
            let (app, action) = (app.clone(), binding.action.clone());
            // Off the capture thread: scripts, menus and pastes take time.
            std::thread::spawn(move || {
                if let Err(e) = run_library_action(&app, &action) {
                    tracing::warn!("action {:?} failed: {e}", action.kind());
                    announce_failure(&app, &crate::i18n::t("act.failed"), &e);
                }
            });
            return;
        }
        bindings::BindingAction::Sequence { steps, pause_ms } => {
            let (app, steps, pause) = (app.clone(), steps.clone(), *pause_ms);
            std::thread::spawn(move || {
                for (i, step) in steps.iter().enumerate() {
                    if i > 0 {
                        std::thread::sleep(std::time::Duration::from_millis(u64::from(pause.max(SEQUENCE_MIN_GAP_MS))));
                    }
                    if matches!(
                        step,
                        bindings::BindingAction::Window { .. }
                            | bindings::BindingAction::System { .. }
                            | bindings::BindingAction::Click { .. }
                            | bindings::BindingAction::App { .. }
                            | bindings::BindingAction::Menu { .. }
                            | bindings::BindingAction::Shell { .. }
                            | bindings::BindingAction::Applescript { .. }
                            | bindings::BindingAction::Text { .. }
                            | bindings::BindingAction::Snippet { .. }
                    ) {
                        // In order: the next step waits for this one.
                        if let Err(e) = run_library_action(&app, step) {
                            tracing::warn!("sequence step {} ({:?}) failed: {e}", i + 1, step.kind());
                            announce_failure(&app, &crate::i18n::t("act.failed"), &e);
                            return;
                        }
                    } else {
                        perform_action(&app, step);
                    }
                }
            });
            return;
        }
        _ => {}
    }
    // Tab switching: send the frontmost app's OWN tab-nav shortcut (data-driven
    // per-app map). No toast — the visibly switching tab is the feedback. Runs
    // INLINE on the capture thread for minimal latency; layout-dependent chars
    // come from the prewarmed cache (see `prewarm_tab_keys`).
    if matches!(action, GestureAction::NextTab | GestureAction::PrevTab) {
        #[cfg(target_os = "macos")]
        dispatch_tab_switch(app, matches!(action, GestureAction::NextTab));
        return;
    }
    // Back / forward: the navigation swipe, or the mouse buttons for apps
    // that read those themselves. Inline, like the tab switch.
    if matches!(action, GestureAction::NavBack | GestureAction::NavForward) {
        let forward = matches!(action, GestureAction::NavForward);
        #[cfg(target_os = "macos")]
        nav::go(forward, &frontmost_bundle_id().unwrap_or_default());
        #[cfg(not(target_os = "macos"))]
        if let Err(e) = send_chord(if forward { "Alt+ArrowRight" } else { "Alt+ArrowLeft" }) {
            tracing::warn!("navigation: {e}");
        }
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        let toast = match action {
            GestureAction::VolumeUp | GestureAction::VolumeDown => {
                let delta = if matches!(action, GestureAction::VolumeUp) { step } else { -step };
                let level = crate::system_commands::nudge_volume(delta);
                #[cfg(target_os = "macos")]
                let has_control = crate::system_commands::ca_volume::has_volume_control();
                #[cfg(not(target_os = "macos"))]
                let has_control = true;
                // ⚠️ Say so when there is nothing to set. Showing a direction
                // arrow for an output WITHOUT a volume control (aggregate /
                // Multi-Output device, HDMI, some DACs) makes a no-op look like
                // it worked — the user is then left guessing for days.
                match crate::system_commands::volume_failure_reason(level, has_control) {
                    Some(reason) => {
                        tracing::warn!("volume gesture: {reason}");
                        crate::status_toast::StatusToast {
                            kind: "volume".into(),
                            on: false,
                            // A non-numeric title draws no bar — the existing
                            // renderer already handles that for the arrow case.
                            title: "—".into(),
                            subtitle: reason.into(),
                        }
                    }
                    None => crate::status_toast::StatusToast {
                        kind: "volume".into(),
                        on: level.map(|l| l > 0).unwrap_or(true),
                        // Title carries the level so the frontend can draw the bar;
                        // falls back to a direction arrow when the OS gives no read-back.
                        title: level
                            .map(|l| format!("{l}%"))
                            .unwrap_or_else(|| if delta > 0 { "+".into() } else { "−".into() }),
                        subtitle: "Volume".into(),
                    },
                }
            }
            GestureAction::MuteToggle => {
                let muted = crate::system_commands::toggle_system_mute().unwrap_or(true);
                crate::status_toast::StatusToast {
                    kind: "mute".into(),
                    on: muted,
                    title: if muted { "Muted".into() } else { "Unmuted".into() },
                    subtitle: "Volume".into(),
                }
            }
            // Handled above (early return) — kept for match exhaustiveness.
            GestureAction::NextTab
            | GestureAction::PrevTab
            | GestureAction::NavBack
            | GestureAction::NavForward
            | GestureAction::Hotkey
            | GestureAction::Shortcut
            | GestureAction::Open
            | GestureAction::Task
            | GestureAction::Window
            | GestureAction::System
            | GestureAction::Click
            | GestureAction::App
            | GestureAction::Menu
            | GestureAction::Script
            | GestureAction::Text
            | GestureAction::Sequence => return,
        };
        let app2 = app.clone();
        let _ = app.run_on_main_thread(move || {
            // If the main popup is open, keep it open: the toast briefly takes key
            // focus, which would otherwise trip the popup's focus-loss auto-hide.
            keep_popup_open_during_toast(&app2);
            crate::status_toast::show_passive(&app2, toast);
        });
    });
}

/// Steps of a sequence never run closer together than this: a keystroke
/// needs the previous one to have arrived.
const SEQUENCE_MIN_GAP_MS: u32 = 40;

/// Run something on the main thread and wait for its result.
fn on_main<T: Send + 'static>(app: &tauri::AppHandle, f: impl FnOnce() -> T + Send + 'static) -> Result<T, String> {
    let (tx, rx) = std::sync::mpsc::channel();
    app.run_on_main_thread(move || {
        let _ = tx.send(f());
    })
    .map_err(|e| e.to_string())?;
    rx.recv_timeout(std::time::Duration::from_secs(10)).map_err(|e| e.to_string())
}

/// Carry out one action of the library (`actions`). Blocking; called from a
/// worker thread.
pub(crate) fn run_library_action(app: &tauri::AppHandle, action: &bindings::BindingAction) -> Result<(), String> {
    use bindings::BindingAction as A;
    let db = app.state::<DbHandle>().inner().clone();
    // Only what was saved or approved on THIS Mac runs.
    if !action.script_hashes().iter().all(|h| crate::actions::is_approved(&db, h)) {
        return Err(crate::i18n::t("act.err.not_approved"));
    }
    #[cfg(target_os = "macos")]
    match action {
        A::Window { layout } => {
            let layout = *layout;
            on_main(app, move || crate::actions::macos::arrange(layout))?
        }
        A::System { what } => {
            let what = *what;
            on_main(app, move || crate::actions::macos::system(what))?
        }
        A::Click { button } => {
            crate::actions::macos::click(*button);
            Ok(())
        }
        A::App { what } => {
            match what {
                crate::actions::AppAction::Hide => on_main(app, || crate::actions::macos::frontmost(false))?,
                crate::actions::AppAction::Quit => on_main(app, || crate::actions::macos::frontmost(true))?,
                crate::actions::AppAction::LastApp => send_chord("Meta+Tab")?,
            }
            Ok(())
        }
        A::Menu { path } => crate::actions::macos::menu(&crate::actions::parse_menu_path(path)?),
        A::Shell { command } => crate::actions::macos::script(command, true),
        A::Applescript { script } => crate::actions::macos::script(script, false),
        A::Text { text } => {
            let text = text.clone();
            on_main(app, move || crate::paste::paste_text(&text).map_err(|e| e.to_string()))?
        }
        A::Snippet { abbreviation } => {
            let found = crate::snippets::list_all_cached(&db)
                .map_err(|e| e.to_string())?
                .iter()
                .find(|s| s.abbreviation.eq_ignore_ascii_case(abbreviation))
                .map(|s| s.id);
            let id = found.ok_or_else(|| crate::i18n::tf("act.err.no_snippet", &[("name", abbreviation)]))?;
            let app2 = app.clone();
            on_main(app, move || {
                let db = app2.state::<DbHandle>().inner().clone();
                let watcher = app2.try_state::<crate::clipboard_watcher::WatcherState>();
                crate::expander::paste_snippet_body(&db, id, watcher.as_deref()).map_err(|e| e.to_string())
            })?
        }
        _ => Ok(()),
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (&db, action);
        Err("this action is only available on macOS".into())
    }
}

/// A user binding failed where the user can't see it (no window of ours is
/// in front): say so on screen instead of only in the log.
fn announce_failure(app: &tauri::AppHandle, title: &str, detail: &str) {
    let toast = crate::status_toast::StatusToast {
        kind: "gesture".into(),
        on: false,
        title: title.into(),
        subtitle: detail.chars().take(80).collect(),
    };
    let app2 = app.clone();
    let _ = app.run_on_main_thread(move || crate::status_toast::show_passive(&app2, toast));
}

/// Open a URL or an absolute path with the system handler.
pub(crate) fn open_target(app: &tauri::AppHandle, target: &str) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    match bindings::classify_open(target)? {
        bindings::OpenTarget::Url(u) => app.opener().open_url(u, None::<&str>).map_err(|e| e.to_string()),
        bindings::OpenTarget::Path(p) => {
            let path = crate::path_arg::expand_user_str(&p, dirs::home_dir().as_deref());
            if !std::path::Path::new(&path).exists() {
                return Err(format!("{path} gibt es nicht"));
            }
            app.opener().open_path(path, None::<&str>).map_err(|e| e.to_string())
        }
    }
}

/// Send a recorded key chord (`Meta+Shift+KeyT`) to the frontmost app.
#[cfg(target_os = "macos")]
pub(crate) fn send_chord(spec: &str) -> Result<(), String> {
    use tab_keys::*;
    let (m, code) = bindings::parse_chord(spec)?;
    let keycode = bindings::mac_keycode(&code).ok_or("unbekannte Taste")?;
    let mut flags = 0;
    if m.ctrl {
        flags |= FLAG_CONTROL;
    }
    if m.shift {
        flags |= FLAG_SHIFT;
    }
    if m.alt {
        flags |= FLAG_ALT;
    }
    if m.meta {
        flags |= FLAG_CMD;
    }
    let (fn_flag, numpad) = bindings::needs_fn_flag(&code);
    if fn_flag {
        flags |= FLAG_FN;
    }
    if numpad {
        flags |= FLAG_NUMPAD;
    }
    tab_keys::post(keycode, flags);
    Ok(())
}

/// Windows/Linux: through enigo (runtime-unverified).
#[cfg(not(target_os = "macos"))]
pub(crate) fn send_chord(spec: &str) -> Result<(), String> {
    use enigo::{Direction, Enigo, Key, Keyboard, Settings};
    let (m, code) = bindings::parse_chord(spec)?;
    let key = enigo_key(&code).ok_or("Taste wird hier nicht unterstützt")?;
    let mut e = Enigo::new(&Settings::default()).map_err(|e| format!("{e:?}"))?;
    let mods: Vec<Key> = [(m.ctrl, Key::Control), (m.shift, Key::Shift), (m.alt, Key::Alt), (m.meta, Key::Meta)]
        .into_iter()
        .filter_map(|(on, k)| on.then_some(k))
        .collect();
    for k in &mods {
        e.key(*k, Direction::Press).map_err(|e| format!("{e:?}"))?;
    }
    let r = e.key(key, Direction::Click).map_err(|e| format!("{e:?}"));
    for k in mods.iter().rev() {
        let _ = e.key(*k, Direction::Release);
    }
    r
}

#[cfg(not(target_os = "macos"))]
fn enigo_key(code: &str) -> Option<enigo::Key> {
    use enigo::Key;
    if let Some(l) = code.strip_prefix("Key").filter(|l| l.len() == 1) {
        return l.chars().next().map(|c| Key::Unicode(c.to_ascii_lowercase()));
    }
    if let Some(d) = code.strip_prefix("Digit").filter(|d| d.len() == 1) {
        return d.chars().next().map(Key::Unicode);
    }
    Some(match code {
        "Enter" | "NumpadEnter" => Key::Return,
        "Tab" => Key::Tab,
        "Space" => Key::Space,
        "Backspace" => Key::Backspace,
        "Escape" => Key::Escape,
        "Delete" => Key::Delete,
        "Home" => Key::Home,
        "End" => Key::End,
        "PageUp" => Key::PageUp,
        "PageDown" => Key::PageDown,
        "ArrowLeft" => Key::LeftArrow,
        "ArrowRight" => Key::RightArrow,
        "ArrowUp" => Key::UpArrow,
        "ArrowDown" => Key::DownArrow,
        "F1" => Key::F1,
        "F2" => Key::F2,
        "F3" => Key::F3,
        "F4" => Key::F4,
        "F5" => Key::F5,
        "F6" => Key::F6,
        "F7" => Key::F7,
        "F8" => Key::F8,
        "F9" => Key::F9,
        "F10" => Key::F10,
        "F11" => Key::F11,
        "F12" => Key::F12,
        _ => return None,
    })
}

/// One synthesizable key chord (from `assets/tab_shortcuts.json` or the user
/// override). `key` is `"tab"` / `"left"` / `"right"` or a single character —
/// characters are resolved for the CURRENT keyboard layout at gesture time
/// (German: `]` = physical „6" + ⌥), named keys use fixed virtual keycodes.
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
pub struct KeyChord {
    pub key: String,
    #[serde(default)]
    pub mods: Vec<String>,
}

/// A per-app entry: bundle-id prefix → the app's own next/prev-tab chords.
#[derive(Debug, Clone, serde::Deserialize)]
pub struct TabAppEntry {
    pub prefix: String,
    pub next: KeyChord,
    pub prev: KeyChord,
}

/// The whole map: bundled defaults (`assets/tab_shortcuts.json`), optionally
/// overlaid by a user file of the same shape at `<data-dir>/tab-shortcuts.json`
/// (its entries are checked FIRST; its `default` replaces the bundled one).
#[derive(Debug, Clone, serde::Deserialize)]
pub struct TabShortcutMap {
    #[serde(default)]
    pub apps: Vec<TabAppEntry>,
    pub default: TabDefault,
}

#[derive(Debug, Clone, serde::Deserialize)]
pub struct TabDefault {
    pub next: KeyChord,
    pub prev: KeyChord,
}

/// The bundled map — a compile-time asset so a bad edit fails the build/tests,
/// not the user. Unlisted apps get the system-standard Ctrl+Tab default.
pub const TAB_SHORTCUTS_JSON: &str = include_str!("../../assets/tab_shortcuts.json");

pub fn parse_tab_map(json: &str) -> Result<TabShortcutMap, serde_json::Error> {
    serde_json::from_str(json)
}

/// Merge `user` over `built_in`: user entries match first, user default wins.
pub fn merge_tab_maps(built_in: TabShortcutMap, user: Option<TabShortcutMap>) -> TabShortcutMap {
    match user {
        None => built_in,
        Some(u) => TabShortcutMap {
            apps: u.apps.into_iter().chain(built_in.apps).collect(),
            default: u.default,
        },
    }
}

/// The chords for `bundle_id` (first prefix match wins, else the default).
pub fn tab_chords_for<'a>(map: &'a TabShortcutMap, bundle_id: &str) -> (&'a KeyChord, &'a KeyChord) {
    for e in &map.apps {
        if bundle_id.starts_with(&e.prefix) {
            return (&e.next, &e.prev);
        }
    }
    (&map.default.next, &map.default.prev)
}

/// The effective map: bundled + user override, loaded once per app run (edit
/// the override file → restart to apply). Never fails — the bundled JSON is
/// validated by a unit test, and a broken user file is logged + ignored.
#[cfg(target_os = "macos")]
fn effective_tab_map() -> &'static TabShortcutMap {
    use std::sync::OnceLock;
    static MAP: OnceLock<TabShortcutMap> = OnceLock::new();
    MAP.get_or_init(|| {
        let built_in = parse_tab_map(TAB_SHORTCUTS_JSON).unwrap_or_else(|e| {
            tracing::error!("gestures: bundled tab_shortcuts.json invalid: {e}");
            TabShortcutMap {
                apps: Vec::new(),
                default: TabDefault {
                    next: KeyChord { key: "tab".into(), mods: vec!["ctrl".into()] },
                    prev: KeyChord { key: "tab".into(), mods: vec!["ctrl".into(), "shift".into()] },
                },
            }
        });
        let user = crate::db::default_db_path()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join("tab-shortcuts.json")))
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|txt| match parse_tab_map(&txt) {
                Ok(m) => {
                    tracing::info!("gestures: user tab-shortcuts.json loaded ({} entries)", m.apps.len());
                    Some(m)
                }
                Err(e) => {
                    tracing::warn!("gestures: user tab-shortcuts.json invalid — ignored: {e}");
                    None
                }
            });
        merge_tab_maps(built_in, user)
    })
}

// ── Tab-switch key synthesis (macOS) ─────────────────────────────────────────
// Latency-critical: a tip-tap should feel instant. Everything is resolved
// inline on the capture thread — the map is a OnceLock, the frontmost bundle a
// snapshot NSWorkspace read, and layout-dependent characters come from a cache
// that `prewarm_tab_keys` fills ON THE MAIN THREAD at gesture-source start (TIS
// is a main-thread API). Only an uncached char (e.g. after a user-override edit)
// takes the one-time main-thread hop; CGEventPost itself is thread-safe.

#[cfg(target_os = "macos")]
mod tab_keys {
    use std::ffi::c_void;
    #[link(name = "CoreGraphics", kind = "framework")]
    extern "C" {
        fn CGEventCreateKeyboardEvent(
            source: *mut c_void,
            keycode: u16,
            keydown: bool,
        ) -> *mut c_void;
        fn CGEventSetFlags(event: *mut c_void, flags: u64);
        fn CGEventPost(tap: u32, event: *mut c_void);
    }
    #[link(name = "CoreFoundation", kind = "framework")]
    extern "C" {
        // Signature matches audio.rs's declaration (clashing_extern_declarations).
        fn CFRelease(cf: *const c_void);
    }
    pub const KEY_TAB: u16 = 48;
    pub const KEY_LEFT: u16 = 123;
    pub const KEY_RIGHT: u16 = 124;
    pub const FLAG_SHIFT: u64 = 0x0002_0000;
    pub const FLAG_CONTROL: u64 = 0x0004_0000;
    pub const FLAG_ALT: u64 = 0x0008_0000;
    pub const FLAG_CMD: u64 = 0x0010_0000;
    pub const FLAG_NUMPAD: u64 = 0x0020_0000; // real arrow keys carry NumericPad…
    pub const FLAG_FN: u64 = 0x0080_0000; // …and Fn — some apps (iTerm2) match exactly
    const HID_TAP: u32 = 0;

    /// Post one keydown+keyup chord. Thread-safe (raw CGEventPost).
    pub fn post(keycode: u16, flags: u64) {
        unsafe {
            for down in [true, false] {
                let ev = CGEventCreateKeyboardEvent(std::ptr::null_mut(), keycode, down);
                if ev.is_null() {
                    return;
                }
                CGEventSetFlags(ev, flags);
                CGEventPost(HID_TAP, ev);
                CFRelease(ev as *const c_void);
            }
        }
    }
}

#[cfg(target_os = "macos")]
fn chord_mod_flags(mods: &[String]) -> u64 {
    use tab_keys::*;
    mods.iter()
        .map(|m| match m.as_str() {
            "cmd" => FLAG_CMD,
            "shift" => FLAG_SHIFT,
            "ctrl" => FLAG_CONTROL,
            "alt" => FLAG_ALT,
            _ => 0,
        })
        .fold(0, |a, b| a | b)
}

/// Layout-resolved character keys, filled on the main thread (TIS). Keyed by
/// char; value = (virtual keycode, the char's own extra modifier flags).
/// The keyboard layout rarely changes mid-session; after a layout switch the
/// cache refreshes on the next prewarm (source restart) — documented trade-off.
#[cfg(target_os = "macos")]
static LAYOUT_KEY_CACHE: parking_lot::Mutex<Vec<(char, (u16, u64))>> =
    parking_lot::Mutex::new(Vec::new());

/// Resolve every single-char key in the effective map ON THE MAIN THREAD and
/// fill [`LAYOUT_KEY_CACHE`], so gestures never pay the TIS cost (or a
/// main-thread hop) at tap time. Called from `apply` right after the source
/// starts. Also forces the map OnceLock (disk read for the user override) so
/// the first gesture is as fast as every other.
#[cfg(target_os = "macos")]
fn prewarm_tab_keys(app: &tauri::AppHandle) {
    let _ = app.run_on_main_thread(|| {
        let map = effective_tab_map();
        let mut chars: Vec<char> = Vec::new();
        for e in &map.apps {
            for c in [&e.next, &e.prev] {
                if !matches!(c.key.as_str(), "tab" | "left" | "right") {
                    if let Some(ch) = c.key.chars().next() {
                        if !chars.contains(&ch) {
                            chars.push(ch);
                        }
                    }
                }
            }
        }
        let mut cache = LAYOUT_KEY_CACHE.lock();
        cache.clear();
        for ch in chars {
            if let Some(resolved) = key_for_char(ch) {
                cache.push((ch, resolved));
            }
        }
        tracing::debug!("gestures: prewarmed {} layout key(s) for tab chords", cache.len());
    });
}

/// Send the right tab-switch shortcut **for the frontmost app**. Runs INLINE on
/// the capture thread (fast path — no main-thread hop): map + bundle lookup are
/// snapshot reads, chars come from the prewarmed cache. Only an uncached char
/// (user-override edited mid-session) falls back to a one-time main-thread
/// resolve. Needs the Accessibility grant gestures already use.
#[cfg(target_os = "macos")]
fn dispatch_tab_switch(app: &tauri::AppHandle, next: bool) {
    use tab_keys::*;
    let map = effective_tab_map();
    let bundle = frontmost_bundle_id().unwrap_or_default();
    let (n, p) = tab_chords_for(map, &bundle);
    let chord = if next { n } else { p };
    let flags = chord_mod_flags(&chord.mods);
    match chord.key.as_str() {
        "tab" => tab_keys::post(KEY_TAB, flags),
        "left" => tab_keys::post(KEY_LEFT, flags | FLAG_NUMPAD | FLAG_FN),
        "right" => tab_keys::post(KEY_RIGHT, flags | FLAG_NUMPAD | FLAG_FN),
        other => {
            let Some(target) = other.chars().next().filter(|_| other.chars().count() == 1) else {
                tracing::warn!("gestures: bad tab chord key {other:?} — falling back to Ctrl+Tab");
                tab_keys::post(KEY_TAB, FLAG_CONTROL | if next { 0 } else { FLAG_SHIFT });
                return;
            };
            // Fast path: prewarmed layout cache → inline post.
            if let Some((code, extra)) =
                LAYOUT_KEY_CACHE.lock().iter().find(|(c, _)| *c == target).map(|(_, r)| *r)
            {
                tab_keys::post(code, flags | extra);
                return;
            }
            // Miss (edited override mid-session): resolve once on the main
            // thread (TIS requirement), cache, post.
            let app = app.clone();
            let _ = app.run_on_main_thread(move || match key_for_char(target) {
                Some((code, extra)) => {
                    LAYOUT_KEY_CACHE.lock().push((target, (code, extra)));
                    tab_keys::post(code, flags | extra);
                }
                None => tab_keys::post(KEY_TAB, FLAG_CONTROL | if next { 0 } else { FLAG_SHIFT }),
            });
        }
    }
}

/// Bundle id of the frontmost app via `NSWorkspace` (no permission needed).
#[cfg(target_os = "macos")]
fn frontmost_bundle_id() -> Option<String> {
    use objc2::msg_send;
    use objc2::runtime::{AnyClass, AnyObject};
    unsafe {
        let ws_cls = AnyClass::get(c"NSWorkspace")?;
        let ws: *mut AnyObject = msg_send![ws_cls, sharedWorkspace];
        if ws.is_null() {
            return None;
        }
        let app: *mut AnyObject = msg_send![ws, frontmostApplication];
        if app.is_null() {
            return None;
        }
        let bid: *mut AnyObject = msg_send![app, bundleIdentifier];
        if bid.is_null() {
            return None;
        }
        let utf8: *const std::os::raw::c_char = msg_send![bid, UTF8String];
        if utf8.is_null() {
            return None;
        }
        Some(std::ffi::CStr::from_ptr(utf8).to_string_lossy().into_owned())
    }
}

/// Find `(virtual keycode, extra CGEvent modifier flags)` that produce `target`
/// under the **current keyboard layout** (TIS + `UCKeyTranslate`, scanning
/// keycodes 0–127 × {∅, ⇧, ⌥, ⇧⌥}). German layout: `]` → `(22 /*"6"*/, ⌥)`.
/// `None` when the layout data is unavailable (IMEs) → caller falls back.
#[cfg(target_os = "macos")]
fn key_for_char(target: char) -> Option<(u16, u64)> {
    use std::ffi::c_void;
    #[link(name = "Carbon", kind = "framework")]
    extern "C" {
        fn TISCopyCurrentKeyboardLayoutInputSource() -> *mut c_void;
        fn TISGetInputSourceProperty(src: *mut c_void, key: *const c_void) -> *mut c_void;
        static kTISPropertyUnicodeKeyLayoutData: *const c_void;
        fn CFDataGetBytePtr(data: *mut c_void) -> *const u8;
        fn LMGetKbdType() -> u8;
        fn UCKeyTranslate(
            layout: *const c_void,
            vkey: u16,
            action: u16,
            modifier_key_state: u32,
            kbd_type: u32,
            options: u32,
            dead_key_state: *mut u32,
            max_len: usize,
            actual_len: *mut usize,
            unicode_string: *mut u16,
        ) -> i32;
    }
    #[link(name = "CoreFoundation", kind = "framework")]
    extern "C" {
        fn CFRelease(cf: *const c_void);
    }
    const FLAG_SHIFT: u64 = 0x0002_0000;
    const FLAG_ALT: u64 = 0x0008_0000;
    // (Carbon modifier-key-state bits >> 8: shift = 2, option = 8.)
    const COMBOS: [(u32, u64); 4] = [
        (0, 0),
        (2, FLAG_SHIFT),
        (8, FLAG_ALT),
        (10, FLAG_SHIFT | FLAG_ALT),
    ];
    unsafe {
        let src = TISCopyCurrentKeyboardLayoutInputSource();
        if src.is_null() {
            return None;
        }
        let data = TISGetInputSourceProperty(src, kTISPropertyUnicodeKeyLayoutData);
        if data.is_null() {
            CFRelease(src as *const c_void);
            return None;
        }
        let layout = CFDataGetBytePtr(data) as *const c_void;
        let kbd_type = LMGetKbdType() as u32;
        let mut found: Option<(u16, u64)> = None;
        'outer: for (mod_state, extra_flags) in COMBOS {
            for vkey in 0u16..128 {
                let mut dead: u32 = 0;
                let mut len: usize = 0;
                let mut chars = [0u16; 4];
                // action 0 = key down; options bit 0 = no dead keys.
                let err = UCKeyTranslate(
                    layout, vkey, 0, mod_state, kbd_type, 1, &mut dead, 4, &mut len, chars.as_mut_ptr(),
                );
                if err == 0 && len == 1 && chars[0] as u32 == target as u32 {
                    found = Some((vkey, extra_flags));
                    break 'outer;
                }
            }
        }
        CFRelease(src as *const c_void);
        found
    }
}

static SUPPRESS_GEN: AtomicU64 = AtomicU64::new(0);

/// When the main popup is open, briefly suppress its focus-loss auto-hide so a
/// volume/mute gesture (whose passive toast momentarily takes key focus) doesn't
/// close it. No-op when the popup isn't open, and it never stomps a suppression
/// another feature (native dialog, pinned detector) already holds.
fn keep_popup_open_during_toast(app: &tauri::AppHandle) {
    let visible = app
        .get_webview_window(crate::hotkey::POPUP_LABEL)
        .and_then(|w| w.is_visible().ok())
        .unwrap_or(false);
    if !visible {
        return;
    }
    let Some(ui) = app.try_state::<crate::ui_state::UiState>() else {
        return;
    };
    // Only manage the flag if we're the one turning it on (false → true).
    if ui.suppress_hide.swap(true, Ordering::SeqCst) {
        return;
    }
    // Clear after the focus bounce settles — gen-guarded so a rapid burst of
    // gestures only clears once, after the last one.
    let generation = SUPPRESS_GEN.fetch_add(1, Ordering::SeqCst) + 1;
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(600));
        if SUPPRESS_GEN.load(Ordering::SeqCst) == generation {
            if let Some(ui) = app.try_state::<crate::ui_state::UiState>() {
                ui.suppress_hide.store(false, Ordering::SeqCst);
            }
        }
    });
}

// ── Source abstraction ───────────────────────────────────────────────────────

// ── "Show the gesture" (bindings editor) ────────────────────────────────────
//
// While the editor waits for the user to demonstrate a gesture, accepted
// gestures are logged but NOT performed — demonstrating "3-finger tap" must
// not mute the speakers. The window closes on its own, so a forgotten editor
// can never leave gestures dead.

/// The longest the editor may hold dispatch off.
pub const CAPTURE_MAX_MS: u64 = 15_000;
static CAPTURE_UNTIL: std::sync::Mutex<Option<std::time::Instant>> = std::sync::Mutex::new(None);

/// Start (`true`) or end (`false`) a capture window.
pub fn set_capture(on: bool) {
    let mut c = CAPTURE_UNTIL.lock().unwrap_or_else(|e| e.into_inner());
    *c = on.then(|| std::time::Instant::now() + std::time::Duration::from_millis(CAPTURE_MAX_MS));
}

fn capturing() -> bool {
    CAPTURE_UNTIL
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .is_some_and(|until| std::time::Instant::now() < until)
}

/// Callback the platform source invokes for every recognised gesture.
pub type GestureSink = Box<dyn Fn(guard::Decision) + Send + Sync + 'static>;

/// The guard for a platform that recognises gestures itself (Linux/libinput):
/// its gestures still pass the typing level, plausibility, cooldown and
/// config. Key times come in through [`ExternalGuard::key`] — the complete
/// history, so the typing level tells a single key from a burst.
#[cfg_attr(not(any(target_os = "linux", test)), allow(dead_code))]
pub(crate) struct ExternalGuard {
    start: std::time::Instant,
    pipe: guard::Pipeline,
    sink: GestureSink,
}

#[cfg_attr(not(any(target_os = "linux", test)), allow(dead_code))]
impl ExternalGuard {
    pub fn new(cfg: GestureConfig, sink: GestureSink) -> Self {
        Self {
            start: std::time::Instant::now(),
            pipe: guard::Pipeline::new(cfg, Vec::new(), true)
                .with_mute(false, Some(output_muted_now))
                .with_live_bindings(Some(frontmost_app_id)),
            sink,
        }
    }
    fn now(&self) -> u64 {
        self.start.elapsed().as_millis() as u64
    }
    /// A recognised gesture.
    pub fn event(&mut self, ev: GestureEvent) {
        let d = self.pipe.external(self.now(), ev);
        (self.sink)(d);
    }
    /// A gesture the platform cancelled because the finger count changed.
    pub fn count_changed(&mut self, ev: GestureEvent) {
        let d = self.pipe.external_count_changed(self.now(), ev);
        (self.sink)(d);
    }
    /// A key-down: its time and whether it was a shortcut, never the key.
    pub fn key(&mut self, shortcut: bool) {
        let t_ms = self.now();
        self.pipe.key(trace::KeyDown { t_ms, modifier: shortcut });
    }
}

/// A platform-specific gesture capture backend (libinput / Raw Input HID / …).
pub trait GestureSource: Send {
    /// Begin capturing; deliver recognised gestures to `sink`. Returns an error
    /// if the backend can't initialise (e.g. no Precision Touchpad / no
    /// `/dev/input` access) so the caller can degrade gracefully.
    fn start(&mut self, cfg: GestureConfig, sink: GestureSink) -> Result<(), String>;
    fn stop(&mut self);
}

/// The OS gesture source for this platform, or `None` where unsupported.
fn platform_source() -> Option<Box<dyn GestureSource>> {
    #[cfg(target_os = "linux")]
    {
        return Some(Box::new(linux::LinuxGestureSource::new()));
    }
    #[cfg(target_os = "macos")]
    {
        return Some(Box::new(macos::MacGestureSource::new()));
    }
    #[cfg(target_os = "windows")]
    {
        return Some(Box::new(windows::WindowsGestureSource::new()));
    }
    #[allow(unreachable_code)]
    None
}

// ── Pure recognition ─────────────────────────────────────────────────────────

/// Classify a swipe from its total displacement. `dy < 0` is **up** (HID/screen
/// convention: y grows downward). Returns `None` below `threshold`. Pure.
pub fn classify_swipe(dx: f64, dy: f64, threshold: f64) -> Option<GestureKind> {
    if dx.abs().max(dy.abs()) < threshold {
        return None;
    }
    if dy.abs() >= dx.abs() {
        Some(if dy < 0.0 { GestureKind::SwipeUp } else { GestureKind::SwipeDown })
    } else {
        Some(if dx < 0.0 { GestureKind::SwipeLeft } else { GestureKind::SwipeRight })
    }
}

// ── Palm-aware per-contact recognition (pure; the macOS path) ────────────────

/// One per-contact sample: the driver's stable contact id, normalized position
/// (y already flipped to screen convention: 0 = top), and whether
/// the guard's level 1/2 excluded it (palm, thumb, edge zone). An excluded
/// contact never counts as a gesture finger and never blocks one — until
/// v0.191 the recogniser decided this itself from `size ≥ PALM_SIZE`; the
/// decision now comes from `guard::Classifier`, whose default is that rule.
#[derive(Debug, Clone, Copy)]
pub struct RawContact {
    pub id: i32,
    pub x: f64,
    pub y: f64,
    pub excluded: bool,
}

/// The recogniser's thresholds. `Default` is exactly the historic constants,
/// so a recogniser built with defaults behaves as it always did; the guard
/// config (`guard::GuardConfig`) can move them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RecParams {
    pub swipe_min_move: f64,
    pub early_min_move: f64,
    pub coherence_min: f64,
    pub tap_cluster_max_ms: u64,
    pub tap_hold_max_ms: u64,
    pub tap_max_move: f64,
}

impl Default for RecParams {
    fn default() -> Self {
        RecParams {
            swipe_min_move: SWIPE_FINGER_MIN_MOVE_NORM,
            early_min_move: EARLY_SWIPE_MIN_MOVE_NORM,
            coherence_min: SWIPE_COHERENCE_MIN,
            tap_cluster_max_ms: TAP_CLUSTER_MAX_MS,
            tap_hold_max_ms: TAP_HOLD_MAX_MS,
            tap_max_move: TAP_FINGER_MAX_MOVE_NORM,
        }
    }
}

/// What the recogniser knew about the swipe it just emitted — the guard's
/// level 4 judges constancy and speed from it.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct SwipeStats {
    /// Most active (non-excluded, non-resting) contacts on the pad at once
    /// during the gesture.
    pub peak_active: usize,
    /// First touch-down of a mover to the emit, ms.
    pub duration_ms: u64,
    pub min_travel: f64,
    pub max_travel: f64,
    pub mean_travel: f64,
}

#[derive(Debug, Clone, Copy)]
struct PTrack {
    id: i32,
    start: (f64, f64),
    t_down: u64,
    last: (f64, f64),
    t_last: u64,
    /// Position of MAXIMUM displacement from `start` seen so far. Swipe
    /// direction/magnitude are read from this (not `last`), so a fast swipe
    /// whose finger lifts at/just-past its peak — with the last tracked frame
    /// possibly stale under sparse frame delivery — is still measured at its
    /// true travel. `travel()` ≥ `disp()` always, so this only ever makes a
    /// swipe MORE reliably detected, never less.
    peak: (f64, f64),
    present: bool,
    /// Sticky exclusion flag (palm/thumb/edge — once excluded, until lift).
    palm: bool,
}

impl PTrack {
    fn disp(&self) -> f64 {
        (self.last.0 - self.start.0).hypot(self.last.1 - self.start.1)
    }
    /// Distance from `start` to the peak-displacement position (the swipe's true
    /// travel, robust to a stale lift frame).
    fn travel(&self) -> f64 {
        (self.peak.0 - self.start.0).hypot(self.peak.1 - self.start.1)
    }
    /// Travel vector (start → peak), for the coherence/direction test.
    fn travel_vec(&self) -> (f64, f64) {
        (self.peak.0 - self.start.0, self.peak.1 - self.start.1)
    }
    /// Parked motionless long enough to be a resting palm heel / anchored thumb.
    fn resting(&self, now: u64) -> bool {
        now.saturating_sub(self.t_down) >= PALM_REST_MIN_MS && self.disp() < PALM_REST_EPS_NORM
    }
    fn active(&self, now: u64) -> bool {
        self.present && !self.palm && !self.resting(now)
    }
}

/// Per-contact recogniser with **palm rejection** — replaces the centroid
/// [`Recognizer`] on macOS, where the private MultitouchSupport feed gives us
/// per-contact ids + sizes. (Windows keeps `Recognizer`: its Raw-Input path only
/// has the centroid, and Precision-Touchpad firmware already rejects palms.)
///
/// Three layered guards, mirroring libinput / Karabiner-Elements:
/// 1. **Size**: a contact with `size ≥ PALM_SIZE` never counts (sticky).
/// 2. **Rest**: a contact parked ≥ `PALM_REST_MIN_MS` with < `PALM_REST_EPS_NORM`
///    total movement is a parked palm/thumb — it neither counts toward the
///    active-finger count nor blocks a gesture from *other* fingers (a real
///    3-finger swipe fires even while the palm stays down).
/// 3. **Per-finger movement / duration at finalise time**: only contacts that
///    moved ≥ `SWIPE_FINGER_MIN_MOVE_NORM` count as swipe fingers; a tap's
///    fingers must have moved < `TAP_FINGER_MAX_MOVE_NORM` and stayed down
///    ≤ `TAP_HOLD_MAX_MS` — so palm + 2-finger scroll yields `fingers == 2`,
///    which `map_action` ignores, and a held chord is not a tap.
///
/// **Tap vs. swipe by COHERENCE, not just magnitude (v0.99.0 — the accidental-
/// mute fix).** A pure magnitude threshold can't cleanly split the two (a weak
/// swipe and a tap-with-drift overlap): the OLD code let a tap's finger drift up
/// to `TAP_FINGER_MAX_MOVE_NORM` (0.12) — the same as the swipe threshold — so a
/// gentle 3-finger swipe of ~0.08–0.11 (just under the bar) fell through to the
/// tap path → an unwanted mute. The real discriminator is **how many fingers
/// travelled, and how coherently**: a genuine tap is essentially stationary (at
/// most ONE finger drifts on lift); a swipe is **≥ 2 fingers travelling
/// coherently** (`|Σvᵢ|/Σ|vᵢ| ≥ SWIPE_COHERENCE_MIN`). So `decide_swipe` fires on
/// ≥ 2 coherent movers each ≥ `SWIPE_FINGER_MIN_MOVE_NORM` (catching the weak
/// swipe as volume) while a divergent pinch/spread cancels out and is rejected;
/// and `finalize_tap` VETOES any ≥ 2-mover gesture (`swipe_geometry` = Some) so
/// it can never mute. Travel is measured to each finger's PEAK (`PTrack.peak`),
/// robust to a stale lift frame. The one-drifting-finger tap (< 2 movers) is
/// preserved exactly.
///
/// **Swipe vs. tap separation (the mute-double-toggle fix).** A SWIPE emits
/// immediately when a real finger LIFTS with ≥2 fingers having moved coherently.
/// A TAP is DEFERRED into an open *cluster* and finalised by [`tick`](Self::tick)
/// once the pad has been quiet for `TAP_SETTLE_MS`. This coalescing is essential:
/// a light multi-finger tap is often reported by the trackpad as SEQUENTIAL
/// single-finger touches (`0→1→0` per finger, ~25 ms apart) rather than a
/// simultaneous `0→3→0` — without the settle window each sub-touch would emit its
/// own tap (the observed unmute-then-remute). Only an actual lift (present →
/// absent) feeds the cluster; a contact merely going *resting* never opens one,
/// and finalising KEEPS still-present contacts so a parked heel's rest-timer
/// isn't reset.
#[derive(Debug, Default)]
pub struct PalmAwareRecognizer {
    tracks: Vec<PTrack>,
    prev_active: usize,
    /// Last frame time (ms) any non-palm contact was present — drives the tap
    /// settle in [`PalmAwareRecognizer::tick`].
    last_contact_ms: u64,
    /// A tap cluster is accumulating: its emit is DEFERRED to `tick`. A light
    /// multi-finger tap can arrive as SEQUENTIAL single-finger touches
    /// (`0→1→0` per finger, ~25 ms apart) rather than a simultaneous `0→3`;
    /// deferring lets the cluster's distinct contacts be counted as ONE
    /// N-finger tap once the pad goes quiet. Swipes are NOT deferred (they emit
    /// immediately, so volume stays responsive).
    cluster_open: bool,
    /// This gesture already emitted an EARLY swipe (v0.110.0) — every later
    /// frame of it (including the final lifts, which would re-qualify in
    /// `decide_swipe`) is consumed. Cleared when the last non-palm contact
    /// leaves the pad.
    swipe_emitted: bool,
    p: RecParams,
    /// Most active contacts at once since the pad was last empty of
    /// non-excluded contacts.
    peak_active: usize,
    last_swipe: Option<SwipeStats>,
}

impl PalmAwareRecognizer {
    /// Default thresholds; live code builds through the guard with its
    /// `RecParams`, the recogniser tests use this.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn new() -> Self {
        PalmAwareRecognizer::with_params(RecParams::default())
    }

    pub fn with_params(p: RecParams) -> Self {
        PalmAwareRecognizer { p, ..Default::default() }
    }

    /// Stats of the swipe the last `feed` returned (`None` after a tap).
    pub fn last_swipe(&self) -> Option<SwipeStats> {
        self.last_swipe
    }

    /// Active (present, non-palm, non-resting) contact count as of the last
    /// `feed` — the platform layer arms its scroll-consume window on this, so a
    /// parked palm + 2-finger scroll no longer swallows the legitimate scroll.
    pub fn active_fingers(&self) -> usize {
        self.prev_active
    }

    /// Feed one frame (every currently-touching contact). A SWIPE is returned
    /// immediately (on all-lift); a TAP is DEFERRED — the cluster stays open and
    /// [`tick`](Self::tick) emits it once the pad settles, coalescing sequential
    /// single-finger touches of a light multi-finger tap into one N-finger tap.
    pub fn feed(&mut self, t_ms: u64, contacts: &[RawContact]) -> Option<GestureEvent> {
        // If a genuinely NEW gesture begins (an unseen contact id) while the
        // previous tap cluster has already settled but the async platform tick
        // hasn't finalised it yet, finalise it FIRST so its lifted tracks don't
        // merge into the fresh gesture. Its tap is returned; the new gesture
        // emits on its own settle/lift. (The 40 ms tick usually wins this race —
        // this is belt-and-braces.)
        let mut carried = None;
        if self.cluster_open
            && t_ms.saturating_sub(self.last_contact_ms) >= TAP_SETTLE_MS
            && !self.tracks.iter().any(|t| t.active(t_ms))
            && contacts
                .iter()
                .any(|c| !self.tracks.iter().any(|t| t.id == c.id && t.present))
        {
            carried = self.finalize_tap(t_ms);
            self.reset_keep_present();
        }

        // Record which non-palm tracks were present before this frame, so we can
        // tell an actual finger LIFT (present → absent) from a mere rest
        // transition (a still-present contact whose 600 ms parking makes it
        // "inactive"). Only a real lift feeds the tap cluster.
        let was_present: Vec<i32> = self
            .tracks
            .iter()
            .filter(|t| t.present && !t.palm)
            .map(|t| t.id)
            .collect();

        // The driver reuses contact ids. A track that was NOT on the pad in
        // the previous frame belongs to a finger that has lifted; a contact
        // arriving under its id is a new touch and must not inherit the old
        // start point, landing time or palm verdict (field case 2026-11-14:
        // one palm-marked leftover made every later finger with that id a
        // palm — 3-finger swipes read as 2 fingers, taps vanished).
        let was_on_pad: Vec<i32> = self.tracks.iter().filter(|t| t.present).map(|t| t.id).collect();
        for t in &mut self.tracks {
            t.present = false;
        }
        for c in contacts {
            let palm = c.excluded;
            if let Some(t) = self.tracks.iter_mut().find(|t| t.id == c.id) {
                if !was_on_pad.contains(&c.id) {
                    t.start = (c.x, c.y);
                    t.t_down = t_ms;
                    t.peak = (c.x, c.y);
                    t.palm = false;
                }
                t.last = (c.x, c.y);
                t.t_last = t_ms;
                t.present = true;
                t.palm |= palm;
                // Track the furthest point from `start` (the swipe's true travel).
                let d_new = (c.x - t.start.0).hypot(c.y - t.start.1);
                if d_new > t.travel() {
                    t.peak = (c.x, c.y);
                }
            } else {
                self.tracks.push(PTrack {
                    id: c.id,
                    start: (c.x, c.y),
                    t_down: t_ms,
                    last: (c.x, c.y),
                    t_last: t_ms,
                    peak: (c.x, c.y),
                    present: true,
                    palm,
                });
            }
        }

        // A non-palm finger LIFTED this frame if it was present last frame and is
        // absent now. (A contact that merely went resting is still `present`, so
        // it is NOT a lift — that was the bug where a parked heel opened a phantom
        // cluster and the tick reset its rest-timer.)
        let lifted = was_present
            .iter()
            .any(|id| !self.tracks.iter().any(|t| t.id == *id && t.present));

        // A lifted palm serves nothing: it is in no tap cluster and no swipe.
        // Left in the list it would wait for its id to be reused.
        self.tracks.retain(|t| t.present || !t.palm);

        // Active (present, non-palm, non-resting) finger count. Any keeps the
        // settle timer from advancing; a parked palm never does. `active_fingers`
        // (scroll-consume arming) reads this. A LIFT also counts as pad activity
        // — the settle window must run from the lift frame, not from the last
        // frame the finger was still touching (with sparse/erratic frame
        // delivery those can be far apart, and the tick would finalise early,
        // breaking the sequential-sub-touch coalescing).
        self.prev_active = self.tracks.iter().filter(|t| t.active(t_ms)).count();
        if !self.tracks.iter().any(|t| t.present && !t.palm) && !self.cluster_open {
            self.peak_active = 0;
        }
        self.peak_active = self.peak_active.max(self.prev_active);
        self.last_swipe = None;
        if self.prev_active > 0 || lifted {
            self.last_contact_ms = t_ms;
        }

        // EARLY swipe (v0.110.0): a decisive ≥ 3-finger coherent motion emits
        // while the fingers are still DOWN — the action fires mid-swipe instead
        // of after the lift. The rest of this gesture is consumed via
        // `swipe_emitted`. Never while a tap cluster is accumulating (a lifted
        // tap finger means this is not a clean in-flight swipe — the at-lift
        // decision below stays the authority there).
        if !lifted && !self.swipe_emitted && !self.cluster_open {
            if let Some(swipe) = self.decide_swipe_at(t_ms, self.p.early_min_move, 3) {
                self.swipe_emitted = true;
                self.last_swipe = Some(self.swipe_stats(t_ms));
                return Some(swipe);
            }
        }

        // SWIPE emits immediately on lift, whenever ≥2 non-palm fingers moved
        // coherently — even while a palm stays resting on the pad.
        // After a swipe that fired mid-flight the gesture ends when no finger
        // is left — also when the last ones were judged palms before lifting
        // (then no `lifted` is seen and the flag would swallow the next
        // gesture).
        if self.swipe_emitted && !self.tracks.iter().any(|t| t.present && !t.palm) {
            self.reset_keep_present();
            self.swipe_emitted = false;
            return carried;
        }
        if lifted {
            if self.swipe_emitted {
                // Already emitted mid-flight — the end-of-gesture lifts (which
                // would re-qualify in `decide_swipe`) are consumed.
                return carried;
            }
            if let Some(swipe) = self.decide_swipe(t_ms) {
                self.last_swipe = Some(self.swipe_stats(t_ms));
                self.reset_keep_present();
                return Some(swipe);
            }
            // Diagnostics (v0.113.1): a THREE-plus-contact gesture that produced
            // no swipe is exactly the shape of a "3-finger swipe stopped
            // working" report — and it is invisible in the log otherwise, since
            // only emitted events are logged. One line per such gesture; 1- and
            // 2-finger use (incl. scrolls and pinches) never reaches it, so this
            // cannot become noise. A genuine 3-finger TAP also lands here, and
            // its numbers (movers 0, travel ~0) say so at a glance.
            let contacts = self.tracks.iter().filter(|t| !t.palm).count();
            if contacts >= 3 {
                let (movers, coherence) = self
                    .swipe_geometry(t_ms)
                    .map(|(_, _, n, c)| (n, c))
                    .unwrap_or((0, 0.0));
                let travel = self
                    .tracks
                    .iter()
                    .filter(|t| !t.palm)
                    .map(|t| t.travel())
                    .fold(0.0f64, f64::max);
                let palms = self.tracks.len() - contacts;
                tracing::info!(
                    "gestures: {contacts}-contact gesture ended without a swipe                      (movers={movers}, coherence={coherence:.2} [need {SWIPE_COHERENCE_MIN}],                      max travel={travel:.3} [need {SWIPE_FINGER_MIN_MOVE_NORM}], palms={palms})"
                );
            }
            // No coherent movement → the lifted finger is a tap sub-segment. Keep
            // the cluster open so `tick` coalesces sequential single touches of a
            // light multi-finger tap into ONE N-finger tap.
            self.cluster_open = true;
        }
        carried
    }

    /// Whether the settle ticker has any work: a tap cluster is open and waiting
    /// to be finalised. The platform ticker PARKS while this is false
    /// (PERFORMANCE-PLAN A2) — before v0.166.0 it woke every 24 ms around the
    /// clock, ~42 wakeups/s with no finger on the pad, the bulk of the app's
    /// idle CPU.
    pub fn needs_tick(&self) -> bool {
        self.cluster_open
    }

    /// Milliseconds since the last contact left the pad — for a deferred tap,
    /// how long the emit trails the lift (the typing guard measures against
    /// the LIFT, not the dispatch).
    pub fn since_last_contact_ms(&self, now: u64) -> u64 {
        now.saturating_sub(self.last_contact_ms)
    }

    /// Emit a deferred TAP once the pad has settled. Call periodically (the
    /// platform layer runs a ~40 ms tick); pure + testable. Returns the coalesced
    /// N-finger tap (N = distinct non-palm contacts in the cluster) exactly once,
    /// then resets — keeping any still-resting contact so its rest-timer survives.
    pub fn tick(&mut self, now: u64) -> Option<GestureEvent> {
        if !self.cluster_open || now.saturating_sub(self.last_contact_ms) < TAP_SETTLE_MS {
            return None;
        }
        // Don't finalise while an active finger is still down (a slow-landing tap
        // participant); wait for the pad to actually quiet.
        if self.tracks.iter().any(|t| t.active(now)) {
            return None;
        }
        let ev = self.finalize_tap(now);
        self.reset_keep_present();
        ev
    }

    /// Reset the cluster after emitting, but KEEP contacts that are still on the
    /// pad (a resting palm/thumb) with their original timing — dropping only the
    /// lifted tap/swipe fingers. Resetting them would restart their rest-timer and
    /// make a parked heel spuriously read as an active finger again.
    fn reset_keep_present(&mut self) {
        self.tracks.retain(|t| t.present);
        self.cluster_open = false;
        self.peak_active = 0;
    }

    /// Geometry of the just-ended movement, over the non-palm, non-resting
    /// fingers that each **travelled** ≥ `SWIPE_FINGER_MIN_MOVE_NORM` (measured
    /// to their peak, not their possibly-stale last frame). Returns the resultant
    /// travel `(rx, ry)`, the number of movers `n`, and the directional coherence
    /// `|Σvᵢ| / Σ|vᵢ|` — or `None` when fewer than two fingers moved. Shared by
    /// the swipe decision and the tap veto so they agree on what "a swipe" is.
    fn swipe_geometry(&self, now: u64) -> Option<(f64, f64, usize, f64)> {
        let (mut rx, mut ry, mut sum_mag, mut n) = (0.0f64, 0.0f64, 0.0f64, 0usize);
        for t in &self.tracks {
            if t.palm || (t.present && t.resting(now)) {
                continue;
            }
            let m = t.travel();
            if m >= self.p.swipe_min_move {
                let (vx, vy) = t.travel_vec();
                rx += vx;
                ry += vy;
                sum_mag += m;
                n += 1;
            }
        }
        if n < 2 {
            return None;
        }
        let rmag = rx.hypot(ry);
        let coherence = if sum_mag > 0.0 { rmag / sum_mag } else { 0.0 };
        Some((rx, ry, n, coherence))
    }

    /// Swipe decision for the just-ended segment: **≥ 2 fingers travelling
    /// coherently** in one direction (`coherence ≥ SWIPE_COHERENCE_MIN`). Because
    /// coherence — not a big magnitude — is what proves swipe intent, the per-
    /// finger floor is just `SWIPE_FINGER_MIN_MOVE_NORM`, so a *weak* 3-finger
    /// swipe (~0.08) is caught as volume instead of mis-firing as a tap (the
    /// accidental-mute fix); a pinch/rotate/spread cancels out (low coherence) and
    /// is rejected → no false volume. One drifting finger during a tap gives only
    /// 1 mover, so it never triggers this. `fingers = n`, so a palm + 2-finger
    /// scroll reads as 2 (→ ignored by `map_action`), never 3.
    fn decide_swipe(&self, now: u64) -> Option<GestureEvent> {
        self.decide_swipe_at(now, self.p.swipe_min_move, 2)
    }

    /// Parameterised swipe decision shared by the at-lift path (`min_move` =
    /// `SWIPE_FINGER_MIN_MOVE_NORM`, ≥ 2 movers) and the early in-flight path
    /// (`EARLY_SWIPE_MIN_MOVE_NORM`, ≥ 3 movers — see the constant's doc).
    fn decide_swipe_at(&self, now: u64, min_move: f64, min_fingers: usize) -> Option<GestureEvent> {
        let (rx, ry, n, coherence) = self.swipe_geometry(now)?;
        if n < min_fingers || coherence < self.p.coherence_min {
            return None;
        }
        let avg = n as f64;
        classify_swipe(rx / avg, ry / avg, min_move)
            .map(|kind| GestureEvent { kind, fingers: n as u8 })
    }

    /// Constancy/speed facts about the movers of the swipe being emitted.
    fn swipe_stats(&self, now: u64) -> SwipeStats {
        let movers: Vec<&PTrack> = self
            .tracks
            .iter()
            .filter(|t| !t.palm && !(t.present && t.resting(now)) && t.travel() >= self.p.swipe_min_move)
            .collect();
        let travels: Vec<f64> = movers.iter().map(|t| t.travel()).collect();
        let first_down = movers.iter().map(|t| t.t_down).min().unwrap_or(now);
        SwipeStats {
            peak_active: self.peak_active.max(movers.len()),
            duration_ms: now.saturating_sub(first_down),
            min_travel: travels.iter().copied().fold(f64::INFINITY, f64::min),
            max_travel: travels.iter().copied().fold(0.0, f64::max),
            mean_travel: if travels.is_empty() { 0.0 } else { travels.iter().sum::<f64>() / travels.len() as f64 },
        }
    }

    /// Finalise the open tap cluster: count the DISTINCT non-palm contacts that
    /// touched during it (they may have landed sequentially), and emit one Tap
    /// with that count — provided the whole cluster was brief and low-movement.
    fn finalize_tap(&self, now: u64) -> Option<GestureEvent> {
        // Veto: a genuine tap has its fingers essentially stationary — at most
        // ONE finger drifts on lift. So if ≥ 2 fingers actually TRAVELLED
        // (`swipe_geometry` = Some), this was NOT a tap and must never mute: a
        // *coherent* one is a (weak) swipe `decide_swipe` normally already fired
        // on lift; an *incoherent* one (a pinch/spread) is nothing. Either way,
        // no mute. The one-drifting-finger tap (< 2 movers → None) is preserved.
        if self.swipe_geometry(now).is_some() {
            return None;
        }
        let mut n = 0usize;
        let mut first_down = u64::MAX;
        let mut last_up = 0u64;
        let mut max_disp = 0.0f64;
        let mut max_finger_dur = 0u64;
        for t in &self.tracks {
            // A size-palm or a STILL-resting parked contact isn't a tap finger.
            if t.palm || (t.present && t.resting(now)) {
                continue;
            }
            n += 1;
            first_down = first_down.min(t.t_down);
            last_up = last_up.max(t.t_last);
            max_disp = max_disp.max(t.disp());
            max_finger_dur = max_finger_dur.max(t.t_last.saturating_sub(t.t_down));
        }
        if n == 0 {
            return None;
        }
        let cluster_dur = last_up.saturating_sub(first_down);
        // A tap: fingers touched within a brief cluster, none stayed down long
        // (rejects a HELD chord), none travelled far. `cluster_dur` tolerates
        // sequential landing/lifting — unlike a strict all-fingers-overlap
        // window, which sequential touches never satisfy.
        (cluster_dur <= self.p.tap_cluster_max_ms
            && max_finger_dur <= self.p.tap_hold_max_ms
            && max_disp <= self.p.tap_max_move)
            .then_some(GestureEvent { kind: GestureKind::Tap, fingers: n as u8 })
    }
}

// ── Tip-tap recognition (pure) ───────────────────────────────────────────────

/// One touch contact, normalized to 0..1 over the pad.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Contact {
    pub x: f64,
    pub y: f64,
}

fn dist(a: Contact, b: Contact) -> f64 {
    (a.x - b.x).hypot(a.y - b.y)
}

#[derive(Debug, Clone, Copy)]
enum TtState {
    Idle,
    /// One finger resting/settling. `since` = when this rest was established
    /// (reset on movement, so a tap right after a scroll can't fire).
    /// `anchor` = the rest's position when the CURRENT stillness window began:
    /// drift is measured cumulatively against it, not frame-to-frame — a
    /// slowly-mousing thumb moves < `TIPTAP_MAX_MOVE_NORM` per frame while
    /// covering half the pad, and the per-frame check read that as "settled
    /// rest", so a palm graze mid-mousing fired a tab switch (v0.109.0 fix).
    Rest1 { rest: Contact, anchor: Contact, since: u64 },
    /// Rest + one tap finger down. `dir` is locked at tap-land time from the
    /// tap's position relative to the rest finger; `started` = when the tap
    /// landed; `rest_since` carries the rest's settle time so chained taps
    /// don't need to re-settle.
    ///
    /// `rest_anchor`/`tap_anchor` are where each finger stood when the attempt
    /// began. BOTH fingers are movement-checked CUMULATIVELY against them for
    /// the whole attempt (v0.167.0) — the same lesson `Rest1`'s anchor already
    /// encoded, which had never been carried past the tap's landing:
    ///
    /// * frame-to-frame, a two-finger scroll moves each finger far under
    ///   `TIPTAP_MAX_MOVE_NORM`, so a brief flick-scroll whose fingers happened
    ///   to land ≥ `TIPTAP_REST_MIN_MS` apart walked through the old per-frame
    ///   guard and emitted a tab switch on lift;
    /// * the tapping finger was never movement-checked at all, so
    ///   thumb-anchored dragging read as a tap.
    TapDown {
        rest: Contact,
        rest_anchor: Contact,
        rest_since: u64,
        tap: Contact,
        tap_anchor: Contact,
        dir: GestureKind,
        started: u64,
    },
    /// The tap finger lifted (the rest finger remains) — emit is DEFERRED one
    /// frame to confirm the lift. If the tap finger re-appears next frame it was
    /// a mid-hold contact flicker (not a real lift) → back to `TapDown`, no emit;
    /// this stops one physical tap from firing twice (double-jump bug). Only a
    /// *confirmed* lift emits. The anchors ride along so a flicker cannot reset
    /// the cumulative movement budget.
    TapReleasing {
        rest: Contact,
        rest_anchor: Contact,
        rest_since: u64,
        tap_anchor: Contact,
        dir: GestureKind,
        started: u64,
        lift_t: u64,
    },
    /// Disqualified (scroll/swipe/too-many fingers) — wait for the finger count
    /// to fall back to a resting posture, then re-settle.
    Poisoned,
}

/// Split two contacts into the resting finger + the tap. The rest is the
/// contact **closest** to the tracked rest position; the tap is the newcomer.
fn split_rest_tap(c: &[Contact], rest: Contact) -> (Contact, Contact) {
    if dist(c[0], rest) <= dist(c[1], rest) {
        (c[0], c[1])
    } else {
        (c[1], c[0])
    }
}

/// Which way a tap points relative to the resting finger, or `None` when it
/// lands on top of it (ambiguous), too far away, or at a wildly different
/// height. Pure — the direction heart of the recogniser.
pub fn tiptap_direction(rest: Contact, tap: Contact) -> Option<GestureKind> {
    if (tap.y - rest.y).abs() > TIPTAP_MAX_DY_NORM {
        return None;
    }
    let dx = tap.x - rest.x; // > 0 = tap is to the right of the rest finger
    if (TIPTAP_MIN_SEP_NORM..=TIPTAP_MAX_DX_NORM).contains(&dx) {
        Some(GestureKind::TipTapRight)
    } else if (TIPTAP_MIN_SEP_NORM..=TIPTAP_MAX_DX_NORM).contains(&(-dx)) {
        Some(GestureKind::TipTapLeft)
    } else {
        None
    }
}

/// **TipTap** recogniser (one-finger-rest, v0.91.6): one finger rests on the
/// pad, a second taps briefly to its left/right → [`GestureKind::TipTapLeft`]/
/// [`TipTapRight`]. Pure + unit-tested; fed per-frame with every contact's
/// position (unordered). Guards: the rest finger must be down ≥
/// `TIPTAP_REST_MIN_MS` first (kills the two-finger scroll/swipe, whose fingers
/// land together), the tap must lift within `TIPTAP_TAP_MAX_MS`, and movement >
/// `TIPTAP_MAX_MOVE_NORM` by the rest finger disqualifies the attempt. Taps
/// chain: the rest finger stays down and a second taps again.
#[derive(Debug, Default)]
pub struct TipTapRecognizer {
    state: Option<TtState>,
    /// Timestamp of the last emit (refractory guard against contact bounce).
    last_emit: Option<u64>,
}

impl TipTapRecognizer {
    pub fn new() -> Self {
        TipTapRecognizer::default()
    }

    pub fn feed(&mut self, t_ms: u64, contacts: &[Contact]) -> Option<GestureKind> {
        let state = self.state.take().unwrap_or(TtState::Idle);
        let was_poisoned = matches!(state, TtState::Poisoned);
        let (next, emit, reject) = Self::step(state, t_ms, contacts);
        self.state = Some(next);
        // Diagnosability (the house rule that a silently dropped gesture costs
        // weeks): name every rejected attempt once — on the EDGE into the
        // disqualified state, so a scroll doesn't log per frame. Positions are
        // not logged; only the reason and the contact count.
        if let Some(why) = reject {
            if !was_poisoned {
                tracing::debug!(
                    "tip-tap rejected: {why} (t_ms={t_ms}, contacts={})",
                    contacts.len()
                );
            }
        }
        // Refractory: a tap's lift can bounce (contact re-appears for a frame),
        // which would re-run the whole tap cycle — cap the emit rate instead of
        // trusting every cycle.
        if emit.is_some() {
            if let Some(last) = self.last_emit {
                if t_ms.saturating_sub(last) < TIPTAP_EMIT_GAP_MS {
                    return None;
                }
            }
            self.last_emit = Some(t_ms);
        }
        emit
    }

    /// Duration-valid tap → its locked direction.
    fn tap_emit(dir: GestureKind, started: u64, lift_t: u64) -> Option<GestureKind> {
        let dur = lift_t.saturating_sub(started);
        (TIPTAP_TAP_MIN_MS..=TIPTAP_TAP_MAX_MS).contains(&dur).then_some(dir)
    }

    /// One frame of the state machine. Returns the next state, an emit, and —
    /// when the attempt was disqualified — why (for the debug log).
    fn step(
        state: TtState,
        t_ms: u64,
        c: &[Contact],
    ) -> (TtState, Option<GestureKind>, Option<&'static str>) {
        type Step = (TtState, Option<GestureKind>, Option<&'static str>);
        fn poison(why: &'static str) -> Step {
            (TtState::Poisoned, None, Some(why))
        }
        /// Both fingers must hold their ground for the whole attempt: the rest
        /// finger because a travelling "rest" is a scroll, the tap finger
        /// because a travelling "tap" is a drag. `None` = still a tip-tap.
        fn still_a_tap(
            r: Contact,
            rest_anchor: Contact,
            t: Contact,
            tap_anchor: Contact,
            started: u64,
            t_ms: u64,
        ) -> Option<&'static str> {
            if dist(r, rest_anchor) > TIPTAP_MAX_MOVE_NORM {
                return Some("the resting finger travelled (scroll/swipe)");
            }
            if dist(t, tap_anchor) > TIPTAP_TAP_MAX_MOVE_NORM {
                return Some("the tapping finger dragged");
            }
            if t_ms.saturating_sub(started) > TIPTAP_TAP_MAX_MS {
                return Some("the tap overstayed (two-finger rest)");
            }
            None
        }
        match state {
            // Idle / Poisoned funnel finger-count changes toward a fresh rest.
            TtState::Idle | TtState::Poisoned => match c.len() {
                0 => (TtState::Idle, None, None),
                1 => (TtState::Rest1 { rest: c[0], anchor: c[0], since: t_ms }, None, None),
                _ => poison("two or more fingers landed together (scroll/swipe)"),
            },
            TtState::Rest1 { rest, anchor, since } => match c.len() {
                0 => (TtState::Idle, None, None),
                1 => {
                    // Track the rest finger; CUMULATIVE movement since the
                    // stillness window began (scroll, slow mousing) re-arms the
                    // settle timer so a tap right after motion can't fire. A
                    // frame-to-frame check is blind to slow steady motion.
                    let drifted = dist(c[0], anchor) > TIPTAP_MAX_MOVE_NORM;
                    (
                        TtState::Rest1 {
                            rest: c[0],
                            anchor: if drifted { c[0] } else { anchor },
                            since: if drifted { t_ms } else { since },
                        },
                        None,
                        None,
                    )
                }
                2 => {
                    if t_ms.saturating_sub(since) < TIPTAP_REST_MIN_MS {
                        // The second finger landed before the rest settled → a
                        // two-finger scroll/swipe, not a tip-tap.
                        return poison("the tap landed before the rest settled");
                    }
                    let (r, tap) = split_rest_tap(c, rest);
                    match tiptap_direction(r, tap) {
                        Some(dir) => (
                            TtState::TapDown {
                                rest: r,
                                rest_anchor: r,
                                rest_since: since,
                                tap,
                                tap_anchor: tap,
                                dir,
                                started: t_ms,
                            },
                            None,
                            None,
                        ),
                        // Ambiguous / implausible tap position → not a tip-tap.
                        None => poison("the tap sat on top of the rest, too far, or off-row"),
                    }
                }
                _ => poison("three or more fingers"),
            },
            TtState::TapDown {
                rest,
                rest_anchor,
                rest_since,
                tap,
                tap_anchor,
                dir,
                started,
            } => match c.len() {
                // Rest AND tap vanished in the SAME frame. The whole point of
                // the posture is that the rest finger stays put — BetterTouchTool
                // calls it the "fixed" finger — so two fingers going up together
                // is a plain two-finger tap (on macOS the secondary click), and
                // after the fact the two are not distinguishable. Never emit.
                0 => (
                    TtState::Idle,
                    None,
                    Some("rest and tap lifted in the same frame (two-finger tap)"),
                ),
                1 => {
                    // One finger lifted. Did the TAP lift (the remaining matches
                    // the rest) or did the rest lift (the tap is still here)?
                    if dist(c[0], rest) <= dist(c[0], tap) {
                        if dist(c[0], rest_anchor) > TIPTAP_MAX_MOVE_NORM {
                            return poison("the resting finger travelled (scroll/swipe)");
                        }
                        // Rest remains → tap lifted → DEFER one frame to confirm.
                        (
                            TtState::TapReleasing {
                                rest: c[0],
                                rest_anchor,
                                rest_since,
                                tap_anchor,
                                dir,
                                started,
                                lift_t: t_ms,
                            },
                            None,
                            None,
                        )
                    } else {
                        // The rest finger lifted, tap still down → ambiguous.
                        poison("the resting finger lifted instead of the tap")
                    }
                }
                2 => {
                    // Still holding. Either finger travelling, or overstaying the
                    // tap window, means scroll/drag/hold — not a tap.
                    let (r, t) = split_rest_tap(c, rest);
                    if let Some(why) = still_a_tap(r, rest_anchor, t, tap_anchor, started, t_ms) {
                        return poison(why);
                    }
                    (
                        TtState::TapDown {
                            rest: r,
                            rest_anchor,
                            rest_since,
                            tap: t,
                            tap_anchor,
                            dir,
                            started,
                        },
                        None,
                        None,
                    )
                }
                _ => poison("three or more fingers"),
            },
            TtState::TapReleasing {
                rest,
                rest_anchor,
                rest_since,
                tap_anchor,
                dir,
                started,
                lift_t,
            } => match c.len() {
                // Lift confirmed (tap stayed gone) → emit once. The rest finger
                // went up a frame LATER than the tap, so the lift was ordered,
                // not simultaneous — that order is what separates the end of a
                // tip-tap from a two-finger tap.
                0 => (TtState::Idle, Self::tap_emit(dir, started, lift_t), None),
                1 => {
                    if dist(c[0], rest_anchor) > TIPTAP_MAX_MOVE_NORM {
                        return poison("the resting finger travelled (scroll/swipe)");
                    }
                    (
                        // The rest finger stays down — chaining: go back to a settled
                        // Rest1 (carry `rest_since`) so a second tap can fire at once.
                        // The anchor restarts at the current position: the rest was
                        // still through the whole tap (the guards above).
                        TtState::Rest1 { rest: c[0], anchor: c[0], since: rest_since },
                        Self::tap_emit(dir, started, lift_t),
                        None,
                    )
                }
                2 => {
                    // The tap finger re-appeared: it was a mid-hold flicker, NOT
                    // a real lift → resume the SAME tap (keep `started`, `dir`
                    // and BOTH anchors), no emit. This is the double-fire fix.
                    let (r, t) = split_rest_tap(c, rest);
                    if let Some(why) = still_a_tap(r, rest_anchor, t, tap_anchor, started, t_ms) {
                        return poison(why);
                    }
                    (
                        TtState::TapDown {
                            rest: r,
                            rest_anchor,
                            rest_since,
                            tap: t,
                            tap_anchor,
                            dir,
                            started,
                        },
                        None,
                        None,
                    )
                }
                _ => poison("three or more fingers"),
            },
        }
    }
}

// ── Runtime state + lifecycle ────────────────────────────────────────────────

use parking_lot::Mutex;

/// Managed Tauri state: holds the running platform source (if any).
#[derive(Default)]
pub struct GestureState(pub Mutex<Option<Box<dyn GestureSource>>>);

/// One-shot migration (v0.84.209): tip-tap shipped default-ON in v0.84.206-208
/// and misfired badly during normal thumb-anchored trackpad use (runaway tab
/// switching). It is opt-in now — and any stored `true` from that window is
/// reset once, since it was never an explicit user choice. Users who want it
/// re-enable it consciously in Settings.
pub fn migrate_tiptap_optin(db: &DbHandle) {
    const FLAG: &str = "gestures.tiptap_optin_migrated_v0_84_209";
    if crate::settings::get_bool(db, FLAG, false).unwrap_or(false) {
        return;
    }
    let _ = crate::settings::set(db, KEY_TIPTAP, "false");
    let _ = crate::settings::set(db, FLAG, "true");
}

/// One-shot migration (v0.84.268): the volume step's default used to be **6**,
/// which `set_gesture_config` persisted verbatim — so installs carry a stored
/// `6` nobody chose (the Settings UI never exposed the field). Reset exactly
/// that historical default to the new 5; any other stored value is a deliberate
/// customisation and is left alone.
pub fn migrate_volume_step_default(db: &DbHandle) {
    const FLAG: &str = "gestures.volume_step_migrated_v0_84_268";
    if crate::settings::get_bool(db, FLAG, false).unwrap_or(false) {
        return;
    }
    if let Ok(stored) = crate::settings::get_or(db, KEY_VOLUME_STEP, "") {
        if stored.trim() == "6" {
            let _ = crate::settings::set(db, KEY_VOLUME_STEP, &DEFAULT_VOLUME_STEP.to_string());
        }
    }
    let _ = crate::settings::set(db, FLAG, "true");
}

/// Start/stop the gesture daemon to match the saved config. Called at startup
/// and after a settings change (idempotent). Mirrors `auto_expand::apply`.
pub fn apply(app: &tauri::AppHandle, db: &DbHandle, state: &GestureState) {
    let cfg = GestureConfig::load(db);
    bindings::set_live(bindings::load(db));
    let mut guard = state.0.lock();
    if cfg.enabled {
        // Restart if already running — the sink closure captures the config, so
        // a settings change (tip-tap toggle, volume step) needs a fresh start.
        if let Some(mut running) = guard.take() {
            running.stop();
        }
        let Some(mut source) = platform_source() else {
            return; // unsupported platform → no-op
        };
        let step = cfg.volume_step;
        let app_sink = app.clone();
        let sink: GestureSink = Box::new(move |d: guard::Decision| {
            live::record(&d);
            match (d.event, d.action, d.binding.as_deref()) {
                // "Show the gesture" in the bindings editor: recognised and
                // logged, but nothing fires while the user demonstrates it.
                (Some(ev), Some(_), _) if d.accepted && capturing() => {
                    tracing::info!("gesture captured for a binding: {:?} ({} fingers)", ev.kind, ev.fingers);
                }
                (Some(ev), Some(action), Some(binding)) if d.accepted => {
                    // One line per dispatched gesture — the single chokepoint.
                    tracing::info!(
                        "gesture dispatch: {:?} ({} fingers) → {:?} [{}]",
                        ev.kind,
                        ev.fingers,
                        action,
                        binding.id
                    );
                    perform(&app_sink, binding, step);
                }
                // Every rejection is logged with level and reason — a gesture
                // must never vanish without a trace (the 2026-09-04 lesson).
                (Some(ev), action, _) => {
                    if action.is_some() || ev.fingers >= 2 {
                        tracing::info!(
                            "gesture rejected [{:?}] {}: {:?} ({} fingers) → {:?}",
                            d.level,
                            d.reason.code(),
                            ev.kind,
                            ev.fingers,
                            action
                        );
                    }
                }
                (None, _, _) => tracing::debug!(
                    "gesture guard: contact {:?} excluded [{:?}] {}",
                    d.touch_id,
                    d.level,
                    d.reason.code()
                ),
            }
        });
        match source.start(cfg, sink) {
            Ok(()) => {
                *guard = Some(source);
                // Pre-resolve the tab map + layout-dependent chord keys so the
                // first gesture is as fast as every other (no disk/TIS at tap
                // time).
                #[cfg(target_os = "macos")]
                prewarm_tab_keys(app);
            }
            Err(e) => tracing::warn!("touchpad gestures: source failed to start: {e}"),
        }
    } else if let Some(mut source) = guard.take() {
        source.stop();
    }
}

// ── Liveness watchdog (v0.113.1) ───────────────────────────────────────────
//
// The sleep watchdog below only catches a >60 s wall/monotonic drift. The
// MultitouchSupport registration also goes stale WITHOUT that signal — a short
// nap, a display sleep, a lid cycle, or the trackpad being re-enumerated leave
// the run loop happily spinning on a device that never calls back again. The
// symptom is indistinguishable from "gestures are off" and, until now, only an
// app restart fixed it (observed twice; the second time the process had been
// silent for 40 min while the machine was in active use).
//
// So instead of guessing at every cause, watch the EFFECT: no touch frames for
// a while *even though a pointing device is being used*. On a MacBook the
// pointing device is the trackpad, and a trackpad in use MUST produce frames —
// that combination means the registration is dead, not the user idle.

/// A finger-driven (trackpad) scroll counts as "trackpad in use" this long.
/// Longer than the watchdog's 15-s tick, so a short gesture between two ticks
/// is still inside the window at the next one.
pub const LIVENESS_TRACKPAD_ACTIVE_MS: u64 = 20_000;
/// … and the registration is dead if its last multitouch frame is at least
/// this much OLDER than that scroll. A live trackpad delivers frames during
/// every finger scroll, so the gap is ~0; the margin only absorbs timing slop
/// (momentum scroll carries no scroll phase, so it never counts).
pub const LIVENESS_GAP_MS: u64 = 5_000;
/// Base gap between rebuild attempts.
pub const LIVENESS_COOLDOWN_S: u64 = 60;
/// The gap doubles after each attempt that doesn't bring frames back, capped
/// here.
pub const LIVENESS_MAX_COOLDOWN_S: u64 = 900;

/// Pure: should the capture be rebuilt right now?
///
/// Keyed on PROOF, not on a guess (2026-09-27): the old rule fired whenever
/// the POINTER moved without multitouch frames — which is exactly what an
/// external mouse does all day. In the field that meant ~100 capture
/// teardowns/rebuilds per day for a Logitech-mouse user, and gestures that
/// intermittently didn't answer. Now it fires only when a FINGER-driven
/// scroll (non-zero scroll phase — only a multitouch surface produces one)
/// happened recently while the capture delivered nothing: the trackpad is
/// demonstrably in use and the registration demonstrably deaf.
///
/// `None` for either input = never seen → never rebuild (no trackpad, no
/// Accessibility for the scroll tap, or simply not used yet).
pub fn liveness_should_rebuild(
    since_frame_ms: Option<u64>,
    since_trackpad_scroll_ms: Option<u64>,
    since_rebuild_s: u64,
    cooldown_s: u64,
) -> bool {
    let (Some(frame), Some(scroll)) = (since_frame_ms, since_trackpad_scroll_ms) else {
        return false;
    };
    scroll <= LIVENESS_TRACKPAD_ACTIVE_MS
        && frame >= scroll.saturating_add(LIVENESS_GAP_MS)
        && since_rebuild_s >= cooldown_s
}

/// Pure: has the scroll tap gone deaf? The HID system saw a scroll recently
/// (`hid_scroll_ms`, any device) but the tap's own last scroll of ANY kind is
/// at least `LIVENESS_GAP_MS` older (or it never saw one). A working tap sees
/// every scroll — wheel mice included — so this cannot misfire for an
/// external-mouse user the way the old pointer heuristic did.
///
/// Needed because the trackpad-scroll proof in [`liveness_should_rebuild`]
/// comes FROM that tap: when tap and multitouch registration die together
/// (field case 2026-10-06), the proof never arrives and nothing heals.
pub fn scroll_tap_deaf(hid_scroll_ms: Option<u64>, tap_scroll_ms: Option<u64>) -> bool {
    let Some(hid) = hid_scroll_ms else {
        return false;
    };
    if hid > LIVENESS_TRACKPAD_ACTIVE_MS {
        return false;
    }
    match tap_scroll_ms {
        None => true,
        Some(tap) => tap >= hid.saturating_add(LIVENESS_GAP_MS),
    }
}

/// Backoff step after an attempt that didn't restore frames.
pub fn next_liveness_cooldown_s(current: u64) -> u64 {
    current.saturating_mul(2).min(LIVENESS_MAX_COOLDOWN_S)
}

/// Pure: is this HID device an EXTERNAL pointing device? True only for a
/// non-built-in mouse / pointer / touchpad. The built-in trackpad reports
/// `Built-In = true` and is excluded; so are keyboards, sensors and anything
/// non-pointing. Used by [`has_external_pointer`] to decide whether a bare
/// pointer move may count as "trackpad in use".
///
/// Usage IDs are from the HID Usage Tables: GenericDesktop (page 0x01) Pointer
/// (0x01) / Mouse (0x02), and Digitizer (page 0x0D) TouchScreen (0x04) /
/// TouchPad (0x05) — an external Magic Trackpad presents as the latter.
pub fn is_external_pointer(usage_page: u32, usage: u32, built_in: bool) -> bool {
    if built_in {
        return false;
    }
    matches!(
        (usage_page, usage),
        (0x01, 0x01) | (0x01, 0x02) | (0x0D, 0x04) | (0x0D, 0x05)
    )
}

/// Pure: does a HID device with these declared usages count as an external
/// pointing device? ANY pointer-like usage is enough: a composite device
/// (Logitech MX Master: primary usage Keyboard, plus Mouse and Pointer) is a
/// mouse even though its primary usage says otherwise. Reading only the
/// primary usage made that mouse invisible, every one of its moves counted as
/// "trackpad in use", and the touch capture was rebuilt 100–275 times a day.
pub fn is_external_pointer_device(usages: &[(u32, u32)], built_in: bool) -> bool {
    usages.iter().any(|&(page, usage)| is_external_pointer(page, usage, built_in))
}

/// Pure: how long ago was the trackpad demonstrably in use, for the liveness
/// heal? A finger scroll is always valid proof (only a multitouch surface makes
/// one). A bare pointer move is proof too — but ONLY when no external pointing
/// device is present, because otherwise the move could be that mouse (the
/// 2026-09-27 false-positive the scroll-proof rule was built to avoid). Without
/// an external pointer, every pointer move is the trackpad, so a 3-finger
/// gesture (which produces no scroll) can finally heal a dead registration
/// through the cursor motion around it. `None` = no proof → never rebuild.
pub fn trackpad_use_ms(
    since_scroll_ms: Option<u64>,
    since_pointer_ms: Option<u64>,
    has_external_pointer: bool,
) -> Option<u64> {
    if has_external_pointer {
        return since_scroll_ms;
    }
    match (since_scroll_ms, since_pointer_ms) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (a, b) => a.or(b),
    }
}

/// Pure: the more recent of two "trackpad was used" proofs (ms ago).
pub fn newest_proof(a: Option<u64>, b: Option<u64>) -> Option<u64> {
    match (a, b) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (a, b) => a.or(b),
    }
}

/// What the capture saw since the watchdog last looked.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Activity {
    /// Touch events the event tap saw (the window server's view of the pad).
    pub touch_events: u64,
    /// Multitouch frames our registration delivered.
    pub frames: u64,
    /// Most contacts in one frame.
    pub max_contacts: u64,
    /// Gestures the recogniser emitted (accepted or not).
    pub emits: u64,
}

/// Touch events in one watchdog tick from which the pad counts as in use.
pub const STARVED_MIN_TOUCH_EVENTS: u64 = 60;
/// A healthy registration delivers about one frame per touch event; below
/// one frame per this many events it only stutters.
pub const STARVED_RATIO: u64 = 10;

/// Pure: the pad was clearly in use but our registration delivered almost no
/// frames. "Time since the last frame" cannot see this — one stray frame
/// every few seconds keeps it small (field case 2026-11-14: frames still
/// arrived, nothing was recognised, no rule fired).
pub fn frames_starved(a: Activity) -> bool {
    a.touch_events >= STARVED_MIN_TOUCH_EVENTS
        && a.frames.saturating_mul(STARVED_RATIO) < a.touch_events
}

/// Pure: the pad was in use, frames arrived, and the recogniser said nothing
/// at all although three or more fingers were down — worth one log line.
pub fn silent_despite_fingers(a: Activity) -> bool {
    a.touch_events >= STARVED_MIN_TOUCH_EVENTS && a.max_contacts >= 3 && a.emits == 0
}

/// Rebuild the gesture capture after system sleep. The private
/// MultitouchSupport registration goes stale across sleep/wake — the run loop
/// keeps spinning but the device delivers no (or late/erratic) frames, so
/// gestures "stop working" until an app restart. Sleep is detected without any
/// AppKit observer: `Instant` (mach_absolute_time) does NOT advance while the
/// Mac sleeps but `SystemTime` does, so a wall-clock jump far beyond the
/// monotonic sleep interval means we slept. On detection the source is
/// restarted via `apply` (a no-op when gestures are disabled). Spawned once at
/// startup.
pub fn spawn_wake_watchdog(app: &tauri::AppHandle) {
    use std::sync::atomic::{AtomicBool, Ordering};
    static SPAWNED: AtomicBool = AtomicBool::new(false);
    if SPAWNED.swap(true, Ordering::SeqCst) {
        return;
    }
    let app = app.clone();
    std::thread::Builder::new()
        .name("ir-gestures-wake".into())
        .spawn(move || {
            use tauri::Manager as _;
            // 15 s, not 30: the tick is also the liveness cadence, and a dead
            // capture should heal in about a minute, not two.
            const TICK: std::time::Duration = std::time::Duration::from_secs(15);
            const SLEPT_SLACK: std::time::Duration = std::time::Duration::from_secs(60);
            let rebuild = |reason: &str| {
                let (Some(db), Some(state)) = (
                    app.try_state::<DbHandle>(),
                    app.try_state::<GestureState>(),
                ) else {
                    return false;
                };
                tracing::info!("gestures: {reason} — rebuilding the touch capture");
                apply(&app, &db, &state);
                true
            };
            let mut cooldown_s = LIVENESS_COOLDOWN_S;
            let mut last_rebuild: Option<std::time::Instant> = None;
            loop {
                let mono = std::time::Instant::now();
                let wall = std::time::SystemTime::now();
                std::thread::sleep(TICK);
                let mono_elapsed = mono.elapsed();
                let wall_elapsed = wall.elapsed().unwrap_or(mono_elapsed);
                if wall_elapsed > mono_elapsed + SLEPT_SLACK {
                    let slept = (wall_elapsed - mono_elapsed).as_secs();
                    if rebuild(&format!("system slept ~{slept}s")) {
                        // A fresh rebuild deserves a fresh chance: reset the
                        // liveness backoff so a post-wake failure is retried
                        // promptly rather than at whatever gap we'd escalated to.
                        last_rebuild = Some(std::time::Instant::now());
                        cooldown_s = LIVENESS_COOLDOWN_S;
                    }
                    continue;
                }

                // Liveness: frames stopped although a pointing device is in use.
                #[cfg(target_os = "macos")]
                {
                    if !macos::is_running() {
                        continue; // gestures off — nothing to heal
                    }
                    let since_frame = macos::ms_since_last_frame();
                    let activity = macos::take_activity();
                    let since_rebuild_now = last_rebuild
                        .map(|t| t.elapsed().as_secs())
                        .unwrap_or(u64::MAX);
                    if frames_starved(activity) && since_rebuild_now >= cooldown_s {
                        if rebuild(&format!(
                            "only {} touch frames for {} touch events in the last tick (stuttering registration; next check in {cooldown_s}s)",
                            activity.frames, activity.touch_events
                        )) {
                            last_rebuild = Some(std::time::Instant::now());
                            cooldown_s = next_liveness_cooldown_s(cooldown_s);
                        }
                        continue;
                    }
                    if silent_despite_fingers(activity) {
                        tracing::info!(
                            "gestures: pad in use but nothing recognised in the last tick ({} frames, {} touch events, up to {} contacts)",
                            activity.frames, activity.touch_events, activity.max_contacts
                        );
                    }
                    // A finger scroll or any touch event: both come only from
                    // a multitouch surface, so both hold with a mouse attached.
                    let since_touch = macos::ms_since_trackpad_touch();
                    let since_scroll =
                        newest_proof(macos::ms_since_trackpad_scroll(), since_touch);
                    if since_frame.is_some_and(|ms| ms < LIVENESS_GAP_MS) {
                        cooldown_s = LIVENESS_COOLDOWN_S; // healthy → drop the backoff
                        continue;
                    }
                    let since_rebuild_s = last_rebuild
                        .map(|t| t.elapsed().as_secs())
                        .unwrap_or(u64::MAX);
                    let hid_scroll = seconds_since_hid_event(22); // kCGEventScrollWheel
                    let hid_scroll_ms = hid_scroll
                        .is_finite()
                        .then_some((hid_scroll * 1000.0) as u64);
                    if macos::scroll_tap_installed()
                        && scroll_tap_deaf(hid_scroll_ms, macos::ms_since_any_tapped_scroll())
                        && since_rebuild_s >= cooldown_s
                    {
                        let secs = since_frame.map(|ms| ms / 1000);
                        if rebuild(&format!(
                            "scroll tap deaf (HID scrolled {}ms ago, tap saw nothing) and no touch frames for {secs:?}s (next check in {cooldown_s}s)",
                            hid_scroll_ms.unwrap_or(0)
                        )) {
                            last_rebuild = Some(std::time::Instant::now());
                            cooldown_s = next_liveness_cooldown_s(cooldown_s);
                        }
                        continue;
                    }
                    // Proof that the trackpad is in use. A finger scroll always
                    // counts; a bare pointer move counts too when there is no
                    // external mouse (then every move is the trackpad), so a
                    // 3-finger gesture — which makes no scroll — finally heals a
                    // dead registration through the cursor motion around it,
                    // instead of the user having to two-finger-scroll first.
                    let external = macos::has_external_pointer();
                    let since_pointer = if external { None } else { ms_since_pointer_move() };
                    let since_use = trackpad_use_ms(since_scroll, since_pointer, external);
                    if liveness_should_rebuild(since_frame, since_use, since_rebuild_s, cooldown_s) {
                        let secs = since_frame.unwrap_or(0) / 1000;
                        let ago = since_use.unwrap_or(0) / 1000;
                        let how = if !external && since_scroll.is_none_or(|s| since_pointer.is_some_and(|p| p < s)) {
                            "trackpad used"
                        } else if since_touch.is_some() && since_touch == since_scroll {
                            "trackpad touched"
                        } else {
                            "trackpad scrolled"
                        };
                        if rebuild(&format!(
                            "no touch frames for {secs}s although the {how} {ago}s ago (dead registration; next check in {cooldown_s}s)"
                        )) {
                            last_rebuild = Some(std::time::Instant::now());
                            cooldown_s = next_liveness_cooldown_s(cooldown_s);
                        }
                    }
                }
            }
        })
        .ok();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn external_guard_feeds_its_own_keys_and_reports_every_decision() {
        let got = std::sync::Arc::new(parking_lot::Mutex::new(Vec::new()));
        let sink_got = got.clone();
        let cfg = GestureConfig { enabled: true, ..GestureConfig::default() };
        let mut g = ExternalGuard::new(cfg, Box::new(move |d| sink_got.lock().push(d)));
        let up = GestureEvent { kind: GestureKind::SwipeUp, fingers: 3 };
        g.key(false);
        g.event(up);
        g.count_changed(up);
        let got = got.lock();
        assert_eq!(got.len(), 2, "every gesture reaches the sink, accepted or not");
        assert_eq!(got[0].reason, guard::Reason::Typing, "a key just now blocks the swipe");
        assert_eq!(got[1].reason, guard::Reason::FingerCountChanged);
    }

    // ── Liveness watchdog (v0.113.1; trackpad-scroll proof 2026-09-27) ───

    #[test]
    fn a_deaf_scroll_tap_is_detected_from_the_hid_clock() {
        // HID scrolled 2 s ago, the tap never saw a scroll → deaf.
        assert!(scroll_tap_deaf(Some(2_000), None));
        // HID scrolled 2 s ago, tap's last scroll 60 s ago → deaf.
        assert!(scroll_tap_deaf(Some(2_000), Some(60_000)));
        // Tap saw the same scroll (wheel mouse included) → healthy.
        assert!(!scroll_tap_deaf(Some(2_000), Some(2_050)));
        // No recent HID scroll → nothing to judge.
        assert!(!scroll_tap_deaf(Some(LIVENESS_TRACKPAD_ACTIVE_MS + 1), None));
        assert!(!scroll_tap_deaf(None, None));
    }

    #[test]
    fn liveness_rebuilds_only_when_a_trackpad_scroll_got_no_frames() {
        // Trackpad scrolled 2 s ago, last frame 60 s ago → registration deaf.
        assert!(liveness_should_rebuild(Some(60_000), Some(2_000), u64::MAX, LIVENESS_COOLDOWN_S));
        // Frames arrived with the scroll → healthy.
        assert!(!liveness_should_rebuild(Some(2_100), Some(2_000), u64::MAX, LIVENESS_COOLDOWN_S));
        // Just rebuilt → wait out the cooldown.
        assert!(!liveness_should_rebuild(Some(60_000), Some(2_000), 5, LIVENESS_COOLDOWN_S));
    }

    #[test]
    fn an_external_mouse_alone_never_triggers_a_rebuild() {
        // The field false positive: pointer busy (mouse), trackpad untouched,
        // no multitouch frames for minutes. No finger scroll → no proof.
        assert!(!liveness_should_rebuild(Some(600_000), None, u64::MAX, 0));
        // An OLD trackpad scroll (user switched to the mouse) proves nothing now.
        assert!(!liveness_should_rebuild(Some(600_000), Some(300_000), u64::MAX, 0));
    }

    #[test]
    fn liveness_never_fires_before_the_device_has_ever_delivered_a_frame() {
        assert!(!liveness_should_rebuild(None, Some(1_000), u64::MAX, 0));
    }

    // ── External-pointer detection + pointer-move heal (Option A) ────────

    #[test]
    fn only_a_non_builtin_pointing_device_is_external() {
        // External USB/BT mouse (GenericDesktop/Mouse), not built-in.
        assert!(is_external_pointer(0x01, 0x02, false));
        // External pointer (GenericDesktop/Pointer).
        assert!(is_external_pointer(0x01, 0x01, false));
        // External Magic Trackpad (Digitizer/TouchPad).
        assert!(is_external_pointer(0x0D, 0x05, false));
        // The built-in trackpad reports Built-In=true → never external.
        assert!(!is_external_pointer(0x01, 0x02, true));
        assert!(!is_external_pointer(0x0D, 0x05, true));
        // An external keyboard (GenericDesktop/Keyboard) is not a pointer.
        assert!(!is_external_pointer(0x01, 0x06, false));
        // A vendor-defined collection (the internal trackpad's own) is not it.
        assert!(!is_external_pointer(0xFF00, 0x02, false));
    }

    #[test]
    fn trackpad_use_prefers_scroll_but_accepts_pointer_without_a_mouse() {
        // External mouse present → only the scroll counts; a pointer move is
        // ignored (it could be the mouse — the 2026-09-27 false positive).
        assert_eq!(trackpad_use_ms(Some(9_000), Some(500), true), Some(9_000));
        assert_eq!(trackpad_use_ms(None, Some(500), true), None);
        // No external mouse → the more recent of scroll / pointer counts.
        assert_eq!(trackpad_use_ms(Some(9_000), Some(500), false), Some(500));
        assert_eq!(trackpad_use_ms(Some(500), Some(9_000), false), Some(500));
        // No external mouse, no scroll (a pure 3-finger gesture) → the pointer
        // move around it is the proof that finally heals a dead registration.
        assert_eq!(trackpad_use_ms(None, Some(800), false), Some(800));
        // Neither signal → no proof.
        assert_eq!(trackpad_use_ms(None, None, false), None);
    }

    #[test]
    fn a_pointer_move_heals_a_dead_registration_when_no_mouse_is_present() {
        // Frames dead for 60 s; no scroll, but the trackpad's cursor moved 2 s
        // ago and there is no external mouse → that move is valid proof.
        let use_ms = trackpad_use_ms(None, Some(2_000), false);
        assert!(liveness_should_rebuild(Some(60_000), use_ms, u64::MAX, LIVENESS_COOLDOWN_S));
        // Same situation WITH an external mouse → the move is not proof, so no
        // rebuild (the old scroll-only behaviour is preserved).
        let use_ext = trackpad_use_ms(None, Some(2_000), true);
        assert!(!liveness_should_rebuild(Some(60_000), use_ext, u64::MAX, LIVENESS_COOLDOWN_S));
    }

    #[test]
    fn liveness_is_exactly_at_the_boundaries_it_documents() {
        let s = LIVENESS_TRACKPAD_ACTIVE_MS;
        assert!(liveness_should_rebuild(Some(s + LIVENESS_GAP_MS), Some(s), u64::MAX, 0));
        assert!(!liveness_should_rebuild(Some(s + LIVENESS_GAP_MS - 1), Some(s), u64::MAX, 0));
        assert!(!liveness_should_rebuild(Some(10 * s), Some(s + 1), u64::MAX, 0));
    }

    #[test]
    fn the_cooldown_backs_off_and_is_capped() {
        // Bounds the churn for the accepted false positive (external mouse,
        // trackpad legitimately untouched): a handful of retries per hour, not
        // one per minute forever.
        let mut c = LIVENESS_COOLDOWN_S;
        for _ in 0..20 {
            c = next_liveness_cooldown_s(c);
        }
        assert_eq!(c, LIVENESS_MAX_COOLDOWN_S);
        assert_eq!(next_liveness_cooldown_s(LIVENESS_COOLDOWN_S), LIVENESS_COOLDOWN_S * 2);
        assert_eq!(next_liveness_cooldown_s(u64::MAX), LIVENESS_MAX_COOLDOWN_S); // no overflow
    }

    #[test]
    fn cooldown_doubles_in_the_documented_sequence() {
        // 60 → 120 → 240 → 480 → 900 (cap) → 900.
        let mut c = LIVENESS_COOLDOWN_S;
        let seq: Vec<u64> = (0..5)
            .map(|_| {
                c = next_liveness_cooldown_s(c);
                c
            })
            .collect();
        assert_eq!(seq, vec![120, 240, 480, 900, 900]);
    }

    // ── External-pointer classification (expanded) ───────────────────────

    #[test]
    fn a_composite_mouse_whose_primary_usage_is_keyboard_is_an_external_pointer() {
        // The usages a Logitech MX Master declares over Bluetooth LE
        // (ioreg, 2026-11-13): primary = Keyboard.
        let mx_master = [(0x01, 0x06), (0x01, 0x02), (0x01, 0x01), (0xFF43, 0x202)];
        assert!(is_external_pointer_device(&mx_master, false));
        // A plain keyboard, a YubiKey and a device without usages are not.
        assert!(!is_external_pointer_device(&[(0x01, 0x06), (0x0C, 0x01)], false));
        assert!(!is_external_pointer_device(&[(0xF1D0, 0x01)], false));
        assert!(!is_external_pointer_device(&[], false));
        // The built-in trackpad declares a mouse usage too and must not count.
        assert!(!is_external_pointer_device(&[(0x01, 0x02), (0x0D, 0x05)], true));
    }

    /// Live: prints what the probe sees on this machine.
    #[cfg(target_os = "macos")]
    #[test]
    #[ignore]
    fn external_pointer_live() {
        println!("has_external_pointer = {}", macos::has_external_pointer());
    }

    #[test]
    fn is_external_pointer_accepts_every_pointer_like_usage() {
        // GenericDesktop Pointer / Mouse, Digitizer TouchScreen / TouchPad.
        for (page, usage) in [(0x01, 0x01), (0x01, 0x02), (0x0D, 0x04), (0x0D, 0x05)] {
            assert!(
                is_external_pointer(page, usage, false),
                "page {page:#x} usage {usage:#x} should be an external pointer"
            );
        }
    }

    #[test]
    fn is_external_pointer_rejects_every_non_pointer_device() {
        // Joystick / Game Pad / Keyboard / Keypad (GenericDesktop), Consumer
        // Control, a bare Digitizer and a Pen, and a vendor-defined page (the
        // internal trackpad reports its pointer collection under one).
        for (page, usage) in [
            (0x01, 0x04), // Joystick
            (0x01, 0x05), // Game Pad
            (0x01, 0x06), // Keyboard
            (0x01, 0x07), // Keypad
            (0x0C, 0x01), // Consumer Control
            (0x0D, 0x01), // Digitizer
            (0x0D, 0x02), // Pen
            (0xFF00, 0x02), // vendor-defined
        ] {
            assert!(
                !is_external_pointer(page, usage, false),
                "page {page:#x} usage {usage:#x} is not a pointer"
            );
        }
    }

    #[test]
    fn built_in_is_never_external_whatever_the_pointer_usage() {
        // The built-in trackpad reports Built-In=true; it must never count as an
        // external mouse, or the fast pointer-move heal would be disabled on a
        // plain laptop — exactly the machine the fix is for.
        for (page, usage) in [(0x01, 0x01), (0x01, 0x02), (0x0D, 0x04), (0x0D, 0x05)] {
            assert!(!is_external_pointer(page, usage, true));
        }
    }

    // ── trackpad_use_ms (expanded) ───────────────────────────────────────

    #[test]
    fn trackpad_use_with_a_mouse_ignores_even_a_fresher_pointer_move() {
        // The move could BE the mouse → never proof, even far more recent than
        // the last finger scroll.
        assert_eq!(trackpad_use_ms(Some(9_000), Some(10), true), Some(9_000));
        // …and with no scroll at all, a mouse move yields no proof.
        assert_eq!(trackpad_use_ms(None, Some(10), true), None);
    }

    #[test]
    fn trackpad_use_without_a_mouse_combines_both_signals() {
        assert_eq!(trackpad_use_ms(Some(800), None, false), Some(800)); // scroll only
        assert_eq!(trackpad_use_ms(None, Some(800), false), Some(800)); // pointer only
        assert_eq!(trackpad_use_ms(Some(800), Some(800), false), Some(800)); // tie
        assert_eq!(trackpad_use_ms(None, None, false), None); // nothing
    }

    // ── Liveness through the pointer-move path (no external mouse) ────────

    #[test]
    fn pointer_proof_heals_only_within_the_active_window() {
        let gap = LIVENESS_GAP_MS;
        let active = LIVENESS_TRACKPAD_ACTIVE_MS;
        // Pointer moved just inside the active window, frames a gap older → heal.
        let inside = trackpad_use_ms(None, Some(active), false);
        assert!(liveness_should_rebuild(Some(active + gap), inside, u64::MAX, 0));
        // Pointer moved just OUTSIDE the active window → not "in use" any more.
        let outside = trackpad_use_ms(None, Some(active + 1), false);
        assert!(!liveness_should_rebuild(Some(active + 1 + gap), outside, u64::MAX, 0));
    }

    #[test]
    fn pointer_proof_needs_the_frames_a_full_gap_staler() {
        let use_ms = trackpad_use_ms(None, Some(1_000), false);
        // Frames exactly a gap older than the move → dead registration.
        assert!(liveness_should_rebuild(Some(1_000 + LIVENESS_GAP_MS), use_ms, u64::MAX, 0));
        // One ms short → move and frames are close enough to read as healthy.
        assert!(!liveness_should_rebuild(Some(1_000 + LIVENESS_GAP_MS - 1), use_ms, u64::MAX, 0));
    }

    #[test]
    fn pointer_proof_still_respects_the_backoff() {
        let use_ms = trackpad_use_ms(None, Some(1_000), false);
        // Clearly dead, but a rebuild happened 5 s ago and the cooldown is 60 s.
        assert!(!liveness_should_rebuild(Some(60_000), use_ms, 5, LIVENESS_COOLDOWN_S));
        // Past the cooldown → allowed.
        assert!(liveness_should_rebuild(
            Some(60_000),
            use_ms,
            LIVENESS_COOLDOWN_S,
            LIVENESS_COOLDOWN_S
        ));
    }

    #[test]
    fn healthy_frames_never_rebuild_even_with_a_recent_pointer_move() {
        // Cursor moving (500 ms) AND fresh frames (500 ms) → the trackpad is
        // alive; the pointer path must not fire.
        let use_ms = trackpad_use_ms(None, Some(500), false);
        assert!(!liveness_should_rebuild(Some(500), use_ms, u64::MAX, 0));
    }

    #[test]
    fn the_field_case_heals_without_a_mouse_and_waits_with_one() {
        // 2026-10-13: after a display sleep the registration was deaf and the
        // user did only 3-finger gestures (no scroll) → since_scroll stays None,
        // but the cursor moved 2 s ago. No mouse → the move is the trackpad → heal.
        let no_mouse = trackpad_use_ms(None, Some(2_000), false);
        assert!(liveness_should_rebuild(Some(60_000), no_mouse, u64::MAX, LIVENESS_COOLDOWN_S));
        // The very same inputs WITH an external mouse prove nothing (the move
        // could be the mouse) → no rebuild, exactly the pre-fix behaviour.
        let with_mouse = trackpad_use_ms(None, Some(2_000), true);
        assert!(!liveness_should_rebuild(Some(60_000), with_mouse, u64::MAX, LIVENESS_COOLDOWN_S));
    }

    // ── scroll_tap_deaf (expanded boundaries) ────────────────────────────

    #[test]
    fn a_stuttering_registration_counts_as_starved() {
        let a = |touch_events, frames| Activity { touch_events, frames, ..Activity::default() };
        // Pad in use, a handful of stray frames: starved.
        assert!(frames_starved(a(600, 12)));
        assert!(frames_starved(a(60, 0)));
        // Healthy: about one frame per touch event, or more.
        assert!(!frames_starved(a(600, 600)));
        assert!(!frames_starved(a(600, 2_000)));
        // Exactly at the ratio is still healthy.
        assert!(!frames_starved(a(600, 60)));
        assert!(frames_starved(a(600, 59)));
        // Too little use to judge (a brush of the pad) — never a rebuild.
        assert!(!frames_starved(a(59, 0)));
        assert!(!frames_starved(a(0, 0)));
    }

    #[test]
    fn silence_is_only_reported_with_three_fingers_and_no_emit() {
        let a = |max_contacts, emits| Activity { touch_events: 500, frames: 500, max_contacts, emits };
        assert!(silent_despite_fingers(a(3, 0)));
        assert!(!silent_despite_fingers(a(2, 0))); // moving the cursor
        assert!(!silent_despite_fingers(a(3, 1)));
        assert!(!silent_despite_fingers(Activity { touch_events: 10, frames: 10, max_contacts: 4, emits: 0 }));
    }

    #[test]
    fn a_touch_without_a_scroll_is_proof_of_trackpad_use() {
        // Mouse attached, 3-finger swipe 2 s ago, no scroll at all, capture
        // silent for a minute: the touch alone must trigger the rebuild.
        let proof = newest_proof(None, Some(2_000));
        assert_eq!(proof, Some(2_000));
        assert!(liveness_should_rebuild(Some(60_000), proof, u64::MAX, 0));
        // The newer proof wins, in either position.
        assert_eq!(newest_proof(Some(9_000), Some(2_000)), Some(2_000));
        assert_eq!(newest_proof(Some(1_000), Some(2_000)), Some(1_000));
        assert_eq!(newest_proof(Some(3_000), None), Some(3_000));
        assert_eq!(newest_proof(None, None), None);
        // No proof, no rebuild.
        assert!(!liveness_should_rebuild(Some(60_000), newest_proof(None, None), u64::MAX, 0));
    }

    #[test]
    fn the_proof_window_outlasts_the_watchdog_tick() {
        // The watchdog looks every 15 s; a gesture right after one look must
        // still count at the next.
        const { assert!(LIVENESS_TRACKPAD_ACTIVE_MS > 15_000) };
        assert!(liveness_should_rebuild(Some(120_000), Some(15_500), u64::MAX, 0));
    }

    #[test]
    fn scroll_tap_deaf_at_the_exact_gap_boundary() {
        // Tap's last scroll exactly a gap older than the HID scroll → deaf.
        assert!(scroll_tap_deaf(Some(1_000), Some(1_000 + LIVENESS_GAP_MS)));
        // One ms short of the gap → the tap effectively saw it → healthy.
        assert!(!scroll_tap_deaf(Some(1_000), Some(1_000 + LIVENESS_GAP_MS - 1)));
    }

    #[test]
    fn scroll_tap_deaf_ignores_a_stale_or_absent_hid_scroll() {
        // No recent HID scroll → nothing proves the tap is deaf.
        assert!(!scroll_tap_deaf(Some(LIVENESS_TRACKPAD_ACTIVE_MS + 1), None));
        assert!(!scroll_tap_deaf(None, Some(1_000)));
    }

    fn test_db() -> DbHandle {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        let db = std::sync::Arc::new(parking_lot::Mutex::new(conn));
        crate::settings::init_table(&db).unwrap();
        db
    }

    #[test]
    fn volume_step_migration_resets_only_the_old_default() {
        // A stored 6 (the pre-v0.84.268 default, persisted by save()) → 5.
        let db = test_db();
        crate::settings::set(&db, KEY_VOLUME_STEP, "6").unwrap();
        migrate_volume_step_default(&db);
        assert_eq!(GestureConfig::load(&db).volume_step, 5);
        // One-shot: a later 6 (now a deliberate choice) is left alone.
        crate::settings::set(&db, KEY_VOLUME_STEP, "6").unwrap();
        migrate_volume_step_default(&db);
        assert_eq!(GestureConfig::load(&db).volume_step, 6);
    }

    #[test]
    fn volume_step_migration_keeps_custom_values_and_absent_keys() {
        let db = test_db();
        crate::settings::set(&db, KEY_VOLUME_STEP, "10").unwrap();
        migrate_volume_step_default(&db);
        assert_eq!(GestureConfig::load(&db).volume_step, 10);

        let db2 = test_db();
        migrate_volume_step_default(&db2); // no stored value → default applies
        assert_eq!(GestureConfig::load(&db2).volume_step, DEFAULT_VOLUME_STEP);
    }

    #[test]
    fn config_load_rejects_invalid_volume_steps() {
        // The load filter (`0 < v <= 50`) must catch every garbage shape a
        // hand-edited / corrupted settings row can take — a 0 step would make
        // the swipe a no-op, a negative one would invert it.
        for bad in ["0", "-5", "51", "1000", "abc", "", "5.5"] {
            let db = test_db();
            crate::settings::set(&db, KEY_VOLUME_STEP, bad).unwrap();
            assert_eq!(
                GestureConfig::load(&db).volume_step,
                DEFAULT_VOLUME_STEP,
                "stored {bad:?} should fall back to the default"
            );
        }
    }

    #[test]
    fn config_load_accepts_the_valid_step_range() {
        for good in [1, 2, 5, 10, 25, 50] {
            let db = test_db();
            crate::settings::set(&db, KEY_VOLUME_STEP, &good.to_string()).unwrap();
            assert_eq!(GestureConfig::load(&db).volume_step, good);
        }
    }

    #[test]
    fn config_save_load_round_trip() {
        let db = test_db();
        let cfg = GestureConfig { enabled: true, volume_step: 7, tiptap: true, ..Default::default() };
        cfg.save(&db).unwrap();
        let loaded = GestureConfig::load(&db);
        assert!(loaded.enabled);
        assert_eq!(loaded.volume_step, 7);
        assert!(loaded.tiptap);
    }

    #[test]
    fn fresh_db_loads_pure_defaults() {
        let db = test_db();
        let cfg = GestureConfig::load(&db);
        assert!(!cfg.enabled, "gestures are opt-in");
        assert!(!cfg.tiptap, "tip-tap is opt-in");
        assert_eq!(cfg.volume_step, DEFAULT_VOLUME_STEP);
        assert_eq!(cfg.fingers, DEFAULT_FINGERS);
    }

    // ── Palm-aware recogniser ────────────────────────────────────────────

    fn rc(id: i32, x: f64, y: f64) -> RawContact {
        RawContact { id, x, y, excluded: false } // ordinary fingertip
    }
    fn rc_palm(id: i32, x: f64, y: f64) -> RawContact {
        RawContact { id, x, y, excluded: true } // heel-of-hand (level 1 says palm)
    }

    fn palm_events(frames: &[(u64, Vec<RawContact>)]) -> Vec<GestureEvent> {
        let mut r = PalmAwareRecognizer::new();
        let mut out = Vec::new();
        let mut last_t = 0u64;
        for (t, cs) in frames {
            // Tick BEFORE feed (like the platform ticker running between frames):
            // a prior tap cluster that has settled is finalised before the next
            // gesture's contacts arrive.
            if let Some(e) = r.tick(*t) {
                out.push(e);
            }
            if let Some(e) = r.feed(*t, cs) {
                out.push(e); // swipes emit immediately; a carried tap too
            }
            last_t = *t;
        }
        // Flush any still-open tap cluster (the platform tick would fire once the
        // pad stays quiet past TAP_SETTLE_MS).
        if let Some(e) = r.tick(last_t + TAP_SETTLE_MS + 10) {
            out.push(e);
        }
        out
    }

    /// Three fingers swiping up from y0 to y1, palm-free — the baseline.
    fn swipe_frames(t0: u64, y0: f64, y1: f64, extra: &[RawContact]) -> Vec<(u64, Vec<RawContact>)> {
        let mut out = Vec::new();
        for (i, step) in [0.0, 0.25, 0.5, 0.75, 1.0].iter().enumerate() {
            let y = y0 + (y1 - y0) * step;
            let mut cs = vec![rc(1, 0.4, y), rc(2, 0.5, y), rc(3, 0.6, y)];
            cs.extend_from_slice(extra);
            out.push((t0 + i as u64 * 50, cs));
        }
        out.push((t0 + 260, extra.to_vec())); // fingers lift, extras remain
        out
    }

    #[test]
    fn decisive_swipe_emits_early_while_fingers_are_still_down() {
        // v0.110.0: the volume action must fire MID-SWIPE. Feed only the
        // motion frames (no lift) — the event must already be out.
        let mut r = PalmAwareRecognizer::new();
        let mut early = None;
        for (i, step) in [0.0, 0.25, 0.5, 0.75, 1.0].iter().enumerate() {
            let y = 0.8 + (0.3 - 0.8) * step;
            let cs = vec![rc(1, 0.4, y), rc(2, 0.5, y), rc(3, 0.6, y)];
            if let Some(e) = r.feed(i as u64 * 50, &cs) {
                early = Some((i, e));
                break;
            }
        }
        let (frame, ev) = early.expect("no early emission before any lift");
        assert_eq!(ev, GestureEvent { kind: GestureKind::SwipeUp, fingers: 3 });
        assert!(frame < 4, "emitted only at the end of the motion (frame {frame})");
    }

    #[test]
    fn early_swipe_never_double_emits_and_resets_for_the_next_gesture() {
        // Full gesture: motion (early emit) → more motion → lifts. Exactly ONE
        // event; afterwards a fresh 3-finger tap must still work (state reset).
        let mut frames = swipe_frames(0, 0.8, 0.3, &[]);
        // A fresh 3-finger tap well after the swipe (distinct contact ids).
        frames.push((1000, vec![rc(7, 0.4, 0.5), rc(8, 0.5, 0.5), rc(9, 0.6, 0.5)]));
        frames.push((1060, vec![]));
        let mut r = PalmAwareRecognizer::new();
        let mut out = Vec::new();
        for (t, cs) in &frames {
            if let Some(e) = r.tick(*t) {
                out.push(e);
            }
            if let Some(e) = r.feed(*t, cs) {
                out.push(e);
            }
        }
        if let Some(e) = r.tick(1060 + TAP_SETTLE_MS + 10) {
            out.push(e);
        }
        assert_eq!(
            out,
            vec![
                GestureEvent { kind: GestureKind::SwipeUp, fingers: 3 },
                GestureEvent { kind: GestureKind::Tap, fingers: 3 },
            ],
            "expected exactly one swipe (no lift-phase double emit) + the follow-up tap"
        );
    }

    #[test]
    fn weak_swipe_stays_on_the_at_lift_path() {
        // Travel between the two bars (0.09: ≥ lift bar 0.06, < early bar
        // 0.12): nothing mid-flight, the swipe emits on lift exactly as before.
        let mut r = PalmAwareRecognizer::new();
        for (i, step) in [0.0, 0.5, 1.0].iter().enumerate() {
            let y = 0.55 + (0.46 - 0.55) * step;
            let cs = vec![rc(1, 0.4, y), rc(2, 0.5, y), rc(3, 0.6, y)];
            assert_eq!(r.feed(i as u64 * 50, &cs), None, "weak swipe must not emit early");
        }
        assert_eq!(
            r.feed(150, &[]),
            Some(GestureEvent { kind: GestureKind::SwipeUp, fingers: 3 })
        );
    }

    #[test]
    fn two_finger_motion_never_emits_early() {
        // A 2-finger scroll travelling far: the early path needs ≥ 3 movers
        // (a scroll that later gains a 3rd finger must keep its options open).
        let mut r = PalmAwareRecognizer::new();
        for (i, step) in [0.0, 0.25, 0.5, 0.75, 1.0].iter().enumerate() {
            let y = 0.8 + (0.3 - 0.8) * step;
            let cs = vec![rc(1, 0.45, y), rc(2, 0.55, y)];
            assert_eq!(r.feed(i as u64 * 50, &cs), None, "2-finger motion emitted early");
        }
        // At lift it still yields the (map_action-ignored) 2-finger event.
        assert_eq!(
            r.feed(260, &[]),
            Some(GestureEvent { kind: GestureKind::SwipeUp, fingers: 2 })
        );
    }

    #[test]
    fn early_swipe_fires_with_a_parked_palm_resting() {
        // The parked heel must neither block the early emission nor count into
        // the finger count.
        let heel = rc_palm(9, 0.1, 0.9);
        let mut r = PalmAwareRecognizer::new();
        let mut got = None;
        for (i, step) in [0.0, 0.25, 0.5, 0.75, 1.0].iter().enumerate() {
            let y = 0.8 + (0.3 - 0.8) * step;
            let cs = vec![rc(1, 0.4, y), rc(2, 0.5, y), rc(3, 0.6, y), heel];
            if let Some(e) = r.feed(i as u64 * 50, &cs) {
                got = Some(e);
                break;
            }
        }
        assert_eq!(got, Some(GestureEvent { kind: GestureKind::SwipeUp, fingers: 3 }));
    }

    #[test]
    fn palm_rec_three_finger_swipe_up() {
        let evs = palm_events(&swipe_frames(0, 0.8, 0.3, &[]));
        assert_eq!(evs, vec![GestureEvent { kind: GestureKind::SwipeUp, fingers: 3 }]);
    }

    #[test]
    fn size_palm_plus_two_finger_scroll_is_not_a_three_finger_swipe() {
        // A big (size ≥ PALM_SIZE) heel rests on the left while two fingers
        // scroll — previously read as a 3-finger swipe → spurious volume.
        let palm = rc_palm(9, 0.08, 0.9);
        let frames: Vec<(u64, Vec<RawContact>)> = vec![
            (0, vec![palm]),
            (100, vec![palm, rc(1, 0.6, 0.8), rc(2, 0.7, 0.8)]),
            (150, vec![palm, rc(1, 0.6, 0.6), rc(2, 0.7, 0.6)]),
            (200, vec![palm, rc(1, 0.6, 0.4), rc(2, 0.7, 0.4)]),
            (250, vec![palm]), // fingers lift, palm stays
        ];
        let evs = palm_events(&frames);
        assert_eq!(evs.len(), 1);
        assert_eq!(evs[0].fingers, 2); // 2-finger event → map_action ignores it
    }

    #[test]
    fn resting_normal_size_palm_plus_two_finger_scroll_is_not_three_fingers() {
        // Same posture but the heel reports a fingertip-like size (some pads
        // do) — the REST rule (parked ≥ PALM_REST_MIN_MS, no movement) and the
        // per-finger-movement rule still keep it out of the count. The palm
        // lifts TOGETHER with the fingers (the original misfire report).
        let palm = rc(9, 0.08, 0.9);
        let frames: Vec<(u64, Vec<RawContact>)> = vec![
            (0, vec![palm]),
            (700, vec![palm]), // parked past PALM_REST_MIN_MS
            (1000, vec![palm, rc(1, 0.6, 0.8), rc(2, 0.7, 0.8)]),
            (1050, vec![palm, rc(1, 0.6, 0.6), rc(2, 0.7, 0.6)]),
            (1100, vec![palm, rc(1, 0.6, 0.4), rc(2, 0.7, 0.4)]),
            (1150, vec![]), // everything lifts at once
        ];
        let evs = palm_events(&frames);
        assert_eq!(evs.len(), 1);
        assert_eq!(evs[0].fingers, 2);
    }

    #[test]
    fn swipe_fires_while_palm_stays_resting() {
        // A real 3-finger swipe must still work with a heel parked on the pad —
        // and the event fires even though the palm never lifts.
        let palm = rc(9, 0.08, 0.9);
        let mut frames: Vec<(u64, Vec<RawContact>)> = vec![(0, vec![palm]), (800, vec![palm])];
        frames.extend(swipe_frames(1000, 0.8, 0.3, &[palm]));
        let evs = palm_events(&frames);
        assert_eq!(evs, vec![GestureEvent { kind: GestureKind::SwipeUp, fingers: 3 }]);
    }

    #[test]
    fn palm_plus_two_finger_tap_is_not_a_three_finger_tap() {
        // Parked heel + a quick 2-finger tap: the heel's long down-time
        // disqualifies it as a tap finger → fingers = 2, no mute.
        let palm = rc(9, 0.08, 0.9);
        let frames: Vec<(u64, Vec<RawContact>)> = vec![
            (0, vec![palm]),
            (800, vec![palm]),
            (1000, vec![palm, rc(1, 0.5, 0.5), rc(2, 0.6, 0.5)]),
            (1100, vec![palm, rc(1, 0.5, 0.5), rc(2, 0.6, 0.5)]),
            (1150, vec![palm]),
        ];
        let evs = palm_events(&frames);
        assert_eq!(evs.len(), 1);
        assert_eq!(evs[0], GestureEvent { kind: GestureKind::Tap, fingers: 2 });
    }

    #[test]
    fn three_finger_tap_with_parked_palm_still_mutes() {
        let palm = rc(9, 0.08, 0.9);
        let frames: Vec<(u64, Vec<RawContact>)> = vec![
            (0, vec![palm]),
            (800, vec![palm]),
            (1000, vec![palm, rc(1, 0.4, 0.5), rc(2, 0.5, 0.5), rc(3, 0.6, 0.5)]),
            (1100, vec![palm, rc(1, 0.4, 0.5), rc(2, 0.5, 0.5), rc(3, 0.6, 0.5)]),
            (1150, vec![palm]),
        ];
        let evs = palm_events(&frames);
        assert_eq!(evs, vec![GestureEvent { kind: GestureKind::Tap, fingers: 3 }]);
    }

    #[test]
    fn fingers_that_rest_out_then_swipe_still_recognised() {
        // 3 fingers land, sit motionless past PALM_REST_MIN_MS (they "rest
        // out" → a silent no-event decision), then swipe: the swipe must still
        // be recognised on lift.
        let mut frames: Vec<(u64, Vec<RawContact>)> = vec![
            (0, vec![rc(1, 0.4, 0.8), rc(2, 0.5, 0.8), rc(3, 0.6, 0.8)]),
            (700, vec![rc(1, 0.4, 0.8), rc(2, 0.5, 0.8), rc(3, 0.6, 0.8)]),
        ];
        frames.push((800, vec![rc(1, 0.4, 0.6), rc(2, 0.5, 0.6), rc(3, 0.6, 0.6)]));
        frames.push((900, vec![rc(1, 0.4, 0.3), rc(2, 0.5, 0.3), rc(3, 0.6, 0.3)]));
        frames.push((950, vec![]));
        let evs = palm_events(&frames);
        assert_eq!(evs, vec![GestureEvent { kind: GestureKind::SwipeUp, fingers: 3 }]);
    }

    /// Regression (v0.84.245): real 3-finger taps land + lift STAGGERED — one
    /// finger's individual contact time easily falls outside [TAP_MIN..TAP_MAX]
    /// (a lazy 280 ms contact here). The tap must be judged over the
    /// all-fingers-down overlap window, not per finger — otherwise the event
    /// reads as a 2-finger tap and the 3-finger mute never fires.
    #[test]
    fn palm_rec_staggered_tap_counts_all_three_fingers() {
        let f1 = rc(1, 0.4, 0.5);
        let f2 = rc(2, 0.5, 0.5);
        let f3 = rc(3, 0.6, 0.5);
        let evs = palm_events(&[
            (0, vec![f1]),                 // finger 1 lands first…
            (40, vec![f1, f2, f3]),        // …the rest join (overlap starts)
            (180, vec![f1, f2, f3]),       // overlap ends here (140 ms)
            (200, vec![f1]),               // fingers 2+3 lift
            (280, vec![]),                 // finger 1 lifts last: 280 ms total
        ]);
        assert_eq!(evs, vec![GestureEvent { kind: GestureKind::Tap, fingers: 3 }]);
    }

    /// The "audio jumps around" fix: a 3-finger tap where ONE finger drifts on
    /// lift must still be a 3-finger TAP (mute) — not dropped, not a SwipeUp.
    /// The drift is swept across the whole range that used to break it: the
    /// dead-zone (0.03–0.06), and above the swipe-finger threshold (≥ 0.06).
    #[test]
    fn three_finger_tap_survives_one_drifting_finger() {
        for drift in [0.04_f64, 0.08, 0.11] {
            // f1 stays, f2 stays, f3 drifts up by `drift` on the way off.
            let evs = palm_events(&[
                (0, vec![rc(1, 0.4, 0.5), rc(2, 0.5, 0.5), rc(3, 0.6, 0.5)]),
                (60, vec![rc(1, 0.4, 0.5), rc(2, 0.5, 0.5), rc(3, 0.6, 0.5 - drift)]),
                (100, vec![]),
            ]);
            assert_eq!(
                evs,
                vec![GestureEvent { kind: GestureKind::Tap, fingers: 3 }],
                "one finger drifting {drift} must stay a 3-finger tap, not a swipe/None",
            );
        }
    }

    /// THE accidental-mute fix: a WEAK 3-finger swipe (~0.09 travel, below the
    /// old 0.12 magnitude threshold) must register as volume (SwipeUp) — NOT
    /// mis-fire as a 3-finger tap/mute. Coherent ≥ 2-finger travel = a swipe,
    /// however gentle.
    #[test]
    fn weak_three_finger_swipe_is_volume_not_a_mute() {
        for (y0, y1, dir) in [
            (0.55, 0.46, GestureKind::SwipeUp),   // 0.09 up
            (0.46, 0.55, GestureKind::SwipeDown), // 0.09 down
        ] {
            let evs = palm_events(&swipe_frames(0, y0, y1, &[]));
            assert_eq!(
                evs,
                vec![GestureEvent { kind: dir, fingers: 3 }],
                "a weak coherent 3-finger swipe ({y0}->{y1}) must be volume, not a mute",
            );
        }
    }

    /// Three fingers moving APART (a pinch/spread) is incoherent — it must be
    /// neither a swipe (no false volume) NOR a tap (no false mute): no event.
    #[test]
    fn divergent_three_finger_spread_is_neither_swipe_nor_mute() {
        let evs = palm_events(&[
            (0, vec![rc(1, 0.4, 0.5), rc(2, 0.5, 0.5), rc(3, 0.6, 0.5)]),
            // f1 travels up, f3 travels down by the same amount → resultant ≈ 0.
            (50, vec![rc(1, 0.4, 0.40), rc(2, 0.5, 0.5), rc(3, 0.6, 0.60)]),
            (100, vec![]),
        ]);
        assert!(
            evs.is_empty(),
            "an incoherent spread must not mute or change volume: {evs:?}",
        );
    }

    /// A light 2-finger tap where both fingers micro-drift (< the swipe floor)
    /// stays a 2-finger tap (which `map_action` ignores) — the ≥2-movers veto
    /// only fires for fingers that actually TRAVELLED ≥ `SWIPE_FINGER_MIN_MOVE_NORM`.
    #[test]
    fn two_finger_micro_drift_stays_a_tap() {
        let evs = palm_events(&[
            (0, vec![rc(1, 0.5, 0.5), rc(2, 0.6, 0.5)]),
            (60, vec![rc(1, 0.5, 0.53), rc(2, 0.6, 0.53)]), // both drift 0.03 (< 0.06)
            (100, vec![]),
        ]);
        assert_eq!(evs, vec![GestureEvent { kind: GestureKind::Tap, fingers: 2 }]);
    }

    /// THE core fix: a light 3-finger tap that the trackpad reports as three
    /// SEQUENTIAL single-finger touches (0→1→0 each, ~25 ms apart — never 3 at
    /// once) must still coalesce into ONE 3-finger tap (→ mute), via the cluster
    /// + settle tick. This is exactly the field-logged failure.
    #[test]
    fn needs_tick_is_true_only_while_a_tap_cluster_waits_for_its_settle() {
        // The ticker's park condition (A2): idle pad → no work; a lifted tap →
        // work until the settle finalises it → no work again. A ticker that
        // parked while a cluster waited would never finalise the tap (mute
        // would die); one that never parked is the old 42-wakeups/s.
        let mut r = PalmAwareRecognizer::new();
        assert!(!r.needs_tick(), "fresh recogniser has nothing to tick");
        let c = |id: i32, x: f64| RawContact { id, x, y: 0.5, excluded: false };
        r.feed(0, &[c(1, 0.4), c(2, 0.5), c(3, 0.6)]);
        assert!(!r.needs_tick(), "fingers still down: nothing deferred yet");
        r.feed(60, &[]); // lift → the tap cluster opens, deferred to the tick
        assert!(r.needs_tick(), "a lifted tap must keep the ticker awake");
        assert!(r.tick(100).is_none(), "not settled yet (TAP_SETTLE_MS)");
        assert!(r.needs_tick());
        let ev = r.tick(60 + TAP_SETTLE_MS + 1);
        assert_eq!(ev.map(|e| (e.kind, e.fingers)), Some((GestureKind::Tap, 3)));
        assert!(!r.needs_tick(), "finalised → the ticker may park again");
    }

    #[test]
    fn sequential_single_touches_coalesce_into_one_three_finger_tap() {
        let evs = palm_events(&[
            (0, vec![rc(1, 0.40, 0.5)]),   // finger A lands
            (50, vec![]),                  // A lifts
            (75, vec![rc(2, 0.50, 0.5)]),  // B lands (25 ms later — same cluster)
            (130, vec![]),                 // B lifts
            (155, vec![rc(3, 0.60, 0.5)]), // C lands
            (210, vec![]),                 // C lifts
        ]);
        assert_eq!(
            evs,
            vec![GestureEvent { kind: GestureKind::Tap, fingers: 3 }],
            "three sequential single touches must coalesce into ONE 3-finger tap",
        );
    }

    /// Two distinct 1-finger taps far apart do NOT coalesce into a 2-finger tap
    /// (a real pause resets the cluster) — each is its own (ignored) 1-finger tap.
    #[test]
    fn distinct_taps_after_a_pause_do_not_coalesce() {
        let evs = palm_events(&[
            (0, vec![rc(1, 0.4, 0.5)]),
            (50, vec![]),
            (900, vec![rc(2, 0.6, 0.5)]), // ≫ TAP_SETTLE_MS later → separate cluster
            (950, vec![]),
        ]);
        assert_eq!(
            evs,
            vec![
                GestureEvent { kind: GestureKind::Tap, fingers: 1 },
                GestureEvent { kind: GestureKind::Tap, fingers: 1 },
            ],
        );
    }

    /// A held 3-finger chord is NOT a tap — its overlap window is the hold.
    #[test]
    fn palm_rec_held_chord_is_not_a_tap() {
        let f = |t: u64| (t, vec![rc(1, 0.4, 0.5), rc(2, 0.5, 0.5), rc(3, 0.6, 0.5)]);
        let evs = palm_events(&[f(0), f(200), f(400), (450, vec![])]);
        assert!(evs.is_empty(), "a 400 ms chord must not read as a tap: {evs:?}");
    }

    /// A single physical tap whose contacts FLICKER on lift (touching → gone →
    /// touching → gone within a few frames) must fire the mute toggle ONCE, not
    /// twice — the reported "unmutes then instantly re-mutes" bug.
    #[test]
    fn palm_rec_flickering_lift_taps_once_not_twice() {
        let all = || vec![rc(1, 0.4, 0.5), rc(2, 0.5, 0.5), rc(3, 0.6, 0.5)];
        let evs = palm_events(&[
            (0, all()),
            (100, all()),
            (150, vec![]),  // lift → Tap #1
            (170, all()),   // flicker: contacts re-register …
            (185, all()),   // … for > TAP_MIN_MS (a valid second tap on its own)
            (200, vec![]),  // lift again → suppressed by the refractory
        ]);
        assert_eq!(
            evs,
            vec![GestureEvent { kind: GestureKind::Tap, fingers: 3 }],
            "a flickering lift must toggle mute exactly once",
        );
    }

    /// Two GENUINE 3-finger taps far enough apart both fire — the settle
    /// coalescing collapses one tap's sub-touches, not two distinct taps.
    #[test]
    fn palm_rec_two_genuine_taps_both_fire() {
        let all = || vec![rc(1, 0.4, 0.5), rc(2, 0.5, 0.5), rc(3, 0.6, 0.5)];
        let evs = palm_events(&[
            (0, all()),
            (100, all()),
            (150, vec![]), // Tap #1
            (1100, all()), // a clearly separate tap (deliberate re-taps are ≥ ~1.1 s)
            (1200, all()),
            (1250, vec![]), // Tap #2 — its own cluster (≫ TAP_SETTLE_MS after #1)
        ]);
        assert_eq!(
            evs,
            vec![
                GestureEvent { kind: GestureKind::Tap, fingers: 3 },
                GestureEvent { kind: GestureKind::Tap, fingers: 3 },
            ],
        );
    }


    #[test]
    fn active_fingers_excludes_parked_palm() {
        // The scroll-consume window arms on ACTIVE fingers: heel + 2 fingers
        // must not reach 3 (it would swallow the user's legitimate scroll).
        let mut r = PalmAwareRecognizer::new();
        let palm = rc(9, 0.08, 0.9);
        r.feed(0, &[palm]);
        r.feed(800, &[palm]);
        r.feed(1000, &[palm, rc(1, 0.6, 0.8), rc(2, 0.7, 0.8)]);
        assert_eq!(r.active_fingers(), 2);
        // …while 3 real fingers (fresh, moving) do arm.
        let mut r2 = PalmAwareRecognizer::new();
        r2.feed(0, &[rc(1, 0.4, 0.8), rc(2, 0.5, 0.8), rc(3, 0.6, 0.8)]);
        assert_eq!(r2.active_fingers(), 3);
    }

    #[test]
    fn four_finger_tap_reads_four_and_still_mutes() {
        // map_action fires on fingers >= cfg (a sloppy 4th finger must not
        // silently disable mute).
        let evs = palm_events(&[
            (0, vec![rc(1, 0.3, 0.5), rc(2, 0.4, 0.5), rc(3, 0.5, 0.5), rc(4, 0.6, 0.5)]),
            (80, vec![]),
        ]);
        assert_eq!(evs, vec![GestureEvent { kind: GestureKind::Tap, fingers: 4 }]);
        let cfg = GestureConfig { enabled: true, ..Default::default() };
        assert_eq!(map_action(&evs[0], &cfg), Some(GestureAction::MuteToggle));
    }

    #[test]
    fn one_finger_dragging_far_is_neither_tap_nor_swipe() {
        // A single finger travelling far: swipe needs ≥2 coherent movers, and
        // its drift exceeds the tap tolerance → the gesture is silently dropped
        // (normal pointer/drag use must never emit anything).
        let evs = palm_events(&[
            (0, vec![rc(1, 0.5, 0.8)]),
            (60, vec![rc(1, 0.5, 0.5)]),
            (120, vec![rc(1, 0.5, 0.2)]),
            (150, vec![]),
        ]);
        assert_eq!(evs, vec![]);
    }

    #[test]
    fn carried_tap_emits_from_feed_when_the_tick_missed_its_slot() {
        // Belt-and-braces path: the cluster has settled but the async ticker
        // hasn't fired — a NEW contact id arriving via feed must finalise the
        // old cluster (returning its tap) instead of merging into it.
        let mut r = PalmAwareRecognizer::new();
        r.feed(0, &[rc(1, 0.4, 0.5), rc(2, 0.5, 0.5), rc(3, 0.6, 0.5)]);
        r.feed(80, &[]); // tap lifts → cluster opens
        // No tick. A fresh gesture starts well past the settle window:
        let carried = r.feed(80 + TAP_SETTLE_MS + 50, &[rc(9, 0.2, 0.2)]);
        assert_eq!(carried, Some(GestureEvent { kind: GestureKind::Tap, fingers: 3 }));
        // The old tracks are gone — the new touch settles as its own 1-finger tap.
        r.feed(300, &[]);
        let next = r.tick(300 + TAP_SETTLE_MS + 10);
        assert_eq!(next, Some(GestureEvent { kind: GestureKind::Tap, fingers: 1 }));
    }

    #[test]
    fn tick_respects_the_settle_window_and_fires_exactly_once() {
        let mut r = PalmAwareRecognizer::new();
        r.feed(0, &[rc(1, 0.4, 0.5), rc(2, 0.5, 0.5), rc(3, 0.6, 0.5)]);
        r.feed(80, &[]);
        // Inside the settle window → not yet.
        assert_eq!(r.tick(80 + TAP_SETTLE_MS - 1), None);
        // Past it → the coalesced tap, exactly once.
        assert_eq!(
            r.tick(80 + TAP_SETTLE_MS),
            Some(GestureEvent { kind: GestureKind::Tap, fingers: 3 })
        );
        assert_eq!(r.tick(80 + TAP_SETTLE_MS + 200), None);
    }

    #[test]
    fn decisive_swipe_emits_in_flight_and_the_lift_is_consumed() {
        // v0.110.0 INVERTS the old "emit only at lift" pin: a decisive
        // ≥ 3-finger motion emits while still touching (that's the latency
        // win), and the lift frame — which would re-qualify in decide_swipe —
        // must then emit NOTHING (the double-emit guard).
        let mut r = PalmAwareRecognizer::new();
        assert_eq!(r.feed(0, &[rc(1, 0.4, 0.8), rc(2, 0.5, 0.8), rc(3, 0.6, 0.8)]), None);
        // Fingers moved well past the early bar and are still touching → emit NOW.
        assert_eq!(
            r.feed(100, &[rc(1, 0.4, 0.4), rc(2, 0.5, 0.4), rc(3, 0.6, 0.4)]),
            Some(GestureEvent { kind: GestureKind::SwipeUp, fingers: 3 })
        );
        // The lift is consumed — no second event.
        assert_eq!(r.feed(150, &[]), None);
    }

    #[test]
    fn a_reused_id_is_a_new_finger_not_the_old_palm() {
        // A palm-marked contact lifts; later the driver hands its id to an
        // ordinary finger of a 3-finger swipe. All three must count.
        let palm = RawContact { id: 1, x: 0.5, y: 0.95, excluded: true };
        let mut r = PalmAwareRecognizer::new();
        assert_eq!(r.feed(0, &[palm]), None);
        assert_eq!(r.feed(50, &[]), None);
        let mut got = Vec::new();
        for (t, fr) in swipe_frames(1_000, 0.8, 0.4, &[]) {
            got.extend(r.feed(t, &fr));
        }
        assert_eq!(got, vec![GestureEvent { kind: GestureKind::SwipeUp, fingers: 3 }]);
    }

    #[test]
    fn a_reused_id_starts_from_where_it_lands() {
        // Finger 1 taps bottom-left while finger 9 keeps moving the cursor (the
        // tap cluster stays open, so the lifted track is still listed). Then a
        // 3-finger swipe reuses id 1 at the top: its travel must be measured
        // from the new landing point, or the three vectors point apart.
        let mut r = PalmAwareRecognizer::new();
        let mover = |y: f64| rc(9, 0.9, y);
        r.feed(0, &[mover(0.10), rc(1, 0.1, 0.9)]);
        r.feed(40, &[mover(0.14)]);
        r.feed(80, &[mover(0.18)]);
        r.feed(120, &[]);
        // The settle ticker has not run yet when the swipe lands.
        let mut got = Vec::new();
        for (i, y) in [0.30, 0.45, 0.60, 0.75].iter().enumerate() {
            let t = 400 + 30 * i as u64;
            got.extend(r.feed(t, &[rc(1, 0.4, *y), rc(2, 0.5, *y), rc(3, 0.6, *y)]));
        }
        got.extend(r.feed(600, &[]));
        assert!(
            got.contains(&GestureEvent { kind: GestureKind::SwipeDown, fingers: 3 }),
            "got {got:?}"
        );
    }

    #[test]
    fn a_swipe_whose_fingers_end_as_palms_does_not_swallow_the_next_one() {
        let mut r = PalmAwareRecognizer::new();
        r.feed(0, &[rc(1, 0.4, 0.8), rc(2, 0.5, 0.8), rc(3, 0.6, 0.8)]);
        assert!(r.feed(100, &[rc(1, 0.4, 0.4), rc(2, 0.5, 0.4), rc(3, 0.6, 0.4)]).is_some());
        // The fingers flatten on the way off and are judged palms, then lift.
        let flat = |id, x| RawContact { id, x, y: 0.4, excluded: true };
        r.feed(120, &[flat(1, 0.4), flat(2, 0.5), flat(3, 0.6)]);
        r.feed(140, &[]);
        // The next swipe (fresh ids) fires in flight like any other.
        r.feed(1_000, &[rc(4, 0.4, 0.8), rc(5, 0.5, 0.8), rc(6, 0.6, 0.8)]);
        assert_eq!(
            r.feed(1_100, &[rc(4, 0.4, 0.4), rc(5, 0.5, 0.4), rc(6, 0.6, 0.4)]),
            Some(GestureEvent { kind: GestureKind::SwipeUp, fingers: 3 })
        );
    }

    #[test]
    fn swipe_down_with_resting_palm_reads_three_fingers() {
        // Mirror of the SwipeUp+palm case for the down direction (volume down).
        let palm = rc(9, 0.08, 0.9);
        let mut frames: Vec<(u64, Vec<RawContact>)> =
            vec![(0, vec![palm]), (800, vec![palm])];
        frames.extend(swipe_frames(1000, 0.3, 0.8, &[palm]));
        let evs = palm_events(&frames);
        assert_eq!(evs, vec![GestureEvent { kind: GestureKind::SwipeDown, fingers: 3 }]);
    }

    // ── Tip-tap ──────────────────────────────────────────────────────────

    #[allow(dead_code)]
    fn c(x: f64) -> Contact {
        Contact { x, y: 0.5 }
    }

    fn tiptap_events(frames: &[(u64, Vec<Contact>)]) -> Vec<GestureKind> {
        let mut r = TipTapRecognizer::new();
        frames.iter().filter_map(|(t, cs)| r.feed(*t, cs)).collect()
    }

    // One resting finger at a given height.
    fn rest_one() -> Vec<Contact> {
        vec![Contact { x: 0.48, y: 0.5 }]
    }
    // Rest finger + a tap finger at `tap_x`.
    fn rest_tap(tap_x: f64) -> Vec<Contact> {
        vec![Contact { x: 0.48, y: 0.5 }, Contact { x: tap_x, y: 0.5 }]
    }

    #[test]
    fn tiptap_rest_then_tap_right() {
        // One finger rests; a second taps to its RIGHT (0.68) for ~60 ms → next.
        let evs = tiptap_events(&[
            (0, rest_one()),
            (100, rest_one()), // settled ≥ REST_MIN_MS
            (150, rest_tap(0.68)), // TapDown
            (210, rest_one()),     // tap lifted (rest remains) → TapReleasing
            (300, rest_one()),     // confirmed → emit
            (400, vec![]),
        ]);
        assert_eq!(evs, vec![GestureKind::TipTapRight]);
    }

    #[test]
    fn tiptap_rest_then_tap_left() {
        // A second finger taps to the LEFT of the rest (0.28) → previous.
        let evs = tiptap_events(&[
            (0, rest_one()),
            (100, rest_one()),
            (150, rest_tap(0.28)),
            (210, rest_one()),
            (300, rest_one()),
            (400, vec![]),
        ]);
        assert_eq!(evs, vec![GestureKind::TipTapLeft]);
    }

    #[test]
    fn tiptap_tap_on_top_of_the_rest_is_ambiguous() {
        // A tap landing right on the rest finger has no clear direction.
        let evs = tiptap_events(&[
            (0, rest_one()),
            (100, rest_one()),
            (150, rest_tap(0.49)), // dx 0.01 < MIN_SEP
            (210, rest_one()),
            (300, rest_one()),
            (400, vec![]),
        ]);
        assert!(evs.is_empty(), "an on-top tap must not fire");
    }

    #[test]
    fn tiptap_chains_while_the_rest_stays_down() {
        // Human-speed chaining: the rest finger stays down and a second taps
        // again. The confirm is a 1-contact frame (not a full lift), and the
        // carried rest-settle time lets the next tap fire without re-settling.
        let evs = tiptap_events(&[
            (0, rest_one()),
            (100, rest_one()),
            (150, rest_tap(0.68)), // TapDown
            (210, rest_one()),     // TapReleasing
            (260, rest_one()),     // confirmed → emit #1 (Right)
            (520, rest_tap(0.28)), // TapDown (rest still settled)
            (580, rest_one()),     // TapReleasing
            (640, rest_one()),     // emit #2 (Left) — > EMIT_GAP_MS after #1
            (800, vec![]),
        ]);
        assert_eq!(evs, vec![GestureKind::TipTapRight, GestureKind::TipTapLeft]);
    }

    #[test]
    fn tiptap_rapid_deliberate_chaining_is_not_swallowed() {
        // Two deliberate taps ~250 ms apart must BOTH fire.
        let evs = tiptap_events(&[
            (0, rest_one()),
            (100, rest_one()),
            (150, rest_tap(0.68)),
            (210, rest_one()),
            (250, rest_one()), // emit #1
            (410, rest_tap(0.68)),
            (470, rest_one()),
            (500, rest_one()), // emit #2 — 250 ms after #1
            (600, vec![]),
        ]);
        assert_eq!(evs, vec![GestureKind::TipTapRight, GestureKind::TipTapRight]);
    }

    #[test]
    fn tiptap_midhold_flicker_does_not_double_fire() {
        // The tap contact briefly drops out mid-hold (a MultitouchSupport state
        // flicker) then returns before the REAL lift. The deferred lift-confirm
        // fires exactly ONCE — no jump-two-tabs.
        let evs = tiptap_events(&[
            (0, rest_one()),
            (100, rest_one()),
            (150, rest_tap(0.68)), // TapDown
            (200, rest_one()),     // flicker: tap gone one frame → TapReleasing
            (210, rest_tap(0.68)), // tap back → flicker, not a lift → TapDown
            (420, rest_one()),     // the real lift → TapReleasing
            (500, rest_one()),     // confirmed → single emit
            (600, vec![]),
        ]);
        assert_eq!(evs, vec![GestureKind::TipTapRight]);
    }

    #[test]
    fn tiptap_bounce_fires_at_most_once() {
        // The tap's lift "bounces": the contact re-appears for a frame right
        // after emitting. The emit refractory must swallow it.
        let evs = tiptap_events(&[
            (0, rest_one()),
            (100, rest_one()),
            (150, rest_tap(0.68)),
            (210, rest_one()),     // TapReleasing
            (250, rest_one()),     // emit
            (270, rest_tap(0.68)), // bounce re-contact 20 ms later → TapDown
            (300, rest_one()),     // its lift is within the 200 ms refractory
            (400, vec![]),
        ]);
        assert_eq!(evs, vec![GestureKind::TipTapRight]);
    }

    #[test]
    fn tiptap_recovers_after_a_rejected_attempt_without_full_lift() {
        // A two-finger scroll/swipe poisons; falling back to the resting finger
        // and re-settling must re-arm (no need to lift everything).
        let evs = tiptap_events(&[
            (0, rest_one()),
            (10, rest_tap(0.68)), // 2nd landed within settle → poisoned
            (200, rest_tap(0.68)),
            (250, rest_one()), // back to the rest → recovering
            (400, rest_one()), // settled ≥ REST_MIN_MS
            (450, rest_tap(0.68)),
            (510, rest_one()),
            (560, rest_one()), // valid tap → emit
            (700, vec![]),
        ]);
        assert_eq!(evs, vec![GestureKind::TipTapRight]);
    }

    #[test]
    fn tiptap_tolerates_an_angled_hand() {
        // The tap lands noticeably HIGHER than the rest finger (Δy = 0.28) — a
        // natural angled-hand tip-tap; must fire.
        let ok = tiptap_events(&[
            (0, rest_one()),
            (100, rest_one()),
            (150, vec![
                Contact { x: 0.48, y: 0.5 },
                Contact { x: 0.68, y: 0.22 }, // Δy 0.28 from the rest
            ]),
            (210, rest_one()),
            (300, rest_one()),
            (400, vec![]),
        ]);
        assert_eq!(ok, vec![GestureKind::TipTapRight]);
        // …but a wildly different height (Δy = 0.70) is no tip-tap posture.
        let too_high = tiptap_events(&[
            (0, rest_one()),
            (100, rest_one()),
            (150, vec![
                Contact { x: 0.48, y: 0.5 },
                Contact { x: 0.68, y: 1.20 }, // Δy 0.70 from the rest
            ]),
            (210, rest_one()),
            (300, rest_one()),
            (400, vec![]),
        ]);
        assert!(too_high.is_empty());
    }

    #[test]
    fn tiptap_rejects_two_fingers_landing_together_scroll_guard() {
        // The second finger lands before the rest settled → a scroll, not a tap.
        let evs = tiptap_events(&[
            (0, rest_one()),
            (30, rest_tap(0.68)), // 30 ms < REST_MIN_MS
            (90, rest_one()),
            (150, vec![]),
        ]);
        assert!(evs.is_empty());
        // Two fingers landing at once (a scroll/swipe start) never fires either.
        let evs = tiptap_events(&[
            (0, rest_tap(0.68)),
            (60, rest_tap(0.68)),
            (120, vec![]),
        ]);
        assert!(evs.is_empty());
    }

    #[test]
    fn tiptap_rejects_movement_and_overstay() {
        // Both glide (a two-finger scroll/swipe) → the rest finger moves →
        // poisoned.
        let scroll = tiptap_events(&[
            (0, rest_one()),
            (100, rest_one()),
            (150, rest_tap(0.68)),
            (200, vec![
                Contact { x: 0.48, y: 0.30 }, // rest moved up 0.20
                Contact { x: 0.68, y: 0.30 },
            ]),
            (260, rest_one()),
            (300, vec![]),
        ]);
        assert!(scroll.is_empty());
        // The tap finger overstays the tap window (a two-finger rest).
        let hold = tiptap_events(&[
            (0, rest_one()),
            (100, rest_one()),
            (150, rest_tap(0.68)),
            (600, rest_tap(0.68)), // > TAP_MAX_MS
            (700, rest_one()),
            (800, vec![]),
        ]);
        assert!(hold.is_empty());
    }

    #[test]
    fn tiptap_no_emit_when_the_rest_finger_lifts_instead() {
        // During the hold the REST finger lifts (only the tap remains) →
        // ambiguous, nothing fires.
        let evs = tiptap_events(&[
            (0, rest_one()),
            (100, rest_one()),
            (150, rest_tap(0.68)),
            (210, vec![Contact { x: 0.68, y: 0.5 }]), // the rest is gone, tap remains
            (300, vec![]),
        ]);
        assert!(evs.is_empty());
    }

    #[test]
    fn tiptap_single_finger_rest_alone_never_fires() {
        // Just one resting finger with no tap — normal cursor use must never be
        // read as a tip-tap.
        let evs = tiptap_events(&[
            (0, rest_one()),
            (100, rest_one()),
            (200, rest_one()),
            (260, vec![]),
        ]);
        assert!(evs.is_empty());
    }

    #[test]
    fn tiptap_direction_edges() {
        let rest = Contact { x: 0.48, y: 0.5 };
        assert_eq!(
            tiptap_direction(rest, Contact { x: 0.70, y: 0.5 }),
            Some(GestureKind::TipTapRight)
        );
        assert_eq!(
            tiptap_direction(rest, Contact { x: 0.26, y: 0.5 }),
            Some(GestureKind::TipTapLeft)
        );
        // On top of the rest finger → None.
        assert_eq!(tiptap_direction(rest, Contact { x: 0.49, y: 0.5 }), None);
        // Δx 0.04: the two contact patches overlap — no reliable direction.
        assert_eq!(tiptap_direction(rest, Contact { x: 0.52, y: 0.5 }), None);
        // Too far away → None.
        assert_eq!(tiptap_direction(rest, Contact { x: 0.98, y: 0.5 }), None);
        // Too high (Δy 0.60 > the 0.40 limit) → None.
        assert_eq!(tiptap_direction(rest, Contact { x: 0.70, y: 1.10 }), None);
        // Δy 0.50: allowed under the old 0.55 limit, rejected now — that band
        // is where a thumb parked at the bottom edge met an index finger
        // tapping mid-pad, i.e. plain thumb-anchored clicking.
        assert_eq!(tiptap_direction(rest, Contact { x: 0.70, y: 1.00 }), None);
    }

    #[test]
    fn tiptap_rejects_a_slow_two_finger_scroll() {
        // THE everyday false positive (and the one BetterTouchTool's own forum
        // reports): the two fingers of a scroll land staggered, so the rest
        // settles and the second finger reads as a tap — then both glide. Each
        // frame moves 0.02, well under the per-frame bar, so the pre-v0.167.0
        // frame-to-frame guard passed the whole scroll through and emitted a
        // tab switch on lift. Cumulatively the rest travels 0.12.
        let mut frames: Vec<(u64, Vec<Contact>)> = vec![
            (0, vec![Contact { x: 0.40, y: 0.50 }]),
            (100, vec![Contact { x: 0.40, y: 0.50 }]), // settled
            (150, vec![Contact { x: 0.40, y: 0.50 }, Contact { x: 0.60, y: 0.50 }]),
        ];
        for i in 1..=6 {
            let dy = 0.02 * i as f64;
            frames.push((
                150 + i * 20,
                vec![
                    Contact { x: 0.40, y: 0.50 - dy },
                    Contact { x: 0.60, y: 0.50 - dy },
                ],
            ));
        }
        frames.push((290, vec![Contact { x: 0.40, y: 0.38 }])); // one lifts
        frames.push((310, vec![]));
        assert_eq!(tiptap_events(&frames), vec![], "a slow two-finger scroll is not a tip-tap");
    }

    #[test]
    fn tiptap_rejects_a_dragging_tap_finger() {
        // Thumb parked stone-still, index finger drags across the pad (moving
        // the cursor / selecting text) and lifts inside the tap window. Only
        // the RESTING finger used to be movement-checked, so this fired a tab
        // switch on every drag — the thumb-anchored posture the one-finger
        // rest is known to be exposed to.
        let thumb = Contact { x: 0.30, y: 0.80 };
        let frames: Vec<(u64, Vec<Contact>)> = vec![
            (0, vec![thumb]),
            (100, vec![thumb]), // settled
            (150, vec![thumb, Contact { x: 0.50, y: 0.75 }]),
            (180, vec![thumb, Contact { x: 0.56, y: 0.75 }]),
            (210, vec![thumb, Contact { x: 0.62, y: 0.75 }]),
            (240, vec![thumb, Contact { x: 0.68, y: 0.75 }]), // dragged 0.18
            (270, vec![thumb]),
            (300, vec![thumb]),
            (360, vec![]),
        ];
        assert_eq!(tiptap_events(&frames), vec![], "a drag is not a tap");
    }

    #[test]
    fn tiptap_ignores_a_simultaneous_two_finger_lift() {
        // Rest and tap vanish in the SAME frame — a plain two-finger tap (the
        // macOS secondary click), indistinguishable after the fact from a
        // tip-tap whose fixed finger did not stay fixed.
        let evs = tiptap_events(&[
            (0, rest_one()),
            (100, rest_one()),
            (150, rest_tap(0.68)),
            (200, vec![]), // both gone at once
            (300, vec![]),
        ]);
        assert!(evs.is_empty(), "a two-finger tap must not switch tabs");
    }

    #[test]
    fn tiptap_tolerates_natural_jitter() {
        // The counter-check to the two guards above: a REAL tip-tap is never
        // pixel-perfect — the resting finger breathes and the tapping fingertip
        // rolls a little as it flattens. Both stay inside their budgets, so it
        // must still fire (the guards block travel, not the user).
        let evs = tiptap_events(&[
            (0, vec![Contact { x: 0.480, y: 0.500 }]),
            (60, vec![Contact { x: 0.487, y: 0.494 }]),
            (120, vec![Contact { x: 0.475, y: 0.508 }]),
            (
                160,
                vec![Contact { x: 0.482, y: 0.503 }, Contact { x: 0.680, y: 0.520 }],
            ),
            (
                200,
                vec![Contact { x: 0.478, y: 0.497 }, Contact { x: 0.700, y: 0.545 }],
            ),
            (240, vec![Contact { x: 0.484, y: 0.505 }]),
            (280, vec![Contact { x: 0.479, y: 0.499 }]),
            (400, vec![]),
        ]);
        assert_eq!(evs, vec![GestureKind::TipTapRight]);
    }


    #[test]
    fn bundled_tab_shortcuts_json_parses_and_routes() {
        let map = parse_tab_map(TAB_SHORTCUTS_JSON).expect("bundled tab_shortcuts.json must parse");
        assert!(!map.apps.is_empty());
        // Every entry has sane chords.
        for e in &map.apps {
            for c in [&e.next, &e.prev] {
                let named = matches!(c.key.as_str(), "tab" | "left" | "right");
                assert!(named || c.key.chars().count() == 1, "bad key {:?} for {}", c.key, e.prefix);
                assert!(!c.mods.is_empty(), "chord without modifiers for {}", e.prefix);
                for m in &c.mods {
                    assert!(matches!(m.as_str(), "cmd" | "shift" | "ctrl" | "alt"), "bad mod {m}");
                }
            }
        }
        let chord = |b: &str, next: bool| {
            let (n, p) = tab_chords_for(&map, b);
            if next { n.clone() } else { p.clone() }
        };
        // iTerm2: Ctrl+Tab is its MRU cycle → the map must use ⌘→/⌘← instead.
        assert_eq!(chord("com.googlecode.iterm2", true).key, "right");
        assert_eq!(chord("com.googlecode.iterm2", true).mods, vec!["cmd"]);
        assert_eq!(chord("com.googlecode.iterm2", false).key, "left");
        // VS Code family → ⌘⌥ arrows.
        for b in ["com.microsoft.VSCode", "com.todesktop.230313mzl4w4u92", "com.sublimetext.4"] {
            let c = chord(b, true);
            assert_eq!(c.key, "right", "{b}");
            assert!(c.mods.contains(&"alt".to_string()), "{b}");
        }
        // JetBrains family + Xcode → layout-aware brackets.
        for b in ["com.jetbrains.intellij", "com.jetbrains.pycharm", "com.google.android.studio", "com.apple.dt.Xcode"] {
            assert_eq!(chord(b, true).key, "]", "{b}");
            assert_eq!(chord(b, false).key, "[", "{b}");
        }
        // Unknown apps → the system-standard Ctrl+Tab default.
        let (n, p) = tab_chords_for(&map, "com.unknown.app");
        assert_eq!((n.key.as_str(), p.key.as_str()), ("tab", "tab"));
        assert!(n.mods.contains(&"ctrl".to_string()) && p.mods.contains(&"shift".to_string()));
    }

    #[test]
    fn user_tab_map_overrides_built_in() {
        let built_in = parse_tab_map(TAB_SHORTCUTS_JSON).unwrap();
        let user = parse_tab_map(
            r#"{ "apps": [ { "prefix": "com.googlecode.iterm2",
                 "next": { "key": "]", "mods": ["cmd", "shift"] },
                 "prev": { "key": "[", "mods": ["cmd", "shift"] } } ],
                 "default": { "next": { "key": "tab", "mods": ["ctrl"] },
                              "prev": { "key": "tab", "mods": ["ctrl", "shift"] } } }"#,
        )
        .unwrap();
        let merged = merge_tab_maps(built_in, Some(user));
        // The user's iTerm2 entry is found FIRST (overrides the bundled one).
        let (n, _) = tab_chords_for(&merged, "com.googlecode.iterm2");
        assert_eq!(n.key, "]");
        // Bundled entries still resolve for other apps.
        let (n2, _) = tab_chords_for(&merged, "com.jetbrains.idea");
        assert_eq!(n2.key, "]");
    }

    #[test]
    #[cfg(target_os = "macos")]
    fn key_for_char_resolves_brackets_on_the_current_layout() {
        // Live layout query (TIS) — headless CI may yield None; on a real
        // session both brackets must resolve to a sane keycode. On a German
        // layout ] is ⌥6 → the extra flags must include Alt.
        for ch in [']', '['] {
            if let Some((code, flags)) = key_for_char(ch) {
                assert!(code < 128, "keycode for {ch:?} out of range: {code}");
                eprintln!("key_for_char({ch:?}) → keycode {code}, extra flags {flags:#x}");
            } else {
                eprintln!("key_for_char({ch:?}) → None");
            }
        }
    }

    #[test]
    fn tiptap_map_action_gated_by_config() {
        let mut cfg = GestureConfig { enabled: true, tiptap: true, ..Default::default() };
        let left = GestureEvent { kind: GestureKind::TipTapLeft, fingers: 2 };
        let right = GestureEvent { kind: GestureKind::TipTapRight, fingers: 2 };
        assert_eq!(map_action(&left, &cfg), Some(GestureAction::PrevTab));
        assert_eq!(map_action(&right, &cfg), Some(GestureAction::NextTab));
        cfg.tiptap = false;
        assert_eq!(map_action(&left, &cfg), None);
        cfg.tiptap = true;
        cfg.enabled = false;
        assert_eq!(map_action(&right, &cfg), None);
    }

    #[test]
    fn classify_swipe_directions_and_threshold() {
        assert_eq!(classify_swipe(0.0, -0.3, 0.12), Some(GestureKind::SwipeUp));
        assert_eq!(classify_swipe(0.0, 0.3, 0.12), Some(GestureKind::SwipeDown));
        assert_eq!(classify_swipe(-0.3, 0.0, 0.12), Some(GestureKind::SwipeLeft));
        assert_eq!(classify_swipe(0.3, 0.0, 0.12), Some(GestureKind::SwipeRight));
        // dominant axis wins
        assert_eq!(classify_swipe(0.1, -0.3, 0.12), Some(GestureKind::SwipeUp));
        // below threshold → nothing
        assert_eq!(classify_swipe(0.05, 0.05, 0.12), None);
    }

    #[test]
    fn map_action_respects_config_and_fingers() {
        let on = GestureConfig { enabled: true, tiptap: true, ..Default::default() };
        let off = GestureConfig { enabled: false, ..on };
        let up = GestureEvent { kind: GestureKind::SwipeUp, fingers: 3 };
        let tap = GestureEvent { kind: GestureKind::Tap, fingers: 3 };
        let two = GestureEvent { kind: GestureKind::SwipeUp, fingers: 2 };
        let left = GestureEvent { kind: GestureKind::SwipeLeft, fingers: 3 };
        assert_eq!(map_action(&up, &on), Some(GestureAction::VolumeUp));
        assert_eq!(map_action(&tap, &on), Some(GestureAction::MuteToggle));
        assert_eq!(map_action(&up, &off), None); // disabled
        assert_eq!(map_action(&two, &on), None); // wrong finger count
        assert_eq!(map_action(&left, &on), None); // unbound direction
    }

    #[test]
    fn map_action_per_gesture_switches() {
        // Each switch kills exactly its own gesture family, nothing else.
        let base = GestureConfig { enabled: true, tiptap: true, ..Default::default() };
        let up = GestureEvent { kind: GestureKind::SwipeUp, fingers: 3 };
        let down = GestureEvent { kind: GestureKind::SwipeDown, fingers: 3 };
        let tap = GestureEvent { kind: GestureKind::Tap, fingers: 3 };
        let right = GestureEvent { kind: GestureKind::TipTapRight, fingers: 2 };

        let no_volume = GestureConfig { volume: false, ..base };
        assert_eq!(map_action(&up, &no_volume), None);
        assert_eq!(map_action(&down, &no_volume), None);
        assert_eq!(map_action(&tap, &no_volume), Some(GestureAction::MuteToggle));
        assert_eq!(map_action(&right, &no_volume), Some(GestureAction::NextTab));

        let no_mute = GestureConfig { mute: false, ..base };
        assert_eq!(map_action(&tap, &no_mute), None);
        assert_eq!(map_action(&up, &no_mute), Some(GestureAction::VolumeUp));
        assert_eq!(map_action(&right, &no_mute), Some(GestureAction::NextTab));
    }

    #[test]
    fn a_config_gated_drop_is_named_never_silent() {
        // The 2026-09-04 field lesson: `gestures.mute` sat false in the DB
        // and every recognised 3-finger tap vanished between "recognised"
        // and "dispatch" with NO log line — the typing guard logs its
        // vetoes, the config gate didn't. `config_drop_reason` names the
        // responsible switch, and ONLY for gestures that would otherwise
        // have dispatched (a 1-finger tap is constant noise, not a drop).
        let base = GestureConfig { enabled: true, tiptap: true, ..Default::default() };
        let tap3 = GestureEvent { kind: GestureKind::Tap, fingers: 3 };
        let tap1 = GestureEvent { kind: GestureKind::Tap, fingers: 1 };
        let up = GestureEvent { kind: GestureKind::SwipeUp, fingers: 3 };
        let right = GestureEvent { kind: GestureKind::TipTapRight, fingers: 2 };

        let no_mute = GestureConfig { mute: false, ..base };
        assert_eq!(config_drop_reason(&tap3, &no_mute), Some("gestures.mute is off"));
        // Would never dispatch anyway → not a config drop, no log noise.
        assert_eq!(config_drop_reason(&tap1, &no_mute), None);
        // Dispatched fine → nothing dropped.
        assert_eq!(config_drop_reason(&tap3, &base), None);
        assert_eq!(config_drop_reason(&up, &no_mute), None);

        let no_volume = GestureConfig { volume: false, ..base };
        assert_eq!(config_drop_reason(&up, &no_volume), Some("gestures.volume is off"));
        let no_tiptap = GestureConfig { tiptap: false, ..base };
        assert_eq!(config_drop_reason(&right, &no_tiptap), Some("gestures.tiptap is off"));
        // Master switch off = the whole source never runs; the reason helper
        // stays quiet rather than blaming an individual gesture switch.
        let disabled = GestureConfig { enabled: false, ..base };
        assert_eq!(config_drop_reason(&tap3, &disabled), None);
    }

    #[test]
    fn gesture_config_missing_new_fields_defaults_on() {
        // A pre-v0.109.0 frontend payload (no typing_guard/volume/mute keys)
        // must deserialise with all three ON — never silently disable guards.
        let cfg: GestureConfig = serde_json::from_str(
            r#"{"enabled":true,"fingers":3,"volume_step":5,"tiptap":false}"#,
        )
        .unwrap();
        assert!(cfg.typing_guard);
        assert!(cfg.volume);
        assert!(cfg.mute);
    }

    #[test]
    fn tiptap_slow_drift_then_tap_does_not_fire() {
        // The v0.109.0 misfire: a thumb mousing SLOWLY (0.02/frame — under the
        // per-frame movement bar) covers 0.18 of the pad, then a second finger
        // grazes the pad. Frame-to-frame checks read the mover as a settled
        // rest and fired a tab switch; the cumulative anchor re-arms the
        // settle timer, so the graze right after motion must NOT emit.
        let drift: Vec<(u64, Vec<Contact>)> = (0..10)
            .map(|i| (i * 20, vec![Contact { x: 0.30 + 0.02 * i as f64, y: 0.5 }]))
            .collect();
        let mut frames = drift;
        frames.push((200, vec![Contact { x: 0.48, y: 0.5 }, Contact { x: 0.68, y: 0.5 }]));
        frames.push((260, vec![Contact { x: 0.48, y: 0.5 }]));
        frames.push((300, vec![Contact { x: 0.48, y: 0.5 }]));
        frames.push((340, vec![]));
        assert_eq!(tiptap_events(&frames), vec![], "tap right after slow motion must not fire");
    }

    #[test]
    fn tiptap_fires_once_the_drifting_rest_settles() {
        // Same slow drift, but the rest then holds STILL past REST_MIN before
        // the tap lands — a deliberate tip-tap after moving the cursor must
        // still work (the guard blocks motion, not the user).
        let mut frames: Vec<(u64, Vec<Contact>)> = (0..10)
            .map(|i| (i * 20, vec![Contact { x: 0.30 + 0.02 * i as f64, y: 0.5 }]))
            .collect();
        frames.push((300, vec![Contact { x: 0.48, y: 0.5 }])); // still ≥ REST_MIN
        frames.push((320, vec![Contact { x: 0.48, y: 0.5 }, Contact { x: 0.68, y: 0.5 }]));
        frames.push((380, vec![Contact { x: 0.48, y: 0.5 }]));
        frames.push((420, vec![Contact { x: 0.48, y: 0.5 }]));
        frames.push((500, vec![]));
        assert_eq!(tiptap_events(&frames), vec![GestureKind::TipTapRight]);
    }

    // ── Phase 5: recordings, misfire reports ─────────────────────────────────

    #[test]
    fn recordings_sort_by_time_not_by_kind() {
        assert_eq!(trace_stamp("trace-20261004-120000.json"), "20261004-120000");
        assert_eq!(trace_stamp("trace-unintended-20261004-110000.json"), "20261004-110000");
        let file = |name: &str| TraceFile { name: name.into(), bytes: 0, unintended: false };
        let mut v = [file("trace-unintended-20261004-110000.json"), file("trace-20261004-120000.json")];
        sort_newest_first(&mut v);
        assert_eq!(v[0].name, "trace-20261004-120000.json", "the newer plain recording comes first");
    }

    #[test]
    fn delete_refuses_names_outside_the_trace_folder() {
        for bad in ["../history.db", "trace-../../x.json", "notes.json", "trace-x/../y.json"] {
            assert!(delete_trace(bad).is_err(), "{bad} must be refused");
        }
    }

    #[test]
    fn a_misfire_report_names_what_fired() {
        use super::guard::{Level, Via};
        let entry = |accepted: bool, kind: Option<GestureKind>, action: Option<GestureAction>| live::LogEntry {
            seq: 1,
            at_ms: 1,
            device: 0,
            level: Level::Plausibility,
            verdict: String::new(),
            accepted,
            kind,
            fingers: kind.map(|_| 3),
            action,
            via: Some(Via::Frame),
            touch_id: None,
        };
        let note = fired_summary(&[
            entry(true, Some(GestureKind::SwipeUp), Some(GestureAction::VolumeUp)),
            entry(false, Some(GestureKind::Tap), Some(GestureAction::MuteToggle)),
            entry(false, None, None),
        ]);
        assert_eq!(note, "Als ungewollt markiert. Ausgelöst: volume_up (swipe_up ×3)");
        assert!(fired_summary(&[]).contains("keine Geste"));
    }

}
