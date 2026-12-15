import type { LiveJob } from "./ipc";

export type OverlayPhase = "starting" | "recording" | "finalizing" | "done";

/** What the stop pill shows for a dictation (null = not reported yet). */
export function overlayPhase(job: LiveJob | null): OverlayPhase {
  if (!job) return "starting";
  switch (job.state) {
    case "starting":
      return "starting";
    case "recording":
      return "recording";
    case "finalizing":
      return "finalizing";
    default:
      return "done";
  }
}

/** Recorded time as `m:ss` (`h:mm:ss` from an hour); never negative. */
export function recordedClock(startedMs: number, nowMs: number): string {
  const total = Math.max(0, Math.floor((nowMs - startedMs) / 1000));
  const h = Math.floor(total / 3600);
  const m = Math.floor((total % 3600) / 60);
  const s = String(total % 60).padStart(2, "0");
  return h > 0 ? `${h}:${String(m).padStart(2, "0")}:${s}` : `${m}:${s}`;
}
