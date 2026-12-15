import { describe, expect, it } from "vitest";
import { KickBandFilter, webAudioBiquad, type Biquad } from "./tempo-stream";

/** |H(e^jw)| of a normalised biquad at `freq`. */
function gainAt(c: Biquad, freq: number, rate: number): number {
  const w = (2 * Math.PI * freq) / rate;
  const re = (k: number) => Math.cos(k * w);
  const im = (k: number) => -Math.sin(k * w);
  const nr = c.b0 + c.b1 * re(1) + c.b2 * re(2);
  const ni = c.b1 * im(1) + c.b2 * im(2);
  const dr = 1 + c.a1 * re(1) + c.a2 * re(2);
  const di = c.a1 * im(1) + c.a2 * im(2);
  return Math.hypot(nr, ni) / Math.hypot(dr, di);
}

describe("webAudioBiquad — the old graph's kick band, reproduced", () => {
  it("reads Q in dB like Web Audio: the gain at the cutoff is 10^(Q/20)", () => {
    const lp = webAudioBiquad("lowpass", 100, 1.5, 48000);
    expect(gainAt(lp, 100, 48000)).toBeCloseTo(Math.pow(10, 1.5 / 20), 3);
    expect(gainAt(lp, 0.001, 48000)).toBeCloseTo(1, 4);
    const hp = webAudioBiquad("highpass", 30, 0.7, 48000);
    expect(gainAt(hp, 30, 48000)).toBeCloseTo(Math.pow(10, 0.7 / 20), 3);
    expect(gainAt(hp, 23999, 48000)).toBeCloseTo(1, 3);
  });

  it("passes a 55 Hz kick and rejects a 1 kHz hat", () => {
    const run = (f: number) => {
      const k = new KickBandFilter(48000);
      let peak = 0;
      for (let i = 0; i < 48000; i++) {
        const y = k.step(Math.sin((2 * Math.PI * f * i) / 48000));
        if (i > 24000) peak = Math.max(peak, Math.abs(y));
      }
      return peak;
    };
    expect(run(55)).toBeGreaterThan(0.8);
    expect(run(1000)).toBeLessThan(0.02);
  });
});
