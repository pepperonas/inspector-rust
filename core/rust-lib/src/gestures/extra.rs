//! Extra trackpad triggers (stage 4 of the BetterTouchTool programme):
//! a one-finger tap in a corner of the pad, a double tap with 3–5 fingers and
//! a physical click with 3–5 fingers.
//!
//! None of them has a built-in binding, and the pipeline only looks for them
//! while a binding uses them — the existing gestures (and their golden
//! fixtures) behave exactly as before until the user binds one.
//!
//! Everything here is pure and fed from the same frames as the other
//! recognisers; the pipeline (`guard.rs`) decides when to ask.

use std::collections::HashMap;

use super::trace::Touch;
use super::GestureKind;

/// How far into the pad (normalised, from both edges) a corner reaches.
pub const CORNER_ZONE: f64 = 0.18;
/// A corner tap is a short touch …
pub const CORNER_TAP_MIN_MS: u64 = 20;
pub const CORNER_TAP_MAX_MS: u64 = 300;
/// … that hardly moves.
pub const CORNER_TAP_MAX_MOVE: f64 = 0.04;

/// A finger that stays down longer is no tap (same as the tap recogniser).
pub const DOUBLE_TAP_HOLD_MAX_MS: u64 = 350;
/// Two bursts of landings in one tap cluster are two taps when the second
/// starts at least this long after the first one's last lift. Single
/// fingers of one light tap arrive ~25 ms apart, so this stays above that.
pub const WAVE_GAP_MS: u64 = 50;
/// Two separate taps form a double tap when the second comes this soon
/// after the first (time between the two recognised taps).
pub const DOUBLE_TAP_GAP_MS: u64 = 350;
/// Contacts older than this belong to a gesture that is over.
pub const STALE_MS: u64 = 700;
/// A contact that travels further is no tap.
pub const TAP_MAX_MOVE: f64 = 0.06;

pub const MIN_FINGERS: u8 = 3;
pub const MAX_FINGERS: u8 = 5;

/// The corner a point lies in (`y` grows downwards, as in [`Touch`]).
pub fn corner_of(x: f64, y: f64) -> Option<GestureKind> {
    let left = x <= CORNER_ZONE;
    let right = x >= 1.0 - CORNER_ZONE;
    let top = y <= CORNER_ZONE;
    let bottom = y >= 1.0 - CORNER_ZONE;
    match (top, bottom, left, right) {
        (true, _, true, _) => Some(GestureKind::TapTopLeft),
        (true, _, _, true) => Some(GestureKind::TapTopRight),
        (_, true, true, _) => Some(GestureKind::TapBottomLeft),
        (_, true, _, true) => Some(GestureKind::TapBottomRight),
        _ => None,
    }
}

#[derive(Debug, Clone, Copy)]
struct CornerTrack {
    id: i32,
    start_ms: u64,
    x0: f64,
    y0: f64,
    moved: f64,
}

/// One finger, down and up quickly, in a corner — and nothing else on the
/// pad meanwhile.
#[derive(Debug, Default)]
pub struct CornerTapRecognizer {
    track: Option<CornerTrack>,
    /// More than one contact, a palm or a changed id since the pad was last
    /// empty: this touch is no corner tap.
    spoiled: bool,
}

impl CornerTapRecognizer {
    /// `palm`: one of the contacts is a palm or a thumb.
    pub fn feed(&mut self, t_ms: u64, on_pad: &[&Touch], palm: bool) -> Option<GestureKind> {
        if on_pad.is_empty() {
            let track = self.track.take();
            let spoiled = std::mem::take(&mut self.spoiled);
            let tr = track?;
            if spoiled {
                return None;
            }
            let held = t_ms.saturating_sub(tr.start_ms);
            if !(CORNER_TAP_MIN_MS..=CORNER_TAP_MAX_MS).contains(&held) || tr.moved > CORNER_TAP_MAX_MOVE {
                return None;
            }
            return corner_of(tr.x0, tr.y0);
        }
        if on_pad.len() > 1 || palm {
            self.spoiled = true;
        }
        let first = on_pad[0];
        match &mut self.track {
            None => {
                self.track = Some(CornerTrack { id: first.id, start_ms: t_ms, x0: first.x, y0: first.y, moved: 0.0 });
            }
            Some(tr) if tr.id == first.id => {
                tr.moved = tr.moved.max((first.x - tr.x0).hypot(first.y - tr.y0));
            }
            Some(_) => self.spoiled = true,
        }
        None
    }
}

/// One finger's life on the pad.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Life {
    pub down_ms: u64,
    pub up_ms: Option<u64>,
    pub x0: f64,
    pub y0: f64,
    pub moved: f64,
}

/// Records every finger life since the last [`TapLives::take`], so the
/// pipeline can tell one tap from two quick ones when the tap recogniser
/// has folded them into one cluster.
#[derive(Debug, Default)]
pub struct TapLives {
    lives: Vec<Life>,
    /// Contact id → index into `lives` while it is on the pad.
    open: HashMap<i32, usize>,
}

