//! Loudness after ITU-R BS.1770-4 and the export gain.
//!
//! Integrated loudness: K-weighting (high shelf + high pass, coefficients
//! computed for the actual sample rate — at 48 kHz they equal the table in the
//! standard), mean square per 400-ms block with 75 % overlap, absolute gate
//! −70 LUFS, relative gate −10 LU. True peak: 4× oversampling with a windowed
//! sinc interpolator (BS.1770-4 Annex 2), maximum magnitude over all phases.
//!
//! Without the limiter the export applies **one** gain toward −14 LUFS and
//! lowers it when the true peak would end above −1 dBTP — no colouring. With
//! the limiter (default since v0.304.0) the full gain goes on and a look-ahead
//! peak limiter keeps the true peak at the ceiling, reducing at most
//! [`MAX_LIMIT_DB`]; a quieter result is preferred over audible squashing.
//! The receipt states the loudness that was actually reached.

/// Export target and ceiling (spec "Lautheit").
pub const TARGET_LUFS: f64 = -14.0;
pub const CEILING_DBTP: f64 = -1.0;

#[derive(Clone, Copy)]
struct Biquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
}

impl Biquad {
    fn run(&self, x: &mut [f64]) {
        let (mut x1, mut x2, mut y1, mut y2) = (0.0, 0.0, 0.0, 0.0);
        for v in x.iter_mut() {
            let x0 = *v;
            let y0 = self.b0 * x0 + self.b1 * x1 + self.b2 * x2 - self.a1 * y1 - self.a2 * y2;
            x2 = x1;
            x1 = x0;
            y2 = y1;
            y1 = y0;
            *v = y0;
        }
    }
}

/// The two K-weighting stages for `rate` (pre-filter high shelf, RLB high pass).
fn k_weighting(rate: u32) -> [Biquad; 2] {
    let fs = rate as f64;
    // Stage 1: high shelf, +4 dB above ~1.7 kHz.
    let (f0, g, q) = (1681.974450955533, 3.999843853973347, 0.7071752369554196);
    let k = (std::f64::consts::PI * f0 / fs).tan();
    let vh = 10f64.powf(g / 20.0);
    let vb = vh.powf(0.4996667741545416);
    let a0 = 1.0 + k / q + k * k;
    let shelf = Biquad {
        b0: (vh + vb * k / q + k * k) / a0,
        b1: 2.0 * (k * k - vh) / a0,
        b2: (vh - vb * k / q + k * k) / a0,
        a1: 2.0 * (k * k - 1.0) / a0,
        a2: (1.0 - k / q + k * k) / a0,
    };
    // Stage 2: high pass ~38 Hz.
    let (f0, q) = (38.13547087602444, 0.5003270373238773);
    let k = (std::f64::consts::PI * f0 / fs).tan();
    let a0 = 1.0 + k / q + k * k;
    let hp = Biquad {
        b0: 1.0,
        b1: -2.0,
        b2: 1.0,
        a1: 2.0 * (k * k - 1.0) / a0,
        a2: (1.0 - k / q + k * k) / a0,
    };
    [shelf, hp]
}

fn channel(samples: &[f32], channels: usize, c: usize) -> Vec<f64> {
    samples.iter().skip(c).step_by(channels).map(|&s| s as f64).collect()
}

/// Integrated loudness in LUFS; `None` when no block passes the absolute gate
/// (silence or nearly so).
pub fn integrated(samples: &[f32], channels: u16, rate: u32) -> Option<f64> {
    integrated_gated(samples, channels, rate, true)
}

