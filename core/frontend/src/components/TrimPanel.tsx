import { useCallback, useEffect, useRef, useState } from "react";
import { convertFileSrc } from "@tauri-apps/api/core";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import {
  Check,
  Film,
  FolderOpen,
  Loader2,
  Music,
  Pause,
  Play,
  Scissors,
  SkipBack,
  SkipForward,
} from "lucide-react";
import {
  getFinderSelection,
  trimApply,
  trimPreparePreview,
  type TrimPreview,
} from "../lib/ipc";
import {
  clampTime,
  fmtClock,
  fullRange,
  moveHandle,
  moveRange,
  parseClock,
  pctAt,
  timeAtX,
  type Range,
} from "../lib/trim-range";
import { t, useT } from "../lib/i18n";
import { InlineMd } from "./InlineMd";

export const TRIM_MEDIA_EXTS = [
  "mp4", "mov", "m4v", "mkv", "avi", "webm",
  "mp3", "m4a", "aac", "wav", "flac", "ogg", "opus", "aiff",
];

const MEDIA_RE = new RegExp(`\\.(${TRIM_MEDIA_EXTS.join("|")})$`, "i");

export function isTrimMediaPath(path: string): boolean {
  return MEDIA_RE.test(path);
}

function baseName(p: string): string {
  return p.split(/[/\\]/).pop() || p;
}

function fmtPrecise(sec: number, withHours = false): string {
  const clamped = Math.max(0, Number.isFinite(sec) ? sec : 0);
  const tenths = Math.floor((clamped % 1) * 10);
  return `${fmtClock(clamped, withHours)}.${tenths}`;
}

