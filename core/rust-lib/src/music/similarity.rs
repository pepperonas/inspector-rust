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
//! * **melody** — the pitch-class sequence of the top line under the best of
//!   12 transpositions: a beat costs 0 when its note and the note before it
//!   match the template's (a matching step), 0.5 when only the note matches
//!   or a beat has no note, 1 when it differs.
//!
//! Each test has its own threshold; `score = max(melody / TOO_CLOSE_MELODY,
//! harmony / TOO_CLOSE_HARMONY)` over all windows, so **1.0 is the
//! threshold** and a variant at or above it is "too close".
//!
//! **Calibration state (see `docs/music.md`):** the harmony test separates the
//! copies of the calibration sets (identical, transposed, ±5 % tempo) from the
//! foreign tracks with a wide margin on both the set that fixed the threshold
//! and an independent set. The melody test finds every hook copy, but its gap
//! to the foreign tracks stays below `2 × MARGIN` on the independent set —
//! per-beat melody extraction from a mix is too unreliable for that. So
//! [`CALIBRATED`] is `false`: a variant over a threshold is "too close", but
//! one under both is **not** called clear — it stays [`Verdict::Unverified`]
//! and export is refused (fail closed) until the melody test is calibrated.

use music_protocol::Features;
use serde::{Deserialize, Serialize};

/// Window length in beats (8 bars of 4/4).
pub const WINDOW: usize = 32;
/// Distance between window starts in beats.
pub const HOP: usize = 8;
/// DTW penalty for staying on / skipping a template beat (harmony + rhythm).
pub const WARP_PENALTY_HARMONY: f32 = 0.05;
/// DTW penalty for the melody: stricter, a melody that wanders freely across
/// the template finds matching notes by chance.
pub const WARP_PENALTY_MELODY: f32 = 0.3;
/// Share of the harmony score that depends on the rhythm matching too.
pub const RHYTHM_WEIGHT: f32 = 0.3;
/// Melody cost when the note matches but the step into it does not, or a
/// beat has no note.
pub const MELODY_PARTIAL: f32 = 0.5;
/// Thresholds, each midway between the lowest copy and the highest foreign
/// track of calibration set "a" (`fixtures/calibration/a`).
pub const TOO_CLOSE_HARMONY: f32 = 0.718;
pub const TOO_CLOSE_MELODY: f32 = 0.454;
/// Required distance of every calibration pair from its threshold.
#[cfg(test)]
pub const MARGIN: f32 = 0.05;
/// Whether a variant under both thresholds may be called clear. See the
/// module doc: the melody test does not meet the margin yet.
pub const CALIBRATED: bool = false;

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

