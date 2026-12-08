import { invoke } from "@tauri-apps/api/core";
import { actionComplete, type BindingAction } from "./gesture-bindings";
import { t, tn, type MessageKey } from "./i18n";

/**
 * Automations — the editor side of `core/rust-lib/src/automation/`.
 *
 * Extending: a new step kind is one entry in `STEP_KINDS` + `emptyStep` +
 * the editor field in `AutomationPanel` + `auto.step.<kind>` in both locale
 * files. Rust's `every_kind_is_known_to_the_runner_the_editor_and_the_labels`
 * fails when this list or a label misses a step the runner knows.
 */

export interface ScreenPoint {
  x: number;
  y: number;
  display?: string | null;
}

export type Button = "left" | "right" | "middle";

export type Step =
  | { type: "click_at"; at: ScreenPoint | null; button: Button; clicks: number }
  | { type: "move_to"; at: ScreenPoint | null }
  | { type: "paste"; text: string }
  | { type: "key"; keys: string }
  | { type: "wait"; ms: number }
  | { type: "action"; action: BindingAction | null };

export type StepKind = Step["type"];

/** Every step kind, in the order the editor offers them. */
export const STEP_KINDS: readonly StepKind[] = ["click_at", "move_to", "paste", "key", "wait", "action"];

export interface Automation {
  id: string;
  name: string;
  steps: Step[];
  repeat: { times: number | null; interval_ms: number };
  stop: { max_duration_s: number | null; on_mouse_move: boolean; conditions: unknown[] };
  guard: { bundle_id: string; name?: string | null } | null;
}

export type Reason =
  | { code: "esc" | "stopped" | "done" | "max_duration" | "mouse_moved" | "app_left" | "display_gone" }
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
  }
}

export function emptyAutomation(): Automation {
  return {
    id: "",
    name: "",
    steps: [],
    repeat: { times: 1, interval_ms: 1000 },
    stop: { max_duration_s: null, on_mouse_move: true, conditions: [] },
    guard: null,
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

/** What still blocks saving, or `null`. Rust checks again. */
export function draftProblem(a: Automation): string | null {
  if (!a.name.trim()) return t("auto.err.no_name");
  if (a.steps.length === 0) return t("auto.err.no_steps");
  if (a.steps.length > MAX_STEPS) return t("auto.err.too_many_steps", { n: MAX_STEPS });
  if (a.repeat.interval_ms < MIN_INTERVAL_MS) return t("auto.err.interval", { ms: MIN_INTERVAL_MS });
  if (a.repeat.times !== null && a.repeat.times < 1) return t("auto.err.times");
  for (const [i, s] of a.steps.entries()) {
    const at = (err: string) => t("auto.err.step", { n: i + 1, err });
    if ((s.type === "click_at" || s.type === "move_to") && !s.at) return at(t("auto.err.no_point"));
    if (s.type === "paste" && !s.text) return at(t("auto.err.no_text"));
    if (s.type === "key" && !s.keys.trim()) return at(t("auto.err.no_key"));
    if (s.type === "wait" && !(s.ms > 0)) return at(t("auto.err.wait_too_long"));
    if (s.type === "action" && (!s.action || !actionComplete(s.action))) return at(t("auto.err.no_action"));
  }
  return null;
}

/** The point as "x, y". */
export function pointText(p: ScreenPoint | null): string {
  return p ? `${Math.round(p.x)}, ${Math.round(p.y)}` : t("auto.no_point");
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

/** `auto <name>`: the automation whose name matches, exact first. */
export function findByName(list: Automation[], name: string): Automation | null {
  const q = name.trim().toLowerCase();
  if (!q) return null;
  return list.find((a) => a.name.toLowerCase() === q) ?? list.find((a) => a.name.toLowerCase().startsWith(q)) ?? null;
}

// ── IPC ───────────────────────────────────────────────────────────────

export function automationList(): Promise<AutomationView> {
  return invoke("automation_list");
}
export function automationSave(automation: Automation): Promise<AutomationView> {
  return invoke("automation_save", { automation });
}
export function automationDelete(id: string): Promise<AutomationView> {
  return invoke("automation_delete", { id });
}
export function automationRun(id: string): Promise<void> {
  return invoke("automation_run", { id });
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
