//! NoSpeaker — drive the MacBook Force Touch trackpad's haptic motor fast enough
//! (100 Hz – 4 kHz) to vibrate the glass and play audible tones, melodies, beats,
//! and formant-synthesised speech with the speakers completely muted.
//!
//! Inspired by `os6/nospeaker` (MIT, Cody Collier): resolves macOS's private
//! `MultitouchSupport.framework` at runtime via `dlopen` / `dlsym` and plays
//! sine-tone dictionaries through `MTActuationCreateFromDictionary` +
//! `MTActuationActuate`. On non-macOS platforms or Macs without a Force Touch
//! trackpad, `status()` reports `available: false` and `play()` returns a clear
//! error.

use serde::Serialize;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Safe frequency bounds for the Force Touch actuator (Hz).
pub const MIN_HZ: f64 = 80.0;
pub const MAX_HZ: f64 = 4000.0;

/// One harmonic component of an actuation pulse.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tone {
    pub hz: f64,
    pub amp: f64,
}

/// One timed step in a playback sequence.
#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    /// Empty = silence / rest for `ms`.
    pub tones: Vec<Tone>,
    /// Duration of this step in milliseconds.
    pub ms: f64,
    /// Overall drive level in `0.0..=1.0`.
    pub level: f32,
}

/// Snapshot returned to the right-side overlay UI.
#[derive(Debug, Clone, Serialize)]
pub struct NoSpeakerStatus {
    pub available: bool,
    pub playing: bool,
    pub preset: Option<String>,
    pub label: Option<String>,
    pub hz: f64,
    pub progress: f32,
    pub error: Option<String>,
}

struct SharedState {
    playing: bool,
    preset: Option<String>,
    label: Option<String>,
    hz: f64,
    progress: f32,
    error: Option<String>,
}

impl Default for SharedState {
    fn default() -> Self {
        Self {
            playing: false,
            preset: None,
            label: None,
            hz: 0.0,
            progress: 0.0,
            error: None,
        }
    }
}

static STATE: Mutex<SharedState> = Mutex::new(SharedState {
    playing: false,
    preset: None,
    label: None,
    hz: 0.0,
    progress: 0.0,
    error: None,
});

/// Monotonic playback generation — bumped on every `play()` or `stop()` so any
/// older worker thread exits immediately and never clobbers newer state.
static GENERATION: AtomicU64 = AtomicU64::new(0);
static STOP_FLAG: AtomicBool = AtomicBool::new(false);

/// Current playback + hardware status.
pub fn status() -> NoSpeakerStatus {
    let available = platform::is_available();
    let s = STATE.lock().unwrap_or_else(|e| e.into_inner());
    NoSpeakerStatus {
        available,
        playing: s.playing,
        preset: s.preset.clone(),
        label: s.label.clone(),
        hz: s.hz,
        progress: s.progress,
        error: s.error.clone(),
    }
}

/// Stop any active playback immediately.
pub fn stop() -> NoSpeakerStatus {
    STOP_FLAG.store(true, Ordering::SeqCst);
    GENERATION.fetch_add(1, Ordering::SeqCst);
    {
        let mut s = STATE.lock().unwrap_or_else(|e| e.into_inner());
        s.playing = false;
        s.hz = 0.0;
        s.progress = 0.0;
    }
    status()
}

/// Start playing a preset (`"melody"`, `"sweep"`, `"scale"`, `"beat"`, or `"say"`).
/// Stops any currently playing clip first. Returns immediately; playback runs
/// on a dedicated background thread until finished or [`stop`] is called.
pub fn play(preset: &str, text: Option<&str>) -> Result<NoSpeakerStatus, String> {
    if !platform::is_available() {
        return Err("No Force Touch trackpad found (requires macOS with a Force Touch trackpad)".into());
    }

    let (label, steps) = match preset {
        "melody" => ("Retro Chime".to_string(), build_melody()),
        "vivaldi" => ("Vivaldi — Winter (RV 297)".to_string(), build_vivaldi_winter()),
        "italia" => ("Fratelli d'Italia".to_string(), build_italian_anthem()),
        "sweep" => ("Sweep 150–3500 Hz".to_string(), build_sweep()),
        "scale" => ("Arpeggio C4–C6".to_string(), build_scale()),
        "beat" => ("Haptic Beat".to_string(), build_beat()),
        "say" => {
            let line = text
                .map(str::trim)
                .filter(|t| !t.is_empty())
                .unwrap_or("Hello, I am your trackpad.");
            let steps = synthesize_speech_steps(line)?;
            (format!("Say: {line}"), steps)
        }
        other => return Err(format!("unknown nospeaker preset: {other}")),
    };

    // Cancel any previous playback cleanly.
    STOP_FLAG.store(true, Ordering::SeqCst);
    let my_gen = GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
    STOP_FLAG.store(false, Ordering::SeqCst);

    {
        let mut s = STATE.lock().unwrap_or_else(|e| e.into_inner());
        s.playing = true;
        s.preset = Some(preset.to_string());
        s.label = Some(label);
        s.hz = steps
            .first()
            .and_then(|st| st.tones.first())
            .map(|t| t.hz)
            .unwrap_or(0.0);
        s.progress = 0.0;
        s.error = None;
    }

    std::thread::Builder::new()
        .name("ir-nospeaker".into())
        .spawn(move || {
            let res = platform::run_steps(&steps, my_gen);
            let mut s = STATE.lock().unwrap_or_else(|e| e.into_inner());
            if GENERATION.load(Ordering::SeqCst) == my_gen {
                s.playing = false;
                s.hz = 0.0;
                if let Err(e) = res {
                    s.error = Some(e);
                    s.progress = 0.0;
                } else if !STOP_FLAG.load(Ordering::SeqCst) {
                    s.progress = 1.0;
                } else {
                    s.progress = 0.0;
                }
            }
        })
        .map_err(|e| format!("spawn nospeaker thread: {e}"))?;

    Ok(status())
}

