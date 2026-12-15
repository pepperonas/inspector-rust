//! Is a generated variant too close to its template? Pure, no Python.
//!
//! Both sides are measured by the analysis helper as **beat-synchronous**
//! features (`music_protocol::Features`): chroma (harmony), the top melody
//! line's pitch class and the rhythm at four sub-beat positions. Working on
//! beats makes a tempo change of ±5 % invisible; checking each variant on the
//! template's tempo grid (the queue passes the template's tempo as a hint to
//! the analysis) keeps a copy and its template on the same grid.
//!
//! The variant is cut into windows of [`WINDOW`] beats (8 bars of 4/4), one
//! every [`HOP`] beats, and every window is aligned against the whole template
//! with a subsequence DTW (each window beat is used once; the template may
//! stay or skip one beat at a penalty, which absorbs a missed or extra beat of
//! the tracker). A copied hook of 8 bars is therefore found even when the rest
//! of the variant is different. Two independent tests per window:
//!
//! * **harmony** — per beat the squared Pearson correlation of the two chroma
//!   vectors (mean-centred cosine; negative correlations count as none), the
//!   best of all 12 transpositions, scaled by how well the rhythm matches:
//!   `harmony × ((1 − RHYTHM_WEIGHT) + RHYTHM_WEIGHT × rhythm)`. Rhythm alone
//!   can never make two pieces similar — every genre shares drum patterns —
//!   it can only make a harmonic match count fully.
//! * **melody** — the note line of the template (MIDI notes per beat from
//!   the analysis' contour tracker), moved by the best whole-line
//!   transposition of −24..+24 semitones (so a copy in another key or an
//!   octave up or down is the same line): a beat costs 0 when its note and the
//!   note before it match the template's and the line moves there (a
//!   matching step), `MELODY_PARTIAL` when only the note matches or the
//!   matching step is a repeated note, `MELODY_REST` when a side has no note,
//!   1 when it differs. Octaves are not folded per note: two lines that only
//!   share pitch classes in different registers are different lines.
//!
//! Each test has its own threshold; `score = max(melody / TOO_CLOSE_MELODY,
//! harmony / TOO_CLOSE_HARMONY)` over all windows, so **1.0 is the
//! threshold** and a variant at or above it is "too close".
//!
//! **Calibration (see `docs/music.md`):** both thresholds sit midway between
//! the lowest copy and the highest foreign track of calibration set "a"; sets
//! "b", "c" and "d" (other tempi, keys, drums and seeds; "d" was made after
//! the method was fixed and never used to choose anything) must keep every copy
//! and every foreign track at least `MARGIN` (0.05) away from both thresholds. They
//! do, so [`CALIBRATED`] is `true`: a variant under both thresholds with
//! enough material is "clear". Features of an older encoding (`version` ≠
//! [`FEATURES_VERSION`] on either side) are never called clear.

use music_protocol::Features;
use serde::{Deserialize, Serialize};

/// Window length in beats (8 bars of 4/4).
pub const WINDOW: usize = 32;
/// Distance between window starts in beats.
pub const HOP: usize = 8;
/// DTW penalty for staying on / skipping a template beat (harmony + rhythm).
pub const WARP_PENALTY_HARMONY: f32 = 0.05;
/// DTW penalty for the melody: a beat-for-beat match is expected (both are
/// on the template's tempo grid); a melody that wanders freely across the
/// template finds matching notes by chance.
pub const WARP_PENALTY_MELODY: f32 = 1.0;
/// Share of the harmony score that depends on the rhythm matching too.
pub const RHYTHM_WEIGHT: f32 = 0.3;
/// Melody cost when the note matches but the step into it does not, or the
/// matching step is a repeated (held) note.
pub const MELODY_PARTIAL: f32 = 0.5;
/// Melody cost when a beat has no note on either side.
pub const MELODY_REST: f32 = 0.9;
/// Whole-line transpositions tried for the melody, in semitones (± two
/// octaves: other key, other register).
pub const MELODY_SHIFT: i16 = 24;
/// The melody encoding this check understands (MIDI notes).
pub use music_protocol::FEATURES_VERSION;
/// Thresholds, each midway between the lowest copy and the highest foreign
/// track of calibration set "a" (`fixtures/calibration/a`).
pub const TOO_CLOSE_HARMONY: f32 = 0.718;
pub const TOO_CLOSE_MELODY: f32 = 0.383;
/// Required distance of every calibration pair from its threshold.
#[cfg(test)]
pub const MARGIN: f32 = 0.05;
/// Whether a variant under both thresholds may be called clear: every gap of
/// the calibration sets is at least `2 × MARGIN` (pinned by
/// `calibration_flag_matches_the_measured_gaps`).
pub const CALIBRATED: bool = true;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    /// Under both thresholds and the check is calibrated.
    Clear,
    /// At or above a threshold.
    TooClose,
    /// Under both thresholds, but the check cannot vouch for it (not
    /// calibrated, or too little material to compare).
    Unverified,
}

