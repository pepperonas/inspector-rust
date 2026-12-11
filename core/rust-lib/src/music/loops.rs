//! Seamless loops cut on bar boundaries.
//!
//! The bar grid comes from the beats the analysis found in the **variant**
//! (4/4, the bar phase is the beat phase with the largest onset sum). The cut
//! `[s, e)` lies exactly on sample positions; the loop length is
//! `bars × 4 × 60/BPM × rate` rounded. The first `X` samples (30 ms) are an
//! equal-power crossfade with the material **after** `e`
//! (`out[i] = a[s+i]·sin + a[e+i]·cos`), so the wrap `out[last] → out[0]` is
//! the same transition as `a[e−1] → a[e]` in the original.
//!
//! Only WAV: AAC and MP3 add encoder delay and padding, which puts a gap at
//! the seam.

/// Loop lengths the panel offers.
pub const LOOP_BARS: [u32; 4] = [4, 8, 16, 32];
pub const XFADE_MS: u32 = 30;

/// Loop length in samples: `bars × 4 beats × 60/bpm × rate`, rounded.
pub fn loop_len(bars: u32, bpm: f64, rate: u32) -> usize {
    (bars as f64 * 4.0 * 60.0 / bpm * rate as f64).round() as usize
}

/// Bar starts in seconds: every fourth beat from the bar phase.
pub fn bar_grid(beats_s: &[f32], downbeat_phase: u8) -> Vec<f32> {
    beats_s.iter().skip(downbeat_phase as usize % 4).step_by(4).copied().collect()
}

/// The tempo the loop length uses: the job's own tempo when the measured one
/// agrees within 4 % (the model followed it; the grid is exact), otherwise
/// the measured tempo, folded into the job tempo's octave when that agrees.
pub fn loop_bpm(job_bpm: Option<u16>, measured: f32) -> Option<f64> {
    let m = measured as f64;
    if let Some(j) = job_bpm.map(|b| b as f64).filter(|b| *b > 0.0) {
        for f in [1.0, 2.0, 0.5] {
            if ((m * f) / j - 1.0).abs() <= 0.04 {
                return Some(j);
            }
        }
    }
    (m.is_finite() && (40.0..=240.0).contains(&m)).then_some(m)
}

/// Where a loop of `bars` starting at bar `start_bar` begins and ends (in
/// frames). Needs `end + xfade` frames of material.
pub fn plan(
    grid_s: &[f32],
    start_bar: usize,
    bars: u32,
    bpm: f64,
    rate: u32,
    frames: usize,
    xfade: usize,
) -> Result<(usize, usize), &'static str> {
    if !LOOP_BARS.contains(&bars) {
        return Err("music.bad_loop");
    }
    let s = *grid_s.get(start_bar).ok_or("music.bad_loop")?;
    let start = (s as f64 * rate as f64).round().max(0.0) as usize;
    let end = start + loop_len(bars, bpm, rate);
    if end + xfade > frames {
        return Err("music.loop_too_long");
    }
    Ok((start, end))
}

/// Cuts `[start, end)` (frames) from interleaved `a` with an equal-power
/// crossfade of `xfade` frames against the material after `end`.
pub fn cut_loop(a: &[f32], channels: u16, start: usize, end: usize, xfade: usize) -> Result<Vec<f32>, &'static str> {
    let ch = channels.max(1) as usize;
    let frames = a.len() / ch;
    if start >= end || end + xfade > frames || xfade > end - start {
        return Err("music.loop_too_long");
    }
    let mut out = a[start * ch..end * ch].to_vec();
    for i in 0..xfade {
        let th = std::f64::consts::FRAC_PI_2 * i as f64 / xfade as f64;
        let (fade_in, fade_out) = (th.sin() as f32, th.cos() as f32);
        for c in 0..ch {
            out[i * ch + c] = a[(start + i) * ch + c] * fade_in + a[(end + i) * ch + c] * fade_out;
        }
    }
    Ok(out)
}

#[cfg(test)]
/// High-pass energy (first difference, mono mix) of the 10-ms window across
/// the wrap when the loop plays twice, relative to the median 10-ms window.
/// ~1 = seamless; a click shows as several times the median.
pub fn seam_click_ratio(loop_: &[f32], channels: u16, rate: u32) -> f64 {
    let ch = channels.max(1) as usize;
    let mono: Vec<f64> = loop_.chunks_exact(ch).map(|f| f.iter().map(|&s| s as f64).sum::<f64>() / ch as f64).collect();
    let n = mono.len();
    let w = (rate as usize / 100).max(2);
    if n < 4 * w {
        return f64::INFINITY;
    }
    let twice: Vec<f64> = mono.iter().chain(mono.iter()).copied().collect();
    let diff: Vec<f64> = twice.windows(2).map(|p| (p[1] - p[0]).powi(2)).collect();
    let energy = |from: usize| diff[from..from + w].iter().sum::<f64>();
    let seam = energy(n - w / 2);
    // Windows inside the first copy that stay clear of the seam.
    let mut rest: Vec<f64> = (w..n - 2 * w).step_by(w).map(energy).collect();
    rest.sort_by(|a, b| a.total_cmp(b));
    let median = rest[rest.len() / 2];
    if median <= 0.0 {
        return if seam <= 0.0 { 1.0 } else { f64::INFINITY };
    }
    seam / median
}

#[cfg(test)]
/// High-pass energy of the 10-ms window across `at` in mono-mixed `a`.
fn window_energy(mono: &[f64], at: usize, w: usize) -> f64 {
    let from = at.saturating_sub(w / 2);
    let to = (from + w).min(mono.len().saturating_sub(1));
    (from..to).map(|i| (mono[i + 1] - mono[i]).powi(2)).sum()
}

