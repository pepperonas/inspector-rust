import { invoke } from "@tauri-apps/api/core";
import { actionComplete, type BindingAction } from "./gesture-bindings";
import { t, tn, type MessageKey } from "./i18n";
import { MAX_KEYWORD_CHARS, TEXT_PLACEHOLDER, builtinKeywords, keywordProblem } from "./automation-keyword";

/**
 * Automations — the editor side of `core/rust-lib/src/automation/`.
 *
 * Extending: a new step kind is one entry in `STEP_KINDS` + `emptyStep` +
 * the editor field in `AutomationPanel` + `auto.step.<kind>` in both locale
 * files. Rust's `every_kind_is_known_to_the_runner_the_editor_and_the_labels`
 * fails when this list or a label misses a step the runner knows.
 */

export type Corner = "top_left" | "top_right" | "bottom_left" | "bottom_right";

/** A point pinned to a window of an app (mirrors `automation::WindowAnchor`). */
export interface WindowAnchor {
  app: string;
  app_name?: string | null;
  corner: Corner;
  dx: number;
  dy: number;
}

export interface ScreenPoint {
  x: number;
  y: number;
  display?: string | null;
  /** Set = the run finds this app's window and measures from its corner. */
  window?: WindowAnchor | null;
}

/** What the point picker reports: the point plus the window under it. */
export interface PickedPoint {
  x: number;
  y: number;
  display?: string | null;
  window?: WindowAnchor | null;
}

export type Button = "left" | "right" | "middle";

export type Step =
  | { type: "click_at"; at: ScreenPoint | null; button: Button; clicks: number }
  | { type: "move_to"; at: ScreenPoint | null }
  | { type: "paste"; text: string }
  | { type: "key"; keys: string }
  | { type: "wait"; ms: number }
  | { type: "action"; action: BindingAction | null }
  | { type: "activate_app"; app: string; name?: string | null };

export type StepKind = Step["type"];

/** Every step kind, in the order the editor offers them. */
export const STEP_KINDS: readonly StepKind[] = ["activate_app", "click_at", "move_to", "paste", "key", "wait", "action"];

export interface Automation {
  id: string;
  name: string;
  steps: Step[];
  repeat: { times: number | null; interval_ms: number };
  stop: { max_duration_s: number | null; on_mouse_move: boolean; conditions: unknown[] };
  guard: { bundle_id: string; name?: string | null } | null;
  /** Own search-bar keyword (`wa hello` runs it with `hello` as `{text}`). */
  keyword?: string | null;
}

export type Reason =
  | {
      code: "esc" | "stopped" | "done" | "max_duration" | "mouse_moved" | "app_left" | "display_gone" | "window_gone";
    }
  | { code: "step_failed"; detail: string }
  | { code: "condition"; detail: string };

export interface Progress {
  id: string;
  name: string;
  runs: number;
  total: number | null;
  step: number;
}

export interface Outcome {
  id: string;
  name: string;
  runs: number;
  reason: Reason;
}

export interface AutomationView {
  list: Automation[];
  status: { running: boolean; progress: Progress | null };
  unapproved: string[];
}

/** Mirrors `automation::MIN_INTERVAL_MS`. */
export const MIN_INTERVAL_MS = 200;
/** Mirrors `automation::MAX_STEPS`. */
export const MAX_STEPS = 50;

export function emptyStep(kind: StepKind): Step {
  switch (kind) {
    case "click_at":
      return { type: "click_at", at: null, button: "left", clicks: 1 };
    case "move_to":
      return { type: "move_to", at: null };
    case "paste":
      return { type: "paste", text: "" };
    case "key":
      return { type: "key", keys: "Enter" };
    case "wait":
      return { type: "wait", ms: 500 };
    case "action":
      return { type: "action", action: null };
    case "activate_app":
      return { type: "activate_app", app: "", name: null };
  }
}

/**
 * The step's point from a pick. A window under the point pins it there unless
 * `pin` is off; the picked window's app is reported back so the editor can
 * offer to bring it forward.
 */
export function pointFromPick(p: PickedPoint, pin: boolean): ScreenPoint {
  return {
    x: p.x,
    y: p.y,
    display: p.display ?? null,
    window: pin && p.window ? p.window : null,
  };
}

/** The app the steps act in, when exactly one is named by window anchors. */
export function anchoredApp(steps: Step[]): { app: string; name: string | null } | null {
  const apps = new Map<string, string | null>();
  for (const s of steps) {
    if ((s.type === "click_at" || s.type === "move_to") && s.at?.window) {
      apps.set(s.at.window.app, s.at.window.app_name ?? null);
    }
  }
  if (apps.size !== 1) return null;
  const [[app, name]] = [...apps];
  return { app, name };
}

