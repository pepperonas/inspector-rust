import { describe, it, expect } from "vitest";
import { indicatorTicks, nextWakeMode, sleepIndicator } from "./sleep-indicator";
import type { SleepStatus } from "./ipc";

function st(over: Partial<SleepStatus> = {}): SleepStatus {
  return { supported: true, sleep_disabled: false, prevented: false, indefinite: false, max_timeout_secs: null, holders: [], ...over };
}

describe("sleepIndicator", () => {
  it("knows exactly three states", () => {
    expect(sleepIndicator(st(), "off", null)?.kind).toBe("normal");
    expect(sleepIndicator(st(), "dark", null)?.kind).toBe("awake");
    expect(sleepIndicator(st(), "full", null)?.kind).toBe("display");
  });

  it("says nothing when nothing is known", () => {
    expect(sleepIndicator(null, "off", null)).toBeNull();
    expect(sleepIndicator(st({ supported: false, prevented: true }), "off", null)).toBeNull();
    // The own wakelock is known without the system status.
    expect(sleepIndicator(null, "dark", null)?.kind).toBe("awake");
    expect(sleepIndicator(st({ supported: false }), "full", null)?.kind).toBe("display");
  });

  it("lets the stronger state win, whoever causes it", () => {
    // Own "Mac awake", but a video player holds the display on.
    const i = sleepIndicator(st({ display_on: true, display_holders: ["VLC"] }), "dark", null)!;
    expect(i.kind).toBe("display");
    expect(i.title).toContain("VLC");
    // The profile keeps the Mac awake, the own wakelock keeps the display on.
    expect(sleepIndicator(st({ sleep_disabled: true }), "full", null)?.kind).toBe("display");
  });

  it("names the cause in the tooltip", () => {
    expect(sleepIndicator(st(), "dark", null)!.title).toContain("Inspector Rust");
    expect(sleepIndicator(st({ sleep_disabled: true, prevented: true, holders: ["x"] }), "off", null)!.title).toContain("nosleep off");
    expect(sleepIndicator(st({ prevented: true, indefinite: true, holders: ["sharingd", "caffeinate ×2"] }), "off", null)!.title).toContain(
      "sharingd, caffeinate ×2",
    );
    expect(sleepIndicator(st({ display_on: true, display_holders: ["pmset"] }), "off", null)!.title).toContain("display never turns off");
  });

  it("shows a countdown only when a timer is the whole truth", () => {
    const timed = st({ prevented: true, max_timeout_secs: 252, holders: ["caffeinate"] });
    expect(sleepIndicator(timed, "off", null)!.countdown).toBe(252);
    expect(sleepIndicator(timed, "off", 100)!.countdown).toBe(100);
    expect(sleepIndicator(timed, "off", 100)!.title).toContain("1:40");
    expect(indicatorTicks(timed, "off")).toBe(true);
    for (const [s, own] of [
      [st({ ...timed, indefinite: true }), "off"],
      [st({ ...timed, sleep_disabled: true }), "off"],
      [st({ ...timed, display_on: true }), "off"],
      [timed, "dark"],
      [st(), "off"],
    ] as const) {
      expect(sleepIndicator(s, own, 100)!.countdown).toBeNull();
      expect(indicatorTicks(s, own)).toBe(false);
    }
  });

  it("steps off → Mac awake → display on → off, and says so", () => {
    expect([nextWakeMode("off"), nextWakeMode("dark"), nextWakeMode("full")]).toEqual(["dark", "full", "off"]);
    expect(sleepIndicator(st(), "off", null)!.title).toContain("keep the Mac awake");
    expect(sleepIndicator(st(), "dark", null)!.title).toContain("keep the display on too");
    expect(sleepIndicator(st(), "full", null)!.title).toContain("back to normal");
  });
});