/// The result shown per variant and stored with it (`similarity_json`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Similarity {
    /// `max(melody / TOO_CLOSE_MELODY, harmony / TOO_CLOSE_HARMONY)`; 1.0 = threshold.
    pub score: f32,
    pub threshold: f32,
    /// Best window values of the two tests (0..1).
    pub melody: f32,
    pub harmony: f32,
    /// First beat of the window with the highest score.
    pub window_beat: u32,
    pub verdict: Verdict,
    pub calibrated: bool,
}

/// One window's two test values.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Arms {
    pub melody: f32,
    pub harmony: f32,
}

impl Arms {
    pub fn score(self) -> f32 {
        (self.melody / TOO_CLOSE_MELODY).max(self.harmony / TOO_CLOSE_HARMONY)
    }
}

/// Window starts for `n` variant beats: every `HOP`, plus one ending exactly
/// at the last beat. A variant shorter than a window is one window.
pub fn window_starts(n: usize) -> Vec<usize> {
    if n <= WINDOW {
        return vec![0];
    }
    let mut s: Vec<usize> = (0..=n - WINDOW).step_by(HOP).collect();
    if *s.last().unwrap_or(&0) != n - WINDOW {
        s.push(n - WINDOW);
    }
    s
}

/// Subsequence DTW over a `rows × cols` cost matrix (row-major): every row
/// once, start and end anywhere in the columns; from (i−1, j−1) free, from
/// (i−1, j−2) or (i−1, j) at `penalty` (no two stays in a row). Returns the
/// mean cost per row (0 = perfect).
pub fn dtw(cost: &[f32], rows: usize, cols: usize, penalty: f32) -> f32 {
    if rows == 0 || cols == 0 || cost.len() < rows * cols {
        return 1.0;
    }
    const INF: f32 = f32::INFINITY;
    // d0: last move was not a stay; d1: it was.
    let mut d0: Vec<f32> = cost[..cols].to_vec();
    let mut d1 = vec![INF; cols];
    let mut n0 = vec![INF; cols];
    let mut n1 = vec![INF; cols];
    for i in 1..rows {
        let row = &cost[i * cols..(i + 1) * cols];
        for j in 0..cols {
            let prev = |k: usize| d0[k].min(d1[k]);
            let mut best = INF;
            if j >= 1 {
                best = best.min(prev(j - 1));
            }
            if j >= 2 {
                best = best.min(prev(j - 2) + penalty);
            }
            n0[j] = row[j] + best;
            n1[j] = row[j] + d0[j] + penalty;
        }
        std::mem::swap(&mut d0, &mut n0);
        std::mem::swap(&mut d1, &mut n1);
    }
    let end = d0.iter().chain(d1.iter()).copied().fold(INF, f32::min);
    if end.is_finite() {
        end / rows as f32
    } else {
        1.0
    }
}

/// Mean-centred, unit-length chroma (zeros when it has no variance).
fn centred(v: &[f32; 12]) -> [f32; 12] {
    let mean = v.iter().sum::<f32>() / 12.0;
    let mut c = [0.0f32; 12];
    for (o, x) in c.iter_mut().zip(v) {
        *o = x - mean;
    }
    let norm = c.iter().map(|x| x * x).sum::<f32>().sqrt();
    if norm < 1e-9 || !norm.is_finite() {
        return [0.0; 12];
    }
    c.map(|x| x / norm)
}