/** Does any step bring `app` to the front? */
export function activates(steps: Step[], app: string): boolean {
  return steps.some((s) => s.type === "activate_app" && s.app === app);
}

/** The steps with "bring <app> to the front" put first (once). */
export function withActivation(steps: Step[], app: string, name: string | null): Step[] {
  if (activates(steps, app)) return steps;
  return [{ type: "activate_app", app, name }, ...steps];
}

const BUNDLE_ID = /^[A-Za-z0-9._-]+$/;
/** Mirrors `automation::valid_bundle_id`. */
export function validBundleId(id: string): boolean {
  return id.length > 0 && id.length <= 255 && !id.startsWith("-") && BUNDLE_ID.test(id);
}

export function emptyAutomation(): Automation {
  return {
    id: "",
    name: "",
    steps: [],
    repeat: { times: 1, interval_ms: 1000 },
    stop: { max_duration_s: null, on_mouse_move: true, conditions: [] },
    guard: null,
    keyword: null,
  };
}

/** The quick way from a text: paste it, then click a point or press Enter. */
export function quickDraft(text: string, then: "enter" | "click"): Automation {
  const a = emptyAutomation();
  const first = text.trim().split("\n")[0] ?? "";
  a.name = first.length > 30 ? `${first.slice(0, 30)}…` : first || t("auto.untitled");
  // Click into the field first, paste, then send.
  a.steps = [emptyStep("click_at"), { type: "paste", text }];
  a.steps.push(then === "enter" ? { type: "key", keys: "Enter" } : emptyStep("click_at"));
  return a;
}

/** The keyword message for the editor, or `null` (also for no keyword). */
export function keywordProblemText(a: Automation, list: readonly Automation[]): string | null {
  const p = keywordProblem(a.keyword ?? "", list, a.id);
  if (!p) return null;
  const kw = (a.keyword ?? "").trim().toLowerCase();
  if (p.code === "form") return t("auto.err.keyword_form", { n: MAX_KEYWORD_CHARS });
  if (p.code === "builtin") return t("auto.err.keyword_builtin", { kw });
  return t("auto.err.keyword_taken", { kw, name: p.name });
}

/** The paste text with `{text}` added at the caret (or the end). */
export function insertPlaceholder(text: string, at: number | null = null): string {
  const i = at === null || at < 0 || at > text.length ? text.length : at;
  return text.slice(0, i) + TEXT_PLACEHOLDER + text.slice(i);
}

/** What still blocks saving, or `null`. Rust checks again. `list` = the
 *  stored automations (for the keyword collision check). */
export function draftProblem(a: Automation, list: readonly Automation[] = []): string | null {
  if (!a.name.trim()) return t("auto.err.no_name");
  const kw = keywordProblemText(a, list);
  if (kw) return kw;
  if (a.steps.length === 0) return t("auto.err.no_steps");
  if (a.steps.length > MAX_STEPS) return t("auto.err.too_many_steps", { n: MAX_STEPS });
  if (a.repeat.interval_ms < MIN_INTERVAL_MS) return t("auto.err.interval", { ms: MIN_INTERVAL_MS });
  if (a.repeat.times !== null && a.repeat.times < 1) return t("auto.err.times");
  if (a.guard && !validBundleId(a.guard.bundle_id)) return t("auto.err.no_app");
  for (const [i, s] of a.steps.entries()) {
    const at = (err: string) => t("auto.err.step", { n: i + 1, err });
    if ((s.type === "click_at" || s.type === "move_to") && !s.at) return at(t("auto.err.no_point"));
    if (s.type === "paste" && !s.text) return at(t("auto.err.no_text"));
    if (s.type === "key" && !s.keys.trim()) return at(t("auto.err.no_key"));
    if (s.type === "wait" && !(s.ms > 0)) return at(t("auto.err.wait_too_long"));
    if (s.type === "action" && (!s.action || !actionComplete(s.action))) return at(t("auto.err.no_action"));
    if (s.type === "activate_app" && !validBundleId(s.app.trim())) return at(t("auto.err.no_app"));
  }
  return null;
}

/** The point as "x, y", or "in WhatsApp, bottom left" when pinned to a window. */
export function pointText(p: ScreenPoint | null): string {
  if (!p) return t("auto.no_point");
  if (p.window) {
    return t("auto.point.in_window", {
      app: p.window.app_name || p.window.app,
      corner: t(`auto.corner.${p.window.corner}` as MessageKey),
    });
  }
  return `${Math.round(p.x)}, ${Math.round(p.y)}`;
}

