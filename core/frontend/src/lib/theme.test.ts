import { describe, it, expect, afterEach, vi } from "vitest";
import {
  applyHighlightColors,
  applyTheme,
  applyThemeAnimated,
  contrastTextColor,
  normaliseHexColor,
  normaliseTheme,
  themeLabel,
  THEME_SWITCH_MS,
} from "./theme";

afterEach(() => {
  // Reset the attribute and inline overrides so tests don't leak into each other.
  document.documentElement.removeAttribute("data-theme");
  applyHighlightColors({ accent: "", command: "" });
});

describe("normaliseTheme", () => {
  it("passes through all valid values", () => {
    expect(normaliseTheme("light")).toBe("light");
    expect(normaliseTheme("dark")).toBe("dark");
    expect(normaliseTheme("apple-dark")).toBe("apple-dark");
    expect(normaliseTheme("system")).toBe("system");
  });

  it("collapses unknown strings to system", () => {
    expect(normaliseTheme("midnight")).toBe("system");
    expect(normaliseTheme("")).toBe("system");
    expect(normaliseTheme("DARK")).toBe("system"); // case-sensitive on purpose
    expect(normaliseTheme("Light")).toBe("system");
  });

  it("collapses null / undefined to system", () => {
    expect(normaliseTheme(null)).toBe("system");
    expect(normaliseTheme(undefined)).toBe("system");
  });
});

describe("applyTheme", () => {
  it("writes the data-theme attribute on <html>", () => {
    applyTheme("dark");
    expect(document.documentElement.getAttribute("data-theme")).toBe("dark");
    applyTheme("light");
    expect(document.documentElement.getAttribute("data-theme")).toBe("light");
    applyTheme("apple-dark");
    expect(document.documentElement.getAttribute("data-theme")).toBe("apple-dark");
    applyTheme("system");
    expect(document.documentElement.getAttribute("data-theme")).toBe("system");
  });

  it("is idempotent — applying the same theme twice is stable", () => {
    applyTheme("dark");
    applyTheme("dark");
    expect(document.documentElement.getAttribute("data-theme")).toBe("dark");
  });

  it("overwrites a previously-applied theme", () => {
    applyTheme("light");
    applyTheme("dark");
    expect(document.documentElement.getAttribute("data-theme")).toBe("dark");
  });
});

describe("themeLabel", () => {
  it("returns the human-readable label for each theme", () => {
    expect(themeLabel("light")).toBe("Light");
    expect(themeLabel("dark")).toBe("Dark");
    expect(themeLabel("apple-dark")).toBe("Apple Dark");
    expect(themeLabel("system")).toBe("System");
  });

  it("labels are display-only — feeding one back as a preference falls to system", () => {
    // Guards against persisting the UI label instead of the raw preference.
    expect(normaliseTheme(themeLabel("dark"))).toBe("system");
    expect(normaliseTheme(themeLabel("light"))).toBe("system");
  });
});

describe("normaliseTheme — strictness", () => {
  it("does not trim whitespace (strict whitelist, mirrors the Rust side)", () => {
    expect(normaliseTheme(" dark")).toBe("system");
    expect(normaliseTheme("dark ")).toBe("system");
    expect(normaliseTheme("\tlight")).toBe("system");
  });
});

describe("normaliseTheme + applyTheme — end to end", () => {
  it("any persisted value yields a valid data-theme attribute", () => {
    for (const raw of ["dark", "light", "apple-dark", "system", "midnight", "", null, undefined]) {
      applyTheme(normaliseTheme(raw));
      const attr = document.documentElement.getAttribute("data-theme");
      expect(["dark", "light", "apple-dark", "system"]).toContain(attr);
    }
  });

  it("overrides an attribute written by anything else", () => {
    document.documentElement.setAttribute("data-theme", "corrupted");
    applyTheme("light");
    expect(document.documentElement.getAttribute("data-theme")).toBe("light");
  });
});

describe("applyThemeAnimated (Etappe 6)", () => {
  it("arms the one-shot theme-switching blanket and removes it after", () => {
    vi.useFakeTimers();
    try {
      applyThemeAnimated("light");
      const root = document.documentElement;
      // The class must be PRESENT while the data-theme flip paints (that's
      // what makes the colours glide instead of jump)…
      expect(root.classList.contains("theme-switching")).toBe(true);
      expect(root.getAttribute("data-theme")).toBe("light");
      // …and must NOT persist: a blanket transition on * that outlives the
      // switch would tax every later interaction.
      vi.advanceTimersByTime(THEME_SWITCH_MS + 1);
      expect(root.classList.contains("theme-switching")).toBe(false);
    } finally {
      vi.useRealTimers();
      document.documentElement.classList.remove("theme-switching");
    }
  });
});

describe("highlight colour overrides", () => {
  it("normalises valid #rrggbb values and collapses everything else to empty", () => {
    expect(normaliseHexColor("#0A84FF")).toBe("#0a84ff");
    expect(normaliseHexColor(" #f43f5e ")).toBe("#f43f5e");
    expect(normaliseHexColor("")).toBe("");
    expect(normaliseHexColor("#fff")).toBe("");
    expect(normaliseHexColor("0a84ff")).toBe("");
    expect(normaliseHexColor("red")).toBe("");
  });

  it("picks dark text on bright colours and white text on dark/saturated colours", () => {
    expect(contrastTextColor("#ffea00")).toBe("#111111");
    expect(contrastTextColor("#32d2d8")).toBe("#111111");
    expect(contrastTextColor("#0a84ff")).toBe("#ffffff");
    expect(contrastTextColor("#6366f1")).toBe("#ffffff");
    expect(contrastTextColor("#1c1c1e")).toBe("#ffffff");
  });

  it("writes and clears --color-accent / --color-command inline CSS vars", () => {
    applyHighlightColors({ accent: "#30d158", command: "#ff9f0a" });
    const s = document.documentElement.style;
    expect(s.getPropertyValue("--color-accent")).toBe("#30d158");
    expect(s.getPropertyValue("--color-accent-fg")).toBe("#111111");
    expect(s.getPropertyValue("--color-command")).toBe("#ff9f0a");
    expect(s.getPropertyValue("--color-command-fg")).toBe("#111111");

    applyHighlightColors({ accent: "", command: "" });
    expect(s.getPropertyValue("--color-accent")).toBe("");
    expect(s.getPropertyValue("--color-command")).toBe("");
  });
});
