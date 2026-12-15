/**
 * TEST-ONLY harness (imported by `tempo-harness.test.ts`, never by the app):
 * synthetic music + three tempo pipelines, so the BPM detector can be judged
 * against termstats on the same signals.
 *
 *  - `runFrameBased`  — Inspector Rust before v0.302: native chunks → ring →
 *    ScriptProcessor → biquad HP/LP → AnalyserNode read once per rAF frame,
 *    stamped with the frame's wall time. Frame times, IPC delivery and the
 *    ring's underruns are simulated.
 *  - `runStream`      — the fix: `StreamTempo` on the chunks, sample time.
 *  - `runTermstats`   — a port of termstats' native analysis (rolling 4096
 *    Hann window, mean magnitude of the 30–110 Hz bins, music gate, its
 *    `BpmAnalyzer` in seconds).
 */
import { BpmAnalyzer } from "./bpm";
import { KickBandFilter, StreamTempo } from "./tempo-stream";

export const SR = 48000;

/** mulberry32 — deterministic, no dependency. */
export function rng(seed: number): () => number {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

export type Pattern = "four" | "half" | "swing" | "broken";

export interface SignalSpec {
  bpm: number;
  seconds: number;
  pattern: Pattern;
  /** Broadband room noise amplitude (0.004 = termstats demo, 0.05 = loud room). */
  noise: number;
  /** Kick timing jitter, ms (a human drummer / swing feel). */
  humanizeMs: number;
  seed: number;
  /** Overall gain (a quiet mic is ~0.2). */
  gain?: number;
}

/** A small mix: kicks per pattern, snare on 2/4 (half-time: on 3), hats,
 *  a two-note bass line, a pad, room noise. Soft-clipped like termstats' demo. */
export function makeSignal(s: SignalSpec): Float32Array {
  const n = Math.round(s.seconds * SR);
  const out = new Float32Array(n);
  const r = rng(s.seed);
  const beat = 60 / s.bpm;
  const kicks: Array<{ t: number; a: number }> = [];
  const snares: number[] = [];
  const beats = Math.ceil(s.seconds / beat) + 1;
  for (let b = 0; b < beats; b++) {
    const t0 = b * beat;
    const inBar = b % 4;
    const hum = () => (r() * 2 - 1) * (s.humanizeMs / 1000);
    switch (s.pattern) {
      case "four":
        kicks.push({ t: t0 + hum(), a: 0.85 * (0.85 + 0.15 * r()) });
        if (inBar === 1 || inBar === 3) snares.push(t0 + hum());
        break;
      case "half": // half-time: kick on 1, snare on 3 → kick every 2 beats
        if (inBar === 0) kicks.push({ t: t0 + hum(), a: 0.85 });
        if (inBar === 2) snares.push(t0 + hum());
        if (inBar === 3 && b % 8 === 7) kicks.push({ t: t0 + beat * 0.5 + hum(), a: 0.55 });
        break;
      case "swing": // four-on-floor + swung ghost kick before beat 1 every other bar
        kicks.push({ t: t0 + hum(), a: 0.85 * (0.85 + 0.15 * r()) });
        if (inBar === 3 && b % 8 === 7) kicks.push({ t: t0 + beat * (2 / 3) + hum(), a: 0.45 });
        if (inBar === 1 || inBar === 3) snares.push(t0 + hum());
        break;
      case "broken": // 1, the "and" of 2, 3 — the classic broken beat
        if (inBar === 0 || inBar === 2) kicks.push({ t: t0 + hum(), a: 0.85 });
        if (inBar === 1) kicks.push({ t: t0 + beat * 0.5 + hum(), a: 0.7 });
        if (inBar === 1 || inBar === 3) snares.push(t0 + hum());
        break;
    }
  }
  const g = s.gain ?? 1;
  // Event-sparse synthesis: render each kick/snare over its own short span.
  const KICK_LEN = Math.round(0.35 * SR);
  for (const k of kicks) {
    const i0 = Math.round(k.t * SR);
    for (let i = Math.max(0, i0); i < Math.min(n, i0 + KICK_LEN); i++) {
      const since = (i - i0) / SR;
      const f = 55 + 60 * Math.exp(-since * 40); // pitch drop like a real kick
      out[i] += k.a * Math.exp(-since * 14) * Math.sin(2 * Math.PI * f * since);
    }
  }
  const SN_LEN = Math.round(0.2 * SR);
  for (const t of snares) {
    const i0 = Math.round(t * SR);
    for (let i = Math.max(0, i0); i < Math.min(n, i0 + SN_LEN); i++) {
      const since = (i - i0) / SR;
      out[i] +=
        0.35 * Math.exp(-since * 25) * ((r() * 2 - 1) + 0.6 * Math.sin(2 * Math.PI * 190 * since));
    }
  }
  for (let i = 0; i < n; i++) {
    const t = i / SR;
    const sinceOff = (t + beat / 2) % beat;
    const hat = 0.1 * Math.exp(-sinceOff * 55) * (r() * 2 - 1);
    const bar = Math.floor(t / (4 * beat)) % 2;
    const bass = 0.14 * Math.sin(2 * Math.PI * (bar === 0 ? 82.4 : 73.4) * t);
    const pad = 0.035 * (Math.sin(2 * Math.PI * 220 * t) + 0.7 * Math.sin(2 * Math.PI * 329.6 * t));
    const noise = s.noise * (r() * 2 - 1) * 1.7;
    out[i] = Math.tanh((out[i] + hat + bass + pad + noise) * g);
  }
  return out;
}

/** The native capture's delivery: chunks of ~40 ms (`mic-audio`, ~25/s). */
export const CHUNK = 1920;

export function chunks(signal: Float32Array): Float32Array[] {
  const out: Float32Array[] = [];
  for (let i = 0; i < signal.length; i += CHUNK) out.push(signal.subarray(i, i + CHUNK));
  return out;
}

/** One display reading over stream/wall time. */
export interface Reading {
  t: number; // seconds
  bpm: number;
}

// ── frame-based (the old Inspector Rust path) ─────────────────────────────

export interface FrameProfile {
  name: string;
  /** Mean frame interval, ms. */
  frameMs: number;
  /** Gaussian-ish frame jitter σ, ms. */
  frameJitterMs: number;
  /** Share of frames that take long (a busy main thread / heavy canvas). */
  longFrameShare: number;
  /** Long frame duration range, ms. */
  longFrameMs: [number, number];
  /** Mean extra IPC delivery delay per chunk, ms (exponential). */
  ipcMeanMs: number;
  /** Share of chunks delivered after a main-thread stall. */
  stallShare: number;
  stallMs: number;
}

export const PROFILES: Record<string, FrameProfile> = {
  ideal: {
    name: "ideal",
    frameMs: 1000 / 60,
    frameJitterMs: 0,
    longFrameShare: 0,
    longFrameMs: [0, 0],
    ipcMeanMs: 0,
    stallShare: 0,
    stallMs: 0,
  },
  typical: {
    name: "typical",
    frameMs: 1000 / 60,
    frameJitterMs: 1.5,
    longFrameShare: 0.04,
    longFrameMs: [30, 45],
    ipcMeanMs: 4,
    stallShare: 0.005,
    stallMs: 80,
  },
  loaded: {
    name: "loaded",
    frameMs: 1000 / 40,
    frameJitterMs: 4,
    longFrameShare: 0.1,
    longFrameMs: [45, 110],
    ipcMeanMs: 12,
    stallShare: 0.015,
    stallMs: 160,
  },
};

const SP_BUFFER = 2048; // ScriptProcessor buffer in mic-feed.ts
const QUANTUM = 128;

/** Simulate mic-feed's ring + ScriptProcessor: returns the samples the
 *  graph actually plays, in render order (underruns are zeros). */
export function renderThroughRing(signal: Float32Array, p: FrameProfile, seed: number): Float32Array {
  const r = rng(seed ^ 0x5eed);
  const cs = chunks(signal);
  // Arrival wall time of each chunk (in order — events are delivered in order).
  const arrivals: number[] = [];
  let lastArr = 0;
  for (let j = 0; j < cs.length; j++) {
    let a = ((j + 1) * CHUNK) / SR + (p.ipcMeanMs > 0 ? (-Math.log(1 - r()) * p.ipcMeanMs) / 1000 : 0);
    if (r() < p.stallShare) a += p.stallMs / 1000;
    a = Math.max(a, lastArr);
    arrivals.push(a);
    lastArr = a;
  }
  const out = new Float32Array(signal.length + SR); // room for inserted zeros
  const ring: number[] = [];
  let ringHead = 0;
  let next = 0; // next chunk to arrive
  let w = 0;
  // Callbacks run on the audio clock; the first one at a random phase.
  for (let c = r() * (SP_BUFFER / SR); w + SP_BUFFER <= out.length; c += SP_BUFFER / SR) {
    while (next < cs.length && arrivals[next] <= c) {
      for (const x of cs[next]) ring.push(x);
      next++;
    }
    for (let i = 0; i < SP_BUFFER; i++) out[w++] = ringHead < ring.length ? ring[ringHead++] : 0;
    if (next >= cs.length && ringHead >= ring.length) break;
  }
  return out.subarray(0, w);
}

export function runFrameBased(signal: Float32Array, p: FrameProfile, seed: number): Reading[] {
  const played = renderThroughRing(signal, p, seed);
  // The graph filters the played stream continuously.
  const f = new KickBandFilter(SR);
  const filtered = new Float32Array(played.length);
  for (let i = 0; i < played.length; i++) filtered[i] = f.step(played[i]);
  const r = rng(seed ^ 0xf00d);
  const a = new BpmAnalyzer();
  const buf = new Float32Array(1024);
  const readings: Reading[] = [];
  const endT = filtered.length / SR;
  let t = 0.05;
  while (t < endT) {
    // Render position: the analyser holds the last 1024 samples rendered by
    // the latest 128-sample quantum (playout latency is constant → irrelevant).
    const pos = Math.floor((t * SR) / QUANTUM) * QUANTUM;
    if (pos >= 1024) {
      buf.set(filtered.subarray(pos - 1024, pos));
      const nowMs = t * 1000; // performance.now() at the frame
      a.push(buf, nowMs);
      const est = a.estimate(nowMs);
      readings.push({ t, bpm: est.bpm });
    }
    let dt: number;
    if (r() < p.longFrameShare) {
      dt = p.longFrameMs[0] + r() * (p.longFrameMs[1] - p.longFrameMs[0]);
    } else {
      const g = (r() + r() + r() - 1.5) * 2; // ~N(0,1)
      dt = Math.max(4, p.frameMs + g * p.frameJitterMs);
    }
    t += dt / 1000;
  }
  return readings;
}

// ── stream (the fix) ──────────────────────────────────────────────────────

export function runStream(signal: Float32Array): Reading[] {
  const st = new StreamTempo();
  const readings: Reading[] = [];
  for (const c of chunks(signal)) {
    st.feed(c, SR);
    const s = st.state();
    readings.push({ t: s.timeMs / 1000, bpm: s.bpm });
  }
  return readings;
}

// ── termstats (port of native/src/audio) ──────────────────────────────────

const TS_FFT = 4096;

/** termstats' BpmAnalyzer (seconds, music gate, stale on last onset). */
class TermstatsBpm {
  private onsets: number[] = [];
  private eh: Array<[number, number]> = [];
  private ef: number[] = [];
  private raw: Array<[number, number]> = [];
  private first: number | null = null;
  private lastOnset = -1e9;
  display = 0;
  constructor(
    private lag: number,
    private win: number,
  ) {}
  push(energy: number, now: number, allow: boolean): boolean {
    if (this.first === null) this.first = now;
    this.eh.push([now, energy]);
    while (this.eh.length && now - this.eh[0][0] > 3) this.eh.shift();
    const ref = this.ef.length >= this.lag + this.win ? Math.max(...this.ef.slice(0, this.win)) : 0;
    if (this.ef.length === this.lag + this.win) this.ef.shift();
    this.ef.push(energy);
    if (now - this.first < 3) return false;
    const avg = this.eh.reduce((s, e) => s + e[1], 0) / this.eh.length;
    if (avg <= 1e-9) return false;
    const fired = allow && energy > avg * 1.4 && energy > ref * 1.04 && now - this.lastOnset >= 0.3;
    if (fired) {
      this.lastOnset = now;
      this.onsets.push(now);
      while (this.onsets.length && now - this.onsets[0] > 6) this.onsets.shift();
    }
    return fired;
  }
  estimate(now: number): void {
    while (this.onsets.length && now - this.onsets[0] > 6) this.onsets.shift();
    if (this.onsets.length < 4) {
      if (this.display > 0 && now - this.lastOnset > 4) {
        this.display = 0;
        this.raw = [];
      }
      return;
    }
    const iv: number[] = [];
    for (let i = 1; i < this.onsets.length; i++) iv.push(this.onsets[i] - this.onsets[i - 1]);
    const sorted = [...iv].sort((a, b) => a - b);
    const median = sorted[Math.floor(sorted.length / 2)];
    if (median <= 0) return;
    let raw = 60 / median;
    while (raw < 60) raw *= 2;
    while (raw > 200) raw /= 2;
    if (this.display > 0) {
      if (Math.abs(raw * 2 - this.display) < 8) raw *= 2;
      else if (Math.abs(raw / 2 - this.display) < 8) raw /= 2;
    }
    const last = this.raw[this.raw.length - 1];
    if (!last || Math.abs(last[1] - raw) > 0.01) this.raw.push([now, raw]);
    while (this.raw.length && now - this.raw[0][0] > 4) this.raw.shift();
    if (this.raw.length) this.display = this.raw.reduce((s, e) => s + e[1], 0) / this.raw.length;
  }
}

export function runTermstats(signal: Float32Array): Reading[] {
  const k = 1024 / SR / (1024 / 44100);
  const blocks = (b: number) => Math.max(1, Math.round(b / k));
  const tempo = new TermstatsBpm(blocks(4), blocks(4));
  const rate = (x: number) => 1 - Math.pow(1 - x, k);
  // Hann window + the 30–110 Hz bins (direct DFT on those bins only).
  const win = new Float32Array(TS_FFT);
  for (let i = 0; i < TS_FFT; i++) win[i] = 0.5 - 0.5 * Math.cos((2 * Math.PI * i) / (TS_FFT - 1));
  const bins: number[] = [];
  for (let b = 0; b <= TS_FFT / 2; b++) {
    const f = (b * SR) / TS_FFT;
    if (f >= 30 && f < 110) bins.push(b);
  }
  const cosT = bins.map((b) => Float32Array.from({ length: TS_FFT }, (_, i) => Math.cos((2 * Math.PI * b * i) / TS_FFT)));
  const sinT = bins.map((b) => Float32Array.from({ length: TS_FFT }, (_, i) => Math.sin((2 * Math.PI * b * i) / TS_FFT)));
  const buf = new Float32Array(TS_FFT);
  const readings: Reading[] = [];
  let dbSmooth = -80;
  let blocksSeen = 0;
  for (let s = 0; s + 1024 <= signal.length; s += 1024) {
    const x = signal.subarray(s, s + 1024);
    buf.copyWithin(0, 1024);
    buf.set(x, TS_FFT - 1024);
    let sum = 0;
    for (let i = 0; i < 1024; i++) sum += x[i] * x[i];
    const db = Math.min(0, Math.max(-80, 20 * Math.log10(Math.sqrt(sum / 1024) + 1e-12)));
    blocksSeen++;
    dbSmooth = blocksSeen === 1 ? db : dbSmooth + (db - dbSmooth) * rate(0.25);
    let energy = 0;
    for (let j = 0; j < bins.length; j++) {
      let re = 0;
      let im = 0;
      const c = cosT[j];
      const si = sinT[j];
      for (let i = 0; i < TS_FFT; i++) {
        const v = buf[i] * win[i];
        re += v * c[i];
        im -= v * si[i];
      }
      energy += Math.hypot(re, im);
    }
    energy /= bins.length;
    const now = (s + 1024) / SR;
    tempo.push(energy, now, dbSmooth > -45);
    tempo.estimate(now);
    readings.push({ t: now, bpm: tempo.display });
  }
  return readings;
}

// ── scoring ───────────────────────────────────────────────────────────────

export interface Score {
  /** Median display over the last 10 s. */
  final: number;
  /** |final − true|, BPM. */
  error: number;
  /** Seconds until the display stays within ±2 % of the truth for good
   *  (Infinity = never). */
  lockS: number;
  /** max − min of the display over the last 10 s. */
  wobble: number;
  /** Ended on half/double the tempo. */
  octave: boolean;
}

export function score(readings: Reading[], trueBpm: number): Score {
  const end = readings.length ? readings[readings.length - 1].t : 0;
  const tail = readings.filter((r) => r.t >= end - 10).map((r) => r.bpm);
  const sorted = [...tail].sort((a, b) => a - b);
  const final = sorted.length ? sorted[Math.floor(sorted.length / 2)] : 0;
  const within = (v: number) => Math.abs(v - trueBpm) <= trueBpm * 0.02;
  let lockS = Infinity;
  for (let i = readings.length - 1; i >= 0; i--) {
    if (!within(readings[i].bpm)) break;
    lockS = readings[i].t;
  }
  const near = (v: number, target: number) => Math.abs(v - target) <= target * 0.06;
  return {
    final,
    error: Math.abs(final - trueBpm),
    lockS,
    wobble: tail.length ? Math.max(...tail) - Math.min(...tail) : 0,
    octave: near(final, trueBpm * 2) || near(final, trueBpm / 2),
  };
}