#[cfg(test)]
fn mono_of(a: &[f32], ch: usize) -> Vec<f64> {
    a.chunks_exact(ch).map(|f| f.iter().map(|&s| s as f64).sum::<f64>() / ch as f64).collect()
}

#[cfg(test)]
/// The seam of `loop_` (cut from `original` at `[start, end)`) against the
/// original's own transition at `end`, after removing the level difference
/// (an export normalises the loop). Music has an onset on most bar lines, so
/// the median window of the loop is the wrong yardstick there; the original
/// at the same bar line is the right one. ~1 = seamless.
pub fn seam_vs_original(loop_: &[f32], original: &[f32], channels: u16, rate: u32, start: usize, end: usize) -> f64 {
    let ch = channels.max(1) as usize;
    let w = (rate as usize / 100).max(2);
    let lp = mono_of(loop_, ch);
    let n = lp.len();
    let orig = mono_of(original, ch);
    if n < 4 * w || end + w >= orig.len() || start >= end {
        return f64::INFINITY;
    }
    let rms = |v: &[f64]| (v.iter().map(|x| x * x).sum::<f64>() / v.len().max(1) as f64).sqrt();
    let g = rms(&lp[w..n]) / rms(&orig[start + w..end]).max(1e-12);
    let twice: Vec<f64> = lp.iter().chain(lp.iter()).copied().collect();
    let seam = window_energy(&twice, n, w);
    let reference = window_energy(&orig, end, w) * g * g;
    if reference <= 0.0 {
        return if seam <= 0.0 { 1.0 } else { f64::INFINITY };
    }
    seam / reference
}

#[cfg(test)]
mod tests {
    use super::*;

    const SR: u32 = 48_000;

    fn sine(freq: f64, secs: f64) -> Vec<f32> {
        let n = (secs * SR as f64) as usize;
        let mut v = Vec::with_capacity(n * 2);
        for i in 0..n {
            let s = (0.5 * (2.0 * std::f64::consts::PI * freq * i as f64 / SR as f64).sin()) as f32;
            v.push(s);
            v.push(s);
        }
        v
    }

    #[test]
    fn loop_length_is_exact() {
        assert_eq!(loop_len(8, 122.0, SR), 755_410);
        assert_eq!(loop_len(4, 120.0, SR), 384_000);
    }

    /// 110.25 cycles per loop: the naive cut jumps from a crest to zero.
    #[test]
    fn the_crossfade_removes_the_click_and_the_naive_cut_does_not() {
        let a = sine(110.25, 1.5);
        let xf = (SR * XFADE_MS / 1000) as usize;
        let (s, e) = (0, SR as usize);
        let smooth = cut_loop(&a, 2, s, e, xf).unwrap();
        assert_eq!(smooth.len() / 2, e - s);
        let good = seam_click_ratio(&smooth, 2, SR);
        let naive = seam_click_ratio(&a[s * 2..e * 2], 2, SR);
        assert!(good <= 1.5, "crossfaded seam {good}");
        assert!(naive > 3.0, "naive seam {naive} — the metric would be blind");
        // The same verdict against the original's own transition.
        let good = seam_vs_original(&smooth, &a, 2, SR, s, e);
        let naive = seam_vs_original(&a[s * 2..e * 2], &a, 2, SR, s, e);
        assert!(good <= 1.5, "crossfaded seam vs original {good}");
        assert!(naive > 3.0, "naive seam vs original {naive}");
    }

    #[test]
    fn the_loop_needs_material_after_its_end() {
        let a = sine(100.0, 1.0);
        let xf = 1440;
        assert_eq!(cut_loop(&a, 2, 0, SR as usize, xf), Err("music.loop_too_long"));
        assert!(cut_loop(&a, 2, 0, SR as usize - xf, xf).is_ok());
        assert_eq!(cut_loop(&a, 2, 10, 10, 0), Err("music.loop_too_long"));
    }

    #[test]
    fn the_grid_starts_on_the_bar_phase() {
        let beats: Vec<f32> = (0..20).map(|i| i as f32 * 0.5).collect();
        assert_eq!(bar_grid(&beats, 1), vec![0.5, 2.5, 4.5, 6.5, 8.5]);
        assert_eq!(bar_grid(&beats, 0)[1], 2.0);
    }

    #[test]
    fn plan_checks_bars_and_length() {
        let grid = vec![0.5, 2.5, 4.5];
        let frames = SR as usize * 20;
        let (s, e) = plan(&grid, 1, 4, 120.0, SR, frames, 1440).unwrap();
        assert_eq!((s, e), (120_000, 120_000 + 384_000));
        assert_eq!(plan(&grid, 0, 5, 120.0, SR, frames, 1440), Err("music.bad_loop"));
        assert_eq!(plan(&grid, 9, 4, 120.0, SR, frames, 1440), Err("music.bad_loop"));
        assert_eq!(plan(&grid, 0, 32, 120.0, SR, frames, 1440), Err("music.loop_too_long"));
    }

    #[test]
    fn the_loop_tempo_prefers_the_job_when_it_agrees() {
        assert_eq!(loop_bpm(Some(122), 121.3), Some(122.0));
        assert_eq!(loop_bpm(Some(122), 61.2), Some(122.0));
        assert_eq!(loop_bpm(Some(122), 100.0), Some(100.0));
        assert_eq!(loop_bpm(None, 98.5), Some(98.5));
        assert_eq!(loop_bpm(None, f32::NAN), None);
    }
}
