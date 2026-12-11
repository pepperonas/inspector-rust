//! Naming the sections of a template: intro, build, drop, main, breakdown,
//! outro — from the boundaries and energies the analysis measured. Pure.
//!
//! Rules (with three or more sections): the first is the intro, the last the
//! outro; of the middle sections the loudest is the drop when it stands out
//! (≥ `DROP_RISE` × the middle's median energy), the section right before the
//! drop is a build when its energy rises into it; a middle section well below
//! the drop (< `BREAKDOWN_SHARE` of its energy) is a breakdown; everything
//! else is main. Flat energy gives no drop. One section is "main"; two are
//! intro + main or main + outro, depending on which half is louder.

use serde::{Deserialize, Serialize};

pub const DROP_RISE: f32 = 1.15;
pub const BREAKDOWN_SHARE: f32 = 0.75;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Label {
    Intro,
    Build,
    Drop,
    Main,
    Breakdown,
    Outro,
}

impl Label {
    pub fn word(self) -> &'static str {
        match self {
            Label::Intro => "intro",
            Label::Build => "build",
            Label::Drop => "drop",
            Label::Main => "main",
            Label::Breakdown => "breakdown",
            Label::Outro => "outro",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Section {
    pub start_s: f32,
    pub end_s: f32,
    pub label: Label,
    /// Bars of 4/4 at the measured tempo (0 without a tempo).
    pub bars: u32,
}

/// Bars of 4/4 a span of `secs` holds at `bpm`.
pub fn bars_of(secs: f32, bpm: f32) -> u32 {
    if bpm.is_nan() || secs.is_nan() || bpm <= 0.0 || secs <= 0.0 {
        return 0;
    }
    (secs * bpm / 60.0 / 4.0).round().max(1.0) as u32
}

fn median(v: &[f32]) -> f32 {
    let mut s: Vec<f32> = v.iter().copied().filter(|x| x.is_finite()).collect();
    if s.is_empty() {
        return 0.0;
    }
    s.sort_by(|a, b| a.total_cmp(b));
    let k = s.len() / 2;
    if s.len().is_multiple_of(2) {
        (s[k - 1] + s[k]) / 2.0
    } else {
        s[k]
    }
}

/// The labelled sections. `boundaries` are section start times (the first is
/// 0); `energy` the mean energy of each section (missing values count as 0).
pub fn label_sections(boundaries: &[f32], energy: &[f32], duration: f32, bpm: f32) -> Vec<Section> {
    if duration.is_nan() || duration <= 0.0 {
        return Vec::new();
    }
    // Clean the starts: inside the track, ascending, beginning at 0.
    let mut starts: Vec<(f32, f32)> = boundaries
        .iter()
        .zip(energy.iter().copied().chain(std::iter::repeat(0.0)))
        .filter(|(s, _)| s.is_finite() && **s >= 0.0 && **s < duration)
        .map(|(s, e)| (*s, if e.is_finite() { e.max(0.0) } else { 0.0 }))
        .collect();
    starts.sort_by(|a, b| a.0.total_cmp(&b.0));
    starts.dedup_by(|a, b| (a.0 - b.0).abs() < 1e-3);
    if starts.first().is_none_or(|s| s.0 > 1e-3) {
        let e = starts.first().map(|s| s.1).unwrap_or(0.0);
        starts.insert(0, (0.0, e));
    }
    let n = starts.len();
    let e: Vec<f32> = starts.iter().map(|s| s.1).collect();
    let mut labels = vec![Label::Main; n];
    if n == 2 {
        labels = if e[0] < e[1] { vec![Label::Intro, Label::Main] } else { vec![Label::Main, Label::Outro] };
    } else if n >= 3 {
        labels[0] = Label::Intro;
        labels[n - 1] = Label::Outro;
        let middle = &e[1..n - 1];
        let med = median(middle);
        let (drop_i, drop_e) =
            middle.iter().enumerate().fold((0usize, f32::MIN), |acc, (i, x)| if *x > acc.1 { (i, *x) } else { acc });
        let drop_i = drop_i + 1;
        let stands_out = middle.len() == 1 && drop_e > 0.0 && drop_e >= DROP_RISE * e[0].max(e[n - 1])
            || middle.len() > 1 && med > 0.0 && drop_e >= DROP_RISE * med;
        if stands_out {
            labels[drop_i] = Label::Drop;
            let before = drop_i - 1;
            if before >= 1 && e[before] < drop_e && e[before] > e[before - 1] {
                labels[before] = Label::Build;
            }
            for i in 1..n - 1 {
                if labels[i] == Label::Main && e[i] < BREAKDOWN_SHARE * drop_e {
                    labels[i] = Label::Breakdown;
                }
            }
        }
    }
    (0..n)
        .map(|i| {
            let start = starts[i].0;
            let end = if i + 1 < n { starts[i + 1].0 } else { duration };
            Section { start_s: start, end_s: end, label: labels[i], bars: bars_of(end - start, bpm) }
        })
        .collect()
}

/// Neighbouring sections with the same label merged (for the prompt).
pub fn merged(sections: &[Section]) -> Vec<Section> {
    let mut out: Vec<Section> = Vec::new();
    for s in sections {
        match out.last_mut() {
            Some(last) if last.label == s.label => {
                last.end_s = s.end_s;
                last.bars += s.bars;
            }
            _ => out.push(s.clone()),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn labels(b: &[f32], e: &[f32], d: f32) -> Vec<Label> {
        label_sections(b, e, d, 120.0).into_iter().map(|s| s.label).collect()
    }

    #[test]
    fn a_classic_dance_shape() {
        use Label::*;
        // intro, build, drop, breakdown, drop, outro
        let got = labels(&[0.0, 30.0, 45.0, 75.0, 90.0, 120.0], &[0.2, 0.4, 0.9, 0.3, 0.85, 0.25], 135.0);
        assert_eq!(got, [Intro, Build, Drop, Breakdown, Main, Outro]);
    }

    #[test]
    fn flat_energy_has_no_drop() {
        use Label::*;
        assert_eq!(labels(&[0.0, 20.0, 40.0, 60.0], &[0.5, 0.52, 0.51, 0.5], 80.0), [Intro, Main, Main, Outro]);
    }

    #[test]
    fn one_and_two_sections() {
        use Label::*;
        assert_eq!(labels(&[0.0], &[0.5], 60.0), [Main]);
        assert_eq!(labels(&[0.0, 20.0], &[0.2, 0.6], 60.0), [Intro, Main]);
        assert_eq!(labels(&[0.0, 40.0], &[0.6, 0.2], 60.0), [Main, Outro]);
        assert!(label_sections(&[0.0], &[0.5], 0.0, 120.0).is_empty());
    }

    #[test]
    fn a_build_needs_rising_energy() {
        use Label::*;
        // The section before the drop is quieter than the one before it: no
        // build; both sit well below the drop, so they are breakdowns.
        assert_eq!(
            labels(&[0.0, 20.0, 40.0, 60.0, 80.0], &[0.3, 0.6, 0.5, 0.95, 0.3], 100.0),
            [Intro, Breakdown, Breakdown, Drop, Outro]
        );
        // Rising into the drop: a build.
        assert_eq!(
            labels(&[0.0, 20.0, 40.0, 60.0, 80.0], &[0.3, 0.5, 0.6, 0.95, 0.3], 100.0),
            [Intro, Breakdown, Build, Drop, Outro]
        );
    }

    #[test]
    fn starts_are_cleaned_and_bars_counted() {
        // Unsorted, a duplicate, one past the end, no 0.
        let s = label_sections(&[16.0, 8.0, 8.0, 99.0], &[0.5, 0.4, 0.4, 0.1], 32.0, 120.0);
        let starts: Vec<f32> = s.iter().map(|x| x.start_s).collect();
        assert_eq!(starts, [0.0, 8.0, 16.0]);
        // 8 s at 120 bpm = 4 bars; 16 s = 8 bars.
        assert_eq!(s.iter().map(|x| x.bars).collect::<Vec<_>>(), [4, 4, 8]);
        assert_eq!(bars_of(10.0, 0.0), 0);
    }

    #[test]
    fn equal_neighbours_merge() {
        let s = label_sections(&[0.0, 20.0, 40.0, 60.0], &[0.5, 0.52, 0.51, 0.5], 80.0, 120.0);
        let m = merged(&s);
        assert_eq!(m.len(), 3);
        assert_eq!(m[1].label, Label::Main);
        assert_eq!(m[1].bars, 20);
    }
}
