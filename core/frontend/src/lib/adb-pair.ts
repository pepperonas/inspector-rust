/**
 * Wireless pairing + remembered phones (adb/pair.rs, adb/devices.rs,
 * adb/ipc.rs). IPC wrappers live here rather than in ipc.ts so the whole
 * pairing surface is one file.
 */

import { invoke } from "@tauri-apps/api/core";
import type { AdbDevice, AdbStatus } from "./ipc";
import { t, type MessageKey } from "./i18n";

export interface RememberedPhone {
  /** mDNS name, e.g. `adb-RFCX10L7PVN-plyKTn`. */
  guid: string;
  model: string;
  name: string;
  last_seen_ms: number;
}

export interface AdbOverview extends AdbStatus {
  remembered: RememberedPhone[];
  selected: string | null;
  pairing: boolean;
}

export interface QrCredentials {
  name: string;
  password: string;
  /** `WIFI:T:ADB;S:<name>;P:<password>;;` */
  payload: string;
}

export type PairPhase = "waiting" | "pairing" | "connecting" | "done" | "failed";

export interface PairProgress {
  phase: PairPhase;
  error: string | null;
  device: AdbDevice | null;
  guid: string | null;
}

export const EVENT_PAIR = "adb-pair-progress";
export const EVENT_DEVICES = "adb-devices-changed";

export const adbOverview = (): Promise<AdbOverview> => invoke("adb_overview");
export const adbSelect = (serial: string): Promise<void> => invoke("adb_select", { serial });
export const adbPairQrStart = (): Promise<QrCredentials> => invoke("adb_pair_qr_start");
export const adbPairCode = (code: string, target: string): Promise<void> =>
  invoke("adb_pair_code", { code, target });
export const adbPairCancel = (): Promise<void> => invoke("adb_pair_cancel");
export const adbMdnsOk = (): Promise<boolean> => invoke("adb_mdns_ok");
export const adbForget = (guid: string): Promise<RememberedPhone[]> => invoke("adb_forget", { guid });
export const adbRename = (guid: string, name: string): Promise<RememberedPhone[]> =>
  invoke("adb_rename", { guid, name });
export const getAdbAutoReconnect = (): Promise<boolean> => invoke("get_adb_auto_reconnect");
export const setAdbAutoReconnect = (enabled: boolean): Promise<void> =>
  invoke("set_adb_auto_reconnect", { enabled });

/** Sentinels from adb/pair.rs → catalogue keys. Pinned against the Rust
 *  constants in adb-pair.test.ts. */
export const PAIR_ERRORS: Record<string, MessageKey> = {
  "adb.pair.wrong_code": "adbpair.err.wrong_code",
  "adb.pair.timeout": "adbpair.err.timeout",
  "adb.pair.cancelled": "adbpair.err.cancelled",
  "adb.pair.no_service": "adbpair.err.no_service",
  "adb.pair.ambiguous": "adbpair.err.ambiguous",
  "adb.pair.bad_code": "adbpair.err.bad_code",
  "adb.pair.bad_target": "adbpair.err.bad_target",
  "adb.pair.not_connected": "adbpair.err.not_connected",
  "adb.pair.busy": "adbpair.err.busy",
  "adb.not_found": "adbpair.err.no_adb",
};

/** A sentence for whatever the flow reported (adb's own text passes through). */
export function pairErrorText(err: string | null | undefined): string {
  if (!err) return "";
  const key = PAIR_ERRORS[err.trim()];
  return key ? t(key) : err;
}

export const PHASE_KEYS: Record<PairPhase, MessageKey> = {
  waiting: "adbpair.phase.waiting",
  pairing: "adbpair.phase.pairing",
  connecting: "adbpair.phase.connecting",
  done: "adbpair.phase.done",
  failed: "adbpair.phase.failed",
};

/** Six digits, spaces allowed while typing (the phone shows `250 909`). */
export function normaliseCode(input: string): string {
  return input.replace(/\s+/g, "");
}

export function codeValid(input: string): boolean {
  return /^\d{6}$/.test(normaliseCode(input));
}

/** The optional target next to the code: empty, a port, or `ip:port`. */
export function targetValid(input: string): boolean {
  const s = input.trim();
  if (s === "") return true;
  const port = s.replace(/^:/, "");
  if (/^\d{1,5}$/.test(port)) return Number(port) > 0 && Number(port) <= 65535;
  const m = /^(\d{1,3})\.(\d{1,3})\.(\d{1,3})\.(\d{1,3}):(\d{1,5})$/.exec(s);
  if (!m) return false;
  return m.slice(1, 5).every((o) => Number(o) <= 255) && Number(m[5]) > 0 && Number(m[5]) <= 65535;
}

/** The mDNS name inside an adb serial (`adb-X-y._adb-tls-connect._tcp` → `adb-X-y`). */
export function guidOfSerial(serial: string): string | null {
  const i = serial.indexOf("._adb-tls-connect.");
  return i > 0 ? serial.slice(0, i) : null;
}

/** Remembered phones that are not connected right now. */
export function offlineRemembered(
  remembered: readonly RememberedPhone[],
  devices: readonly AdbDevice[],
): RememberedPhone[] {
  const up = new Set(
    devices.filter((d) => d.state === "device").map((d) => guidOfSerial(d.serial)).filter(Boolean),
  );
  return remembered.filter((r) => !up.has(r.guid));
}

/** The name to show for a device: the user's name for it, else the model. */
export function phoneLabel(device: AdbDevice, remembered: readonly RememberedPhone[]): string {
  const guid = guidOfSerial(device.serial);
  const r = guid ? remembered.find((x) => x.guid === guid) : undefined;
  if (r?.name) return r.name;
  return device.model && device.model !== "unknown" ? device.model : device.serial;
}

/** Which device to show: the stored choice if it is listed, else the first
 *  online one, else the first one. */
export function pickSerial(
  devices: readonly AdbDevice[],
  current: string | null,
  stored: string | null,
): string | null {
  for (const want of [current, stored]) {
    if (want && devices.some((d) => d.serial === want)) return want;
  }
  return devices.find((d) => d.state === "device")?.serial ?? devices[0]?.serial ?? null;
}