impl TapLives {
    pub fn feed(&mut self, t_ms: u64, on_pad: &[&Touch]) {
        // A gesture long over: forget it.
        if self.open.is_empty() {
            if let Some(last) = self.lives.iter().filter_map(|l| l.up_ms).max() {
                if t_ms.saturating_sub(last) > STALE_MS {
                    self.lives.clear();
                }
            }
        }
        let present: Vec<i32> = on_pad.iter().map(|t| t.id).collect();
        let gone: Vec<i32> = self.open.keys().copied().filter(|id| !present.contains(id)).collect();
        for id in gone {
            if let Some(i) = self.open.remove(&id) {
                self.lives[i].up_ms = Some(t_ms);
            }
        }
        for t in on_pad {
            match self.open.get(&t.id) {
                Some(&i) => {
                    let l = &mut self.lives[i];
                    l.moved = l.moved.max((t.x - l.x0).hypot(t.y - l.y0));
                }
                None => {
                    self.open.insert(t.id, self.lives.len());
                    self.lives.push(Life { down_ms: t_ms, up_ms: None, x0: t.x, y0: t.y, moved: 0.0 });
                }
            }
        }
    }

    /// The lives of the finished cluster; starts afresh.
    pub fn take(&mut self) -> Vec<Life> {
        self.open.clear();
        std::mem::take(&mut self.lives)
    }
}

/// How many fingers each tap of a cluster had: the lives split into waves
/// at every pause of at least [`WAVE_GAP_MS`] after all fingers so far had
/// lifted. `None` when a finger stayed down too long, moved or never lifted.
pub fn waves(lives: &[Life]) -> Option<Vec<u8>> {
    let mut sorted: Vec<Life> = lives.to_vec();
    sorted.sort_by_key(|l| l.down_ms);
    let mut out: Vec<u8> = Vec::new();
    let mut last_up: Option<u64> = None;
    for l in &sorted {
        let up = l.up_ms?;
        if up.saturating_sub(l.down_ms) > DOUBLE_TAP_HOLD_MAX_MS || l.moved > TAP_MAX_MOVE {
            return None;
        }
        let new_wave = match last_up {
            None => true,
            Some(prev) => l.down_ms >= prev && l.down_ms - prev >= WAVE_GAP_MS,
        };
        if new_wave {
            out.push(0);
        }
        *out.last_mut().expect("a wave exists") += 1;
        last_up = Some(last_up.map_or(up, |p| p.max(up)));
    }
    Some(out)
}

/// Two waves with the same number of fingers (3–5): a double tap with that
/// many fingers.
pub fn double_tap_fingers(waves: &[u8]) -> Option<u8> {
    match waves {
        [a, b] if a == b && (MIN_FINGERS..=MAX_FINGERS).contains(a) => Some(*a),
        _ => None,
    }
}

/// Two taps recognised one after the other: a double tap when they have the
/// same finger count and come within [`DOUBLE_TAP_GAP_MS`].
pub fn pairs_up(first_ms: u64, first_fingers: u8, second_ms: u64, second_fingers: u8) -> bool {
    first_fingers == second_fingers && second_ms >= first_ms && second_ms - first_ms <= DOUBLE_TAP_GAP_MS
}