fn integrated_gated(samples: &[f32], channels: u16, rate: u32, relative_gate: bool) -> Option<f64> {
    let ch = channels.max(1) as usize;
    let frames = samples.len() / ch;
    let block = (rate as f64 * 0.4).round() as usize;
    let step = (rate as f64 * 0.1).round() as usize;
    if block == 0 || frames < block {
        return None;
    }
    // Per channel: K-weighted squares, then a running sum for the blocks.
    let filters = k_weighting(rate);
    let mut sums: Vec<f64> = vec![0.0; (frames - block) / step + 1];
    for c in 0..ch {
        let mut x = channel(samples, ch, c);
        for f in &filters {
            f.run(&mut x);
        }
        let mut prefix = Vec::with_capacity(x.len() + 1);
        prefix.push(0.0f64);
        let mut acc = 0.0;
        for v in &x {
            acc += v * v;
            prefix.push(acc);
        }
        for (j, s) in sums.iter_mut().enumerate() {
            let a = j * step;
            *s += (prefix[a + block] - prefix[a]) / block as f64;
        }
    }
    let lufs = |z: f64| -0.691 + 10.0 * z.log10();
    let abs: Vec<f64> = sums.into_iter().filter(|&z| z > 0.0 && lufs(z) > -70.0).collect();
    if abs.is_empty() {
        return None;
    }
    let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
    if !relative_gate {
        return Some(lufs(mean(&abs)));
    }
    let gate = lufs(mean(&abs)) - 10.0;
    let rel: Vec<f64> = abs.into_iter().filter(|&z| lufs(z) > gate).collect();
    (!rel.is_empty()).then(|| lufs(mean(&rel)))
}

/// Half length of the interpolator in input samples (32 taps per phase).
const TP_HALF: i64 = 16;
const TP_OVERSAMPLE: usize = 4;

/// Taps of the interpolation filter for fractional position `frac` (0..1):
/// Hann-windowed sinc, normalised to unit DC gain.
fn tp_taps(frac: f64) -> Vec<f64> {
    let mut h: Vec<f64> = (-TP_HALF + 1..=TP_HALF)
        .map(|k| {
            let t = k as f64 - frac;
            let sinc = if t.abs() < 1e-12 {
                1.0
            } else {
                (std::f64::consts::PI * t).sin() / (std::f64::consts::PI * t)
            };
            let w = 0.5 * (1.0 + (std::f64::consts::PI * t / TP_HALF as f64).cos());
            sinc * w
        })
        .collect();
    let sum: f64 = h.iter().sum();
    for v in &mut h {
        *v /= sum;
    }
    h
}

/// True peak in dBTP (−∞ for silence): the largest magnitude of the 4×
/// oversampled signal, every channel.
pub fn true_peak_dbtp(samples: &[f32], channels: u16) -> f64 {
    let ch = channels.max(1) as usize;
    let phases: Vec<Vec<f64>> = (1..TP_OVERSAMPLE).map(|p| tp_taps(p as f64 / TP_OVERSAMPLE as f64)).collect();
    let mut peak = 0.0f64;
    for c in 0..ch {
        let x = channel(samples, ch, c);
        let n = x.len() as i64;
        for i in 0..n {
            peak = peak.max(x[i as usize].abs());
            for taps in &phases {
                let mut acc = 0.0;
                for (t, h) in taps.iter().enumerate() {
                    let j = i + (t as i64 - TP_HALF + 1);
                    if j >= 0 && j < n {
                        acc += x[j as usize] * h;
                    }
                }
                peak = peak.max(acc.abs());
            }
        }
    }
    if peak <= 0.0 {
        f64::NEG_INFINITY
    } else {
        20.0 * peak.log10()
    }
}

/// Sample peak in dBFS (the comparison value for the true-peak test).
#[cfg(test)]
pub fn sample_peak_dbfs(samples: &[f32]) -> f64 {
    let p = samples.iter().fold(0.0f32, |m, s| m.max(s.abs())) as f64;
    if p <= 0.0 { f64::NEG_INFINITY } else { 20.0 * p.log10() }
}

/// The gain toward `target`, lowered so the true peak stays at or below
/// `ceiling`. Returns `(gain_db, achieved_lufs)`; unmeasurable loudness →
/// no gain.
pub fn normalise_gain(measured: Option<f64>, peak_dbtp: f64, target: f64, ceiling: f64) -> (f64, Option<f64>) {
    let Some(m) = measured else { return (0.0, None) };
    let mut gain = target - m;
    if peak_dbtp.is_finite() && peak_dbtp + gain > ceiling {
        gain = ceiling - peak_dbtp;
    }
    (gain, Some(m + gain))
}

/// Multiplies every sample by `gain_db`.
pub fn apply_gain(samples: &mut [f32], gain_db: f64) {
    let g = 10f64.powf(gain_db / 20.0) as f32;
    for s in samples {
        *s *= g;
    }
}