/// `v` moved up by `r` semitones.
fn rotate(v: &[f32; 12], r: usize) -> [f32; 12] {
    let mut o = [0.0f32; 12];
    for (k, x) in v.iter().enumerate() {
        o[(k + r) % 12] = *x;
    }
    o
}

fn dot<const N: usize>(a: &[f32; N], b: &[f32; N]) -> f32 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

fn unit4(v: &[f32; 4]) -> [f32; 4] {
    let n = v.iter().map(|x| x * x).sum::<f32>().sqrt();
    if n < 1e-9 || !n.is_finite() {
        return [0.0; 4];
    }
    v.map(|x| x / n)
}

/// Harmony × rhythm of one window (`v` = the window's beats).
fn harmony_arm(v_chroma: &[[f32; 12]], v_rhythm: &[[f32; 4]], t_chroma: &[[f32; 12]], t_rhythm: &[[f32; 4]]) -> f32 {
    let (rows, cols) = (v_chroma.len(), t_chroma.len());
    if rows == 0 || cols == 0 {
        return 0.0;
    }
    let tr: Vec<[f32; 4]> = t_rhythm.iter().map(unit4).collect();
    let mut rc = Vec::with_capacity(rows * cols);
    for i in 0..rows {
        let a = unit4(v_rhythm.get(i).unwrap_or(&[0.0; 4]));
        for t in tr.iter().take(cols) {
            rc.push(1.0 - dot(&a, t).max(0.0));
        }
        rc.resize(rc.len() + cols.saturating_sub(tr.len()), 1.0);
    }
    let rhythm = 1.0 - dtw(&rc, rows, cols, WARP_PENALTY_HARMONY);
    let tc: Vec<[f32; 12]> = t_chroma.iter().map(centred).collect();
    let mut best = 0.0f32;
    let mut hc = vec![0.0f32; rows * cols];
    for r in 0..12 {
        for (i, v) in v_chroma.iter().enumerate() {
            let a = centred(&rotate(v, r));
            for (j, t) in tc.iter().enumerate() {
                let p = dot(&a, t).max(0.0);
                hc[i * cols + j] = 1.0 - p * p;
            }
        }
        best = best.max(1.0 - dtw(&hc, rows, cols, WARP_PENALTY_HARMONY));
    }
    best * ((1.0 - RHYTHM_WEIGHT) + RHYTHM_WEIGHT * rhythm)
}

/// Melody of one window under the best whole-line transposition.
fn melody_arm(v: &[Option<u8>], t: &[Option<u8>]) -> f32 {
    let (rows, cols) = (v.len(), t.len());
    if rows == 0 || cols == 0 {
        return 0.0;
    }
    // Only shifts that make at least one note pair equal can beat "nothing
    // matches"; the rest are skipped (same result, less work).
    let mut shifts = [false; (2 * MELODY_SHIFT + 1) as usize];
    for a in v.iter().flatten() {
        for b in t.iter().flatten() {
            let d = *b as i16 - *a as i16;
            if d.abs() <= MELODY_SHIFT {
                shifts[(d + MELODY_SHIFT) as usize] = true;
            }
        }
    }
    if !shifts.contains(&true) {
        // No note can match under any shift: every shift costs the same.
        shifts[MELODY_SHIFT as usize] = true;
    }
    let mut best = 0.0f32;
    let mut c = vec![0.0f32; rows * cols];
    let mut eq = vec![false; rows * cols];
    for (k, _) in shifts.iter().enumerate().filter(|(_, on)| **on) {
        let r = k as i16 - MELODY_SHIFT;
        for i in 0..rows {
            for j in 0..cols {
                let same = matches!((v[i], t[j]), (Some(a), Some(b)) if a as i16 + r == b as i16);
                eq[i * cols + j] = same;
                c[i * cols + j] = match (v[i], t[j]) {
                    (Some(_), Some(_)) if same => {
                        // A matching step earns full credit only when the
                        // line moves: a held note or a drone carries no
                        // contour, and two held notes always "match" under
                        // some shift.
                        let moved = i > 0 && v[i - 1] != v[i];
                        if moved && j > 0 && eq[(i - 1) * cols + j - 1] {
                            0.0
                        } else {
                            MELODY_PARTIAL
                        }
                    }
                    (Some(_), Some(_)) => 1.0,
                    _ => MELODY_REST,
                };
            }
        }
        best = best.max(1.0 - dtw(&c, rows, cols, WARP_PENALTY_MELODY));
    }
    best
}

