import { useEffect, useRef, useState } from "react";
import { Check, Download, ListMusic, Loader2, X } from "lucide-react";
import type { SocialMeta } from "../lib/ipc";
import { revealPath, setSuppressHide, socialDownload } from "../lib/ipc";
import { runSequential, setCounts, trackSlug, type TrackState } from "../lib/social-batch";
import { formatDuration } from "../lib/social-meta";
import { t, tn, useT } from "../lib/i18n";

interface Row {
  url: string;
  state: TrackState;
  note?: string;
}

/**
 * Download a whole SoundCloud set (or a user's track page): every track as
 * M4A, one after another, into `~/Downloads/<Set name>/`.
 *
 * Lazy-loaded from the preview's download bar (PreviewPanel ships at start-up
 * and the App chunk sits at its budget). The rules are the link grabber's:
 *
 *  * sequential (`runSequential`), a failed track never stops the rest, and
 *    "Retry failed" re-runs only those;
 *  * the popup is pinned while the set runs — a focus loss would unmount this
 *    component and abandon the run;
 *  * nothing is revealed per track; Finder opens once at the end.
 *
 * `autoStart` is the preview's Enter key: the download bar routes every run
 * request here (so there is exactly ONE path that can start a set — two would
 * race past the `running` guard) and this component acknowledges it.
 */
export function SocialSetDownload({
  meta,
  autoStart = false,
  onAutoStarted,
}: {
  meta: SocialMeta;
  autoStart?: boolean;
  onAutoStarted?: () => void;
}) {
  useT();
  const [rows, setRows] = useState<Row[]>(() => meta.entries.map((url) => ({ url, state: "pending" })));
  const [running, setRunning] = useState(false);
  const [finished, setFinished] = useState(false);
  /** Position in the current run (0-based) and the run's size — "3 of 12". */
  const [progress, setProgress] = useState<{ at: number; of: number } | null>(null);
  const stopRef = useRef(false);

  // ⚠️ The parent keys this component by the set URL, so another set starts
  // with fresh rows instead of the previous set's states.

  // Releasing the pin on unmount: an interrupted run must not leave the popup
  // unable to close.
  useEffect(() => () => void setSuppressHide(false).catch(() => undefined), []);

  const { total, listed, truncated } = setCounts(meta);
  const folder = meta.title;

  const run = async (indices: number[]) => {
    if (running || indices.length === 0) return;
    stopRef.current = false;
    setRunning(true);
    setFinished(false);
    void setSuppressHide(true).catch(() => undefined);
    setRows((r) => r.map((row, i) => (indices.includes(i) ? { ...row, state: "pending", note: undefined } : row)));
    const res = await runSequential(
      indices,
      (i) => socialDownload(meta.entries[i], "audio", false, undefined, undefined, folder),
      (k, state, note) => {
        const i = indices[k];
        if (state === "running") setProgress({ at: k, of: indices.length });
        setRows((r) => r.map((row, j) => (j === i ? { ...row, state, note } : row)));
      },
      () => stopRef.current,
    );
    setRunning(false);
    setProgress(null);
    void setSuppressHide(false).catch(() => undefined);
    setFinished(true);
    if (res.lastOk) void revealPath(res.lastOk).catch(() => undefined);
  };

  const all = () => meta.entries.map((_, i) => i);
  useEffect(() => {
    if (!autoStart) return;
    onAutoStarted?.();
    void run(all());
    // `run` reads the current state at call time; only the flag matters here.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [autoStart]);

  const failed = rows.map((r, i) => (r.state === "failed" ? i : -1)).filter((i) => i >= 0);
  const ok = rows.filter((r) => r.state === "done").length;
  const dur = formatDuration(meta.duration_s);

  return (
    <div className="mt-3 flex flex-col gap-2" data-testid="social-set">
      <div className="flex items-center gap-1.5 text-[11px] text-[var(--color-muted)]">
        <ListMusic size={12} />
        <span>{[tn("social.set_tracks", total), dur].filter(Boolean).join(" · ")}</span>
        {truncated && <span>· {t("social.set_truncated", { n: listed })}</span>}
      </div>

      {running ? (
        <div className="flex items-center gap-2">
          <Loader2 size={13} className="animate-spin text-[var(--color-accent)]" />
          <span className="flex-1 text-[12px] font-medium" data-testid="social-set-progress">
            {progress ? t("social.set_progress", { i: progress.at + 1, n: progress.of }) : ""}
          </span>
          <button
            type="button"
            onClick={() => {
              stopRef.current = true;
            }}
            className="md3-press rounded border border-[var(--color-border)] px-3 py-1 text-[11px] hover:border-rose-400 hover:text-rose-400"
          >
            <X size={11} className="inline" /> {t("lg.stop_after")}
          </button>
        </div>
      ) : (
        <button
          type="button"
          onClick={() => void run(all())}
          className="md3-press flex items-center justify-center gap-1.5 rounded bg-[var(--color-accent)] px-3 py-2 text-[12px] font-medium text-[var(--color-accent-fg)]"
        >
          <Download size={13} />
          {tn("social.download_set", listed)}
        </button>
      )}
      <div className="text-[11px] text-[var(--color-muted)]">{t("social.set_hint", { folder })}</div>

      {finished && (
        <div
          className={
            "md3-banner-in text-[11px] " + (ok === rows.length ? "text-emerald-400" : "text-amber-400")
          }
        >
          {t("social.set_done", { ok, n: rows.length, folder })}
        </div>
      )}

      <ul className="flex max-h-56 flex-col gap-0.5 overflow-y-auto">
        {rows.map((r, i) => (
          <li key={`${r.url}-${i}`} className="flex items-center gap-2 rounded px-1 py-0.5 text-[11px]">
            <StateIcon state={r.state} />
            <span className="w-[22px] shrink-0 text-right font-[var(--font-mono)] text-[10px] text-[var(--color-muted)]">
              {i + 1}
            </span>
            <span
              className={"min-w-0 flex-1 truncate " + (r.state === "failed" ? "text-rose-400" : "")}
              title={r.note ?? r.url}
            >
              {r.state === "failed" ? `${trackSlug(r.url)} — ${r.note ?? ""}` : (r.note ?? trackSlug(r.url))}
            </span>
          </li>
        ))}
      </ul>

      {failed.length > 0 && !running && (
        <button
          type="button"
          onClick={() => void run(failed)}
          className="md3-press self-start rounded border border-[var(--color-border)] px-3 py-1 text-[11px] hover:border-[var(--color-accent)]"
        >
          {t("lg.retry", { n: failed.length })}
        </button>
      )}
    </div>
  );
}

function StateIcon({ state }: { state: TrackState }) {
  if (state === "done") return <Check size={12} className="shrink-0 text-emerald-400" />;
  if (state === "failed") return <X size={12} className="shrink-0 text-rose-400" />;
  if (state === "running") return <Loader2 size={12} className="shrink-0 animate-spin text-[var(--color-accent)]" />;
  return <span className="h-[12px] w-[12px] shrink-0 rounded-full border border-[var(--color-border)]" />;
}
