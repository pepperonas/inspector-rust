/** Display text for timers and alarms (panel, command row, stored label). */

import { dayOffset, formatSpan } from "./alarm-parse";
import { locale, t } from "./i18n";

export function clockText(ms: number): string {
  return new Intl.DateTimeFormat(locale(), { hour: "2-digit", minute: "2-digit" }).format(new Date(ms));
}

/** "Today 7:30", "Tomorrow 7:30", "Fri, 11.12. 09:00", with a year when it
 *  is not this year. */
export function whenText(ms: number, now: Date = new Date()): string {
  const when = new Date(ms);
  const off = dayOffset(when, now);
  const time = clockText(ms);
  if (off === 0) return `${t("tm.today")} ${time}`;
  if (off === 1) return `${t("tm.tomorrow")} ${time}`;
  const opts: Intl.DateTimeFormatOptions = { weekday: "short", day: "2-digit", month: "2-digit" };
  if (when.getFullYear() !== now.getFullYear()) opts.year = "numeric";
  return `${new Intl.DateTimeFormat(locale(), opts).format(when)} ${time}`;
}

/** Label stored with an alarm: the user's own name, else the moment. */
export function alarmLabel(firesAt: number, label: string, now: Date = new Date()): string {
  return label ? label : `${t("tm.title_alarm")} ${whenText(firesAt, now)}`;
}

/** Label stored with a timer: "Tee (25 minutes)" or just the duration. */
export function timerLabel(duration: string, label: string): string {
  return label ? `${label} (${duration})` : duration;
}

/** The query hangs the panel on the keyword alone (`timer`, `alarm`,
 *  `wecker`, `countdown`) — the commands need an argument, so the parsed
 *  command is null exactly when the list of running timers helps most. */
export function timerQueryKind(query: string): { kind: "timer" | "alarm"; arg: string } | null {
  const m = query.match(/^\s*(timer|countdown|alarm|wecker)(?:\s+(.*))?$/i);
  if (!m) return null;
  const kw = m[1].toLowerCase();
  return { kind: kw === "alarm" || kw === "wecker" ? "alarm" : "timer", arg: (m[2] ?? "").trim() };
}

/** "12 min" from now until `ms` (command-row hint). */
export function spanUntil(ms: number): string {
  return formatSpan(ms - Date.now());
}

/** Clock time `seconds` from now. */
export function clockIn(seconds: number): string {
  return clockText(Date.now() + seconds * 1000);
}
