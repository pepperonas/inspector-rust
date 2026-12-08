/**
 * What `adb <word>` opens (v0.284.0). Kept apart from adb-tools.ts so the
 * start-up chunk (App.tsx) only carries these few tables, not the panel's
 * helpers and IPC wrappers.
 */

import { t, type MessageKey } from "./i18n";

// ── Views and what an argument opens ───────────────────────────────────────

export type AdbView = "device" | "control" | "remote" | "apps" | "connect";
/** One-shot actions an argument can ask for (run on Enter, never per keystroke). */
export type AdbAction = "screenshot" | "record" | "mirror" | "reboot" | "install" | "logcat" | "files" | "shell" | "settings" | "ports" | "workbench";

export const ADB_VIEWS: AdbView[] = ["device", "control", "remote", "apps", "connect"];

export const VIEW_LABEL: Record<AdbView, MessageKey> = {
  device: "adb.view.device",
  control: "adb.view.control",
  remote: "adb.view.remote",
  apps: "adb.view.apps",
  connect: "adb.view.connect",
};

/** Words per target, German and English; a typed prefix of ≥ 2 letters counts. */
const WORDS: Array<{ words: string[]; view: AdbView; action?: AdbAction }> = [
  { words: ["gerät", "geraet", "device", "info", "status"], view: "device" },
  { words: ["steuern", "control", "schalter", "settings"], view: "control" },
  { words: ["fernbedienung", "remote", "eingabe", "input", "tasten"], view: "remote" },
  { words: ["apps", "app", "pakete", "packages"], view: "apps" },
  { words: ["koppeln", "pair", "qr", "verbinden", "connect", "wifi", "wlan"], view: "connect" },
  { words: ["spiegeln", "mirror", "scrcpy"], view: "device", action: "mirror" },
  { words: ["screenshot", "bildschirmfoto", "shot"], view: "device", action: "screenshot" },
  { words: ["aufnahme", "record", "video"], view: "device", action: "record" },
  { words: ["neustart", "reboot"], view: "device", action: "reboot" },
  { words: ["installieren", "install", "apk"], view: "apps", action: "install" },
  { words: ["logcat", "log", "protokoll"], view: "device", action: "logcat" },
  { words: ["dateien", "files", "datei", "dateimanager"], view: "device", action: "files" },
  { words: ["shell", "terminal", "konsole"], view: "device", action: "shell" },
  { words: ["einstellungen", "systemeinstellungen"], view: "device", action: "settings" },
  { words: ["ports", "netz", "network", "forward", "devtools"], view: "device", action: "ports" },
  { words: ["werkbank", "workbench", "fenster"], view: "device", action: "workbench" },
];

export interface AdbTarget {
  view: AdbView;
  action?: AdbAction;
  /** The canonical word for the command row label. */
  word?: string;
}

/** `adb <arg>` → view (+ action). Unknown → the device view. */
export function adbTarget(arg: string): AdbTarget {
  const a = arg.trim().toLowerCase();
  if (a.length < 2) return { view: "device" };
  for (const w of WORDS) {
    const hit = w.words.find((x) => x === a || (a.length >= 2 && x.startsWith(a)));
    if (hit) return { view: w.view, action: w.action, word: w.words[0] };
  }
  return { view: "device" };
}

const VIEW_ROW: Record<AdbView, MessageKey> = {
  device: "cmd.adb.view_device",
  control: "cmd.adb.view_control",
  remote: "cmd.adb.view_remote",
  apps: "cmd.adb.view_apps",
  connect: "cmd.adb.view_connect",
};
const ACTION_ROW: Record<AdbAction, MessageKey> = {
  screenshot: "cmd.adb.do_screenshot",
  record: "cmd.adb.do_record",
  mirror: "cmd.adb.do_mirror",
  reboot: "cmd.adb.do_reboot",
  install: "cmd.adb.do_install",
  logcat: "cmd.adb.do_logcat",
  files: "cmd.adb.do_files",
  shell: "cmd.adb.do_shell",
  settings: "cmd.adb.do_settings",
  ports: "cmd.adb.do_ports",
  workbench: "cmd.adb.do_workbench",
};

/** Command-row label for a typed `adb <arg>`. */
export function adbTargetLabel(target: AdbTarget): string {
  return t(target.action ? ACTION_ROW[target.action] : VIEW_ROW[target.view]);
}

/** The sub-rows shown under a bare `adb` (discoverable without knowing words). */
export const ADB_SUB_ROWS: Array<{ word: string; key: MessageKey }> = [
  { word: "koppeln", key: "cmd.adb.sub_pair" },
  { word: "steuern", key: "cmd.adb.sub_control" },
  { word: "fernbedienung", key: "cmd.adb.sub_remote" },
  { word: "apps", key: "cmd.adb.sub_apps" },
  { word: "spiegeln", key: "cmd.adb.sub_mirror" },
  { word: "installieren", key: "cmd.adb.sub_install" },
  { word: "logcat", key: "cmd.adb.sub_logcat" },
  { word: "dateien", key: "cmd.adb.sub_files" },
  { word: "shell", key: "cmd.adb.sub_shell" },
];

