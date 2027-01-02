import { invoke } from "@tauri-apps/api/core";
import { applyHighlightColors, applyTheme, normaliseTheme, type HighlightColorPrefs } from "./theme";

/**
 * Normal macOS windows with a title bar (not the popup, not the transparent
 * overlays). They need an opaque page background and a `color-scheme`, or
 * everything the component doesn't paint itself — the first frame, the
 * edges, the rubber-band bounce, scrollbar corners, native controls — shows
 * WKWebView's default white, even in dark mode.
 *
 * Transparent windows (toast, iris, snap overlay, loupe …) must NEVER get
 * this: `color-scheme: dark` alone already turns their canvas dark.
 */
export const OPAQUE_WINDOWS: readonly string[] = [
  "screenshot-editor",
  "record-editor",
  "android-workbench",
  "audio-swap",
  "trim-overlay",
];

export function isOpaqueWindow(label: string): boolean {
  return OPAQUE_WINDOWS.includes(label);
}

/** Read the app's theme setting and apply it to this window. */
// Direct invoke, not lib/ipc: this runs in the entry chunk of every window,
// and ipc.ts would pull ~25 KB into it (bundle budget).
function syncTheme(): void {
  invoke<string>("get_theme_preference")
    .then((t) => applyTheme(normaliseTheme(t)))
    .catch(() => {});
  invoke<HighlightColorPrefs>("get_highlight_colors")
    .then((c) => {
      if (c && typeof c === "object") applyHighlightColors(c);
    })
    .catch(() => {});
}

/**
 * Give an opaque window the page background + `color-scheme` (styles.css,
 * `html.ir-opaque-window`) and the app theme instead of only the OS one.
 * Re-read on focus: these windows are often only hidden and shown again,
 * so a theme change in Settings would otherwise never reach them.
 */
export function initWindowChrome(label: string): void {
  if (!isOpaqueWindow(label)) return;
  document.documentElement.classList.add("ir-opaque-window");
  syncTheme();
  window.addEventListener("focus", syncTheme);
}

/** Transparent auxiliary overlays that render themed UI (`var(--color-*)`)
 *  but must NEVER receive `ir-opaque-window` (whose `color-scheme` turns the
 *  transparent window canvas opaque in WKWebView). Syncs `data-theme` on
 *  mount and focus so forced Light / Dark / Apple Dark reach them too. */
const THEMED_OVERLAYS: readonly string[] = [
  "status-toast",
  "alarm-overlay",
  "brightness-overlay",
  "screenshot-preview",
  "window-palette",
  "record-hud",
  "record-bar",
  "record-notes",
];

export function initOverlayTheme(label: string): void {
  if (
    !THEMED_OVERLAYS.includes(label) &&
    !label.startsWith("dictation-overlay-") &&
    !label.startsWith("transcribe-ticker-")
  ) {
    return;
  }
  syncTheme();
  window.addEventListener("focus", syncTheme);
}
