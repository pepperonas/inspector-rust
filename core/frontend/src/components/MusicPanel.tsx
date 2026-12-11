import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { convertFileSrc } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import { AlertTriangle, Circle, FileAudio, Loader2, Music } from "lucide-react";
import { getFinderSelection, setSuppressHide } from "../lib/ipc";
import { t, useT, type MessageKey } from "../lib/i18n";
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
  DEFAULT_DURATION_S,
  MAX_CAPTION_CHARS,
  MAX_BPM,
  MAX_DURATION_S,
  MAX_VARIANTS,
  MIN_BPM,
  MIN_DURATION_S,
  MIN_VARIANTS,
  MUSIC_DONE_EVENT,
  MUSIC_KEYS,
  MUSIC_PROGRESS_EVENT,
  applyJobEvent,
  exportBlock,
  formFromTemplate,
  isAudioPath,
  musicAnalyze,
  sectionSpans,
  similarityBadge,
  estimateSeconds,
  formatDuration,
  generateBlock,
  keyLabel,
  musicCancel,
  musicGenerate,
  musicJobs,
  parseMusicArg,
  sameSeedsRequest,
  shownJob,
  variantRtf,
  waveformPath,
  type GenerateRequest,
  type JobsView,
  type MusicArg,
  type MusicJob,
  type MusicKey,
  type MusicMode,
  type TemplateView,
  type VariantRow,
} from "../lib/music";

/** Enter's run counter, handled once per value even across a remount. */
let lastHandledRun = 0;

/** Test hook: forget handled signals between tests. */
export function resetMusicRunForTests() {
  lastHandledRun = 0;
}

/**
 * `music` — sets the engine up (Enter or the button) and, once ready, shows
 * the form for text mode. Typing only fills the form; generation starts on
 * Enter or the button, once per signal.
 */
