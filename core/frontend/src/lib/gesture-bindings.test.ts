import { afterEach, beforeEach, describe, expect, it } from "vitest";
import de from "../locales/de.json";
import en from "../locales/en.json";
import { setCatalog } from "./i18n";

// These pins were written against the German wording; run them in German.
beforeEach(() => setCatalog("de", de));
afterEach(() => setCatalog("en", en));
import type { GestureLogEntry } from "./ipc";
import {
  CORNER_FINGERS,
  TRIGGER_KINDS,
  fixedFingers,
  minFingersFor,
  ACTION_TYPES,
  actionLabel,
  captureFromLog,
  conflictingIds,
  defaultTypingGuard,
  emptyAction,
  latestSeq,
  mayCollideWithSystem,
  missingField,
  newBinding,
  sameTrigger,
  shortTarget,
  triggerLabel,
  type GestureBinding,
} from "./gesture-bindings";

function b(patch: Partial<GestureBinding> & { id: string }): GestureBinding {
  return { ...newBinding(), ...patch };
}

function entry(seq: number, kind: GestureLogEntry["kind"], fingers: number | null): GestureLogEntry {
  return {
    seq,
    at_ms: seq,
    device: 0,
    level: "config",
    verdict: "unmapped",
    accepted: false,
    kind,
    fingers,
    action: null,
    via: "frame",
    touch_id: null,
  };
}

describe("labels", () => {
  it("names triggers with their finger count, tip-taps without", () => {
    expect(triggerLabel({ kind: "swipe_left", fingers: 4 })).toBe("4 Finger · Wischen nach links");
    expect(triggerLabel({ kind: "tip_tap_right", fingers: 2 })).toBe("Tip-Tap rechts");
  });

  it("labels actions from their context and shortens targets", () => {
    expect(actionLabel({ type: "volume_up" })).toBe("Lauter");
    expect(actionLabel({ type: "hotkey", action: "ocr" }, { hotkeys: { ocr: "OCR region → text" } })).toBe(
      "OCR region → text",
    );
    expect(actionLabel({ type: "task", id: 7 }, { tasks: { 7: "Downloads aufräumen" } })).toBe(
      "KI-Task: Downloads aufräumen",
    );
    expect(actionLabel({ type: "task", id: 9 })).toBe("KI-Task: #9");
    expect(actionLabel({ type: "open", target: "https://www.celox.io/" })).toBe("Öffnen: celox.io");
    expect(shortTarget("/Applications/Safari.app")).toBe("Safari.app");
  });

  it("offers every action type exactly once", () => {
    const types = ACTION_TYPES.map((t) => t.type);
    expect(new Set(types).size).toBe(types.length);
    for (const t of types) expect(emptyAction(t).type).toBe(t);
  });
});

describe("conflicts", () => {
  it("flags two active bindings on one gesture in one scope", () => {
    const list = [
      b({ id: "a", trigger: { kind: "swipe_left", fingers: 3 } }),
      b({ id: "b", trigger: { kind: "swipe_left", fingers: 3 } }),
      b({ id: "c", trigger: { kind: "swipe_left", fingers: 4 } }),
    ];
    expect([...conflictingIds(list)].sort()).toEqual(["a", "b"]);
  });

  it("allows a disabled twin and a different app scope", () => {
    const list = [
      b({ id: "a", trigger: { kind: "tap", fingers: 3 } }),
      b({ id: "b", trigger: { kind: "tap", fingers: 3 }, enabled: false }),
      b({ id: "c", trigger: { kind: "tap", fingers: 3 }, app: "com.apple.Safari", app_name: "Safari" }),
    ];
    expect(conflictingIds(list).size).toBe(0);
  });

  it("treats tip-taps as one gesture whatever count they carry", () => {
    expect(sameTrigger({ kind: "tip_tap_left", fingers: 2 }, { kind: "tip_tap_left", fingers: 4 })).toBe(true);
    expect(sameTrigger({ kind: "tap", fingers: 3 }, { kind: "tap", fingers: 4 })).toBe(false);
  });
});

