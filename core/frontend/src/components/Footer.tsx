import { lazy, Suspense, useEffect, useRef, useState } from "react";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { ChevronUp, Coffee, Folder, HardDrive, MonitorUp, Moon } from "lucide-react";
import { IS_MAC } from "../lib/platform";
import {
  foreignCauses,
  indicatorTicks,
  sleepIndicator,
  wakeOptions,
  type SleepKind,
  type WakeMode,
} from "../lib/sleep-indicator";
import { formatSleepCountdown } from "../lib/sleep-status";
import type { FinderContext, FreeSpace, SleepStatus } from "../lib/ipc";
import type { AudioRouteView } from "../lib/audio-route";
import { contextTitle, selectionLabel, shortDir } from "../lib/finder-context";
// Lazy (v0.204.0): the App chunk sits at its 400-KB start-up budget; the
// menu loads from the local asset protocol in a few ms after mount.
const AudioMenu = lazy(() => import("./AudioMenu").then((m) => ({ default: m.AudioMenu })));
// Same for the sleep menu (v0.294.1): only the popover is lazy, the button
// stays in the footer so the state is visible from the first frame.
const SleepMenu = lazy(() => import("./SleepMenu").then((m) => ({ default: m.SleepMenu })));
import { formatBytesDecimal, freeSpaceLevel, freeSpaceTitle } from "../lib/free-space";
import { useT } from "../lib/i18n";

interface Props {
  /** App version, e.g. "0.2.6". Rendered as `v0.2.6` next to the counter
   *  when provided. Optional so unit tests don't need a Tauri context. */
  version?: string;
  /** Wakelock state — when `true`, a tiny red LED dot pulses next to
   *  the shortcut hints as a visual confirmation that the cursor
   *  jiggler is running. Optional so unit tests + cold popup mounts
   *  don't need to know the state. */
  wakelockActive?: boolean;
  /** Number of in-flight timers (v0.39.0+). When > 0, a small `⏰ N`
   *  badge surfaces in the footer to remind the user a timer is
   *  ticking. */
  activeTimerCount?: number;
  /** Timesheet tracking state — when active, a pulsing dot + REC badge
   *  surfaces (amber while idle-paused, green while recording). */
  trackingActive?: boolean;
  trackingPaused?: boolean;
  /** A live dictation is recording (`transcribe --start`) — red mic light, so
   *  the microphone never records unseen while the popup is closed. */
  dictating?: boolean;
  /** System sleep status (macOS, v0.114.0) — is something OTHER than us
   *  holding the machine awake, and for how long? Distinct from
   *  `wakelockActive`, which is Inspector's OWN wakelock: with IR's wakelock
   *  on, this indicator consequently shows ∞ — the two coexist on purpose
   *  (one is "what I asked for", the other "what the system is doing"). */
  sleepStatus?: SleepStatus | null;
  /** Dark wake (v0.116.0): system awake while the DISPLAY may sleep — the
   *  remote-reachability mode. `onDarkWakeToggle` makes the ☾ clickable;
   *  without the handler the button isn't rendered (unit tests / cold
   *  mounts). Coexists with `wakelockActive` (the FULL wakelock's red LED)
   *  on purpose — they are two modes of one backend, never shown both. */
  darkWake?: boolean;
  /** Picking a mode in the sleep menu sets the own wakelock to it. */
  onWakeMode?: (next: WakeMode) => void;
  /** Free space on the home disk (v0.195.0) — always shown when known. */
  freeSpace?: FreeSpace | null;
  /** Working folder + selection of the front Finder window (v0.202.0) —
   *  what touch/echo/mkdir/terminal/daisy act on. Click reveals it. */
  finderContext?: FinderContext | null;
  onRevealFolder?: (dir: string) => void;
  /** Audio output switch (v0.204.0) — first item of the top row, before
   *  the dark toggle. Rendered only with a view + handlers. */
  audio?: {
    view: AudioRouteView;
    onSelect: (id: string) => void;
    onToggleBoom: () => void;
    onOpen?: () => void;
  } | null;
}

