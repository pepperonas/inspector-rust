import { describe, expect, it } from "vitest";
import { feedbackPreview, FEEDBACK_PREVIEW_MAX } from "./copy-feedback";

describe("feedbackPreview", () => {
  it("passes a short result through", () => {
    expect(feedbackPreview("hello")).toBe("hello");
  });
  it("flattens line breaks and tabs into single spaces", () => {
    expect(feedbackPreview("a\n\n b\tc")).toBe("a b c");
  });
  it("trims surrounding whitespace", () => {
    expect(feedbackPreview("  x  ")).toBe("x");
  });
  it("says (leer) for an empty or blank result", () => {
    expect(feedbackPreview("")).toBe("(leer)");
    expect(feedbackPreview(" \n ")).toBe("(leer)");
  });
  it("keeps a result of exactly the maximum length whole", () => {
    const s = "x".repeat(FEEDBACK_PREVIEW_MAX);
    expect(feedbackPreview(s)).toBe(s);
  });
  it("cuts a longer result with an ellipsis at the maximum length", () => {
    const out = feedbackPreview("y".repeat(FEEDBACK_PREVIEW_MAX + 5));
    expect([...out].length).toBe(FEEDBACK_PREVIEW_MAX);
    expect(out.endsWith("…")).toBe(true);
  });
  it("does not leave a space before the ellipsis", () => {
    expect(feedbackPreview("abcd efgh", 6)).toBe("abcd…");
  });
  it("never splits an emoji", () => {
    const out = feedbackPreview("😀".repeat(10), 4);
    expect(out).toBe("😀😀😀…");
    expect(out).not.toMatch(/[\uD800-\uDBFF](?![\uDC00-\uDFFF])/);
  });
});
