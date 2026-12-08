import { describe, expect, it } from "vitest";
import { appendOutput, filterSettings, historyStep, pushHistory, tcpSpec, undoOf } from "./adb-work";
import { adbTarget } from "./adb-target";

describe("shell helpers", () => {
  it("history skips repeats and is capped", () => {
    expect(pushHistory(["ls"], "ls")).toEqual(["ls"]);
    expect(pushHistory(["ls"], "  id ")).toEqual(["ls", "id"]);
    expect(pushHistory(["a", "b", "c"], "d", 3)).toEqual(["b", "c", "d"]);
    expect(pushHistory(["a"], "   ")).toEqual(["a"]);
  });
  it("history steps stop at both ends", () => {
    expect(historyStep(["a", "b"], 2, -1)).toBe(1);
    expect(historyStep(["a", "b"], 0, -1)).toBe(0);
    expect(historyStep(["a", "b"], 2, 1)).toBe(2);
  });
  it("output drops whole old lines past the cap", () => {
    expect(appendOutput("one\ntwo\n", "three\n", 12)).toBe("two\nthree\n");
    expect(appendOutput("one\ntwo\n", "three\n", 7)).toBe("three\n");
    expect(appendOutput("a", "b", 10)).toBe("ab");
  });
});

describe("settings helpers", () => {
  it("search finds key or value", () => {
    const l = [
      { key: "airplane_mode_on", value: "0" },
      { key: "font_scale", value: "1.15" },
    ];
    expect(filterSettings(l, "AIRPLANE").map((s) => s.key)).toEqual(["airplane_mode_on"]);
    expect(filterSettings(l, "1.15").map((s) => s.key)).toEqual(["font_scale"]);
    expect(filterSettings(l, "")).toHaveLength(2);
  });
  it("undo writes the old value, or deletes what did not exist", () => {
    expect(undoOf({ ns: "global", key: "k", before: "1", after: "0" })).toEqual({ ns: "global", key: "k", value: "1" });
    expect(undoOf({ ns: "secure", key: "new", before: null, after: "x" }).value).toBeNull();
  });
});

describe("ports helpers + popup words", () => {
  it("port input → tcp spec", () => {
    expect(tcpSpec("9222")).toBe("tcp:9222");
    expect(tcpSpec("tcp:8081")).toBe("tcp:8081");
    expect(tcpSpec("0")).toBeNull();
    expect(tcpSpec("0", true)).toBe("tcp:0");
    for (const bad of ["70000", "-1", "80;id", "", "abc"]) expect(tcpSpec(bad), bad).toBeNull();
  });
  it("`adb shell`, `adb einstellungen`, `adb ports` open their tabs", () => {
    expect(adbTarget("shell").action).toBe("shell");
    expect(adbTarget("terminal").action).toBe("shell");
    expect(adbTarget("einstellungen").action).toBe("settings");
    expect(adbTarget("ports").action).toBe("ports");
    expect(adbTarget("devtools").action).toBe("ports");
    // Existing words keep their meaning.
    expect(adbTarget("settings").view).toBe("control");
    expect(adbTarget("ein").view).toBe("remote");
  });
});
