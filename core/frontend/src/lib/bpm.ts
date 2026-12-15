/**
 * Real-time BPM detection from a stream of audio chunks.
 *
 * ## Algorithm
 *
 * Energy-based onset detection + inter-onset-interval (IOI) clustering.
 * Classic approach from Patin (2003) / Levitin chapter 6 / used by
 * Mixxx, RealtimeBPMAnalyzer.js, Spotify's web player. Battle-tested
 * for 4/4-time popular music — typical accuracy 85-95 % on tracks
 * with a clear kick drum.
 *
 *  1. Caller feeds chunks of **lowpass-filtered** audio (bass band
 *     20-150 Hz, isolating kick / bass-drum transients). The filter
 *     belongs in the audio graph (Web Audio `BiquadFilterNode`); this
 *     module assumes pre-filtered samples.
 *  2. Per chunk, compute RMS energy.
 *  3. Maintain a sliding-window moving average of energy.
 *  4. Onset = chunk-energy exceeds moving-average × threshold, AND
 *     **rises above the SuperFlux lagged-peak reference** (a genuinely
 *     new attack, not the decay/sustain/echo of a recent kick), AND
 *     enough time has passed since the last onset (refractory period
 *     to suppress double-triggers). The SuperFlux gate (Böck & Widmer)
 *     is what stops ghost onsets between real beats from reading the
 *     tempo too fast.
 *  5. Record onset timestamps in a sliding window.
 *  6. Inter-onset intervals → median → BPM = 60 000 / median_ms.
 *  7. Octave-correction: fold into [60, 200] BPM by doubling /
 *     halving (so a half-speed reading on a fast track gets pulled up).
 *  8. Octave-snap: if the new raw estimate sits within ±8 BPM of
 *     half / double the currently-displayed value, snap it back to
 *     the locked octave (prevents 120 ↔ 240 flips from a few rogue
 *     IOIs in the window).
 *  9. **Displayed value is the mean over a 4-second sliding window
 *     of raw estimates.** Replaces the v0.45.1 EMA — explicit
 *     window is easier to reason about and gives a properly steady
 *     readout that "shows the average tempo of the last few seconds"
 *     instead of jumping per-beat.
 *
 *  Confidence is computed from IOI consistency:
 *    `1 - (stddev / median)`, clamped to [0, 1]. A track with steady
 *    quarter notes scores ~0.9; speech / noise scores ~0.1.
 *
 * ## Why not autocorrelation / spectral flux?
 *
 * Both are more accurate on syncopated material but 3-5× the CPU and
 * substantially more code. For the "listening to music nearby"
 * use-case this is overkill — the user mostly wants to know whether
 * the track is at 120 vs 140 vs 170, not whether it's at 138.4 vs
 * 138.6. Energy onsets give us that.
 */

export interface BpmEstimate {
  /** Smoothed BPM, or 0 if not enough data yet. */
  bpm: number;
  /** 0..1 — based on IOI consistency in the current window. */
  confidence: number;
  /** True only for the single `estimate()` call that immediately
   *  follows a `push()` which produced a beat. Drives the visual
   *  pulse animation in the UI. */
  beatJustFired: boolean;
}