export function MusicPanel({ arg, runSignal }: { arg: string; runSignal: number }) {
  useT();
  const [status, setStatus] = useState<MusicStatus | null>(null);
  const [progress, setProgress] = useState<SetupProgress | null>(null);
  const [error, setError] = useState("");
  const [note, setNote] = useState("");
  const [cancelling, setCancelling] = useState(false);
  const [formMode, setFormMode] = useState<MusicMode>("text");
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
    if (musicView(status) === "ready") return; // the form takes this signal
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

      {view === "ready" && status && (
        <MusicForm arg={arg} status={status} runSignal={runSignal} onError={setError} onMode={setFormMode} />
      )}

      {error && <div className="text-red-500" data-testid="music-error">{error}</div>}
      {note && <div className="text-[var(--color-muted)]">{note}</div>}

      {view !== "unsupported" && (
        <div className="mt-auto flex flex-col gap-1 text-[11px] text-[var(--color-muted)]" data-testid="music-notices">
          <div>{t("music.memory_note")}</div>
          {view === "ready" && formMode === "text" && (
            <div data-testid="music-text-risk">{t("music.notice.text_risk")}</div>
          )}
          <div data-testid="music-copyright">{t("music.notice.copyright")}</div>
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

/** Form state derived from the argument (re-derived when it changes). */
interface FormState {
  style: string;
  bpm: string;
  key: MusicKey | "";
  duration: string;
  variants: number;
  seedMode: "random" | "fixed";
  seed: string;
}

function formFrom(a: MusicArg): FormState {
  return {
    style: a.style,
    bpm: a.bpm != null ? String(a.bpm) : "",
    key: a.key ?? "",
    duration: String(a.durationS ?? DEFAULT_DURATION_S),
    variants: a.variants ?? MIN_VARIANTS,
    seedMode: "random",
    seed: "",
  };
}

/** The request for the current form (`null` when a number is unusable). */
export function requestOf(f: FormState): GenerateRequest | null {
  const dur = Number(f.duration);
  if (!Number.isFinite(dur) || dur < MIN_DURATION_S || dur > MAX_DURATION_S) return null;
  const bpm = f.bpm.trim() ? Number(f.bpm) : null;
  if (bpm != null && (!Number.isInteger(bpm) || bpm < MIN_BPM || bpm > MAX_BPM)) return null;
  let seeds: number[] | null = null;
  if (f.seedMode === "fixed") {
    const s0 = Number(f.seed);
    if (!Number.isInteger(s0) || s0 < 0 || s0 > 2_000_000_000) return null;
    seeds = Array.from({ length: f.variants }, (_, i) => s0 + i);
  }
  return {
    caption: f.style.trim(),
    bpm,
    key: f.key || null,
    time_signature: 4,
    duration_s: dur,
    variants: f.variants,
    seeds,
  };
}

const field = "rounded-md border border-[var(--color-border)] bg-transparent px-2 py-1 text-[12px]";

function MusicForm({
  arg,
  status,
  runSignal,
  onError,
  onMode,
}: {
  arg: string;
  status: MusicStatus;
  runSignal: number;
  onError: (e: string) => void;
  onMode: (m: MusicMode) => void;
}) {
  const parsed = useMemo(() => parseMusicArg(arg), [arg]);
  const [form, setForm] = useState<FormState>(() => formFrom(parsed));
  const [mode, setMode] = useState<MusicMode>(parsed.mode);
  const [path, setPath] = useState<string>(parsed.path ?? "");
  const [template, setTemplate] = useState<TemplateView | null>(null);
  const [analyzing, setAnalyzing] = useState(false);
  const [dragOver, setDragOver] = useState(false);
  const [jobs, setJobs] = useState<JobsView | null>(null);
  const [cancelling, setCancelling] = useState<string | null>(null);
  const formRef = useRef(form);
  const statusRef = useRef(status);
  const fileRef = useRef({ mode, path, template, analyzing });
  // Effects run in order: the refs are current before the Enter effect below.
  useEffect(() => {
    formRef.current = form;
    statusRef.current = status;
    fileRef.current = { mode, path, template, analyzing };
  });
  useEffect(() => onMode(mode), [mode, onMode]);

  // The argument drives the form; editing a field keeps it until the argument changes.
  const [lastArg, setLastArg] = useState(arg);
  if (arg !== lastArg) {
    setLastArg(arg);
    setForm(formFrom(parsed));
    setMode(parsed.mode);
    if (parsed.path && parsed.path !== path) {
      setPath(parsed.path);
      setTemplate(null);
    }
  }

  const choosePath = useCallback((p: string) => {
    setPath(p);
    setTemplate(null);
    setMode((m) => (m === "text" ? "like" : m));
  }, []);

  const analyze = useCallback(() => {
    const { path: p, mode: m, analyzing: busy } = fileRef.current;
    if (busy || !p.trim()) {
      if (!p.trim()) onError(t("music.file.none"));
      return;
    }
    setAnalyzing(true);
    onError("");
    musicAnalyze(p, formRef.current.style)
      .then((tv) => {
        setTemplate(tv);
        const f = formFromTemplate(tv, m);
        setForm((old) => ({ ...old, ...f }));
      })
      .catch((e) => onError(musicErrorText(String(e))))
      .finally(() => setAnalyzing(false));
  }, [onError]);

  // A dropped audio file becomes the template (the popup stays pinned while
  // dragging from Finder, like the Snippets tab).
  useEffect(() => {
    let cancelled = false;
    let unlisten: (() => void) | undefined;
    void getCurrentWebviewWindow()
      .onDragDropEvent((event) => {
        const p = event.payload;
        if (p.type === "enter" || p.type === "over") {
          void setSuppressHide(true).catch(() => {});
          setDragOver(true);
        } else if (p.type === "leave") {
          setDragOver(false);
          void setSuppressHide(false).catch(() => {});
        } else if (p.type === "drop") {
          setDragOver(false);
          void setSuppressHide(false).catch(() => {});
          const file = p.paths.find(isAudioPath);
          if (file) choosePath(file);
          else onError(t("music.file.no_audio"));
        }
      })
      .then((un) => {
        if (cancelled) un();
        else unlisten = un;
      })
      .catch(() => {});
    return () => {
      cancelled = true;
      unlisten?.();
      void setSuppressHide(false).catch(() => {});
    };
  }, [choosePath, onError]);

  const fromFinder = () => {
    getFinderSelection()
      .then((items) => {
        const file = items.map((i) => i.path).find(isAudioPath);
        if (file) choosePath(file);
        else onError(t("music.file.no_audio"));
      })
      .catch((e) => onError(String(e)));
  };

  useEffect(() => {
    musicJobs().then(setJobs).catch(() => undefined);
    const un1 = listen<MusicJob>(MUSIC_PROGRESS_EVENT, (e) => setJobs((v) => applyJobEvent(v, e.payload, false)));
    const un2 = listen<MusicJob>(MUSIC_DONE_EVENT, (e) => {
      setJobs((v) => applyJobEvent(v, e.payload, true));
      setCancelling((c) => (c === e.payload.id ? null : c));
    });
    return () => {
      void un1.then((f) => f());
      void un2.then((f) => f());
    };
  }, []);

  const submit = useCallback(
    (req: GenerateRequest | null) => {
      if (!req) {
        onError(t("music.form.bad_numbers"));
        return;
      }
      const block = generateBlock(statusRef.current, req.caption);
      if (block) {
        onError(t(block as MessageKey));
        return;
      }
      onError("");
      musicGenerate(req)
        .then(() => musicJobs().then(setJobs))
        .catch((e) => onError(musicErrorText(String(e))));
    },
    [onError],
  );

  const generate = useCallback(() => {
    const { mode: m, template: tv } = fileRef.current;
    const req = requestOf(formRef.current);
    if (m === "text") return submit(req);
    if (!tv) return analyze();
    submit(req ? { ...req, mode: m, template: tv.token } : null);
  }, [submit, analyze]);

  useEffect(() => {
    if (runSignal <= lastHandledRun) return;
    lastHandledRun = runSignal;
    generate();
  }, [runSignal, generate]);

  const set = <K extends keyof FormState>(k: K, v: FormState[K]) => setForm((f) => ({ ...f, [k]: v }));
  const onKey = (e: React.KeyboardEvent) => {
    if (e.key === "Enter" && !e.nativeEvent.isComposing) {
      e.preventDefault();
      generate();
    }
  };
  const req = requestOf(form);
  const block = generateBlock(status, form.style);
  const fileMode = mode !== "text";
  const needsAnalysis = fileMode && !template;
  const dur = Number(form.duration);
  const estimate = Number.isFinite(dur) ? estimateSeconds(form.variants, dur, status) : null;
  const shown = shownJob(jobs);
  const cancel = (id: string) => {
    setCancelling(id);
    void musicCancel(id).catch((e) => {
      setCancelling(null);
      onError(musicErrorText(String(e)));
    });
  };

  return (
    <div className="flex flex-col gap-3" data-testid="music-ready">
      <div className="flex flex-wrap gap-1.5" role="radiogroup" data-testid="music-modes">
        {(["text", "like", "meta"] as const).map((m) => (
          <button
            key={m}
            type="button"
            role="radio"
            aria-checked={mode === m}
            className={
              "rounded-full border px-2 py-0.5 text-[11px] " +
              (mode === m
                ? "border-[var(--color-accent)] text-[var(--color-accent)]"
                : "border-[var(--color-border)] text-[var(--color-muted)]")
            }
            onClick={() => setMode(m)}
            data-testid={`music-mode-${m}`}
          >
            {t(`music.mode.${m}` as MessageKey)}
          </button>
        ))}
      </div>

      {fileMode && (
        <div
          className={
            "flex flex-col gap-2 rounded-lg border p-3 " +
            (dragOver ? "border-[var(--color-accent)]" : "border-[var(--color-border)]")
          }
          data-testid="music-file"
        >
          <div className="flex items-center gap-2">
            <FileAudio size={14} className="shrink-0 text-[var(--color-accent)]" />
            <span className="min-w-0 flex-1 truncate" title={path} data-testid="music-file-path">
              {path ? path.split("/").pop() : t("music.file.drop")}
            </span>
            <button type="button" className="rounded-md border border-[var(--color-border)] px-2 py-0.5 text-[11px]" onClick={fromFinder} data-testid="music-file-finder">
              {t("music.file.pick")}
            </button>
            <button
              type="button"
              className="rounded-md border border-[var(--color-border)] px-2 py-0.5 text-[11px] disabled:opacity-50"
              disabled={!path || analyzing}
              onClick={analyze}
              data-testid="music-file-analyze"
            >
              {t("music.file.analyze")}
            </button>
          </div>
          {!path && <div className="text-[11px] text-[var(--color-muted)]">{t("music.file.none")}</div>}
          {analyzing && (
            <div className="flex items-center gap-1.5 text-[11px]" data-testid="music-analyzing">
              <Loader2 size={12} className="animate-spin text-[var(--color-accent)]" />
              {t("music.file.analyzing")}
            </div>
          )}
          <div className="text-[11px] text-[var(--color-muted)]">{t("music.file.local")}</div>
          {template && <TemplateCard tv={template} mode={mode} />}
        </div>
      )}

      <div className="grid grid-cols-[auto_1fr] items-center gap-x-3 gap-y-2">
        <label className="text-[var(--color-muted)]" htmlFor="music-style">
          {fileMode && template ? t("music.analysis.prompt") : t("music.form.style")}
        </label>
        <input
          id="music-style"
          className={field}
          value={form.style}
          maxLength={MAX_CAPTION_CHARS}
          placeholder={t("music.form.style_placeholder")}
          onChange={(e) => set("style", e.target.value)}
          onKeyDown={onKey}
          data-testid="music-style"
        />
        <label className="text-[var(--color-muted)]" htmlFor="music-bpm">
          {t("music.form.bpm")}
        </label>
        <div className="flex items-center gap-2">
          <input
            id="music-bpm"
            className={field + " w-20"}
            inputMode="numeric"
            value={form.bpm}
            placeholder={t("music.form.auto")}
            onChange={(e) => set("bpm", e.target.value.replace(/[^0-9]/g, ""))}
            onKeyDown={onKey}
            data-testid="music-bpm"
          />
          <select
            className={field}
            value={form.key}
            onChange={(e) => set("key", e.target.value as MusicKey | "")}
            aria-label={t("music.form.key")}
            data-testid="music-key"
          >
            <option value="">{t("music.form.key_auto")}</option>
            {MUSIC_KEYS.map((k) => (
              <option key={k} value={k}>
                {keyLabel(k)}
              </option>
            ))}
          </select>
        </div>
        <label className="text-[var(--color-muted)]" htmlFor="music-length">
          {t("music.form.length")}
        </label>
        <div className="flex items-center gap-2">
          <input
            id="music-length"
            className={field + " w-20"}
            inputMode="numeric"
            value={form.duration}
            onChange={(e) => set("duration", e.target.value.replace(/[^0-9]/g, ""))}
            onKeyDown={onKey}
            data-testid="music-length"
          />
          <span className="text-[11px] text-[var(--color-muted)]">
            {t("music.form.length_range", { min: MIN_DURATION_S, max: MAX_DURATION_S })}
          </span>
        </div>
        <span className="text-[var(--color-muted)]">{t("music.form.variants")}</span>
        <div className="flex gap-1" role="radiogroup" aria-label={t("music.form.variants")}>
          {Array.from({ length: MAX_VARIANTS - MIN_VARIANTS + 1 }, (_, i) => MIN_VARIANTS + i).map((n) => (
            <button
              key={n}
              type="button"
              role="radio"
              aria-checked={form.variants === n}
              className={
                "rounded-md border px-2 py-0.5 " +
                (form.variants === n ? "border-[var(--color-accent)] text-[var(--color-accent)]" : "border-[var(--color-border)]")
              }
              onClick={() => set("variants", n)}
            >
              {n}
            </button>
          ))}
        </div>
        <span className="text-[var(--color-muted)]">{t("music.form.seed")}</span>
        <div className="flex items-center gap-2">
          <select
            className={field}
            value={form.seedMode}
            onChange={(e) => set("seedMode", e.target.value as FormState["seedMode"])}
            aria-label={t("music.form.seed")}
          >
            <option value="random">{t("music.form.seed_random")}</option>
            <option value="fixed">{t("music.form.seed_fixed")}</option>
          </select>
          {form.seedMode === "fixed" && (
            <input
              className={field + " w-28"}
              inputMode="numeric"
              value={form.seed}
              onChange={(e) => set("seed", e.target.value.replace(/[^0-9]/g, ""))}
              onKeyDown={onKey}
              aria-label={t("music.form.seed")}
            />
          )}
        </div>
      </div>

      {parsed.clamped.length > 0 && (
        <div className="text-[11px] text-amber-600" data-testid="music-clamped">
          {t("music.form.clamped")}
        </div>
      )}
      {status.pressure === 2 && <div className="text-[11px] text-amber-600">{t("music.form.pressure_warn")}</div>}

      <div className="flex flex-wrap items-center gap-2">
        <button
          type="button"
          className="rounded-md bg-[var(--color-accent)] px-3 py-1 text-[var(--color-accent-fg)] disabled:opacity-50"
          disabled={needsAnalysis ? !path || analyzing : !!block || !req}
          onClick={generate}
          data-testid="music-generate"
        >
          {needsAnalysis ? t("music.file.analyze") : t("music.form.generate")}
        </button>
        {estimate != null && (
          <span className="text-[11px] text-[var(--color-muted)]" data-testid="music-estimate">
            {t("music.form.estimate", { time: formatDuration(estimate) })}
          </span>
        )}
        <span className="text-[11px] text-[var(--color-muted)]">
          {needsAnalysis ? t("music.file.enter_hint") : block ? t(block as MessageKey) : t("music.form.enter_hint")}
        </span>
      </div>

      {jobs && jobs.waiting.length > 0 && (
        <div className="flex flex-col gap-1" data-testid="music-waiting">
          <div className="text-[11px] text-[var(--color-muted)]">{t("music.job.waiting", { n: jobs.waiting.length })}</div>
          {jobs.waiting.map((w) => (
            <div key={w.id} className="flex items-center gap-2 text-[11px]">
              <span className="min-w-0 flex-1 truncate">{w.job.caption}</span>
              <button type="button" className="underline" onClick={() => cancel(w.id)}>
                {t("music.job.cancel")}
              </button>
            </div>
          ))}
        </div>
      )}

      {shown && (
        <JobCard
          job={shown}
          cancelling={cancelling === shown.id}
          onCancel={() => cancel(shown.id)}
          onAgain={() => {
            const again = sameSeedsRequest(shown);
            submit(again.mode && again.mode !== "text" ? { ...again, template: template?.token ?? null } : again);
          }}
        />
      )}
    </div>
  );
}

function JobCard({
  job,
  cancelling,
  onCancel,
  onAgain,
}: {
  job: MusicJob;
  cancelling: boolean;
  onCancel: () => void;
  onAgain: () => void;
}) {
  const active = job.state === "running" || job.state === "queued";
  const n = job.variants.length;
  return (
    <div className="flex flex-col gap-2 rounded-lg border border-[var(--color-border)] p-3" data-testid="music-job">
      <div className="flex items-center gap-2">
        {active && <Loader2 size={12} className="animate-spin text-[var(--color-accent)]" />}
        <span className="min-w-0 flex-1 truncate font-semibold" title={job.job.caption}>
          {job.job.caption}
        </span>
        <span className="text-[11px] text-[var(--color-muted)]" data-testid="music-job-state">
          {active && job.phase ? t(`music.job.phase.${job.phase}` as MessageKey) : t(`music.job.state.${job.state}` as MessageKey)}
        </span>
      </div>
      {active && (
        <>
          <div className="h-1.5 overflow-hidden rounded-full bg-[var(--color-border)]">
            <div
              className="h-full origin-left bg-[var(--color-accent)] transition-transform duration-(--duration-fast) ease-sharp"
              style={{ transform: `scaleX(${Math.max(0, Math.min(1, job.progress))})` }}
              data-testid="music-job-progress"
            />
          </div>
          <div className="text-[11px] text-[var(--color-muted)]">{t("music.job.running_note")}</div>
          <button
            type="button"
            className="self-start rounded-md border border-[var(--color-border)] px-3 py-1 disabled:opacity-50"
            onClick={onCancel}
            disabled={cancelling}
            data-testid="music-cancel"
          >
            {cancelling ? t("music.job.cancelling") : t("music.job.cancel")}
          </button>
        </>
      )}
      {job.checking && (
        <div className="flex items-center gap-1.5 text-[11px]" data-testid="music-checking">
          <Loader2 size={12} className="animate-spin text-[var(--color-accent)]" />
          {t("music.sim.checking")}
        </div>
      )}
      {job.mode !== "text" && !job.checking && job.variants.some((v) => v.similarity && !v.similarity.calibrated) && (
        <div className="text-[11px] text-amber-600" data-testid="music-uncalibrated">
          {t("music.sim.uncalibrated")}
        </div>
      )}
      {job.state === "failed" && job.message && (
        <div className="flex items-start gap-1.5 text-red-500" data-testid="music-job-error">
          <AlertTriangle size={13} className="mt-0.5 shrink-0" />
          <span>{job.message}</span>
        </div>
      )}
      <div
        className="grid gap-2"
        style={{ gridTemplateColumns: `repeat(${n}, minmax(0, 1fr))` }}
        data-testid="music-variants"
      >
        {job.variants.map((v) => (
          <VariantCell key={v.index} v={v} mode={job.mode} />
        ))}
      </div>
      {!active && job.variants.some((v) => v.state === "done") && (
        <button
          type="button"
          className="self-start rounded-md border border-[var(--color-border)] px-3 py-1"
          onClick={onAgain}
          data-testid="music-again"
        >
          {t("music.job.same_seeds")}
        </button>
      )}
    </div>
  );
}

function VariantCell({ v, mode }: { v: VariantRow; mode: string }) {
  const rtf = variantRtf(v);
  const done = v.state === "done";
  const badge = mode !== "text" && done ? similarityBadge(v.similarity) : null;
  const block = exportBlock(mode, v.similarity);
  return (
    <div className="flex min-w-0 flex-col gap-1 rounded-md border border-[var(--color-border)] p-1.5" data-testid="music-variant">
      <div className="flex items-center justify-between text-[11px]">
        <span className="font-semibold">{t("music.job.variant", { n: v.index + 1 })}</span>
        <span className="text-[var(--color-muted)]">{t(`music.variant.${v.state}` as MessageKey)}</span>
      </div>
      <svg viewBox="0 0 200 40" preserveAspectRatio="none" className="h-10 w-full" aria-hidden="true">
        {v.peaks.length > 0 ? (
          <path d={waveformPath(v.peaks, 200, 40)} stroke="var(--color-accent)" strokeWidth="0.6" fill="none" />
        ) : (
          <line x1="0" y1="20" x2="200" y2="20" stroke="var(--color-border)" />
        )}
      </svg>
      {done && v.path && (
        <audio controls preload="none" className="h-7 w-full" src={convertFileSrc(v.path)} data-testid="music-audio" />
      )}
      {badge && (
        <div
          className={
            "self-start rounded-full px-1.5 py-0.5 text-[10px] " +
            (badge.kind === "too_close"
              ? "bg-red-500/15 text-red-600"
              : badge.kind === "clear"
                ? "bg-emerald-500/15 text-emerald-700"
                : "bg-amber-500/15 text-amber-700")
          }
          title={
            v.similarity
              ? t("music.sim.tooltip", { melody: v.similarity.melody.toFixed(2), harmony: v.similarity.harmony.toFixed(2) })
              : undefined
          }
          data-testid="music-sim"
          data-kind={badge.kind}
        >
          {badge.text}
        </div>
      )}
      {done && (
        <button
          type="button"
          className="self-start rounded-md border border-[var(--color-border)] px-2 py-0.5 text-[11px] disabled:opacity-50"
          disabled
          title={block ? t(block) : t("music.export.later")}
          data-testid="music-export"
        >
          {t("music.export.button")}
        </button>
      )}
      {done && block && (
        <div className="text-[10px] text-[var(--color-muted)]" data-testid="music-export-reason">
          {t(block)}
        </div>
      )}
      <div className="truncate text-[10px] text-[var(--color-muted)]">
        {t("music.job.seed", { seed: v.seed })}
        {rtf != null && ` · ${t("music.job.stats", { gen: formatDuration(v.gen_ms / 1000), rtf: rtf.toFixed(2) })}`}
      </div>
    </div>
  );
}

const SECTION_TONE: Record<string, string> = {
  intro: "bg-sky-500/40",
  build: "bg-amber-500/50",
  drop: "bg-red-500/50",
  main: "bg-[var(--color-accent)]/40",
  breakdown: "bg-violet-500/40",
  outro: "bg-sky-500/30",
};

/** What the analysis measured, and the template's sections as a timeline. */
function TemplateCard({ tv, mode }: { tv: TemplateView; mode: MusicMode }) {
  const spans = sectionSpans(tv.sections, tv.duration_s);
  return (
    <div className="flex flex-col gap-2" data-testid="music-analysis">
      <dl className="grid grid-cols-[auto_1fr_auto_1fr] gap-x-3 gap-y-0.5 text-[11px]">
        <dt className="text-[var(--color-muted)]">{t("music.analysis.tempo")}</dt>
        <dd data-testid="music-analysis-bpm">{Math.round(tv.bpm)} BPM</dd>
        <dt className="text-[var(--color-muted)]">{t("music.analysis.key")}</dt>
        <dd>{tv.key ? keyLabel(tv.key) : "—"}</dd>
        <dt className="text-[var(--color-muted)]">{t("music.analysis.loudness")}</dt>
        <dd>{tv.lufs.toFixed(1)} LUFS</dd>
        <dt className="text-[var(--color-muted)]">{t("music.analysis.energy")}</dt>
        <dd>{tv.energy.toFixed(1)} dBFS</dd>
        <dt className="text-[var(--color-muted)]">{t("music.analysis.brightness")}</dt>
        <dd>{Math.round(tv.brightness_hz)} Hz</dd>
        <dt className="text-[var(--color-muted)]">{t("music.analysis.length")}</dt>
        <dd>{formatDuration(tv.duration_s)}</dd>
      </dl>
      {mode === "like" && spans.length > 0 && (
        <div className="flex flex-col gap-1">
          <div className="text-[11px] text-[var(--color-muted)]">{t("music.analysis.sections")}</div>
          <div className="flex h-5 overflow-hidden rounded" data-testid="music-sections">
            {spans.map((sp, i) => (
              <div
                key={i}
                className={"flex min-w-0 items-center justify-center truncate text-[9px] " + (SECTION_TONE[sp.label] ?? "")}
                style={{ width: `${sp.pct}%` }}
                title={`${t(`music.section.${sp.label}` as MessageKey)} · ${sp.bars}`}
              >
                {t(`music.section.${sp.label}` as MessageKey)}
              </div>
            ))}
          </div>
        </div>
      )}
      {mode === "meta" && <div className="text-[11px] text-[var(--color-muted)]">{t("music.analysis.meta_note")}</div>}
      {!tv.checkable && <div className="text-[11px] text-amber-600">{t("music.analysis.short")}</div>}
    </div>
  );
}