export function TrimPanel({
  focused,
  initialPath = "",
  finderPaths,
  onExit,
}: {
  focused: boolean;
  initialPath?: string;
  finderPaths?: readonly string[];
  onExit: () => void;
}) {
  useT();
  const [candidates, setCandidates] = useState<string[]>([]);
  const [preview, setPreview] = useState<TrimPreview | null>(null);
  const [loading, setLoading] = useState(true);
  const [range, setRange] = useState<Range>({ start: 0, end: 0 });
  const [head, setHead] = useState(0);
  const [playing, setPlaying] = useState(false);
  const [lossless, setLossless] = useState(true);
  const [applying, setApplying] = useState<null | "trim" | "audio">(null);
  const [done, setDone] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  const [startDraft, setStartDraft] = useState<string | null>(null);
  const [endDraft, setEndDraft] = useState<string | null>(null);

  const mediaRef = useRef<HTMLMediaElement | null>(null);
  const trackRef = useRef<HTMLDivElement | null>(null);
  const stopAtRef = useRef<number | null>(null);
  const dragRef = useRef<null | { kind: "start" | "end" | "range" | "head"; lastT: number }>(null);
  const loadSeqRef = useRef(0);

  const duration = preview?.duration ?? 0;
  const withHours = duration >= 3600;
  const mediaSrc = preview?.preview_path ? convertFileSrc(preview.preview_path) : null;

  const loadFile = useCallback(async (filePath: string) => {
    const seq = ++loadSeqRef.current;
    setLoading(true);
    setError(null);
    setDone(null);
    setPlaying(false);
    stopAtRef.current = null;
    try {
      const info = await trimPreparePreview(filePath);
      if (seq !== loadSeqRef.current) return;
      setPreview(info);
      const dur = info.duration > 0 ? info.duration : 0;
      setRange(dur > 0 ? fullRange(dur) : { start: 0, end: 0 });
      setHead(0);
    } catch (e) {
      if (seq !== loadSeqRef.current) return;
      setPreview(null);
      setError(String(e));
    } finally {
      if (seq === loadSeqRef.current) setLoading(false);
    }
  }, []);

  // Resolve initial file: explicit arg → Finder selection → empty picker state.
  useEffect(() => {
    let cancelled = false;
    const explicit = initialPath.trim();
    if (explicit) {
      setCandidates([explicit]);
      void loadFile(explicit);
      return () => {
        cancelled = true;
      };
    }

    const fromProp = (finderPaths ?? []).filter(isTrimMediaPath);
    if (fromProp.length > 0) {
      setCandidates(fromProp);
      void loadFile(fromProp[0]);
      return () => {
        cancelled = true;
      };
    }

    setLoading(true);
    void getFinderSelection()
      .then((sel) => {
        if (cancelled) return;
        const found = sel.map((f) => f.path).filter(isTrimMediaPath);
        setCandidates(found);
        if (found.length > 0) {
          void loadFile(found[0]);
        } else {
          setPreview(null);
          setLoading(false);
        }
      })
      .catch(() => {
        if (!cancelled) {
          setCandidates([]);
          setPreview(null);
          setLoading(false);
        }
      });

    return () => {
      cancelled = true;
    };
  }, [initialPath, finderPaths, loadFile]);

  const pickFile = useCallback(async () => {
    const picked = await openDialog({
      multiple: false,
      filters: [{ name: t("trim.media"), extensions: TRIM_MEDIA_EXTS }],
    });
    if (typeof picked === "string") {
      setCandidates((prev) => (prev.includes(picked) ? prev : [picked, ...prev]));
      await loadFile(picked);
    }
  }, [loadFile]);

  const seek = useCallback(
    (sec: number) => {
      const clamped = clampTime(sec, duration);
      setHead(clamped);
      const el = mediaRef.current;
      if (el && Number.isFinite(clamped)) {
        try {
          el.currentTime = clamped;
        } catch {
          // Element may not have metadata loaded yet.
        }
      }
    },
    [duration],
  );

  const playSegment = useCallback(
    (from: number, until: number | null) => {
      const el = mediaRef.current;
      if (!el) return;
      stopAtRef.current = until;
      const t0 = clampTime(from, duration);
      el.currentTime = t0;
      setHead(t0);
      void el.play().catch(() => undefined);
    },
    [duration],
  );

  const togglePlay = useCallback(() => {
    const el = mediaRef.current;
    if (!el) return;
    if (el.paused) {
      const from =
        head < range.start || head >= range.end - 0.05 ? range.start : head;
      playSegment(from, range.end);
    } else {
      stopAtRef.current = null;
      el.pause();
    }
  }, [head, range.start, range.end, playSegment]);

  const onTimeUpdate = useCallback(() => {
    const el = mediaRef.current;
    if (!el) return;
    const cur = el.currentTime;
    setHead(cur);
    const stop = stopAtRef.current;
    if (stop !== null && cur >= stop) {
      stopAtRef.current = null;
      el.pause();
      el.currentTime = stop;
      setHead(stop);
    }
  }, []);

  const setInAtHead = useCallback(() => {
    if (duration <= 0) return;
    setRange((r) => moveHandle(r, "start", head, duration, Math.min(0.2, duration)));
  }, [duration, head]);

  const setOutAtHead = useCallback(() => {
    if (duration <= 0) return;
    setRange((r) => moveHandle(r, "end", head, duration, Math.min(0.2, duration)));
  }, [duration, head]);

  const applyTrim = useCallback(
    async (audioOnly = false) => {
      if (!preview || applying || range.end <= range.start) return;
      setApplying(audioOnly ? "audio" : "trim");
      setError(null);
      setDone(null);
      try {
        const out = await trimApply(
          preview.path,
          range.start,
          range.end,
          audioOnly ? false : lossless,
          audioOnly,
        );
        setDone(baseName(out));
      } catch (e) {
        setError(String(e));
      } finally {
        setApplying(null);
      }
    },
    [preview, applying, range.start, range.end, lossless],
  );

  // Pointer drag on the trim timeline (handles, kept region, or scrub).
  const startDrag = (kind: "start" | "end" | "range" | "head", e: React.PointerEvent) => {
    if (duration <= 0 || !trackRef.current) return;
    e.preventDefault();
    e.stopPropagation();
    (e.currentTarget as HTMLElement).setPointerCapture?.(e.pointerId);
    const rect = trackRef.current.getBoundingClientRect();
    const at = timeAtX(e.clientX, rect.left, rect.width, duration);
    dragRef.current = { kind, lastT: at };
    if (kind === "head") seek(at);
  };

  const onTrackPointerMove = (e: React.PointerEvent) => {
    const drag = dragRef.current;
    if (!drag || !trackRef.current || duration <= 0) return;
    const rect = trackRef.current.getBoundingClientRect();
    const at = timeAtX(e.clientX, rect.left, rect.width, duration);
    const minLen = Math.min(0.2, duration);
    if (drag.kind === "start") {
      const next = moveHandle(range, "start", at, duration, minLen);
      setRange(next);
      seek(next.start);
    } else if (drag.kind === "end") {
      const next = moveHandle(range, "end", at, duration, minLen);
      setRange(next);
      seek(next.end);
    } else if (drag.kind === "range") {
      const delta = at - drag.lastT;
      drag.lastT = at;
      const next = moveRange(range, delta, duration);
      setRange(next);
      seek(next.start);
    } else {
      seek(at);
    }
  };

  const endDrag = () => {
    dragRef.current = null;
  };

  // Keyboard shortcuts when the right preview has focus.
  useEffect(() => {
    if (!focused) return;
    const onKey = (e: KeyboardEvent) => {
      const tag = (e.target as HTMLElement | null)?.tagName;
      const inInput = tag === "INPUT" || tag === "TEXTAREA";
      if (e.key === "Escape") {
        e.preventDefault();
        e.stopPropagation();
        mediaRef.current?.pause();
        onExit();
        return;
      }
      if (inInput) return;
      if ((e.metaKey || e.ctrlKey) && e.key === "Enter") {
        e.preventDefault();
        e.stopPropagation();
        void applyTrim();
        return;
      }
      switch (e.key) {
        case " ":
          e.preventDefault();
          e.stopPropagation();
          togglePlay();
          break;
        case "ArrowLeft":
          e.preventDefault();
          e.stopPropagation();
          seek(head - (e.shiftKey ? 5 : 1));
          break;
        case "ArrowRight":
          e.preventDefault();
          e.stopPropagation();
          seek(head + (e.shiftKey ? 5 : 1));
          break;
        case "i":
        case "I":
          e.preventDefault();
          e.stopPropagation();
          setInAtHead();
          break;
        case "o":
        case "O":
          e.preventDefault();
          e.stopPropagation();
          setOutAtHead();
          break;
      }
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [focused, head, togglePlay, seek, setInAtHead, setOutAtHead, applyTrim, onExit]);

  const startPct = pctAt(range.start, duration);
  const endPct = pctAt(range.end, duration);
  const headPct = pctAt(head, duration);
  const keptLen = Math.max(0, range.end - range.start);
  const bars = preview?.peaks && preview.peaks.length > 0 ? preview.peaks : null;

  const commitStart = (raw: string) => {
    const parsed = parseClock(raw);
    if (parsed !== null && duration > 0) {
      const next = moveHandle(range, "start", parsed, duration, Math.min(0.2, duration));
      setRange(next);
      seek(next.start);
    }
    setStartDraft(null);
  };

  const commitEnd = (raw: string) => {
    const parsed = parseClock(raw);
    if (parsed !== null && duration > 0) {
      const next = moveHandle(range, "end", parsed, duration, Math.min(0.2, duration));
      setRange(next);
      seek(next.end);
    }
    setEndDraft(null);
  };

  return (
    <div className="flex h-full flex-col gap-3 overflow-y-auto p-4 text-[var(--color-fg)]">
      {/* Header */}
      <div className="flex items-center justify-between gap-2">
        <div className="flex min-w-0 items-center gap-2 text-[13px] font-medium">
          <Scissors size={15} className="shrink-0 text-[var(--color-accent)]" />
          <span className="truncate">{t("trim.trim_audio_video")}</span>
        </div>
        <button
          type="button"
          onClick={() => void pickFile()}
          className="md3-press flex shrink-0 items-center gap-1 rounded border border-[var(--color-border)] px-2 py-1 text-[11px] text-[var(--color-muted)] hover:border-[var(--color-accent)] hover:text-[var(--color-fg)]"
        >
          <FolderOpen size={12} />
          {preview ? t("trim.change") : t("trim.choose_audio_video_file")}
        </button>
      </div>

      {/* Switcher when multiple media files are selected in Finder */}
      {candidates.length > 1 && (
        <div className="flex flex-wrap gap-1">
          {candidates.map((c) => {
            const active = preview?.path === c;
            return (
              <button
                key={c}
                type="button"
                onClick={() => void loadFile(c)}
                className={
                  "max-w-[180px] truncate rounded-full border px-2 py-0.5 text-[10px] transition-colors " +
                  (active
                    ? "border-[var(--color-accent)] bg-[var(--color-accent)]/15 text-[var(--color-fg)]"
                    : "border-[var(--color-border)] text-[var(--color-muted)] hover:text-[var(--color-fg)]")
                }
              >
                {baseName(c)}
              </button>
            );
          })}
        </div>
      )}

      {loading ? (
        <div className="flex items-center gap-2 rounded-lg border border-[var(--color-border)] bg-[var(--color-surface)] p-4 text-[12px] text-[var(--color-muted)]">
          <Loader2 size={14} className="animate-spin" />
          {t("trim.panel.loading")}
        </div>
      ) : !preview ? (
        <button
          type="button"
          onClick={() => void pickFile()}
          className="md3-press flex flex-col items-center justify-center gap-2 rounded-lg border border-dashed border-[var(--color-border)] bg-[var(--color-surface)]/50 px-4 py-8 text-center text-[12px] text-[var(--color-muted)] hover:border-[var(--color-accent)] hover:text-[var(--color-fg)]"
        >
          <FolderOpen size={20} className="text-[var(--color-accent)]" />
          <span className="font-medium text-[var(--color-fg)]">
            {t("trim.panel.empty_title")}
          </span>
          <span className="text-[11px]">{t("trim.panel.empty_hint")}</span>
        </button>
      ) : (
        <>
          {/* File header + live Video/Audio preview */}
          <div className="overflow-hidden rounded-lg border border-[var(--color-border)] bg-[var(--color-surface)]">
            {preview.is_video && mediaSrc ? (
              <div className="relative flex max-h-48 items-center justify-center bg-black">
                <video
                  ref={(el) => {
                    mediaRef.current = el;
                  }}
                  src={mediaSrc}
                  playsInline
                  preload="metadata"
                  onClick={togglePlay}
                  onPlay={() => setPlaying(true)}
                  onPause={() => setPlaying(false)}
                  onEnded={() => setPlaying(false)}
                  onTimeUpdate={onTimeUpdate}
                  className="max-h-48 w-full cursor-pointer object-contain"
                />
              </div>
            ) : (
              mediaSrc && (
                <audio
                  ref={(el) => {
                    mediaRef.current = el;
                  }}
                  src={mediaSrc}
                  preload="metadata"
                  onPlay={() => setPlaying(true)}
                  onPause={() => setPlaying(false)}
                  onEnded={() => setPlaying(false)}
                  onTimeUpdate={onTimeUpdate}
                />
              )
            )}
            <div className="flex items-center justify-between gap-2 px-3 py-2 text-[11px]">
              <div className="flex min-w-0 items-center gap-1.5">
                {preview.is_video ? (
                  <Film size={13} className="shrink-0 text-[var(--color-accent)]" />
                ) : (
                  <Music size={13} className="shrink-0 text-[var(--color-accent)]" />
                )}
                <span className="truncate font-medium" title={preview.path}>
                  {baseName(preview.path)}
                </span>
              </div>
              <span className="shrink-0 tabular-nums text-[var(--color-muted)]">
                {fmtPrecise(head, withHours)} / {fmtPrecise(duration, withHours)}
              </span>
            </div>
          </div>

          {duration > 0 && (
            <>
              {/* QuickTime-style Waveform Trim Timeline */}
              <div className="flex flex-col gap-2 rounded-lg border border-[var(--color-border)] bg-[var(--color-surface)] p-3">
                <div
                  ref={trackRef}
                  data-testid="trim-track"
                  onPointerDown={(e) => startDrag("head", e)}
                  onPointerMove={onTrackPointerMove}
                  onPointerUp={endDrag}
                  onPointerCancel={endDrag}
                  className="relative h-14 w-full cursor-pointer select-none overflow-hidden rounded-md bg-[var(--color-bg)] touch-none"
                >
                  {/* Waveform bars */}
                  <div className="pointer-events-none absolute inset-0 flex items-center gap-[1.5px] px-1">
                    {(bars ?? Array.from({ length: 64 }, () => 0.25)).map((amp, idx, arr) => {
                      const pct = ((idx + 0.5) / arr.length) * 100;
                      const inside = pct >= startPct && pct <= endPct;
                      const heightPct = Math.max(12, Math.round(amp * 88));
                      return (
                        <span
                          key={idx}
                          className={
                            "flex-1 rounded-full transition-colors " +
                            (inside
                              ? "bg-[var(--color-accent)]/85"
                              : "bg-[var(--color-muted)]/25")
                          }
                          style={{ height: `${heightPct}%` }}
                        />
                      );
                    })}
                  </div>

                  {/* Dimmed discarded sides */}
                  <div
                    className="pointer-events-none absolute inset-y-0 left-0 bg-black/45"
                    style={{ width: `${startPct}%` }}
                  />
                  <div
                    className="pointer-events-none absolute inset-y-0 right-0 bg-black/45"
                    style={{ width: `${Math.max(0, 100 - endPct)}%` }}
                  />

                  {/* Draggable kept region frame */}
                  <div
                    data-testid="trim-kept-region"
                    onPointerDown={(e) => startDrag("range", e)}
                    className="absolute inset-y-0 cursor-grab border-y-2 border-[var(--color-accent)] active:cursor-grabbing"
                    style={{
                      left: `${startPct}%`,
                      width: `${Math.max(0, endPct - startPct)}%`,
                    }}
                  />

                  {/* Start (In) handle */}
                  <div
                    role="slider"
                    aria-label={t("trim.start")}
                    aria-valuemin={0}
                    aria-valuemax={duration}
                    aria-valuenow={range.start}
                    onPointerDown={(e) => startDrag("start", e)}
                    className="absolute inset-y-0 z-10 flex w-3 -translate-x-1/2 cursor-ew-resize items-center justify-center rounded-l bg-[var(--color-accent)] shadow"
                    style={{ left: `${startPct}%` }}
                  >
                    <span className="h-5 w-0.5 rounded-full bg-[var(--color-accent-fg)]" />
                  </div>

                  {/* End (Out) handle */}
                  <div
                    role="slider"
                    aria-label={t("trim.end")}
                    aria-valuemin={0}
                    aria-valuemax={duration}
                    aria-valuenow={range.end}
                    onPointerDown={(e) => startDrag("end", e)}
                    className="absolute inset-y-0 z-10 flex w-3 -translate-x-1/2 cursor-ew-resize items-center justify-center rounded-r bg-[var(--color-accent)] shadow"
                    style={{ left: `${endPct}%` }}
                  >
                    <span className="h-5 w-0.5 rounded-full bg-[var(--color-accent-fg)]" />
                  </div>

                  {/* Playhead */}
                  <div
                    className="pointer-events-none absolute inset-y-0 z-20 w-0.5 bg-white shadow"
                    style={{ left: `${headPct}%` }}
                  />
                </div>

                {/* Transport + Set In / Set Out */}
                <div className="flex flex-wrap items-center justify-between gap-1.5">
                  <div className="flex items-center gap-1">
                    <button
                      type="button"
                      disabled={!mediaSrc}
                      onClick={togglePlay}
                      aria-label={playing ? t("trim.panel.pause") : t("trim.panel.play")}
                      className="md3-press flex items-center gap-1 rounded-full bg-[var(--color-accent)] px-2.5 py-1 text-[11px] font-medium text-[var(--color-accent-fg)] disabled:opacity-40"
                    >
                      {playing ? <Pause size={11} /> : <Play size={11} />}
                      {playing ? t("trim.panel.pause") : t("trim.panel.play")}
                    </button>
                    <button
                      type="button"
                      disabled={!mediaSrc}
                      title={t("trim.panel.preview_start")}
                      onClick={() =>
                        playSegment(range.start, Math.min(range.end, range.start + 2))
                      }
                      className="md3-press rounded border border-[var(--color-border)] p-1 text-[var(--color-muted)] hover:border-[var(--color-accent)] hover:text-[var(--color-fg)] disabled:opacity-40"
                    >
                      <SkipBack size={12} />
                    </button>
                    <button
                      type="button"
                      disabled={!mediaSrc}
                      title={t("trim.panel.preview_end")}
                      onClick={() =>
                        playSegment(Math.max(range.start, range.end - 2), range.end)
                      }
                      className="md3-press rounded border border-[var(--color-border)] p-1 text-[var(--color-muted)] hover:border-[var(--color-accent)] hover:text-[var(--color-fg)] disabled:opacity-40"
                    >
                      <SkipForward size={12} />
                    </button>
                  </div>

                  <div className="flex items-center gap-1">
                    <button
                      type="button"
                      onClick={setInAtHead}
                      title={t("trim.panel.set_in_hint")}
                      className="md3-press rounded border border-[var(--color-border)] px-2 py-0.5 text-[10px] font-medium hover:border-[var(--color-accent)]"
                    >
                      {t("trim.panel.set_in")}
                    </button>
                    <button
                      type="button"
                      onClick={setOutAtHead}
                      title={t("trim.panel.set_out_hint")}
                      className="md3-press rounded border border-[var(--color-border)] px-2 py-0.5 text-[10px] font-medium hover:border-[var(--color-accent)]"
                    >
                      {t("trim.panel.set_out")}
                    </button>
                  </div>
                </div>

                {/* Numeric Start / End + kept length */}
                <div className="flex items-center justify-between gap-2 text-[11px]">
                  <label className="flex items-center gap-1.5">
                    <span className="text-[var(--color-muted)]">{t("trim.start")}</span>
                    <input
                      aria-label={t("trim.start")}
                      value={startDraft ?? fmtPrecise(range.start, withHours)}
                      onChange={(e) => setStartDraft(e.target.value)}
                      onBlur={(e) => commitStart(e.target.value)}
                      onKeyDown={(e) => {
                        if (e.key === "Enter") commitStart(e.currentTarget.value);
                      }}
                      className="w-16 rounded border border-[var(--color-border)] bg-[var(--color-bg)] px-1.5 py-0.5 text-center font-[var(--font-mono)] text-[11px] tabular-nums outline-none focus:border-[var(--color-accent)]"
                    />
                  </label>
                  <span className="text-[11px] font-medium tabular-nums text-[var(--color-accent)]">
                    {t("trim.result_len", { d: fmtPrecise(keptLen, withHours) })}
                  </span>
                  <label className="flex items-center gap-1.5">
                    <span className="text-[var(--color-muted)]">{t("trim.end")}</span>
                    <input
                      aria-label={t("trim.end")}
                      value={endDraft ?? fmtPrecise(range.end, withHours)}
                      onChange={(e) => setEndDraft(e.target.value)}
                      onBlur={(e) => commitEnd(e.target.value)}
                      onKeyDown={(e) => {
                        if (e.key === "Enter") commitEnd(e.currentTarget.value);
                      }}
                      className="w-16 rounded border border-[var(--color-border)] bg-[var(--color-bg)] px-1.5 py-0.5 text-center font-[var(--font-mono)] text-[11px] tabular-nums outline-none focus:border-[var(--color-accent)]"
                    />
                  </label>
                </div>
              </div>

              {/* Cut mode: Lossless vs Frame-accurate */}
              <div className="flex gap-1.5">
                <button
                  type="button"
                  onClick={() => setLossless(true)}
                  className={
                    "flex-1 rounded-lg border px-2.5 py-1.5 text-left transition-colors " +
                    (lossless
                      ? "border-[var(--color-accent)] bg-[var(--color-accent)]/15"
                      : "border-[var(--color-border)] hover:bg-[var(--color-surface)]")
                  }
                >
                  <div className="text-[11px] font-medium">{t("trim.lossless_fast")}</div>
                  <div className="text-[10px] text-[var(--color-muted)]">
                    {t("trim.c_copy_keyframe_snapped")}
                  </div>
                </button>
                <button
                  type="button"
                  onClick={() => setLossless(false)}
                  className={
                    "flex-1 rounded-lg border px-2.5 py-1.5 text-left transition-colors " +
                    (!lossless
                      ? "border-[var(--color-accent)] bg-[var(--color-accent)]/15"
                      : "border-[var(--color-border)] hover:bg-[var(--color-surface)]")
                  }
                >
                  <div className="text-[11px] font-medium">{t("trim.frame_accurate")}</div>
                  <div className="text-[10px] text-[var(--color-muted)]">
                    {t("trim.re_encode_exact_cut")}
                  </div>
                </button>
              </div>

              {/* Save buttons */}
              <div className="flex gap-1.5">
                <button
                  type="button"
                  disabled={!!applying || range.end <= range.start}
                  onClick={() => void applyTrim(false)}
                  className="md3-press flex flex-1 items-center justify-center gap-2 rounded-lg bg-[var(--color-accent)] px-3 py-2 text-[12px] font-semibold text-[var(--color-accent-fg)] disabled:opacity-40"
                >
                  {applying === "trim" ? (
                    <Loader2 size={14} className="animate-spin" />
                  ) : (
                    <Scissors size={14} />
                  )}
                  {applying === "trim" ? t("trim.trimming") : t("trim.trim_save")}
                </button>
                {preview.is_video && (
                  <button
                    type="button"
                    disabled={!!applying || range.end <= range.start}
                    onClick={() => void applyTrim(true)}
                    title={t("trim.panel.audio_only_hint")}
                    className="md3-press flex shrink-0 items-center justify-center gap-1.5 rounded-lg border border-[var(--color-border)] bg-[var(--color-surface)] px-3 py-2 text-[12px] font-medium text-[var(--color-fg)] hover:border-[var(--color-accent)] disabled:opacity-40"
                  >
                    {applying === "audio" ? (
                      <Loader2 size={14} className="animate-spin" />
                    ) : (
                      <Music size={14} className="text-[var(--color-accent)]" />
                    )}
                    {applying === "audio"
                      ? t("trim.panel.extracting_audio")
                      : t("trim.panel.audio_only")}
                  </button>
                )}
              </div>
            </>
          )}

          {error && (
            <div className="rounded-lg border border-rose-500/40 bg-rose-500/10 px-3 py-2 text-[11px] text-rose-400">
              {error}
            </div>
          )}
          {done && (
            <div className="md3-banner-in flex items-center gap-2 rounded-lg border border-emerald-500/40 bg-emerald-500/10 px-3 py-2 text-[11px] text-emerald-400">
              <Check size={13} /> <InlineMd text={t("trim.saved", { name: done })} />
            </div>
          )}

          <p className="text-[10px] text-[var(--color-muted)]">{t("trim.panel.shortcuts")}</p>
        </>
      )}
    </div>
  );
}
