import { describe, expect, it } from "vitest";
import { overlayPhase, recordedClock } from "./dictation-overlay";
import type { LiveJob } from "./ipc";

const job = (state: LiveJob["state"]) => ({ state }) as LiveJob;

describe("overlayPhase", () => {
  it("maps every dictation state", () => {
    expect(overlayPhase(null)).toBe("starting");
    expect(overlayPhase(job("starting"))).toBe("starting");
    expect(overlayPhase(job("recording"))).toBe("recording");
    expect(overlayPhase(job("finalizing"))).toBe("finalizing");
    for (const s of ["done", "failed", "cancelled"] as const) expect(overlayPhase(job(s))).toBe("done");
  });
});

describe("recordedClock", () => {
  it("formats minutes and seconds", () => {
    expect(recordedClock(0, 0)).toBe("0:00");
    expect(recordedClock(0, 9_999)).toBe("0:09");
    expect(recordedClock(0, 75_000)).toBe("1:15");
  });
  it("switches to hours", () => {
    expect(recordedClock(0, 3_725_000)).toBe("1:02:05");
  });
  it("never goes negative when the clock is behind", () => {
    expect(recordedClock(10_000, 5_000)).toBe("0:00");
  });
});