// ── Preset builders (pure, unit-tested) ──────────────────────────────────────

/// Convert a MIDI note number (A4 = 69 = 440 Hz) to Hz.
pub fn midi_to_hz(midi: f64) -> f64 {
    440.0 * 2.0_f64.powf((midi - 69.0) / 12.0)
}

fn note_step(midi: f64, ms: f64, level: f32) -> Step {
    let hz = midi_to_hz(midi).clamp(MIN_HZ, MAX_HZ);
    Step {
        tones: vec![Tone { hz, amp: 1.0 }],
        ms,
        level,
    }
}

fn rest_step(ms: f64) -> Step {
    Step {
        tones: Vec::new(),
        ms,
        level: 0.0,
    }
}

/// Short, crisp retro chime melody (~3.2 s) in the trackpad's sweetest 500–2000 Hz band.
pub fn build_melody() -> Vec<Step> {
    // Classic bright pentatonic/retro motif (E6 D6 F#5 G#5 C#6 B5 D5 E5 B5 A5 C#5 E5 A5)
    let notes: &[(f64, f64)] = &[
        (76.0, 140.0), // E5
        (74.0, 140.0), // D5
        (66.0, 260.0), // F#4
        (68.0, 260.0), // G#4
        (73.0, 140.0), // C#5
        (71.0, 140.0), // B4
        (62.0, 260.0), // D4
        (64.0, 260.0), // E4
        (71.0, 140.0), // B4
        (69.0, 140.0), // A4
        (61.0, 260.0), // C#4
        (64.0, 260.0), // E4
        (69.0, 480.0), // A4
    ];
    let mut out = Vec::with_capacity(notes.len() * 2);
    for &(midi, ms) in notes {
        out.push(note_step(midi, ms * 0.85, 0.9));
        out.push(rest_step(ms * 0.15));
    }
    out
}

/// Vivaldi — The Four Seasons, "Winter" (*L'inverno*, Op. 8 No. 4 in F minor,
/// RV 297, Allegro non molto) — the iconic 16th-note storm sequence (~5.4 s),
/// transposed into the trackpad's punchy F4–Bb5 register.
pub fn build_vivaldi_winter() -> Vec<Step> {
    // F4=65, Ab4=68, Bb4=70, C5=72, Db5=73, Eb5=75, E5=76, F5=77, G5=79, Ab5=80, Bb5=82, C6=84
    let mut out = Vec::with_capacity(96);
    let mut push16 = |midi: f64, level: f32| {
        out.push(note_step(midi, 78.0, level));
        out.push(rest_step(14.0));
    };

    // 1. C7/E shivering tension: G5–E5 rapid alternation (1 bar)
    for i in 0..8 {
        push16(if i % 2 == 0 { 79.0 } else { 76.0 }, if i % 4 == 0 { 0.98 } else { 0.85 });
    }
    // 2. Iconic F minor storm descent: Ab5–F5–C5–F5 (×2)
    for _ in 0..2 {
        for &(m, lv) in &[(80.0, 1.0), (77.0, 0.88), (72.0, 0.82), (77.0, 0.88)] {
            push16(m, lv);
        }
    }
    // 3. Db / Gdim surge: Bb5–G5–Db5–G5 (×2)
    for _ in 0..2 {
        for &(m, lv) in &[(82.0, 1.0), (79.0, 0.88), (73.0, 0.82), (79.0, 0.88)] {
            push16(m, lv);
        }
    }
    // 4. Ab / Eb7 cascade: C6–Ab5–Eb5–Ab5 → Bb5–G5–Eb5–G5
    for &(m, lv) in &[
        (84.0, 1.0), (80.0, 0.9), (75.0, 0.84), (80.0, 0.9),
        (82.0, 0.98), (79.0, 0.88), (75.0, 0.82), (79.0, 0.88),
    ] {
        push16(m, lv);
    }
    // 5. F minor → C7 → F minor dramatic cadence
    for &(m, lv) in &[
        (80.0, 0.98), (77.0, 0.88), (72.0, 0.82), (77.0, 0.88),
        (79.0, 0.98), (76.0, 0.88), (72.0, 0.82), (76.0, 0.88),
    ] {
        push16(m, lv);
    }
    // Final accented F5–C5 power chord
    out.push(Step {
        tones: vec![
            Tone { hz: midi_to_hz(77.0), amp: 0.65 }, // F5
            Tone { hz: midi_to_hz(72.0), amp: 0.35 }, // C5
        ],
        ms: 420.0,
        level: 1.0,
    });
    out
}

