import { useEffect, useState } from "react";
import { Download, Loader2, Minus, Plus, Repeat } from "lucide-react";
import { t, useT, type MessageKey } from "../lib/i18n";
import {
  DEFAULT_LOOP_BARS,
  EXPORT_FORMATS,
  REPORT_KINDS,
  exportBlock,
  exportRequest,
  formatBlock,
  loopSpan,
  loopStarts,
  musicErrorText,
  musicExport,
  musicExportInfo,
  musicLoopGrid,
  type ExportFormat,
  type ExportInfo,
  type ExportResult,
  type LoopGrid,
  type ReportKind,
  type Similarity,
} from "../lib/music";

const chip = (on: boolean) =>
  "rounded-full border px-2 py-0.5 text-[11px] disabled:opacity-40 " +
  (on ? "border-[var(--color-accent)] text-[var(--color-accent)]" : "border-[var(--color-border)] text-[var(--color-muted)]");

/**
 * Export of one variant: WAV/M4A/MP3, an optional seamless loop on bar
 * boundaries (WAV only), the receipt as JSON (+ HTML/PDF). Nothing runs until
 * the Export button; measuring the bar grid runs on its own button. The Rust
 * gate decides whether a variant may be exported — a blocked variant shows a
 * disabled button with the reason.
 */
