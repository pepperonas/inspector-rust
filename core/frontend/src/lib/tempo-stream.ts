/**
 * Tempo from the native sample stream, on the stream's own clock.
 *
 * The BPM detector, the equalizer and the disco engine used to read their
 * kick band from an `AnalyserNode` once per `requestAnimationFrame` and stamp
 * each read with `performance.now()`. That couples the tempo to the screen:
 *
 *  - an onset is timed to the FRAME that happened to see it, so every
 *    inter-onset interval carries the frame period as jitter (16.7 ms at
 *    60 fps, 33 ms+ when the visualizer or the machine is busy);
 *  - frames are not audio: two frames 16 ms apart read windows of 21 ms that
 *    overlap, a long frame skips audio entirely, and the SuperFlux lag
 *    ("4 frames back") means a different stretch of time at every frame rate;
 *  - the analyser sees the audio after a ScriptProcessor ring, whose
 *    underruns insert silence and make the playout time drift against the
 *    capture time.
 *
 * termstats does none of that: it cuts the samples into blocks of 1024 and
 * times each block by its sample count. This module does the same for the
 * PCM the native capture already streams (`mic-audio`), so detection no
 * longer depends on the frame rate, the IPC delivery or the Web-Audio graph.
 * The frame loop only DRAWS from `state()`.
 *
 * The kick band is the same filter pair the Web-Audio graph used (high-pass
 * 30 Hz, Q 0.7 dB; low-pass 100 Hz, Q 1.5 dB), computed with the formulas of
 * the Web Audio spec, so the energy the analyzer sees has the character that
 * was tuned by ear — only its timing changed.
 */
import { BpmAnalyzer, type BpmEstimate } from "./bpm";

/** Samples per analysis block — termstats' block and the old analyser window. */
export const STREAM_BLOCK = 1024;

/** RBJ biquad coefficients per the Web Audio spec (Q in dB for lp/hp). */
export interface Biquad {
  b0: number;
  b1: number;
  b2: number;
  a1: number;
  a2: number;
}

/** Web Audio `BiquadFilterNode` low/high-pass coefficients, normalised by a0.
 *  The spec reads `Q` for these two types in dB: `α = sin(w0) / (2·10^(Q/20))`. */
export function webAudioBiquad(
  type: "lowpass" | "highpass",
  freq: number,
  qDb: number,
  rate: number,
): Biquad {
  const w0 = (2 * Math.PI * freq) / rate;
  const cos = Math.cos(w0);
  const alpha = Math.sin(w0) / (2 * Math.pow(10, qDb / 20));
  const a0 = 1 + alpha;
  const b1 = type === "lowpass" ? 1 - cos : -(1 + cos);
  const b0 = type === "lowpass" ? (1 - cos) / 2 : (1 + cos) / 2;
  return { b0: b0 / a0, b1: b1 / a0, b2: b0 / a0, a1: (-2 * cos) / a0, a2: (1 - alpha) / a0 };
}

/** Direct-form-I biquad with persistent state across calls. */
class BiquadState {
  private x1 = 0;
  private x2 = 0;
  private y1 = 0;
  private y2 = 0;
  constructor(private readonly c: Biquad) {}
  step(x: number): number {
    const c = this.c;
    const y = c.b0 * x + c.b1 * this.x1 + c.b2 * this.x2 - c.a1 * this.y1 - c.a2 * this.y2;
    this.x2 = this.x1;
    this.x1 = x;
    this.y2 = this.y1;
    this.y1 = y;
    return y;
  }
}

/** The detector's kick band: HP 30 Hz (Q 0.7 dB) → LP 100 Hz (Q 1.5 dB). */
export class KickBandFilter {
  private readonly hp: BiquadState;
  private readonly lp: BiquadState;
  constructor(readonly rate: number) {
    this.hp = new BiquadState(webAudioBiquad("highpass", 30, 0.7, rate));
    this.lp = new BiquadState(webAudioBiquad("lowpass", 100, 1.5, rate));
  }
  step(x: number): number {
    return this.lp.step(this.hp.step(x));
  }
}

export interface StreamTempoOptions {
  /** Linear gain before the filter (the disco engine boosts quiet mics). */
  gain?: number;
  /** 0..1 onset sensitivity (disco slider); unset = the shared default. */
  sensitivity?: number;
}

export interface StreamTempoState extends BpmEstimate {
  /** RMS of the last block's kick band (the old `currentEnergy()`). */
  energy: number;
  /** Stream clock in ms (samples seen / rate). */
  timeMs: number;
  /** Total beats fired so far — a consumer that polls compares this. */
  beats: number;
}

/**
 * Feed mono PCM in chunks of any length; blocks of `STREAM_BLOCK` samples go
 * through the kick-band filter into a `BpmAnalyzer`, each stamped with the
 * time its last sample has in the stream. The estimate is refreshed per block,
 * like termstats, so the display mean does not depend on who reads it how
 * often.
 */
export class StreamTempo {
  readonly analyzer = new BpmAnalyzer();
  private filter: KickBandFilter | null = null;
  private rate = 0;
  private samples = 0;
  private readonly block = new Float32Array(STREAM_BLOCK);
  private fill = 0;
  private last: BpmEstimate = { bpm: 0, confidence: 0, beatJustFired: false };
  private energy = 0;
  private beats = 0;
  private beatLatched = false;
  private gain: number;

  constructor(opts: StreamTempoOptions = {}) {
    this.gain = opts.gain ?? 1;
    if (opts.sensitivity !== undefined) this.analyzer.setSensitivity(opts.sensitivity);
  }

  setSensitivity(s: number): void {
    this.analyzer.setSensitivity(s);
  }

  /** Feed one chunk. Returns how many beats fired in it. A changed rate
   *  starts afresh (the filter coefficients and the clock depend on it). */
  feed(pcm: Float32Array, rate: number): number {
    if (!(rate > 0) || !Number.isFinite(rate)) return 0;
    if (rate !== this.rate) this.restart(rate);
    const filter = this.filter as KickBandFilter;
    let fired = 0;
    for (let i = 0; i < pcm.length; i++) {
      const x = Number.isFinite(pcm[i]) ? pcm[i] * this.gain : 0;
      this.block[this.fill++] = filter.step(x);
      this.samples++;
      if (this.fill === STREAM_BLOCK) {
        this.fill = 0;
        const now = (this.samples / this.rate) * 1000;
        this.analyzer.push(this.block, now);
        this.energy = this.analyzer.currentEnergy();
        this.last = this.analyzer.estimate(now);
        if (this.last.beatJustFired) {
          fired++;
          this.beats++;
          this.beatLatched = true;
        }
      }
    }
    return fired;
  }

  /** The current reading. `beatJustFired` is true once per beat that fired
   *  since the previous `state()` call — a frame loop never misses a beat
   *  that landed between two frames, and never sees one twice. */
  state(): StreamTempoState {
    const beatJustFired = this.beatLatched;
    this.beatLatched = false;
    return {
      bpm: this.last.bpm,
      confidence: this.last.confidence,
      beatJustFired,
      energy: this.energy,
      timeMs: this.rate > 0 ? (this.samples / this.rate) * 1000 : 0,
      beats: this.beats,
    };
  }

  reset(): void {
    this.rate = 0;
    this.filter = null;
    this.samples = 0;
    this.fill = 0;
    this.analyzer.reset();
    this.last = { bpm: 0, confidence: 0, beatJustFired: false };
    this.energy = 0;
    this.beats = 0;
    this.beatLatched = false;
  }

  private restart(rate: number): void {
    this.reset();
    this.rate = rate;
    this.filter = new KickBandFilter(rate);
  }
}
