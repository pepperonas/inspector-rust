import { t, type MessageKey } from "./i18n";
/**
 * Theme application — the bridge between the persisted preference
 * (SQLite `appearance.theme` setting) and the CSS in `styles.css`.
 *
 * `styles.css` resolves the actual palette from the `data-theme`
 * attribute on `<html>`:
 *
 *   data-theme="dark"       → forced dark
 *   data-theme="light"      → forced light
 *   data-theme="apple-dark" → seamless Apple macOS dark (SF Pro, translucent HUD, System Blue)
 *   data-theme="system"     → follow the OS (prefers-color-scheme)
 *
 * This module is the *only* place that writes that attribute.
 */

/** The valid theme preferences. Mirrors the Rust-side
 *  `normalise_theme` whitelist. */
export type ThemePreference = "light" | "dark" | "apple-dark" | "system";

/** Coerce an arbitrary string to a valid ThemePreference. Anything
 *  unrecognised falls back to `"system"` — defends against a
 *  hand-edited settings DB or a future value this build predates. */
export function normaliseTheme(value: string | null | undefined): ThemePreference {
  return value === "light" || value === "dark" || value === "apple-dark" ? value : "system";
}

/** Apply a theme preference by writing the `data-theme` attribute on
 *  the document root. Pure DOM side-effect; no persistence (the caller
 *  persists separately via the IPC layer). Safe to call repeatedly. */
export function applyTheme(theme: ThemePreference): void {
  document.documentElement.setAttribute("data-theme", theme);
}

/** Human-readable label for a theme preference — used by the Settings
 *  segmented control + any toast copy. */
export function themeLabel(theme: ThemePreference): string {
  return t(`theme.${theme}` as MessageKey);
}

/** Duration the `theme-switching` class stays on <html> — slightly past
 *  `--duration-base` so the colour transitions complete before the blanket
 *  rule is lifted. */
export const THEME_SWITCH_MS = 200;

/**
 * Interactive theme change (Settings picker): briefly arms a blanket
 * `transition-colors` via `html.theme-switching` (styles.css) so background
 * and border colours glide instead of jumping — then applies the theme.
 * Deliberately NOT part of `applyTheme`: the mount-time apply must stay
 * instant (nothing is painted yet, and a launch-time blanket transition on
 * `*` would tax the first popup open). One-shot per explicit user action.
 */
export function applyThemeAnimated(theme: ThemePreference): void {
  const root = document.documentElement;
  root.classList.add("theme-switching");
  applyTheme(theme);
  window.setTimeout(() => root.classList.remove("theme-switching"), THEME_SWITCH_MS);
}

export interface HighlightColorPrefs {
  /** Primary highlight (`--color-accent`), `#rrggbb` or `""` for theme default. */
  accent: string;
  /** Command/calculator highlight (`--color-command`), `#rrggbb` or `""` for theme default. */
  command: string;
}

export const ACCENT_PRESETS: readonly string[] = [
  "#0a84ff", // Apple Blue
  "#6366f1", // Indigo (Default Dark/Light)
  "#af52de", // Purple
  "#ff375f", // Pink
  "#ff9f0a", // Orange
  "#30d158", // Green
  "#32d2d8", // Teal
  "#8e8e93", // Graphite
];

export const COMMAND_PRESETS: readonly string[] = [
  "#f43f5e", // Rose (Default)
  "#ff453a", // Apple Red
  "#ff9f0a", // Orange
  "#f59e0b", // Amber
  "#10b981", // Emerald
  "#06b6d4", // Cyan
  "#0a84ff", // Apple Blue
  "#a855f7", // Violet
];

const HEX6 = /^#[0-9a-fA-F]{6}$/;

/** Coerce an arbitrary string to `#rrggbb` (lowercase) or `""` (theme default). */
export function normaliseHexColor(value: string | null | undefined): string {
  if (!value) return "";
  const trimmed = value.trim();
  return HEX6.test(trimmed) ? trimmed.toLowerCase() : "";
}

/** Pick `#111111` or `#ffffff` for legible foreground text on `hex` using
 *  WCAG 2.1 relative luminance (sRGB linearisation). */
export function contrastTextColor(hex: string): "#111111" | "#ffffff" {
  const clean = normaliseHexColor(hex);
  if (!clean) return "#ffffff";
  const lin = (c: number) => {
    const s = c / 255;
    return s <= 0.03928 ? s / 12.92 : Math.pow((s + 0.055) / 1.055, 2.4);
  };
  const r = lin(parseInt(clean.slice(1, 3), 16));
  const g = lin(parseInt(clean.slice(3, 5), 16));
  const b = lin(parseInt(clean.slice(5, 7), 16));
  const lum = 0.2126 * r + 0.7152 * g + 0.0722 * b;
  return lum > 0.36 ? "#111111" : "#ffffff";
}

/** Apply custom highlight colour overrides on `<html>` (or remove them when
 *  empty so the active theme's CSS defaults take over cleanly). */
export function applyHighlightColors(colors: Partial<HighlightColorPrefs> | null | undefined): void {
  const style = document.documentElement.style;
  const accent = normaliseHexColor(colors?.accent);
  const command = normaliseHexColor(colors?.command);
  if (accent) {
    style.setProperty("--color-accent", accent);
    style.setProperty("--color-accent-fg", contrastTextColor(accent));
  } else {
    style.removeProperty("--color-accent");
    style.removeProperty("--color-accent-fg");
  }
  if (command) {
    style.setProperty("--color-command", command);
    style.setProperty("--color-command-fg", contrastTextColor(command));
  } else {
    style.removeProperty("--color-command");
    style.removeProperty("--color-command-fg");
  }
}