describe("what is still missing", () => {
  it("names the missing target per action", () => {
    expect(missingField(b({ id: "", action: { type: "shortcut", keys: "" } }))).toBe("Tastenkürzel aufnehmen");
    expect(missingField(b({ id: "", action: { type: "open", target: "  " } }))).toBe("Adresse oder Pfad eingeben");
    expect(missingField(b({ id: "", action: { type: "task", id: 0 } }))).toBe("KI-Task auswählen");
    expect(missingField(b({ id: "", action: { type: "hotkey", action: "" } }))).toBe("Aktion auswählen");
    expect(missingField(b({ id: "", app: "" }))).toBe("App auswählen");
    expect(missingField(b({ id: "", trigger: { kind: "swipe_up", fingers: 2 } }))).toBe("3–5 Finger");
    expect(missingField(newBinding())).toBeNull();
  });

  it("exempts tab switching from the typing guard by default", () => {
    expect(defaultTypingGuard({ type: "next_tab" })).toBe(false);
    expect(defaultTypingGuard({ type: "open", target: "x" })).toBe(true);
  });

  it("warns about system collisions for swipes and multi-finger taps", () => {
    expect(mayCollideWithSystem({ kind: "swipe_up", fingers: 3 })).toBe(true);
    expect(mayCollideWithSystem({ kind: "tap", fingers: 3 })).toBe(false);
    expect(mayCollideWithSystem({ kind: "tap", fingers: 4 })).toBe(true);
    expect(mayCollideWithSystem({ kind: "tip_tap_left", fingers: 2 })).toBe(false);
  });
});

describe("show the gesture", () => {
  it("takes the newest gesture after the start, skipping contact entries and older ones", () => {
    // Newest first, as the live snapshot delivers.
    const log = [entry(12, null, null), entry(11, "swipe_right", 4), entry(10, "tap", 3)];
    expect(captureFromLog(log, 10)).toEqual({ trigger: { kind: "swipe_right", fingers: 4 } });
    expect(captureFromLog(log, 11)).toBeNull();
    expect(latestSeq(log)).toBe(12);
    expect(latestSeq([])).toBe(0);
  });

  it("stores tip-taps with their fixed posture", () => {
    expect(captureFromLog([entry(2, "tip_tap_left", 3)], 1)).toEqual({ trigger: { kind: "tip_tap_left", fingers: 2 } });
  });

  it("explains a gesture that can't be bound instead of clamping it", () => {
    const two = captureFromLog([entry(2, "swipe_up", 2)], 1);
    expect(two && "error" in two && two.error).toMatch(/2 Finger/);
    const six = captureFromLog([entry(2, "tap", 6)], 1);
    expect(six && "error" in six && six.error).toMatch(/höchstens 5/);
  });
});

import { ACTION_GROUPS, actionComplete, emptyAction as empty, firstLine, isScript } from "./gesture-bindings";

