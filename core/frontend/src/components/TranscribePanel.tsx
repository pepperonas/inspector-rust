/**
 * `transcribe` — progress of the background Whisper job in the preview
 * column, one row per file (v0.205.0).
 *
 * The job runs in the Rust backend (`transcribe.rs`), so this panel is only
 * a view: Esc closes it (or the whole overlay) and the batch keeps going;
 * typing `transcribe` again reconnects to the same job. The snapshot comes
 * in as a prop from App, which owns the single `transcribe-progress`
 * subscription. Pure status maths: `lib/transcribe.ts`.
 */
import { useEffect, useState } from "react";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import {
  AlertTriangle,
  Check,
  Clock,
  Copy,
  Download,
  FileAudio,
  Loader2,
  X,
} from "lucide-react";
import {
  revealPath,
  setSuppressHide,
  transcribeCancel,
  transcribeCopyText,
  type TranscribeFile,
  type TranscribeJob,
} from "../lib/ipc";
import {
  fileStatus,
  isJobActive,
  mediaPaths,
  overallProgress,
  phaseLabel,
} from "../lib/transcribe";
import { t, useT } from "../lib/i18n";

interface Props {
  job: TranscribeJob | null;
  focused: boolean;
  onExit: () => void;
  /** Enter on a finished job: start a new run with the current arguments. */
  onRestart: () => void;
  /** Audio/video files dropped onto the panel (already filtered). */
  onDropFiles?: (paths: string[]) => void;
}

function StateIcon({ state }: { state: TranscribeFile["state"] }) {
  switch (state) {
    case "running":
      return <Loader2 size={14} className="shrink-0 animate-spin text-rose-400" />;
    case "done":
      return <Check size={14} className="shrink-0 text-emerald-400" />;
    case "failed":
      return <AlertTriangle size={14} className="shrink-0 text-amber-400" />;
    case "cancelled":
      return <X size={14} className="shrink-0 text-[var(--color-muted)]" />;
    default:
      return <Clock size={14} className="shrink-0 text-[var(--color-muted)]" />;
  }
}

function Bar({ value, tone }: { value: number; tone: string }) {
  return (
    <div className="h-1 w-full overflow-hidden rounded-full bg-[var(--color-border)]">
      <div
        className={`h-full w-full origin-left rounded-full transition-transform duration-(--duration-base) ease-sharp ${tone}`}
        style={{ transform: `scaleX(${Math.max(0, Math.min(1, value))})` }}
      />
    </div>
  );
}

function barTone(state: TranscribeFile["state"]): string {
  if (state === "done") return "bg-emerald-500";
  if (state === "failed") return "bg-amber-500";
  if (state === "cancelled") return "bg-[var(--color-muted)]";
  return "bg-rose-500";
}

/** The file name of a path, for the output chips. */
function baseName(p: string): string {
  return p.split(/[\\/]/).pop() || p;
}

/** "Copy text" for a finished file — the text lives in the backend. */
function CopyButton({ index, auto }: { index: number; auto: boolean }) {
  const [state, setState] = useState<"idle" | "copied" | "failed">(auto ? "copied" : "idle");
  const label = state === "copied" ? t("tr.copied") : state === "failed" ? t("tr.copy_failed") : t("tr.copy_text");
  return (
    <button
      type="button"
      data-testid="transcribe-copy"
      title={auto && state === "copied" ? t("tr.copied_auto") : t("tr.copy_text")}
      onClick={(e) => {
        e.stopPropagation();
        void transcribeCopyText(index)
          .then((ok) => setState(ok ? "copied" : "failed"))
          .catch(() => setState("failed"));
      }}
      className="flex shrink-0 items-center gap-1 rounded-md px-1.5 py-0.5 text-xs text-[var(--color-muted)] transition-colors hover:bg-[var(--color-bg)] hover:text-[var(--color-fg)]"
    >
      {state === "copied" ? <Check size={12} className="text-emerald-400" /> : <Copy size={12} />}
      {label}
    </button>
  );
}

