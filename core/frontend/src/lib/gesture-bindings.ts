/**
 * Gesture → action bindings (the bindings editor in Settings → Touchpad
 * gestures). Mirrors `core/rust-lib/src/gestures/bindings.rs`; Rust validates
 * on save, these helpers only label and pre-check so the editor can explain
 * a problem before the round trip.
 */
import type { GestureKindName, GestureLogEntry } from "./ipc";
import { formatHotkey } from "./platform";
import { t as tr, type MessageKey } from "./i18n";

/** Swipes and taps take 3–5 fingers (mirrors `MIN_FINGERS`/`MAX_FINGERS`). */
export const MIN_FINGERS = 3;
export const MAX_FINGERS = 5;
/** Tip-taps have a fixed posture; their trigger stores this count. */
export const TIPTAP_FINGERS = 2;
/** A corner tap is always one finger (mirrors `CORNER_FINGERS`). */
export const CORNER_FINGERS = 1;
/** Pinch and rotate work with two fingers (mirrors `MIN_PINCH_FINGERS`). */
export const MIN_PINCH_FINGERS = 2;

export interface Trigger {
  kind: GestureKindName;
  fingers: number;
}

export type BindingAction =
  | { type: "volume_up" }
  | { type: "volume_down" }
  | { type: "mute_toggle" }
  | { type: "next_tab" }
  | { type: "prev_tab" }
  | { type: "nav_back" }
  | { type: "nav_forward" }
  | { type: "hotkey"; action: string }
  | { type: "shortcut"; keys: string }
  | { type: "open"; target: string }
  | { type: "task"; id: number }
  | { type: "window"; layout: WindowLayout }
  | { type: "system"; what: SystemAction }
  | { type: "click"; button: ClickButton }
  | { type: "app"; what: AppAction }
  | { type: "menu"; path: string }
  | { type: "shell"; command: string }
  | { type: "applescript"; script: string }
  | { type: "text"; text: string }
  | { type: "snippet"; abbreviation: string }
  | { type: "sequence"; steps: BindingAction[]; pause_ms: number };

/** Mirrors `actions::WindowLayout` (Rust), in the editor's order. */
export const WINDOW_LAYOUTS = [
  "maximize", "left", "right", "top", "bottom", "top_left", "top_right", "bottom_left", "bottom_right",
  "left_third", "center_third", "right_third", "left_two_thirds", "right_two_thirds", "center", "next_display", "restore",
] as const;
export type WindowLayout = (typeof WINDOW_LAYOUTS)[number];

/** Mirrors `actions::SystemAction`. */
export const SYSTEM_ACTIONS = [
  "mission_control", "app_expose", "show_desktop", "launchpad", "lock", "display_sleep",
  "play_pause", "next_track", "prev_track", "brightness_up", "brightness_down",
] as const;
export type SystemAction = (typeof SYSTEM_ACTIONS)[number];

export const CLICK_BUTTONS = ["middle", "right"] as const;
export type ClickButton = (typeof CLICK_BUTTONS)[number];

export const APP_ACTIONS = ["hide", "quit", "last_app"] as const;
export type AppAction = (typeof APP_ACTIONS)[number];

/** Mirrors the limits in `actions.rs`. */
export const MAX_SEQUENCE_STEPS = 8;
export const MAX_PAUSE_MS = 5000;
export const MAX_SCRIPT_CHARS = 4000;

export type ActionGroup = "sound" | "navigate" | "window" | "system" | "apps" | "keys" | "automation";
export const ACTION_GROUPS: ActionGroup[] = ["sound", "navigate", "window", "system", "apps", "keys", "automation"];

export type BindingActionType = BindingAction["type"];

export interface GestureBinding {
  id: string;
  trigger: Trigger;
  action: BindingAction;
  /** Only while this app is in front (macOS bundle id). */
  app: string | null;
  /** Display name for `app`. */
  app_name: string | null;
  enabled: boolean;
  typing_guard: boolean;
}

export interface GestureBindingsView {
  bindings: GestureBinding[];
  /** The user saved a list (otherwise: the built-in set). */
  customised: boolean;
  min_fingers: number;
  max_fingers: number;
  /** Ids of bindings whose script is not approved on this Mac. */
  unapproved?: string[];
}