describe("action library", () => {
  beforeEach(() => setCatalog("en", en));
  it("puts every action type in one group", () => {
    const seen = new Set<string>();
    for (const a of ACTION_TYPES) {
      expect(ACTION_GROUPS).toContain(a.group);
      expect(seen.has(a.type)).toBe(false);
      seen.add(a.type);
      expect(a.label).not.toBe("");
      expect(a.label).not.toContain("gesture.action.");
    }
  });

  it("starts every action in a state its fields can complete", () => {
    for (const a of ACTION_TYPES) {
      const e = empty(a.type);
      expect(e.type).toBe(a.type);
      expect(actionLabel(e)).not.toMatch(/^(act|gesture)\./);
    }
    expect(actionComplete(empty("window"))).toBe(true);
    expect(actionComplete(empty("shell"))).toBe(false);
    expect(actionComplete(empty("sequence"))).toBe(false);
  });

  it("knows when an action still misses something", () => {
    expect(actionComplete({ type: "menu", path: "File > Save" })).toBe(true);
    expect(actionComplete({ type: "menu", path: "File" })).toBe(false);
    expect(actionComplete({ type: "menu", path: "File > " })).toBe(false);
    expect(actionComplete({ type: "text", text: " " })).toBe(true);
    expect(actionComplete({ type: "sequence", steps: [{ type: "mute_toggle" }], pause_ms: 0 })).toBe(true);
    expect(actionComplete({ type: "sequence", steps: [{ type: "shell", command: "" }], pause_ms: 0 })).toBe(false);
    expect(
      actionComplete({ type: "sequence", steps: [{ type: "sequence", steps: [{ type: "mute_toggle" }], pause_ms: 0 }], pause_ms: 0 }),
    ).toBe(false);
  });

  it("names what an action does", () => {
    expect(actionLabel({ type: "window", layout: "left_third" })).toBe("Left third");
    expect(actionLabel({ type: "system", what: "play_pause" })).toBe("Play / pause");
    expect(actionLabel({ type: "shell", command: "open -a Safari\nsecond line" })).toBe("Shell: open -a Safari");
    expect(actionLabel({ type: "sequence", steps: [{ type: "mute_toggle" }, { type: "click", button: "right" }], pause_ms: 0 })).toBe(
      "Mute on/off → Right click",
    );
    expect(firstLine("x".repeat(60))).toHaveLength(40);
  });

  it("finds a script inside a sequence", () => {
    expect(isScript({ type: "applescript", script: "beep" })).toBe(true);
    // Pasted text and menu clicks need approval too; a shortcut does not.
    expect(isScript({ type: "text", text: "rm -rf" })).toBe(true);
    expect(isScript({ type: "menu", path: "File > Save" })).toBe(true);
    expect(isScript({ type: "shortcut", keys: "Meta+KeyS" })).toBe(false);
    expect(isScript({ type: "sequence", steps: [{ type: "shell", command: "ls" }], pause_ms: 0 })).toBe(true);
  });
});

describe("stage 4 triggers", () => {
  it("corner taps have one finger, double taps and clicks take a count", () => {
    expect(fixedFingers("tap_top_left")).toBe(CORNER_FINGERS);
    expect(fixedFingers("tap_bottom_right")).toBe(1);
    expect(fixedFingers("tip_tap_left")).toBe(2);
    expect(fixedFingers("double_tap")).toBeNull();
    expect(fixedFingers("click")).toBeNull();
    expect(sameTrigger({ kind: "tap_top_left", fingers: 1 }, { kind: "tap_top_left", fingers: 3 })).toBe(true);
    expect(sameTrigger({ kind: "double_tap", fingers: 3 }, { kind: "double_tap", fingers: 4 })).toBe(false);
  });

  it("every new trigger is offered and labelled", () => {
    const kinds = TRIGGER_KINDS.map((k) => k.kind);
    for (const k of ["double_tap", "click", "tap_top_left", "tap_top_right", "tap_bottom_left", "tap_bottom_right"] as const) {
      expect(kinds).toContain(k);
      expect(TRIGGER_KINDS.find((x) => x.kind === k)!.label).not.toBe(k);
    }
    expect(triggerLabel({ kind: "tap_top_right", fingers: 1 })).not.toMatch(/\d/);
    expect(triggerLabel({ kind: "double_tap", fingers: 3 })).toMatch(/3/);
  });
});

describe("stage 5 triggers", () => {
  it("pinch and rotate start at two fingers, everything else at three", () => {
    for (const k of ["pinch_in", "pinch_out", "rotate_left", "rotate_right"] as const) {
      expect(minFingersFor(k)).toBe(2);
      expect(fixedFingers(k)).toBeNull();
      expect(missingField({ ...newBinding(), trigger: { kind: k, fingers: 2 } })).toBeNull();
      expect(missingField({ ...newBinding(), trigger: { kind: k, fingers: 1 } })).not.toBeNull();
    }
    expect(minFingersFor("swipe_up")).toBe(3);
    expect(missingField({ ...newBinding(), trigger: { kind: "swipe_up", fingers: 2 } })).not.toBeNull();
  });
});