/// What the export measured and did.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
pub struct Normalised {
    pub target_lufs: f64,
    pub achieved_lufs: Option<f64>,
    pub true_peak_dbtp: f64,
    pub gain_db: f64,
    /// Largest gain reduction of the limiter in dB (0 = it never acted or
    /// was off).
    pub limited_db: f64,
}

/// Measures, applies the gain in place and measures the true peak again.
pub fn normalise(samples: &mut [f32], channels: u16, rate: u32) -> Normalised {
    let measured = integrated(samples, channels, rate);
    let peak = true_peak_dbtp(samples, channels);
    let (gain, achieved) = normalise_gain(measured, peak, TARGET_LUFS, CEILING_DBTP);
    apply_gain(samples, gain);
    Normalised { target_lufs: TARGET_LUFS, achieved_lufs: achieved, true_peak_dbtp: peak + gain, gain_db: gain, limited_db: 0.0 }
}

/// Most gain reduction the limiter may apply; beyond it the gain is lowered.
pub const MAX_LIMIT_DB: f64 = 6.0;
/// Look-ahead / attack of the limiter (each side of a peak).
pub const LIMIT_LOOKAHEAD_MS: f64 = 5.0;
/// Release time constant.
pub const LIMIT_RELEASE_MS: f64 = 80.0;

/// The gain for the limiter path: full way to `target`, but never more than
/// `MAX_LIMIT_DB` of overshoot for the limiter to take away. Pure.
pub fn limiter_gain(measured: Option<f64>, peak_dbtp: f64, target: f64, ceiling: f64) -> f64 {
    let Some(m) = measured else { return 0.0 };
    let mut gain = target - m;
    if peak_dbtp.is_finite() && peak_dbtp + gain > ceiling + MAX_LIMIT_DB {
        gain = ceiling + MAX_LIMIT_DB - peak_dbtp;
    }
    gain
}

/// Per-frame gain (≤ 1) that keeps every sample at or below `threshold`
/// (linear). Linked across channels, look-ahead `look` frames on each side:
/// the envelope is the minimum of the needed gains in a centred window,
/// averaged over the same window (so it never exceeds what any frame
/// needs), then released exponentially. `circular` treats the signal as a
/// loop, so the envelope continues across the seam. Pure.
pub fn limiter_envelope(samples: &[f32], channels: u16, threshold: f64, look: usize, release_frames: f64, circular: bool) -> Vec<f64> {
    let ch = channels.max(1) as usize;
    let n = samples.len() / ch;
    if n == 0 {
        return Vec::new();
    }
    let need_at = |i: usize| -> f64 {
        let f = &samples[i * ch..i * ch + ch];
        let p = f.iter().fold(0.0f64, |m, s| m.max(f64::from(s.abs())));
        if p > threshold { threshold / p } else { 1.0 }
    };
    // Work on one copy (straight) or three copies (loop) and keep the middle.
    let copies = if circular { 3 } else { 1 };
    let total = n * copies;
    let need: Vec<f64> = (0..total).map(|k| need_at(k % n)).collect();
    // Sliding minimum over [i-look, i+look].
    let mut minw = vec![1.0f64; total];
    let mut dq: std::collections::VecDeque<usize> = std::collections::VecDeque::new();
    let mut next = 0usize;
    for (i, slot) in minw.iter_mut().enumerate() {
        let hi = (i + look).min(total - 1);
        while next <= hi {
            while dq.back().is_some_and(|&b| need[b] >= need[next]) {
                dq.pop_back();
            }
            dq.push_back(next);
            next += 1;
        }
        let lo = i.saturating_sub(look);
        while dq.front().is_some_and(|&f| f < lo) {
            dq.pop_front();
        }
        *slot = need[*dq.front().expect("window not empty")];
    }
    // Box average of the minimum over the same window (prefix sums).
    let mut pre = vec![0.0f64; total + 1];
    for i in 0..total {
        pre[i + 1] = pre[i] + minw[i];
    }
    let mut env = vec![1.0f64; total];
    let coef = if release_frames > 0.0 { 1.0 - (-1.0 / release_frames).exp() } else { 1.0 };
    let mut prev = 1.0f64;
    for (i, slot) in env.iter_mut().enumerate() {
        let lo = i.saturating_sub(look);
        let hi = (i + look).min(total - 1);
        let avg = (pre[hi + 1] - pre[lo]) / (hi + 1 - lo) as f64;
        let released = prev + (1.0 - prev) * coef;
        let g = avg.min(released).min(1.0);
        *slot = g;
        prev = g;
    }
    if circular { env[n..2 * n].to_vec() } else { env }
}

