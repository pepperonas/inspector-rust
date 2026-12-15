/**
 * Tempo accuracy against termstats on the same synthetic music (v0.302).
 *
 * Root causes this pins (inspector-rust vs termstats):
 *  1. Onsets were timed by the rAF frame that saw them (performance.now), so
 *     every interval carried frame jitter and a busy frame loop moved the
 *     tempo. → detection now runs on the PCM stream with sample time.
 *  2. The median of block-quantised intervals is biased (174 BPM read 175.8,
 *     also in termstats). → the tempo is the mean of the median's inliers.
 */
import { describe, expect, it } from "vitest";
import { inlierMeanInterval } from "./bpm";
import {
  chunks,
  makeSignal,
  PROFILES,
  rng,
  runFrameBased,
  runStream,
  runTermstats,
  score,
  SR,
  type Pattern,
} from "./tempo-harness";
import { StreamTempo } from "./tempo-stream";

const CASES: Array<{ bpm: number; pattern: Pattern; noise: number; hum: number }> = [
  { bpm: 85, pattern: "four", noise: 0.01, hum: 3 },
  { bpm: 122, pattern: "four", noise: 0.01, hum: 3 },
  { bpm: 128, pattern: "four", noise: 0.05, hum: 6 },
  { bpm: 140, pattern: "swing", noise: 0.02, hum: 8 },
  { bpm: 174, pattern: "four", noise: 0.01, hum: 3 },
];

const SEEDS = [7, 8, 9];

describe("tempo harness — stream vs termstats vs the old frame path", () => {
  const results = SEEDS.flatMap((seed) =>
    CASES.map((c) => {
      const sig = makeSignal({ bpm: c.bpm, seconds: 30, pattern: c.pattern, noise: c.noise, humanizeMs: c.hum, seed });
      return {
        c,
        seed,
        ts: score(runTermstats(sig), c.bpm),
        stream: score(runStream(sig), c.bpm),
        ideal: score(runFrameBased(sig, PROFILES.ideal, seed), c.bpm),
        loaded: score(runFrameBased(sig, PROFILES.loaded, seed), c.bpm),
      };
    }),
  );
  const mean = (xs: number[]) => xs.reduce((s, x) => s + x, 0) / xs.length;

  it("the stream path is at least as accurate as termstats, never an octave off", () => {
    for (const r of results) {
      const id = `${r.c.bpm} ${r.c.pattern} seed ${r.seed}`;
      expect(r.stream.octave, id).toBe(false);
      expect(r.stream.error, id).toBeLessThanOrEqual(Math.max(0.5, r.ts.error + 0.1));
      expect(r.stream.wobble, id).toBeLessThan(1);
      expect(r.stream.lockS, id).toBeLessThan(r.ts.lockS + 2); // detection noise per case
    }
    expect(mean(results.map((r) => r.stream.error))).toBeLessThan(mean(results.map((r) => r.ts.error)) / 2);
    expect(mean(results.map((r) => r.stream.lockS))).toBeLessThanOrEqual(
      mean(results.map((r) => r.ts.lockS)) + 0.3,
    );
  });

  it("beats termstats where its median is block-quantised (174 BPM)", () => {
    for (const r of results.filter((x) => x.c.bpm === 174)) {
      expect(r.ts.error).toBeGreaterThan(1.5); // termstats reads 175.8
      expect(r.stream.error).toBeLessThan(0.5);
    }
  });

  it("the old frame-stamped path depends on the frame loop and drifts when it is busy", () => {
    const loaded = results.map((r) => r.loaded);
    expect(mean(loaded.map((s) => s.error))).toBeGreaterThan(mean(results.map((r) => r.stream.error)) * 2);
    expect(Math.max(...loaded.map((s) => s.wobble))).toBeGreaterThan(2);
    // Same audio, different frame loop → a different answer.
    expect(results.some((r) => Math.abs(r.ideal.final - r.loaded.final) > 0.5)).toBe(true);
  });
});

