/**
 * Modifier keys (`modkeys.rs`): double-tap a modifier, the hyper key, and
 * moving windows with modifiers + mouse. Rust validates on save; this file
 * holds what the editor shows before it asks.
 */
import { t } from "./i18n";
import { actionComplete, type BindingAction } from "./gesture-bindings";
import { MOD_KEYS, modLabel, type RuleMods } from "./mouse-rules";

export type ModKey = "ctrl" | "alt" | "shift" | "meta";
export const MOD_TAP_KEYS: ModKey[] = ["meta", "alt", "ctrl", "shift"];
/** Mirrors `MAX_TAP_RULES` in `modkeys.rs` (pinned by a test). */
export const MAX_TAP_RULES = 16;

export interface ModTapRule {
  id: string;
  key: ModKey;
  action: BindingAction;
  app: string | null;
  app_name: string | null;
  enabled: boolean;
}

export interface ModKeysConfig {
  hyper: boolean;
  hyper_escape: boolean;
  drag: boolean;
  drag_mods: RuleMods;
  resize_mods: RuleMods;
  taps: ModTapRule[];
}

export function newTapRule(): ModTapRule {
  return { id: "", key: "meta", action: { type: "mute_toggle" }, app: null, app_name: null, enabled: true };
}

/** "⌘ ⌘" — the key, twice. */
export function tapLabel(key: ModKey): string {
  const k = modLabel(key);
  return `${k} ${k}`;
}

/** "⌃⌘" — a combination for moving windows. */
export function comboLabel(m: RuleMods): string {
  return MOD_KEYS.filter((k) => m[k]).map(modLabel).join("") || "—";
}

/** Mirrors the rules in `modkeys::validate` for the drag combinations. */
export function dragProblem(c: Pick<ModKeysConfig, "drag_mods" | "resize_mods">): string | null {
  const ok = (m: RuleMods) => m.ctrl || m.alt || m.meta;
  if (!ok(c.drag_mods) || !ok(c.resize_mods)) return t("modkeys.missing.drag_mods");
  if (MOD_KEYS.every((k) => c.drag_mods[k] === c.resize_mods[k])) return t("modkeys.missing.drag_same");
  return null;
}

export function tapRuleMissing(r: ModTapRule): string | null {
  if (r.app !== null && !r.app.trim()) return t("gesture.missing.app");
  if (!actionComplete(r.action)) return t("gesture.missing.details");
  return null;
}

/** Ids of enabled rules on the same key in the same place. */
export function conflictingTapIds(list: ModTapRule[]): Set<string> {
  const out = new Set<string>();
  const scope = (r: ModTapRule) => (r.app ?? "").toLowerCase();
  list.forEach((a, i) =>
    list.slice(i + 1).forEach((b) => {
      if (a.enabled && b.enabled && a.key === b.key && scope(a) === scope(b)) {
        out.add(a.id);
        out.add(b.id);
      }
    }),
  );
  return out;
}
