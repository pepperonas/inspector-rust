import type { LiveJob } from "./ipc";

/** What the window shows (Rust: `dictation_overlay::View`). */
export interface OverlayView {
  mode: "pill" | "card" | "edit" | "note";
  /** The editor's text. */
  text: string;
  /** How it ended, or a problem above the editor. */
  note: string | null;
  ok: boolean;
}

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

/** The locale key of the status line. */
export function phaseKey(phase: OverlayPhase, card: boolean, correcting: boolean): string {
  if (correcting) return "dict.overlay.correcting";
  if (phase === "finalizing") return "dict.overlay.finalizing";
  if (phase === "recording") return card ? "dict.overlay.recording_card" : "dict.overlay.recording";
  return "dict.overlay.starting";
}

/** The dictated text: finished sentences and the words still being spoken.
 *  `max` keeps only the end (whole words) — the pill has two lines. */
export function heardText(job: LiveJob | null, max: number | null): { done: string; open: string } {
  const open = (job?.partial ?? "").trim();
  let done = (job?.committed ?? "").trim();
  if (max !== null) {
    const room = Math.max(0, max - open.length);
    if (done.length > room) {
      const cut = done.slice(done.length - room);
      const word = cut.indexOf(" ");
      done = room > 0 && word >= 0 ? `…${cut.slice(word)}` : "";
    }
  }
  return { done: done && open ? `${done} ` : done, open };
}