/// Both tests for the window of `variant` starting at beat `start`.
pub fn window_arms(template: &Features, variant: &Features, start: usize) -> Arms {
    let n = variant.chroma.len().min(variant.rhythm.len()).min(variant.melody.len());
    let end = (start + WINDOW).min(n);
    if start >= end {
        return Arms { melody: 0.0, harmony: 0.0 };
    }
    Arms {
        melody: melody_arm(&variant.melody[start..end], &template.melody),
        harmony: harmony_arm(
            &variant.chroma[start..end],
            &variant.rhythm[start..end],
            &template.chroma,
            &template.rhythm,
        ),
    }
}

/// Fewest beats on either side the check works with (4 bars).
pub const MIN_BEATS: usize = 16;

/// The verdict for a score.
pub fn verdict(score: f32, enough_material: bool) -> Verdict {
    if score.is_finite() && score >= 1.0 {
        Verdict::TooClose
    } else if CALIBRATED && enough_material {
        Verdict::Clear
    } else {
        Verdict::Unverified
    }
}

/// Compares a variant with its template.
pub fn compare(template: &Features, variant: &Features) -> Similarity {
    let n = variant.chroma.len().min(variant.rhythm.len()).min(variant.melody.len());
    let m = template.chroma.len().min(template.rhythm.len()).min(template.melody.len());
    // Older melody encodings (pitch classes) are not comparable with MIDI
    // notes: such a pair is measured on harmony only and never called clear.
    let current = template.version == FEATURES_VERSION && variant.version == FEATURES_VERSION;
    let enough = n >= MIN_BEATS && m >= MIN_BEATS && current;
    let (mut best, mut best_start) = (Arms { melody: 0.0, harmony: 0.0 }, 0usize);
    let (mut top_m, mut top_h) = (0.0f32, 0.0f32);
    if n > 0 && m > 0 {
        let t = Features {
            chroma: template.chroma[..m].to_vec(),
            melody: if current { template.melody[..m].to_vec() } else { Vec::new() },
            rhythm: template.rhythm[..m].to_vec(),
            version: template.version,
        };
        for s in window_starts(n) {
            let a = window_arms(&t, variant, s);
            top_m = top_m.max(a.melody);
            top_h = top_h.max(a.harmony);
            if a.score() > best.score() {
                best = a;
                best_start = s;
            }
        }
    }
    let score = best.score();
    Similarity {
        score: round3(score),
        threshold: 1.0,
        melody: round3(top_m),
        harmony: round3(top_h),
        window_beat: best_start as u32,
        verdict: verdict(score, enough),
        calibrated: CALIBRATED,
    }
}

