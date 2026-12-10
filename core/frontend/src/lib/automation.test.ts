import { beforeAll, describe, expect, it } from "vitest";
import {
  MAX_STEPS,
  MIN_INTERVAL_MS,
  STEP_KINDS,
  automationSummary,
  draftProblem,
  durationText,
  emptyAutomation,
  emptyStep,
  findByName,
  moveStep,
  progressText,
  reorderSteps,
  quickDraft,
  reasonText,
  activates,
  anchoredApp,
  pointFromPick,
  pointText,
  validBundleId,
  withActivation,
  type Automation,
  type WindowAnchor,
} from "./automation";

let RUST = "";
beforeAll(async () => {
  const { readFileSync } = (await import("node:" + "fs")) as unknown as {
    readFileSync(path: string, encoding: "utf8"): string;
  };
  const cwd = (globalThis as unknown as { process: { cwd(): string } }).process.cwd();
  RUST = readFileSync(`${cwd}/../rust-lib/src/automation/mod.rs`, "utf8");
});

function complete(): Automation {
  const a = emptyAutomation();
  a.name = "Senden";
  a.steps = [
    { type: "click_at", at: { x: 10, y: 20, display: "main" }, button: "left", clicks: 1 },
    { type: "paste", text: "hallo" },
    { type: "key", keys: "Enter" },
  ];
  return a;
}

describe("automation model mirrors Rust", () => {
  it("lists the same step kinds in the same order", () => {
    const m = RUST.match(/pub const STEP_KINDS: &\[&str\] = &\[([^\]]*)\]/);
    expect(m).not.toBeNull();
    const rust = [...m![1].matchAll(/"([a-z_]+)"/g)].map((x) => x[1]);
    expect(rust).toEqual([...STEP_KINDS]);
  });

  it("shares the interval floor and the step limit", () => {
    expect(RUST).toContain(`pub const MIN_INTERVAL_MS: u32 = ${MIN_INTERVAL_MS};`);
    expect(RUST).toContain(`pub const MAX_STEPS: usize = ${MAX_STEPS};`);
  });

  it("has an empty step for every kind, tagged with that kind", () => {
    for (const k of STEP_KINDS) expect(emptyStep(k).type).toBe(k);
  });
});

describe("quickDraft", () => {
  it("clicks into the field, pastes, then presses Enter", () => {
    const a = quickDraft("Guten Morgen\nzweite Zeile", "enter");
    expect(a.steps.map((s) => s.type)).toEqual(["click_at", "paste", "key"]);
    expect(a.steps[1]).toEqual({ type: "paste", text: "Guten Morgen\nzweite Zeile" });
    expect(a.steps[2]).toEqual({ type: "key", keys: "Enter" });
    expect(a.name).toBe("Guten Morgen");
  });

  it("ends with a second click when asked", () => {
    const a = quickDraft("x", "click");
    expect(a.steps.map((s) => s.type)).toEqual(["click_at", "paste", "click_at"]);
  });

  it("shortens a long first line for the name", () => {
    expect(quickDraft("a".repeat(50), "enter").name).toBe(`${"a".repeat(30)}…`);
  });

  it("is not ready to save until the point is picked", () => {
    expect(draftProblem(quickDraft("x", "enter"))).not.toBeNull();
  });
});

describe("draftProblem", () => {
  it("accepts a complete automation", () => {
    expect(draftProblem(complete())).toBeNull();
  });

  it("names the first gap", () => {
    const a = complete();
    a.name = " ";
    expect(draftProblem(a)).not.toBeNull();
    const b = complete();
    b.steps = [];
    expect(draftProblem(b)).not.toBeNull();
    const c = complete();
    c.repeat.interval_ms = MIN_INTERVAL_MS - 1;
    expect(draftProblem(c)).not.toBeNull();
    c.repeat.interval_ms = MIN_INTERVAL_MS;
    expect(draftProblem(c)).toBeNull();
    const d = complete();
    d.steps.push({ type: "action", action: null });
    expect(draftProblem(d)).not.toBeNull();
    const e = complete();
    e.steps[1] = { type: "paste", text: "" };
    expect(draftProblem(e)).not.toBeNull();
  });

  it("allows endless runs", () => {
    const a = complete();
    a.repeat.times = null;
    expect(draftProblem(a)).toBeNull();
  });
});

