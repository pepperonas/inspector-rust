/**
 * `adb` panel, stage 2 (v0.284.0): the views, what a typed argument opens,
 * the controls with read-back, apps (details, permissions, backup, install)
 * and mirroring through scrcpy. Pure helpers + IPC wrappers; the Rust side
 * (adb/control.rs, adb/apps.rs, adb/mirror.rs) owns every command form.
 */

import { invoke } from "@tauri-apps/api/core";
import { t, type MessageKey } from "./i18n";
import type { AdbDashboard } from "./ipc";

export {
  ADB_SUB_ROWS,
  ADB_VIEWS,
  VIEW_LABEL,
  adbTarget,
  adbTargetLabel,
  type AdbAction,
  type AdbTarget,
  type AdbView,
} from "./adb-target";

// ── Device view ─────────────────────────────────────────────────────────────

export type AdbDashboardFull = AdbDashboard & {
  serial: string;
  battery_tech: string;
  cpu_pct: number | null;
};

const BATTERY_STATUS: Record<string, MessageKey> = {
  charging: "adb.bat.charging",
  discharging: "adb.bat.discharging",
  not_charging: "adb.bat.not_charging",
  full: "adb.bat.full",
};
const BATTERY_HEALTH: Record<string, MessageKey> = {
  good: "adb.bat.good",
  overheat: "adb.bat.overheat",
  dead: "adb.bat.dead",
  over_voltage: "adb.bat.over_voltage",
  cold: "adb.bat.cold",
};

/** Rust sends codes; unknown codes show as they came. */
export function batteryStatusText(code: string): string {
  const k = BATTERY_STATUS[code];
  return k ? t(k) : code;
}
export function batteryHealthText(code: string): string {
  const k = BATTERY_HEALTH[code];
  return k ? t(k) : code;
}

/** Load colour shared by every bar (green → amber → red). */
export function loadColor(pct: number): string {
  return pct >= 90 ? "#ef4444" : pct >= 70 ? "#f59e0b" : "#22c55e";
}

// ── Controls ────────────────────────────────────────────────────────────────

export interface ControlState {
  wifi: boolean | null;
  bluetooth: boolean | null;
  data: boolean | null;
  airplane: boolean | null;
  dnd: boolean | null;
  brightness: number | null;
  auto_brightness: boolean | null;
  timeout_ms: number | null;
  rotation: number | null;
  dark: boolean | null;
  font_scale: number | null;
  stay_awake: boolean | null;
  layout_bounds: boolean | null;
  overdraw: boolean | null;
  show_touches: boolean | null;
  pointer_location: boolean | null;
  animations: number | null;
  volume_media: number | null;
  volume_ring: number | null;
  volume_alarm: number | null;
  battery_simulated: boolean;
  idle_state: string;
}

/** Screen-off timeouts offered (ms) — the ADBOSS list. */
export const TIMEOUTS_MS = [15_000, 30_000, 60_000, 120_000, 300_000, 600_000, 1_800_000];

export function timeoutLabel(ms: number): string {
  return ms < 60_000 ? `${ms / 1000} s` : `${ms / 60_000} min`;
}

/** Font scales offered, percent. */
export const FONT_SCALES = [85, 100, 115, 130];
/** Animation speeds offered, percent (0 = off). */
export const ANIMATION_SCALES = [0, 50, 100];

/** 0 = automatic, 1..4 = fixed at 0°/90°/180°/270°. */
export const ROTATIONS = [0, 1, 2, 3, 4];
export function rotationLabel(r: number): string {
  return r === 0 ? t("adb.ctl.rotation_auto") : `${(r - 1) * 90}°`;
}

/** A simulation (battery, doze, demo) stays on after the panel closes — the
 *  view keeps a reset button visible while one is active. */
export function simulationActive(s: ControlState | null, demo: boolean): boolean {
  return !!s && (s.battery_simulated || s.idle_state === "IDLE" || demo);
}

export function adbControls(serial: string): Promise<ControlState> {
  return invoke("adb_controls", { serial });
}
export function adbControlSet(serial: string, what: string, value: number): Promise<ControlState> {
  return invoke("adb_control_set", { serial, what, value });
}
export function adbReboot(serial: string, mode: "system" | "bootloader" | "recovery"): Promise<void> {
  return invoke("adb_reboot", { serial, mode });
}
export function adbOpenUrl(serial: string, url: string): Promise<string> {
  return invoke("adb_open_url", { serial, url });
}

// ── Remote ──────────────────────────────────────────────────────────────────

/** Media and extra keys (the nav set lives in lib/adb.ts). */
export const MEDIA_KEYS: Array<{ label: string; code: string; title: MessageKey }> = [
  { label: "⏮", code: "KEYCODE_MEDIA_PREVIOUS", title: "adb.key.prev" },
  { label: "⏯", code: "KEYCODE_MEDIA_PLAY_PAUSE", title: "adb.key.play_pause" },
  { label: "⏭", code: "KEYCODE_MEDIA_NEXT", title: "adb.key.next" },
  { label: "⇥", code: "KEYCODE_TAB", title: "adb.key.tab" },
  { label: "⌫", code: "KEYCODE_DEL", title: "adb.key.delete" },
];

/** Mirrors adb/control.rs `valid_url`: scheme + rest, printable ASCII. */
export function validUrl(url: string): boolean {
  const u = url.trim();
  const i = u.indexOf(":");
  if (i <= 0 || i === u.length - 1 || u.length > 2048) return false;
  return /^[A-Za-z0-9+.-]+$/.test(u.slice(0, i)) && /^[\x21-\x7e]+$/.test(u);
}