export function Footer({
  version,
  wakelockActive,
  activeTimerCount,
  trackingActive,
  trackingPaused,
  dictating,
  sleepStatus,
  darkWake,
  onWakeMode,
  freeSpace,
  finderContext,
  onRevealFolder,
  audio,
}: Props) {
  const t = useT();
  // OCR + Screenshot are the most-hidden global shortcuts — they fire
  // from anywhere on the system without needing the popup open.
  // Surfaced in the footer so users discover them without having to dig
  // into the tray menu or Settings → Keyboard shortcuts.
  const ocrKey = IS_MAC ? "⌃⇧O" : "Ctrl+⇧+O";
  const screenshotKey = IS_MAC ? "⌃⇧S" : "Ctrl+⇧+S";
  const colorKey = IS_MAC ? "⌃⇧C" : "Ctrl+⇧+C";
  return (
    // Two fixed rows (v0.203.0). Top: status + global shortcuts, free space
    // on the right. Bottom: the Finder working folder on the left, the
    // version on the right. The ⏎ Paste / Esc Close hints and the 1/N
    // counter are gone — Enter, Esc and the arrows work as before.
    <div className="flex flex-col gap-y-0.5 border-t border-[var(--color-border)] px-4 py-1 text-[11px] text-[var(--color-muted)]">
      <div data-testid="footer-row-top" className="flex min-h-6 flex-wrap items-center justify-between gap-x-3 gap-y-1">
        <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
          {audio && (
            <Suspense fallback={null}>
              <AudioMenu
                view={audio.view}
                onSelect={audio.onSelect}
                onToggleBoom={audio.onToggleBoom}
                onOpen={audio.onOpen}
              />
            </Suspense>
          )}
          <SleepControl
            status={sleepStatus ?? null}
            own={wakelockActive ? "full" : darkWake ? "dark" : "off"}
            onWakeMode={onWakeMode}
          />
          {dictating && <DictationLed />}
          {trackingActive && <TrackingLed paused={!!trackingPaused} />}
          {activeTimerCount != null && activeTimerCount > 0 && (
            <TimerBadge count={activeTimerCount} />
          )}
          <Hint k={ocrKey} label={t("footer.ocr")} />
          <Hint k={screenshotKey} label={t("footer.shot")} />
          <Hint k={colorKey} label={t("footer.color")} />
        </div>
        {freeSpace && <FreeSpaceBadge space={freeSpace} />}
      </div>
      <div data-testid="footer-row-bottom" className="flex min-h-5 items-center justify-between gap-x-3">
        {/* flex-1: the path may use all the room up to the version; it only
            truncates when the row is actually too narrow. */}
        <div className="flex min-w-0 flex-1">
          {finderContext && <FinderChip ctx={finderContext} onReveal={onRevealFolder} />}
        </div>
        {/* Version sits at the FAR right of the bottom row — the fixed anchor. */}
        {version && (
          <span title={t("footer.version")} className="shrink-0 font-[var(--font-mono)]">
            v{version}
          </span>
        )}
      </div>
    </div>
  );
}

/** Free disk space (v0.195.0): neutral while there's room, amber under
 *  20 GB / 10 %, red under 5 GB / 2 %. Tooltip uses System Settings' wording. */
function FreeSpaceBadge({ space }: { space: FreeSpace }) {
  const t = useT();
  const level = freeSpaceLevel(space.available, space.total);
  const color =
    level === "crit" ? "text-red-500" : level === "warn" ? "text-amber-500" : "";
  return (
    <span
      data-testid="free-space"
      data-level={level}
      title={freeSpaceTitle(space.name, space.available, space.total)}
      className={`flex items-center gap-1 font-[var(--font-mono)] ${color}`}
    >
      <HardDrive size={11} aria-hidden />
      {t("freespace.free", { size: formatBytesDecimal(space.available) })}
    </span>
  );
}

/** The working folder of touch/echo/mkdir/terminal/daisy + the selection. */
function FinderChip({ ctx, onReveal }: { ctx: FinderContext; onReveal?: (dir: string) => void }) {
  useT();
  const sel = selectionLabel(ctx);
  return (
    <button
      type="button"
      data-testid="finder-context"
      title={contextTitle(ctx)}
      onClick={() => onReveal?.(ctx.dir)}
      className="flex min-w-0 max-w-full items-center gap-1 rounded px-1 -ml-1 hover:bg-[var(--color-surface)] hover:text-[var(--color-fg)]"
    >
      <Folder size={11} aria-hidden className="shrink-0" />
      <span className="truncate font-[var(--font-mono)]">{shortDir(ctx.dir)}</span>
      {sel && <span className="truncate text-[var(--color-fg)]">· {sel}</span>}
    </button>
  );
}

