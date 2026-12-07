/**
 * Parsing for `alarm` (a point in time) and `timer` (a duration), each with
 * an optional label after it. Pure; `now` is injected so tests are exact.
 *
 *   alarm 7:30                     next 7:30 (today, else tomorrow)
 *   alarm morgen 7:30 Zahnarzt     tomorrow / übermorgen / heute
 *   alarm fr 9                     next Friday (today if still ahead)
 *   alarm 24.12. 18:00             date this year, else next year
 *   alarm 24.12.2026 18:00 · alarm 2026-12-24 18:00
 *   alarm in 2h · alarm in 1h30m   relative
 *
 *   timer 25 · timer 25min Tee · timer 1h30m · timer 10:00 (mm:ss)
 */

import { parseTimerArg } from "./commands";

export type AlarmError = "empty" | "time" | "date" | "past";

export interface AlarmSpec {
  ok: true;
  /** Wall-clock due time, ms since epoch. */
  firesAt: number;
  /** The user's own words after the time, "" when none. */
  label: string;
  /** The parsed moment had an explicit date or weekday. */
  dated: boolean;
}

export interface AlarmFail {
  ok: false;
  reason: AlarmError;
}

export type AlarmResult = AlarmSpec | AlarmFail;

const DAY_WORDS: Record<string, number> = {
  heute: 0,
  today: 0,
  morgen: 1,
  tomorrow: 1,
  übermorgen: 2,
  uebermorgen: 2,
};

const WEEKDAYS: Record<string, number> = {
  so: 0, sonntag: 0, sun: 0, sunday: 0,
  mo: 1, montag: 1, mon: 1, monday: 1,
  di: 2, dienstag: 2, tue: 2, tues: 2, tuesday: 2,
  mi: 3, mittwoch: 3, wed: 3, wednesday: 3,
  do: 4, donnerstag: 4, thu: 4, thur: 4, thurs: 4, thursday: 4,
  fr: 5, freitag: 5, fri: 5, friday: 5,
  sa: 6, samstag: 6, sat: 6, saturday: 6,
};

/** `7`, `07`, `7:30`, `7h`, `7uhr` → minutes after midnight. */
export function parseClock(tok: string): number | null {
  const m = tok.toLowerCase().match(/^(\d{1,2})(?::(\d{2}))?(?:h|uhr)?$/);
  if (!m) return null;
  const h = Number(m[1]);
  const mi = m[2] != null ? Number(m[2]) : 0;
  if (h > 23 || mi > 59) return null;
  return h * 60 + mi;
}

/** A calendar date, or `null` when the token is not date-shaped,
 *  or `"bad"` when it is date-shaped but impossible (30.2.). */
function parseDate(tok: string, now: Date): { y: number | null; m: number; d: number } | null | "bad" {
  let y: number | null;
  let mo: number;
  let d: number;
  let m = tok.match(/^(\d{4})-(\d{1,2})-(\d{1,2})$/);
  if (m) {
    y = Number(m[1]);
    mo = Number(m[2]);
    d = Number(m[3]);
  } else {
    m = tok.match(/^(\d{1,2})\.(\d{1,2})\.(\d{2}|\d{4})?$/);
    if (!m) return null;
    d = Number(m[1]);
    mo = Number(m[2]);
    y = m[3] == null ? null : m[3].length === 2 ? 2000 + Number(m[3]) : Number(m[3]);
  }
  const check = new Date(y ?? now.getFullYear(), mo - 1, d);
  if (mo < 1 || mo > 12 || check.getMonth() !== mo - 1 || check.getDate() !== d) {
    // 29.2. without a year may exist next year; check a leap year.
    if (y == null && mo === 2 && d === 29) return { y, m: mo, d };
    return "bad";
  }
  return { y, m: mo, d };
}

function at(y: number, m: number, d: number, minutes: number): Date {
  return new Date(y, m - 1, d, Math.floor(minutes / 60), minutes % 60, 0, 0);
}

function addDays(base: Date, n: number): Date {
  return new Date(base.getFullYear(), base.getMonth(), base.getDate() + n);
}

/** `2h`, `90min`, `1h30m`, `1h30`, `45s`, `90` (minutes) → seconds. */
export function parseDurationToken(tok: string): number | null {
  const c = tok.toLowerCase().match(/^(\d+)h(\d+)(?:m|min)?$/);
  if (c) return Number(c[1]) * 3600 + Number(c[2]) * 60;
  const spec = parseTimerArg(tok);
  return spec ? spec.seconds : null;
}