describe("helpers", () => {
  it("moves steps within bounds", () => {
    const s = complete().steps;
    expect(moveStep(s, 0, 1).map((x) => x.type)).toEqual(["paste", "click_at", "key"]);
    expect(moveStep(s, 0, -1)).toBe(s);
    expect(moveStep(s, 2, 1)).toBe(s);
  });

  it("reorders a step to its target index", () => {
    const s = ["a", "b", "c", "d"];
    expect(reorderSteps(s, 0, 3)).toEqual(["b", "c", "d", "a"]);
    expect(reorderSteps(s, 3, 0)).toEqual(["d", "a", "b", "c"]);
    expect(reorderSteps(s, 1, 2)).toEqual(["a", "c", "b", "d"]);
    expect(reorderSteps(s, 2, 1)).toEqual(["a", "c", "b", "d"]);
    // A copy: the input stays as it was.
    expect(s).toEqual(["a", "b", "c", "d"]);
  });

  it("returns the same array for no-op and invalid moves", () => {
    const s = ["a", "b", "c"];
    expect(reorderSteps(s, 1, 1)).toBe(s);
    expect(reorderSteps(s, -1, 0)).toBe(s);
    expect(reorderSteps(s, 0, 3)).toBe(s);
    expect(reorderSteps(s, 3, 0)).toBe(s);
    expect(reorderSteps(s, 0.5, 1)).toBe(s);
    expect(reorderSteps(s, Number.NaN, 1)).toBe(s);
    expect(reorderSteps([], 0, 0)).toEqual([]);
  });

  it("finds by exact name first, then by prefix", () => {
    const a = { ...complete(), id: "a1", name: "Senden" };
    const b = { ...complete(), id: "a2", name: "Sen" };
    expect(findByName([a, b], "sen")?.id).toBe("a2");
    expect(findByName([a, b], "send")?.id).toBe("a1");
    expect(findByName([a, b], "  ")).toBeNull();
    expect(findByName([a, b], "xyz")).toBeNull();
  });

  it("formats durations and progress", () => {
    expect(durationText(500)).toBe("500 ms");
    expect(durationText(1500)).toBe("1.5 s");
    expect(durationText(30_000)).toBe("30 s");
    expect(durationText(120_000)).toBe("2 min");
    expect(progressText({ id: "a", name: "n", runs: 2, total: 5, step: 0 })).toBe("2/5");
    expect(progressText({ id: "a", name: "n", runs: 7, total: null, step: 0 })).toBe("7");
  });

  it("summarises an automation", () => {
    const a = complete();
    a.repeat = { times: 20, interval_ms: 30_000 };
    const s = automationSummary(a);
    expect(s).toContain("3");
    expect(s).toContain("30 s");
    expect(s).toContain("20");
  });

  it("turns reasons into sentences", () => {
    expect(reasonText({ code: "esc" })).not.toBe("auto.reason.esc");
    expect(reasonText({ code: "step_failed", detail: "boom" })).toContain("boom");
  });
});

const WA: WindowAnchor = { app: "net.whatsapp.WhatsApp", app_name: "WhatsApp", corner: "bottom_left", dx: 50, dy: -40 };

describe("window-pinned points", () => {
  it("pins a pick to its window by default, or keeps the screen point", () => {
    const pick = { x: 150, y: 560, display: "main", window: WA };
    expect(pointFromPick(pick, true).window).toEqual(WA);
    expect(pointFromPick(pick, false).window).toBeNull();
    expect(pointFromPick({ x: 1, y: 2 }, true).window).toBeNull();
  });

  it("names the window instead of raw coordinates", () => {
    expect(pointText({ x: 150, y: 560, window: WA })).toContain("WhatsApp");
    expect(pointText({ x: 150, y: 560 })).toBe("150, 560");
  });

  it("finds the one app the points live in", () => {
    const a = complete();
    expect(anchoredApp(a.steps)).toBeNull();
    a.steps[0] = { type: "click_at", at: { x: 1, y: 2, window: WA }, button: "left", clicks: 1 };
    expect(anchoredApp(a.steps)).toEqual({ app: WA.app, name: "WhatsApp" });
    a.steps.push({ type: "move_to", at: { x: 1, y: 2, window: { ...WA, app: "com.google.Chrome" } } });
    expect(anchoredApp(a.steps)).toBeNull();
  });

  it("puts the activation first, once", () => {
    const a = complete();
    const once = withActivation(a.steps, WA.app, "WhatsApp");
    expect(once[0]).toEqual({ type: "activate_app", app: WA.app, name: "WhatsApp" });
    expect(activates(once, WA.app)).toBe(true);
    expect(withActivation(once, WA.app, "WhatsApp")).toBe(once);
  });
});

describe("activate_app and the app guard", () => {
  it("mirrors the Rust bundle id rule", () => {
    expect(RUST).toContain("fn valid_bundle_id");
    expect(validBundleId("net.whatsapp.WhatsApp")).toBe(true);
    for (const bad of ["", "-a", "a b", "a;rm", "a/b", "$(x)"]) expect(validBundleId(bad)).toBe(false);
  });

  it("needs an app before saving", () => {
    const a = complete();
    a.steps.unshift({ type: "activate_app", app: "", name: null });
    expect(draftProblem(a)).not.toBeNull();
    a.steps[0] = { type: "activate_app", app: WA.app, name: "WhatsApp" };
    expect(draftProblem(a)).toBeNull();
    a.guard = { bundle_id: "", name: null };
    expect(draftProblem(a)).not.toBeNull();
    a.guard = { bundle_id: WA.app, name: "WhatsApp" };
    expect(draftProblem(a)).toBeNull();
  });

  it("knows the window_gone reason", () => {
    expect(RUST).toContain('"window_gone"');
    expect(reasonText({ code: "window_gone" })).not.toContain("auto.reason");
  });
});
