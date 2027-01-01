import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { AlertTriangle, Check, Copy, Loader2, Square, X } from "lucide-react";
import type { LiveJob } from "../lib/ipc";
import { useT, type MessageKey } from "../lib/i18n";
import { heardText, overlayPhase, phaseKey, recordedClock, type OverlayView } from "../lib/dictation-overlay";

const PILL: OverlayView = { mode: "pill", text: "", note: null, ok: true };

const surface = {
  background: "rgba(22, 22, 26, 0.94)",
  border: "1px solid rgba(255,255,255,0.12)",
  boxShadow: "0 1px 3px rgba(0,0,0,0.4)",
};

/**
 * The window of a hotkey dictation (Rust's `dictation_overlay`). While
 * recording it shows level, time and the words being spoken — as a pill when
 * the text goes in at the cursor, as a card when it collects here. Without a
 * field to go to, the finished text opens as an editor; ⌘↩ copies it. Rust
 * decides the mode, sizes the window and removes it.
 */
export function DictationOverlay() {
  const [job, setJob] = useState<LiveJob | null>(null);
  const [view, setView] = useState<OverlayView>(PILL);

  useEffect(() => {
    void invoke<LiveJob | null>("transcribe_live_status")
      .then((j) => setJob((cur) => cur ?? j))
      .catch(() => undefined);
    let changed = false;
    void invoke<OverlayView | null>("dictation_overlay_view")
      .then((v) => {
        if (v && !changed) setView(v);
      })
      .catch(() => undefined);
    const offs = [
      listen<LiveJob>("transcribe-live", (e) => setJob(e.payload)),
      listen<OverlayView>("dictation-overlay", (e) => {
        changed = true;
        setView(e.payload);
      }),
    ];
    return () => {
      for (const off of offs) void off.then((f) => f());
    };
  }, []);

  return (
    <div className="h-full w-full p-1 text-[13px] text-white" data-testid="dictation-overlay">
      {view.mode === "note" ? (
        <Note view={view} />
      ) : view.mode === "edit" ? (
        <Editor view={view} />
      ) : (
        <Recording job={job} card={view.mode === "card"} />
      )}
    </div>
  );
}

function Recording({ job, card }: { job: LiveJob | null; card: boolean }) {
  const t = useT();
  const phase = overlayPhase(job);
  const recording = phase === "recording";
  const [now, setNow] = useState(() => Date.now());
  const end = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!recording) return;
    setNow(Date.now());
    const tick = window.setInterval(() => setNow(Date.now()), 1000);
    return () => window.clearInterval(tick);
  }, [recording]);

  const level = recording ? Math.max(0, Math.min(1, job?.level ?? 0)) : 0;
  const { done, open } = heardText(job, card ? null : 95);
  const heard = `${done}${open}`;
  // The newest words stay in view.
  useEffect(() => {
    if (end.current) end.current.scrollTop = end.current.scrollHeight;
  }, [heard]);

  return (
    <div className="flex h-full w-full flex-col rounded-2xl px-3 py-2" style={surface}>
      <div className="flex shrink-0 items-center gap-2.5">
        <span
          className={`h-2.5 w-2.5 shrink-0 rounded-full ${recording ? "animate-pulse motion-reduce:animate-none" : ""}`}
          style={{ background: recording ? "#ef4444" : "rgba(255,255,255,0.35)" }}
          aria-hidden
        />
        <span className="truncate font-medium" data-testid="dictation-phase">
          {t(phaseKey(phase, card, job?.correcting ?? false) as MessageKey)}
        </span>
        <div className="h-1 min-w-8 flex-1 overflow-hidden rounded-full bg-white/15">
          <div className="h-full w-full origin-left rounded-full bg-red-400" style={{ transform: `scaleX(${level})` }} />
        </div>
        {recording && job && (
          <span className="font-mono text-[12px] tabular-nums text-white/70">{recordedClock(job.started_ms, now)}</span>
        )}
        {card && phase !== "done" && (
          <button
            type="button"
            onClick={() => void invoke("dictation_overlay_discard").catch(() => undefined)}
            title={t("dict.overlay.discard")}
            aria-label={t("dict.overlay.discard")}
            data-testid="dictation-discard"
            className="flex h-7 w-7 shrink-0 items-center justify-center rounded-full text-white/70 transition-colors duration-(--duration-fast) hover:bg-white/15 hover:text-white"
          >
            <X className="h-4 w-4" aria-hidden />
          </button>
        )}
        {phase === "finalizing" ? (
          <Loader2 className="anim-keep h-5 w-5 shrink-0 animate-spin text-white/80" aria-hidden />
        ) : (
          <button
            type="button"
            onClick={() => void invoke("transcribe_live_stop").catch(() => undefined)}
            disabled={!recording}
            title={t("dict.overlay.stop")}
            aria-label={t("dict.overlay.stop")}
            data-testid="dictation-stop"
            className="flex h-7 w-7 shrink-0 items-center justify-center rounded-full bg-red-500 text-white transition-colors duration-(--duration-fast) hover:bg-red-400 disabled:opacity-40"
          >
            <Square className="h-3 w-3 fill-current" aria-hidden />
          </button>
        )}
      </div>
      <div
        ref={end}
        className={`mt-1.5 min-h-0 flex-1 leading-snug ${card ? "overflow-y-auto" : "overflow-hidden"}`}
        data-testid="dictation-heard"
      >
        {heard.trim() ? (
          <>
            <span className={card ? "" : "text-white/60"}>{done}</span>
            <span className={card ? "text-white/60" : ""}>{open}</span>
          </>
        ) : (
          <span className="text-white/45">{phase === "finalizing" ? "" : t("dict.overlay.speak")}</span>
        )}
      </div>
    </div>
  );
}

