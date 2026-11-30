/**
 * Keyboard rules: a shortcut runs an action — everywhere or in one app.
 * The rules themselves are checked in Rust (`keys.rs`); this file holds what
 * the editor needs before it asks: labels, what is still missing, and the
 * two checks that can be shown while editing.
 */
import { t } from "./i18n";
import { formatHotkey } from "./platform";
import { actionComplete, type BindingAction } from "./gesture-bindings";

export interface KeyRule {
  id: string;
  /** Hotkey-field format, e.g. `Ctrl+Alt+KeyK`. */
  keys: string;
  action: BindingAction;
  app: string | null;
  app_name: string | null;
  enabled: boolean;
}

/** Mirrors `MAX_RULES` in `keys.rs` (pinned by a test). */
export const MAX_KEY_RULES = 64;

export function newKeyRule(): KeyRule {
  return { id: "", keys: "", action: { type: "mute_toggle" }, app: null, app_name: null, enabled: true };
}

interface Parsed {
  ctrl: boolean;
  shift: boolean;
  alt: boolean;
  meta: boolean;
  code: string;
}

export function parseKeys(spec: string): Parsed | null {
  const parts = spec.split("+").map((p) => p.trim());
  const code = parts.pop();
  if (!code || parts.some((p) => !p)) return null;
  const mods = parts.map((p) => p.toLowerCase());
  const known = ["ctrl", "shift", "alt", "meta"];
  if (mods.some((m) => !known.includes(m))) return null;
  return {
    ctrl: mods.includes("ctrl"),
    shift: mods.includes("shift"),
    alt: mods.includes("alt"),
    meta: mods.includes("meta"),
    code,
  };
}

/** F1, F2 … — the keys that may be bound without a modifier. */
export function isFunctionKey(code: string): boolean {
  return /^F\d+$/.test(code);
}

/** Mirrors `chord_allowed` in `keys.rs`: Ctrl, Alt or Cmd, or a function key. */
export function keysAllowed(spec: string): boolean {
  const p = parseKeys(spec);
  return p !== null && (p.ctrl || p.alt || p.meta || isFunctionKey(p.code));
}

/** Alt (with or without Shift) plus a character key types a special
 *  character on macOS — the rule would take that character away. */
export function replacesCharacter(spec: string): boolean {
  const p = parseKeys(spec);
  if (!p || !p.alt || p.ctrl || p.meta) return false;
  return /^(Key[A-Z]|Digit\d|Minus|Equal|Bracket(Left|Right)|Backslash|Semicolon|Quote|Comma|Period|Slash|Backquote)$/.test(p.code);
}

/** Two specs name the same shortcut (modifier order does not matter). */
export function sameKeys(a: string, b: string): boolean {
  const x = parseKeys(a);
  const y = parseKeys(b);
  return (
    x !== null &&
    y !== null &&
    x.code === y.code &&
    x.ctrl === y.ctrl &&
    x.shift === y.shift &&
    x.alt === y.alt &&
    x.meta === y.meta
  );
}

function sameScope(a: KeyRule, b: KeyRule): boolean {
  if (a.app === null || b.app === null) return a.app === b.app;
  return a.app.toLowerCase() === b.app.toLowerCase();
}

/** Ids of enabled rules that share a shortcut in the same scope. */
export function conflictingRuleIds(list: KeyRule[]): Set<string> {
  const out = new Set<string>();
  list.forEach((a, i) => {
    list.slice(i + 1).forEach((b) => {
      if (a.enabled && b.enabled && sameScope(a, b) && sameKeys(a.keys, b.keys)) {
        out.add(a.id);
        out.add(b.id);
      }
    });
  });
  return out;
}

/** The shortcut as the user reads it (⌃⌥K on macOS). */
export function keysLabel(spec: string): string {
  return spec ? formatHotkey(spec) : t("keys.no_keys");
}

/** What still has to be filled in before a rule can be saved, or null. */
export function ruleMissing(r: KeyRule): string | null {
  if (!r.keys) return t("keys.missing.keys");
  if (!keysAllowed(r.keys)) return t("keys.missing.modifier");
  if (r.app !== null && !r.app.trim()) return t("gesture.missing.app");
  if (!actionComplete(r.action)) return t("gesture.missing.details");
  if (r.action.type === "shortcut" && sameKeys(r.action.keys, r.keys)) return t("keys.missing.self");
  return null;
}
