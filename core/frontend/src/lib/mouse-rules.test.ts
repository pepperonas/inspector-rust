import { beforeAll, describe, expect, it } from "vitest";
import {
  MAX_MOUSE_BUTTON,
  MAX_MOUSE_RULES,
  NO_MODS,
  OFFERED_BUTTONS,
  WHEEL_DIRS,
  conflictingMouseRuleIds,
  mouseRuleMissing,
  needsModifier,
  newMouseRule,
  ruleLabel,
  triggerAllowed,
  triggerFromKey,
  triggerKey,
  triggerLabel,
  type MouseRule,
  type MouseTrigger,
} from "./mouse-rules";
import en from "../locales/en.json";
import de from "../locales/de.json";

let RUST = "";
beforeAll(async () => {
  const { readFileSync } = (await import("node:" + "fs")) as unknown as {
    readFileSync(path: string, encoding: "utf8"): string;
  };
  const cwd = (globalThis as unknown as { process: { cwd(): string } }).process.cwd();
  RUST = readFileSync(`${cwd}/../rust-lib/src/mouse.rs`, "utf8");
});

const ALT = { ...NO_MODS, alt: true };
const button = (n: number): MouseTrigger => ({ type: "button", button: n });
const wheel = (dir: "up" | "down" | "left" | "right"): MouseTrigger => ({ type: "wheel", dir });
const rule = (id: string, patch: Partial<MouseRule> = {}): MouseRule => ({ ...newMouseRule(), id, ...patch });

describe("mouse rules", () => {
  it("everyday triggers need Ctrl, Alt or Cmd — Shift alone is not enough", () => {
    for (const tr of [button(0), button(1), wheel("up"), wheel("down")]) {
      expect(needsModifier(tr)).toBe(true);
      expect(triggerAllowed(tr, NO_MODS)).toBe(false);
      expect(triggerAllowed(tr, { ...NO_MODS, shift: true })).toBe(false);
      expect(triggerAllowed(tr, ALT)).toBe(true);
    }
    for (const tr of [button(2), button(4), wheel("left"), wheel("right")]) {
      expect(triggerAllowed(tr, NO_MODS)).toBe(true);
    }
  });

  it("a trigger survives the trip through its key", () => {
    for (const tr of [button(0), button(7), wheel("left"), wheel("down")]) {
      expect(triggerFromKey(triggerKey(tr))).toEqual(tr);
    }
    expect(triggerFromKey("button:99")).toBeNull();
    expect(triggerFromKey("wheel:sideways")).toBeNull();
    expect(triggerFromKey("nonsense")).toBeNull();
  });

  it("names buttons and wheel steps, with what is held in front", () => {
    expect(triggerLabel(button(2))).toBe("Middle button");
    expect(triggerLabel(button(5))).toBe("Button 6");
    expect(triggerLabel(wheel("left"))).toBe("Wheel left");
    expect(ruleLabel({ trigger: button(2), mods: NO_MODS })).toBe("Middle button");
    expect(ruleLabel({ trigger: wheel("up"), mods: ALT })).toMatch(/Wheel up$/);
    expect(ruleLabel({ trigger: wheel("up"), mods: ALT })).not.toBe("Wheel up");
  });

  it("marks active rules that share trigger, modifiers and place", () => {
    const a = rule("a");
    expect([...conflictingMouseRuleIds([a, rule("b")])].sort()).toEqual(["a", "b"]);
    expect(conflictingMouseRuleIds([a, rule("b", { mods: ALT })]).size).toBe(0);
    expect(conflictingMouseRuleIds([a, rule("b", { app: "com.apple.Safari" })]).size).toBe(0);
    expect(conflictingMouseRuleIds([a, rule("b", { enabled: false })]).size).toBe(0);
    expect(conflictingMouseRuleIds([rule("a", { app: "com.apple.safari" }), rule("b", { app: "com.apple.Safari" })]).size).toBe(2);
  });

  it("says what is missing before a rule can be saved", () => {
    expect(mouseRuleMissing(newMouseRule())).toBeNull();
    expect(mouseRuleMissing(rule("a", { trigger: button(0) }))).toContain("Ctrl");
    expect(mouseRuleMissing(rule("a", { trigger: button(0), mods: ALT }))).toBeNull();
    expect(mouseRuleMissing(rule("a", { action: { type: "shell", command: "" } }))).not.toBeNull();
    expect(mouseRuleMissing(rule("a", { app: " " }))).not.toBeNull();
  });

  it("mirrors the limits and names of mouse.rs and has a text for each", () => {
    expect(RUST).toContain(`pub const MAX_RULES: usize = ${MAX_MOUSE_RULES};`);
    expect(RUST).toContain(`pub const MAX_BUTTON: u8 = ${MAX_MOUSE_BUTTON};`);
    const dirs = RUST.split("pub enum WheelDir {")[1].split("}")[0].match(/[A-Z][a-z]+/g)!.map((d) => d.toLowerCase());
    expect(dirs).toEqual(WHEEL_DIRS);
    expect(RUST).toContain("MouseTrigger::Button { button } => button <= 1");
    for (const cat of [en, de] as Record<string, string>[]) {
      for (const d of WHEEL_DIRS) expect(cat[`mouse.wheel.${d}`]).toBeTruthy();
      for (const b of [0, 1, 2, 3, 4]) expect(cat[`mouse.button.${b}`]).toBeTruthy();
      expect(cat["mouse.button.n"]).toContain("{n}");
    }
    expect(Math.max(...OFFERED_BUTTONS)).toBeLessThanOrEqual(MAX_MOUSE_BUTTON);
  });
});