/// Italian National Anthem (*Il Canto degli Italiani / Fratelli d'Italia*) —
/// the iconic opening melody ("Fratelli d'Italia, l'Italia s'è desta,
/// dell'elmo di Scipio s'è cinta la testa!") in Bb major (~5.8 s).
pub fn build_italian_anthem() -> Vec<Step> {
    // G4=67, A4=69, Bb4=70, C5=72, D5=74, Eb5=75, F5=77, G5=79, Bb5=82
    let notes: &[(f64, f64)] = &[
        // "Fra-tel-li d'I-ta-lia,"
        (65.0, 150.0), // F4 pickup
        (70.0, 290.0), (74.0, 160.0), (74.0, 160.0),
        (77.0, 270.0), (75.0, 120.0), (74.0, 170.0), (72.0, 170.0),
        // "l'I-ta-lia s'è de-sta,"
        (72.0, 280.0), (74.0, 160.0), (72.0, 160.0),
        (70.0, 290.0), (69.0, 160.0), (67.0, 170.0),
        // "dell'el-mo di Sci-pio"
        (65.0, 150.0),
        (70.0, 290.0), (74.0, 160.0), (74.0, 160.0),
        (77.0, 270.0), (75.0, 120.0), (74.0, 170.0), (72.0, 170.0),
        // "s'è cin-ta la te-sta!"
        (74.0, 260.0), (74.0, 130.0), (77.0, 180.0), (75.0, 180.0),
        (74.0, 280.0), (72.0, 280.0),
    ];
    let mut out = Vec::with_capacity(notes.len() * 2 + 2);
    for &(midi, ms) in notes {
        out.push(note_step(midi, ms * 0.86, 0.94));
        out.push(rest_step(ms * 0.14));
    }
    // Triumphant final Bb chord
    out.push(Step {
        tones: vec![
            Tone { hz: midi_to_hz(70.0), amp: 0.55 }, // Bb4
            Tone { hz: midi_to_hz(82.0), amp: 0.45 }, // Bb5
        ],
        ms: 420.0,
        level: 1.0,
    });
    out
}

/// Rising logarithmic frequency sweep from 150 Hz to 3500 Hz (~3.5 s).
pub fn build_sweep() -> Vec<Step> {
    const N: usize = 70;
    const STEP_MS: f64 = 50.0;
    let lo = 150.0_f64.ln();
    let hi = 3500.0_f64.ln();
    (0..N)
        .map(|i| {
            let t = i as f64 / (N - 1) as f64;
            let hz = (lo + (hi - lo) * t).exp().clamp(MIN_HZ, MAX_HZ);
            Step {
                tones: vec![Tone { hz, amp: 1.0 }],
                ms: STEP_MS,
                level: 0.9,
            }
        })
        .collect()
}

/// Clean major arpeggio from C4 up to C6 and back (~2.7 s).
pub fn build_scale() -> Vec<Step> {
    let midis = [
        60.0, 64.0, 67.0, 72.0, 76.0, 79.0, 84.0, // C4 E4 G4 C5 E5 G5 C6
        79.0, 76.0, 72.0, 67.0, 64.0, 60.0,
    ];
    let mut out = Vec::with_capacity(midis.len() * 2);
    for (idx, &m) in midis.iter().enumerate() {
        let dur = if idx == midis.len() - 1 { 320.0 } else { 150.0 };
        out.push(note_step(m, dur, 0.85));
        out.push(rest_step(35.0));
    }
    out
}

/// Punchy 2-bar haptic groove at 120 BPM (~4.0 s) using low kick, mid snare, and high hat tones.
pub fn build_beat() -> Vec<Step> {
    // 16 sixteenth-notes per bar × 2 bars = 32 steps, 125 ms each.
    let mut out = Vec::with_capacity(32);
    for step in 0..32 {
        let pos = step % 16;
        let s = match pos {
            0 | 6 | 8 | 10 => Step {
                // Kick + subtle click
                tones: vec![Tone { hz: 130.0, amp: 0.8 }, Tone { hz: 260.0, amp: 0.2 }],
                ms: 110.0,
                level: 1.0,
            },
            4 | 12 => Step {
                // Snare (two mid/high formants)
                tones: vec![Tone { hz: 520.0, amp: 0.5 }, Tone { hz: 1850.0, amp: 0.5 }],
                ms: 95.0,
                level: 0.95,
            },
            2 | 7 | 14 | 15 => Step {
                // Crisp hi-hat
                tones: vec![Tone { hz: 3100.0, amp: 0.6 }, Tone { hz: 3700.0, amp: 0.4 }],
                ms: 45.0,
                level: 0.7,
            },
            _ => rest_step(125.0),
        };
        let used = s.ms;
        out.push(s);
        if used < 125.0 {
            out.push(rest_step(125.0 - used));
        }
    }
    out
}