function Editor({ view }: { view: OverlayView }) {
  const t = useT();
  const [text, setText] = useState(view.text);
  const [error, setError] = useState<string | null>(null);
  const area = useRef<HTMLTextAreaElement>(null);
  // Rust gives the window the keyboard a moment after this mounts.
  useEffect(() => {
    const focus = () => area.current?.focus();
    focus();
    window.addEventListener("focus", focus);
    return () => window.removeEventListener("focus", focus);
  }, []);

  const accept = () => {
    invoke("dictation_overlay_accept", { text }).catch((e) => setError(String(e)));
  };
  const discard = () => void invoke("dictation_overlay_discard").catch(() => undefined);
  const problem = error ?? view.note;

  return (
    <div
      className="flex h-full w-full flex-col gap-2 rounded-2xl p-3"
      style={surface}
      onKeyDown={(e) => {
        if (e.key === "Escape") {
          e.preventDefault();
          discard();
        } else if (e.key === "Enter" && (e.metaKey || e.ctrlKey)) {
          e.preventDefault();
          accept();
        }
      }}
    >
      {problem && (
        <p className="flex shrink-0 items-start gap-1.5 text-[12px] text-amber-300" role="alert">
          <AlertTriangle className="mt-0.5 h-3.5 w-3.5 shrink-0" aria-hidden />
          <span className="line-clamp-2">{problem}</span>
        </p>
      )}
      <textarea
        ref={area}
        value={text}
        onChange={(e) => {
          setText(e.target.value);
          void invoke("dictation_overlay_draft", { text: e.target.value }).catch(() => undefined);
        }}
        aria-label={t("dict.edit.label")}
        data-testid="dictation-text"
        className="min-h-0 w-full flex-1 resize-none rounded-lg border border-white/15 bg-white/5 px-2.5 py-2 leading-snug text-white outline-none focus:border-white/40"
      />
      <div className="flex shrink-0 items-center justify-end gap-2">
        <button
          type="button"
          onClick={discard}
          data-testid="dictation-discard"
          title={t("dict.edit.discard_hint")}
          className="rounded-lg px-3 py-1.5 text-[12px] text-white/80 transition-colors duration-(--duration-fast) hover:bg-white/10"
        >
          {t("dict.edit.discard")} <kbd className="ml-1 font-sans text-white/50">esc</kbd>
        </button>
        <button
          type="button"
          onClick={accept}
          disabled={!text.trim()}
          data-testid="dictation-accept"
          className="flex items-center gap-1.5 rounded-lg bg-white px-3 py-1.5 text-[12px] font-medium text-black transition-colors duration-(--duration-fast) hover:bg-white/85 disabled:opacity-40"
        >
          <Copy className="h-3.5 w-3.5" aria-hidden />
          {t("dict.edit.accept")} <kbd className="ml-1 font-sans text-black/50">⌘↩</kbd>
        </button>
      </div>
    </div>
  );
}

function Note({ view }: { view: OverlayView }) {
  const Icon = view.ok ? Check : AlertTriangle;
  return (
    <div className="flex h-full w-full items-center gap-2.5 rounded-2xl px-4" style={surface} role="status" data-testid="dictation-note">
      <Icon className={`h-4 w-4 shrink-0 ${view.ok ? "text-emerald-400" : "text-amber-300"}`} aria-hidden />
      <span className="line-clamp-2 leading-snug">{view.note}</span>
    </div>
  );
}
