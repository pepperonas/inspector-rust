import { describe, expect, it } from "vitest";
import de from "../locales/de.json";
import en from "../locales/en.json";
import { heardText, overlayPhase, phaseKey, recordedClock } from "./dictation-overlay";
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

describe("heardText", () => {
  const job = (committed: string, partial: string) => ({ committed, partial }) as LiveJob;

  it("separates finished sentences from the open words", () => {
    expect(heardText(job("Eins. Zwei.", "drei"), null)).toEqual({ done: "Eins. Zwei. ", open: "drei" });
    expect(heardText(job("", "drei"), null)).toEqual({ done: "", open: "drei" });
    expect(heardText(null, 10)).toEqual({ done: "", open: "" });
  });

  it("keeps the end in whole words for the pill", () => {
    const { done, open } = heardText(job("Das ist ein ziemlich langer Satz.", "und mehr"), 25);
    expect(open).toBe("und mehr");
    expect(done).toBe("… langer Satz. ");
  });
});

describe("phaseKey", () => {
  it("names what happens now", () => {
    expect(phaseKey("recording", false, false)).toBe("dict.overlay.recording");
    expect(phaseKey("recording", true, false)).toBe("dict.overlay.recording_card");
    expect(phaseKey("finalizing", true, true)).toBe("dict.overlay.correcting");
  });

  it("every status line exists in both languages", () => {
    for (const phase of ["starting", "recording", "finalizing", "done"] as const) {
      for (const card of [true, false]) {
        expect(en).toHaveProperty([phaseKey(phase, card, false)]);
        expect(de).toHaveProperty([phaseKey(phase, card, true)]);
      }
    }
  });
});
