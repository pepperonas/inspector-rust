/**
 * The cheat sheet (`cheatsheet` / `spickzettel`): every binding of the app —
 * gestures, keyboard rules, mouse rules, modifier keys, Logitech buttons —
 * as one list of rows. Pure: the panel loads, this file labels and filters.
 */
import { t } from "./i18n";
import { actionLabel, triggerLabel, type ActionContext, type GestureBinding } from "./gesture-bindings";
import { keysLabel, type KeyRule } from "./key-rules";
import { ruleLabel, type MouseRule } from "./mouse-rules";
import { comboLabel, tapLabel, type ModKeysConfig } from "./modkeys";
import { buttonName, type LogiConfig } from "./logi";

export interface CheatRow {
  group: string;
  trigger: string;
  action: string;
  where: string;
  enabled: boolean;
}

export interface CheatSources {
  gestures?: GestureBinding[];
  keys?: KeyRule[];
  mouse?: MouseRule[];
  modkeys?: ModKeysConfig;
  logi?: LogiConfig;
}

function place(app: string | null, appName: string | null): string {
  return app ? t("gesture.only_in", { app: appName ?? app }) : t("keys.everywhere");
}

export function buildRows(src: CheatSources, ctx: ActionContext = {}): CheatRow[] {
  const rows: CheatRow[] = [];
  const g = (key: "gestures" | "keys" | "mouse" | "modkeys" | "logi") => t(`cheat.group.${key}`);
  for (const b of src.gestures ?? []) {
    rows.push({ group: g("gestures"), trigger: triggerLabel(b.trigger), action: actionLabel(b.action, ctx), where: place(b.app, b.app_name), enabled: b.enabled });
  }
  for (const r of src.keys ?? []) {
    rows.push({ group: g("keys"), trigger: keysLabel(r.keys), action: actionLabel(r.action, ctx), where: place(r.app, r.app_name), enabled: r.enabled });
  }
  for (const r of src.mouse ?? []) {
    rows.push({ group: g("mouse"), trigger: ruleLabel(r), action: actionLabel(r.action, ctx), where: place(r.app, r.app_name), enabled: r.enabled });
  }
  const m = src.modkeys;
  if (m) {
    for (const r of m.taps) {
      rows.push({ group: g("modkeys"), trigger: tapLabel(r.key), action: actionLabel(r.action, ctx), where: place(r.app, r.app_name), enabled: r.enabled });
    }
    if (m.hyper) {
      rows.push({ group: g("modkeys"), trigger: t("cheat.hyper_trigger"), action: "⌃⌥⇧⌘", where: t("keys.everywhere"), enabled: true });
    }
    if (m.drag) {
      rows.push({ group: g("modkeys"), trigger: t("cheat.drag_trigger", { combo: comboLabel(m.drag_mods) }), action: t("cheat.drag_move"), where: t("keys.everywhere"), enabled: true });
      rows.push({ group: g("modkeys"), trigger: t("cheat.drag_trigger", { combo: comboLabel(m.resize_mods) }), action: t("cheat.drag_resize"), where: t("keys.everywhere"), enabled: true });
    }
  }
  for (const [cid, cfg] of Object.entries(src.logi?.buttons ?? {})) {
    const name = buttonName(Number(cid));
    if (cfg.press) rows.push({ group: g("logi"), trigger: t("logi.press_of", { button: name }), action: actionLabel(cfg.press, ctx), where: t("keys.everywhere"), enabled: true });
    for (const dir of ["up", "down", "left", "right"] as const) {
      const a = cfg[dir];
      if (a) rows.push({ group: g("logi"), trigger: t("logi.dir_of", { button: name, dir: t(`logi.dir.${dir}`) }), action: actionLabel(a, ctx), where: t("keys.everywhere"), enabled: true });
    }
  }
  return rows;
}

function fold(s: string): string {
  return s.normalize("NFD").replace(/[̀-ͯ]/g, "").toLowerCase();
}

/** Rows that contain every word of the query (trigger, action, place, group). */
export function filterRows(rows: CheatRow[], query: string): CheatRow[] {
  const words = fold(query).split(/\s+/).filter(Boolean);
  if (!words.length) return rows;
  return rows.filter((r) => {
    const hay = fold(`${r.group} ${r.trigger} ${r.action} ${r.where}`);
    return words.every((w) => hay.includes(w));
  });
}

/** Groups in first-seen order, with their rows. */
export function groupRows(rows: CheatRow[]): { group: string; rows: CheatRow[] }[] {
  const out: { group: string; rows: CheatRow[] }[] = [];
  for (const r of rows) {
    const g = out.find((x) => x.group === r.group);
    if (g) g.rows.push(r);
    else out.push({ group: r.group, rows: [r] });
  }
  return out;
}
