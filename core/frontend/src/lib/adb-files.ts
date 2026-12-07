/**
 * File browser of the Android-Werkbank (v0.287.0): types, pure path helpers
 * and IPC wrappers. The rules that decide what may be deleted and how names
 * are freed live in Rust (`adb/files.rs`); this side only displays.
 */
import { invoke } from "@tauri-apps/api/core";
import { locale } from "./i18n";

export interface FileEntry {
  name: string;
  /** "dir" | "file" | "link" | "other" */
  kind: string;
  size: number;
  modified: string;
  perms: string;
  target: string | null;
}

export interface Listing {
  path: string;
  entries: FileEntry[];
}

export interface TransferProgress {
  job: number;
  kind: "download" | "upload" | "open";
  phase: "running" | "done" | "failed" | "cancelled";
  item: string;
  index: number;
  count: number;
  done: number;
  total: number;
  error: string | null;
  paths: string[];
}

export const EVENT_TRANSFER = "adb-transfer";
export const START_PATH = "/sdcard";

/** Quick jumps under the phone's shared storage. */
export const QUICK = [
  { path: "/sdcard", key: "adb.fs.q.storage" },
  { path: "/sdcard/DCIM", key: "adb.fs.q.dcim" },
  { path: "/sdcard/Download", key: "adb.fs.q.download" },
  { path: "/sdcard/Pictures", key: "adb.fs.q.pictures" },
  { path: "/sdcard/Documents", key: "adb.fs.q.documents" },
  { path: "/sdcard/Android/data", key: "adb.fs.q.appdata" },
] as const;

export function joinPath(dir: string, name: string): string {
  return dir === "/" ? `/${name}` : `${dir}/${name}`;
}

/** Parent folder; the root stays the root. */
export function parentPath(p: string): string {
  if (p === "/" || !p.includes("/")) return "/";
  const i = p.lastIndexOf("/");
  return i <= 0 ? "/" : p.slice(0, i);
}

/** Breadcrumbs: [{label:"/", path:"/"}, {label:"sdcard", path:"/sdcard"}, …]. */
export function crumbs(p: string): Array<{ label: string; path: string }> {
  const out = [{ label: "/", path: "/" }];
  let cur = "";
  for (const seg of p.split("/").filter(Boolean)) {
    cur += `/${seg}`;
    out.push({ label: seg, path: cur });
  }
  return out;
}

/** Where a link leads, as an absolute folder path (relative targets resolve
 *  against the folder the link is in). */
export function linkTarget(dir: string, target: string): string {
  if (target.startsWith("/")) return target;
  const parts = dir.split("/").filter(Boolean);
  for (const seg of target.split("/")) {
    if (seg === "..") parts.pop();
    else if (seg && seg !== ".") parts.push(seg);
  }
  return "/" + parts.join("/");
}

export function sizeText(n: number): string {
  const units = ["B", "KB", "MB", "GB", "TB"];
  let v = n;
  let u = 0;
  while (v >= 1024 && u < units.length - 1) {
    v /= 1024;
    u++;
  }
  const digits = u === 0 || v >= 100 ? 0 : 1;
  return `${v.toLocaleString(locale(), { maximumFractionDigits: digits, minimumFractionDigits: digits })} ${units[u]}`;
}

export function filterEntries(entries: readonly FileEntry[], q: string, hidden: boolean): FileEntry[] {
  const needle = q.trim().toLowerCase();
  return entries.filter((e) => (hidden || !e.name.startsWith(".")) && (!needle || e.name.toLowerCase().includes(needle)));
}

/** Share of a transfer done, 0..1; null when the total is unknown. */
export function transferShare(p: TransferProgress): number | null {
  if (p.total <= 0) return null;
  return Math.max(0, Math.min(1, p.done / p.total));
}

const PATH_KEY = (serial: string) => `ir.adb.files.path.${serial}`;

export function lastPath(serial: string): string {
  try {
    const p = localStorage.getItem(PATH_KEY(serial));
    return p && p.startsWith("/") ? p : START_PATH;
  } catch {
    return START_PATH;
  }
}

export function rememberPath(serial: string, path: string): void {
  try {
    localStorage.setItem(PATH_KEY(serial), path);
  } catch {
    /* private mode etc. */
  }
}

/** Errors the backend names with a sentinel → catalogue key. */
export const FILE_ERRORS: Record<string, string> = {
  "adb.files.exists": "adb.fs.err.exists",
  "adb.files.not_dir": "adb.fs.err.not_dir",
  "adb.files.denied": "adb.fs.err.denied",
  "adb.files.missing": "adb.fs.err.missing",
  "adb.files.bad_name": "adb.fs.err.bad_name",
  "adb.files.protected": "adb.fs.err.protected",
  "adb.files.busy": "adb.fs.err.busy",
};

export const filesList = (serial: string, path: string, root: boolean) =>
  invoke<Listing>("adb_files_list", { serial, path, root });
export const filesRoot = (serial: string) => invoke<boolean>("adb_files_root", { serial });
export const filesMkdir = (serial: string, dir: string, name: string, root: boolean) =>
  invoke<string>("adb_files_mkdir", { serial, dir, name, root });
export const filesRename = (serial: string, path: string, name: string, root: boolean) =>
  invoke<string>("adb_files_rename", { serial, path, name, root });
export const filesDelete = (serial: string, paths: string[], root: boolean) =>
  invoke<void>("adb_files_delete", { serial, paths, root });
export const filesDownload = (
  serial: string,
  items: Array<{ path: string; kind: string; size: number }>,
  root: boolean,
  open: boolean,
) => invoke<number>("adb_files_download", { serial, items, root, open });
export const filesUpload = (serial: string, locals: string[], dir: string) =>
  invoke<number>("adb_files_upload", { serial, locals, dir });
export const filesCancel = () => invoke<void>("adb_files_cancel");