export const TRIGGER_KINDS: { kind: GestureKindName; label: string }[] = [
  { kind: "swipe_up", get label() { return tr("gesture.kind.swipe_up"); } },
  { kind: "swipe_down", get label() { return tr("gesture.kind.swipe_down"); } },
  { kind: "swipe_left", get label() { return tr("gesture.kind.swipe_left"); } },
  { kind: "swipe_right", get label() { return tr("gesture.kind.swipe_right"); } },
  { kind: "tap", get label() { return tr("gesture.kind.tap"); } },
  { kind: "tip_tap_left", get label() { return tr("gesture.kind.tip_tap_left"); } },
  { kind: "tip_tap_right", get label() { return tr("gesture.kind.tip_tap_right"); } },
  { kind: "double_tap", get label() { return tr("gesture.kind.double_tap"); } },
  { kind: "click", get label() { return tr("gesture.kind.click"); } },
  { kind: "pinch_in", get label() { return tr("gesture.kind.pinch_in"); } },
  { kind: "pinch_out", get label() { return tr("gesture.kind.pinch_out"); } },
  { kind: "rotate_left", get label() { return tr("gesture.kind.rotate_left"); } },
  { kind: "rotate_right", get label() { return tr("gesture.kind.rotate_right"); } },
  { kind: "tap_top_left", get label() { return tr("gesture.kind.tap_top_left"); } },
  { kind: "tap_top_right", get label() { return tr("gesture.kind.tap_top_right"); } },
  { kind: "tap_bottom_left", get label() { return tr("gesture.kind.tap_bottom_left"); } },
  { kind: "tap_bottom_right", get label() { return tr("gesture.kind.tap_bottom_right"); } },
];

export const ACTION_TYPES: { type: BindingActionType; group: ActionGroup; label: string }[] = [
  { type: "volume_up", group: "sound", get label() { return tr("gesture.action.volume_up"); } },
  { type: "volume_down", group: "sound", get label() { return tr("gesture.action.volume_down"); } },
  { type: "mute_toggle", group: "sound", get label() { return tr("gesture.action.mute_toggle"); } },
  { type: "next_tab", group: "navigate", get label() { return tr("gesture.action.next_tab"); } },
  { type: "prev_tab", group: "navigate", get label() { return tr("gesture.action.prev_tab"); } },
  { type: "nav_back", group: "navigate", get label() { return tr("gesture.action.nav_back"); } },
  { type: "nav_forward", group: "navigate", get label() { return tr("gesture.action.nav_forward"); } },
  { type: "window", group: "window", get label() { return tr("gesture.action.window"); } },
  { type: "system", group: "system", get label() { return tr("gesture.action.system"); } },
  { type: "app", group: "apps", get label() { return tr("gesture.action.app"); } },
  { type: "open", group: "apps", get label() { return tr("gesture.action.open"); } },
  { type: "menu", group: "apps", get label() { return tr("gesture.action.menu"); } },
  { type: "shortcut", group: "keys", get label() { return tr("gesture.action.shortcut"); } },
  { type: "click", group: "keys", get label() { return tr("gesture.action.click"); } },
  { type: "text", group: "keys", get label() { return tr("gesture.action.text"); } },
  { type: "snippet", group: "keys", get label() { return tr("gesture.action.snippet"); } },
  { type: "hotkey", group: "automation", get label() { return tr("gesture.action.hotkey"); } },
  { type: "task", group: "automation", get label() { return tr("gesture.action.task"); } },
  { type: "shell", group: "automation", get label() { return tr("gesture.action.shell"); } },
  { type: "applescript", group: "automation", get label() { return tr("gesture.action.applescript"); } },
  { type: "sequence", group: "automation", get label() { return tr("gesture.action.sequence"); } },
];

export function isTipTap(kind: GestureKindName): boolean {
  return kind === "tip_tap_left" || kind === "tip_tap_right";
}

export function isCorner(kind: GestureKindName): boolean {
  return kind.startsWith("tap_top_") || kind.startsWith("tap_bottom_");
}

export function isPinchOrRotate(kind: GestureKindName): boolean {
  return kind.startsWith("pinch_") || kind.startsWith("rotate_");
}

/** Mirrors `Trigger::min_fingers`. */
export function minFingersFor(kind: GestureKindName): number {
  return isPinchOrRotate(kind) ? MIN_PINCH_FINGERS : MIN_FINGERS;
}

/** Mirrors `Trigger::fixed_fingers`: the count is part of the gesture. */
export function fixedFingers(kind: GestureKindName): number | null {
  if (isTipTap(kind)) return TIPTAP_FINGERS;
  if (isCorner(kind)) return CORNER_FINGERS;
  return null;
}

export function triggerLabel(t: Trigger): string {
  const name = TRIGGER_KINDS.find((k) => k.kind === t.kind)?.label ?? t.kind;
  if (fixedFingers(t.kind) !== null) return name;
  return tr("gesture.fingers_kind", { n: t.fingers, name });
}

/** What a gesture with a special posture is, in one line — the editor shows
 *  it under the picker. */