/** One line per step for the list. */
export function stepSummary(s: Step): string {
  const label = t(`auto.step.${s.type}` as MessageKey);
  switch (s.type) {
    case "click_at":
      return `${label} ${pointText(s.at)}${s.clicks > 1 ? ` ×${s.clicks}` : ""}`;
    case "move_to":
      return `${label} ${pointText(s.at)}`;
    case "paste": {
      const one = s.text.replace(/\s+/g, " ").trim();
      return `${label} „${one.length > 24 ? `${one.slice(0, 24)}…` : one}“`;
    }
    case "key":
      return `${label} ${s.keys}`;
    case "wait":
      return `${label} ${durationText(s.ms)}`;
    case "action":
      return label;
    case "activate_app":
      return `${label} ${s.name || s.app || "…"}`;
  }
}

export function durationText(ms: number): string {
  if (ms < 1000) return `${ms} ms`;
  const s = ms / 1000;
  if (s < 60) return `${Number.isInteger(s) ? s : s.toFixed(1)} s`;
  const m = s / 60;
  return `${Number.isInteger(m) ? m : m.toFixed(1)} min`;
}

/** "3 steps · every 1 s · 5×" */
export function automationSummary(a: Automation): string {
  const parts = [tn("auto.summary.steps", a.steps.length)];
  if (a.repeat.times !== 1) parts.push(t("auto.summary.every", { d: durationText(a.repeat.interval_ms) }));
  parts.push(a.repeat.times === null ? t("auto.summary.endless") : t("auto.summary.times", { n: a.repeat.times }));
  return parts.join(" · ");
}

export function reasonText(r: Reason): string {
  if (r.code === "step_failed") return t("auto.reason.step_failed", { err: r.detail });
  if (r.code === "condition") return t("auto.reason.condition", { what: r.detail });
  return t(`auto.reason.${r.code}` as MessageKey);
}

/** "2/5" or "7". */
export function progressText(p: Progress): string {
  return p.total === null ? String(p.runs) : `${p.runs}/${p.total}`;
}

/** Move a step up (-1) or down (+1); out of range = unchanged. */
export function moveStep(steps: Step[], i: number, dir: -1 | 1): Step[] {
  const j = i + dir;
  if (j < 0 || j >= steps.length) return steps;
  const next = steps.slice();
  [next[i], next[j]] = [next[j], next[i]];
  return next;
}

/**
 * Move the step at `from` so it ends up at index `to` (the index in the
 * result). Same position or an index outside the list = the same array back,
 * so a caller can tell "nothing changed" by identity.
 */
export function reorderSteps<T>(steps: readonly T[], from: number, to: number): T[] {
  const n = steps.length;
  const ok = (i: number) => Number.isInteger(i) && i >= 0 && i < n;
  if (!ok(from) || !ok(to) || from === to) return steps as T[];
  const next = steps.slice();
  const [moved] = next.splice(from, 1);
  next.splice(to, 0, moved);
  return next;
}

/** `auto <name>`: the automation whose name matches, exact first (lives in
 *  `automation-keyword.ts` so App.tsx can use it without this module). */
export { findByName } from "./automation-keyword";

// A reorder from the preview saves after a short pause; a run started in that
// pause must see the new order, so `automationRun` writes it first.
const pendingSaves = new Map<string, () => Promise<unknown>>();

/** Register (or clear with `null`) the not-yet-written save of an automation. */
export function setPendingSave(id: string, flush: (() => Promise<unknown>) | null): void {
  if (flush) pendingSaves.set(id, flush);
  else pendingSaves.delete(id);
}

/** Write a pending save now; nothing pending = resolves at once. */
export async function flushPendingSave(id: string): Promise<void> {
  const flush = pendingSaves.get(id);
  if (!flush) return;
  pendingSaves.delete(id);
  await flush();
}

// ── IPC ───────────────────────────────────────────────────────────────

export function automationList(): Promise<AutomationView> {
  return invoke("automation_list");
}
export function automationSave(automation: Automation): Promise<AutomationView> {
  const keyword = automation.keyword?.trim().toLowerCase() || null;
  return invoke("automation_save", { automation: { ...automation, keyword }, builtins: builtinKeywords() });
}
export function automationDelete(id: string): Promise<AutomationView> {
  return invoke("automation_delete", { id });
}
/** `text` fills `{text}` in the paste steps (a copy — nothing is stored). */
export async function automationRun(id: string, text: string | null = null): Promise<void> {
  // A reorder still waiting for its save would otherwise run in the old order.
  await flushPendingSave(id);
  return invoke("automation_run", { id, text });
}
export function automationStop(): Promise<void> {
  return invoke("automation_stop");
}
export function automationPickPoint(): Promise<void> {
  return invoke("automation_pick_point");
}
/** The loupe in point mode: the click took the pointer position. */
export function colorLoupePickPoint(): Promise<void> {
  return invoke("color_loupe_pick_point");
}
