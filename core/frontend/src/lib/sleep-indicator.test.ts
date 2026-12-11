import { describe, it, expect } from "vitest";
import { foreignCauses, indicatorTicks, sleepIndicator, wakeOptions, withoutOwn } from "./sleep-indicator";
import type { SleepStatus } from "./ipc";

function st(over: Partial<SleepStatus> = {}): SleepStatus {
  return { supported: true, sleep_disabled: false, prevented: false, indefinite: false, max_timeout_secs: null, holders: [], ...over };
}

describe("sleepIndicator", () => {
  it("knows exactly three states, each with its own word", () => {
    expect(sleepIndicator(st(), "off", null)).toMatchObject({ kind: "normal", label: "Normal" });
    expect(sleepIndicator(st(), "dark", null)).toMatchObject({ kind: "awake", label: "Mac stays awake" });
    expect(sleepIndicator(st(), "full", null)).toMatchObject({ kind: "display", label: "Screen stays on" });
  });

  it("keeps the tooltip short: the state and that a click changes it", () => {
    expect(sleepIndicator(st(), "dark", null)!.title).toBe("Now: Mac stays awake. Click to change.");
  });

  it("says nothing when nothing is known", () => {
    expect(sleepIndicator(null, "off", null)).toBeNull();
    expect(sleepIndicator(st({ supported: false, prevented: true }), "off", null)).toBeNull();
    // The own wakelock is known without the system status.
    expect(sleepIndicator(null, "dark", null)?.kind).toBe("awake");
    expect(sleepIndicator(st({ supported: false }), "full", null)?.kind).toBe("display");
  });

  it("shows the EFFECTIVE state — the stronger one wins, whoever causes it", () => {
    expect(sleepIndicator(st({ display_on: true, display_holders: ["VLC"] }), "dark", null)?.kind).toBe("display");
    expect(sleepIndicator(st({ sleep_disabled: true }), "full", null)?.kind).toBe("display");
    // Own = normal, but Claude Code's caffeinate holds the Mac.
    expect(sleepIndicator(st({ prevented: true, holders: ["caffeinate"] }), "off", null)?.kind).toBe("awake");
  });

  it("shows a countdown only when a timer is the whole truth", () => {
    const timed = st({ prevented: true, max_timeout_secs: 252, holders: ["caffeinate"] });
    expect(sleepIndicator(timed, "off", null)!.countdown).toBe(252);
    expect(sleepIndicator(timed, "off", 100)!.countdown).toBe(100);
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
});

describe("wakeOptions", () => {
  it("offers the three modes in order, ticking THIS APP's own mode", () => {
    const o = wakeOptions("dark");
    expect(o.map((x) => x.mode)).toEqual(["off", "dark", "full"]);
    expect(o.map((x) => x.title)).toEqual(["Normal", "Mac stays awake", "Screen stays on"]);
    expect(o.map((x) => x.desc)).toEqual(["Sleeps as set in System Settings", "The screen may turn off", "Mac and screen stay on"]);
    expect(o.filter((x) => x.checked).map((x) => x.mode)).toEqual(["dark"]);
  });

  it("ticks Normal even when another program keeps the Mac awake", () => {
    // The effective state is "awake" — the tick still says what THIS app does.
    expect(wakeOptions("off").find((x) => x.checked)?.mode).toBe("off");
  });
});

describe("withoutOwn", () => {
  it("removes exactly the one caffeinate our wakelock holds", () => {
    expect(withoutOwn(["caffeinate", "sharingd"], true)).toEqual(["sharingd"]);
    expect(withoutOwn(["caffeinate ×3", "sharingd"], true)).toEqual(["caffeinate ×2", "sharingd"]);
    expect(withoutOwn(["caffeinate ×2"], true)).toEqual(["caffeinate"]);
    expect(withoutOwn(["caffeinate ×2"], false)).toEqual(["caffeinate ×2"]);
    expect(withoutOwn(["VLC"], true)).toEqual(["VLC"]);
  });
});

describe("foreignCauses", () => {
  it("is empty when only this app (or nothing) holds the Mac", () => {
    expect(foreignCauses(st(), "off", null)).toEqual([]);
    expect(foreignCauses(st({ prevented: true, indefinite: true, holders: ["caffeinate"] }), "dark", null)).toEqual([]);
    expect(
      foreignCauses(
        st({ prevented: true, indefinite: true, holders: ["caffeinate"], display_on: true, display_holders: ["caffeinate"] }),
        "full",
        null,
      ),
    ).toEqual([]);
    expect(foreignCauses(null, "off", null)).toEqual([]);
    expect(foreignCauses(st({ supported: false, prevented: true, holders: ["x"] }), "off", null)).toEqual([]);
  });

  it("names another program, with the time left when every hold is timed", () => {
    const c = foreignCauses(st({ prevented: true, max_timeout_secs: 252, holders: ["caffeinate ×4"] }), "off", null);
    expect(c).toHaveLength(1);
    expect(c[0].text).toBe("Mac kept awake by caffeinate ×4 · 4:12 left");
    expect(foreignCauses(st({ prevented: true, max_timeout_secs: 252, holders: ["x"] }), "off", 100)[0].text).toContain("1:40 left");
    // An indefinite hold: no time — it would be a lie.
    expect(foreignCauses(st({ prevented: true, indefinite: true, max_timeout_secs: 252, holders: ["x"] }), "off", null)[0].text).toBe(
      "Mac kept awake by x",
    );
  });

  it("names the power profile with the way out", () => {
    const c = foreignCauses(st({ sleep_disabled: true }), "dark", null);
    expect(c.map((x) => x.id)).toEqual(["profile"]);
    expect(c[0].hint).toContain("nosleep off");
    expect(foreignCauses(st({ display_on: true, display_holders: ["pmset"] }), "off", null).map((x) => x.id)).toEqual(["display_profile"]);
  });

  it("names who holds the screen on, minus our own caffeinate", () => {
    const c = foreignCauses(st({ display_on: true, display_holders: ["caffeinate", "VLC"] }), "full", null);
    expect(c.map((x) => x.text)).toEqual(["Screen kept on by VLC"]);
  });
});