/// Melody of one window under the best of 12 transpositions.
fn melody_arm(v: &[Option<u8>], t: &[Option<u8>]) -> f32 {
    let (rows, cols) = (v.len(), t.len());
    if rows == 0 || cols == 0 {
        return 0.0;
    }
    let mut best = 0.0f32;
    let mut c = vec![0.0f32; rows * cols];
    for r in 0..12u8 {
        let vr: Vec<Option<u8>> = v.iter().map(|x| x.map(|p| (p % 12 + r) % 12)).collect();
        for i in 0..rows {
            for j in 0..cols {
                c[i * cols + j] = match (vr[i], t[j].map(|p| p % 12)) {
                    (Some(a), Some(b)) if a == b => {
                        let step = i > 0 && j > 0 && vr[i - 1].is_some() && vr[i - 1] == t[j - 1].map(|p| p % 12);
                        if step {
                            0.0
                        } else {
                            MELODY_PARTIAL
                        }
                    }
                    (Some(_), Some(_)) => 1.0,
                    _ => MELODY_PARTIAL,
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
    let enough = n >= MIN_BEATS && m >= MIN_BEATS;
    let (mut best, mut best_start) = (Arms { melody: 0.0, harmony: 0.0 }, 0usize);
    let (mut top_m, mut top_h) = (0.0f32, 0.0f32);
    if n > 0 && m > 0 {
        let t = Features {
            chroma: template.chroma[..m].to_vec(),
            melody: template.melody[..m].to_vec(),
            rhythm: template.rhythm[..m].to_vec(),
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
        Features { chroma, melody: (0..beats).map(|b| melody[b % melody.len()]).collect(), rhythm }
    }

    fn random_melody(n: usize, seed: u64) -> Vec<Option<u8>> {
        let mut rng = Lcg(seed);
        (0..n).map(|_| Some(rng.pc())).collect()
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
        let mel_up: Vec<Option<u8>> = mel.iter().map(|p| p.map(|x| (x + 3) % 12)).collect();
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
        let empty = Features { chroma: vec![], melody: vec![], rhythm: vec![] };
        let s = compare(&empty, &empty);
        assert_eq!(s.verdict, Verdict::Unverified);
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
    }

    #[derive(Deserialize, Clone)]
    struct Pair {
        template: String,
        fixture: String,
        expect: String,
        kind: String,
    }

    fn fixture(set: &str, name: &str) -> Features {
        let p = format!("{}/src/music/fixtures/calibration/{set}/{name}.json", env!("CARGO_MANIFEST_DIR"));
        let f: Fixture = serde_json::from_str(&std::fs::read_to_string(&p).expect(&p)).expect(&p);
        Features { chroma: f.chroma, melody: f.melody, rhythm: f.rhythm }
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

    #[test]
    fn the_thresholds_sit_midway_in_set_a() {
        let b = bounds(&measured("a"));
        let th = (b.copies_harmony_min + b.foreign_harmony_max) / 2.0;
        let tm = (b.hooks_melody_min + b.foreign_melody_max) / 2.0;
        assert!((th - TOO_CLOSE_HARMONY).abs() < 0.005, "harmony midpoint {th:.3}");
        assert!((tm - TOO_CLOSE_MELODY).abs() < 0.005, "melody midpoint {tm:.3}");
    }

    /// Identical, transposed and ±5 % tempo copies (both sets) are too close
    /// by the harmony test with the full margin; every hook copy is found by
    /// the melody test.
    #[test]
    fn every_copy_pair_is_too_close() {
        for set in ["a", "b"] {
            for (p, a) in measured(set) {
                if p.expect != "copy" {
                    continue;
                }
                assert!(a.score() >= 1.0, "{set}/{}: {a:?}", p.fixture);
                if p.kind != "hook" {
                    assert!(a.harmony >= TOO_CLOSE_HARMONY + MARGIN, "{set}/{}: {a:?}", p.fixture);
                }
            }
        }
    }

    #[test]
    fn hook_copy_is_found() {
        for set in ["a", "b"] {
            for (p, a) in measured(set).into_iter().filter(|(p, _)| p.kind == "hook") {
                assert!(a.melody >= TOO_CLOSE_MELODY, "{set}/{}: {a:?}", p.fixture);
            }
        }
    }

    /// No foreign pair (hard negatives with the same drums, tempo and key;
    /// unrelated tracks; the templates against each other) reaches either
    /// threshold, in both sets; the harmony test keeps the full margin.
    #[test]
    fn every_foreign_pair_is_clear() {
        for set in ["a", "b"] {
            for (p, a) in measured(set) {
                if p.expect == "copy" {
                    continue;
                }
                assert!(a.score() < 1.0, "{set}/{}: {a:?}", p.fixture);
                assert!(a.harmony <= TOO_CLOSE_HARMONY - MARGIN, "{set}/{}: {a:?}", p.fixture);
            }
        }
    }

    /// `CALIBRATED` may only be switched on when every gap — both tests, both
    /// sets — is at least twice the margin. Prints the numbers.
    #[test]
    fn calibration_flag_matches_the_measured_gaps() {
        let mut gaps = Vec::new();
        for set in ["a", "b"] {
            let b = bounds(&measured(set));
            eprintln!(
                "set {set}: harmony copies >= {:.3}, foreign <= {:.3}; melody hooks >= {:.3}, foreign <= {:.3}",
                b.copies_harmony_min, b.foreign_harmony_max, b.hooks_melody_min, b.foreign_melody_max
            );
            gaps.push(b.copies_harmony_min - b.foreign_harmony_max);
            gaps.push(b.hooks_melody_min - b.foreign_melody_max);
        }
        let all = bounds(&[measured("a"), measured("b")].concat());
        let melody_gap = all.hooks_melody_min - all.foreign_melody_max;
        eprintln!("melody gap over both sets: {melody_gap:.3} (needs {:.3})", 2.0 * MARGIN);
        let ok = gaps.iter().all(|g| *g >= 2.0 * MARGIN) && melody_gap >= 2.0 * MARGIN;
        assert!(!CALIBRATED || ok, "CALIBRATED is on, but a gap is below 2 x MARGIN");
        assert!(gaps[0] >= 2.0 * MARGIN && gaps[2] >= 2.0 * MARGIN, "the harmony test lost its margin");
    }
}
