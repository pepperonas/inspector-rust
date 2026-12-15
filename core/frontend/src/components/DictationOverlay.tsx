import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { Loader2, Square } from "lucide-react";
import type { LiveJob } from "../lib/ipc";
import { useT } from "../lib/i18n";
import { overlayPhase, recordedClock } from "../lib/dictation-overlay";

/**
 * The stop pill of a hotkey dictation (its own transparent window, Rust's
 * `dictation_overlay`). Shows level and time while recording; the button
 * stops — the text is then recognised and inserted at the cursor. Pressing
 * the hotkey again does the same. Rust removes the window when the
 * dictation ends.
 */
export function DictationOverlay() {
  const t = useT();
  const [job, setJob] = useState<LiveJob | null>(null);
  const [now, setNow] = useState(() => Date.now());

  useEffect(() => {
    void invoke<LiveJob | null>("transcribe_live_status")
      .then((j) => setJob((cur) => cur ?? j))
      .catch(() => undefined);
    const off = listen<LiveJob>("transcribe-live", (e) => setJob(e.payload));
    const tick = window.setInterval(() => setNow(Date.now()), 250);
    return () => {
      window.clearInterval(tick);
      void off.then((f) => f());
    };
  }, []);

  const phase = overlayPhase(job);
  const level = phase === "recording" ? Math.max(0, Math.min(1, job?.level ?? 0)) : 0;
  const stop = () => void invoke("transcribe_live_stop").catch(() => undefined);

  return (
    <div className="flex h-full w-full items-center justify-center p-1" data-testid="dictation-overlay">
      <div
        className="flex h-full w-full items-center gap-3 rounded-full px-3 text-[13px] text-white"
        style={{
          background: "rgba(22, 22, 26, 0.92)",
          border: "1px solid rgba(255,255,255,0.12)",
          boxShadow: "0 6px 20px rgba(0,0,0,0.35)",
        }}
      >
        <span
          className={`h-2.5 w-2.5 shrink-0 rounded-full ${phase === "recording" ? "animate-pulse motion-reduce:animate-none" : ""}`}
          style={{ background: phase === "recording" ? "#ef4444" : "rgba(255,255,255,0.35)" }}
          aria-hidden
        />
        <div className="min-w-0 flex-1">
          <div className="flex items-baseline justify-between gap-2">
            <span className="truncate font-medium" data-testid="dictation-phase">
              {phase === "finalizing"
                ? t("dict.overlay.finalizing")
                : phase === "starting"
                  ? t("dict.overlay.starting")
                  : t("dict.overlay.recording")}
            </span>
            {phase === "recording" && job && (
              <span className="font-mono text-[12px] tabular-nums text-white/70">
                {recordedClock(job.started_ms, now)}
              </span>
            )}
          </div>
          <div className="mt-1 h-1 overflow-hidden rounded-full bg-white/15">
            <div
              className="h-full w-full origin-left rounded-full bg-red-400"
              style={{ transform: `scaleX(${level})` }}
            />
          </div>
        </div>
        {phase === "finalizing" ? (
          <Loader2 className="anim-keep h-5 w-5 shrink-0 animate-spin text-white/80" aria-hidden />
        ) : (
          <button
            type="button"
            onClick={stop}
            disabled={phase !== "recording"}
            title={t("dict.overlay.stop")}
            aria-label={t("dict.overlay.stop")}
            data-testid="dictation-stop"
            className="flex h-8 w-8 shrink-0 items-center justify-center rounded-full bg-red-500 text-white transition-colors duration-(--duration-fast) hover:bg-red-400 disabled:opacity-40"
          >
            <Square className="h-3.5 w-3.5 fill-current" aria-hidden />
          </button>
        )}
      </div>
    </div>
  );
}
