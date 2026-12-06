import { describe, expect, it } from "vitest";
import {
  captionLook,
  captionLookOf,
  captionPlateOf,
  captionPlatePatch,
  contrastRatio,
  patchCaptions,
  setCaptions,
  textForPlate,
  MIN_TEXT_CONTRAST,
  TEXT_PALETTE,
} from "./captions-ui";
import { CAPTION_DEFAULTS, CAPTION_LOOKS } from "./editor";
import type { RecordCaptionSettings, RecordEditDoc } from "./ipc";

const base = (): RecordCaptionSettings => ({ ...CAPTION_DEFAULTS });

describe("contrastRatio", () => {
  it("black on white is the WCAG maximum of 21", () => {
    expect(contrastRatio("#000000", "#ffffff")).toBeCloseTo(21, 5);
  });
  it("is symmetric", () => {
    expect(contrastRatio("#1d4ed8", "#ffffff")).toBeCloseTo(contrastRatio("#ffffff", "#1d4ed8")!, 10);
  });
  it("a colour on itself is 1", () => {
    expect(contrastRatio("#7dd3fc", "#7dd3fc")).toBeCloseTo(1, 10);
  });
  it("reads three-digit hex like six-digit hex", () => {
    expect(contrastRatio("#fff", "#000")).toBeCloseTo(contrastRatio("#ffffff", "#000000")!, 10);
  });
  it("accepts hex without # and in upper case", () => {
    expect(contrastRatio("FFFFFF", "#000000")).toBeCloseTo(21, 5);
  });
  it("is null for anything that is not a hex colour", () => {
    expect(contrastRatio("red", "#000000")).toBeNull();
    expect(contrastRatio("#12345", "#000000")).toBeNull();
    expect(contrastRatio("#000000", "rgb(0,0,0)")).toBeNull();
  });
});

describe("textForPlate", () => {
  it("keeps a colour that already reads", () => {
    expect(textForPlate("#ffffff", "#000000")).toBe("#ffffff");
  });
  it("replaces white on a white plate with the strongest dark colour", () => {
    const out = textForPlate("#ffffff", "#ffffff");
    expect(out).not.toBe("#ffffff");
    expect(contrastRatio(out, "#ffffff")!).toBeGreaterThanOrEqual(MIN_TEXT_CONTRAST);
  });
  it("replaces a dark colour on a dark plate", () => {
    const out = textForPlate("#111111", "#000000");
    expect(contrastRatio(out, "#000000")!).toBeGreaterThanOrEqual(MIN_TEXT_CONTRAST);
  });
  it("always answers from the palette when it replaces", () => {
    expect(TEXT_PALETTE).toContain(textForPlate("#ffffff", "#ffffff"));
  });
  it("leaves a colour it cannot measure untouched", () => {
    expect(textForPlate("hotpink", "#000000")).toBe("hotpink");
  });
});

describe("plates", () => {
  it("names the dark and light plate and a switched-off one", () => {
    expect(captionPlateOf({ ...base(), plate: true, plateColor: "#000000" })).toBe("dark");
    expect(captionPlateOf({ ...base(), plate: true, plateColor: "#FFFFFF" })).toBe("light");
    expect(captionPlateOf({ ...base(), plate: false })).toBe("none");
  });
  it("calls any other colour custom", () => {
    expect(captionPlateOf({ ...base(), plate: true, plateColor: "#123456" })).toBe("custom");
  });
  it("choosing no plate only switches it off", () => {
    expect(captionPlatePatch(base(), "none")).toEqual({ plate: false });
  });
  it("choosing the light plate moves white text to a readable colour", () => {
    const p = captionPlatePatch({ ...base(), color: "#ffffff" }, "light");
    expect(p.plate).toBe(true);
    expect(p.plateColor).toBe("#ffffff");
    expect(contrastRatio(p.color!, "#ffffff")!).toBeGreaterThanOrEqual(MIN_TEXT_CONTRAST);
  });
  it("choosing the dark plate keeps white text", () => {
    expect(captionPlatePatch({ ...base(), color: "#ffffff" }, "dark").color).toBe("#ffffff");
  });
});

describe("looks", () => {
  it("every named look is recognised from its own settings", () => {
    for (const [id, look] of CAPTION_LOOKS) {
      expect(captionLookOf({ ...base(), ...look })).toBe(id);
    }
  });
  it("matches colours case-insensitively", () => {
    expect(captionLookOf({ ...base(), ...captionLook("bold"), color: "#FDE047" })).toBe("bold");
  });
  it("one tuned value means no named look", () => {
    expect(captionLookOf({ ...base(), ...captionLook("classic"), fontSize: 49 })).toBeNull();
  });
  it("an unknown id falls back to the first look", () => {
    expect(captionLook("nope" as never)).toEqual(CAPTION_LOOKS[0][1]);
  });
  it("every look keeps its text readable on its own plate", () => {
    for (const [, look] of CAPTION_LOOKS) {
      expect(contrastRatio(look.color, look.plateColor)!).toBeGreaterThanOrEqual(MIN_TEXT_CONTRAST);
    }
  });
});

describe("patchCaptions", () => {
  it("clamps the font size to the pane's range and rounds it", () => {
    expect(patchCaptions(base(), { fontSize: 2 }).fontSize).toBe(16);
    expect(patchCaptions(base(), { fontSize: 999 }).fontSize).toBe(140);
    expect(patchCaptions(base(), { fontSize: 50.6 }).fontSize).toBe(51);
  });
  it("a non-number falls to the lower bound", () => {
    expect(patchCaptions(base(), { fontSize: Number.NaN }).fontSize).toBe(16);
  });
  it("clamps the plate opacity", () => {
    expect(patchCaptions(base(), { plateOpacity: 0 }).plateOpacity).toBe(0.4);
    expect(patchCaptions(base(), { plateOpacity: 1 }).plateOpacity).toBe(0.9);
  });
  it("snaps insets to half steps inside their maximum", () => {
    expect(patchCaptions(base(), { insetY: 12.3 }).insetY).toBe(12.5);
    expect(patchCaptions(base(), { insetY: 80 }).insetY).toBe(50);
    expect(patchCaptions(base(), { insetX: -4 }).insetX).toBe(0);
  });
  it("leaves an automatic (null) inset automatic", () => {
    expect(patchCaptions(base(), { insetY: null }).insetY).toBeNull();
  });
  it("raising min above max drags max along", () => {
    const n = patchCaptions({ ...base(), minWords: 2, maxWords: 4 }, { minWords: 8 });
    expect([n.minWords, n.maxWords]).toEqual([8, 8]);
  });
  it("lowering max below min drags min along", () => {
    const n = patchCaptions({ ...base(), minWords: 6, maxWords: 8 }, { maxWords: 3 });
    expect([n.minWords, n.maxWords]).toEqual([3, 3]);
  });
  it("clamps word counts to 1–12", () => {
    const n = patchCaptions(base(), { minWords: 0, maxWords: 40 });
    expect([n.minWords, n.maxWords]).toEqual([1, 12]);
  });
  it("does not change the settings it was given", () => {
    const s = base();
    patchCaptions(s, { fontSize: 100 });
    expect(s.fontSize).toBe(CAPTION_DEFAULTS.fontSize);
  });
  it("setCaptions patches only the captions of a document", () => {
    const doc = { captions: base(), version: 6 } as unknown as RecordEditDoc;
    const out = setCaptions(doc, { enabled: true });
    expect(out.captions.enabled).toBe(true);
    expect((out as unknown as { version: number }).version).toBe(6);
    expect(doc.captions.enabled).toBe(false);
  });
});
