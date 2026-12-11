//! Loudness after ITU-R BS.1770-4 and the export gain.
//!
//! Integrated loudness: K-weighting (high shelf + high pass, coefficients
//! computed for the actual sample rate — at 48 kHz they equal the table in the
//! standard), mean square per 400-ms block with 75 % overlap, absolute gate
//! −70 LUFS, relative gate −10 LU. True peak: 4× oversampling with a windowed
//! sinc interpolator (BS.1770-4 Annex 2), maximum magnitude over all phases.
//!
//! The export applies **one** gain toward −14 LUFS and lowers it when the
//! true peak would end above −1 dBTP — no limiter, no colouring; the receipt
//! states the loudness that was actually reached.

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
}

/// Measures, applies the gain in place and measures the true peak again.
pub fn normalise(samples: &mut [f32], channels: u16, rate: u32) -> Normalised {
    let measured = integrated(samples, channels, rate);
    let peak = true_peak_dbtp(samples, channels);
    let (gain, achieved) = normalise_gain(measured, peak, TARGET_LUFS, CEILING_DBTP);
    apply_gain(samples, gain);
    Normalised { target_lufs: TARGET_LUFS, achieved_lufs: achieved, true_peak_dbtp: peak + gain, gain_db: gain }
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
}
