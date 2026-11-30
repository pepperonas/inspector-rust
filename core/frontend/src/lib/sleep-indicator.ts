import type { SleepStatus } from "./ipc";
import { formatHolders, formatSleepCountdown } from "./sleep-status";
import { t } from "./i18n";

/**
 * The footer's one answer to "what does this Mac do when I walk away?" —
 * exactly three states, each with its own icon, word and colour:
 *
 *  * `normal`  — nothing holds it: the display goes dark, then the Mac sleeps;
 *  * `awake`   — the Mac stays awake, the display may go dark;
 *  * `display` — the display stays on (and the Mac with it).
 *
 * Until v0.267 this was a `dark` button next to a badge with five wordings
 * (wake, no-sleep, awake ∞, awake 4:12, sleep): nobody could tell which of the
 * three situations they were in, and `dark` read as a colour theme. The CAUSE
 * (own wakelock, power profile, another program) now lives in the tooltip.
 */
export type SleepKind = "normal" | "awake" | "display";

/** What Inspector's own wakelock is set to. */
export type WakeMode = "off" | "dark" | "full";

export interface SleepIndicator {
  kind: SleepKind;
  label: string;
  title: string;
  /** Seconds until the Mac may sleep again; only when a timer is the sole cause. */
  countdown: number | null;
}

/** A click steps Inspector's own wakelock: off → Mac awake → display on → off. */
export function nextWakeMode(mode: WakeMode): WakeMode {
  return mode === "off" ? "dark" : mode === "dark" ? "full" : "off";
}

/** Is the countdown the whole truth — only timed holders, nothing permanent? */
function timedOnly(status: SleepStatus | null, own: WakeMode): status is SleepStatus {
  return (
    own === "off" &&
    !!status?.supported &&
    !status.display_on &&
    !status.sleep_disabled &&
    status.prevented &&
    !status.indefinite &&
    status.max_timeout_secs != null
  );
}

/**
 * Decide what the footer shows. Pure — `remainingSecs` is the locally ticked
 * countdown (null = use the status value).
 *
 * The STRONGER state wins: a display held on by anything outranks "awake",
 * whoever causes it. Returns `null` only where nothing truthful can be said: a
 * platform without support (or a status not loaded yet) AND no own wakelock.
 */
export function sleepIndicator(
  status: SleepStatus | null,
  own: WakeMode,
  remainingSecs: number | null,
): SleepIndicator | null {
  const known = !!status?.supported;
  if (!known && own === "off") return null;
  const click = " " + t(`sleep.click.${nextWakeMode(own)}`);

  if (own === "full" || (known && status!.display_on)) {
    const cause =
      own === "full"
        ? t("sleep.cause.own")
        : status!.display_holders?.includes("pmset")
          ? t("sleep.cause.display_profile")
          : t("sleep.cause.other", { holders: formatHolders(status!.display_holders ?? []) });
    return { kind: "display", label: t("sleep.display.label"), title: `${t("sleep.display.title")} ${cause}${click}`, countdown: null };
  }

  if (own === "dark" || (known && (status!.sleep_disabled || status!.prevented))) {
    const timed = timedOnly(status, own);
    const cause =
      own === "dark"
        ? t("sleep.cause.own")
        : status!.sleep_disabled
          ? t("sleep.cause.profile")
          : t("sleep.cause.other", { holders: formatHolders(status!.holders) });
    const countdown = timed ? (remainingSecs ?? status.max_timeout_secs ?? 0) : null;
    const until = countdown != null ? " " + t("sleep.awake.until", { time: formatSleepCountdown(countdown) }) : "";
    return { kind: "awake", label: t("sleep.awake.label"), title: `${t("sleep.awake.title")} ${cause}${until}${click}`, countdown };
  }

  return { kind: "normal", label: t("sleep.normal.label"), title: t("sleep.normal.title") + click, countdown: null };
}

/** Does this state tick a local countdown between polls? */
export function indicatorTicks(status: SleepStatus | null, own: WakeMode): boolean {
  return timedOnly(status, own);
}
