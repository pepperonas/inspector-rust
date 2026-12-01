import { describe, expect, it } from "vitest";
import { buildRows, filterRows, groupRows } from "./cheatsheet";
import { NO_MODS } from "./mouse-rules";

const src = {
  gestures: [{ id: "b1", trigger: { kind: "swipe_up" as const, fingers: 3 }, action: { type: "volume_up" as const }, app: null, app_name: null, enabled: true, typing_guard: true }],
  keys: [{ id: "k1", keys: "Ctrl+Alt+KeyM", action: { type: "mute_toggle" as const }, app: "com.apple.Safari", app_name: "Safari", enabled: false }],
  mouse: [{ id: "m1", trigger: { type: "button" as const, button: 2 }, mods: NO_MODS, action: { type: "next_tab" as const }, app: null, app_name: null, enabled: true }],
  modkeys: {
    hyper: true,
    hyper_escape: true,
    drag: true,
    drag_mods: { ...NO_MODS, ctrl: true, meta: true },
    resize_mods: { ...NO_MODS, ctrl: true, alt: true },
    taps: [{ id: "d1", key: "meta" as const, action: { type: "prev_tab" as const }, app: null, app_name: null, enabled: true }],
  },
  logi: { dpi: null, wheel: null, invert: null, nav_buttons: true, buttons: { "195": { press: { type: "mute_toggle" as const }, left: { type: "prev_tab" as const } } } },
};

describe("cheat sheet", () => {
  it("lists every kind of binding in its group", () => {
    const rows = buildRows(src);
    const groups = groupRows(rows).map((g) => g.group);
    expect(groups).toEqual(["Gestures", "Keyboard rules", "Mouse rules", "Modifier keys", "Logitech mouse"]);
    // Double tap + hyper + move + resize.
    expect(groupRows(rows).find((g) => g.group === "Modifier keys")!.rows).toHaveLength(4);
    expect(groupRows(rows).find((g) => g.group === "Logitech mouse")!.rows).toHaveLength(2);
    const key = rows.find((r) => r.group === "Keyboard rules")!;
    expect(key.where).toContain("Safari");
    expect(key.enabled).toBe(false);
  });

  it("leaves out modifier-key parts that are off", () => {
    const rows = buildRows({ modkeys: { ...src.modkeys, hyper: false, drag: false, taps: [] } });
    expect(rows).toHaveLength(0);
  });

  it("filters by every word, without caring about case or accents", () => {
    const rows = buildRows(src);
    expect(filterRows(rows, "")).toHaveLength(rows.length);
    expect(filterRows(rows, "safari").map((r) => r.group)).toEqual(["Keyboard rules"]);
    expect(filterRows(rows, "MOUSE middle")).toHaveLength(1);
    expect(filterRows(rows, "nothing-like-this")).toHaveLength(0);
  });
});