function Hint({ k, label }: { k: string; label: string }) {
  return (
    <span className="flex items-center gap-1">
      <kbd className="rounded border border-[var(--color-border)] bg-[var(--color-surface)] px-1.5 py-0.5 font-[var(--font-mono)] text-[10px]">
        {k}
      </kbd>
      <span>{label}</span>
    </span>
  );
}

/**
 * Tiny red LED dot indicating the wakelock is on. Pulses slowly
 * (1.6 s cycle) via the shared `wakelockPulse` keyframe in
 * `styles.css` so the user's eye notices it without it being
 * distracting. The dot has a soft red box-shadow that mimics a real
 * LED bleed-glow.
 */
/**
 * Footer badge showing the count of in-flight `timer` commands.
 * Single timer → `⏰ 1`; multiple → `⏰ 3` etc. Tooltip nudges the
 * user toward `timer 0` (planned cancel UX) — currently the only way
 * to cancel is to wait or restart the app.
 */
function TimerBadge({ count }: { count: number }) {
  const t = useT();
  return (
    <span
      title={t(count === 1 ? "footer.timers.one" : "footer.timers.other", { n: count })}
      className="confirm-enter flex shrink-0 items-center gap-1 font-[var(--font-mono)] text-[10px] uppercase tracking-wider text-[var(--color-accent)]"
    >
      ⏰ {count}
    </span>
  );
}

/** Live dictation is recording — red pulsing dot. */
function DictationLed() {
  const t = useT();
  return (
    <span title={t("trx.live.footer_title")} className="confirm-enter flex shrink-0 items-center gap-1" data-testid="dictation-led">
      <span
        aria-hidden
        className="h-2 w-2 rounded-full"
        style={{
          backgroundColor: "rgb(244, 63, 94)",
          boxShadow: "0 0 4px rgba(244, 63, 94, 0.85), 0 0 8px rgba(244, 63, 94, 0.45)",
          animation: "wakelockPulse 1.6s ease-in-out infinite",
        }}
      />
      <span className="font-[var(--font-mono)] text-[10px] uppercase tracking-wider">{t("trx.live.footer")}</span>
    </span>
  );
}

/** Timesheet tracking indicator — green pulsing dot + REC while recording,
 *  amber + PAUSED while idle-auto-paused. */
function TrackingLed({ paused }: { paused: boolean }) {
  const t = useT();
  const color = paused ? "245, 158, 11" : "34, 197, 94"; // amber / green
  return (
    <span
      title={paused ? t("footer.tracking.paused_title") : t("footer.tracking.active_title")}
      className="confirm-enter flex shrink-0 items-center gap-1"
    >
      <span
        aria-hidden
        className="h-2 w-2 rounded-full"
        style={{
          backgroundColor: `rgb(${color})`,
          boxShadow: `0 0 4px rgba(${color}, 0.85), 0 0 8px rgba(${color}, 0.45)`,
          animation: paused ? undefined : "wakelockPulse 1.6s ease-in-out infinite",
        }}
      />
      <span className="font-[var(--font-mono)] text-[10px] uppercase tracking-wider">
        {paused ? t("footer.tracking.paused") : t("footer.tracking.rec")}
      </span>
    </span>
  );
}


/**
 * The one "what happens when I walk away?" control (macOS). The button shows
 * the EFFECTIVE state — icon, word and colour from the pure `sleepIndicator`:
 * normal (moon, muted) · Mac stays awake (coffee, blue) · screen stays on
 * (monitor, amber) — and opens a menu (v0.294.1) with this app's three wake
 * modes plus, when another program or the power settings hold the Mac, what
 * else keeps it awake. It used to cycle the mode on every click, which nobody
 * could read and which could not change a state another program caused.
 *
 * It is never absent while the state is known: "normal" is said out loud, so
 * it cannot be mistaken for a broken indicator.
 */
const SLEEP_STYLE: Record<SleepKind, { Icon: typeof Moon; color: string; glow: string | undefined }> = {
  // Quiet on purpose: the resting state must be readable without drawing the eye.
  normal: { Icon: Moon, color: "var(--color-muted)", glow: undefined },
  awake: { Icon: Coffee, color: "rgb(56, 189, 248)", glow: "drop-shadow(0 0 3px rgba(56, 189, 248, 0.7))" },
  display: { Icon: MonitorUp, color: "rgb(245, 158, 11)", glow: "drop-shadow(0 0 3px rgba(245, 158, 11, 0.75))" },
};

