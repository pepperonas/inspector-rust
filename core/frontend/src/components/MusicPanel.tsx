import { useCallback, useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { AlertTriangle, CheckCircle2, Circle, Loader2, Music } from "lucide-react";
import { t, useT } from "../lib/i18n";
import {
  MUSIC_SETUP_EVENT,
  MUSIC_STEPS,
  bytes,
  canStartSetup,
  diskShort,
  musicErrorText,
  musicSetupCancel,
  musicSetupStart,
  musicStatus,
  musicView,
  stepFraction,
  stepLabel,
  type MusicStatus,
  type MusicStepId,
  type SetupProgress,
} from "../lib/music";

/** Enter's run counter, handled once per value even across a remount. */
let lastHandledRun = 0;

/** Test hook: forget handled signals between tests. */
export function resetMusicRunForTests() {
  lastHandledRun = 0;
}

/**
 * `music` — stage 1: shows whether the engine is set up and sets it up on
 * Enter or the button. Typing never starts anything (only `music_status`).
 */
export function MusicPanel({ arg, runSignal }: { arg: string; runSignal: number }) {
  useT();
  void arg; // the style grammar arrives with generation (stage 2)
  const [status, setStatus] = useState<MusicStatus | null>(null);
  const [progress, setProgress] = useState<SetupProgress | null>(null);
  const [error, setError] = useState("");
  const [note, setNote] = useState("");
  const [cancelling, setCancelling] = useState(false);
  const statusRef = useRef<MusicStatus | null>(null);

  const refresh = useCallback(() => {
    musicStatus()
      .then((s) => {
        statusRef.current = s;
        setStatus(s);
        if (s.setup?.state === "running") setProgress(s.setup.progress);
      })
      .catch((e) => setError(musicErrorText(String(e))));
  }, []);

  useEffect(() => {
    refresh();
    const un = listen<SetupProgress>(MUSIC_SETUP_EVENT, (e) => {
      const p = e.payload;
      if (p.state === "running") {
        setProgress(p);
        return;
      }
      setProgress(null);
      setCancelling(false);
      if (p.state === "failed") setError(p.error ?? t("music.err.unknown"));
      if (p.state === "cancelled") setNote(t("music.setup.cancelled"));
      refresh();
    });
    return () => {
      void un.then((f) => f());
    };
  }, [refresh]);

  const start = useCallback(() => {
    if (!canStartSetup(statusRef.current)) return;
    setError("");
    setNote("");
    musicSetupStart()
      .then(refresh)
      .catch((e) => setError(musicErrorText(String(e))));
  }, [refresh]);

  const cancel = () => {
    setCancelling(true);
    void musicSetupCancel().catch(() => setCancelling(false));
  };

  // Enter: start the setup once per signal. A signal that arrives before the
  // status loaded waits for it (the effect runs again when `status` lands).
  useEffect(() => {
    if (runSignal <= lastHandledRun || !status) return;
    lastHandledRun = runSignal;
    start();
  }, [runSignal, status, start]);

  const view = progress ? "running" : musicView(status);
  const setup = status?.setup;
  const plan = setup && (setup.state === "missing" || setup.state === "failed") ? setup.plan : [];
  const planIds = new Set<MusicStepId>(plan.map((s) => s.step));

  return (
    <div className="flex h-full flex-col gap-3 overflow-y-auto p-4 text-[12px]" data-testid="music-panel">
      <div className="flex items-center gap-2 text-[13px] font-semibold">
        <Music size={15} className="text-[var(--color-accent)]" />
        {t("music.title")}
      </div>

      {view === "loading" && !error && <Loader2 size={14} className="animate-spin text-[var(--color-muted)]" />}

      {view === "unsupported" && (
        <div className="rounded-lg border border-[var(--color-border)] p-3" data-testid="music-unsupported">
          {t("music.unsupported")}
        </div>
      )}

      {view === "setup" && status && setup && (setup.state === "missing" || setup.state === "failed") && (
        <div className="flex flex-col gap-2 rounded-lg border border-[var(--color-border)] p-3" data-testid="music-setup">
          <div className="font-semibold">{t("music.setup.title")}</div>
          <div className="text-[var(--color-muted)]">{t("music.setup.intro")}</div>
          <dl className="grid grid-cols-[auto_1fr] gap-x-3 gap-y-1">
            <dt className="text-[var(--color-muted)]">{t("music.setup.download")}</dt>
            <dd data-testid="music-download">{bytes(setup.download_bytes)}</dd>
            <dt className="text-[var(--color-muted)]">{t("music.setup.disk")}</dt>
            <dd>{bytes(setup.need_bytes)}</dd>
            <dt className="text-[var(--color-muted)]">{t("music.setup.free")}</dt>
            <dd>{status.free_bytes != null ? bytes(status.free_bytes) : "—"}</dd>
          </dl>
          {planIds.has("weights") && <div className="text-[11px] text-[var(--color-muted)]">{t("music.setup.reuse")}</div>}
          <StepList ids={MUSIC_STEPS.filter((s) => planIds.has(s))} />
          {diskShort(status) && status.free_bytes != null && (
            <div className="text-red-500" data-testid="music-disk-low">
              {t("music.setup.disk_low", {
                need: bytes(setup.need_bytes),
                reserve: bytes(status.reserve_bytes),
                free: bytes(status.free_bytes),
              })}
            </div>
          )}
          {setup.state === "failed" && (
            <div className="flex items-start gap-1.5 text-red-500" data-testid="music-failed">
              <AlertTriangle size={13} className="mt-0.5 shrink-0" />
              <span>
                {t("music.setup.failed")}: {setup.message}
              </span>
            </div>
          )}
          <div className="flex items-center gap-2">
            <button
              type="button"
              className="rounded-md bg-[var(--color-accent)] px-3 py-1 text-[var(--color-accent-fg)] disabled:opacity-50"
              disabled={!canStartSetup(status)}
              onClick={start}
              data-testid="music-setup-start"
            >
              {setup.state === "failed" ? t("music.setup.retry") : t("music.setup.start")}
            </button>
            <span className="text-[11px] text-[var(--color-muted)]">{t("music.setup.enter_hint")}</span>
          </div>
        </div>
      )}

      {view === "running" && progress && (
        <div className="flex flex-col gap-2 rounded-lg border border-[var(--color-border)] p-3" data-testid="music-running">
          <div className="font-semibold">{t("music.setup.title")}</div>
          <div className="flex items-center gap-1.5" data-testid="music-step">
            <Loader2 size={12} className="animate-spin text-[var(--color-accent)]" />
            {t("music.setup.step_of", { n: progress.index + 1, total: progress.steps, step: stepLabel(progress.step) })}
          </div>
          <div className="h-1.5 overflow-hidden rounded-full bg-[var(--color-border)]">
            <div
              className="h-full origin-left bg-[var(--color-accent)]"
              style={{ transform: `scaleX(${stepFraction(progress)})` }}
            />
          </div>
          {progress.total > 0 && (
            <div className="text-[11px] text-[var(--color-muted)]">
              {bytes(progress.done)} / {bytes(progress.total)}
            </div>
          )}
          <button
            type="button"
            className="self-start rounded-md border border-[var(--color-border)] px-3 py-1 disabled:opacity-50"
            onClick={cancel}
            disabled={cancelling}
            data-testid="music-setup-cancel"
          >
            {cancelling ? t("music.setup.cancelling") : t("music.setup.cancel")}
          </button>
        </div>
      )}

      {view === "ready" && (
        <div className="flex items-start gap-2 rounded-lg border border-[var(--color-border)] p-3" data-testid="music-ready">
          <CheckCircle2 size={15} className="mt-0.5 shrink-0 text-emerald-500" />
          <div>
            <div className="font-semibold">{t("music.ready.title")}</div>
            <div className="text-[var(--color-muted)]">{t("music.ready.body")}</div>
          </div>
        </div>
      )}

      {error && <div className="text-red-500" data-testid="music-error">{error}</div>}
      {note && <div className="text-[var(--color-muted)]">{note}</div>}

      {view !== "unsupported" && (
        <div className="mt-auto flex flex-col gap-1 text-[11px] text-[var(--color-muted)]">
          <div>{t("music.memory_note")}</div>
          <div>{t("music.notice.copyright")}</div>
        </div>
      )}
    </div>
  );
}

/** The steps the plan will run, in order. */
function StepList({ ids }: { ids: readonly MusicStepId[] }) {
  return (
    <ol className="flex flex-col gap-1" data-testid="music-steps">
      {ids.map((s) => (
        <li key={s} className="flex items-center gap-1.5">
          <Circle size={12} className="text-[var(--color-muted)]" />
          <span>{stepLabel(s)}</span>
        </li>
      ))}
    </ol>
  );
}