/** Tuning knobs. Exported for tests + documentation; not user-facing. */
export const BPM_CONFIG = {
  /** How long to keep energy chunks for the moving-average baseline.
   *  3 s is short enough to adapt to a tempo change, long enough to
   *  not be fooled by a single loud chunk. */
  AVG_WINDOW_MS: 3000,
  /** Chunk energy must exceed `avg × threshold` to count as an onset.
   *  1.4 is a good balance: catches genuine kicks, rejects most
   *  background swells. */
  ONSET_THRESHOLD: 1.4,
  /** Minimum gap between successive onsets. v0.45.1: raised
   *  250 → 300 ms (max detectable 200 BPM, was 240) to better
   *  suppress room / BT-speaker echoes that arrive ~150-280 ms
   *  after the kick and otherwise show up as ghost onsets between
   *  real beats. Pop / rock / dance / metal all sit ≤ 200 BPM so
   *  the cap doesn't bite real music. */
  ONSET_REFRACTORY_MS: 300,
  /** Sliding window of onsets used to compute BPM. 6 s = enough beats
   *  for a stable median, short enough to adapt to a tempo change. */
  IOI_WINDOW_MS: 6000,
  /** BPM range we trust. Outside → octave-corrected (doubled / halved). */
  BPM_MIN: 60,
  BPM_MAX: 200,
  /** Minimum number of onsets in the window before we trust the
   *  median. Below this, return BPM=0 / confidence=0. */
  MIN_ONSETS_FOR_ESTIMATE: 4,
  /** v0.45.1: after this long without enough onsets for an estimate,
   *  reset the displayed BPM to 0 — "music stopped, display the
   *  truth, don't show a stale value forever". 4 s is short enough
   *  to react to a pause + long enough that brief mic dropouts
   *  don't kill the lock. */
  STALE_RESET_MS: 4000,
  /** v0.45.1: when a new raw BPM estimate is within this many BPM
   *  of *half or double* the currently-locked display BPM, snap to
   *  the existing octave instead of taking the multiplicative jump.
   *  Prevents the classic "120 ↔ 240" oscillation when irregular
   *  onsets push the median IOI across an octave boundary. */
  OCTAVE_SNAP_TOLERANCE_BPM: 8,
  /** v0.45.2: rolling window over which raw BPM estimates are mean-
   *  averaged for the *displayed* value. Replaces the v0.45.1 EMA
   *  smoothing with an explicit time-bounded mean — easier to
   *  reason about, gives a properly steady display.
   *
   *  4 s is the sweet spot: at 120 BPM (~2 onsets/sec) the window
   *  holds ~8 raw estimates, which averages out per-beat
   *  median-IOI noise without lagging more than ~half a bar
   *  behind a genuine tempo change. */
  DISPLAY_AVG_WINDOW_MS: 4000,
  /** **SuperFlux onset gate** (Böck & Widmer, "Maximum Filter Vibrato
   *  Suppression for Onset Detection", v0.84.135 — ported from the deployed
   *  raspi3 `disco-controller`, which is a descendant of this analyzer).
   *  An onset may only fire when the band energy exceeds the **peak of a
   *  *lagged* recent window** — i.e. it's a genuinely NEW attack, not the
   *  decay / sustain / room-echo of a recent kick. Those ghost onsets fire a
   *  short time *after* a real kick, land *between* real beats, and pull the
   *  median IOI down → the displayed tempo reads **too fast**. Requiring a
   *  rise above the lagged peak suppresses them.
   *
   *  `LAG` frames are skipped back (≈ the analysis-window attack smear) and
   *  the reference is the max over the next `WIN` older frames; the current
   *  energy must beat it by `MARGIN`. */
  SUPERFLUX_LAG: 4,
  SUPERFLUX_WIN: 4,
  SUPERFLUX_MARGIN: 1.04,
  /** v0.302: the tempo is the MEAN of the intervals near the median, not
   *  the median itself. Onset times are quantised to the analysis block
   *  (21 ms at 48 kHz), so the intervals of a 174-BPM track alternate between
   *  16 and 17 blocks — the median always picks 16 and reads 175.8; the mean
   *  of the inliers lands on the true 174. "Near" = within this share of the
   *  median, but never tighter than `INLIER_MIN_MS` (one block plus a bit),
   *  so the neighbouring grid step always counts. Tighter than 10 %: a kick
   *  played 2 blocks late must not drag the first estimates off. */
  INLIER_TOLERANCE: 0.06,
  INLIER_MIN_MS: 25,
} as const;

/** Mean of the intervals within `max(tol·median, minMs)` of `median`;
 *  `median` itself if none qualify. Pure — the estimator's de-quantising step. */
export function inlierMeanInterval(
  intervals: readonly number[],
  median: number,
  tol: number,
  minMs = 0,
): number {
  const band = Math.max(median * tol, minMs);
  let sum = 0;
  let n = 0;
  for (const i of intervals) {
    if (Math.abs(i - median) <= band) {
      sum += i;
      n++;
    }
  }
  return n > 0 ? sum / n : median;
}