export function tipTapHint(kind: GestureKindName): string | null {
  if (kind === "tip_tap_left") return tr("gesture.tiptap_left_hint");
  if (kind === "tip_tap_right") return tr("gesture.tiptap_right_hint");
  if (kind === "double_tap") return tr("gesture.double_tap_hint");
  if (kind === "click") return tr("gesture.click_hint");
  if (isCorner(kind)) return tr("gesture.corner_hint");
  if (isPinchOrRotate(kind)) return tr("gesture.pinch_hint");
  return null;
}

export interface ActionContext {
  /** Global actions: id → label. */
  hotkeys?: Record<string, string>;
  /** AI tasks: id → name. */
  tasks?: Record<number, string>;
}

export function actionLabel(a: BindingAction, ctx: ActionContext = {}): string {
  switch (a.type) {
    case "hotkey":
      return ctx.hotkeys?.[a.action] ?? a.action;
    case "shortcut":
      return a.keys ? tr("gesture.label.shortcut", { keys: formatHotkey(a.keys) }) : tr("gesture.label.shortcut_empty");
    case "open":
      return a.target ? tr("gesture.label.open", { target: shortTarget(a.target) }) : tr("gesture.label.open_empty");
    case "task":
      return tr("gesture.label.task", { name: ctx.tasks?.[a.id] ?? `#${a.id}` });
    case "window":
      return tr(`act.window.${a.layout}` as MessageKey);
    case "system":
      return tr(`act.system.${a.what}` as MessageKey);
    case "click":
      return tr(`act.click.${a.button}` as MessageKey);
    case "app":
      return tr(`act.app.${a.what}` as MessageKey);
    case "menu":
      return a.path.trim() ? tr("act.label.menu", { path: a.path.trim() }) : tr("gesture.action.menu");
    case "shell":
      return a.command.trim() ? tr("act.label.shell", { text: firstLine(a.command) }) : tr("gesture.action.shell");
    case "applescript":
      return a.script.trim() ? tr("act.label.applescript", { text: firstLine(a.script) }) : tr("gesture.action.applescript");
    case "text":
      return a.text ? tr("act.label.text", { text: firstLine(a.text) }) : tr("gesture.action.text");
    case "snippet":
      return a.abbreviation ? tr("act.label.snippet", { name: a.abbreviation }) : tr("gesture.action.snippet");
    case "sequence":
      return a.steps.length
        ? a.steps.map((s) => actionLabel(s, ctx)).join(" → ")
        : tr("gesture.action.sequence");
    default:
      return ACTION_TYPES.find((t) => t.type === a.type)?.label ?? a.type;
  }
}

/** The first line of a script or text, cut to 40 characters. */
export function firstLine(text: string): string {
  const line = text.trim().split("\n")[0].trim();
  const chars = [...line];
  return chars.length > 40 ? `${chars.slice(0, 39).join("")}…` : line;
}

/** Whether an action has everything it needs (the backend refuses the rest). */
export function actionComplete(a: BindingAction): boolean {
  switch (a.type) {
    case "hotkey":
      return a.action !== "";
    case "shortcut":
      return a.keys !== "";
    case "open":
      return a.target.trim() !== "";
    case "task":
      return a.id > 0;
    case "menu":
      return a.path.split(/[>→]/).filter((p) => p.trim()).length >= 2 && !/[>→]\s*([>→]|$)/.test(a.path.trim());
    case "shell":
      return a.command.trim() !== "";
    case "applescript":
      return a.script.trim() !== "";
    case "text":
      return a.text !== "";
    case "snippet":
      return a.abbreviation.trim() !== "";
    case "sequence":
      return a.steps.length > 0 && a.steps.every((s) => s.type !== "sequence" && actionComplete(s));
    default:
      return true;
  }
}

/** A script the user has to have typed on this Mac (see `actions.rs`). */
export function isScript(a: BindingAction): boolean {
  return scriptTexts(a).length > 0;
}

/**
 * Everything an action runs or types that needs approval on this Mac, in the
 * order the backend lists it (`BindingAction::guarded`): scripts, pasted text
 * and menu clicks.
 */
export function scriptTexts(a: BindingAction): string[] {
  if (a.type === "shell") return [a.command];
  if (a.type === "applescript") return [a.script];
  if (a.type === "text") return [a.text];
  if (a.type === "menu") return [a.path];
  if (a.type === "sequence") return a.steps.flatMap(scriptTexts);
  return [];
}

/** `https://www.example.com/a` → `example.com/a`; a path keeps its last part. */
export function shortTarget(target: string): string {
  const t = target.trim();
  const url = t.replace(/^https?:\/\/(www\.)?/i, "");
  if (url !== t) return url.replace(/\/$/, "");
  const parts = t.split(/[\\/]/).filter(Boolean);
  return parts.length ? parts[parts.length - 1] : t;
}