// ── Speech formant synthesis (pure-Rust LPC, inspired by os6/nospeaker) ──────

const SPEECH_SR: f64 = 16_000.0;
const HOP_SECS: f64 = 0.015; // 15 ms per actuation frame

#[derive(Debug, Clone)]
pub(crate) struct FormantFrame {
    pub f1: f64,
    pub f2: f64,
    pub amp1: f64,
    pub amp2: f64,
    pub level: f32,
}

/// Levinson-Durbin linear predictive coding (order `p`).
pub(crate) fn lpc(x: &[f64], p: usize) -> (Vec<f64>, f64) {
    let mut r = vec![0.0_f64; p + 1];
    for (k, rk) in r.iter_mut().enumerate() {
        let mut s = 0.0;
        for i in k..x.len() {
            s += x[i] * x[i - k];
        }
        *rk = s;
    }
    let mut a = vec![0.0_f64; p + 1];
    a[0] = 1.0;
    if r[0] <= 1e-12 {
        return (a, 0.0);
    }
    r[0] *= 1.0001;
    let mut e = r[0];
    for i in 1..=p {
        let mut acc = r[i];
        for j in 1..i {
            acc += a[j] * r[i - j];
        }
        let k = -acc / e;
        let mut na = a.clone();
        for j in 1..i {
            na[j] = a[j] + k * a[i - j];
        }
        na[i] = k;
        a = na;
        e *= 1.0 - k * k;
        if e <= 1e-12 {
            break;
        }
    }
    (a, e)
}

#[derive(Clone, Copy)]
struct Complex {
    re: f64,
    im: f64,
}

impl Complex {
    fn add(self, o: Self) -> Self {
        Self { re: self.re + o.re, im: self.im + o.im }
    }
    fn sub(self, o: Self) -> Self {
        Self { re: self.re - o.re, im: self.im - o.im }
    }
    fn mul(self, o: Self) -> Self {
        Self {
            re: self.re * o.re - self.im * o.im,
            im: self.re * o.im + self.im * o.re,
        }
    }
    fn div(self, o: Self) -> Self {
        let d = (o.re * o.re + o.im * o.im).max(1e-18);
        Self {
            re: (self.re * o.re + self.im * o.im) / d,
            im: (self.im * o.re - self.re * o.im) / d,
        }
    }
}

/// Durand-Kerner polynomial root finder for LPC formant extraction.
fn poly_roots(a: &[f64]) -> Vec<Complex> {
    let p = a.len().saturating_sub(1);
    if p == 0 {
        return Vec::new();
    }
    let mut z: Vec<Complex> = (0..p)
        .map(|k| {
            let ang = 2.0 * std::f64::consts::PI * (k as f64) / (p as f64) + 0.4;
            Complex { re: 0.9 * ang.cos(), im: 0.9 * ang.sin() }
        })
        .collect();
    for _ in 0..160 {
        let mut moved = 0.0_f64;
        for i in 0..p {
            let mut val = Complex { re: 1.0, im: 0.0 };
            for &ak in &a[1..=p] {
                val = val.mul(z[i]).add(Complex { re: ak, im: 0.0 });
            }
            let mut denom = Complex { re: 1.0, im: 0.0 };
            for j in 0..p {
                if j != i {
                    denom = denom.mul(z[i].sub(z[j]));
                }
            }
            let step = val.div(denom);
            z[i] = z[i].sub(step);
            moved = moved.max(step.re.abs() + step.im.abs());
        }
        if moved < 1e-8 {
            break;
        }
    }
    z
}