/** Map a 0..1 sensitivity to the onset energy threshold (multiple of the
 *  moving-average energy). 0 → strict (1.75), 1 → sensitive (1.05); the
 *  mid-point (0.5) lands on the shared default (1.4). Pure + unit-tested. */
export function onsetThresholdForSensitivity(s: number): number {
  const clamped = s < 0 ? 0 : s > 1 ? 1 : s;
  return 1.75 - 0.7 * clamped;
}

interface EnergyChunk {
  time: number;
  energy: number;
}

export class BpmAnalyzer {
  private onsets: number[] = [];
  private energyHistory: EnergyChunk[] = [];
  private lastOnset = -Infinity;
  /** v0.45.2: per-estimate raw BPM samples used for the windowed
   *  display mean. Each entry is one raw IOI-based estimate
   *  (post octave-correction + octave-snap). Trimmed to
   *  DISPLAY_AVG_WINDOW_MS. */
  private rawBpmHistory: Array<{ time: number; bpm: number }> = [];
  /** Mean of `rawBpmHistory` — what the UI shows. v0.45.2: replaces
   *  the previous EMA `smoothedBpm`. */
  private displayBpm = 0;
  private justFiredBeat = false;
  /** Per-instance onset threshold (multiple of the moving-average energy).
   *  Defaults to the shared `ONSET_THRESHOLD` so the BPM detector is
   *  unaffected; the Hue beat-sync's sensitivity slider tunes it via
   *  `setSensitivity()`. */
  private onsetThreshold: number = BPM_CONFIG.ONSET_THRESHOLD;
  /** Wall-clock of the last `estimate()` that actually produced a
   *  fresh raw BPM (had ≥ MIN_ONSETS_FOR_ESTIMATE onsets in window).
   *  Used to decay `displayBpm → 0` after STALE_RESET_MS of silence
   *  so the display drops back to "—" when the music stops, instead
   *  of misleadingly showing the last detected tempo forever. */
  private lastValidEstimateAt = -Infinity;
  /** Wall-clock of the very first `push()`. The baseline-calibration gate
   *  waits `AVG_WINDOW_MS` from here before letting any onset through. */
  private firstPushTime = -Infinity;
  /** Last `SUPERFLUX_LAG + SUPERFLUX_WIN` chunk energies (newest at the end),
   *  for the SuperFlux lagged-peak reference. */
  private recentEnergies: number[] = [];

  /** Tune onset sensitivity at runtime (Hue beat-sync slider). `s` ∈ [0,1]:
   *  0 = strict (fewer, only-strong beats), 1 = sensitive. */
  setSensitivity(s: number): void {
    this.onsetThreshold = onsetThresholdForSensitivity(s);
  }