/** A link worth offering from the Mac clipboard (http/https only). */
export function clipboardLink(text: string | null | undefined): string | null {
  const s = (text ?? "").trim();
  return /^https?:\/\/\S+$/i.test(s) && validUrl(s) ? s : null;
}

// ── Apps ────────────────────────────────────────────────────────────────────

export interface AppDetail {
  version: string;
  installed: string;
  updated: string;
}
export interface AppDetails {
  details: Record<string, AppDetail>;
  disabled: string[];
}
export interface Permission {
  name: string;
  granted: boolean;
  runtime: boolean;
}

/** `android.permission.READ_CONTACTS` → `READ_CONTACTS`. */
export function permissionShort(name: string): string {
  return name.replace(/^android\.permission\./, "");
}

/** Install codes the phone sends → a sentence. */
const INSTALL_ERRORS: Record<string, MessageKey> = {
  INSTALL_FAILED_VERSION_DOWNGRADE: "adb.inst.downgrade",
  INSTALL_FAILED_UPDATE_INCOMPATIBLE: "adb.inst.signature",
  INSTALL_FAILED_INSUFFICIENT_STORAGE: "adb.inst.storage",
  INSTALL_FAILED_OLDER_SDK: "adb.inst.older_sdk",
  INSTALL_FAILED_NO_MATCHING_ABIS: "adb.inst.abi",
  INSTALL_FAILED_USER_RESTRICTED: "adb.inst.user_restricted",
  INSTALL_FAILED_ALREADY_EXISTS: "adb.inst.exists",
  INSTALL_PARSE_FAILED_NO_CERTIFICATES: "adb.inst.unsigned",
  INSTALL_FAILED_MISSING_SPLIT: "adb.inst.missing_split",
};

/** Rust error → readable text (install codes, sentinels, else as is). */
export function adbErrorText(err: unknown): string {
  const s = String(err);
  const code = s.startsWith("adb.install.failed:") ? s.slice("adb.install.failed:".length) : null;
  if (code) {
    const k = INSTALL_ERRORS[code];
    return k ? t(k) : t("adb.inst.failed", { code });
  }
  const sentinels: Record<string, MessageKey> = {
    "adb.install.no_apk": "adb.inst.no_apk",
    "adb.install.bundle": "adb.inst.bundle",
    "adb.apk.not_found": "adb.apk_not_found",
    "adb.mirror.not_installed": "adb.mirror.not_installed",
    "adb.text_not_ascii": "adb.text_not_ascii",
  };
  const k = sentinels[s];
  return k ? t(k) : s;
}

/** Can these dropped paths be installed? (Rust decides finally.) */
export function installable(paths: string[]): boolean {
  if (paths.length === 0) return false;
  const ext = (p: string) => p.toLowerCase().split(".").pop() ?? "";
  if (paths.length === 1) return ["apk", "apks", "apkm", "xapk"].includes(ext(paths[0])) || !paths[0].includes(".");
  return paths.every((p) => ext(p) === "apk");
}

export function adbAppDetails(serial: string): Promise<AppDetails> {
  return invoke("adb_app_details", { serial });
}
export function adbPermissions(serial: string, pkg: string): Promise<Permission[]> {
  return invoke("adb_permissions", { serial, package: pkg });
}
export function adbPermissionSet(serial: string, pkg: string, permission: string, grant: boolean): Promise<Permission[]> {
  return invoke("adb_permission_set", { serial, package: pkg, permission, grant });
}
/** action: info | restrict_bg | allow_bg | uninstall_keep. */
export function adbAppExtra(serial: string, action: string, pkg: string): Promise<string> {
  return invoke("adb_app_extra", { serial, action, package: pkg });
}
export function adbBgRestricted(serial: string, pkg: string): Promise<boolean | null> {
  return invoke("adb_bg_restricted", { serial, package: pkg });
}
export function adbApkBackup(serial: string, pkg: string): Promise<string> {
  return invoke("adb_apk_backup", { serial, package: pkg });
}
export function adbInstall(serial: string, paths: string[]): Promise<void> {
  return invoke("adb_install", { serial, paths });
}

// ── Mirroring ───────────────────────────────────────────────────────────────

export interface MirrorOptions {
  screen_off: boolean;
  stay_awake: boolean;
  audio: boolean;
  max_size: number;
  record: boolean;
  source: "screen" | "camera";
  app: string | null;
  hid: boolean;
}
export interface MirrorInfo {
  installed: boolean;
  version: string | null;
  running: boolean;
  options: MirrorOptions | null;
}

export const MIRROR_DEFAULTS: MirrorOptions = {
  screen_off: false,
  stay_awake: true,
  audio: true,
  max_size: 0,
  record: false,
  source: "screen",
  app: null,
  hid: false,
};

/** scrcpy version gate, mirrors adb/mirror.rs `build_args`. */
export function mirrorSupports(version: string | null, feature: "app" | "camera" | "audio" | "hid"): boolean {
  if (!version) return feature === "audio";
  const [maj, min] = version.split(".").map((n) => Number(n) || 0);
  const need: Record<typeof feature, [number, number]> = {
    app: [3, 0],
    camera: [2, 2],
    audio: [2, 0],
    hid: [2, 4],
  };
  const [a, b] = need[feature];
  return maj > a || (maj === a && min >= b);
}

export function adbMirrorInfo(): Promise<MirrorInfo> {
  return invoke("adb_mirror_info");
}
export function adbMirrorStart(serial: string, options: MirrorOptions): Promise<string | null> {
  return invoke("adb_mirror_start", { serial, options });
}
export function adbMirrorStop(): Promise<void> {
  return invoke("adb_mirror_stop");
}
