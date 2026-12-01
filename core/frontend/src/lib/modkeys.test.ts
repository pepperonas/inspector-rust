import { beforeAll, describe, expect, it } from "vitest";
import { MAX_TAP_RULES, MOD_TAP_KEYS, conflictingTapIds, dragProblem, newTapRule, tapRuleMissing } from "./modkeys";
import { NO_MODS } from "./mouse-rules";

let RUST = "";
beforeAll(async () => {
  const { readFileSync } = (await import("node:" + "fs")) as unknown as {
    readFileSync(path: string, encoding: "utf8"): string;
  };
  const cwd = (globalThis as unknown as { process: { cwd(): string } }).process.cwd();
  RUST = readFileSync(`${cwd}/../rust-lib/src/modkeys.rs`, "utf8");
});

const CTRL_CMD = { ...NO_MODS, ctrl: true, meta: true };
const CTRL_ALT = { ...NO_MODS, ctrl: true, alt: true };

describe("modifier keys", () => {
  it("mirrors the limits and keys of modkeys.rs", () => {
    expect(RUST).toContain(`pub const MAX_TAP_RULES: usize = ${MAX_TAP_RULES};`);
    const keys = RUST.split("pub enum ModKey {")[1].split("}")[0].match(/[A-Z][a-z]+/g)!.map((k) => k.toLowerCase());
    expect([...MOD_TAP_KEYS].sort()).toEqual([...keys].sort());
    // The defaults in Rust are the ones the editor starts from.
    expect(RUST).toContain("RuleMods { ctrl: true, meta: true, ..RuleMods::default() }");
    expect(RUST).toContain("RuleMods { ctrl: true, alt: true, ..RuleMods::default() }");
  });

  it("moving windows needs Ctrl, Alt or Cmd and two different combinations", () => {
    expect(dragProblem({ drag_mods: CTRL_CMD, resize_mods: CTRL_ALT })).toBeNull();
    expect(dragProblem({ drag_mods: { ...NO_MODS, shift: true }, resize_mods: CTRL_ALT })).not.toBeNull();
    expect(dragProblem({ drag_mods: CTRL_CMD, resize_mods: { ...CTRL_CMD } })).not.toBeNull();
  });

  it("finds twins and missing details", () => {
    const a = { ...newTapRule(), id: "a" };
    expect([...conflictingTapIds([a, { ...newTapRule(), id: "b" }])].sort()).toEqual(["a", "b"]);
    expect(conflictingTapIds([a, { ...newTapRule(), id: "b", key: "alt" }]).size).toBe(0);
    expect(conflictingTapIds([a, { ...newTapRule(), id: "b", app: "com.apple.Safari" }]).size).toBe(0);
    expect(tapRuleMissing(a)).toBeNull();
    expect(tapRuleMissing({ ...a, action: { type: "shell", command: "" } })).not.toBeNull();
  });
});