/// Analyse 16 kHz mono PCM samples (`-1.0..=1.0`) into formant frames (F1 + F2).
pub(crate) fn analyse_pcm(samples: &[f64]) -> Vec<FormantFrame> {
    let win = (0.025 * SPEECH_SR) as usize; // 400 samples
    let hop = (HOP_SECS * SPEECH_SR) as usize; // 240 samples
    let order = 16;
    if samples.len() < win {
        return Vec::new();
    }
    let hamming: Vec<f64> = (0..win)
        .map(|n| 0.54 - 0.46 * (2.0 * std::f64::consts::PI * n as f64 / (win - 1) as f64).cos())
        .collect();

    let mut frames = Vec::new();
    let mut rms_list = Vec::new();
    let mut prev_f1 = 500.0;
    let mut prev_f2 = 1500.0;
    let mut i = 0;

    while i + win <= samples.len() {
        let seg = &samples[i..i + win];
        let rms = (seg.iter().map(|s| s * s).sum::<f64>() / win as f64).sqrt();
        rms_list.push(rms);

        let mut pe = vec![0.0; win];
        for k in 0..win {
            let prev = if k > 0 { seg[k - 1] } else { 0.0 };
            pe[k] = (seg[k] - 0.97 * prev) * hamming[k];
        }
        let (a, err) = lpc(&pe, order);
        let mut cands = Vec::new();
        if err > 0.0 {
            for z in poly_roots(&a) {
                if z.im > 0.0 {
                    let hz = z.im.atan2(z.re) * SPEECH_SR / (2.0 * std::f64::consts::PI);
                    let mag = (z.re * z.re + z.im * z.im).sqrt().max(1e-9);
                    let bw = -mag.ln() * SPEECH_SR / std::f64::consts::PI;
                    if hz > 150.0 && hz < 3900.0 && bw < 550.0 {
                        cands.push(hz);
                    }
                }
            }
        }
        let pick = |lo: f64, hi: f64, near: f64| -> Option<f64> {
            cands
                .iter()
                .copied()
                .filter(|&hz| hz >= lo && hz <= hi)
                .min_by(|a, b| (a - near).abs().total_cmp(&(b - near).abs()))
        };
        let f1 = pick(200.0, 1000.0, prev_f1).unwrap_or(prev_f1);
        let f2 = pick((f1 + 200.0).max(650.0), 2800.0, prev_f2).unwrap_or(prev_f2);
        prev_f1 = f1;
        prev_f2 = f2;

        let mag_at = |hz: f64| -> f64 {
            let w = 2.0 * std::f64::consts::PI * hz / SPEECH_SR;
            let mut re = 0.0;
            let mut im = 0.0;
            for (k, &ak) in a.iter().enumerate() {
                re += ak * (w * k as f64).cos();
                im -= ak * (w * k as f64).sin();
            }
            1.0 / (re * re + im * im).sqrt().max(1e-6)
        };
        let a1 = if err > 0.0 { mag_at(f1) } else { 1.0 };
        let a2 = if err > 0.0 { mag_at(f2) * 1.8 } else { 0.5 };
        frames.push(FormantFrame { f1, f2, amp1: a1, amp2: a2, level: 0.0 });
        i += hop;
    }

    let peak = rms_list.iter().copied().fold(0.0_f64, f64::max).max(1e-9);
    for (f, &rms) in frames.iter_mut().zip(&rms_list) {
        let rel = rms / peak;
        f.level = if rel < 0.025 {
            0.0
        } else {
            rel.powf(0.45).min(1.0) as f32
        };
    }

    // Trim leading/trailing silence.
    while frames.first().is_some_and(|f| f.level == 0.0) {
        frames.remove(0);
    }
    while frames.last().is_some_and(|f| f.level == 0.0) {
        frames.pop();
    }
    frames
}

/// Parse a 16-bit signed little-endian PCM WAV file into normalised `f64` samples.
pub(crate) fn parse_wav_i16_mono(bytes: &[u8]) -> Result<Vec<f64>, String> {
    if bytes.len() < 44 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err("invalid WAV header".into());
    }
    let mut pos = 12;
    while pos + 8 <= bytes.len() {
        let id = &bytes[pos..pos + 4];
        let size = u32::from_le_bytes([
            bytes[pos + 4],
            bytes[pos + 5],
            bytes[pos + 6],
            bytes[pos + 7],
        ]) as usize;
        let data_start = pos + 8;
        let data_end = (data_start + size).min(bytes.len());
        if id == b"data" {
            let chunk = &bytes[data_start..data_end];
            let mut out = Vec::with_capacity(chunk.len() / 2);
            for &pair in chunk.as_chunks::<2>().0 {
                let v = i16::from_le_bytes(pair);
                out.push(f64::from(v) / 32768.0);
            }
            return Ok(out);
        }
        pos = data_start + size + (size % 2);
    }
    Err("WAV data chunk not found".into())
}

/// Render `text` with macOS `/usr/bin/say` and convert its formants into trackpad steps.
fn synthesize_speech_steps(text: &str) -> Result<Vec<Step>, String> {
    #[cfg(not(target_os = "macos"))]
    {
        let _ = text;
        return Err("trackpad speech is only available on macOS".into());
    }
    #[cfg(target_os = "macos")]
    {
        let short: String = text.chars().take(120).collect();
        let tmp = std::env::temp_dir().join(format!(
            "ir-nospeaker-{}-{}.wav",
            std::process::id(),
            GENERATION.load(Ordering::Relaxed)
        ));
        let status = std::process::Command::new("/usr/bin/say")
            .args([
                "-o",
                tmp.to_str().ok_or("invalid temp path")?,
                "--file-format=WAVE",
                "--data-format=LEI16@16000",
                &short,
            ])
            .status()
            .map_err(|e| format!("failed to run /usr/bin/say: {e}"))?;
        let wav = std::fs::read(&tmp);
        let _ = std::fs::remove_file(&tmp);
        if !status.success() {
            return Err("macOS say command failed".into());
        }
        let wav = wav.map_err(|e| format!("read say wav: {e}"))?;
        let samples = parse_wav_i16_mono(&wav)?;
        let frames = analyse_pcm(&samples);
        if frames.is_empty() {
            return Err("no speech detected".into());
        }
        let ms = HOP_SECS * 1000.0;
        Ok(frames
            .into_iter()
            .map(|f| {
                if f.level <= 0.0 {
                    rest_step(ms)
                } else {
                    Step {
                        tones: vec![
                            Tone { hz: f.f1.clamp(MIN_HZ, MAX_HZ), amp: f.amp1 },
                            Tone { hz: f.f2.clamp(MIN_HZ, MAX_HZ), amp: f.amp2 },
                        ],
                        ms,
                        level: f.level,
                    }
                }
            })
            .collect())
    }
}

