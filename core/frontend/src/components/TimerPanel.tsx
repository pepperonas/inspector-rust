/**
 * `timer` / `alarm` (`wecker`, `countdown`) — shown while typed. Top: what the
 * typed argument means (the moment, how far away, the name) or why it can't
 * be read. Below: every running timer and alarm with a live countdown and a
 * cancel button. Enter in the search field sets it (App dispatch).
 */
import { useEffect, useState } from "react";
import { AlarmClock, Timer, X } from "lucide-react";
import { listen } from "@tauri-apps/api/event";
import { cancelTimer, listTimers, type TimerView } from "../lib/ipc";
import { formatCountdown, formatSpan, parseAlarm, parseTimer } from "../lib/alarm-parse";
import { clockText, whenText } from "../lib/timer-view";
import { useT } from "../lib/i18n";

export function TimerPanel({ kind, arg }: { kind: "timer" | "alarm"; arg: string }) {
  const t = useT();
  const [now, setNow] = useState(() => Date.now());
  const [timers, setTimers] = useState<TimerView[] | null>(null);

  useEffect(() => {
    const id = window.setInterval(() => setNow(Date.now()), 1000);
    return () => window.clearInterval(id);
  }, []);

  useEffect(() => {
    let alive = true;
    let off: (() => void) | undefined;
    const load = () =>
      void listTimers()
        .then((v) => alive && setTimers(v))
        .catch(() => alive && setTimers([]));
    load();
    void listen("timers-changed", load)
      .then((u) => {
        if (alive) off = u;
        else u();
      })
      .catch(() => undefined);
    return () => {
      alive = false;
      off?.();
    };
  }, []);

  const nowDate = new Date(now);
  const Icon = kind === "alarm" ? AlarmClock : Timer;

  let preview: { big: string; sub: string; label: string } | null = null;
  let error: string | null = null;
  if (arg) {
    if (kind === "alarm") {
      const r = parseAlarm(arg, nowDate);
      if (r.ok) {
        preview = {
          big: clockText(r.firesAt),
          sub: `${whenText(r.firesAt, nowDate)} · ${t("tm.in", { span: formatSpan(r.firesAt - now) })}`,
          label: r.label,
        };
      } else {
        error = t(`tm.err.${r.reason}` as "tm.err.time");
      }
    } else {
      const r = parseTimer(arg);
      if (r) {
        preview = {
          big: formatCountdown(r.seconds * 1000),
          sub: t("tm.rings_at", { time: clockText(now + r.seconds * 1000) }),
          label: r.label,
        };
      } else {
        error = t("tm.err.timer");
      }
    }
  }

  return (
    <div className="flex h-full flex-col gap-4 overflow-y-auto p-5" data-testid="timer-panel">
      <div className="flex items-center gap-1.5 text-[11px] uppercase tracking-[0.14em] text-[var(--color-muted)]">
        <Icon size={13} /> {kind === "alarm" ? t("tm.title_alarm") : t("tm.title_timer")}
      </div>

      {preview ? (
        <div className="flex flex-col items-center gap-1.5 py-2 text-center" data-testid="timer-preview">
          <div
            className="font-mono text-[52px] font-bold leading-none text-[var(--color-fg)]"
            style={{ fontVariantNumeric: "tabular-nums" }}
          >
            {preview.big}
          </div>
          <div className="text-[13px] text-[var(--color-fg)]">{preview.sub}</div>
          {preview.label && <div className="text-[13px] font-medium text-[var(--color-accent)]">{preview.label}</div>}
          <div className="pt-1 text-[11px] text-[var(--color-muted)]">{t("tm.enter")}</div>
        </div>
      ) : error ? (
        <p className="rounded-lg border border-[var(--color-border)] p-3 text-[13px] text-amber-500" role="status">
          {error}
        </p>
      ) : (
        <p className="text-[12px] leading-relaxed text-[var(--color-muted)]">
          {kind === "alarm" ? t("tm.hint_alarm") : t("tm.hint_timer")}
        </p>
      )}

      <div className="flex flex-col gap-1.5">
        <div className="text-[11px] uppercase tracking-[0.14em] text-[var(--color-muted)]">{t("tm.running")}</div>
        {timers && timers.length === 0 && (
          <p className="text-[12px] text-[var(--color-muted)]">{t("tm.none")}</p>
        )}
        {timers?.map((tm) => (
          <div
            key={tm.id}
            className="flex items-center gap-3 rounded-lg border border-[var(--color-border)] px-3 py-2"
            data-testid="timer-row"
          >
            <div className="min-w-0 flex-1">
              <div className="truncate text-[13px] text-[var(--color-fg)]">{tm.label}</div>
              <div className="text-[11px] text-[var(--color-muted)]">{whenText(tm.fires_at_ms, nowDate)}</div>
            </div>
            <div
              className="font-mono text-[15px] text-[var(--color-fg)]"
              style={{ fontVariantNumeric: "tabular-nums" }}
            >
              {formatCountdown(tm.fires_at_ms - now)}
            </div>
            <button
              type="button"
              aria-label={t("tm.cancel", { label: tm.label })}
              title={t("tm.cancel", { label: tm.label })}
              onClick={() => void cancelTimer(tm.id).catch(() => undefined)}
              className="md3-press rounded-full p-1 text-[var(--color-muted)] hover:text-red-500"
            >
              <X size={14} />
            </button>
          </div>
        ))}
      </div>
    </div>
  );
}
