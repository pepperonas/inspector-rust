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
 * v0.294.1: the button no longer cycles through Inspector's wakelock on a
 * click (the meaning lived only in a tooltip, and a click could not change a
 * state another program caused). It shows the EFFECTIVE state and opens a
 * small menu: the three own modes (ticked = this app's choice) plus, only
 * when something else holds the Mac, "Also kept awake by" — see
 * `wakeOptions` and `foreignCauses`.
 */
export type SleepKind = "normal" | "awake" | "display";

/** What Inspector's own wakelock is set to. */
export type WakeMode = "off" | "dark" | "full";

export interface SleepIndicator {
  kind: SleepKind;
  label: string;
  /** Short: what the button shows + "click to change". */
  title: string;
  /** Seconds until the Mac may sleep again; only when a timer is the sole cause. */
  countdown: number | null;
}

/** Each own wake mode is one of the three states. */
export const MODE_KIND: Record<WakeMode, SleepKind> = { off: "normal", dark: "awake", full: "display" };

/** The state word — the button label and the option title share it. */
export function stateLabel(kind: SleepKind): string {
  return kind === "display" ? t("sleep.state.display") : kind === "awake" ? t("sleep.state.awake") : t("sleep.state.normal");
}

function stateDesc(kind: SleepKind): string {
  return kind === "display" ? t("sleep.desc.display") : kind === "awake" ? t("sleep.desc.awake") : t("sleep.desc.normal");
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
 * Decide what the footer button shows. Pure — `remainingSecs` is the locally
 * ticked countdown (null = use the status value).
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
  let kind: SleepKind = "normal";
  if (own === "full" || (known && status!.display_on)) kind = "display";
  else if (own === "dark" || (known && (status!.sleep_disabled || status!.prevented))) kind = "awake";
  const countdown = kind === "awake" && timedOnly(status, own) ? (remainingSecs ?? status.max_timeout_secs ?? 0) : null;
  const label = stateLabel(kind);
  return { kind, label, title: t("sleep.button.title", { state: label }), countdown };
}

/** Does this state tick a local countdown between polls? */
export function indicatorTicks(status: SleepStatus | null, own: WakeMode): boolean {
  return timedOnly(status, own);
}

export interface WakeOption {
  mode: WakeMode;
  kind: SleepKind;
  title: string;
  desc: string;
  /** Ticked = THIS APP's own mode, never the effective state. */
  checked: boolean;
}

/** The three menu options, in order; ticked is the app's own choice. */
export function wakeOptions(own: WakeMode): WakeOption[] {
  return (["off", "dark", "full"] as const).map((mode) => {
    const kind = MODE_KIND[mode];
    return { mode, kind, title: stateLabel(kind), desc: stateDesc(kind), checked: mode === own };
  });
}

/**
 * Remove the one `caffeinate` assertion Inspector's own wakelock holds
 * (`caffeinate -is` / `-disu`) from a holder list — pmset cannot tell whose
 * caffeinate it is, but ours is exactly one. "caffeinate ×3" → "caffeinate ×2".
 */
export function withoutOwn(holders: readonly string[], ownHolds: boolean): string[] {
  if (!ownHolds) return [...holders];
  const out: string[] = [];
  let removed = false;
  for (const h of holders) {
    if (removed) {
      out.push(h);
      continue;
    }
    if (h === "caffeinate") {
      removed = true;
      continue;
    }
    const m = /^caffeinate ×(\d+)$/.exec(h);
    if (m) {
      removed = true;
      const n = Number(m[1]) - 1;
      out.push(n > 1 ? `caffeinate ×${n}` : "caffeinate");
      continue;
    }
    out.push(h);
  }
  return out;
}

export interface ForeignCause {
  id: "profile" | "display_profile" | "display" | "awake";
  kind: SleepKind;
  /** One line, light Markdown (backticks). */
  text: string;
  /** How to switch it off, when we know (light Markdown). */
  hint?: string;
}

/**
 * Everything OTHER than this app that keeps the Mac or the screen awake — the
 * "Also kept awake by" block. Empty means: the button's state is exactly the
 * app's own choice (or plain normal). These are never switched off by the
 * three options.
 */
export function foreignCauses(status: SleepStatus | null, own: WakeMode, remainingSecs: number | null): ForeignCause[] {
  if (!status?.supported) return [];
  const out: ForeignCause[] = [];
  const displayHolders = status.display_holders ?? [];
  if (status.sleep_disabled) {
    out.push({ id: "profile", kind: "awake", text: t("sleep.cause.profile"), hint: t("sleep.cause.profile_hint") });
  }
  if (displayHolders.includes("pmset")) {
    out.push({ id: "display_profile", kind: "display", text: t("sleep.cause.display_profile") });
  }
  const screen = withoutOwn(
    displayHolders.filter((h) => h !== "pmset"),
    own === "full",
  );
  if (status.display_on && screen.length > 0) {
    out.push({ id: "display", kind: "display", text: t("sleep.cause.display", { holders: formatHolders(screen) }) });
  }
  const mac = withoutOwn(status.holders, own !== "off");
  if (status.prevented && mac.length > 0) {
    // A time only when every hold is timed — then the longest one is the answer.
    const secs = !status.indefinite && status.max_timeout_secs != null ? (remainingSecs ?? status.max_timeout_secs) : null;
    const left = secs != null ? " · " + t("sleep.cause.left", { time: formatSleepCountdown(secs) }) : "";
    out.push({ id: "awake", kind: "awake", text: t("sleep.cause.awake", { holders: formatHolders(mac) }) + left });
  }
  return out;
}
