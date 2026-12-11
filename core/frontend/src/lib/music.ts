/**
 * `music` — licence-safe local music generation (stage 1: engine setup).
 * Types mirror `core/rust-lib/src/music/ipc.rs`; the IPC wrappers live here
 * (like lib/tts.ts) so the panel and the settings section share them.
 */
import { invoke } from "@tauri-apps/api/core";
import { t, type MessageKey } from "./i18n";
import { formatBytesDecimal } from "./free-space";

export const MUSIC_SETUP_EVENT = "music-setup";

/** Step ids in setup order (Rust `setup::Step::id`). */
export const MUSIC_STEPS = ["uv", "python", "venv", "packages", "acestep", "helper", "weights", "probe"] as const;
export type MusicStepId = (typeof MUSIC_STEPS)[number];

export type MusicStep =
  | { step: Exclude<MusicStepId, "weights"> }
  | { step: "weights"; files: string[]; download_bytes: number };

export interface SetupProgress {
  step: MusicStepId;
  index: number;
  steps: number;
  done: number;
  total: number;
  /** running | done | failed | cancelled */
  state: string;
  error: string | null;
}

export type SetupStatus =
  | { state: "ready" }
  | { state: "missing"; plan: MusicStep[]; need_bytes: number; download_bytes: number }
  | { state: "running"; progress: SetupProgress }
  | { state: "failed"; error: string; message: string; plan: MusicStep[]; need_bytes: number; download_bytes: number };

export interface MusicStatus {
  supported: boolean;
  setup: SetupStatus | null;
  free_bytes: number | null;
  pressure: number | null;
  reserve_bytes: number;
  env_bytes: number;
  weights_bytes: number;
}

export const musicStatus = (withSizes = false) => invoke<MusicStatus>("music_status", { withSizes });
export const musicSetupStart = () => invoke<void>("music_setup_start");
export const musicSetupCancel = () => invoke<void>("music_setup_cancel");
export const musicEnvRemove = () => invoke<void>("music_env_remove");

/** Human sentence for a `music.*` sentinel the IPC rejected with. */
export function musicErrorText(error: string): string {
  const e = String(error).trim();
  if (e.startsWith("music.")) {
    const key = `music.err.${e.slice(6).split(":")[0]}` as MessageKey;
    const s = t(key);
    if (s !== key) return s;
  }
  return t("music.err.unknown");
}

export function stepLabel(id: MusicStepId): string {
  return t(`music.step.${id}` as MessageKey);
}

export const bytes = (n: number) => formatBytesDecimal(n);

/** What the panel shows for a status. */
export type MusicView = "loading" | "unsupported" | "setup" | "running" | "ready";

export function musicView(s: MusicStatus | null): MusicView {
  if (!s) return "loading";
  if (!s.supported) return "unsupported";
  switch (s.setup?.state) {
    case "ready":
      return "ready";
    case "running":
      return "running";
    case "missing":
    case "failed":
      return "setup";
    default:
      return "loading";
  }
}

/** Whether Enter / the button may start a setup now. */
export function canStartSetup(s: MusicStatus | null): boolean {
  return musicView(s) === "setup" && !diskShort(s);
}

/** True when the plan does not fit (need + reserve > free). Unknown free
 *  space never blocks — the backend checks again. */
export function diskShort(s: MusicStatus | null): boolean {
  const setup = s?.setup;
  if (!s || !setup || (setup.state !== "missing" && setup.state !== "failed")) return false;
  if (s.free_bytes == null) return false;
  return s.free_bytes < setup.need_bytes + s.reserve_bytes;
}

/** 0..1 progress of a running step (process steps report 0/0). */
export function stepFraction(p: SetupProgress): number {
  if (p.total <= 0) return 0;
  return Math.max(0, Math.min(1, p.done / p.total));
}
