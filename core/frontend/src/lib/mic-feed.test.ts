import { afterEach, describe, expect, it, vi } from "vitest";

type Handler = (e: { payload: { rate: number; b64: string } }) => void;
const handlers: Handler[] = [];
vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn(async (_name: string, h: Handler) => {
    handlers.push(h);
    return () => undefined;
  }),
}));
vi.mock("./ipc", () => ({
  micCaptureStart: vi.fn(async () => undefined),
  micCaptureStop: vi.fn(async () => undefined),
}));

import { startFedMic } from "./mic-feed";

/** Minimal AudioContext stand-in: the feed graph only needs these nodes. */
function fakeCtx(sampleRate: number): AudioContext {
  const node = () => ({ connect: vi.fn(), disconnect: vi.fn(), gain: { value: 1 }, onaudioprocess: null });
  return {
    sampleRate,
    destination: {},
    createScriptProcessor: () => node(),
    createGain: () => node(),
  } as unknown as AudioContext;
}

function b64Of(i16: number[]): string {
  const bytes = new Uint8Array(new Int16Array(i16).buffer);
  let s = "";
  for (const b of bytes) s += String.fromCharCode(b);
  return btoa(s);
}

afterEach(() => {
  handlers.length = 0;
});

describe("startFedMic onPcm", () => {
  it("hands every native chunk to onPcm at its CAPTURE rate, before resampling", async () => {
    const got: Array<{ n: number; rate: number; first: number }> = [];
    const p = startFedMic(fakeCtx(44100), (pcm, rate) => got.push({ n: pcm.length, rate, first: pcm[0] }));
    await vi.waitFor(() => expect(handlers.length).toBe(1));
    handlers[0]({ payload: { rate: 48000, b64: b64Of([16384, 0, 0, 0]) } });
    handlers[0]({ payload: { rate: 48000, b64: b64Of([-32768, 0]) } });
    const fed = await p;
    expect(got).toEqual([
      { n: 4, rate: 48000, first: 0.5 },
      { n: 2, rate: 48000, first: -1 },
    ]);
    fed.stop();
  });

  it("works without onPcm (the viz-only callers)", async () => {
    const p = startFedMic(fakeCtx(48000));
    await vi.waitFor(() => expect(handlers.length).toBe(1));
    handlers[0]({ payload: { rate: 48000, b64: b64Of([1, 2]) } });
    const fed = await p;
    expect(typeof fed.stop).toBe("function");
    fed.stop();
  });
});
