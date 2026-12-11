import { describe, it, expect } from "vitest";
import { canStartSetup, diskShort, musicErrorText, musicView, stepFraction, MUSIC_STEPS, type MusicStatus } from "./music";
import en from "../locales/en.json";
import de from "../locales/de.json";

function st(over: Partial<MusicStatus> = {}): MusicStatus {
  return {
    supported: true,
    setup: { state: "missing", plan: [{ step: "probe" }], need_bytes: 1_000, download_bytes: 0 },
    free_bytes: 10_000_000_000,
    pressure: 1,
    reserve_bytes: 4_500_000_000,
    env_bytes: 0,
    weights_bytes: 0,
    ...over,
  };
}

describe("music view", () => {
  it("maps the status to what the panel shows", () => {
    expect(musicView(null)).toBe("loading");
    expect(musicView(st({ supported: false }))).toBe("unsupported");
    expect(musicView(st())).toBe("setup");
    expect(musicView(st({ setup: { state: "ready" } }))).toBe("ready");
    expect(
      musicView(st({ setup: { state: "running", progress: { step: "uv", index: 0, steps: 2, done: 0, total: 0, state: "running", error: null } } })),
    ).toBe("running");
  });

  it("the start needs need + reserve free; unknown free space never blocks", () => {
    expect(canStartSetup(st())).toBe(true);
    expect(diskShort(st({ free_bytes: 4_500_000_999 }))).toBe(true);
    expect(diskShort(st({ free_bytes: 4_500_001_000 }))).toBe(false);
    expect(diskShort(st({ free_bytes: null }))).toBe(false);
    expect(canStartSetup(st({ free_bytes: 1 }))).toBe(false);
    expect(canStartSetup(st({ setup: { state: "ready" } }))).toBe(false);
  });

  it("step fraction is clamped and 0 without a total", () => {
    const p = { step: "weights" as const, index: 0, steps: 1, done: 5, total: 10, state: "running", error: null };
    expect(stepFraction(p)).toBe(0.5);
    expect(stepFraction({ ...p, total: 0 })).toBe(0);
    expect(stepFraction({ ...p, done: 20 })).toBe(1);
  });

  it("errors become sentences; the detail after ':' does not pick the key", () => {
    expect(musicErrorText("music.internal:KeyError")).toBe(en["music.err.internal"]);
    expect(musicErrorText("weird")).toBe(en["music.err.unknown"]);
  });

  it("every step has a label in both languages", () => {
    for (const s of MUSIC_STEPS) {
      expect((en as Record<string, string>)[`music.step.${s}`]).toBeTruthy();
      expect((de as Record<string, string>)[`music.step.${s}`]).toBeTruthy();
    }
  });
});
