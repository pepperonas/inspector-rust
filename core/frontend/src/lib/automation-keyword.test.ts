import { beforeAll, describe, expect, it } from "vitest";
import { COMMANDS } from "./commands";
import {
  HIDDEN_KEYWORDS,
  MAX_KEYWORD_CHARS,
  TEXT_PLACEHOLDER,
  builtinKeywords,
  findByName,
  isBuiltinKeyword,
  keywordProblem,
  matchAutomationKeyword,
  renderText,
  suggestAutomationKeywords,
  usesText,
  validKeywordForm,
  type KeywordAutomation,
} from "./automation-keyword";
import { HIDDEN_TRIGGERS } from "./feature-extras";

let RUST = "";
let APP = "";
let CMDS = "";
beforeAll(async () => {
  const { readFileSync } = (await import("node:" + "fs")) as unknown as {
    readFileSync(path: string, encoding: "utf8"): string;
  };
  const cwd = (globalThis as unknown as { process: { cwd(): string } }).process.cwd();
  RUST = readFileSync(`${cwd}/../rust-lib/src/automation/mod.rs`, "utf8");
  CMDS = readFileSync(`${cwd}/../rust-lib/src/commands.rs`, "utf8");
  APP = readFileSync(`${cwd}/src/App.tsx`, "utf8");
});

function auto(id: string, keyword: string | null, text = "{text}", name = `A ${id}`): KeywordAutomation {
  return { id, name, keyword, steps: [{ type: "click_at" }, { type: "paste", text }, { type: "key" }] };
}

const list = [auto("a1", "wa", "{text}", "WhatsApp senden"), auto("a2", "sig", "Gruß, Martin", "Signatur")];

describe("keyword form", () => {
  it("mirrors the Rust constants", () => {
    expect(RUST).toContain(`pub const MAX_KEYWORD_CHARS: usize = ${MAX_KEYWORD_CHARS};`);
    expect(RUST).toContain(`pub const TEXT_PLACEHOLDER: &str = "${TEXT_PLACEHOLDER}";`);
  });

  it("accepts 1–16 lower-case letters and digits only", () => {
    for (const ok of ["wa", "a", "send2", "abcdefghijklmnop"]) expect(validKeywordForm(ok)).toBe(true);
    for (const bad of ["", "WA", "w a", "w-a", "wä", "abcdefghijklmnopq", "wa!"]) expect(validKeywordForm(bad)).toBe(false);
  });
});

describe("collisions with built-in commands", () => {
  it("every catalogue keyword and alias is built in", () => {
    for (const c of COMMANDS) {
      expect(isBuiltinKeyword(c.keyword), c.keyword).toBe(true);
      expect(builtinKeywords()).toContain(c.keyword.toLowerCase());
    }
  });

  it("hidden triggers count too (games, 2fa, equalizer prefixes)", () => {
    for (const h of HIDDEN_TRIGGERS.filter((x) => /^[a-z0-9]+$/.test(x))) {
      expect(HIDDEN_KEYWORDS, h).toContain(h);
    }
    expect(isBuiltinKeyword("eq")).toBe(true);
    expect(isBuiltinKeyword("equa")).toBe(true);
    expect(builtinKeywords()).toContain("eq");
    expect(isBuiltinKeyword("wa")).toBe(false);
  });

  it("keywordProblem: form, built-in, taken by another, own keyword fine", () => {
    expect(keywordProblem("", list, "x")).toBeNull();
    expect(keywordProblem("w a", list, "x")).toEqual({ code: "form" });
    expect(keywordProblem("auto", list, "x")).toEqual({ code: "builtin" });
    expect(keywordProblem("KILL", list, "x")).toEqual({ code: "builtin" });
    expect(keywordProblem("wa", list, "a9")).toEqual({ code: "taken", name: "WhatsApp senden" });
    expect(keywordProblem("wa", list, "a1")).toBeNull();
    expect(keywordProblem("send", list, "a9")).toBeNull();
  });
});

