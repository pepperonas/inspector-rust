import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { convertFileSrc } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { AlertTriangle, Circle, Loader2, Music } from "lucide-react";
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
        <MusicForm arg={arg} status={status} runSignal={runSignal} onError={setError} />
      )}

      {error && <div className="text-red-500" data-testid="music-error">{error}</div>}
      {note && <div className="text-[var(--color-muted)]">{note}</div>}

      {view !== "unsupported" && (
        <div className="mt-auto flex flex-col gap-1 text-[11px] text-[var(--color-muted)]" data-testid="music-notices">
          <div>{t("music.memory_note")}</div>
          {view === "ready" && <div data-testid="music-text-risk">{t("music.notice.text_risk")}</div>}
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
}: {
  arg: string;
  status: MusicStatus;
  runSignal: number;
  onError: (e: string) => void;
}) {
  const parsed = useMemo(() => parseMusicArg(arg), [arg]);
  const [form, setForm] = useState<FormState>(() => formFrom(parsed));
  const [jobs, setJobs] = useState<JobsView | null>(null);
  const [cancelling, setCancelling] = useState<string | null>(null);
  const formRef = useRef(form);
  const statusRef = useRef(status);
  // Effects run in order: the refs are current before the Enter effect below.
  useEffect(() => {
    formRef.current = form;
    statusRef.current = status;
  });

  // The argument drives the form; editing a field keeps it until the argument changes.
  const [lastArg, setLastArg] = useState(arg);
  if (arg !== lastArg) {
    setLastArg(arg);
    setForm(formFrom(parsed));
  }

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

  const generate = useCallback(() => submit(requestOf(formRef.current)), [submit]);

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
      <div className="flex flex-wrap gap-1.5" data-testid="music-modes">
        {(["text", "like", "meta"] as const).map((m) => (
          <span
            key={m}
            className={
              "rounded-full border px-2 py-0.5 text-[11px] " +
              (m === "text"
                ? "border-[var(--color-accent)] text-[var(--color-accent)]"
                : "border-[var(--color-border)] text-[var(--color-muted)] opacity-60")
            }
            aria-disabled={m !== "text"}
          >
            {t(`music.mode.${m}` as MessageKey)}
          </span>
        ))}
      </div>
      {parsed.mode !== "text" && (
        <div className="text-[11px] text-amber-600" data-testid="music-mode-later">
          {t("music.mode.later")}
        </div>
      )}

      <div className="grid grid-cols-[auto_1fr] items-center gap-x-3 gap-y-2">
        <label className="text-[var(--color-muted)]" htmlFor="music-style">
          {t("music.form.style")}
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
          disabled={!!block || !req}
          onClick={generate}
          data-testid="music-generate"
        >
          {t("music.form.generate")}
        </button>
        {estimate != null && (
          <span className="text-[11px] text-[var(--color-muted)]" data-testid="music-estimate">
            {t("music.form.estimate", { time: formatDuration(estimate) })}
          </span>
        )}
        <span className="text-[11px] text-[var(--color-muted)]">
          {block ? t(block as MessageKey) : t("music.form.enter_hint")}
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
          onAgain={() => submit(sameSeedsRequest(shown))}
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
          <VariantCell key={v.index} v={v} />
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

function VariantCell({ v }: { v: VariantRow }) {
  const rtf = variantRtf(v);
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
      {v.state === "done" && v.path && (
        <audio controls preload="none" className="h-7 w-full" src={convertFileSrc(v.path)} data-testid="music-audio" />
      )}
      <div className="truncate text-[10px] text-[var(--color-muted)]">
        {t("music.job.seed", { seed: v.seed })}
        {rtf != null && ` · ${t("music.job.stats", { gen: formatDuration(v.gen_ms / 1000), rtf: rtf.toFixed(2) })}`}
      </div>
    </div>
  );
}
