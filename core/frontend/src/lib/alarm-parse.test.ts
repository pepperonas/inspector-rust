import { describe, expect, it } from "vitest";
import { dayOffset, formatCountdown, formatSpan, parseAlarm, parseClock, parseTimer } from "./alarm-parse";

// Wednesday 2026-12-09, 20:15 local time.
const NOW = new Date(2026, 11, 9, 20, 15, 0, 0);

function at(r: ReturnType<typeof parseAlarm>): Date {
  if (!r.ok) throw new Error(`expected ok, got ${r.reason}`);
  return new Date(r.firesAt);
}

function same(d: Date, y: number, m: number, day: number, h: number, mi: number) {
  expect([d.getFullYear(), d.getMonth() + 1, d.getDate(), d.getHours(), d.getMinutes()]).toEqual([y, m, day, h, mi]);
}

describe("parseClock", () => {
  it("reads the usual shapes", () => {
    expect(parseClock("7")).toBe(420);
    expect(parseClock("07:30")).toBe(450);
    expect(parseClock("7h")).toBe(420);
    expect(parseClock("18uhr")).toBe(1080);
  });
  it("refuses impossible times", () => {
    expect(parseClock("24:00")).toBeNull();
    expect(parseClock("7:60")).toBeNull();
    expect(parseClock("7.30")).toBeNull();
  });
});

describe("parseAlarm", () => {
  it("a bare time is the next occurrence", () => {
    same(at(parseAlarm("21:00", NOW)), 2026, 12, 9, 21, 0);
    same(at(parseAlarm("7:30", NOW)), 2026, 12, 10, 7, 30);
    // Exactly now has passed already.
    same(at(parseAlarm("20:15", NOW)), 2026, 12, 10, 20, 15);
  });

  it("takes a label after the time", () => {
    const r = parseAlarm("7:30 Zahnarzt Dr. Weiß", NOW);
    expect(r.ok && r.label).toBe("Zahnarzt Dr. Weiß");
    const u = parseAlarm("18 Uhr Kino", NOW);
    expect(u.ok && u.label).toBe("Kino");
  });

  it("knows heute, morgen, übermorgen", () => {
    same(at(parseAlarm("morgen 7:30", NOW)), 2026, 12, 10, 7, 30);
    same(at(parseAlarm("übermorgen 9", NOW)), 2026, 12, 11, 9, 0);
    same(at(parseAlarm("tomorrow 6", NOW)), 2026, 12, 10, 6, 0);
    expect(parseAlarm("heute 7:00", NOW)).toEqual({ ok: false, reason: "past" });
  });

  it("a weekday is its next occurrence, today if still ahead", () => {
    same(at(parseAlarm("fr 9", NOW)), 2026, 12, 11, 9, 0);
    same(at(parseAlarm("mi 22:00", NOW)), 2026, 12, 9, 22, 0);
    same(at(parseAlarm("mi 8:00", NOW)), 2026, 12, 16, 8, 0);
    same(at(parseAlarm("monday 7", NOW)), 2026, 12, 14, 7, 0);
  });

  it("a weekday word without a time stays a label", () => {
    // `do` here is not Thursday: no time follows it.
    expect(parseAlarm("do", NOW)).toEqual({ ok: false, reason: "time" });
  });

  it("reads German and ISO dates", () => {
    same(at(parseAlarm("24.12. 18:00", NOW)), 2026, 12, 24, 18, 0);
    same(at(parseAlarm("24.12.2026 18:00", NOW)), 2026, 12, 24, 18, 0);
    same(at(parseAlarm("2027-01-02 8:15", NOW)), 2027, 1, 2, 8, 15);
    same(at(parseAlarm("3.1.27 8", NOW)), 2027, 1, 3, 8, 0);
  });

  it("a date without year that has passed means next year", () => {
    same(at(parseAlarm("1.3. 9", NOW)), 2027, 3, 1, 9, 0);
    same(at(parseAlarm("9.12. 8", NOW)), 2027, 12, 9, 8, 0);
  });

  it("an explicit past date is an error, not next year", () => {
    expect(parseAlarm("1.3.2026 9", NOW)).toEqual({ ok: false, reason: "past" });
  });

  it("refuses impossible dates", () => {
    expect(parseAlarm("30.2. 9", NOW)).toEqual({ ok: false, reason: "date" });
    expect(parseAlarm("31.4.2027 9", NOW)).toEqual({ ok: false, reason: "date" });
    expect(parseAlarm("1.13. 9", NOW)).toEqual({ ok: false, reason: "date" });
  });

  it("29 February goes to the next leap year", () => {
    same(at(parseAlarm("29.2. 9", NOW)), 2028, 2, 29, 9, 0);
  });

  it("a date needs a time", () => {
    expect(parseAlarm("24.12.", NOW)).toEqual({ ok: false, reason: "time" });
    expect(parseAlarm("", NOW)).toEqual({ ok: false, reason: "empty" });
  });

  it("relative times", () => {
    expect(at(parseAlarm("in 2h", NOW)).getTime() - NOW.getTime()).toBe(7_200_000);
    expect(at(parseAlarm("in 1h30m Pizza", NOW)).getTime() - NOW.getTime()).toBe(5_400_000);
    const r = parseAlarm("in 90 min Pizza", NOW);
    expect(r.ok && r.label).toBe("Pizza");
    expect(r.ok && r.firesAt - NOW.getTime()).toBe(5_400_000);
  });

  it("lands on the wall-clock time across a DST change", () => {
    // 2027-03-28 is the spring-forward day in Europe; the alarm stays 7:00.
    const r = parseAlarm("28.3. 7:00", NOW);
    same(at(r), 2027, 3, 28, 7, 0);
  });
});