export function MusicExport({
  jobId,
  variant,
  mode,
  similarity,
}: {
  jobId: string;
  variant: number;
  mode: string;
  similarity: Similarity | null | undefined;
}) {
  useT();
  const block = exportBlock(mode, similarity);
  const [open, setOpen] = useState(false);
  const [info, setInfo] = useState<ExportInfo | null>(null);
  const [format, setFormat] = useState<ExportFormat>("wav");
  const [report, setReport] = useState<ReportKind>("none");
  const [limiter, setLimiter] = useState(true);
  const [loopOn, setLoopOn] = useState(false);
  const [bars, setBars] = useState(8);
  const [startBar, setStartBar] = useState(0);
  const [grid, setGrid] = useState<LoopGrid | null>(null);
  const [measuring, setMeasuring] = useState(false);
  const [busy, setBusy] = useState(false);
  const [result, setResult] = useState<ExportResult | null>(null);
  const [error, setError] = useState("");

  useEffect(() => {
    if (!open || info) return;
    musicExportInfo()
      .then(setInfo)
      .catch(() => undefined);
  }, [open, info]);

  if (block) {
    return (
      <>
        <button
          type="button"
          className="self-start rounded-md border border-[var(--color-border)] px-2 py-0.5 text-[11px] disabled:opacity-50"
          disabled
          title={t(block)}
          data-testid="music-export"
        >
          {t("music.export.button")}
        </button>
        <div className="text-[10px] text-[var(--color-muted)]" data-testid="music-export-reason">
          {t(block)}
        </div>
      </>
    );
  }

  if (!open) {
    return (
      <button
        type="button"
        className="flex items-center gap-1 self-start rounded-md border border-[var(--color-border)] px-2 py-0.5 text-[11px]"
        onClick={() => setOpen(true)}
        data-testid="music-export"
      >
        <Download size={11} />
        {t("music.export.button")}
      </button>
    );
  }

  const starts = loopStarts(grid, bars);
  const start = Math.min(startBar, Math.max(0, starts - 1));
  const span = loopOn && grid && starts > 0 ? loopSpan(grid, bars, start) : null;
  const effFormat: ExportFormat = loopOn ? "wav" : format;
  const fmtBlock = formatBlock(effFormat, info, loopOn);
  const loopReady = !loopOn || (grid != null && starts > 0);

  const measure = () => {
    setMeasuring(true);
    setError("");
    musicLoopGrid(jobId, variant)
      .then(setGrid)
      .catch((e) => setError(musicErrorText(String(e))))
      .finally(() => setMeasuring(false));
  };

  const run = () => {
    if (busy || fmtBlock || !loopReady) return;
    setBusy(true);
    setError("");
    setResult(null);
    musicExport(exportRequest(jobId, variant, effFormat, loopOn ? { bars, startBar: start } : null, report, limiter))
      .then(setResult)
      .catch((e) => setError(musicErrorText(String(e))))
      .finally(() => setBusy(false));
  };

  return (
    <div className="flex flex-col gap-1.5 rounded-md border border-[var(--color-border)] p-1.5 text-[11px]" data-testid="music-export-menu">
      <div className="flex flex-wrap gap-1" role="radiogroup" aria-label={t("music.export.format")}>
        {EXPORT_FORMATS.map((f) => {
          const why = formatBlock(f, info, loopOn);
          return (
            <button
              key={f}
              type="button"
              role="radio"
              aria-checked={effFormat === f}
              className={chip(effFormat === f)}
              disabled={!!why}
              title={why ? t(why) : undefined}
              onClick={() => setFormat(f)}
              data-testid={`music-export-format-${f}`}
            >
              {f.toUpperCase()}
            </button>
          );
        })}
      </div>
      {info && !info.mp3 && !loopOn && (
        <div className="text-[10px] text-[var(--color-muted)]" data-testid="music-export-mp3-note">
          {t(info.ffmpeg ? "music.err.no_lame" : "music.err.no_ffmpeg")}
        </div>
      )}

      <label className="flex items-center gap-1.5">
        <input type="checkbox" checked={loopOn} onChange={(e) => setLoopOn(e.target.checked)} data-testid="music-loop-toggle" />
        <Repeat size={11} />
        {t("music.export.loop")}
      </label>
      {loopOn && (
        <div className="flex flex-col gap-1 pl-4" data-testid="music-loop">
          <div className="text-[10px] text-[var(--color-muted)]">{t("music.export.loop_note")}</div>
          <div className="flex flex-wrap gap-1" role="radiogroup" aria-label={t("music.export.loop")}>
            {(info?.loop_bars ?? DEFAULT_LOOP_BARS).map((b) => (
              <button
                key={b}
                type="button"
                role="radio"
                aria-checked={bars === b}
                className={chip(bars === b)}
                onClick={() => setBars(b)}
                data-testid={`music-loop-bars-${b}`}
              >
                {t("music.export.loop_bars", { n: b })}
              </button>
            ))}
          </div>
          {!grid ? (
            <button
              type="button"
              className="flex items-center gap-1 self-start rounded-md border border-[var(--color-border)] px-2 py-0.5 disabled:opacity-50"
              onClick={measure}
              disabled={measuring}
              data-testid="music-loop-measure"
            >
              {measuring && <Loader2 size={11} className="animate-spin" />}
              {measuring ? t("music.export.loop_measuring") : t("music.export.loop_measure")}
            </button>
          ) : starts === 0 ? (
            <div className="text-amber-600" data-testid="music-loop-none">
              {t("music.export.loop_none")}
            </div>
          ) : (
            <>
              <div className="flex items-center gap-1.5">
                <button
                  type="button"
                  className="rounded border border-[var(--color-border)] p-0.5 disabled:opacity-40"
                  disabled={start <= 0}
                  onClick={() => setStartBar(start - 1)}
                  aria-label={t("music.export.loop_earlier")}
                  data-testid="music-loop-earlier"
                >
                  <Minus size={10} />
                </button>
                <span data-testid="music-loop-start">{t("music.export.loop_start", { n: start + 1, total: starts })}</span>
                <button
                  type="button"
                  className="rounded border border-[var(--color-border)] p-0.5 disabled:opacity-40"
                  disabled={start >= starts - 1}
                  onClick={() => setStartBar(start + 1)}
                  aria-label={t("music.export.loop_later")}
                  data-testid="music-loop-later"
                >
                  <Plus size={10} />
                </button>
                <span className="text-[10px] text-[var(--color-muted)]">{Math.round(grid.bpm * 10) / 10} BPM</span>
              </div>
              <div className="relative h-3 overflow-hidden rounded bg-[var(--color-border)]/40" aria-hidden="true" data-testid="music-loop-grid">
                {grid.bars_s.map((s, i) => (
                  <div
                    key={i}
                    className="absolute top-0 h-full w-px bg-[var(--color-muted)]/50"
                    style={{ left: `${(s / grid.duration_s) * 100}%` }}
                  />
                ))}
                {span && (
                  <div
                    className="absolute top-0 h-full bg-[var(--color-accent)]/40"
                    style={{ left: `${span.left}%`, width: `${span.width}%` }}
                    data-testid="music-loop-span"
                  />
                )}
              </div>
            </>
          )}
        </div>
      )}

      <label className="flex items-center gap-1.5">
        <span className="text-[var(--color-muted)]">{t("music.export.report")}</span>
        <select
          className="rounded border border-[var(--color-border)] bg-transparent px-1 py-0.5 text-[11px]"
          value={report}
          onChange={(e) => setReport(e.target.value as ReportKind)}
          data-testid="music-export-report"
        >
          {REPORT_KINDS.map((r) => (
            <option key={r} value={r}>
              {t(`music.export.report_${r}` as MessageKey)}
            </option>
          ))}
        </select>
      </label>
      <label className="flex items-center gap-1.5" title={t("music.export.limiter_hint")}>
        <input
          type="checkbox"
          checked={limiter}
          onChange={(e) => setLimiter(e.target.checked)}
          data-testid="music-export-limiter"
        />
        <span>{t("music.export.limiter")}</span>
      </label>
      <div className="text-[10px] text-[var(--color-muted)]">
        {t(limiter ? "music.export.loudness_note_limiter" : "music.export.loudness_note", {
          lufs: info?.target_lufs ?? -14,
          peak: info?.ceiling_dbtp ?? -1,
        })}
      </div>
      <button
        type="button"
        className="flex items-center gap-1 self-start rounded-md bg-[var(--color-accent)] px-2 py-0.5 text-[var(--color-accent-fg)] disabled:opacity-50"
        onClick={run}
        disabled={busy || !!fmtBlock || !loopReady}
        data-testid="music-export-run"
      >
        {busy && <Loader2 size={11} className="animate-spin" />}
        {busy ? t("music.export.running") : t("music.export.run")}
      </button>
      {result && (
        <div className="break-all text-[10px]" data-testid="music-export-result">
          {t("music.export.done", {
            file: result.file,
            lufs: result.achieved_lufs != null ? result.achieved_lufs.toFixed(1) : "—",
          })}
          {result.report_error && <div className="text-amber-600">{result.report_error}</div>}
        </div>
      )}
      {error && (
        <div className="text-[10px] text-red-500" data-testid="music-export-error">
          {error}
        </div>
      )}
    </div>
  );
}
