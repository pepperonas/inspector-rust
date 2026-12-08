/**
 * Shell, settings browser and network & ports of the Android-Werkbank
 * (v0.288.0): types, pure helpers and IPC wrappers.
 */
import { invoke } from "@tauri-apps/api/core";

// ── Shell ─────────────────────────────────────────────────────────────────

export const EVENT_SHELL = "adb-shell";
export const EVENT_SHELL_END = "adb-shell-end";
export const HISTORY_MAX = 100;
/** Characters kept in the output pane (older text is dropped). */
export const OUTPUT_MAX = 400_000;

export interface ShellChunk {
  gen: number;
  text: string;
  err: boolean;
}

export interface ShellStatus {
  running: boolean;
  gen: number;
  root: boolean;
  serial: string | null;
}

export const QUICK_COMMANDS = [
  "getprop ro.product.model",
  "getprop ro.build.version.release",
  "ps -A | head -40",
  "df -h",
  "ip -o addr",
  "dumpsys battery",
  "pm list packages -3",
  "top -b -n 1 | head -20",
] as const;

/** New entry at the end; an immediate repeat is not stored twice; capped. */
export function pushHistory(h: readonly string[], line: string, max = HISTORY_MAX): string[] {
  const l = line.trim();
  if (!l || h[h.length - 1] === l) return [...h];
  const next = [...h, l];
  return next.length > max ? next.slice(next.length - max) : next;
}

/** ↑/↓ through the history: `pos` = h.length means "the line being typed". */
export function historyStep(h: readonly string[], pos: number, dir: -1 | 1): number {
  return Math.max(0, Math.min(h.length, pos + dir));
}

export function appendOutput(cur: string, add: string, max = OUTPUT_MAX): string {
  const next = cur + add;
  if (next.length <= max) return next;
  const cut = next.indexOf("\n", next.length - max);
  return next.slice(cut < 0 ? next.length - max : cut + 1);
}

const HIST_KEY = (serial: string) => `ir.adb.shell.history.${serial}`;
export function loadHistory(serial: string): string[] {
  try {
    const v = JSON.parse(localStorage.getItem(HIST_KEY(serial)) ?? "[]");
    return Array.isArray(v) ? v.filter((x): x is string => typeof x === "string").slice(-HISTORY_MAX) : [];
  } catch {
    return [];
  }
}
export function saveHistory(serial: string, h: readonly string[]): void {
  try {
    localStorage.setItem(HIST_KEY(serial), JSON.stringify(h));
  } catch {
    /* ignore */
  }
}

export const shellStart = (serial: string, root: boolean) => invoke<number>("adb_shell_start", { serial, root });
export const shellSend = (line: string) => invoke<void>("adb_shell_send", { line });
export const shellStop = () => invoke<void>("adb_shell_stop");
export const shellStatus = () => invoke<ShellStatus>("adb_shell_status");

// ── Settings ──────────────────────────────────────────────────────────────

export const NAMESPACES = ["system", "secure", "global"] as const;
export type Namespace = (typeof NAMESPACES)[number];

export interface Setting {
  key: string;
  value: string;
}

/** One change of this session, for undo. `before` null = did not exist. */
export interface Change {
  ns: Namespace;
  key: string;
  before: string | null;
  after: string | null;
}

export function filterSettings(list: readonly Setting[], q: string): Setting[] {
  const n = q.trim().toLowerCase();
  if (!n) return [...list];
  return list.filter((s) => s.key.toLowerCase().includes(n) || s.value.toLowerCase().includes(n));
}

/** What undoing a change writes: the old value, or delete if there was none. */
export function undoOf(c: Change): { ns: Namespace; key: string; value: string | null } {
  return { ns: c.ns, key: c.key, value: c.before };
}

export const settingsList = (serial: string, ns: Namespace) => invoke<Setting[]>("adb_settings_list", { serial, ns });
/** `value` null deletes. Resolves to what the phone stored afterwards. */
export const settingsPut = (serial: string, ns: Namespace, key: string, value: string | null) =>
  invoke<string | null>("adb_settings_put", { serial, ns, key, value });

// ── Network & ports ───────────────────────────────────────────────────────

export interface Address {
  iface: string;
  family: string;
  addr: string;
  scope: string;
}
export interface Rule {
  local: string;
  remote: string;
}
export interface NetInfo {
  addresses: Address[];
  forwards: Rule[];
  reverses: Rule[];
  devtools: string[];
}

/** Port number typed by hand → `tcp:N`, or null when it is not a port. */
export function tcpSpec(input: string, allowZero = false): string | null {
  const t = input.trim().replace(/^tcp:/, "");
  if (!/^\d{1,5}$/.test(t)) return null;
  const n = Number(t);
  return n <= 65535 && (n > 0 || allowZero) ? `tcp:${n}` : null;
}

export const portsInfo = (serial: string) => invoke<NetInfo>("adb_ports_info", { serial });
export const portsAdd = (serial: string, reverse: boolean, local: string, remote: string) =>
  invoke<string>("adb_ports_add", { serial, reverse, local, remote });
export const portsRemove = (serial: string, reverse: boolean, local: string) =>
  invoke<void>("adb_ports_remove", { serial, reverse, local });