  /** Feed one chunk of (lowpass-filtered) audio samples.
   *  `samples` are float in [-1, 1]; `nowMs` is monotonically
   *  increasing milliseconds (typically `performance.now()`). */
  push(samples: Float32Array, nowMs: number): void {
    this.justFiredBeat = false;
    if (this.firstPushTime === -Infinity) this.firstPushTime = nowMs;

    const energy = rms(samples);
    this.energyHistory.push({ time: nowMs, energy });
    // Drop chunks older than the moving-average window.
    while (
      this.energyHistory.length > 0 &&
      nowMs - this.energyHistory[0].time > BPM_CONFIG.AVG_WINDOW_MS
    ) {
      this.energyHistory.shift();
    }

    // **SuperFlux reference** (computed before this chunk enters the buffer):
    // the peak of the SUPERFLUX_WIN *oldest* of the recent frames, which sit
    // SUPERFLUX_LAG frames back — i.e. just *before* this attack's smear. An
    // onset must rise above it (× MARGIN) to count as a genuinely new attack;
    // this is what suppresses the ghost onsets (a kick's decay/sustain/echo)
    // that otherwise land between real beats and read the tempo too fast.
    let sfRef = 0;
    if (
      this.recentEnergies.length >=
      BPM_CONFIG.SUPERFLUX_LAG + BPM_CONFIG.SUPERFLUX_WIN
    ) {
      sfRef = Math.max(...this.recentEnergies.slice(0, BPM_CONFIG.SUPERFLUX_WIN));
    }
    this.recentEnergies.push(energy);
    if (
      this.recentEnergies.length >
      BPM_CONFIG.SUPERFLUX_LAG + BPM_CONFIG.SUPERFLUX_WIN
    ) {
      this.recentEnergies.shift();
    }

    // **Baseline-calibration gate.** Without this, the moving-average
    // threshold is biased low for the first 1-3 seconds (history full
    // of quiet startup chunks) — every loud chunk then exceeds
    // `avg × THRESHOLD` and a burst of false onsets fires pinned to
    // the refractory floor (300 ms ≈ 200 BPM). Those bad onsets pollute
    // the IOI window AND the display history mean for ~15-20 s until
    // they age out, which was the user-visible "too fast for the first
    // 20 seconds" bug (v0.46.1).
    //
    // Gate on **elapsed time since the first push** (v0.84.135) rather than
    // the oldest buffered chunk's age. The old age-based gate only "opened"
    // on the razor-thin frame where a chunk sat at *exactly* AVG_WINDOW_MS —
    // after the `> AVG_WINDOW_MS` drop above, the oldest chunk's age is always
    // just *under* the window, so real irregular ~10-23 ms frames essentially
    // never satisfied `age >= AVG_WINDOW_MS` and the gate failed to lock
    // reliably (diagnosed in the disco-controller port). Elapsed-since-first
    // is monotonic and robust.
    if (nowMs - this.firstPushTime < BPM_CONFIG.AVG_WINDOW_MS) return;
    if (this.energyHistory.length === 0) return;

    const avg =
      this.energyHistory.reduce((s, e) => s + e.energy, 0) /
      this.energyHistory.length;

    // SuperFlux gate: a genuinely new attack, not sustain/decay/echo.
    const rising = energy > sfRef * BPM_CONFIG.SUPERFLUX_MARGIN;

    const triggered =
      energy > avg * this.onsetThreshold &&
      rising &&
      nowMs - this.lastOnset >= BPM_CONFIG.ONSET_REFRACTORY_MS;

    if (triggered) {
      this.lastOnset = nowMs;
      this.onsets.push(nowMs);
      this.justFiredBeat = true;
      // Drop expired onsets.
      while (
        this.onsets.length > 0 &&
        nowMs - this.onsets[0] > BPM_CONFIG.IOI_WINDOW_MS
      ) {
        this.onsets.shift();
      }
    }
  }

