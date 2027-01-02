import { beforeEach, describe, expect, it, vi } from "vitest";

const getThemePreference = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: () => getThemePreference() }));

import { OPAQUE_WINDOWS, initOverlayTheme, initWindowChrome, isOpaqueWindow } from "./window-chrome";

// Read from disk (styles.css?raw is empty under the Tailwind plugin; no @types/node).
const { readFileSync } = (await import("node:" + "fs")) as unknown as {
  readFileSync(path: string, encoding: "utf8"): string;
};
const cwd = (globalThis as unknown as { process: { cwd(): string } }).process.cwd();
const css = readFileSync(cwd + "/src/styles.css", "utf8");

describe("window chrome", () => {
  beforeEach(() => {
    document.documentElement.classList.remove("ir-opaque-window");
    document.documentElement.removeAttribute("data-theme");
    getThemePreference.mockReset();
  });

  it("covers the decorated windows, never the popup or a transparent overlay", () => {
    expect(isOpaqueWindow("screenshot-editor")).toBe(true);
    expect(isOpaqueWindow("record-editor")).toBe(true);
    for (const label of ["popup", "status-toast-3", "iris-overlay-0", "snap-overlay", "color-loupe", "screenshot-preview"]) {
      expect(isOpaqueWindow(label)).toBe(false);
    }
  });

  it("marks an opaque window and applies the app theme", async () => {
    getThemePreference.mockResolvedValue("dark");
    initWindowChrome("screenshot-editor");
    expect(document.documentElement.classList.contains("ir-opaque-window")).toBe(true);
    await vi.waitFor(() => expect(document.documentElement.getAttribute("data-theme")).toBe("dark"));
  });

  it("leaves other windows untouched", () => {
    initWindowChrome("popup");
    expect(document.documentElement.classList.contains("ir-opaque-window")).toBe(false);
    expect(getThemePreference).not.toHaveBeenCalled();
  });

  it("re-reads the theme when the window regains focus", async () => {
    getThemePreference.mockResolvedValue("dark");
    initWindowChrome("record-editor");
    await vi.waitFor(() => expect(document.documentElement.getAttribute("data-theme")).toBe("dark"));
    getThemePreference.mockResolvedValue("light");
    window.dispatchEvent(new Event("focus"));
    await vi.waitFor(() => expect(document.documentElement.getAttribute("data-theme")).toBe("light"));
  });

  it("the stylesheet gives opaque windows a background and a dark/light colour scheme", () => {
    expect(css).toMatch(/html\.ir-opaque-window,\s*html\.ir-opaque-window body \{\s*background: var\(--color-bg\);/);
    expect(css).toMatch(/html\.ir-opaque-window \{\s*color-scheme: dark;/);
    expect(css).toMatch(/html\.ir-opaque-window\[data-theme="light"\] \{\s*color-scheme: light;/);
    // body must not pin its own scheme, or the light override never reaches it
    expect(css).not.toMatch(/body \{[^}]*color-scheme/);
    // `:root[data-theme="apple-dark"]` must NOT set `color-scheme` on <html>,
    // or WKWebView paints the transparent popup margin dark around `.app-shell`.
    expect(css).not.toMatch(/:root\[data-theme="apple-dark"\] \{[^}]*color-scheme/);
    expect(OPAQUE_WINDOWS.length).toBeGreaterThan(0);
  });

  it("syncs theme for themed overlays without marking them opaque", async () => {
    getThemePreference.mockResolvedValue("apple-dark");
    initOverlayTheme("status-toast");
    expect(document.documentElement.classList.contains("ir-opaque-window")).toBe(false);
    await vi.waitFor(() => expect(document.documentElement.getAttribute("data-theme")).toBe("apple-dark"));
  });
});