export function parseAlarm(arg: string, now: Date = new Date()): AlarmResult {
  const toks = arg.trim().split(/\s+/).filter(Boolean);
  if (toks.length === 0) return { ok: false, reason: "empty" };

  // Relative: `in 2h`, `in 90 min`.
  if (toks[0].toLowerCase() === "in" && toks.length >= 2) {
    let secs = toks.length >= 3 ? parseTimerArg(`${toks[1]} ${toks[2]}`)?.seconds ?? null : null;
    let used = 3;
    if (secs == null) {
      secs = parseDurationToken(toks[1]);
      used = 2;
    }
    if (secs == null) return { ok: false, reason: "time" };
    return { ok: true, firesAt: now.getTime() + secs * 1000, label: toks.slice(used).join(" "), dated: false };
  }

  let i = 0;
  let day: Date | null = null;
  let yearGiven = true;
  const w0 = toks[0].toLowerCase();
  if (w0 in DAY_WORDS) {
    day = addDays(now, DAY_WORDS[w0]);
    i = 1;
  } else if (w0 in WEEKDAYS && toks.length >= 2 && parseClock(toks[1]) != null) {
    const ahead = (WEEKDAYS[w0] - now.getDay() + 7) % 7;
    day = addDays(now, ahead);
    i = 1;
  } else {
    const d = parseDate(toks[0], now);
    if (d === "bad") return { ok: false, reason: "date" };
    if (d) {
      yearGiven = d.y != null;
      day = new Date(d.y ?? now.getFullYear(), d.m - 1, d.d);
      if (d.y == null && day.getMonth() !== d.m - 1) {
        // 29.2. in a non-leap year: the next leap year.
        let y = now.getFullYear() + 1;
        while (new Date(y, 1, 29).getMonth() !== 1) y++;
        day = new Date(y, 1, 29);
      }
      i = 1;
    }
  }

  if (i >= toks.length) return { ok: false, reason: "time" };
  const minutes = parseClock(toks[i]);
  if (minutes == null) return { ok: false, reason: "time" };
  i++;
  if (toks[i]?.toLowerCase() === "uhr") i++;
  const label = toks.slice(i).join(" ");

  if (day == null) {
    let t = at(now.getFullYear(), now.getMonth() + 1, now.getDate(), minutes);
    if (t.getTime() <= now.getTime()) {
      const n = addDays(now, 1);
      t = at(n.getFullYear(), n.getMonth() + 1, n.getDate(), minutes);
    }
    return { ok: true, firesAt: t.getTime(), label, dated: false };
  }

  let t = at(day.getFullYear(), day.getMonth() + 1, day.getDate(), minutes);
  const w0IsWeekday = w0 in WEEKDAYS;
  if (t.getTime() <= now.getTime()) {
    if (w0IsWeekday) {
      const n = addDays(day, 7);
      t = at(n.getFullYear(), n.getMonth() + 1, n.getDate(), minutes);
    } else if (!yearGiven) {
      t = at(day.getFullYear() + 1, day.getMonth() + 1, day.getDate(), minutes);
    } else {
      return { ok: false, reason: "past" };
    }
  }
  return { ok: true, firesAt: t.getTime(), label, dated: true };
}

export interface TimerParse {
  seconds: number;
  /** Duration text, e.g. "25 minutes". */
  duration: string;
  label: string;
}

/** `timer` argument: a duration, then optional label words. */
export function parseTimer(arg: string): TimerParse | null {
  const toks = arg.trim().split(/\s+/).filter(Boolean);
  if (toks.length === 0) return null;
  // `12 min Tee` — number and unit as two words.
  if (toks.length >= 2) {
    const two = parseTimerArg(`${toks[0]} ${toks[1]}`);
    if (two) return { seconds: two.seconds, duration: two.label, label: toks.slice(2).join(" ") };
  }
  const first = toks[0];
  const rest = toks.slice(1).join(" ");
  const mmss = first.match(/^(\d{1,3}):(\d{2})$/);
  if (mmss && Number(mmss[2]) < 60) {
    const s = Number(mmss[1]) * 60 + Number(mmss[2]);
    if (s < 1) return null;
    return { seconds: s, duration: formatSpan(s * 1000), label: rest };
  }
  const secs = parseDurationToken(first);
  if (secs == null || secs < 1) return null;
  const one = parseTimerArg(first);
  return { seconds: secs, duration: one ? one.label : formatSpan(secs * 1000), label: rest };
}

/** Compact span: `2 d 4 h`, `1 h 05 min`, `12 min 30 s`, `45 s`. */
export function formatSpan(ms: number): string {
  const total = Math.max(0, Math.round(ms / 1000));
  const d = Math.floor(total / 86400);
  const h = Math.floor((total % 86400) / 3600);
  const m = Math.floor((total % 3600) / 60);
  const s = total % 60;
  if (d > 0) return h > 0 ? `${d} d ${h} h` : `${d} d`;
  if (h > 0) return `${h} h ${String(m).padStart(2, "0")} min`;
  if (m > 0) return s > 0 ? `${m} min ${s} s` : `${m} min`;
  return `${s} s`;
}

/** Live countdown `1:02:03` / `12:30`, days as `2 d 04:05:06`. */
export function formatCountdown(ms: number): string {
  const total = Math.max(0, Math.ceil(ms / 1000));
  const d = Math.floor(total / 86400);
  const h = Math.floor((total % 86400) / 3600);
  const m = Math.floor((total % 3600) / 60);
  const s = total % 60;
  const pad = (n: number) => String(n).padStart(2, "0");
  if (d > 0) return `${d} d ${pad(h)}:${pad(m)}:${pad(s)}`;
  if (h > 0) return `${h}:${pad(m)}:${pad(s)}`;
  return `${m}:${pad(s)}`;
}

/** Calendar days between the local dates of `now` and `when` (DST-safe). */
export function dayOffset(when: Date, now: Date): number {
  const a = Date.UTC(now.getFullYear(), now.getMonth(), now.getDate());
  const b = Date.UTC(when.getFullYear(), when.getMonth(), when.getDate());
  return Math.round((b - a) / 86_400_000);
}