/** A fresh action of `type`, carrying over nothing from the old one. */
export function emptyAction(type: BindingActionType): BindingAction {
  switch (type) {
    case "hotkey":
      return { type, action: "" };
    case "shortcut":
      return { type, keys: "" };
    case "open":
      return { type, target: "" };
    case "task":
      return { type, id: 0 };
    case "window":
      return { type, layout: "maximize" };
    case "system":
      return { type, what: "mission_control" };
    case "click":
      return { type, button: "middle" };
    case "app":
      return { type, what: "hide" };
    case "menu":
      return { type, path: "" };
    case "shell":
      return { type, command: "" };
    case "applescript":
      return { type, script: "" };
    case "text":
      return { type, text: "" };
    case "snippet":
      return { type, abbreviation: "" };
    case "sequence":
      return { type, steps: [], pause_ms: 0 };
    default:
      return { type };
  }
}

/** Tabs send keystrokes themselves and run in bursts — exempt by default. */
export function defaultTypingGuard(a: BindingAction): boolean {
  return a.type !== "next_tab" && a.type !== "prev_tab" && a.type !== "nav_back" && a.type !== "nav_forward";
}

export function newBinding(): GestureBinding {
  const action: BindingAction = { type: "next_tab" };
  return {
    id: "",
    trigger: { kind: "swipe_left", fingers: 3 },
    action,
    app: null,
    app_name: null,
    enabled: true,
    typing_guard: defaultTypingGuard(action),
  };
}

/** Two triggers fire on the same physical gesture (mirrors `Trigger::same_as`). */
export function sameTrigger(a: Trigger, b: Trigger): boolean {
  return a.kind === b.kind && (fixedFingers(a.kind) !== null || a.fingers === b.fingers);
}

function sameScope(a: GestureBinding, b: GestureBinding): boolean {
  if (!a.app && !b.app) return true;
  if (!a.app || !b.app) return false;
  return a.app.trim().toLowerCase() === b.app.trim().toLowerCase();
}

/** Ids of active bindings that share a gesture in the same scope — what the
 *  backend refuses on save (mirrors `validate`). */
export function conflictingIds(list: GestureBinding[]): Set<string> {
  const out = new Set<string>();
  list.forEach((a, i) => {
    list.slice(i + 1).forEach((b) => {
      if (a.enabled && b.enabled && sameScope(a, b) && sameTrigger(a.trigger, b.trigger)) {
        out.add(a.id);
        out.add(b.id);
      }
    });
  });
  return out;
}

/** What still has to be filled in before a binding can be saved, or null. */
export function missingField(b: GestureBinding): string | null {
  const a = b.action;
  if (b.app !== null && !b.app.trim()) return tr("gesture.missing.app");
  if (a.type === "hotkey" && !a.action) return tr("gesture.missing.action");
  if (a.type === "shortcut" && !a.keys) return tr("gesture.missing.keys");
  if (a.type === "open" && !a.target.trim()) return tr("gesture.missing.target");
  if (a.type === "task" && a.id <= 0) return tr("gesture.missing.task");
  if (!actionComplete(a)) return tr("gesture.missing.details");
  const min = minFingersFor(b.trigger.kind);
  if (fixedFingers(b.trigger.kind) === null && (b.trigger.fingers < min || b.trigger.fingers > MAX_FINGERS))
    return tr("gesture.missing.fingers", { min, max: MAX_FINGERS });
  return null;
}

/** Swipes can also be bound by macOS itself (System Settings → Trackpad →
 *  More Gestures); the editor says so instead of guessing which ones. */
export function mayCollideWithSystem(t: Trigger): boolean {
  return t.kind.startsWith("swipe_") || (t.kind === "tap" && t.fingers >= 4);
}

export type CaptureResult = { trigger: Trigger } | { error: string };

/** The gesture the user just demonstrated: the newest log entry with a
 *  gesture after `sinceSeq` (newest first, as the live snapshot delivers). */
export function captureFromLog(log: GestureLogEntry[], sinceSeq: number): CaptureResult | null {
  const hit = log.find((e) => e.seq > sinceSeq && e.kind !== null);
  if (!hit || !hit.kind) return null;
  const fixed = fixedFingers(hit.kind);
  if (fixed !== null) return { trigger: { kind: hit.kind, fingers: fixed } };
  const fingers = hit.fingers ?? 0;
  if (fingers < minFingersFor(hit.kind))
    return { error: tr("gesture.capture.too_few", { n: fingers }) };
  if (fingers > MAX_FINGERS) return { error: tr("gesture.capture.too_many", { n: fingers, max: MAX_FINGERS }) };
  return { trigger: { kind: hit.kind, fingers } };
}

/** The newest sequence number in a log (0 when empty). */
export function latestSeq(log: GestureLogEntry[]): number {
  return log.reduce((m, e) => Math.max(m, e.seq), 0);
}