// ── Platform haptic actuator driver ──────────────────────────────────────────

#[cfg(target_os = "macos")]
mod platform {
    use super::*;
    use objc2::rc::autoreleasepool;
    use objc2::runtime::AnyObject;
    use objc2_foundation::{NSArray, NSDictionary, NSNumber, NSString};
    use std::ffi::{c_void, CString};
    use std::sync::OnceLock;

    type CreateListFn = unsafe extern "C" fn() -> *const c_void;
    type GetIdFn = unsafe extern "C" fn(*mut c_void, *mut u64) -> i32;
    type IsBuiltInFn = unsafe extern "C" fn(*mut c_void) -> bool;
    type ActuatorCreateFn = unsafe extern "C" fn(u64) -> *mut c_void;
    type ActuatorOpenFn = unsafe extern "C" fn(*mut c_void) -> i32;
    type ActuatorCloseFn = unsafe extern "C" fn(*mut c_void) -> i32;
    type ActuationCreateFn = unsafe extern "C" fn(*const c_void, i32) -> *mut c_void;
    type ActuationPlayFn = unsafe extern "C" fn(*mut c_void, *mut c_void, u32, f32, f32) -> i32;

    #[link(name = "CoreFoundation", kind = "framework")]
    extern "C" {
        fn CFArrayGetCount(array: *const c_void) -> isize;
        fn CFArrayGetValueAtIndex(array: *const c_void, idx: isize) -> *const c_void;
        fn CFRelease(cf: *const c_void);
    }

    struct MtApi {
        create_list: CreateListFn,
        get_id: GetIdFn,
        is_built_in: Option<IsBuiltInFn>,
        actuator_create: ActuatorCreateFn,
        actuator_open: ActuatorOpenFn,
        actuator_close: ActuatorCloseFn,
        actuation_create: ActuationCreateFn,
        actuation_play: ActuationPlayFn,
    }

    unsafe impl Send for MtApi {}
    unsafe impl Sync for MtApi {}

