import { beforeAll, describe, expect, it } from "vitest";
import {
  MAX_KEY_RULES,
  conflictingRuleIds,
  isFunctionKey,
  keysAllowed,
  newKeyRule,
  parseKeys,
  replacesCharacter,
  ruleMissing,
  sameKeys,
  type KeyRule,
} from "./key-rules";

let RUST = "";
beforeAll(async () => {
  const { readFileSync } = (await import("node:" + "fs")) as unknown as {
    readFileSync(path: string, encoding: "utf8"): string;
  };
  const cwd = (globalThis as unknown as { process: { cwd(): string } }).process.cwd();
  RUST = readFileSync(`${cwd}/../rust-lib/src/keys.rs`, "utf8");
});

const rule = (keys: string, patch: Partial<KeyRule> = {}): KeyRule => ({ ...newKeyRule(), id: keys, keys, ...patch });

describe("key rules — shortcuts", () => {
  it("reads modifiers and the key", () => {
    expect(parseKeys("Ctrl+Alt+KeyK")).toEqual({ ctrl: true, alt: true, shift: false, meta: false, code: "KeyK" });
    expect(parseKeys("F13")).toEqual({ ctrl: false, alt: false, shift: false, meta: false, code: "F13" });
    expect(parseKeys("")).toBeNull();
    expect(parseKeys("Ctrl+")).toBeNull();
    expect(parseKeys("Hyper+KeyK")).toBeNull();
  });

  it("wants Ctrl, Alt or Cmd — a function key works alone", () => {
    expect(keysAllowed("KeyK")).toBe(false);
    expect(keysAllowed("Shift+KeyK")).toBe(false);
    expect(keysAllowed("Alt+KeyK")).toBe(true);
    expect(keysAllowed("Meta+Shift+Digit4")).toBe(true);
    expect(keysAllowed("F13")).toBe(true);
    expect(keysAllowed("Shift+F5")).toBe(true);
    expect(isFunctionKey("F")).toBe(false);
    expect(isFunctionKey("Fx")).toBe(false);
  });

  it("says when a rule takes a typed character away", () => {
    expect(replacesCharacter("Alt+KeyL")).toBe(true); // @ on a German layout
    expect(replacesCharacter("Alt+Shift+Digit7")).toBe(true);
    expect(replacesCharacter("Ctrl+Alt+KeyL")).toBe(false);
    expect(replacesCharacter("Alt+F5")).toBe(false);
    expect(replacesCharacter("Alt+ArrowLeft")).toBe(false);
  });

  it("compares shortcuts without caring about modifier order", () => {
    expect(sameKeys("Ctrl+Alt+KeyK", "Alt+Ctrl+KeyK")).toBe(true);
    expect(sameKeys("Ctrl+Alt+KeyK", "Ctrl+KeyK")).toBe(false);
    expect(sameKeys("Ctrl+KeyK", "Ctrl+KeyJ")).toBe(false);
    expect(sameKeys("", "")).toBe(false);
  });
});

describe("key rules — the list", () => {
  it("marks two active rules on one shortcut in the same place", () => {
    const a = rule("Ctrl+Alt+KeyK", { id: "a" });
    const b = rule("Alt+Ctrl+KeyK", { id: "b" });
    expect([...conflictingRuleIds([a, b])].sort()).toEqual(["a", "b"]);
    // Another app, or switched off: no conflict.
    expect(conflictingRuleIds([a, { ...b, app: "com.apple.Safari" }]).size).toBe(0);
    expect(conflictingRuleIds([a, { ...b, enabled: false }]).size).toBe(0);
    const s1 = { ...a, app: "com.apple.Safari" };
    const s2 = { ...b, app: "COM.APPLE.SAFARI" };
    expect(conflictingRuleIds([s1, s2]).size).toBe(2);
  });

  it("names what is still missing", () => {
    expect(ruleMissing(rule(""))).toBe("Record a shortcut");
    expect(ruleMissing(rule("KeyK"))).toContain("Ctrl, Alt or Cmd");
    expect(ruleMissing(rule("Ctrl+Alt+KeyK", { app: "" }))).toBe("Choose an app");
    expect(ruleMissing(rule("Ctrl+Alt+KeyK", { action: { type: "shell", command: " " } }))).not.toBeNull();
    expect(ruleMissing(rule("Ctrl+Alt+KeyK", { action: { type: "shortcut", keys: "Alt+Ctrl+KeyK" } }))).toContain("own shortcut");
    expect(ruleMissing(rule("Ctrl+Alt+KeyK"))).toBeNull();
    expect(ruleMissing(rule("Ctrl+Alt+KeyK", { action: { type: "shortcut", keys: "Meta+KeyT" } }))).toBeNull();
  });

  it("uses the limits and rules of the Rust side", () => {
    const rs = RUST;
    expect(rs).toContain(`pub const MAX_RULES: usize = ${MAX_KEY_RULES};`);
    expect(rs).toContain("mods.ctrl || mods.alt || mods.meta || is_function_key(code)");
  });
});