export function TranscribePanel({ job, focused, onExit, onRestart, onDropFiles }: Props) {
  useT();
  const active = isJobActive(job);
  const [dragOver, setDragOver] = useState(false);

  // Drop audio/video files on the panel to transcribe them. The popup would
  // hide when Finder takes the focus for the drag — keep it open meanwhile.
  useEffect(() => {
    if (!onDropFiles) return;
    let unlisten: (() => void) | undefined;
    let cancelled = false;
    let pinned = false;
    const pin = (on: boolean) => {
      if (pinned === on) return;
      pinned = on;
      void setSuppressHide(on).catch(() => {});
    };
    getCurrentWebviewWindow()
      .onDragDropEvent((event) => {
        const p = event.payload;
        if (p.type === "enter" || p.type === "over") {
          pin(true);
          setDragOver(true);
        } else if (p.type === "leave") {
          setDragOver(false);
          pin(false);
        } else if (p.type === "drop") {
          setDragOver(false);
          pin(false);
          const files = mediaPaths(p.paths);
          // Nothing usable still goes to the backend, which says why.
          onDropFiles(files.length > 0 ? files : p.paths);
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
      if (pinned) void setSuppressHide(false).catch(() => {});
    };
  }, [onDropFiles]);
  const [now, setNow] = useState(() => Date.now());
  const [armed, setArmed] = useState(false);

  // The remaining-time estimate needs a clock; tick only while running.
  useEffect(() => {
    if (!active) return;
    const id = window.setInterval(() => setNow(Date.now()), 1000);
    return () => window.clearInterval(id);
  }, [active]);

  // A cancel arm only counts for the running job it was armed on.
  const [armedFor, setArmedFor] = useState<number | null>(null);
  const isArmed = armed && active && armedFor === job?.id;

  useEffect(() => {
    if (!focused) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.repeat) return;
      if (e.key === "Escape") {
        e.preventDefault();
        e.stopPropagation();
        if (isArmed) setArmed(false);
        else onExit();
      } else if (e.key === "Enter" && !active) {
        e.preventDefault();
        e.stopPropagation();
        onRestart();
      }
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [focused, isArmed, active, onExit, onRestart]);

  const cancel = () => {
    if (!isArmed) {
      setArmed(true);
      setArmedFor(job?.id ?? null);
      return;
    }
    setArmed(false);
    void transcribeCancel();
  };

  const dropOverlay = dragOver && (
    <div
      data-testid="transcribe-drop"
      className="panel-enter pointer-events-none absolute inset-2 z-10 flex flex-col items-center justify-center gap-2 rounded-xl border-2 border-dashed border-rose-400 bg-[var(--color-bg)]/90 text-sm text-[var(--color-fg)]"
    >
      <Download size={22} className="text-rose-400" />
      {t("tr.drop_here")}
    </div>
  );

  if (!job) {
    return (
      <div className="relative flex h-full flex-col items-center justify-center gap-2 p-3 text-sm text-[var(--color-muted)]">
        {dropOverlay}
        <Loader2 size={24} className="animate-spin" />
        <div>{t("tr.starting_transcription")}</div>
      </div>
    );
  }

  const total = overallProgress(job);

  return (
    <div className="relative flex h-full flex-col gap-2 overflow-hidden p-3 text-sm" data-testid="transcribe-panel">
      {dropOverlay}
      <div className="flex items-center gap-2 text-[var(--color-fg)]">
        <FileAudio size={16} className="text-rose-400" />
        <span className="font-semibold">{t("tr.audio_video_text")}</span>
        {active && (
          <button
            type="button"
            onClick={cancel}
            className={`ml-auto rounded-md px-2 py-0.5 text-xs transition-colors ${
              isArmed
                ? "bg-red-600 text-white"
                : "text-[var(--color-muted)] hover:bg-[var(--color-surface)] hover:text-[var(--color-fg)]"
            }`}
          >
            {isArmed ? t("tr.really_cancel") : t("common.cancel")}
          </button>
        )}
      </div>

      <div className="space-y-1">
        <div className="flex items-baseline gap-2">
          <span className="text-[var(--color-fg)]" data-testid="transcribe-phase">
            {phaseLabel(job)}
          </span>
          {job.files.length > 0 && (
            <span className="ml-auto text-xs tabular-nums text-[var(--color-muted)]">
              {Math.floor(total * 100)} %
            </span>
          )}
        </div>
        {job.files.length > 0 && (
          <Bar value={total} tone={active ? "bg-rose-500" : job.phase === "finished" ? "bg-emerald-500" : "bg-[var(--color-muted)]"} />
        )}
      </div>

      {job.phase === "failed" && job.error && (
        <div className="panel-enter flex items-start gap-2 rounded-lg border border-amber-500/40 bg-amber-500/10 p-2 text-xs text-[var(--color-fg)]">
          <AlertTriangle size={14} className="mt-0.5 shrink-0 text-amber-400" />
          <span className="break-words">{job.error}</span>
        </div>
      )}

      <div className="min-h-0 flex-1 space-y-1 overflow-y-auto pr-1">
        {job.files.map((f, index) => {
          const clickable = f.state === "done" && !!f.output;
          return (
            <div
              key={f.path}
              data-testid="transcribe-file"
              data-state={f.state}
              role={clickable ? "button" : undefined}
              title={clickable ? t("tr.reveal", { path: f.output ?? "" }) : f.path}
              onClick={clickable ? () => void revealPath(f.output as string) : undefined}
              className={`space-y-1 rounded-lg px-2 py-1.5 ${
                f.state === "running" ? "bg-[var(--color-surface)]" : ""
              } ${clickable ? "cursor-pointer hover:bg-[var(--color-surface)]" : ""}`}
            >
              <div className="flex items-center gap-2">
                <StateIcon state={f.state} />
                <span className="min-w-0 flex-1 truncate text-[var(--color-fg)]">{f.name}</span>
                {f.state === "done" && <CopyButton key={`${job.id}-${index}`} index={index} auto={!!f.copied} />}
              </div>
              <Bar value={f.state === "queued" ? 0 : f.progress} tone={barTone(f.state)} />
              <div
                className={`truncate text-xs tabular-nums ${
                  f.state === "failed" ? "text-amber-400" : "text-[var(--color-muted)]"
                }`}
              >
                {fileStatus(f, now)}
              </div>
              {f.state === "done" && (f.outputs?.length ?? 0) > 1 && (
                <div className="flex flex-wrap gap-1" data-testid="transcribe-outputs">
                  {f.outputs!.map((o) => (
                    <button
                      key={o}
                      type="button"
                      title={t("tr.reveal", { path: o })}
                      onClick={(e) => {
                        e.stopPropagation();
                        void revealPath(o);
                      }}
                      className="max-w-full truncate rounded-md border border-[var(--color-border)] px-1.5 py-0.5 text-xs text-[var(--color-muted)] transition-colors hover:text-[var(--color-fg)]"
                    >
                      {baseName(o)}
                    </button>
                  ))}
                </div>
              )}
              {f.out_note && (
                <div className="truncate text-xs text-amber-400" title={f.out_note}>
                  {f.out_note}
                </div>
              )}
              {(f.fixing || f.fix_note) && (
                <div className="flex items-center gap-1 truncate text-xs text-[var(--color-muted)]" data-testid="transcribe-fix">
                  {f.fixing ? (
                    <>
                      <Loader2 size={11} className="shrink-0 animate-spin" /> {t("trx.ai.fixing")}
                    </>
                  ) : (
                    <span className="truncate" title={f.fix_note ?? ""}>{f.fix_note}</span>
                  )}
                </div>
              )}
            </div>
          );
        })}
      </div>

      <div className="text-xs text-[var(--color-muted)]">
        {active
          ? t("tr.esc_closes_transcription_keeps_running")
          : t("tr.click_a_finished_file_to")}
        {!active && onDropFiles && <div className="mt-0.5">{t("tr.drop_hint")}</div>}
      </div>
    </div>
  );
}
