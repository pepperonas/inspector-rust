import { useCallback, useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { CheckCircle2, Loader2, QrCode, RefreshCw, KeyRound } from "lucide-react";
import { drawQr } from "../lib/qr";
import {
  adbPairCancel,
  adbPairCode,
  adbPairQrStart,
  adbMdnsOk,
  codeValid,
  normaliseCode,
  pairErrorText,
  targetValid,
  EVENT_PAIR,
  PHASE_KEYS,
  type PairProgress,
  type QrCredentials,
} from "../lib/adb-pair";
import { t, useT } from "../lib/i18n";

/**
 * Pair a phone without a cable. The QR is the main way (Android 11+,
 * Developer options → Wireless debugging → "Pair device with QR code"); the
 * six-digit code is the fallback for phones whose scanner refuses, or when
 * the QR flow is not offered. Progress comes from `adb-pair-progress`.
 */
export function AdbPairView({ onPaired }: { onPaired: (serial: string) => void }) {
  useT();
  const [mode, setMode] = useState<"qr" | "code">("qr");
  const [creds, setCreds] = useState<QrCredentials | null>(null);
  const [progress, setProgress] = useState<PairProgress | null>(null);
  const [startErr, setStartErr] = useState<string | null>(null);
  const [mdns, setMdns] = useState<boolean | null>(null);
  const [code, setCode] = useState("");
  const [target, setTarget] = useState("");
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const doneRef = useRef(false);
  const onPairedRef = useRef(onPaired);
  useEffect(() => {
    onPairedRef.current = onPaired;
  }, [onPaired]);

  useEffect(() => {
    let off: (() => void) | undefined;
    let alive = true;
    void listen<PairProgress>(EVENT_PAIR, (e) => {
      if (!alive) return;
      setProgress(e.payload);
      if (e.payload.phase === "done" && e.payload.device) {
        doneRef.current = true;
        const serial = e.payload.device.serial;
        window.setTimeout(() => onPairedRef.current(serial), 900);
      }
    }).then((u) => {
      if (alive) off = u;
      else u();
    });
    void adbMdnsOk()
      .then((ok) => alive && setMdns(ok))
      .catch(() => alive && setMdns(false));
    return () => {
      alive = false;
      off?.();
      // Leaving the view ends a pairing that is still waiting.
      if (!doneRef.current) void adbPairCancel().catch(() => undefined);
    };
  }, []);

  const startQr = useCallback(() => {
    setStartErr(null);
    setProgress(null);
    adbPairQrStart()
      .then(setCreds)
      .catch((e) => setStartErr(String(e)));
  }, []);

  useEffect(() => {
    if (mode === "qr") startQr();
    else void adbPairCancel().catch(() => undefined);
  }, [mode, startQr]);

  useEffect(() => {
    if (mode === "qr" && creds && canvasRef.current) {
      drawQr(canvasRef.current, creds.payload, 5);
    }
  }, [mode, creds]);

  const submitCode = () => {
    if (!codeValid(code) || !targetValid(target)) return;
    setStartErr(null);
    setProgress(null);
    adbPairCode(normaliseCode(code), target.trim()).catch((e) => setStartErr(String(e)));
  };

  const phase = progress?.phase;
  const busy = phase === "pairing" || phase === "connecting";
  const failed = phase === "failed" || startErr !== null;

  return (
    <div className="flex flex-col gap-3" data-testid="adb-pair">
      <div className="flex items-center gap-1">
        {(["qr", "code"] as const).map((m) => (
          <button
            key={m}
            type="button"
            onClick={() => setMode(m)}
            className={
              "flex items-center gap-1 rounded-full px-2.5 py-0.5 text-[11px] transition-colors " +
              (mode === m
                ? "bg-[var(--color-accent)] font-medium text-[var(--color-accent-fg)]"
                : "border border-[var(--color-border)] text-[var(--color-muted)] hover:text-[var(--color-fg)]")
            }
          >
            {m === "qr" ? <QrCode size={11} /> : <KeyRound size={11} />}
            {m === "qr" ? t("adbpair.mode_qr") : t("adbpair.mode_code")}
          </button>
        ))}
      </div>

      {mdns === false && (
        <p className="rounded-lg border border-[var(--color-border)] p-2 text-[11px] leading-snug text-amber-500">
          {t("adbpair.no_mdns")}
        </p>
      )}

      {mode === "qr" ? (
        <div className="flex gap-3">
          <div className="flex shrink-0 flex-col items-center gap-1.5">
            <div className="relative">
              {creds ? (
                <canvas
                  ref={canvasRef}
                  className="rounded-lg bg-white transition-opacity"
                  style={{ width: 150, height: 150, imageRendering: "pixelated", opacity: busy || phase === "done" ? 0.25 : 1 }}
                  aria-label={t("adbpair.qr_label")}
                />
              ) : (
                <div className="rounded-lg border border-[var(--color-border)]" style={{ width: 150, height: 150 }} />
              )}
              {(busy || phase === "done") && (
                <div className="absolute inset-0 flex items-center justify-center">
                  {phase === "done" ? (
                    <CheckCircle2 size={44} className="text-emerald-500" />
                  ) : (
                    <Loader2 size={36} className="animate-spin text-[var(--color-accent)]" />
                  )}
                </div>
              )}
            </div>
            <button
              type="button"
              onClick={startQr}
              className="flex items-center gap-1 text-[10px] text-[var(--color-muted)] hover:text-[var(--color-fg)]"
            >
              <RefreshCw size={10} /> {t("adbpair.new_qr")}
            </button>
          </div>
          <ol className="flex list-decimal flex-col gap-1.5 pl-4 text-[11px] leading-snug">
            <li>{t("adbpair.step_same_wifi")}</li>
            <li>{t("adbpair.step_open")}</li>
            <li>{t("adbpair.step_scan")}</li>
          </ol>
        </div>
      ) : (
        <div className="flex flex-col gap-2">
          <ol className="flex list-decimal flex-col gap-1 pl-4 text-[11px] leading-snug">
            <li>{t("adbpair.code_step_open")}</li>
            <li>{t("adbpair.code_step_enter")}</li>
          </ol>
          <div className="flex items-end gap-1.5">
            <label className="flex flex-col gap-0.5 text-[10px] text-[var(--color-muted)]">
              {t("adbpair.code")}
              <input
                value={code}
                onChange={(e) => setCode(e.target.value)}
                onKeyDown={(e) => {
                  e.stopPropagation();
                  if (e.key === "Enter") submitCode();
                }}
                inputMode="numeric"
                placeholder="250909"
                className="rounded border border-[var(--color-border)] bg-[var(--color-bg)] px-2 py-1 font-[var(--font-mono)] text-[12px] text-[var(--color-fg)]"
                style={{ width: 96, letterSpacing: "0.12em" }}
              />
            </label>
            <label className="flex flex-1 flex-col gap-0.5 text-[10px] text-[var(--color-muted)]">
              {t("adbpair.target")}
              <input
                value={target}
                onChange={(e) => setTarget(e.target.value)}
                onKeyDown={(e) => {
                  e.stopPropagation();
                  if (e.key === "Enter") submitCode();
                }}
                placeholder={t("adbpair.target_placeholder")}
                className={
                  "w-full rounded border bg-[var(--color-bg)] px-2 py-1 font-[var(--font-mono)] text-[12px] text-[var(--color-fg)] " +
                  (targetValid(target) ? "border-[var(--color-border)]" : "border-red-400")
                }
              />
            </label>
            <button
              type="button"
              disabled={!codeValid(code) || !targetValid(target) || busy}
              onClick={submitCode}
              className="rounded-md bg-[var(--color-accent)] px-2.5 py-1 text-[11px] font-medium text-[var(--color-accent-fg)] disabled:opacity-40"
            >
              {t("adbpair.pair")}
            </button>
          </div>
        </div>
      )}

      <p
        className={
          "text-[11px] " +
          (failed ? "text-red-500" : phase === "done" ? "text-emerald-500" : "text-[var(--color-muted)]")
        }
        role="status"
      >
        {startErr
          ? pairErrorText(startErr)
          : progress
            ? progress.phase === "failed"
              ? pairErrorText(progress.error)
              : progress.phase === "done" && progress.device
                ? t("adbpair.paired_with", { model: progress.device.model })
                : t(PHASE_KEYS[progress.phase])
            : mode === "qr"
              ? t("adbpair.phase.waiting")
              : ""}
      </p>
      {phase === "failed" && mode === "qr" && (
        <button
          type="button"
          onClick={startQr}
          className="self-start rounded-md border border-[var(--color-border)] px-2.5 py-1 text-[11px] hover:text-[var(--color-accent)]"
        >
          {t("adbpair.try_again")}
        </button>
      )}
    </div>
  );
}