function SleepControl({
  status,
  own,
  onWakeMode,
}: {
  status: SleepStatus | null;
  own: WakeMode;
  onWakeMode?: (next: WakeMode) => void;
}) {
  useT();
  const [open, setOpen] = useState(false);
  const rootRef = useRef<HTMLDivElement>(null);
  const ticking = indicatorTicks(status, own);
  // Locally ticking remainder, anchored to the moment THIS status arrived
  // (re-anchors per poll). Pauses while the popup is hidden in Tauri so a
  // hidden window doesn't re-render at 1 Hz indefinitely. Outside Tauri
  // (unit tests / browser mockup), treat as visible.
  const [remaining, setRemaining] = useState<number | null>(null);
  const inTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
  const [popupVisible, setPopupVisible] = useState(!inTauri);
  useEffect(() => {
    if (!inTauri) return;
    let cancelled = false;
    const unlisteners: UnlistenFn[] = [];
    const on = (event: string, fn: () => void) => {
      void listen(event, fn)
        .then((u) => (cancelled ? u() : unlisteners.push(u)))
        .catch(() => undefined);
    };
    on("window-shown", () => setPopupVisible(true));
    on("popup-hidden", () => setPopupVisible(false));
    return () => {
      cancelled = true;
      for (const u of unlisteners) u();
    };
  }, [inTauri]);
  const timed = !!status?.supported && status.max_timeout_secs != null && !status.indefinite;
  useEffect(() => {
    if (!ticking && !(open && timed)) {
      setRemaining(null);
      return;
    }
    const base = status?.max_timeout_secs ?? 0;
    const anchoredAt = Date.now();
    setRemaining(base);
    if (!popupVisible && !open) return;
    const id = window.setInterval(
      () => setRemaining(Math.max(0, base - Math.floor((Date.now() - anchoredAt) / 1000))),
      1000,
    );
    return () => window.clearInterval(id);
  }, [status, ticking, open, timed, popupVisible]);

  const ind = sleepIndicator(status, own, remaining);
  if (!ind) return null;
  const { Icon, color, glow } = SLEEP_STYLE[ind.kind];
  const close = (refocus: boolean) => {
    setOpen(false);
    if (refocus) rootRef.current?.querySelector<HTMLButtonElement>("[data-sleep-trigger]")?.focus();
  };
  return (
    <div ref={rootRef} className="relative flex shrink-0">
      <button
        type="button"
        data-sleep-trigger
        data-testid="sleep-control"
        data-kind={ind.kind}
        title={ind.title}
        aria-label={ind.title}
        aria-haspopup="menu"
        aria-expanded={open}
        disabled={!onWakeMode}
        onClick={() => setOpen((o) => !o)}
        onKeyDown={(e) => {
          // A native button clicks on Enter/Space; the window-level list
          // navigation must not ALSO paste the selected clip.
          if (e.key === "Enter" || e.key === " ") e.stopPropagation();
        }}
        className="flex shrink-0 cursor-pointer items-center gap-1 rounded px-0.5 hover:opacity-80"
        style={{ color }}
      >
        {/* Keyed on the state: a change remounts the icon so it fades in as a
            CHANGE instead of silently recolouring. */}
        <Icon key={ind.kind} size={12} aria-hidden className="confirm-enter" style={{ filter: glow }} />
        <span data-testid="sleep-label" className="font-[var(--font-mono)] text-[10px] uppercase tracking-wider">
          {ind.label}
          {ind.countdown != null && <span className="ml-1 opacity-80">{formatSleepCountdown(ind.countdown)}</span>}
        </span>
        {onWakeMode && (
          <ChevronUp
            size={10}
            aria-hidden
            className={`shrink-0 transition-transform duration-(--duration-fast) ease-sharp ${open ? "" : "rotate-180"}`}
          />
        )}
      </button>
      {open && onWakeMode && (
        <Suspense fallback={null}>
          <SleepMenu
            options={wakeOptions(own)}
            causes={foreignCauses(status, own, remaining)}
            onSelect={onWakeMode}
            onClose={close}
            anchor={rootRef}
          />
        </Suspense>
      )}
    </div>
  );
}