  /** Current BPM estimate. Call after each `push()` or at the UI
   *  framerate (~60 fps) — cheap (no FFT, just a sort over <100
   *  intervals). */
  estimate(nowMs: number): BpmEstimate {
    // Drop expired onsets even if `push` wasn't called for a while.
    while (
      this.onsets.length > 0 &&
      nowMs - this.onsets[0] > BPM_CONFIG.IOI_WINDOW_MS
    ) {
      this.onsets.shift();
    }

    const beatJustFired = this.justFiredBeat;
    this.justFiredBeat = false; // consume the edge

    if (this.onsets.length < BPM_CONFIG.MIN_ONSETS_FOR_ESTIMATE) {
      // Sticky-value vs honest-reset balance: keep showing the last
      // display value through brief onset droughts (so a momentary
      // mic dropout doesn't blank the display), BUT after
      // STALE_RESET_MS without any valid estimate, drop everything
      // to 0 — at that point the music has clearly stopped + a stale
      // number would be a lie.
      if (
        this.displayBpm > 0 &&
        nowMs - this.lastValidEstimateAt > BPM_CONFIG.STALE_RESET_MS
      ) {
        this.displayBpm = 0;
        this.rawBpmHistory = [];
      }
      return { bpm: this.displayBpm, confidence: 0, beatJustFired };
    }

    // Build IOIs.
    const intervals: number[] = [];
    for (let i = 1; i < this.onsets.length; i++) {
      intervals.push(this.onsets[i] - this.onsets[i - 1]);
    }

    const sorted = [...intervals].sort((a, b) => a - b);
    const median = sorted[Math.floor(sorted.length / 2)];
    if (median <= 0) {
      return { bpm: this.displayBpm, confidence: 0, beatJustFired };
    }

    // Octave correction — pull a half-time or double-time reading
    // into the trusted BPM range.
    let rawBpm =
      60000 / inlierMeanInterval(
        intervals,
        median,
        BPM_CONFIG.INLIER_TOLERANCE,
        BPM_CONFIG.INLIER_MIN_MS,
      );
    while (rawBpm < BPM_CONFIG.BPM_MIN) rawBpm *= 2;
    while (rawBpm > BPM_CONFIG.BPM_MAX) rawBpm /= 2;

    // **Octave snap.** If the new raw estimate sits suspiciously close
    // to half / double the currently-locked display value, snap it
    // back to the locked octave. Without this, a few ghost onsets
    // injected between real beats can push the median IOI across an
    // octave boundary and the display flips 120 → 240 → 120 → …
    // The tolerance is symmetric: works for both "raw doubled too
    // high" (jumped up an octave) and "raw halved too low".
    if (this.displayBpm > 0) {
      const tol = BPM_CONFIG.OCTAVE_SNAP_TOLERANCE_BPM;
      if (Math.abs(rawBpm * 2 - this.displayBpm) < tol) {
        // raw is ~half of locked — promote raw to locked octave.
        rawBpm *= 2;
      } else if (Math.abs(rawBpm / 2 - this.displayBpm) < tol) {
        // raw is ~double of locked — demote raw to locked octave.
        rawBpm /= 2;
      }
    }

    // **Display mean over a sliding window** (v0.45.2). Each raw
    // estimate goes into a time-bounded history; the display value
    // is the mean of that history. Replaces the previous EMA, which
    // looked smooth on paper but per-frame readouts still drifted
    // visibly — an explicit windowed mean is rock-stable AND easy to
    // explain ("average BPM over the last 4 seconds").
    //
    // We dedupe consecutive identical estimates so back-to-back
    // estimate() calls (the UI rAF loop) don't oversample the same
    // value into history between onsets — the rawBpm only changes
    // when a new IOI lands, so recording 60×/sec the same number
    // would just slow window-rolloff for no signal benefit.
    const last = this.rawBpmHistory[this.rawBpmHistory.length - 1];
    if (!last || Math.abs(last.bpm - rawBpm) > 0.01) {
      this.rawBpmHistory.push({ time: nowMs, bpm: rawBpm });
    }
    while (
      this.rawBpmHistory.length > 0 &&
      nowMs - this.rawBpmHistory[0].time > BPM_CONFIG.DISPLAY_AVG_WINDOW_MS
    ) {
      this.rawBpmHistory.shift();
    }
    if (this.rawBpmHistory.length > 0) {
      this.displayBpm =
        this.rawBpmHistory.reduce((s, e) => s + e.bpm, 0) /
        this.rawBpmHistory.length;
    }
    this.lastValidEstimateAt = nowMs;

    // Confidence: tight IOI distribution → high confidence.
    const variance =
      intervals.reduce((s, i) => s + (i - median) ** 2, 0) / intervals.length;
    const stddev = Math.sqrt(variance);
    const confidence = Math.max(0, Math.min(1, 1 - stddev / median));

    return { bpm: this.displayBpm, confidence, beatJustFired };
  }

  /** Drop all state — useful when restarting the audio source. */
  reset(): void {
    this.onsets = [];
    this.energyHistory = [];
    this.lastOnset = -Infinity;
    this.rawBpmHistory = [];
    this.displayBpm = 0;
    this.justFiredBeat = false;
    this.lastValidEstimateAt = -Infinity;
    this.firstPushTime = -Infinity;
    this.recentEnergies = [];
  }

  /** Current chunk RMS energy (the value compared against the avg).
   *  Exposed for the UI input-meter; doesn't affect detection. */
  currentEnergy(): number {
    return this.energyHistory.length > 0
      ? this.energyHistory[this.energyHistory.length - 1].energy
      : 0;
  }
}

function rms(samples: Float32Array): number {
  let sum = 0;
  for (let i = 0; i < samples.length; i++) {
    sum += samples[i] * samples[i];
  }
  return Math.sqrt(sum / samples.length);
}
