import { useCallback, useEffect, useState } from "react";
import { convertFileSrc } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { Library, RotateCcw, Star, Trash2 } from "lucide-react";
import { locale, t, useT, type MessageKey } from "../lib/i18n";
import { ConfirmButton } from "./ConfirmButton";
import { MusicExport } from "./MusicExport";
import {
  MUSIC_DONE_EVENT,
  formatDuration,
  groupLibrary,
  keyLabel,
  musicAgain,
  musicErrorText,
  musicLibrary,
  musicLibraryDelete,
  musicLibraryStar,
  similarityBadge,
  type LibraryJob,
} from "../lib/music";

/**
 * `music library` — earlier jobs with prompt, seed, playback, export, "same
 * seed again", star (kept by the pruner) and an inline two-stage delete.
 * Nothing plays by itself.
 */
export function MusicLibrary() {
  useT();
  const [jobs, setJobs] = useState<LibraryJob[] | null>(null);
  const [error, setError] = useState("");
  const [note, setNote] = useState("");

  const load = useCallback(() => {
    musicLibrary(200)
      .then((rows) => setJobs(groupLibrary(rows)))
      .catch((e) => setError(musicErrorText(String(e))));
  }, []);

  useEffect(() => {
    load();
    const un = listen(MUSIC_DONE_EVENT, () => load());
    return () => {
      void un.then((f) => f());
    };
  }, [load]);

  const star = (j: LibraryJob) => {
    setJobs((js) => js?.map((x) => (x.job_id === j.job_id ? { ...x, starred: !j.starred } : x)) ?? js);
    musicLibraryStar(j.job_id, !j.starred).catch((e) => {
      setError(musicErrorText(String(e)));
      load();
    });
  };

  const remove = (j: LibraryJob) => {
    musicLibraryDelete(j.job_id)
      .then(() => setJobs((js) => js?.filter((x) => x.job_id !== j.job_id) ?? js))
      .catch((e) => setError(musicErrorText(String(e))));
  };

  const again = (j: LibraryJob) => {
    setError("");
    musicAgain(j.job_id)
      .then(() => setNote(t("music.library.queued")))
      .catch((e) => setError(musicErrorText(String(e))));
  };

  const date = (ms: number) =>
    new Intl.DateTimeFormat(locale(), { dateStyle: "medium", timeStyle: "short" }).format(new Date(ms));

  return (
    <div className="flex flex-col gap-3" data-testid="music-library">
      <div className="flex items-center gap-1.5 font-semibold">
        <Library size={13} className="text-[var(--color-accent)]" />
        {t("music.library.title")}
      </div>
      {jobs && jobs.length === 0 && (
        <div className="text-[var(--color-muted)]" data-testid="music-library-empty">
          {t("music.library.empty")}
        </div>
      )}
      {jobs?.map((j) => (
        <div key={j.job_id} className="flex flex-col gap-2 rounded-lg border border-[var(--color-border)] p-3" data-testid="music-library-job">
          <div className="flex items-start gap-2">
            <div className="min-w-0 flex-1">
              <div className="truncate font-semibold" title={j.caption}>
                {j.caption}
              </div>
              <div className="text-[11px] text-[var(--color-muted)]">
                {[
                  date(j.created_ms),
                  t(`music.mode.${j.mode}` as MessageKey),
                  j.bpm != null ? `${j.bpm} BPM` : null,
                  j.key ? keyLabel(j.key) : null,
                  formatDuration(j.duration_s),
                  j.template_name ? t("music.library.template", { name: j.template_name }) : null,
                ]
                  .filter(Boolean)
                  .join(" · ")}
              </div>
            </div>
            <button
              type="button"
              className={"rounded p-0.5 " + (j.starred ? "text-amber-500" : "text-[var(--color-muted)]")}
              onClick={() => star(j)}
              aria-pressed={j.starred}
              title={t(j.starred ? "music.library.unstar" : "music.library.star")}
              aria-label={t(j.starred ? "music.library.unstar" : "music.library.star")}
              data-testid="music-library-star"
            >
              <Star size={13} fill={j.starred ? "currentColor" : "none"} />
            </button>
            <ConfirmButton
              onConfirm={() => remove(j)}
              title={t("music.library.delete")}
              className="rounded p-0.5 text-[var(--color-muted)]"
              armedLabel={t("common.really_delete")}
            >
              <Trash2 size={13} />
            </ConfirmButton>
          </div>
          <div className="flex flex-col gap-2">
            {j.variants.map((v) => {
              const badge = j.mode !== "text" ? similarityBadge(v.similarity) : null;
              return (
                <div key={v.variant} className="flex flex-col gap-1 rounded-md border border-[var(--color-border)] p-1.5" data-testid="music-library-variant">
                  <div className="flex items-center justify-between text-[11px]">
                    <span className="font-semibold">{t("music.job.variant", { n: v.variant + 1 })}</span>
                    <span className="text-[var(--color-muted)]">{t("music.job.seed", { seed: v.seed })}</span>
                  </div>
                  {v.path ? (
                    <audio controls preload="none" className="h-7 w-full" src={convertFileSrc(v.path)} data-testid="music-library-audio" />
                  ) : (
                    <div className="text-[10px] text-amber-600">{t("music.library.missing")}</div>
                  )}
                  {badge && <div className="text-[10px] text-[var(--color-muted)]">{badge.text}</div>}
                  {v.path && <MusicExport jobId={v.job_id} variant={v.variant} mode={v.mode} similarity={v.similarity} />}
                </div>
              );
            })}
          </div>
          <button
            type="button"
            className="flex items-center gap-1 self-start rounded-md border border-[var(--color-border)] px-3 py-1 text-[11px]"
            onClick={() => again(j)}
            data-testid="music-library-again"
          >
            <RotateCcw size={11} />
            {t("music.library.again")}
          </button>
        </div>
      ))}
      {note && <div className="text-[var(--color-muted)]" data-testid="music-library-note">{note}</div>}
      {error && <div className="text-red-500" data-testid="music-library-error">{error}</div>}
    </div>
  );
}