/// Gain toward −14 LUFS plus the limiter; checks the true peak afterwards and
/// tightens the threshold until it is at or below the ceiling. Limiting takes
/// a little loudness away, so the gain is raised again (up to three rounds)
/// while the result is short of the target and the limiter has room left
/// under [`MAX_LIMIT_DB`]. In place.
pub fn normalise_limited(samples: &mut [f32], channels: u16, rate: u32, circular: bool) -> Normalised {
    let measured = integrated(samples, channels, rate);
    let peak = true_peak_dbtp(samples, channels);
    let mut gain = limiter_gain(measured, peak, TARGET_LUFS, CEILING_DBTP);
    let max_gain = if peak.is_finite() { CEILING_DBTP + MAX_LIMIT_DB - peak } else { gain };
    let original = samples.to_vec();
    let look = ((LIMIT_LOOKAHEAD_MS / 1000.0) * f64::from(rate)).round().max(1.0) as usize;
    let release = LIMIT_RELEASE_MS / 1000.0 * f64::from(rate);
    let mut out = Normalised { target_lufs: TARGET_LUFS, achieved_lufs: measured, true_peak_dbtp: peak, gain_db: 0.0, limited_db: 0.0 };
    for _ in 0..3 {
        samples.copy_from_slice(&original);
        apply_gain(samples, gain);
        let (tp, limited) = limit_to_ceiling(samples, channels, look, release, circular);
        let achieved = integrated(samples, channels, rate);
        out = Normalised { target_lufs: TARGET_LUFS, achieved_lufs: achieved, true_peak_dbtp: tp, gain_db: gain, limited_db: limited };
        let Some(a) = achieved else { break };
        let short = TARGET_LUFS - a;
        let room = (max_gain - gain).min(MAX_LIMIT_DB - limited);
        if short < 0.1 || room < 0.1 {
            break;
        }
        gain += short.min(room);
    }
    out
}

