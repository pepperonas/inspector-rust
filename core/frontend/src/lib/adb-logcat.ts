/**
 * Logcat in the Android-Werkbank (v0.286.0): the line type, the filter and
 * the IPC wrappers. Filtering runs over everything received, so a changed
 * filter applies to the past too.
 */
import { invoke } from "@tauri-apps/api/core";

export interface LogLine {
  seq: number;
  time: string;
  pid: number;
  tid: number;
  /** V D I W E F, or "-" for a line logcat didn't format (stack traces). */
  level: string;
  tag: string;
  msg: string;
}

export const LEVELS = ["V", "D", "I", "W", "E", "F"] as const;
export type Level = (typeof LEVELS)[number];
export const BUFFERS = ["main", "system", "crash", "events", "radio"] as const;

/** Lines kept in the window (matches the Rust ring). */
export const MAX_LINES = 50_000;

export interface LogFilter {
  /** Lowest level shown. */
  minLevel: Level;
  /** Tag contains (case-insensitive); empty = any. */
  tag: string;
  /** Text in tag or message; `/…/` = regular expression. */
  text: string;
  /** Only these process ids (from an app); null = all. */
  pids: number[] | null;
  /** Only crashes: fatal lines, `FATAL EXCEPTION`, `AndroidRuntime` errors. */
  crashesOnly: boolean;
}

export const DEFAULT_FILTER: LogFilter = { minLevel: "V", tag: "", text: "", pids: null, crashesOnly: false };

/** `/abc/i`-style text → RegExp; a broken pattern → null (and the UI says so). */
export function textMatcher(text: string): ((s: string) => boolean) | null {
  const t = text.trim();
  if (!t) return () => true;
  const m = /^\/(.+)\/([a-z]*)$/.exec(t);
  if (m) {
    try {
      const re = new RegExp(m[1], m[2].includes("i") ? "i" : "");
      return (s) => re.test(s);
    } catch {
      return null;
    }
  }
  const lower = t.toLowerCase();
  return (s) => s.toLowerCase().includes(lower);
}

function isCrash(l: LogLine): boolean {
  return l.level === "F" || l.msg.includes("FATAL EXCEPTION") || (l.tag === "AndroidRuntime" && l.level === "E");
}

/** Pure: the lines a filter lets through. Unformatted lines ("-", stack
 *  trace continuations) follow the line before them, so a stack trace
 *  stays whole under its exception. */
export function applyFilter(lines: readonly LogLine[], f: LogFilter): LogLine[] {
  const match = textMatcher(f.text) ?? (() => true);
  const min = LEVELS.indexOf(f.minLevel);
  const tag = f.tag.trim().toLowerCase();
  const pids = f.pids ? new Set(f.pids) : null;
  const out: LogLine[] = [];
  let prevShown = false;
  for (const l of lines) {
    if (l.level === "-") {
      if (prevShown) out.push(l);
      continue;
    }
    const ok =
      LEVELS.indexOf(l.level as Level) >= min &&
      (!tag || l.tag.toLowerCase().includes(tag)) &&
      (!pids || pids.has(l.pid)) &&
      (!f.crashesOnly || isCrash(l)) &&
      (match(l.tag) || match(l.msg));
    prevShown = ok;
    if (ok) out.push(l);
  }
  return out;
}

/** Append a batch, keeping at most `max` lines (oldest go first). */
export function appendCapped(cur: LogLine[], add: readonly LogLine[], max = MAX_LINES): LogLine[] {
  const next = cur.concat(add);
  return next.length > max ? next.slice(next.length - max) : next;
}

/** Indices in `shown` whose text matches the search — for Next/Previous. */
export function searchHits(shown: readonly LogLine[], q: string): number[] {
  const m = textMatcher(q);
  if (!q.trim() || !m) return [];
  const out: number[] = [];
  shown.forEach((l, i) => {
    if (m(l.tag) || m(l.msg)) out.push(i);
  });
  return out;
}

/** Next hit after `from` (wraps); `dir` -1 = previous. -1 when none. */
export function nextHit(hits: readonly number[], from: number, dir: 1 | -1): number {
  if (hits.length === 0) return -1;
  if (dir === 1) return hits.find((h) => h > from) ?? hits[0];
  for (let i = hits.length - 1; i >= 0; i--) if (hits[i] < from) return hits[i];
  return hits[hits.length - 1];
}

export const LEVEL_COLOR: Record<string, string> = {
  V: "#888888",
  D: "#2196F3",
  I: "#4CAF50",
  W: "#FFC107",
  E: "#F44336",
  F: "#E040FB",
  "-": "var(--color-muted)",
};

export interface LogcatStatus {
  running: boolean;
  serial: string | null;
  gen: number;
  lines: LogLine[];
}

export const EVENT_LOGCAT = "adb-logcat";
export const EVENT_LOGCAT_END = "adb-logcat-end";
export const EVENT_TAB = "adb-workbench-tab";

export function adbOpenWorkbench(tab: string, fromPopup: boolean): Promise<void> {
  return invoke("adb_open_workbench", { tab, fromPopup });
}
export function adbLogcatStart(serial: string, buffers: string[]): Promise<number> {
  return invoke("adb_logcat_start", { serial, buffers });
}
export function adbLogcatStop(): Promise<void> {
  return invoke("adb_logcat_stop");
}
export function adbLogcatStatus(): Promise<LogcatStatus> {
  return invoke("adb_logcat_status");
}
export function adbLogcatClear(serial: string): Promise<void> {
  return invoke("adb_logcat_clear", { serial });
}
export function adbLogcatPids(serial: string, pkg: string): Promise<number[]> {
  return invoke("adb_logcat_pids", { serial, package: pkg });
}
export function adbLogcatSave(lines: LogLine[]): Promise<{ path: string }> {
  return invoke("adb_logcat_save", { lines });
}