fn round3(x: f32) -> f32 {
    (x * 1000.0).round() / 1000.0
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A deterministic pseudo-random generator (no dependency, same numbers
    /// on every run).
    struct Lcg(u64);
    impl Lcg {
        fn next(&mut self) -> f32 {
            self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            ((self.0 >> 33) as f32) / (1u64 << 31) as f32
        }
        fn pc(&mut self) -> u8 {
            (self.next() * 12.0) as u8 % 12
        }
    }

    /// A triad chroma with a little noise.
    fn triad(root: u8, minor: bool, rng: &mut Lcg) -> [f32; 12] {
        let mut v = [0.0f32; 12];
        for (k, x) in v.iter_mut().enumerate() {
            *x = 0.05 * rng.next();
            let _ = k;
        }
        for iv in [0u8, if minor { 3 } else { 4 }, 7] {
            v[((root + iv) % 12) as usize] += 1.0;
        }
        v
    }

    fn track(prog: &[(u8, bool)], beats: usize, melody: &[Option<u8>], seed: u64) -> Features {
        let mut rng = Lcg(seed);
        let chroma = (0..beats).map(|b| { let (r, m) = prog[(b / 4) % prog.len()]; triad(r, m, &mut rng) }).collect();
        let rhythm = (0..beats).map(|b| if b % 2 == 0 { [1.0, 0.1, 0.5, 0.1] } else { [0.6, 0.1, 0.5, 0.3] }).collect();
        Features {
            chroma,
            melody: (0..beats).map(|b| melody[b % melody.len()]).collect(),
            rhythm,
            version: FEATURES_VERSION,
        }
    }

    /// A random line of MIDI notes from C5 over two octaves.
    fn random_melody(n: usize, seed: u64) -> Vec<Option<u8>> {
        let mut rng = Lcg(seed);
        (0..n).map(|_| Some(72 + rng.pc() + if rng.next() < 0.5 { 0 } else { 12 })).collect()
    }

    const PROG: [(u8, bool); 4] = [(9, true), (5, false), (0, false), (7, false)];
    const OTHER: [(u8, bool); 4] = [(2, true), (7, false), (11, false), (4, true)];

    #[test]
    fn identical_features_score_at_the_top() {
        let t = track(&PROG, 64, &random_melody(64, 1), 7);
        let s = compare(&t, &t);
        assert!(s.harmony > 0.97 && s.melody > 0.95, "{s:?}");
        assert_eq!(s.verdict, Verdict::TooClose);
    }

    #[test]
    fn unrelated_material_stays_low() {
        let t = track(&PROG, 64, &random_melody(64, 1), 7);
        let v = track(&OTHER, 64, &random_melody(64, 99), 8);
        let s = compare(&t, &v);
        assert!(s.score < 1.0, "{s:?}");
        assert_ne!(s.verdict, Verdict::TooClose);
    }

    #[test]
    fn a_transposed_copy_is_as_close_as_the_original() {
        let mel = random_melody(64, 3);
        let t = track(&PROG, 64, &mel, 7);
        let up: Vec<(u8, bool)> = PROG.iter().map(|(r, m)| ((r + 3) % 12, *m)).collect();
        let mel_up: Vec<Option<u8>> = mel.iter().map(|p| p.map(|x| x + 3)).collect();
        let v = track(&up, 64, &mel_up, 7);
        let same = compare(&t, &t);
        let moved = compare(&t, &v);
        assert!((same.harmony - moved.harmony).abs() < 0.01, "{same:?} {moved:?}");
        assert!((same.melody - moved.melody).abs() < 0.01, "{same:?} {moved:?}");
    }

    #[test]
    fn a_copied_window_inside_foreign_material_is_found() {
        let mel = random_melody(64, 5);
        let t = track(&PROG, 64, &mel, 7);
        // Foreign track; its beats 20..52 carry the template's melody 0..32.
        let mut fm = random_melody(96, 77);
        fm[20..52].copy_from_slice(&mel[..32]);
        let v = track(&OTHER, 96, &fm, 9);
        let s = compare(&t, &v);
        assert!(s.melody >= TOO_CLOSE_MELODY, "{s:?}");
        assert_eq!(s.verdict, Verdict::TooClose);
    }

    #[test]
    fn matching_drums_alone_do_not_make_a_copy() {
        // Identical rhythm, foreign harmony and melody.
        let t = track(&PROG, 64, &random_melody(64, 1), 7);
        let v = track(&OTHER, 64, &random_melody(64, 2), 8);
        assert_eq!(t.rhythm, v.rhythm);
        let s = compare(&t, &v);
        assert!(s.harmony < TOO_CLOSE_HARMONY, "{s:?}");
        assert_ne!(s.verdict, Verdict::TooClose);
    }

    #[test]
    fn nothing_is_called_clear_while_uncalibrated_or_too_short() {
        assert_eq!(verdict(0.2, true), if CALIBRATED { Verdict::Clear } else { Verdict::Unverified });
        assert_eq!(verdict(0.2, false), Verdict::Unverified);
        assert_eq!(verdict(1.0, true), Verdict::TooClose);
        assert_eq!(verdict(f32::NAN, true), if CALIBRATED { Verdict::Clear } else { Verdict::Unverified });
        let empty = Features { chroma: vec![], melody: vec![], rhythm: vec![], version: FEATURES_VERSION };
        let s = compare(&empty, &empty);
        assert_eq!(s.verdict, Verdict::Unverified);
    }

    #[test]
    fn a_copy_an_octave_up_or_down_is_the_same_line() {
        let mel = random_melody(64, 3);
        let t = track(&PROG, 64, &mel, 7);
        let same = compare(&t, &t);
        for d in [-12i16, 12, 24] {
            let moved: Vec<Option<u8>> = mel.iter().map(|p| p.map(|x| (x as i16 + d) as u8)).collect();
            let v = track(&OTHER, 64, &moved, 8);
            let s = compare(&t, &v);
            assert!((s.melody - same.melody).abs() < 0.01, "{d}: {s:?}");
            assert_eq!(s.verdict, Verdict::TooClose, "{d}");
        }
    }

    /// The same pitch classes scattered over other octaves are another line:
    /// octaves are not folded note by note.
    #[test]
    fn pitch_classes_in_other_registers_are_not_the_same_line() {
        let mel = random_melody(64, 4);
        let t = track(&PROG, 64, &mel, 7);
        // Every other note an octave down, the others an octave up: no whole-
        // line shift brings two neighbouring notes back together.
        let scattered: Vec<Option<u8>> =
            mel.iter().enumerate().map(|(i, p)| p.map(|x| if i % 2 == 0 { x - 12 } else { x + 12 })).collect();
        let s = compare(&t, &track(&OTHER, 64, &scattered, 8));
        assert!(s.melody < TOO_CLOSE_MELODY, "{s:?}");
        assert_ne!(s.verdict, Verdict::TooClose);
    }

    /// Features of the old pitch-class encoding (stored with jobs from before
    /// stage 3b) are never compared as melodies and never cleared.
    #[test]
    fn an_older_melody_encoding_is_never_called_clear() {
        let t = track(&PROG, 64, &random_melody(64, 1), 7);
        let v = track(&OTHER, 64, &random_melody(64, 99), 8);
        assert_eq!(compare(&t, &v).verdict, if CALIBRATED { Verdict::Clear } else { Verdict::Unverified });
        for (a, b) in [(1u8, FEATURES_VERSION), (FEATURES_VERSION, 1), (1, 1)] {
            let (mut t1, mut v1) = (t.clone(), v.clone());
            t1.version = a;
            v1.version = b;
            let s = compare(&t1, &v1);
            assert_eq!(s.verdict, Verdict::Unverified, "{a}/{b}: {s:?}");
            assert_eq!(s.melody, 0.0, "{a}/{b}");
        }
        // An old copy is still caught by harmony.
        let mut old = t.clone();
        old.version = 1;
        assert_eq!(compare(&old, &t).verdict, Verdict::TooClose);
    }

    /// Two held notes always match under some shift; a drone is no line. A
    /// matching repeated note earns note credit only (real renders: pads and
    /// held notes made unrelated pieces "too close" before this rule).
    #[test]
    fn held_notes_earn_note_credit_only() {
        let t = vec![Some(72u8); 48];
        let v = vec![Some(60u8); 32];
        let m = melody_arm(&v, &t);
        assert!((m - (1.0 - MELODY_PARTIAL)).abs() < 0.01, "{m}");
        // A moving line still earns full step credit.
        let line: Vec<Option<u8>> = (0..48).map(|i| Some(72 + (i * 5 % 12) as u8)).collect();
        assert!(melody_arm(&line[4..36], &line) > 0.95);
    }

    #[test]
    fn windows_cover_the_whole_variant() {
        assert_eq!(window_starts(10), [0]);
        assert_eq!(window_starts(32), [0]);
        assert_eq!(window_starts(40), [0, 8]);
        assert_eq!(window_starts(45), [0, 8, 13]);
    }

    #[test]
    fn dtw_absorbs_one_missed_beat_but_not_a_shuffle() {
        // Template 0..40 as one-hot melody positions; the window skips one.
        let t: Vec<Option<u8>> = (0..40).map(|i| Some((i * 5 % 12) as u8)).collect();
        let mut v: Vec<Option<u8>> = t[0..33].to_vec();
        v.remove(16);
        assert!(melody_arm(&v, &t) > 0.9, "{}", melody_arm(&v, &t));
        let shuffled: Vec<Option<u8>> = (0..32).map(|i| t[(i * 7) % 32]).collect();
        assert!(melody_arm(&shuffled, &t) < melody_arm(&v, &t) - 0.3);
    }

    // ---- calibration ------------------------------------------------------

    #[derive(Deserialize)]
    struct Fixture {
        chroma: Vec<[f32; 12]>,
        melody: Vec<Option<u8>>,
        rhythm: Vec<[f32; 4]>,
        /// Required: a fixture from an older analysis has none and must be
        /// regenerated, not read as current.
        version: u8,
    }

    #[derive(Deserialize, Clone)]
    struct Pair {
        template: String,
        fixture: String,
        expect: String,
        kind: String,
    }

    /// "a" fixes the thresholds; "b", "c" and "d" only check them. "b" and
    /// "c" were looked at while the stage-3b method was developed; "d" was
    /// made after it was fixed and never used to choose anything.
    const SETS: [&str; 4] = ["a", "b", "c", "d"];

    fn fixture(set: &str, name: &str) -> Features {
        let p = format!("{}/src/music/fixtures/calibration/{set}/{name}.json", env!("CARGO_MANIFEST_DIR"));
        let f: Fixture = serde_json::from_str(&std::fs::read_to_string(&p).expect(&p)).expect(&p);
        Features { chroma: f.chroma, melody: f.melody, rhythm: f.rhythm, version: f.version }
    }

    /// Every pair of a set with its best window values per test.
    fn measured(set: &str) -> Vec<(Pair, Arms)> {
        let p = format!("{}/src/music/fixtures/calibration/{set}/pairs.json", env!("CARGO_MANIFEST_DIR"));
        let pairs: Vec<Pair> = serde_json::from_str(&std::fs::read_to_string(&p).expect(&p)).unwrap();
        pairs
            .into_iter()
            .map(|pair| {
                let t = fixture(set, &pair.template);
                let v = fixture(set, &pair.fixture);
                assert_eq!((t.version, v.version), (FEATURES_VERSION, FEATURES_VERSION), "{set}/{}: stale fixture", pair.fixture);
                let (mut m, mut h) = (0.0f32, 0.0f32);
                for s in window_starts(v.chroma.len()) {
                    let a = window_arms(&t, &v, s);
                    m = m.max(a.melody);
                    h = h.max(a.harmony);
                }
                (pair, Arms { melody: m, harmony: h })
            })
            .collect()
    }

    struct Bounds {
        copies_harmony_min: f32,
        hooks_melody_min: f32,
        foreign_harmony_max: f32,
        foreign_melody_max: f32,
    }

    fn bounds(rows: &[(Pair, Arms)]) -> Bounds {
        let copy = |p: &Pair| p.expect == "copy";
        Bounds {
            copies_harmony_min: rows.iter().filter(|(p, _)| copy(p) && p.kind != "hook").map(|(_, a)| a.harmony).fold(1.0, f32::min),
            hooks_melody_min: rows.iter().filter(|(p, _)| p.kind == "hook").map(|(_, a)| a.melody).fold(1.0, f32::min),
            foreign_harmony_max: rows.iter().filter(|(p, _)| !copy(p)).map(|(_, a)| a.harmony).fold(0.0, f32::max),
            foreign_melody_max: rows.iter().filter(|(p, _)| !copy(p)).map(|(_, a)| a.melody).fold(0.0, f32::max),
        }
    }

    /// Every calibration set on disk is checked (a new held-out set cannot be
    /// added and silently left out).
    #[test]
    fn every_calibration_set_is_checked() {
        let dir = format!("{}/src/music/fixtures/calibration", env!("CARGO_MANIFEST_DIR"));
        let mut on_disk: Vec<String> = std::fs::read_dir(&dir)
            .expect(&dir)
            .filter_map(|e| e.ok())
            .filter(|e| e.path().join("pairs.json").is_file())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        on_disk.sort();
        assert_eq!(on_disk, SETS);
    }

    /// The thresholds come from set "a" alone (midpoints); a threshold chosen
    /// with the checking sets in view would not be checked by them.
    #[test]
    fn the_thresholds_sit_midway_in_set_a() {
        let b = bounds(&measured("a"));
        let th = (b.copies_harmony_min + b.foreign_harmony_max) / 2.0;
        let tm = (b.hooks_melody_min + b.foreign_melody_max) / 2.0;
        assert!((th - TOO_CLOSE_HARMONY).abs() < 0.005, "harmony midpoint {th:.3}");
        assert!((tm - TOO_CLOSE_MELODY).abs() < 0.005, "melody midpoint {tm:.3}");
    }

    /// Identical, transposed and ±5 % tempo copies (all sets) are too close
    /// by the harmony test, every hook copy by the melody test — each with
    /// the full margin.
    #[test]
    fn every_copy_pair_is_too_close() {
        for set in SETS {
            for (p, a) in measured(set) {
                if p.expect != "copy" {
                    continue;
                }
                assert!(a.score() >= 1.0, "{set}/{}: {a:?}", p.fixture);
                if p.kind == "hook" {
                    assert!(a.melody >= TOO_CLOSE_MELODY + MARGIN, "{set}/{}: {a:?}", p.fixture);
                } else {
                    assert!(a.harmony >= TOO_CLOSE_HARMONY + MARGIN, "{set}/{}: {a:?}", p.fixture);
                }
            }
        }
    }

    #[test]
    fn hook_copy_is_found() {
        for set in SETS {
            let hooks: Vec<_> = measured(set).into_iter().filter(|(p, _)| p.kind == "hook").collect();
            assert_eq!(hooks.len(), 3, "{set}");
            for (p, a) in hooks {
                assert!(a.melody >= TOO_CLOSE_MELODY, "{set}/{}: {a:?}", p.fixture);
            }
        }
    }

    /// No foreign pair (hard negatives with the same drums, tempo and key;
    /// unrelated tracks; the templates against each other) comes within the
    /// margin of either threshold, in any set.
    #[test]
    fn every_foreign_pair_is_clear() {
        for set in SETS {
            for (p, a) in measured(set) {
                if p.expect == "copy" {
                    continue;
                }
                assert!(a.score() < 1.0, "{set}/{}: {a:?}", p.fixture);
                assert!(a.harmony <= TOO_CLOSE_HARMONY - MARGIN, "{set}/{}: {a:?}", p.fixture);
                assert!(a.melody <= TOO_CLOSE_MELODY - MARGIN, "{set}/{}: {a:?}", p.fixture);
            }
        }
    }

    /// `CALIBRATED` may only be on when, in every set, both tests keep every
    /// copy and every foreign track at least `MARGIN` away from their
    /// threshold. Prints the calibration table.
    #[test]
    fn calibration_flag_matches_the_measured_gaps() {
        let mut ok = true;
        for set in SETS {
            let b = bounds(&measured(set));
            eprintln!(
                "set {set}: harmony copies >= {:.3}, foreign <= {:.3} (gap {:.3}); melody hooks >= {:.3}, foreign <= {:.3} (gap {:.3})",
                b.copies_harmony_min,
                b.foreign_harmony_max,
                b.copies_harmony_min - b.foreign_harmony_max,
                b.hooks_melody_min,
                b.foreign_melody_max,
                b.hooks_melody_min - b.foreign_melody_max,
            );
            ok &= b.copies_harmony_min >= TOO_CLOSE_HARMONY + MARGIN
                && b.foreign_harmony_max <= TOO_CLOSE_HARMONY - MARGIN
                && b.hooks_melody_min >= TOO_CLOSE_MELODY + MARGIN
                && b.foreign_melody_max <= TOO_CLOSE_MELODY - MARGIN;
        }
        assert!(!CALIBRATED || ok, "CALIBRATED is on, but a calibration pair is within MARGIN of a threshold");
    }
}