/// Runs the limiter on `samples` (already gained) until the true peak is at
/// or under the ceiling. Returns `(true_peak_dbtp, largest_reduction_db)`.
fn limit_to_ceiling(samples: &mut [f32], channels: u16, look: usize, release: f64, circular: bool) -> (f64, f64) {
    let gained = samples.to_vec();
    let ch = channels.max(1) as usize;
    // Sample peaks a little under the ceiling leave room for the peaks
    // between samples; the loop closes any gap that is left.
    let mut thr_db = CEILING_DBTP - 0.3;
    let mut limited = 0.0f64;
    let mut tp = true_peak_dbtp(samples, channels);
    for _ in 0..5 {
        if tp <= CEILING_DBTP + 1e-6 {
            break;
        }
        samples.copy_from_slice(&gained);
        let env = limiter_envelope(samples, channels, 10f64.powf(thr_db / 20.0), look, release, circular);
        let mut min_g = 1.0f64;
        for (i, g) in env.iter().enumerate() {
            min_g = min_g.min(*g);
            for s in &mut samples[i * ch..i * ch + ch] {
                *s = (f64::from(*s) * g) as f32;
            }
        }
        limited = -20.0 * min_g.log10();
        tp = true_peak_dbtp(samples, channels);
        thr_db -= (tp - CEILING_DBTP).max(0.0) + 0.1;
    }
    (tp, limited.max(0.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SR: u32 = 48_000;

    fn stereo_sine(freq: f64, dbfs: f64, secs: f64, phase: f64) -> Vec<f32> {
        let a = 10f64.powf(dbfs / 20.0);
        let n = (secs * SR as f64) as usize;
        let mut v = Vec::with_capacity(n * 2);
        for i in 0..n {
            let s = (a * (2.0 * std::f64::consts::PI * freq * i as f64 / SR as f64 + phase).sin()) as f32;
            v.push(s);
            v.push(s);
        }
        v
    }

    #[test]
    fn coefficients_at_48k_match_the_standard() {
        let [s, h] = k_weighting(48_000);
        assert!((s.b0 - 1.53512485958697).abs() < 1e-9);
        assert!((s.b1 + 2.69169618940638).abs() < 1e-9);
        assert!((s.b2 - 1.19839281085285).abs() < 1e-9);
        assert!((s.a1 + 1.69065929318241).abs() < 1e-9);
        assert!((s.a2 - 0.73248077421585).abs() < 1e-9);
        assert!((h.a1 + 1.99004745483398).abs() < 1e-9);
        assert!((h.a2 - 0.99007225036621).abs() < 1e-9);
    }

    /// EBU Tech 3341, cases 1 and 2.
    #[test]
    fn ebu_3341_sines() {
        for db in [-23.0, -33.0] {
            let l = integrated(&stereo_sine(1000.0, db, 20.0, 0.0), 2, SR).unwrap();
            assert!((l - db).abs() <= 0.1, "{db}: {l}");
        }
    }

    /// EBU Tech 3341 case 3 shape: quiet edges below the relative gate do
    /// not pull the result down.
    #[test]
    fn the_relative_gate_drops_quiet_passages() {
        let mut v = stereo_sine(1000.0, -36.0, 10.0, 0.0);
        v.extend(stereo_sine(1000.0, -23.0, 60.0, 0.0));
        v.extend(stereo_sine(1000.0, -36.0, 10.0, 0.0));
        let l = integrated(&v, 2, SR).unwrap();
        assert!((l + 23.0).abs() <= 0.1, "{l}");
        // Counter-check: without the relative gate the quiet parts count.
        let ungated = integrated_gated(&v, 2, SR, false).unwrap();
        assert!(ungated < -23.3, "{ungated}");
    }

    #[test]
    fn silence_has_no_loudness() {
        assert_eq!(integrated(&vec![0.0; 48_000 * 2 * 2], 2, SR), None);
        assert_eq!(integrated(&vec![0.0; 100], 2, SR), None);
        assert_eq!(true_peak_dbtp(&[0.0; 10], 2), f64::NEG_INFINITY);
    }

    /// A sine at fs/4 sampled at 45° never hits its crest: the samples sit at
    /// ±0.707 of the amplitude, the true peak is the amplitude.
    #[test]
    fn inter_sample_peaks_are_found() {
        let v = stereo_sine(12_000.0, -6.0, 0.5, std::f64::consts::FRAC_PI_4);
        let sample = sample_peak_dbfs(&v);
        let tp = true_peak_dbtp(&v, 2);
        assert!((sample + 9.01).abs() < 0.05, "{sample}");
        assert!(tp > sample + 2.5, "true {tp} vs sample {sample}");
        assert!((tp + 6.0).abs() < 0.3, "{tp}");
    }

    #[test]
    fn the_ceiling_lowers_the_gain() {
        // Quiet track with a loud peak: the ceiling binds.
        let (g, a) = normalise_gain(Some(-20.0), -2.0, -14.0, -1.0);
        assert!((g - 1.0).abs() < 1e-9 && (a.unwrap() + 19.0).abs() < 1e-9);
        // Plenty of headroom: the target wins.
        let (g, a) = normalise_gain(Some(-20.0), -12.0, -14.0, -1.0);
        assert!((g - 6.0).abs() < 1e-9 && (a.unwrap() + 14.0).abs() < 1e-9);
        // Too loud: turned down.
        let (g, _) = normalise_gain(Some(-8.0), -0.5, -14.0, -1.0);
        assert!((g + 6.0).abs() < 1e-9);
        assert_eq!(normalise_gain(None, -3.0, -14.0, -1.0), (0.0, None));
    }

    #[test]
    fn normalise_reaches_the_target() {
        let mut v = stereo_sine(1000.0, -30.0, 10.0, 0.0);
        let n = normalise(&mut v, 2, SR);
        let after = integrated(&v, 2, SR).unwrap();
        assert!((after - TARGET_LUFS).abs() < 0.05, "{after}");
        assert!((n.achieved_lufs.unwrap() - after).abs() < 0.05);
        assert!(n.true_peak_dbtp <= CEILING_DBTP + 1e-9);
    }

    /// A sine bed with short spikes every half second (a drum-like crest).
    fn spiky(bed_dbfs: f64, spike_dbfs: f64, secs: f64) -> Vec<f32> {
        let mut v = stereo_sine(220.0, bed_dbfs, secs, 0.0);
        let a = 10f64.powf(spike_dbfs / 20.0) as f32;
        let every = SR as usize / 2;
        for start in (every / 2..v.len() / 2).step_by(every) {
            for k in 0..48 {
                let i = (start + k) * 2;
                if i + 1 < v.len() {
                    let s = if k % 2 == 0 { a } else { -a };
                    v[i] = s;
                    v[i + 1] = s;
                }
            }
        }
        v
    }

    #[test]
    fn the_limiter_gain_leaves_it_at_most_six_db_to_take_away() {
        assert_eq!(limiter_gain(Some(-20.0), -10.0, -14.0, -1.0), 6.0);
        // Full way would put the peak 9 dB over the ceiling: capped at 6.
        assert!((limiter_gain(Some(-24.0), -2.0, -14.0, -1.0) - 7.0).abs() < 1e-9);
        assert_eq!(limiter_gain(None, -3.0, -14.0, -1.0), 0.0);
    }

    #[test]
    fn the_envelope_never_lets_a_sample_over_the_threshold() {
        let x = spiky(-12.0, 0.0, 2.0);
        let thr = 0.5;
        let env = limiter_envelope(&x, 2, thr, 240, 3840.0, false);
        assert_eq!(env.len(), x.len() / 2);
        for (i, g) in env.iter().enumerate() {
            assert!(*g <= 1.0 && *g > 0.0);
            for c in 0..2 {
                assert!(f64::from(x[i * 2 + c].abs()) * g <= thr + 1e-9, "frame {i}");
            }
        }
        // Long after a spike (and before the look-ahead of the next one) the
        // bed passes untouched again.
        assert!(env[36_000 - 600] > 0.99, "{}", env[36_000 - 600]);
    }

    #[test]
    fn a_quiet_signal_is_left_alone() {
        let x = stereo_sine(220.0, -20.0, 1.0, 0.0);
        assert!(limiter_envelope(&x, 2, 0.5, 240, 3840.0, false).iter().all(|g| *g == 1.0));
    }

    #[test]
    fn a_loop_envelope_continues_across_the_seam() {
        // One spike right after the seam: a loop must already duck the last
        // frames before it, a straight signal must not.
        let mut x = stereo_sine(220.0, -30.0, 0.5, 0.0);
        for k in 0..4 {
            x[k * 2] = 0.9;
            x[k * 2 + 1] = 0.9;
        }
        let n = x.len() / 2;
        let looped = limiter_envelope(&x, 2, 0.5, 240, 3840.0, true);
        let straight = limiter_envelope(&x, 2, 0.5, 240, 3840.0, false);
        assert!(looped[n - 10] < 0.99, "{}", looped[n - 10]);
        assert!(straight[n - 10] > 0.999);
    }

    #[test]
    fn the_limiter_reaches_the_target_where_plain_gain_cannot() {
        let mut plain = spiky(-18.0, -4.0, 6.0);
        let mut lim = plain.clone();
        let p = normalise(&mut plain, 2, SR);
        let l = normalise_limited(&mut lim, 2, SR, false);
        let pl = p.achieved_lufs.unwrap();
        let ll = l.achieved_lufs.unwrap();
        assert!(ll > pl + 1.0, "limited {ll} vs plain {pl}");
        assert!((ll - TARGET_LUFS).abs() < 0.6, "{ll}");
        assert!(l.true_peak_dbtp <= CEILING_DBTP + 1e-6, "{}", l.true_peak_dbtp);
        assert!(true_peak_dbtp(&lim, 2) <= CEILING_DBTP + 1e-6);
        assert!(l.limited_db > 0.5 && l.limited_db <= MAX_LIMIT_DB + 1.0, "{}", l.limited_db);
    }

    #[test]
    fn a_very_peaky_signal_stops_at_six_db_of_limiting() {
        let mut x = spiky(-34.0, 0.0, 4.0);
        let l = normalise_limited(&mut x, 2, SR, false);
        assert!(l.true_peak_dbtp <= CEILING_DBTP + 1e-6);
        assert!(l.limited_db <= MAX_LIMIT_DB + 1.0, "{}", l.limited_db);
        // It stays under the target instead of squashing harder.
        assert!(l.achieved_lufs.unwrap() < TARGET_LUFS - 1.0);
    }
}
