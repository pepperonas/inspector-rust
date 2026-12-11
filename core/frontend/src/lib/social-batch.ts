/**
 * Sequential batch downloads (a SoundCloud set, the link grabber's sets).
 *
 * Pure orchestration, so the rules are testable without the backend:
 *
 *  * **One after another.** yt-dlp saturates a link on its own.
 *  * **A failure never stops the rest.** One dead track in twelve is normal;
 *    it is recorded and the run moves on. Only an explicit stop ends early,
 *    and only between items (the running download finishes).
 */

export type TrackState = "pending" | "running" | "done" | "failed";

export interface BatchResult {
  done: number;
  /** Indices that failed, in order — what "Retry failed" re-runs. */
  failed: number[];
  /** The last file that arrived — revealed once at the end. */
  lastOk: string | null;
  stopped: boolean;
}

export async function runSequential<T>(
  items: readonly T[],
  work: (item: T, index: number) => Promise<string>,
  onState: (index: number, state: TrackState, note?: string) => void,
  shouldStop: () => boolean = () => false,
): Promise<BatchResult> {
  const res: BatchResult = { done: 0, failed: [], lastOk: null, stopped: false };
  for (let i = 0; i < items.length; i++) {
    if (shouldStop()) {
      res.stopped = true;
      break;
    }
    onState(i, "running");
    try {
      const out = await work(items[i], i);
      res.done += 1;
      res.lastOk = out;
      onState(i, "done", fileName(out));
    } catch (e) {
      res.failed.push(i);
      onState(i, "failed", cleanError(String(e)));
    }
  }
  return res;
}

/** The file name of a returned path (`/a/b/x.m4a` → `x.m4a`). */
export function fileName(path: string): string {
  return path.split(/[/\\]/).pop() || path;
}

/** `Error: download failed: …` → `download failed: …`. */
export function cleanError(msg: string): string {
  return msg.replace(/^Error:\s*/, "");
}

/** A readable placeholder for a track before it is downloaded — set entries
 *  arrive as bare URLs (`…/dbh-music/ablk005-fletcher-blurred-lines`). */
export function trackSlug(url: string): string {
  try {
    const seg = new URL(url).pathname.split("/").filter(Boolean).pop();
    return seg ? decodeURIComponent(seg).replace(/-+/g, " ") : url;
  } catch {
    return url;
  }
}

/** How many tracks a set holds vs. how many the listing gave (bounded). */
export function setCounts(meta: { track_count: number | null; entries: readonly string[] }): {
  total: number;
  listed: number;
  truncated: boolean;
} {
  const listed = meta.entries.length;
  const total = Math.max(meta.track_count ?? listed, listed);
  return { total, listed, truncated: total > listed };
}

/** True once metadata says the link is a playlist with tracks. */
export function isSet(meta: { entries?: readonly string[] } | null | undefined): boolean {
  return !!meta?.entries && meta.entries.length > 0;
}