    fn api() -> Option<&'static MtApi> {
        static API: OnceLock<Option<MtApi>> = OnceLock::new();
        API.get_or_init(|| unsafe {
            let path = CString::new(
                "/System/Library/PrivateFrameworks/MultitouchSupport.framework/MultitouchSupport",
            )
            .ok()?;
            let handle = libc::dlopen(path.as_ptr(), libc::RTLD_NOW);
            if handle.is_null() {
                return None;
            }
            macro_rules! load {
                ($name:literal, $ty:ty) => {{
                    let sym = CString::new($name).ok()?;
                    let ptr = libc::dlsym(handle, sym.as_ptr());
                    if ptr.is_null() {
                        return None;
                    }
                    std::mem::transmute::<*mut c_void, $ty>(ptr)
                }};
            }
            let is_built_in = {
                let sym = CString::new("MTDeviceIsBuiltIn").ok()?;
                let ptr = libc::dlsym(handle, sym.as_ptr());
                if ptr.is_null() {
                    None
                } else {
                    Some(std::mem::transmute::<*mut c_void, IsBuiltInFn>(ptr))
                }
            };
            Some(MtApi {
                create_list: load!("MTDeviceCreateList", CreateListFn),
                get_id: load!("MTDeviceGetDeviceID", GetIdFn),
                is_built_in,
                actuator_create: load!("MTActuatorCreateFromDeviceID", ActuatorCreateFn),
                actuator_open: load!("MTActuatorOpen", ActuatorOpenFn),
                actuator_close: load!("MTActuatorClose", ActuatorCloseFn),
                actuation_create: load!("MTActuationCreateFromDictionary", ActuationCreateFn),
                actuation_play: load!("MTActuationActuate", ActuationPlayFn),
            })
        })
        .as_ref()
    }

    /// Find candidate trackpad device IDs (built-in first).
    unsafe fn device_ids(mt: &MtApi) -> Vec<u64> {
        let list = (mt.create_list)();
        if list.is_null() {
            return Vec::new();
        }
        let count = CFArrayGetCount(list);
        let mut devs: Vec<(u64, bool)> = Vec::new();
        for i in 0..count {
            let dev = CFArrayGetValueAtIndex(list, i) as *mut c_void;
            if dev.is_null() {
                continue;
            }
            let mut id: u64 = 0;
            if (mt.get_id)(dev, &mut id) == 0 {
                let built_in = mt.is_built_in.is_some_and(|f| f(dev));
                devs.push((id, built_in));
            }
        }
        CFRelease(list);
        devs.sort_by_key(|&(_, built_in)| !built_in);
        devs.into_iter().map(|(id, _)| id).collect()
    }

    /// Fast hardware availability check (cached once).
    pub fn is_available() -> bool {
        static AVAIL: OnceLock<bool> = OnceLock::new();
        *AVAIL.get_or_init(|| {
            let Some(mt) = api() else { return false };
            unsafe {
                for id in device_ids(mt) {
                    let act = (mt.actuator_create)(id);
                    if !act.is_null() {
                        let ok = (mt.actuator_open)(act) == 0;
                        if ok {
                            let _ = (mt.actuator_close)(act);
                        }
                        CFRelease(act);
                        if ok {
                            return true;
                        }
                    }
                }
                false
            }
        })
    }

    struct OpenActuator {
        mt: &'static MtApi,
        ptr: *mut c_void,
    }

    impl OpenActuator {
        fn open() -> Result<Self, String> {
            let mt = api().ok_or("MultitouchSupport framework unavailable")?;
            unsafe {
                for id in device_ids(mt) {
                    let ptr = (mt.actuator_create)(id);
                    if !ptr.is_null() {
                        if (mt.actuator_open)(ptr) == 0 {
                            return Ok(Self { mt, ptr });
                        }
                        CFRelease(ptr);
                    }
                }
            }
            Err("No Force Touch trackpad actuator found".into())
        }

        fn play_tones(&self, tones: &[Tone], ms: f64, level: f32) {
            if tones.is_empty() || level <= 0.0 || ms <= 0.0 {
                return;
            }
            let sum: f64 = tones.iter().map(|t| t.amp.max(0.0)).sum::<f64>().max(0.0001);
            autoreleasepool(|_| {
                let k_type = NSString::from_str("Type");
                let k_amp = NSString::from_str("Amplitude");
                let k_dur = NSString::from_str("DurationMS");
                let k_delay = NSString::from_str("DelayMS");
                let k_freq = NSString::from_str("FrequencykHz");
                let k_base = NSString::from_str("BaseWaveform");
                let k_tones = NSString::from_str("Tones");

                let v_gauss = NSString::from_str("Gaussian");
                let v_sine = NSString::from_str("Sine");
                let v_zero = NSNumber::new_f64(0.0);
                let v_dur = NSNumber::new_f64(ms);

                let base_keys: &[&NSString] = &[&k_type, &k_amp, &k_dur];
                let base_vals: &[&AnyObject] = &[
                    v_gauss.as_ref(),
                    v_zero.as_ref(),
                    v_dur.as_ref(),
                ];
                let base_dict = NSDictionary::from_slices(base_keys, base_vals);

                let mut tone_dicts = Vec::with_capacity(tones.len());
                for t in tones {
                    let v_amp = NSNumber::new_f64(t.amp.max(0.0) / sum);
                    let v_freq = NSNumber::new_f64(t.hz.clamp(MIN_HZ, MAX_HZ) / 1000.0);
                    let t_keys: &[&NSString] = &[&k_type, &k_amp, &k_dur, &k_delay, &k_freq];
                    let t_vals: &[&AnyObject] = &[
                        v_sine.as_ref(),
                        v_amp.as_ref(),
                        v_dur.as_ref(),
                        v_zero.as_ref(),
                        v_freq.as_ref(),
                    ];
                    tone_dicts.push(NSDictionary::from_slices(t_keys, t_vals));
                }
                let tone_refs: Vec<&AnyObject> =
                    tone_dicts.iter().map(|d| d.as_ref() as &AnyObject).collect();
                let tones_arr = NSArray::from_slice(&tone_refs);

                let shape_keys: &[&NSString] = &[&k_base, &k_tones];
                let shape_vals: &[&AnyObject] = &[base_dict.as_ref(), tones_arr.as_ref()];
                let shape = NSDictionary::from_slices(shape_keys, shape_vals);

                unsafe {
                    let dict_ptr = (&*shape as *const NSDictionary<NSString, AnyObject>) as *const c_void;
                    let act = (self.mt.actuation_create)(dict_ptr, 0);
                    if !act.is_null() {
                        let _ = (self.mt.actuation_play)(
                            act,
                            self.ptr,
                            0,
                            level.clamp(0.0, 1.0),
                            0.0,
                        );
                        CFRelease(act);
                    }
                }
            });
        }
    }

    impl Drop for OpenActuator {
        fn drop(&mut self) {
            unsafe {
                let _ = (self.mt.actuator_close)(self.ptr);
                CFRelease(self.ptr);
            }
        }
    }

    pub fn run_steps(steps: &[Step], my_gen: u64) -> Result<(), String> {
        let motor = OpenActuator::open()?;
        let total_ms: f64 = steps.iter().map(|s| s.ms).sum::<f64>().max(1.0);
        let mut elapsed_ms = 0.0;

        for step in steps {
            if STOP_FLAG.load(Ordering::SeqCst) || GENERATION.load(Ordering::SeqCst) != my_gen {
                break;
            }
            let hz = step.tones.first().map(|t| t.hz).unwrap_or(0.0);
            {
                let mut s = STATE.lock().unwrap_or_else(|e| e.into_inner());
                if GENERATION.load(Ordering::SeqCst) == my_gen {
                    s.hz = hz;
                    s.progress = (elapsed_ms / total_ms).clamp(0.0, 1.0) as f32;
                }
            }
            if !step.tones.is_empty() && step.level > 0.0 {
                motor.play_tones(&step.tones, step.ms, step.level);
            }
            let deadline = Instant::now() + Duration::from_secs_f64((step.ms / 1000.0).max(0.001));
            while Instant::now() < deadline {
                if STOP_FLAG.load(Ordering::SeqCst) || GENERATION.load(Ordering::SeqCst) != my_gen {
                    return Ok(());
                }
                let rem = deadline.saturating_duration_since(Instant::now());
                std::thread::sleep(rem.min(Duration::from_millis(12)));
            }
            elapsed_ms += step.ms;
        }
        Ok(())
    }
}

