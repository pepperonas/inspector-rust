/**
 * Mouse rules: a mouse button or a wheel step, alone or with modifier keys,
 * runs an action — everywhere or in one app. The rules are checked in Rust
 * (`mouse.rs`); this file holds what the editor needs before it asks.
 */
import { t } from "./i18n";
import { CURRENT_PLATFORM } from "./platform";
import { actionComplete, type BindingAction } from "./gesture-bindings";

export type WheelDir = "up" | "down" | "left" | "right";
export type MouseTrigger = { type: "button"; button: number } | { type: "wheel"; dir: WheelDir };

export interface RuleMods {
  ctrl: boolean;
  shift: boolean;
  alt: boolean;
  meta: boolean;
}

export interface MouseRule {
  id: string;
  trigger: MouseTrigger;
  mods: RuleMods;
  action: BindingAction;
  app: string | null;
  app_name: string | null;
  enabled: boolean;
}

/** Mirror `MAX_RULES` / `MAX_BUTTON` in `mouse.rs` (pinned by a test). */
export const MAX_MOUSE_RULES = 64;
export const MAX_MOUSE_BUTTON = 31;

export const WHEEL_DIRS: WheelDir[] = ["up", "down", "left", "right"];
export const MOD_KEYS: (keyof RuleMods)[] = ["ctrl", "alt", "shift", "meta"];
/** Buttons with a name of their own; higher ones are "Button N". */
const NAMED_BUTTON_KEYS = ["mouse.button.0", "mouse.button.1", "mouse.button.2", "mouse.button.3", "mouse.button.4"] as const;
/** The highest button number the editor offers (1-based 8 = "Button 8"). */
export const OFFERED_BUTTONS = [0, 1, 2, 3, 4, 5, 6, 7];

export const NO_MODS: RuleMods = { ctrl: false, shift: false, alt: false, meta: false };

export function newMouseRule(): MouseRule {
  return { id: "", trigger: { type: "button", button: 2 }, mods: { ...NO_MODS }, action: { type: "mute_toggle" }, app: null, app_name: null, enabled: true };
}

/** Mirrors `needs_modifier` in `mouse.rs`: left/right button and the vertical
 *  wheel do everyday work and need Ctrl, Alt or Cmd. */
export function needsModifier(tr: MouseTrigger): boolean {
  return tr.type === "button" ? tr.button <= 1 : tr.dir === "up" || tr.dir === "down";
}

export function triggerAllowed(tr: MouseTrigger, mods: RuleMods): boolean {
  return !needsModifier(tr) || mods.ctrl || mods.alt || mods.meta;
}

/** A stable key for a trigger (select value, comparisons). */
export function triggerKey(tr: MouseTrigger): string {
  return tr.type === "button" ? `button:${tr.button}` : `wheel:${tr.dir}`;
}

export function triggerFromKey(key: string): MouseTrigger | null {
  const [kind, value] = key.split(":");
  if (kind === "button" && /^\d+$/.test(value ?? "")) {
    const button = Number(value);
    return button <= MAX_MOUSE_BUTTON ? { type: "button", button } : null;
  }
  if (kind === "wheel" && (WHEEL_DIRS as string[]).includes(value ?? "")) return { type: "wheel", dir: value as WheelDir };
  return null;
}

export function triggerLabel(tr: MouseTrigger): string {
  if (tr.type === "wheel") return t(`mouse.wheel.${tr.dir}`);
  const named = NAMED_BUTTON_KEYS[tr.button];
  return named ? t(named) : t("mouse.button.n", { n: tr.button + 1 });
}

const MOD_GLYPH: Record<keyof RuleMods, string> = { ctrl: "⌃", alt: "⌥", shift: "⇧", meta: "⌘" };
const MOD_WORD: Record<keyof RuleMods, string> = { ctrl: "Ctrl", alt: "Alt", shift: "Shift", meta: "Win" };

export function modLabel(mod: keyof RuleMods): string {
  return CURRENT_PLATFORM === "mac" ? MOD_GLYPH[mod] : MOD_WORD[mod];
}

/** "⌥ Middle button" — what the user holds and presses. */
export function ruleLabel(r: Pick<MouseRule, "trigger" | "mods">): string {
  const mods = MOD_KEYS.filter((m) => r.mods[m]).map(modLabel);
  const sep = CURRENT_PLATFORM === "mac" ? "" : "+";
  const lead = mods.length ? mods.join(sep) + (CURRENT_PLATFORM === "mac" ? " " : "+") : "";
  return lead + triggerLabel(r.trigger);
}

function sameMods(a: RuleMods, b: RuleMods): boolean {
  return MOD_KEYS.every((m) => a[m] === b[m]);
}

function sameScope(a: MouseRule, b: MouseRule): boolean {
  if (a.app === null || b.app === null) return a.app === b.app;
  return a.app.toLowerCase() === b.app.toLowerCase();
}

/** Ids of enabled rules that share trigger and modifiers in the same scope. */
export function conflictingMouseRuleIds(list: MouseRule[]): Set<string> {
  const out = new Set<string>();
  list.forEach((a, i) => {
    list.slice(i + 1).forEach((b) => {
      if (a.enabled && b.enabled && sameScope(a, b) && sameMods(a.mods, b.mods) && triggerKey(a.trigger) === triggerKey(b.trigger)) {
        out.add(a.id);
        out.add(b.id);
      }
    });
  });
  return out;
}

/** What still has to be filled in before a rule can be saved, or null. */
export function mouseRuleMissing(r: MouseRule): string | null {
  if (!triggerAllowed(r.trigger, r.mods)) return t("mouse.missing.modifier");
  if (r.app !== null && !r.app.trim()) return t("gesture.missing.app");
  if (!actionComplete(r.action)) return t("gesture.missing.details");
  return null;
}