describe("renderText / usesText (mirror Rust)", () => {
  it("matrix", () => {
    expect(renderText("{text}", "hallo")).toBe("hallo");
    expect(renderText("Hi {text}, {text}", "Ana")).toBe("Hi Ana, Ana");
    expect(renderText("fixed", "ignored")).toBe("fixed");
    expect(renderText("{{text}}", "x")).toBe("{text}");
    expect(renderText("a {{ b }} c", "x")).toBe("a { b } c");
    expect(renderText("{other} {text}", "ä")).toBe("{other} ä");
    expect(renderText("{text", "x")).toBe("{text");
  });

  it("only a real placeholder in a paste step counts", () => {
    expect(usesText(auto("1", "a", "x {text}"))).toBe(true);
    expect(usesText(auto("1", "a", "{{text}}"))).toBe(false);
    expect(usesText(auto("1", "a", "plain"))).toBe(false);
    expect(usesText({ id: "1", name: "k", steps: [{ type: "key", text: "{text}" }] })).toBe(false);
  });
});

describe("matchAutomationKeyword", () => {
  it("matches the exact first word and returns the rest as text", () => {
    expect(matchAutomationKeyword("wa hello world", list)).toEqual({ automation: list[0], text: "hello world" });
    expect(matchAutomationKeyword("wa", list)).toEqual({ automation: list[0], text: "" });
    expect(matchAutomationKeyword("  WA   hallo  Welt  ", list)).toEqual({ automation: list[0], text: "hallo  Welt" });
  });

  it("never matches a prefix or a longer word", () => {
    expect(matchAutomationKeyword("w hello", list)).toBeNull();
    expect(matchAutomationKeyword("wax hello", list)).toBeNull();
    expect(matchAutomationKeyword("si", list)).toBeNull();
    expect(matchAutomationKeyword("", list)).toBeNull();
  });

  it("a built-in keyword wins over an older stored automation claiming it", () => {
    const old = [auto("a1", "kill")];
    expect(matchAutomationKeyword("kill safari", old)).toBeNull();
  });

  it("ignores automations without a keyword", () => {
    expect(matchAutomationKeyword("a1 x", [auto("a1", null)])).toBeNull();
  });
});

describe("suggestAutomationKeywords", () => {
  const long = [auto("a1", "whatsapp"), auto("a2", "wetter2"), auto("a3", "wa")];
  it("suggests keywords being typed, not exact ones, from 2 letters", () => {
    expect(suggestAutomationKeywords("w", long)).toEqual([]);
    expect(suggestAutomationKeywords("wh", long).map((a) => a.keyword)).toEqual(["whatsapp"]);
    expect(suggestAutomationKeywords("wa", long).map((a) => a.keyword)).toEqual([]);
    expect(suggestAutomationKeywords("wh x", long)).toEqual([]);
  });
});

describe("App wiring", () => {
  it("the automation row ranks above the app-launcher hit", () => {
    const run = APP.indexOf("...(automationRunEntry ? [automationRunEntry] : [])");
    const sug = APP.indexOf("...automationSuggestionEntries,");
    const app = APP.indexOf("...(appEntry ? [appEntry] : [])");
    expect(run).toBeGreaterThan(-1);
    expect(sug).toBeGreaterThan(-1);
    expect(app).toBeGreaterThan(-1);
    expect(run).toBeLessThan(app);
    expect(sug).toBeLessThan(app);
  });

  it("a complete built-in command suppresses the automation row", () => {
    const body = APP.slice(APP.indexOf("const automationRunEntry"), APP.indexOf("const automationSuggestionEntries"));
    expect(body).toMatch(/if \(parsedCommand\) return null;/);
  });

  it("the automation list is re-read when Rust reports a change", () => {
    expect(APP).toContain('useTauriEvent("automation-changed"');
    expect(CMDS).toContain('pub const AUTOMATION_CHANGED_EVENT: &str = "automation-changed";');
  });

  it("`auto <name>` naming an automation shows its preview, and Enter runs it", () => {
    expect(APP).toMatch(/autoMode && autoHit && !autoFocus \? \(\s*<div[^>]*>\s*<AutomationCommandPreview/);
    const branch = APP.slice(APP.indexOf('} else if (commandKind === "auto") {'));
    const head = branch.slice(0, branch.indexOf("setAutoMode(true);"));
    expect(head).toContain("findByName(automations, arg)");
    expect(head).toContain("automationRun(hit.id)");
  });
});

describe("findByName", () => {
  const list = [
    { name: "Senden" },
    { name: "Sen" },
  ];
  it("prefers the exact name, then a prefix, ignoring case and spaces", () => {
    expect(findByName(list, " SEN ")?.name).toBe("Sen");
    expect(findByName(list, "send")?.name).toBe("Senden");
    expect(findByName(list, "x")).toBeNull();
    expect(findByName(list, "  ")).toBeNull();
  });
});