#[cfg(not(target_os = "macos"))]
mod platform {
    use super::*;

    pub fn is_available() -> bool {
        false
    }

    pub fn run_steps(_steps: &[Step], _my_gen: u64) -> Result<(), String> {
        Err("NoSpeaker requires macOS with a Force Touch trackpad".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn midi_to_hz_matches_standard_tuning() {
        assert!((midi_to_hz(69.0) - 440.0).abs() < 1e-6);
        assert!((midi_to_hz(57.0) - 220.0).abs() < 1e-6);
        assert!((midi_to_hz(81.0) - 880.0).abs() < 1e-6);
    }

    #[test]
    fn all_presets_stay_within_safe_motor_bounds() {
        for (name, steps) in [
            ("melody", build_melody()),
            ("vivaldi", build_vivaldi_winter()),
            ("italia", build_italian_anthem()),
            ("sweep", build_sweep()),
            ("scale", build_scale()),
            ("beat", build_beat()),
        ] {
            assert!(!steps.is_empty(), "{name} must have steps");
            for s in &steps {
                assert!(s.ms > 0.0, "{name}: step duration must be positive");
                assert!((0.0..=1.0).contains(&s.level), "{name}: level out of range");
                for t in &s.tones {
                    assert!(
                        (MIN_HZ..=MAX_HZ).contains(&t.hz),
                        "{name}: tone {} Hz outside {MIN_HZ}..={MAX_HZ}",
                        t.hz
                    );
                    assert!(t.amp > 0.0, "{name}: tone amp must be positive");
                }
            }
        }
    }

    #[test]
    fn sweep_rises_monotonically_from_low_to_high() {
        let s = build_sweep();
        let first = s.first().unwrap().tones[0].hz;
        let last = s.last().unwrap().tones[0].hz;
        assert!(first < 200.0 && last > 3000.0);
        for pair in s.windows(2) {
            assert!(pair[1].tones[0].hz > pair[0].tones[0].hz);
        }
    }

    #[test]
    fn parse_wav_i16_mono_reads_pcm_samples_and_rejects_bad_headers() {
        assert!(parse_wav_i16_mono(b"not a wav").is_err());

        // Minimal 44-byte RIFF/WAVE header + 2 samples (0 and 16384 = 0.5).
        let mut wav = Vec::new();
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&(36u32 + 4).to_le_bytes());
        wav.extend_from_slice(b"WAVE");
        wav.extend_from_slice(b"fmt ");
        wav.extend_from_slice(&16u32.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes()); // PCM
        wav.extend_from_slice(&1u16.to_le_bytes()); // mono
        wav.extend_from_slice(&16000u32.to_le_bytes());
        wav.extend_from_slice(&32000u32.to_le_bytes());
        wav.extend_from_slice(&2u16.to_le_bytes());
        wav.extend_from_slice(&16u16.to_le_bytes());
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&4u32.to_le_bytes());
        wav.extend_from_slice(&0i16.to_le_bytes());
        wav.extend_from_slice(&16384i16.to_le_bytes());

        let samples = parse_wav_i16_mono(&wav).unwrap();
        assert_eq!(samples.len(), 2);
        assert!(samples[0].abs() < 1e-6);
        assert!((samples[1] - 0.5).abs() < 1e-4);
    }

    #[test]
    fn analyse_pcm_extracts_formants_from_synthetic_two_tone_signal() {
        // 0.1 s of 600 Hz + 1800 Hz at 16 kHz.
        let n = 1600;
        let samples: Vec<f64> = (0..n)
            .map(|i| {
                let t = i as f64 / SPEECH_SR;
                0.6 * (2.0 * std::f64::consts::PI * 600.0 * t).sin()
                    + 0.4 * (2.0 * std::f64::consts::PI * 1800.0 * t).sin()
            })
            .collect();
        let frames = analyse_pcm(&samples);
        assert!(!frames.is_empty());
        let mid = &frames[frames.len() / 2];
        assert!(mid.level > 0.5);
        assert!((mid.f1 - 600.0).abs() < 80.0, "expected f1 ~600, got {}", mid.f1);
        assert!((mid.f2 - 1800.0).abs() < 120.0, "expected f2 ~1800, got {}", mid.f2);
    }
}