describe("parseTimer", () => {
  it("keeps the old shapes", () => {
    expect(parseTimer("12")?.seconds).toBe(720);
    expect(parseTimer("30s")?.seconds).toBe(30);
    expect(parseTimer("12 min")?.seconds).toBe(720);
  });
  it("adds a label", () => {
    expect(parseTimer("25min Tee")).toEqual({ seconds: 1500, duration: "25 minutes", label: "Tee" });
    expect(parseTimer("12 Tee kochen")?.label).toBe("Tee kochen");
    expect(parseTimer("5 min Nudeln")?.label).toBe("Nudeln");
  });
  it("reads compound durations and mm:ss", () => {
    expect(parseTimer("1h30m")?.seconds).toBe(5400);
    expect(parseTimer("1h30")?.seconds).toBe(5400);
    expect(parseTimer("10:00")?.seconds).toBe(600);
    expect(parseTimer("1:30 Eier")).toMatchObject({ seconds: 90, label: "Eier" });
  });
  it("refuses nonsense", () => {
    expect(parseTimer("")).toBeNull();
    expect(parseTimer("Tee")).toBeNull();
    expect(parseTimer("0")).toBeNull();
    expect(parseTimer("1:75")).toBeNull();
  });
});

describe("formatting", () => {
  it("formatSpan", () => {
    expect(formatSpan(45_000)).toBe("45 s");
    expect(formatSpan(750_000)).toBe("12 min 30 s");
    expect(formatSpan(3_900_000)).toBe("1 h 05 min");
    expect(formatSpan(2 * 86_400_000 + 4 * 3_600_000)).toBe("2 d 4 h");
  });
  it("formatCountdown never goes negative and rounds up", () => {
    expect(formatCountdown(-5)).toBe("0:00");
    expect(formatCountdown(1_001)).toBe("0:02");
    expect(formatCountdown(3_723_000)).toBe("1:02:03");
    expect(formatCountdown(90_061_000)).toBe("1 d 01:01:01");
  });
  it("dayOffset counts calendar days", () => {
    expect(dayOffset(new Date(2026, 11, 10, 0, 5), NOW)).toBe(1);
    expect(dayOffset(new Date(2027, 2, 29, 9), new Date(2027, 2, 27, 23))).toBe(2);
  });
});