describe("StreamTempo — sample time, not delivery time", () => {
  it("gives identical readings however the stream is chunked", () => {
    const sig = makeSignal({ bpm: 128, seconds: 12, pattern: "four", noise: 0.02, humanizeMs: 4, seed: 3 });
    const a = new StreamTempo();
    for (const c of chunks(sig)) a.feed(c, SR);
    const b = new StreamTempo();
    const r = rng(11);
    for (let i = 0; i < sig.length; ) {
      const n = 1 + Math.floor(r() * 5000);
      b.feed(sig.subarray(i, i + n), SR);
      i += n;
    }
    const sa = a.state();
    const sb = b.state();
    expect(sb.bpm).toBe(sa.bpm);
    expect(sb.beats).toBe(sa.beats);
    expect(sb.timeMs).toBeCloseTo((sig.length / SR) * 1000, 6);
    expect(sa.bpm).toBeGreaterThan(126);
    expect(sa.bpm).toBeLessThan(130);
  });

  it("latches a beat for exactly one state() read, even if it fired between frames", () => {
    const sig = makeSignal({ bpm: 120, seconds: 8, pattern: "four", noise: 0.004, humanizeMs: 0, seed: 5 });
    const st = new StreamTempo();
    let fired = 0;
    let edges = 0;
    const cs = chunks(sig);
    cs.forEach((c, i) => {
      fired += st.feed(c, SR);
      // A slow frame loop: read only every 5th chunk (200 ms).
      if (i % 5 === 4 && st.state().beatJustFired) edges++;
    });
    expect(fired).toBeGreaterThan(5);
    // Every read window that contained a beat flashed once (beats are 500 ms
    // apart, reads 200 ms → never two beats in one window).
    expect(edges).toBe(fired);
    expect(st.state().beatJustFired).toBe(false);
    expect(st.state().beats).toBe(fired);
  });

  it("restarts on a rate change and ignores invalid rates", () => {
    const st = new StreamTempo();
    st.feed(new Float32Array(48000), 48000);
    expect(st.state().timeMs).toBeCloseTo(1000, 6);
    st.feed(new Float32Array(4410), 44100);
    expect(st.state().timeMs).toBeCloseTo(100, 6);
    expect(st.feed(new Float32Array(10), 0)).toBe(0);
    expect(st.feed(new Float32Array(10), Number.NaN)).toBe(0);
    expect(st.state().timeMs).toBeCloseTo(100, 6);
  });
});

describe("inlierMeanInterval (root cause 2)", () => {
  it("averages the intervals around the median instead of picking one grid step", () => {
    // 174 BPM on a 21.33 ms grid: 16 and 17 blocks, the true 16.17 in between.
    const blk = (1024 / 48000) * 1000;
    const iv = [16, 16, 16, 17, 16, 16, 16, 16, 17, 16, 16, 16].map((b) => b * blk);
    const sorted = [...iv].sort((a, b) => a - b);
    const median = sorted[Math.floor(sorted.length / 2)];
    expect(60000 / median).toBeCloseTo(175.8, 1);
    const m = inlierMeanInterval(iv, median, 0.06, 25);
    expect(60000 / m).toBeGreaterThan(173.5);
    expect(60000 / m).toBeLessThan(174.5);
  });

  it("ignores outliers (an octave / swing interval) and falls back to the median", () => {
    expect(inlierMeanInterval([500, 500, 1000, 250, 510], 500, 0.06)).toBeCloseTo(503.33, 2);
    expect(inlierMeanInterval([], 500, 0.06)).toBe(500);
    expect(inlierMeanInterval([900], 500, 0.06)).toBe(500);
  });

  it("never narrows the band below one block plus a bit (fast tempi)", () => {
    // 300 ms at 6 % = 18 ms would drop the neighbouring 21.3-ms grid step.
    expect(inlierMeanInterval([298.7, 320, 298.7, 298.7], 298.7, 0.06, 0)).toBeCloseTo(298.7, 1);
    expect(inlierMeanInterval([298.7, 320, 298.7, 298.7], 298.7, 0.06, 25)).toBeCloseTo(304.0, 1);
  });
});
