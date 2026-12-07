import { afterEach, beforeEach, describe, expect, it } from "vitest";
import de from "../locales/de.json";
import en from "../locales/en.json";
import { setCatalog } from "./i18n";
import { alarmLabel, timerLabel, timerQueryKind, whenText } from "./timer-view";

const NOW = new Date(2026, 11, 9, 20, 15);

describe("timerQueryKind", () => {
  it("hangs on the keyword alone and on every spelling", () => {
    expect(timerQueryKind("timer")).toEqual({ kind: "timer", arg: "" });
    expect(timerQueryKind("countdown 5")).toEqual({ kind: "timer", arg: "5" });
    expect(timerQueryKind("Wecker morgen 7")).toEqual({ kind: "alarm", arg: "morgen 7" });
    expect(timerQueryKind("alarm ")).toEqual({ kind: "alarm", arg: "" });
  });
  it("does not catch longer words or help", () => {
    expect(timerQueryKind("timers")).toBeNull();
    expect(timerQueryKind("alarmanlage")).toBeNull();
    expect(timerQueryKind("timer?")).toBeNull();
  });
});

describe("labels", () => {
  beforeEach(() => setCatalog("de", de));
  afterEach(() => setCatalog("en", en));

  it("names today and tomorrow, otherwise the date", () => {
    expect(whenText(new Date(2026, 11, 9, 21, 0).getTime(), NOW)).toBe("Heute 21:00");
    expect(whenText(new Date(2026, 11, 10, 7, 30).getTime(), NOW)).toBe("Morgen 07:30");
    expect(whenText(new Date(2026, 11, 24, 18, 0).getTime(), NOW)).toMatch(/24\.12\. 18:00$/);
    expect(whenText(new Date(2027, 0, 2, 8, 0).getTime(), NOW)).toContain("2027");
  });
  it("the user's name wins over the moment", () => {
    expect(alarmLabel(new Date(2026, 11, 10, 7, 30).getTime(), "Zahnarzt", NOW)).toBe("Zahnarzt");
    expect(alarmLabel(new Date(2026, 11, 10, 7, 30).getTime(), "", NOW)).toBe("Wecker Morgen 07:30");
    expect(timerLabel("25 minutes", "Tee")).toBe("Tee (25 minutes)");
    expect(timerLabel("25 minutes", "")).toBe("25 minutes");
  });
});