/// The finger count a click with this many fingers on the pad means, when it
/// is one a binding can use (1 and 2 are ordinary clicks).
pub fn click_fingers(on_pad: usize) -> Option<u8> {
    u8::try_from(on_pad).ok().filter(|n| (MIN_FINGERS..=MAX_FINGERS).contains(n))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gestures::trace::TouchPhase;

    fn touch(id: i32, x: f64, y: f64) -> Touch {
        Touch { id, x, y, vx: 0.0, vy: 0.0, major: 8.0, minor: 7.0, angle: 0.0, size: 1.0, phase: TouchPhase::Touching, palm: false }
    }

    fn life(down: u64, up: u64) -> Life {
        Life { down_ms: down, up_ms: Some(up), x0: 0.5, y0: 0.5, moved: 0.0 }
    }

    #[test]
    fn corners_are_named_and_the_middle_is_none() {
        assert_eq!(corner_of(0.05, 0.05), Some(GestureKind::TapTopLeft));
        assert_eq!(corner_of(0.95, 0.1), Some(GestureKind::TapTopRight));
        assert_eq!(corner_of(0.1, 0.9), Some(GestureKind::TapBottomLeft));
        assert_eq!(corner_of(0.9, 0.95), Some(GestureKind::TapBottomRight));
        assert_eq!(corner_of(0.5, 0.05), None, "top edge, not a corner");
        assert_eq!(corner_of(0.05, 0.5), None, "left edge, not a corner");
        assert_eq!(corner_of(0.5, 0.5), None);
    }

    fn run(frames: &[(u64, Vec<Touch>)], palm: bool) -> Vec<GestureKind> {
        let mut r = CornerTapRecognizer::default();
        frames
            .iter()
            .filter_map(|(t, ts)| r.feed(*t, &ts.iter().collect::<Vec<_>>(), palm))
            .collect()
    }

    #[test]
    fn a_quick_still_tap_in_a_corner_fires_once() {
        let f = [(0, vec![touch(1, 0.95, 0.05)]), (40, vec![touch(1, 0.951, 0.052)]), (90, vec![])];
        assert_eq!(run(&f, false), [GestureKind::TapTopRight]);
    }

    #[test]
    fn a_corner_tap_needs_one_short_still_finger() {
        // Held too long.
        assert!(run(&[(0, vec![touch(1, 0.05, 0.95)]), (400, vec![])], false).is_empty());
        // Too short to be a finger.
        assert!(run(&[(0, vec![touch(1, 0.05, 0.95)]), (10, vec![])], false).is_empty());
        // Slid out of the corner: a drag.
        assert!(run(&[(0, vec![touch(1, 0.05, 0.95)]), (50, vec![touch(1, 0.2, 0.8)]), (90, vec![])], false).is_empty());
        // A second finger joined.
        assert!(run(&[(0, vec![touch(1, 0.05, 0.95)]), (30, vec![touch(1, 0.05, 0.95), touch(2, 0.5, 0.5)]), (90, vec![])], false).is_empty());
        // A palm on the pad.
        assert!(run(&[(0, vec![touch(1, 0.05, 0.95)]), (90, vec![])], true).is_empty());
        // Outside a corner.
        assert!(run(&[(0, vec![touch(1, 0.5, 0.95)]), (90, vec![])], false).is_empty());
        // A spoiled touch does not spoil the next one.
        let f = [(0, vec![touch(1, 0.05, 0.95), touch(2, 0.5, 0.5)]), (60, vec![]), (200, vec![touch(3, 0.05, 0.95)]), (260, vec![])];
        assert_eq!(run(&f, false), [GestureKind::TapBottomLeft]);
    }

    #[test]
    fn lives_split_into_waves_at_a_pause() {
        // One three-finger tap whose fingers came one after the other.
        assert_eq!(waves(&[life(0, 20), life(25, 45), life(50, 70)]), Some(vec![3]));
        // Three fingers together, a pause, three fingers again.
        let two = [life(0, 80), life(5, 85), life(8, 82), life(160, 240), life(162, 238), life(165, 245)];
        assert_eq!(waves(&two), Some(vec![3, 3]));
        assert_eq!(double_tap_fingers(&waves(&two).unwrap()), Some(3));
        // A finger landing while another is still down belongs to the wave.
        assert_eq!(waves(&[life(0, 100), life(60, 120)]), Some(vec![2]));
    }

    #[test]
    fn a_held_moving_or_unfinished_finger_is_no_tap() {
        assert_eq!(waves(&[life(0, 400)]), None);
        let mut moved = life(0, 80);
        moved.moved = 0.2;
        assert_eq!(waves(&[moved]), None);
        let open = Life { up_ms: None, ..life(0, 0) };
        assert_eq!(waves(&[open]), None);
    }

    #[test]
    fn only_two_equal_waves_of_three_to_five_fingers_are_a_double_tap() {
        assert_eq!(double_tap_fingers(&[4, 4]), Some(4));
        assert_eq!(double_tap_fingers(&[3, 4]), None);
        assert_eq!(double_tap_fingers(&[2, 2]), None);
        assert_eq!(double_tap_fingers(&[3, 3, 3]), None);
        assert_eq!(double_tap_fingers(&[3]), None);
    }

    #[test]
    fn lives_are_counted_per_landing_even_when_ids_come_back() {
        let mut l = TapLives::default();
        let a = [touch(1, 0.4, 0.5), touch(2, 0.5, 0.5), touch(3, 0.6, 0.5)];
        l.feed(0, &a.iter().collect::<Vec<_>>());
        l.feed(70, &[]);
        // The driver reuses the same ids for the second tap.
        l.feed(160, &a.iter().collect::<Vec<_>>());
        l.feed(230, &[]);
        let lives = l.take();
        assert_eq!(lives.len(), 6);
        assert_eq!(waves(&lives), Some(vec![3, 3]));
        assert!(l.take().is_empty());
    }

    #[test]
    fn an_old_gesture_is_forgotten() {
        let mut l = TapLives::default();
        l.feed(0, &[&touch(1, 0.5, 0.5)]);
        l.feed(50, &[]);
        l.feed(50 + STALE_MS + 1, &[&touch(2, 0.5, 0.5)]);
        l.feed(50 + STALE_MS + 60, &[]);
        assert_eq!(l.take().len(), 1);
    }

    #[test]
    fn separate_taps_pair_up_only_quickly_and_with_the_same_count() {
        assert!(pairs_up(1000, 3, 1000 + DOUBLE_TAP_GAP_MS, 3));
        assert!(!pairs_up(1000, 3, 1001 + DOUBLE_TAP_GAP_MS, 3));
        assert!(!pairs_up(1000, 3, 1200, 4));
        assert!(!pairs_up(1000, 3, 900, 3));
    }

    #[test]
    fn a_click_counts_with_three_to_five_fingers() {
        assert_eq!(click_fingers(1), None);
        assert_eq!(click_fingers(2), None);
        assert_eq!(click_fingers(3), Some(3));
        assert_eq!(click_fingers(5), Some(5));
        assert_eq!(click_fingers(6), None);
    }
}
