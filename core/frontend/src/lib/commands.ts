/**
 * Power-command palette for the popup search bar.
 *
 * Five typed-in shell-style commands the user can run from the
 * search bar. They surface as a special `ListEntry` kind, distinct
 * from clip / snippet / calc / color entries; pressing Enter
 * dispatches them to either an external URL (translation) or a
 * backend IPC (image / text ops).
 *
 *   tren <text>    → translate <text> EN → DE  (open Google Translate)
 *   trde <text>    → translate <text> DE → EN  (open Google Translate)
 *   tr <text>      → translate <text> auto → DE
 *   trde2it/trit2de, trde2sp/trsp2de, trde2pl/trpl2de
 *                  → German ↔ Italian / Spanish / Polish (Google Translate)
 *   rz <W>x<H>     → resize clipboard image to W × H (Lanczos3)
 *   optim          → optimise clipboard PNG → save to ~/Downloads
 *   rmvvls <text>  → strip vowels from <text> → clipboard
 *
 * The parser is intentionally strict on the *command keyword* (must
 * be the first token, exact match) and forgiving on whitespace
 * around the argument. Partial-prefix typing surfaces an autocomplete
 * suggestion rather than a runnable command, so accidental typos
 * don't run anything destructive.
 */

import { MEME_ENABLED } from "./meme";
import { CURRENT_PLATFORM, type Platform } from "./platform";
import { locale } from "./i18n";
import { LINE_BREAK } from "./touch";

export type CommandKind =
  | "iris"
  | "translate-en"
  | "translate-de"
  | "translate-auto"
  | "translate-de-it"
  | "translate-it-de"
  | "translate-de-es"
  | "translate-es-de"
  | "translate-de-pl"
  | "translate-pl-de"
  | "resize"
  | "optim"
  | "2png"
  | "rmvvls"
  | "kill"
  | "reboot"
  | "shutdown"
  | "lock"
  | "mute"
  | "freeze"
  | "wakelock"
  | "pagespeed"
  | "loc"
  | "adb"
  | "disk"
  | "clock"
  | "cheatsheet"
  | "meeting"
  | "rickroll"
  | "repo"
  | "repo-export"
  | "nosleep"
  | "alias"
  | "benchmark"
  | "dezibel"
  | "8bit"
  | "16bit"
  | "lumen"
  | "gestures"
  | "bluetooth"
  | "logi"
  | "btsniff"
  | "mailcheck"
  | "clown"
  | "bruno"
  | "timer"
  | "pwgen"
  | "touch"
  | "echo"
  | "mkdir"
  | "terminal"
  | "alarm"
  | "md2pdf"
  | "transcribe"
  | "shot-region"
  | "shot-full"
  | "shot-window"
  | "shot-last"
  | "clean"
  | "brightness"
  | "hue"
  | "nospeaker"
  | "disco"
  | "random"
  | "convert"
  | "meme"
  | "websearch"
  | "uuid"
  | "slug"
  | "hash"
  | "json"
  | "jwt"
  | "qr"
  | "sound"
  | "stats"
  | "snitch"
  | "shazam"
  | "spotify"
  | "github"
  | "record"
  | "boom"
  | "uptime"
  | "weather"
  | "ip"
  | "speedtest"
  | "vorlesen"
  | "music"
  | "tokens"
  | "pulse"
  | "limits"
  | "task"
  | "auto"
  | "track"
  | "trim"
  | "calendar"
  | "settings"
  | "faker"
  | "sec"
  | "figlet";

/** Static metadata for one power command. */
export interface CommandSpec {
  /** Stable id for switch/dispatch. */
  kind: CommandKind;
  /** The keyword the user types as the first token. */
  keyword: string;
  /** Human-readable syntax hint, e.g. `tren <text>`. */
  syntax: string;
  /** One-line description shown in the suggestion list. */
  description: string;
  /** German description (falls back to `description`). */
  description_de?: string;
  /** True if the command needs an argument after the keyword. */
  requiresArg: boolean;
  /** True for strict zero-argument commands (`ip`, `db`, `clean`, `clock`,
   *  `lock`, `mute`, `uptime`, `reboot`, `shutdown`) so clipboard searches
   *  like `"ip 192.168"` or `"db migration"` are NOT hijacked as commands. */
  rejectsArg?: boolean;
  /** If true, parses to a runnable command but never appears in the
   *  autocomplete suggestion list. Reserved for alias spellings that
   *  shouldn't clutter the list. */
  hidden?: boolean;
  /** OSes on which this command actually works. Omitted = all platforms.
   *  The UI (App.tsx) hides commands whose backend is unavailable on the
   *  current OS so the user never triggers a guaranteed failure. The pure
   *  parsers here stay platform-agnostic (so they're deterministically
   *  testable) — gating happens at the render/dispatch layer. */
  platform?: Platform[];
}

/** Whether `spec` is available on `platform` (default: the current OS).
 *  A command with no `platform` list runs everywhere. */
export function isCommandAvailable(
  spec: CommandSpec,
  platform: Platform = CURRENT_PLATFORM,
): boolean {
  return !spec.platform || spec.platform.includes(platform);
}

/**
 * Web-search "bangs": a keyword that opens a site's search for the argument.
 * Data-driven (like `TRANSLATE_LANGS`) — a new engine is one entry here, which
 * also generates its `COMMANDS` row. `url(q)` must URL-encode the query.
 */
export const SEARCH_BANGS: Record<string, { name: string; url: (q: string) => string }> =
  {
    g: {
      name: "Google",
      url: (q) => `https://www.google.com/search?q=${encodeURIComponent(q)}`,
    },
    ddg: {
      name: "DuckDuckGo",
      url: (q) => `https://duckduckgo.com/?q=${encodeURIComponent(q)}`,
    },
    gh: {
      name: "GitHub",
      url: (q) =>
        `https://github.com/search?q=${encodeURIComponent(q)}&type=repositories`,
    },
    yt: {
      name: "YouTube",
      url: (q) => `https://www.youtube.com/results?search_query=${encodeURIComponent(q)}`,
    },
    npm: {
      name: "npm",
      url: (q) => `https://www.npmjs.com/search?q=${encodeURIComponent(q)}`,
    },
    crates: {
      name: "crates.io",
      url: (q) => `https://crates.io/search?q=${encodeURIComponent(q)}`,
    },
    so: {
      name: "Stack Overflow",
      url: (q) => `https://stackoverflow.com/search?q=${encodeURIComponent(q)}`,
    },
    wiki: {
      name: "Wikipedia",
      url: (q) => `https://en.wikipedia.org/w/index.php?search=${encodeURIComponent(q)}`,
    },
  };

const SEARCH_BANG_COMMANDS: CommandSpec[] = Object.entries(SEARCH_BANGS).map(
  ([keyword, { name }]) => ({
    kind: "websearch" as const,
    keyword,
    syntax: `${keyword} <query>`,
    description: `Search ${name} for the query (opens in browser)`,
    description_de: `${name} nach der Anfrage durchsuchen (öffnet im Browser)`,
    requiresArg: true,
  }),
);

/** Catalogue of all supported commands. Order = suggestion-list order. */
export const COMMANDS: ReadonlyArray<CommandSpec> = [
  {
    kind: "translate-en",
    keyword: "tren",
    syntax: "tren <text>",
    description: "Translate text English → German (opens Google Translate)",
    description_de: "Text Englisch → Deutsch übersetzen (öffnet Google Translate)",
    requiresArg: true,
  },
  {
    kind: "translate-de",
    keyword: "trde",
    syntax: "trde <text>",
    description: "Translate text German → English (opens Google Translate)",
    description_de: "Text Deutsch → Englisch übersetzen (öffnet Google Translate)",
    requiresArg: true,
  },
  {
    kind: "translate-auto",
    keyword: "tr",
    syntax: "tr <text>",
    description: "Translate text → German (auto-detect source language)",
    description_de: "Text → Deutsch übersetzen (Quellsprache automatisch)",
    requiresArg: true,
  },
  {
    kind: "translate-de-it",
    keyword: "trde2it",
    syntax: "trde2it <text>",
    description: "Translate text German → Italian (opens Google Translate)",
    description_de: "Text Deutsch → Italienisch übersetzen (öffnet Google Translate)",
    requiresArg: true,
  },
  {
    kind: "translate-it-de",
    keyword: "trit2de",
    syntax: "trit2de <text>",
    description: "Translate text Italian → German (opens Google Translate)",
    description_de: "Text Italienisch → Deutsch übersetzen (öffnet Google Translate)",
    requiresArg: true,
  },
  {
    kind: "translate-de-es",
    keyword: "trde2sp",
    syntax: "trde2sp <text>",
    description: "Translate text German → Spanish (opens Google Translate)",
    description_de: "Text Deutsch → Spanisch übersetzen (öffnet Google Translate)",
    requiresArg: true,
  },
  {
    kind: "translate-es-de",
    keyword: "trsp2de",
    syntax: "trsp2de <text>",
    description: "Translate text Spanish → German (opens Google Translate)",
    description_de: "Text Spanisch → Deutsch übersetzen (öffnet Google Translate)",
    requiresArg: true,
  },
  {
    kind: "translate-de-pl",
    keyword: "trde2pl",
    syntax: "trde2pl <text>",
    description: "Translate text German → Polish (opens Google Translate)",
    description_de: "Text Deutsch → Polnisch übersetzen (öffnet Google Translate)",
    requiresArg: true,
  },
  {
    kind: "translate-pl-de",
    keyword: "trpl2de",
    syntax: "trpl2de <text>",
    description: "Translate text Polish → German (opens Google Translate)",
    description_de: "Text Polnisch → Deutsch übersetzen (öffnet Google Translate)",
    requiresArg: true,
  },
  {
    kind: "resize",
    keyword: "rz",
    syntax: "rz [px|%] <W>[x<H>]",
    description:
      "Resize the selected image(s) in Finder/Explorer (Lanczos3) — one number is percent (`rz 50`), two are pixels (`rz 1200x800`); `px`/`%` force a mode",
    description_de: "Ausgewählte Bilder im Finder/Explorer skalieren (Lanczos3) — eine Zahl ist Prozent (`rz 50`), zwei sind Pixel (`rz 1200x800`); `px`/`%` erzwingen einen Modus",
    requiresArg: true,
  },
  {
    kind: "resize",
    keyword: "resize",
    syntax: "resize <W>x<H>",
    description: "Alias for rz",
    description_de: "Alias für rz",
    requiresArg: true,
    hidden: true,
  },
  {
    kind: "optim",
    keyword: "optim",
    syntax: "optim",
    description:
      "Compress the selected image(s) in Finder/Explorer (PNG/JPEG → <name>-optim); else the clipboard PNG",
    description_de: "Ausgewählte Bilder im Finder/Explorer komprimieren (PNG/JPEG → <Name>-optim); sonst das PNG aus der Zwischenablage",
    requiresArg: false,
  },
  {
    kind: "optim",
    keyword: "optimize",
    syntax: "optimize",
    description: "Alias for optim",
    description_de: "Alias für optim",
    requiresArg: false,
    hidden: true,
  },
  {
    kind: "rmvvls",
    keyword: "rmvvls",
    syntax: "rmvvls <text>",
    description: "Remove vowels from text → clipboard (e.g. rmvvls hello → hll)",
    description_de: "Vokale aus Text entfernen → Zwischenablage (z. B. rmvvls hello → hll)",
    requiresArg: true,
  },
  // ── System commands ────────────────────────────────────────────────
  {
    kind: "kill",
    keyword: "kill",
    syntax: "kill [-9] [pattern | pid]",
    description:
      "Kill a process — live picker by name or PID (e.g. kill slack, kill 1234, kill -9 …)",
    description_de: "Prozess beenden — Live-Auswahl per Name oder PID (z. B. kill slack, kill 1234, kill -9 …)",
    // requiresArg = false → empty `kill` is valid; the UI opens the
    // process picker showing all processes for selection.
    requiresArg: false,
  },
  {
    kind: "reboot",
    keyword: "reboot",
    syntax: "reboot",
    description: "Restart the system (macOS — confirms before executing)",
    description_de: "System neu starten (macOS — fragt vorher nach)",
    requiresArg: false,
    rejectsArg: true,
  },
  {
    kind: "shutdown",
    keyword: "shutdown",
    syntax: "shutdown",
    description: "Power off the system (macOS — confirms before executing)",
    description_de: "System ausschalten (macOS — fragt vorher nach)",
    requiresArg: false,
    rejectsArg: true,
  },
  {
    kind: "lock",
    keyword: "lock",
    syntax: "lock",
    description: "Lock the screen (macOS — no confirmation, instant)",
    description_de: "Bildschirm sperren (macOS — ohne Rückfrage, sofort)",
    requiresArg: false,
    rejectsArg: true,
  },
  {
    kind: "mute",
    keyword: "mute",
    syntax: "mute",
    description: "Toggle system mute / unmute (macOS)",
    description_de: "Systemton stumm/laut schalten (macOS)",
    requiresArg: false,
    rejectsArg: true,
  },
  {
    kind: "freeze",
    keyword: "freeze",
    syntax: "freeze",
    description:
      "Block all keyboard / mouse input — unlock with the configured chord (default: i + r)",
    description_de: "Alle Tastatur-/Mauseingaben blockieren — Entsperren mit dem konfigurierten Akkord (Standard: i + r)",
    requiresArg: false,
    // Input-lock backend (CGEventTap) is macOS-only.
    platform: ["mac"],
  },
  // ── nosleep — persistent AC sleep profile (macOS) ─────────────────
  {
    kind: "nosleep",
    keyword: "nosleep",
    syntax: "nosleep [on|off]",
    description:
      "Lock the persistent AC sleep profile (pmset -c sleep 0, with an admin prompt) — survives reboots",
    description_de: "Dauerhaftes Einschlafen am Netzteil sperren (pmset -c sleep 0, mit Admin-Prompt) — überlebt Neustarts",
    requiresArg: false,
    platform: ["mac"],
  },
  {
    kind: "alias",
    keyword: "alias",
    syntax: "alias [name]",
    description:
      "Create a shell alias, guided — enter a command + name, copy the per-OS create command or create it directly",
    description_de: "Shell-Alias geführt anlegen — Befehl + Name eingeben, Anlege-Befehl je OS kopieren oder direkt anlegen",
    requiresArg: false,
  },
  {
    kind: "clown",
    keyword: "clown",
    syntax: "clown [text]",
    description:
      "wRiTe TeXt LiKe tHiS — mock case, l33t, Ｖａｐｏｒｗａｖｅ, 𝕕𝕠𝕦𝕓𝕝𝕖, upside-down and more; the clipboard without an argument",
    description_de: "TeXt sO sChrEibEn — Mock-Case, L33t, Ｖａｐｏｒｗａｖｅ, 𝕕𝕠𝕦𝕓𝕝𝕖, Kopfüber u. a.; ohne Argument die Zwischenablage",
    requiresArg: false,
  },
  // ── repo — git activity stats (repo2viz-style) ────────────────────
  {
    kind: "repo",
    keyword: "repo",
    syntax: "repo [url|pfad]",
    description:
      "Git repo statistics (repo2viz style): commits, contributors, weekday/hour, file types — from a URL, path or Finder .git folder",
    description_de: "Git-Repo-Statistik (repo2viz-Stil): Commits, Mitwirkende, Wochentag/Stunde, Dateitypen — als URL, Pfad oder Finder-.git-Ordner",
    requiresArg: false,
  },
  {
    kind: "repo-export",
    keyword: "export",
    syntax: "export [url|pfad]",
    description: "Export the repo analysis as a self-contained HTML to ~/Downloads",
    description_de: "Repo-Auswertung als self-contained HTML nach ~/Downloads exportieren",
    requiresArg: false,
  },
  // ── rickroll — you know the rules ─────────────────────────────────
  {
    kind: "rickroll",
    keyword: "rickroll",
    syntax: "rickroll",
    description: "Never gonna give you up — plays the video (with sound) in the preview",
    description_de: "Never gonna give you up — spielt das Video (mit Ton) in der Preview",
    requiresArg: false,
  },
  // ── cheatsheet — every binding on one page ────────────────────────
  {
    kind: "cheatsheet",
    keyword: "cheatsheet",
    syntax: "cheatsheet [search]",
    description: "Cheat sheet — every gesture, key, mouse and modifier binding on one page; PDF, export, import",
    description_de: "Spickzettel — alle Gesten-, Tasten-, Maus- und Sondertasten-Zuordnungen auf einer Seite; PDF, Export, Import",
    requiresArg: false,
  },
  {
    kind: "cheatsheet",
    keyword: "spickzettel",
    syntax: "spickzettel [suche]",
    description: "Cheat sheet — every gesture, key, mouse and modifier binding on one page; PDF, export, import",
    description_de: "Spickzettel — alle Gesten-, Tasten-, Maus- und Sondertasten-Zuordnungen auf einer Seite; PDF, Export, Import",
    requiresArg: false,
  },
  // ── clock — world clock ───────────────────────────────────────────
  {
    kind: "clock",
    keyword: "clock",
    syntax: "clock",
    description: "World clock — live times of major cities, extendable via autocomplete",
    description_de: "Weltzeituhr — Live-Zeiten wichtiger Städte, per Autocomplete erweiterbar",
    requiresArg: false,
    rejectsArg: true,
  },
  // ── meeting — live transcription of microphone + system audio ─────
  {
    kind: "meeting",
    keyword: "meeting",
    syntax: "meeting",
    description: "Live transcription of microphone and system audio, with a ticker and crash-safe transcripts",
    description_de: "Live-Transkription von Mikrofon und Systemton, mit Laufband und absturzsicheren Transkripten",
    requiresArg: false,
    platform: ["mac"],
  },
  {
    kind: "meeting",
    keyword: "mitschrift",
    syntax: "mitschrift",
    description: "Live transcription — alias of meeting.",
    description_de: "Live-Transkription — Alias von meeting.",
    requiresArg: false,
    platform: ["mac"],
  },
  // ── convert / cv — units + currencies, live preview ───────────────
  {
    kind: "convert",
    keyword: "convert",
    syntax: "convert [wert] [einheit] [in ziel]",
    description:
      "Convert units & currencies — `cv 165 mph` shows all speeds, `cv 20 usd in eur`",
    description_de: "Einheiten & Währungen umrechnen — `cv 165 mph` zeigt alle Geschwindigkeiten, `cv 20 usd in eur`",
    requiresArg: false,
  },
  {
    kind: "convert",
    keyword: "cv",
    syntax: "cv [wert] [einheit] [in ziel]",
    description: "Convert units & currencies — short form of convert",
    description_de: "Einheiten & Währungen umrechnen — Kurzform von convert",
    requiresArg: false,
  },
  // ── disk / daisy — DaisyDisk-style disk usage ─────────────────────
  {
    kind: "disk",
    keyword: "disk",
    syntax: "disk [pfad]",
    description:
      "Disk usage à la DaisyDisk: a sunburst of folder sizes, drill-down, largest files",
    description_de: "Speicher-Analyse à la DaisyDisk: Sunburst-Diagramm der Ordnergrößen, Drill-down, größte Dateien",
    requiresArg: false,
  },
  {
    kind: "disk",
    keyword: "daisy",
    syntax: "daisy [pfad]",
    description: "Disk usage — alias of disk (DaisyDisk style).",
    description_de: "Speicher-Analyse — Alias von disk (DaisyDisk-Stil).",
    requiresArg: false,
  },
  // ── adb — Android device control ──────────────────────────────────
  {
    kind: "adb",
    keyword: "adb",
    syntax: "adb [koppeln|steuern|fernbedienung|apps|spiegeln|installieren|…]",
    description:
      "Control an Android phone: pair by QR code, dashboard, switches, remote, screenshot, mirroring, apps and APK install",
    description_de: "Android-Handy steuern: per QR-Code koppeln, Übersicht, Schalter, Fernbedienung, Screenshot, Spiegeln, Apps und APK-Installation",
    requiresArg: false,
  },
  {
    kind: "adb",
    keyword: "android",
    syntax: "android [koppeln|steuern|…]",
    description: "Android phone control — alias of `adb` (same command).",
    description_de: "Android-Handy steuern — Alias von `adb` (gleicher Befehl).",
    requiresArg: false,
  },
  // ── loc — lines-of-code statistics ────────────────────────────────
  {
    kind: "pagespeed",
    keyword: "pagespeed",
    syntax: "pagespeed <url>",
    description:
      "Google PageSpeed Insights — desktop and mobile side by side, exportable as HTML/PDF",
    description_de: "Google PageSpeed Insights — Desktop und Mobil nebeneinander, als HTML/PDF exportierbar",
    requiresArg: true,
  },
  {
    kind: "loc",
    keyword: "loc",
    syntax: "loc [pfad]",
    description:
      "Lines of code for the Finder selection (or a path) — code/comments/blanks per language, with charts",
    description_de: "Lines of code für die Finder-Auswahl (oder einen Pfad) — pro Sprache Code/Kommentare/Leerzeilen, mit Charts",
    requiresArg: false,
  },
  // ── Wakelock / caffeine (keep-awake) ──────────────────────────────
  // `wakelock on|off` and the `caffeine on|off` alias. The on/off arg
  // (no more `=1`/`=0`) parses via `parseWakelockArg`.
  {
    kind: "wakelock",
    keyword: "wakelock",
    syntax: "wakelock on|off|dark",
    description:
      "Keep awake (pause sleep + screen lock). `wakelock dark` = screen may sleep, system stays awake",
    description_de: "Wach halten (Schlaf + Bildschirmsperre pausieren). `wakelock dark` = Bildschirm darf schlafen, System bleibt wach",
    requiresArg: true,
  },
  {
    kind: "wakelock",
    keyword: "caffeine",
    syntax: "caffeine on|off|dark",
    description: "Keep awake — alias of wakelock. e.g. `caffeine on` / `caffeine dark`",
    description_de: "Wach halten — Alias von wakelock. z. B. `caffeine on` / `caffeine dark`",
    requiresArg: true,
  },
  // ── Bruno — German income-tax / net-pay calculator ────────────────
  {
    kind: "bruno",
    keyword: "bruno",
    syntax: "bruno [frei|gewerbe|selbst] <€>[m|j]",
    description:
      "Gross → net (2025). `bruno 60000` yearly · `bruno 5000m` monthly · `bruno frei 80000` / `bruno gewerbe 80000` = self-employed (yearly profit; frei = no trade tax) · `bruno selbst 80000` uses the Settings business type · ⇥ toggles the mode",
    description_de: "Brutto → Netto (2025). `bruno 60000` jährlich · `bruno 5000m` monatlich · `bruno frei 80000` / `bruno gewerbe 80000` = Selbständige (Jahresgewinn; frei = keine Gewerbesteuer) · `bruno selbst 80000` nutzt den Settings-Betriebstyp · ⇥ wechselt den Modus",
    requiresArg: true,
  },
  // ── Timer ─────────────────────────────────────────────────────────
  {
    kind: "timer",
    keyword: "timer",
    syntax: "timer <N>[s|min|h] [label]",
    description:
      "Timer + alarm. e.g. `timer 12` (12 min) · `timer 25min Tee` · `timer 1h30m`",
    description_de: "Timer + Alarm. z. B. `timer 12` (12 Min.) · `timer 25min Tee` · `timer 1h30m`",
    requiresArg: true,
  },
  // ── Benchmark (two spellings, one command — the countdown/timer pattern) ──
  {
    kind: "bluetooth",
    keyword: "bluetooth",
    syntax: "bluetooth",
    description:
      "Manage Bluetooth devices — connect, disconnect, unpair (list with live status).",
    description_de: "Bluetooth-Geräte verwalten — verbinden, trennen, entkoppeln (Liste mit Live-Status).",
    requiresArg: false,
    platform: ["mac"],
  },
  {
    kind: "bluetooth",
    keyword: "bt",
    syntax: "bt",
    description: "Bluetooth devices — alias of `bluetooth` (same command, short form).",
    description_de: "Bluetooth-Geräte — Alias von `bluetooth` (gleicher Befehl, Kurzform).",
    requiresArg: false,
    platform: ["mac"],
  },
  {
    kind: "logi",
    keyword: "logi",
    syntax: "logi",
    description: "Logitech mouse settings — pointer speed, scroll wheel, buttons and battery.",
    description_de: "Logitech-Maus einstellen — Zeigergeschwindigkeit, Scrollrad, Tasten und Akku.",
    requiresArg: false,
    platform: ["mac"],
  },
  {
    kind: "logi",
    keyword: "mouse",
    syntax: "mouse",
    description: "Logitech mouse settings — alias of `logi`.",
    description_de: "Logitech-Maus einstellen — Alias von `logi`.",
    requiresArg: false,
    platform: ["mac"],
  },
  {
    kind: "logi",
    keyword: "maus",
    syntax: "maus",
    description: "Logitech mouse settings — alias of `logi`.",
    description_de: "Logitech-Maus einstellen — Alias von `logi`.",
    requiresArg: false,
    platform: ["mac"],
  },
  // ── btsniff: Bluetooth-Capture-Analyse (eigenständig vom bt-Befehl) ──
  {
    kind: "btsniff",
    keyword: "btsniff",
    syntax: "btsniff",
    description:
      "Analyse a Bluetooth capture — import .pklg / btsnoop / pcapng, HCI/ATT/GATT decoded.",
    description_de: "Bluetooth-Capture analysieren — .pklg / btsnoop / pcapng importieren, HCI/ATT/GATT dekodiert.",
    requiresArg: false,
  },
  {
    kind: "btsniff",
    keyword: "btcap",
    syntax: "btcap",
    description: "Bluetooth capture analysis — alias of `btsniff` (same command).",
    description_de: "Bluetooth-Capture-Analyse — Alias von `btsniff` (gleicher Befehl).",
    requiresArg: false,
  },
  {
    kind: "btsniff",
    keyword: "btcapture",
    syntax: "btcapture",
    description: "Bluetooth capture analysis — alias of `btsniff` (same command).",
    description_de: "Bluetooth-Capture-Analyse — Alias von `btsniff` (gleicher Befehl).",
    requiresArg: false,
  },
  {
    kind: "btsniff",
    keyword: "blecap",
    syntax: "blecap",
    description: "Bluetooth capture analysis — alias of `btsniff` (same command).",
    description_de: "Bluetooth-Capture-Analyse — Alias von `btsniff` (gleicher Befehl).",
    requiresArg: false,
  },
  // ── mailcheck: E-Mail-Zustellbarkeit prüfen (Syntax → DNS/MX → SMTP) ──
  {
    kind: "mailcheck",
    keyword: "mailcheck",
    syntax: "mailcheck <email>",
    description:
      "Check e-mail deliverability — syntax, domain, MX records and a non-invasive SMTP probe.",
    description_de: "E-Mail-Zustellbarkeit prüfen — Syntax, Domain, MX-Records und nicht-invasive SMTP-Prüfung.",
    requiresArg: true,
  },
  {
    kind: "mailcheck",
    keyword: "emailcheck",
    syntax: "emailcheck <email>",
    description: "E-mail check — alias of `mailcheck` (same command).",
    description_de: "E-Mail-Prüfung — Alias von `mailcheck` (gleicher Befehl).",
    requiresArg: true,
  },
  {
    kind: "mailcheck",
    keyword: "mailverify",
    syntax: "mailverify <email>",
    description: "E-mail check — alias of `mailcheck` (same command).",
    description_de: "E-Mail-Prüfung — Alias von `mailcheck` (gleicher Befehl).",
    requiresArg: true,
  },
  {
    kind: "mailcheck",
    keyword: "mxcheck",
    syntax: "mxcheck <email>",
    description: "E-mail check — alias of `mailcheck` (same command).",
    description_de: "E-Mail-Prüfung — Alias von `mailcheck` (gleicher Befehl).",
    requiresArg: true,
  },
  {
    kind: "benchmark",
    keyword: "benchmark",
    syntax: "benchmark",
    description: "CPU benchmark — preview, then measure single- and multi-core on confirmation.",
    description_de: "CPU-Benchmark — Vorschau, dann auf Bestätigung Single- und Multi-Core messen.",
    requiresArg: false,
  },
  {
    kind: "dezibel",
    keyword: "dezibel",
    syntax: "dezibel",
    description: "Live loudness in dB (SPL estimate) — animated readout in the preview (microphone).",
    description_de: "Live-Lautstärke in dB (SPL-Schätzung) — animierte Anzeige in der Vorschau (Mikrofon).",
    requiresArg: false,
    rejectsArg: true,
  },
  {
    kind: "8bit",
    keyword: "8bit",
    syntax: "8bit [on|off|focus|lens|palette|preset]",
    description:
      "Live retro overlay over the whole screen — pixelation, colour palette, dithering, CRT. Settings and preview in the panel.",
    description_de: "Live-Retro-Overlay über den ganzen Bildschirm — Pixelung, Farbpalette, Dithering, CRT. Einstellungen und Vorschau im Panel.",
    requiresArg: false,
    platform: ["mac", "win"],
  },
  {
    kind: "16bit",
    keyword: "16bit",
    syntax: "16bit [on|off|focus|lens|palette|preset]",
    description: "Retro overlay in 16-bit everyday mode — alias of `8bit`.",
    description_de: "Retro-Overlay im 16-Bit-Alltagsmodus — Alias von `8bit`.",
    requiresArg: false,
    hidden: true,
    platform: ["mac", "win"],
  },
  {
    kind: "gestures",
    keyword: "gestures",
    syntax: "gestures [on|off|calibrate|record]",
    description:
      "Gesture guard: live trackpad view (fingers, thumb, palm), sliders per device profile, the last 20 decisions, calibration and recordings.",
    description_de: "Gesten-Schutz: Live-Ansicht des Trackpads (Finger, Daumen, Handballen), Regler je Geräteprofil, die letzten 20 Entscheidungen, Kalibrierung und Aufnahmen.",
    requiresArg: false,
  },
  {
    kind: "gestures",
    keyword: "gesten",
    syntax: "gesten [on|off|calibrate|record]",
    description: "Gesture guard — alias of `gestures`.",
    description_de: "Gesten-Schutz — Alias von `gestures`.",
    requiresArg: false,
    hidden: true,
  },
  {
    kind: "lumen",
    keyword: "lumen",
    syntax: "lumen",
    description: "Live ambient brightness in lux — if the device exposes a sensor.",
    description_de: "Live-Umgebungshelligkeit in Lux — sofern das Gerät einen Sensor bereitstellt.",
    requiresArg: false,
  },
  {
    kind: "dezibel",
    keyword: "db",
    syntax: "db",
    description: "Live loudness — alias of `dezibel` (same command, short form).",
    description_de: "Live-Lautstärke — Alias von `dezibel` (gleicher Befehl, Kurzform).",
    requiresArg: false,
    rejectsArg: true,
  },
  {
    kind: "benchmark",
    keyword: "performance",
    syntax: "performance",
    description: "CPU benchmark — alias of `benchmark` (same command).",
    description_de: "CPU-Benchmark — Alias von `benchmark` (gleicher Befehl).",
    requiresArg: false,
  },
  {
    kind: "timer",
    keyword: "countdown",
    syntax: "countdown <N>[s|min|h]",
    description: "Timer — alias of `timer` (same command, descriptive name).",
    description_de: "Timer — Alias von `timer` (gleicher Befehl, sprechender Name).",
    requiresArg: true,
  },
  // ── Alarm (absolute clock time) ───────────────────────────────────
  {
    kind: "alarm",
    keyword: "alarm",
    syntax: "alarm [day|date] <HH:MM> [label]",
    description:
      "Alarm at a clock time or date. e.g. `alarm 7:30` · `alarm morgen 7:30 Zahnarzt` · `alarm 24.12. 18:00`",
    description_de: "Wecker zu Uhrzeit oder Datum. z. B. `alarm 7:30` · `alarm morgen 7:30 Zahnarzt` · `alarm 24.12. 18:00`",
    requiresArg: true,
  },
  {
    kind: "alarm",
    keyword: "wecker",
    syntax: "wecker [Tag|Datum] <HH:MM> [Name]",
    description: "Alarm — alias of `alarm`.",
    description_de: "Wecker — Alias von `alarm`.",
    requiresArg: true,
  },
  // ── Password generator ────────────────────────────────────────────
  {
    kind: "pwgen",
    keyword: "pwgen",
    syntax: "pwgen [N]",
    description:
      "Password generator. Bare `pwgen` uses a default length; `pwgen 16` sets it. Enter copies; Alt+Enter = alphanumeric only. Dict + leet modes via preview-pane buttons.",
    description_de: "Passwortgenerator. `pwgen` nutzt eine Standardlänge; `pwgen 16` setzt sie. Enter kopiert; Alt+Enter = nur alphanumerisch. Wörterbuch- + Leet-Modus über die Knöpfe in der Vorschau.",
    // No required arg — bare `pwgen` immediately surfaces the generator
    // action (default length) at the top instead of a faint suggestion
    // that lets matching snippets outrank it.
    requiresArg: false,
  },
  // ── Fake-data generator ────────────────────────────────────────────
  {
    kind: "faker",
    keyword: "faker",
    syntax: "faker [gen] [n] [@locale] [--json|csv|sql|ts]",
    description:
      "Realistic fake test data. Bare `faker` lists generators with live samples; `faker person 50 --csv @de` fills the clipboard with 50 German person records. `faker tpl \\\"{name} <{email}>\\\"` for templates. Cmd/Ctrl+R rerolls.",
    description_de: "Realistische Testdaten. `faker` listet Generatoren mit Live-Beispielen; `faker person 50 --csv @de` legt 50 deutsche Personendatensätze in die Zwischenablage. `faker tpl \\\"{name} <{email}>\\\"` für Vorlagen. Cmd/Ctrl+R würfelt neu.",
    // Bare `faker` opens the catalogue (no required arg).
    requiresArg: false,
  },
  {
    kind: "faker",
    keyword: "fake",
    syntax: "fake [gen] [n]",
    description: "Alias for faker.",
    description_de: "Alias für faker.",
    requiresArg: false,
    hidden: true,
  },
  // ── Security command builders (sec) ─────────────────────────────────
  {
    kind: "sec",
    keyword: "sec",
    syntax: "sec [nmap|sqlmap|ferox|john] [preset] [target]",
    description:
      "Guided pentest-command builders — nmap · sqlmap · feroxbuster · John. Pick a preset, fill the target; Inspector Rust builds the correct (sh/bash-quoted) command line with a flag cheat-sheet. Enter copies it; ⌘/Ctrl+Enter opens your terminal with it inserted (macOS). It never scans itself. Authorized targets only.",
    description_de: "Geführte Pentest-Befehls-Baukästen — nmap · sqlmap · feroxbuster · John. Vorlage wählen, Ziel ausfüllen; Inspector Rust baut die korrekte (sh/bash-gequotete) Befehlszeile mit Flag-Spickzettel. Enter kopiert; ⌘/Ctrl+Enter öffnet das Terminal mit eingesetztem Befehl (macOS). Scannt nie sich selbst. Nur für freigegebene Ziele.",
    requiresArg: false,
  },
  // Direct tool keywords (muscle-memory). Hidden so they don't clutter
  // autocomplete, but typing them still opens the builder.
  { kind: "sec", keyword: "nmap", syntax: "nmap [preset] [target]", description: "nmap command builder.",
    description_de: "nmap-Befehls-Baukasten.", requiresArg: false, hidden: true },
  { kind: "sec", keyword: "sqlmap", syntax: "sqlmap [preset] [url]", description: "sqlmap command builder.",
    description_de: "sqlmap-Befehls-Baukasten.", requiresArg: false, hidden: true },
  { kind: "sec", keyword: "feroxbuster", syntax: "feroxbuster [preset] [url]", description: "feroxbuster command builder.",
    description_de: "feroxbuster-Befehls-Baukasten.", requiresArg: false, hidden: true },
  { kind: "sec", keyword: "ferox", syntax: "ferox [preset] [url]", description: "feroxbuster command builder.",
    description_de: "feroxbuster-Befehls-Baukasten.", requiresArg: false, hidden: true },
  { kind: "sec", keyword: "john", syntax: "john [preset] [hashfile]", description: "John the Ripper command builder.",
    description_de: "John-the-Ripper-Befehls-Baukasten.", requiresArg: false, hidden: true },
  // ── File/folder creation in the front file-manager window's dir ──
  //    (Finder on macOS, Explorer on Windows)
  {
    kind: "touch",
    keyword: "touch",
    syntax: 'touch <name> | touch "text" > <file>',
    description:
      'Create a file (nested OK, e.g. touch a/b/c.txt) in the active folder — `touch "text" > notiz.md` writes the text exactly as typed or pasted',
    description_de:
      'Datei anlegen (verschachtelt möglich, z. B. touch a/b/c.txt) im aktiven Ordner — `touch "Text" > notiz.md` schreibt den Text genau wie getippt oder eingefügt',
    requiresArg: true,
    // File-manager integration exists on macOS (Finder) + Windows (Explorer).
    platform: ["mac", "win"],
  },
  {
    kind: "echo",
    keyword: "echo",
    syntax: 'echo "text" > <file>  ·  >> appends',
    description:
      "Write text into a file in the active folder, Unix-style — formatting, indentation and pasted line breaks are kept exactly",
    description_de: "Text Unix-artig in eine Datei im aktiven Ordner schreiben — Formatierung, Einrückung und eingefügte Zeilenumbrüche bleiben exakt erhalten",
    requiresArg: true,
    platform: ["mac", "win"],
  },
  {
    kind: "mkdir",
    keyword: "mkdir",
    syntax: "mkdir <name>",
    description:
      "Create a folder (nested OK, e.g. mkdir a/b) in the active Explorer/Finder folder",
    description_de: "Ordner anlegen (auch verschachtelt, z. B. mkdir a/b) im aktiven Explorer-/Finder-Ordner",
    requiresArg: true,
    platform: ["mac", "win"],
  },
  {
    kind: "terminal",
    keyword: "terminal",
    syntax: "terminal",
    description: "Open a terminal at the active Explorer/Finder window's folder",
    description_de: "Terminal im Ordner des aktiven Explorer-/Finder-Fensters öffnen",
    requiresArg: false,
    platform: ["mac", "win"],
  },
  {
    kind: "trim",
    keyword: "trim",
    syntax: "trim [path]",
    description:
      "Trim the selected video or audio file in Finder directly in the preview (waveform, playback, lossless or frame-accurate)",
    description_de:
      "Ausgewählte Video- oder Audiodatei im Finder direkt in der Vorschau trimmen (Wellenform, Wiedergabe, verlustfrei oder bildgenau)",
    requiresArg: false,
  },
  {
    kind: "transcribe",
    keyword: "transcribe",
    syntax: "transcribe [pfad | link | --start | --stop] [--language de] [--format srt] [--copy]",
    description: "Audio/Video → TXT/SRT/VTT/MD locally · Finder selection, path or video link · --start dictates from the microphone",
    description_de: "Audio/Video → TXT/SRT/VTT/MD lokal · Finder-Auswahl, Pfad oder Videolink · --start diktiert vom Mikrofon",
    requiresArg: false,
    platform: ["mac"],
  },
  {
    kind: "transcribe",
    keyword: "ts",
    syntax: "ts [pfad | link | --start | --stop] [--language de] [--format srt] [--copy]",
    description: "Alias for transcribe",
    description_de: "Alias für transcribe",
    requiresArg: false,
    platform: ["mac"],
  },
  // ── Files → PDF ────────────────────────────────────────────────────
  {
    kind: "md2pdf",
    keyword: "2pdf",
    syntax: "2pdf [--smart] [--dark] [--sign] [pfad]",
    description:
      "File → A4 PDF: Markdown, Word, Excel, CSV, HTML, JSON, logs, source code with line numbers, images (like Ctrl+Shift+M). --smart for planned page breaks, --dark for the dark theme, --sign for your footer line. Without a path: Finder selection; taken → “Name 2.pdf”",
    description_de:
      "Datei → A4-PDF: Markdown, Word, Excel, CSV, HTML, JSON, Logs, Quelltext mit Zeilennummern, Bilder (wie Ctrl+Shift+M). --smart für geplante Seitenumbrüche, --dark für das dunkle Farbschema, --sign für deine Fußzeile. Ohne Pfad: Finder-Auswahl; belegt → „Name 2.pdf“",
    requiresArg: false,
    // macOS: WKWebView (selection or path). Windows: Edge headless (path).
    // Linux has no PDF backend yet.
    platform: ["mac", "win"],
  },
  {
    // The command's first name (Markdown only, until 0.266.0) keeps working.
    kind: "md2pdf",
    keyword: "md2pdf",
    syntax: "md2pdf [--smart] [--dark] [--sign] [pfad]",
    description: "Same as 2pdf: file → A4 PDF (Markdown, Word, Excel, CSV, HTML, source code …)",
    description_de: "Wie 2pdf: Datei → A4-PDF (Markdown, Word, Excel, CSV, HTML, Quelltext …)",
    requiresArg: false,
    platform: ["mac", "win"],
  },
  {
    kind: "2png",
    keyword: "2png",
    syntax: "2png [path]",
    description:
      "Convert WebP, SVG, JPEG, GIF or BMP to PNG next to the file (Finder/Explorer selection or path)",
    description_de:
      "WebP, SVG, JPEG, GIF oder BMP in PNG umwandeln (neben der Datei; Finder/Explorer-Auswahl oder Pfad)",
    requiresArg: false,
  },
  {
    kind: "shot-region",
    keyword: "shot",
    syntax: "shot [seconds]",
    description:
      "Screenshot a region (same as Ctrl+Shift+S). Optional self-timer, e.g. `shot 3`",
    description_de: "Bildschirmfoto eines Bereichs (wie Ctrl+Shift+S). Optionaler Selbstauslöser, z. B. `shot 3`",
    requiresArg: false,
  },
  {
    kind: "shot-full",
    keyword: "shotfull",
    syntax: "shotfull [seconds]",
    description: "Screenshot the whole screen (optional self-timer)",
    description_de: "Bildschirmfoto des ganzen Bildschirms (optionaler Selbstauslöser)",
    requiresArg: false,
  },
  {
    kind: "shot-window",
    keyword: "shotwin",
    syntax: "shotwin [seconds]",
    description: "Screenshot the active window (optional self-timer)",
    description_de: "Bildschirmfoto des aktiven Fensters (optionaler Selbstauslöser)",
    requiresArg: false,
  },
  {
    kind: "shot-last",
    keyword: "shotlast",
    syntax: "shotlast",
    description: "Repeat the last screenshot mode",
    description_de: "Letzten Bildschirmfoto-Modus wiederholen",
    requiresArg: false,
  },
  {
    kind: "clean",
    keyword: "clean",
    syntax: "clean",
    description:
      "Clean caches/logs — shows a preview first, deletes only after you confirm",
    description_de: "Caches/Logs aufräumen — zeigt erst eine Vorschau, löscht erst nach Bestätigung",
    requiresArg: false,
    rejectsArg: true,
  },
  {
    kind: "clean",
    keyword: "cleanup",
    syntax: "cleanup",
    description: "Alias for clean",
    description_de: "Alias für clean",
    requiresArg: false,
    rejectsArg: true,
    hidden: true,
  },
  {
    kind: "brightness",
    keyword: "brightness",
    syntax: "brightness",
    description: "Adjust monitor brightness — opens a slider per (DDC) monitor",
    description_de: "Monitorhelligkeit anpassen — öffnet einen Regler je (DDC-)Monitor",
    requiresArg: false,
  },
  {
    kind: "brightness",
    keyword: "bri",
    syntax: "bri",
    description: "Alias for brightness",
    description_de: "Alias für brightness",
    requiresArg: false,
    hidden: true,
  },
  {
    kind: "random",
    keyword: "rnd",
    syntax: "rnd [max] | rnd [min] [max]",
    description:
      "Roll a random number (default 1–6); `rnd 100` = 1–100, `rnd 5 500` = 5–500",
    description_de: "Zufallszahl würfeln (Standard 1–6); `rnd 100` = 1–100, `rnd 5 500` = 5–500",
    requiresArg: false,
  },
  {
    kind: "random",
    keyword: "random",
    syntax: "random [max] | random [min] [max]",
    description: "Alias for rnd",
    description_de: "Alias für rnd",
    requiresArg: false,
    hidden: true,
  },
  // Meme picker — only present in builds with the feature enabled
  // (VITE_IR_MEME !== "0"). A "without memes" build omits it entirely.
  ...(MEME_ENABLED
    ? [
        {
          kind: "meme" as const,
          keyword: "meme",
          syntax: "meme [query]",
          description: "Browse the meme library — fuzzy-filter, preview, Enter copies",
    description_de: "Meme-Bibliothek durchsuchen — unscharf filtern, Vorschau, Enter kopiert",
          requiresArg: false,
        },
      ]
    : []),
  {
    kind: "uuid",
    keyword: "uuid",
    syntax: "uuid [n]",
    description: "Generate random v4 UUID(s) → clipboard (default 1)",
    description_de: "Zufällige v4-UUID(s) erzeugen → Zwischenablage (Standard 1)",
    requiresArg: false,
  },
  {
    kind: "slug",
    keyword: "slug",
    syntax: "slug <text>",
    description: "Slugify text (URL-safe, lowercase) → clipboard",
    description_de: "Text sluggen (URL-sicher, klein) → Zwischenablage",
    requiresArg: true,
  },
  {
    kind: "hash",
    keyword: "hash",
    syntax: "hash <text>",
    description: "SHA-256 hex digest of text → clipboard",
    description_de: "SHA-256-Hex-Prüfsumme von Text → Zwischenablage",
    requiresArg: true,
  },
  {
    kind: "json",
    keyword: "json",
    syntax: "json",
    description: "Pretty-print the JSON on your clipboard → clipboard",
    description_de: "JSON aus der Zwischenablage formatieren → Zwischenablage",
    requiresArg: false,
  },
  {
    kind: "jwt",
    keyword: "jwt",
    syntax: "jwt",
    description: "Decode the JWT on your clipboard (header + payload) → clipboard",
    description_de: "JWT aus der Zwischenablage dekodieren (Header + Payload) → Zwischenablage",
    requiresArg: false,
  },
  {
    kind: "qr",
    keyword: "qr",
    syntax: "qr <text>",
    description: "Generate a QR code — live preview, copy PNG, save PNG or printable STL",
    description_de: "QR-Code erzeugen — Live-Vorschau, PNG kopieren, PNG oder druckbares STL sichern",
    requiresArg: true,
  },
  {
    kind: "sound",
    keyword: "sound",
    syntax: "sound",
    description: "Pick the audio output device — ↑↓ select, Enter switches to it",
    description_de: "Audioausgabegerät wählen — ↑↓ auswählen, Enter wechselt dorthin",
    requiresArg: false,
  },
  {
    kind: "sound",
    keyword: "audio",
    syntax: "audio",
    description: "Alias for sound",
    description_de: "Alias für sound",
    requiresArg: false,
    hidden: true,
  },
  {
    kind: "hue",
    keyword: "hue",
    syntax: "hue",
    description:
      "Control Philips Hue lamps — all-lamps switch + brightness + per-lamp colour",
    description_de: "Philips-Hue-Lampen steuern — Alle-Lampen-Schalter + Helligkeit + Farbe je Lampe",
    requiresArg: false,
  },
  {
    kind: "nospeaker",
    keyword: "nospeaker",
    syntax: "nospeaker [text]",
    description:
      "Play tones, melodies, beats or speech through the MacBook Force Touch trackpad (even when muted)",
    description_de:
      "Töne, Melodien, Beats oder Sprache über das MacBook Force-Touch-Trackpad abspielen (auch stummgeschaltet)",
    requiresArg: false,
    platform: ["mac"],
  },
  {
    kind: "stats",
    keyword: "stats",
    syntax: "stats",
    description:
      "Live system stats — CPU, memory, disks, network, temps, fans, battery & power",
    description_de: "Live-Systemwerte — CPU, Arbeitsspeicher, Platten, Netzwerk, Temperaturen, Lüfter, Akku & Strom",
    requiresArg: false,
  },
  {
    kind: "boom",
    keyword: "boom",
    syntax: "boom",
    description: "Audio enhancement — system EQ, presets & volume boost",
    description_de: "Klangverbesserung — System-EQ, Presets & Lautstärke-Boost",
    requiresArg: false,
    platform: ["mac", "win"],
  },
  {
    kind: "snitch",
    keyword: "snitch",
    syntax: "snitch [map]",
    description:
      "Network monitor — block apps' internet (best-effort) · `snitch map` plots live connections on a world map",
    description_de: "Netzwerk-Monitor — Internet von Apps blockieren (nach bestem Bemühen) · `snitch map` zeigt Verbindungen live auf einer Weltkarte",
    requiresArg: false,
    platform: ["mac"],
  },
  {
    kind: "shazam",
    keyword: "shazam",
    syntax: "shazam [history|lyrics]",
    description:
      "Identify the song playing (records ~10 s from the mic) · `shazam lyrics` copies its lyrics · `shazam history` opens your recognized-songs history",
    description_de: "Den laufenden Song erkennen (nimmt ~10 s vom Mikrofon auf) · `shazam lyrics` kopiert den Songtext · `shazam history` öffnet den Verlauf erkannter Songs",
    requiresArg: false,
  },
  {
    kind: "shazam",
    keyword: "lyrics",
    syntax: "lyrics",
    description:
      "Identify the song playing and copy its lyrics to the clipboard + history (same as `shazam lyrics`)",
    description_de: "Den laufenden Song erkennen und den Songtext in Zwischenablage + Verlauf kopieren (wie `shazam lyrics`)",
    requiresArg: false,
  },
  {
    kind: "spotify",
    keyword: "spotify",
    syntax: "spotify [now | history [today|yesterday|week|month|heute|gestern|woche|monat|artist <name>|<suche>] [export json|csv|md] | play | pause | stop | toggle | next | previous | volume <0-100> | seek <s>]",
    description:
      "Spotify desktop app: what's playing, your local play history (recorded on this Mac), export, and playback control",
    description_de: "Spotify-Desktop-App: was läuft, dein lokaler Wiedergabeverlauf (auf diesem Mac aufgezeichnet), Export und Steuerung",
    requiresArg: false,
    platform: ["mac"],
  },
  {
    kind: "github",
    keyword: "github",
    syntax: "github [stats | repos [sort] | repo <name> | followers | stars | trending | refresh | export json|csv [private] | connect]",
    description:
      "Your GitHub statistics: followers, stars, repository ranking and their growth over time, from local snapshots",
    description_de: "Deine GitHub-Statistik: Follower, Sterne, Repository-Rangliste und ihr Wachstum über die Zeit, aus lokalen Snapshots",
    requiresArg: false,
  },
  {
    kind: "record",
    keyword: "record",
    syntax: "record [search]",
    description:
      "Record the screen or a window (system audio, microphone, pointer data) into an editable project — Enter opens the recording HUD; text after it searches your projects",
    description_de:
      "Bildschirm oder Fenster aufnehmen (Systemton, Mikro, Zeigerdaten) als nachbearbeitbares Projekt — Enter öffnet das Aufnahme-HUD; Text dahinter durchsucht deine Projekte",
    requiresArg: false,
    platform: ["mac"],
  },
  {
    kind: "iris",
    keyword: "iris",
    syntax: "iris [dB]",
    description:
      "Red glow along the screen edges whenever the microphone exceeds a loudness threshold. `iris 55` arms it at 55 dB (SPL), a bare `iris` toggles, `iris 0` switches it off.",
    description_de: "Rotes Glimmen an den Bildschirmrändern, sobald das Mikrofon eine Lautstärkeschwelle überschreitet. `iris 55` schärft bei 55 dB (SPL), `iris` allein schaltet um, `iris 0` schaltet aus.",
    requiresArg: false,
  },
  {
    kind: "uptime",
    keyword: "uptime",
    syntax: "uptime",
    description: "Live system uptime — animated to the microsecond in the preview",
    description_de: "Live-System-Laufzeit — bis auf die Mikrosekunde animiert in der Vorschau",
    requiresArg: false,
    rejectsArg: true,
  },
  {
    kind: "weather",
    keyword: "weather",
    syntax: "weather [city]",
    description:
      "Weather for your location (or `weather berlin`) — current conditions + 5-day forecast, animated in the preview. Needs an OpenWeather API key (Settings → Weather).",
    description_de: "Wetter für deinen Standort (oder `weather berlin`) — aktuell + 5-Tage-Vorhersage, animiert in der Vorschau. Braucht einen OpenWeather-API-Schlüssel (Einstellungen → Wetter).",
    requiresArg: false,
  },
  {
    kind: "ip",
    keyword: "ip",
    syntax: "ip",
    description: "Show your public IP, approximate location, network and map",
    description_de: "Öffentliche IP, ungefährer Standort, Netzwerk und Karte anzeigen",
    requiresArg: false,
    rejectsArg: true,
  },
  {
    kind: "pulse",
    keyword: "pulse",
    syntax: "pulse",
    description: "Memory pressure, swap and SSD writes — live, with history, causers and an endurance forecast",
    description_de: "Speicherdruck, Swap und SSD-Schreibzugriffe — live, mit Verlauf, Verursachern und Lebensdauer-Prognose",
    requiresArg: false,
    platform: ["mac"],
  },
  // ── music — licence-safe local music generation (macOS, Apple Silicon) ─
  {
    kind: "music",
    keyword: "music",
    syntax: "music [style]",
    description: "Generate licence-safe instrumental music locally (ACE-Step 1.5, Apple Silicon) — first use sets up the engine",
    description_de: "Lizenzsichere Instrumentalmusik lokal erzeugen (ACE-Step 1.5, Apple Silicon) — der erste Gebrauch richtet den Motor ein",
    requiresArg: false,
    platform: ["mac"],
  },
  {
    kind: "music",
    keyword: "musik",
    syntax: "musik [style]",
    description: "Alias for music",
    description_de: "Alias für music",
    requiresArg: false,
    platform: ["mac"],
  },
  // ── vorlesen — read a text aloud, save it as M4A / MP3 (macOS) ──────
  {
    kind: "vorlesen",
    keyword: "vorlesen",
    syntax: "vorlesen [text]",
    description: "Read a text (or the clipboard) aloud — German and English, local or OpenAI voice; save as M4A or MP3",
    description_de: "Text (oder Zwischenablage) vorlesen — Deutsch und Englisch, lokale oder OpenAI-Stimme; als M4A oder MP3 speichern",
    requiresArg: false,
    platform: ["mac"],
  },
  {
    kind: "vorlesen",
    keyword: "speak",
    syntax: "speak [text]",
    description: "Alias for vorlesen",
    description_de: "Alias für vorlesen",
    requiresArg: false,
    platform: ["mac"],
  },
  {
    kind: "vorlesen",
    keyword: "tts",
    syntax: "tts [text]",
    description: "Alias for vorlesen",
    description_de: "Alias für vorlesen",
    requiresArg: false,
    platform: ["mac"],
  },
  {
    kind: "speedtest",
    keyword: "speedtest",
    syntax: "speedtest",
    description: "Measure download, upload and latency (Cloudflare) — results and history in the preview",
    description_de: "Download, Upload und Latenz messen (Cloudflare) — Ergebnisse und Verlauf in der Vorschau",
    requiresArg: false,
  },
  {
    kind: "weather",
    keyword: "wetter",
    syntax: "wetter [stadt]",
    description: "Alias for weather",
    description_de: "Alias für weather",
    requiresArg: false,
    hidden: true,
  },
  {
    kind: "tokens",
    keyword: "tokens",
    syntax: "tokens",
    description:
      "Claude Code token usage — cost, projects, sessions & models from the local Token Tracker",
    description_de: "Claude-Code-Token-Nutzung — Kosten, Projekte, Sitzungen & Modelle aus dem lokalen Token Tracker",
    requiresArg: false,
  },
  {
    kind: "limits",
    keyword: "limits",
    syntax: "limits",
    description:
      "Usage limits of Claude, Codex and Antigravity — session, week, per-model week, with reset times",
    description_de: "Nutzungslimits von Claude, Codex und Antigravity — Sitzung, Woche, Woche je Modell, mit Rücksetzzeiten",
    requiresArg: false,
  },
  {
    kind: "limits",
    keyword: "usage",
    syntax: "usage",
    description: "Usage limits of Claude, Codex and Antigravity (same panel as limits)",
    description_de: "Nutzungslimits von Claude, Codex und Antigravity (gleiches Panel wie limits)",
    requiresArg: false,
  },
  {
    kind: "task",
    keyword: "task",
    syntax: "task [beschreibung]",
    description:
      "AI tasks: the AI writes a script from your description, you approve it, it runs on an interval, at a time or on events",
    description_de: "KI-Tasks: die KI schreibt aus deiner Beschreibung ein Skript, du gibst es frei, es läuft im Intervall, zur Uhrzeit oder bei Ereignissen",
    requiresArg: false,
  },
  {
    kind: "auto",
    keyword: "auto",
    syntax: "auto [name]",
    description:
      "Automations: paste a text at a point on the screen, then press Enter or click — repeated, stopped with Esc",
    description_de:
      "Automationen: Text an einen Punkt auf dem Bildschirm einfügen, dann Enter oder Klick — wiederholt, Abbruch mit Esc",
    requiresArg: false,
    platform: ["mac"],
  },
  {
    kind: "auto",
    keyword: "automation",
    syntax: "automation [name]",
    description: "Alias for auto",
    description_de: "Alias für auto",
    requiresArg: false,
    hidden: true,
    platform: ["mac"],
  },
  {
    kind: "task",
    keyword: "ki",
    syntax: "ki [beschreibung]",
    description: "Alias for task",
    description_de: "Alias für task",
    requiresArg: false,
    hidden: true,
  },
  {
    kind: "calendar",
    keyword: "calendar",
    syntax: "calendar [month year]",
    description:
      "Month-view calendar in the preview — which weekday was that date? ←→ month · ↑↓ year",
    description_de: "Monatskalender in der Vorschau — welcher Wochentag war das Datum? ←→ Monat · ↑↓ Jahr",
    requiresArg: false,
  },
  {
    kind: "calendar",
    keyword: "cal",
    syntax: "cal [month year]",
    description: "Alias for calendar",
    description_de: "Alias für calendar",
    requiresArg: false,
    hidden: true,
  },
  {
    kind: "settings",
    keyword: "settings",
    syntax: "settings [section]",
    description: "Open the Settings tab (optionally jump to a section)",
    description_de: "Den Einstellungen-Tab öffnen (optional zu einer Sektion springen)",
    requiresArg: false,
  },
  {
    kind: "settings",
    keyword: "config",
    syntax: "config [section]",
    description: "Alias for settings",
    description_de: "Alias für settings",
    requiresArg: false,
    hidden: true,
  },
  {
    kind: "track",
    keyword: "track",
    syntax: "track on|off",
    description:
      "Time tracking — `track on` / `track off`; bare `track` opens the timesheet",
    description_de: "Zeiterfassung — `track on` / `track off`; `track` allein öffnet die Zeiterfassung",
    requiresArg: false,
    platform: ["mac"],
  },
  {
    kind: "disco",
    keyword: "disco",
    syntax: "disco 1|0",
    description:
      "Beat-sync Hue lamps to the mic — disco 1 = on, disco 0 = off (bare = toggle). Keeps running after the popup closes",
    description_de: "Hue-Lampen im Takt des Mikrofons — disco 1 = an, disco 0 = aus (allein = umschalten). Läuft nach dem Schließen des Popups weiter",
    requiresArg: false,
  },
  {
    kind: "figlet",
    keyword: "figlet",
    syntax: "figlet <text> [@font] [--width=n] [--center|--right]",
    description:
      "ASCII-art banners — type text to see it live, browse hundreds of fonts (each previews your text), Enter copies the selected one. e.g. figlet Hi @slant",
    description_de: "ASCII-Art-Banner — Text tippen für die Live-Vorschau, Hunderte Fonts durchblättern (jeder zeigt deinen Text), Enter kopiert den gewählten. z. B. figlet Hi @slant",
    requiresArg: false,
  },
  {
    kind: "figlet",
    keyword: "banner",
    syntax: "banner <text> [@font]",
    description: "Alias for figlet",
    description_de: "Alias für figlet",
    requiresArg: false,
    hidden: true,
  },
  {
    kind: "figlet",
    keyword: "ascii",
    syntax: "ascii <text> [@font]",
    description: "Alias for figlet",
    description_de: "Alias für figlet",
    requiresArg: false,
    hidden: true,
  },
  ...SEARCH_BANG_COMMANDS,
];

/** Parse the `rnd` / `random` argument into an inclusive `[min, max]`.
 *  - empty            → 1–6 (a die)
 *  - one number `N`   → 1–N
 *  - two numbers `A B`→ A–B (swapped if A > B)
 *  Returns `null` for anything non-integer or more than two numbers. */
export function parseRandomArg(arg: string): { min: number; max: number } | null {
  const t = arg.trim();
  if (t === "") return { min: 1, max: 6 };
  // Dash range: `5-500`, `1-2`, `5 - 500` (both bounds non-negative; a leading
  // `-` on a single number stays a negative bound via the space path below).
  const dash = t.match(/^(\d+)\s*-\s*(\d+)$/);
  if (dash) {
    let min = parseInt(dash[1], 10);
    let max = parseInt(dash[2], 10);
    if (min > max) [min, max] = [max, min];
    return { min, max };
  }
  const parts = t.split(/\s+/);
  if (parts.length > 2) return null;
  if (!parts.every((p) => /^-?\d+$/.test(p))) return null;
  const nums = parts.map((p) => parseInt(p, 10));
  let min: number;
  let max: number;
  if (nums.length === 1) {
    min = 1;
    max = nums[0];
  } else {
    min = nums[0];
    max = nums[1];
  }
  if (min > max) [min, max] = [max, min];
  return { min, max };
}

/** Uniform random integer in the inclusive range `[min, max]`, using the
 *  CSPRNG with rejection sampling to avoid modulo bias (same approach as
 *  the password generator). */
export function randomInt(min: number, max: number): number {
  const lo = Math.min(min, max);
  const hi = Math.max(min, max);
  const range = hi - lo + 1;
  if (range <= 1) return lo;
  const buf = new Uint32Array(1);
  // Largest multiple of `range` that fits in u32 — reject above it.
  const limit = Math.floor(0x1_0000_0000 / range) * range;
  let x: number;
  do {
    crypto.getRandomValues(buf);
    x = buf[0];
  } while (x >= limit);
  return lo + (x % range);
}

/** Format a byte count as a short human string (e.g. 1.2 MB). */
export function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  const units = ["KB", "MB", "GB", "TB"];
  let v = bytes / 1024;
  let i = 0;
  while (v >= 1024 && i < units.length - 1) {
    v /= 1024;
    i++;
  }
  return `${v.toFixed(v < 10 ? 1 : 0)} ${units[i]}`;
}

/** Parse an optional self-timer seconds argument for the screenshot
 *  commands. Empty / non-numeric → 0 (no delay). Capped at 60. */
export function parseShotDelay(arg: string): number {
  const n = parseInt(arg.trim(), 10);
  return Number.isFinite(n) && n > 0 ? Math.min(n, 60) : 0;
}

/** Default password length when `pwgen` is typed without a number. */
export const DEFAULT_PWGEN_LENGTH = 12;

/** Parse a wakelock/caffeine on/off argument. Accepts on/off (the new
 *  canonical syntax) plus 1/0/true/false for leniency. Returns the
 *  desired enabled state, or `null` if unrecognised. */
/**
 * Full wakelock/caffeine argument grammar (v0.116.0):
 *   `on` / `off` (+ 1/0/true/false/an/aus)   → full mode (screen forced on)
 *   `dark`                                    → toggle dark mode
 *   `dark on` / `dark off`                    → explicit dark mode
 * `dark` = system stays awake while the DISPLAY may sleep (caffeinate -is) —
 * the remote-reachability mode. `on: null` means "toggle against the current
 * dark state" (only the dark form toggles; bare on/off stays explicit).
 */
export type WakelockRequest = { dark: boolean; on: boolean | null };

export function parseWakelockRequest(arg: string): WakelockRequest | null {
  const t = arg.trim().toLowerCase();
  if (t === "dark") return { dark: true, on: null };
  const darkArg = t.match(/^dark\s+(\S+)$/);
  if (darkArg) {
    const on = parseWakelockArg(darkArg[1]);
    return on === null ? null : { dark: true, on };
  }
  const on = parseWakelockArg(t);
  return on === null ? null : { dark: false, on };
}

export function parseWakelockArg(arg: string): boolean | null {
  switch (arg.trim().toLowerCase()) {
    case "on":
    case "1":
    case "true":
    case "an":
      return true;
    case "off":
    case "0":
    case "false":
    case "aus":
      return false;
    default:
      return null;
  }
}

/** Parse the `track` argument: `on`/`start`/`1` → start, `off`/`stop`/`0` →
 *  stop, **empty** → open the timesheet, anything else → `null` (invalid). */
export function parseTrackArg(arg: string): "on" | "off" | "open" | null {
  const a = arg.trim().toLowerCase();
  if (a === "") return "open";
  if (a === "on" || a === "start" || a === "1") return "on";
  if (a === "off" || a === "stop" || a === "0") return "off";
  return null;
}

/** Parse the `disco` argument. `1`/`on`/`true` → on, `0`/`off`/`false` → off,
 *  empty/anything else → `null` meaning "toggle". */
export function parseDiscoArg(arg: string): boolean | null {
  switch (arg.trim().toLowerCase()) {
    case "on":
    case "1":
    case "true":
    case "an":
      return true;
    case "off":
    case "0":
    case "false":
    case "aus":
      return false;
    default:
      return null; // toggle
  }
}

const COMMAND_BY_KEYWORD = new Map<string, CommandSpec>(
  COMMANDS.map((c) => [c.keyword, c]),
);

/** O(1) lookup by exact keyword (COMMANDS has 145+ entries). */
export function lookupKeyword(keyword: string): CommandSpec | undefined {
  return COMMAND_BY_KEYWORD.get(keyword);
}

/** The keyword that types command `kind` back into the search bar. Usually the
 *  kind itself; a kind whose keyword differs (`repo-export` is typed `export`)
 *  gets its own keyword — writing the kind would leave an unparseable query and
 *  the panel closes in the same tick. */
export function canonicalKeyword(kind: CommandKind): string {
  const own = COMMANDS.find((c) => c.kind === kind && c.keyword === kind);
  return (own ?? COMMANDS.find((c) => c.kind === kind))?.keyword ?? kind;
}

/** Parsed command + its raw arg string ("" if none). */
export interface ParsedCommand {
  spec: CommandSpec;
  arg: string;
}

/**
 * Parse `query` for a *complete* command invocation. Returns the
 * parsed shape only if (a) the first token matches a known keyword
 * AND (b) the argument requirement is satisfied.
 *
 * Returns `null` for partial input ("tre"), unknown keywords, and
 * commands missing their required argument ("tren " with empty arg).
 */
export function parseCommand(query: string): ParsedCommand | null {
  const trimmed = query.trimStart();
  if (trimmed.length === 0) return null;

  // Find the first whitespace to split keyword from args.
  const space = trimmed.search(/\s/);
  const keyword = space === -1 ? trimmed : trimmed.slice(0, space);
  const rawArg = space === -1 ? "" : trimmed.slice(space + 1);
  let arg = rawArg.trim();

  const spec = lookupKeyword(keyword);
  if (!spec) return null;

  // SearchBar keeps pasted line breaks visible in its single-line input.
  if (isTranslateKind(spec.kind) && /[↵\r\n]/.test(rawArg)) {
    arg = rawArg.split(LINE_BREAK).join("\n");
  }

  if (spec.requiresArg && arg.trim().length === 0) {
    // Keyword recognised but argument missing — caller can surface
    // an autocomplete suggestion instead of running the command.
    return null;
  }

  if (spec.rejectsArg && arg.length > 0) {
    // Strict zero-arg command followed by trailing words (e.g. "ip 192.168",
    // "db migration", "clean build") — treat as a normal clipboard search.
    return null;
  }

  return { spec, arg };
}

/**
 * Fuzzy-match score of `needle` against a command `keyword`. Returns
 * `null` when there's no match, else a score where **lower is better**.
 *
 * Tiers (so prefix matches always rank above loose fuzzy ones):
 *   - exact keyword            → -10000
 *   - prefix (`wak` → wakelock`) → -5000 + len  (shorter keyword wins)
 *   - subsequence (`wlk` → wakelock) → positive: fewer gaps + shorter wins
 *
 * The subsequence tier is **first-character-anchored** and only enabled
 * for needles of 3+ chars, so 1–2 char queries stay conservative
 * (prefix-only) and a stray short query doesn't flood the list.
 */
export function fuzzyScore(keyword: string, needle: string): number | null {
  if (needle.length === 0) return 0;
  if (keyword === needle) return -10000;
  if (keyword.startsWith(needle)) return -5000 + keyword.length;
  if (needle.length < 3 || keyword[0] !== needle[0]) return null;

  // First char anchored; walk the rest as an ordered subsequence.
  let k = 1;
  let prev = 0;
  let gaps = 0;
  for (let n = 1; n < needle.length; n++) {
    const ch = needle[n];
    let found = -1;
    while (k < keyword.length) {
      if (keyword[k] === ch) {
        found = k;
        k++;
        break;
      }
      k++;
    }
    if (found === -1) return null;
    gaps += found - prev - 1;
    prev = found;
  }
  return gaps * 3 + keyword.length;
}

/**
 * Return commands matching the *first token* of `query` (case-insensitive),
 * ranked best-first. Used to render autocomplete suggestions under the
 * search bar. Matching is **fuzzy** (see {@link fuzzyScore}): a prefix like
 * `wak`, OR a 3+ char first-char-anchored subsequence like `wlk` / `frz` /
 * `pwg`, surfaces the command so it can be invoked without typing it in full.
 *
 * - Empty input → no suggestions (would clutter the History list).
 * - Exact match of a no-arg command → no suggestion (it runs directly via
 *   the ParsedCommand path; an echo row would be clutter).
 */
const VISIBLE_COMMANDS = COMMANDS.filter((c) => !c.hidden).map((c) => ({
  spec: c,
  kw: c.keyword.toLowerCase(),
  descEn: c.description.toLowerCase(),
  descDe: (c.description_de ?? "").toLowerCase(),
}));

export function commandSuggestions(query: string): CommandSpec[] {
  const trimmed = query.trimStart();
  if (trimmed.length === 0) return [];

  const space = trimmed.search(/\s/);
  // Once the user has typed a space (= moved past the keyword), they're
  // either filling in an arg or composing a non-command query — no
  // command suggestions either way.
  if (space !== -1) return [];

  const needle = trimmed.toLowerCase();
  if (needle.length === 0) return [];

  const scored: { c: CommandSpec; score: number }[] = [];
  for (const item of VISIBLE_COMMANDS) {
    const score = fuzzyScore(item.kw, needle);
    if (score !== null) scored.push({ c: item.spec, score });
  }

  // Semantic / German description fallback for 3+ char queries when NO keyword
  // matched (e.g. "passwort", "helligkeit", "übersetzen", "wecker") and the
  // needle isn't already an exact hidden alias / no-arg command.
  if (scored.length === 0 && needle.length >= 3 && !lookupKeyword(needle)) {
    for (const item of VISIBLE_COMMANDS) {
      if (item.descEn.includes(needle) || item.descDe.includes(needle)) {
        scored.push({ c: item.spec, score: 5000 + item.kw.length });
      }
    }
  }

  scored.sort((a, b) => a.score - b.score || a.c.keyword.localeCompare(b.c.keyword));
  return (
    scored
      .map((s) => s.c)
      // Suppress a no-arg EXACT match — it runs with Enter via parseCommand,
      // so an autocomplete row echoing what was just typed is pure clutter.
      .filter((c) => !(c.keyword === needle && !c.requiresArg))
  );
}

/**
 * Source/target Google-Translate language codes per translate command kind.
 * `sl`/`tl` are Google's `sl=`/`tl=` query params (Spanish is `es`, even
 * though the command keyword spells it `sp`). Also drives the row label /
 * hint, so a new language pair is a single entry here + a `COMMANDS` row.
 */
export const TRANSLATE_LANGS: Partial<
  Record<CommandKind, { sl: string; tl: string; target: string }>
> = {
  "translate-en": { sl: "en", tl: "de", target: "German" },
  "translate-de": { sl: "de", tl: "en", target: "English" },
  "translate-auto": { sl: "auto", tl: "de", target: "German" },
  "translate-de-it": { sl: "de", tl: "it", target: "Italian" },
  "translate-it-de": { sl: "it", tl: "de", target: "German" },
  "translate-de-es": { sl: "de", tl: "es", target: "Spanish" },
  "translate-es-de": { sl: "es", tl: "de", target: "German" },
  "translate-de-pl": { sl: "de", tl: "pl", target: "Polish" },
  "translate-pl-de": { sl: "pl", tl: "de", target: "German" },
};

/** Whether a command kind is one of the Google-Translate commands. */
export function isTranslateKind(kind: CommandKind): boolean {
  return kind in TRANSLATE_LANGS;
}

/** Preserve a multiline paste in the single-line search field, including
 * when the clipboard contains the command itself. Markers are restored by
 * parseCommand before preview, IPC, copying or opening the browser. */
export function translatePaste(
  value: string,
  start: number,
  end: number,
  text: string,
): { value: string; caret: number } | null {
  if (!/[\r\n]/.test(text)) return null;
  const before = value.slice(0, start);
  const next = before + text + value.slice(end);
  const keyword = next.trimStart().split(/\s/, 1)[0];
  const spec = lookupKeyword(keyword);
  if (!spec || !isTranslateKind(spec.kind)) return null;
  const prefixEnd = next.match(/^\s*\S+\s/)?.[0].length ?? 0;
  const marked = text.replace(/\r\n?|\n/g, (_break, offset: number) =>
    before.length + offset < prefixEnd ? " " : LINE_BREAK,
  );
  return { value: before + marked + value.slice(end), caret: before.length + marked.length };
}

/** Build the Google Translate URL for a translate command. */
export function translateUrl(kind: CommandKind, text: string): string {
  const pair = TRANSLATE_LANGS[kind];
  if (!pair) {
    throw new Error(`translateUrl called with non-translation kind: ${kind}`);
  }
  const encoded = encodeURIComponent(text);
  return `https://translate.google.com/?sl=${pair.sl}&tl=${pair.tl}&text=${encoded}&op=translate`;
}

/**
 * Parse `rz <W>x<H>` arg into integers. Accepts "1200x800", "1200X800",
 * "1200 x 800", " 1200x800 ". Returns null on malformed input so the
 * caller can show a syntax-error suggestion instead of crashing.
 */

/** Canonical resize-dimension presets surfaced as autocomplete rows
 *  once the user has typed `rz` (or `rz <partial>`). Selecting one
 *  with **Enter** runs the resize immediately; **Tab** or **→**
 *  (with the cursor at the end of the input) fills it into the
 *  search bar so the user can tweak before running. */
export const RESIZE_PRESETS: ReadonlyArray<{ dims: string; label: string }> = [
  { dims: "1920x1080", label: "Full HD · 1920×1080" },
  { dims: "1280x720", label: "HD · 1280×720" },
  { dims: "1024x768", label: "XGA · 1024×768" },
  { dims: "800x600", label: "SVGA · 800×600" },
  { dims: "500x500", label: "Square · 500×500" },
  { dims: "200x200", label: "Thumb · 200×200" },
  { dims: "100x100", label: "Icon · 100×100" },
];

/** One context-aware suggestion (e.g. a resize preset). Same shape
 *  the regular `command-suggestion` rows use — `completion` is the
 *  full runnable command, `label` + `description` drive the row. */
export interface PresetSuggestion {
  completion: string;
  label: string;
  description: string;
}

/** When the user has typed `rz`, `rz `, or `rz <partial-dims>`,
 *  return the matching presets. Empty when the user has already
 *  typed a complete `<W>x<H>` (the runnable command row already
 *  shows what would happen, so presets would be noise). Filtering
 *  is by `dims.startsWith(partial)` — typing `rz 1` narrows to
 *  the four presets starting with `1`. */
export function resizePresetSuggestions(query: string): PresetSuggestion[] {
  const trimmed = query.trimStart();
  // `rz` alone, `rz `, or `rz <stuff>`. The `\b` rejects `rzz` etc.
  const m = trimmed.match(/^rz\b\s*(.*)$/i);
  if (!m) return [];
  const partial = m[1].trim().toLowerCase();
  // Complete WxH already — let the runnable command row carry it.
  if (/^\d+\s*[x×]\s*\d+$/i.test(partial)) return [];
  return RESIZE_PRESETS.filter(
    (p) => !partial || p.dims.toLowerCase().startsWith(partial),
  ).map((p) => ({
    completion: `rz ${p.dims}`,
    label: `rz ${p.dims}`,
    description: p.label,
  }));
}

/**
 * Hidden easter egg: `getshaky` turns the popup into a game of Pong.
 *
 * Deliberately NOT a member of `COMMANDS` — it must never surface in
 * the autocomplete suggestions. It only triggers on an exact, fully
 * typed match. Whitespace-tolerant + case-insensitive so "GetShaky "
 * still works, but you have to know the word.
 */
export function isGetShakyTrigger(query: string): boolean {
  return query.trim().toLowerCase() === "getshaky";
}

/**
 * Hidden easter egg: typing `opener` (optionally followed by anything,
 * separated by a word boundary) surfaces a random German pickup-line
 * "opener" from the embedded top-100 list.
 *
 * Word-boundary anchoring on purpose: matches `opener`, `Opener`,
 * `opener foo`, `opener xxxxxx` (so additional keystrokes re-roll via
 * the seed-hash picker), but NOT `openers` (plural) or `bopener`.
 *
 * Like `isGetShakyTrigger` / `rockTheBoxMode`, deliberately NOT a member
 * of `COMMANDS` — never surfaces in autocomplete.
 */
export function isOpenerTrigger(query: string): boolean {
  return /^opener\b/i.test(query.trim());
}

/** Which Snake variant a `rockthebox`-family trigger word selects. */
export type SnakeMode = "classic" | "wrap";

/**
 * Hidden easter egg: the `rockthebox` family turns the popup into a
 * game of Snake. The trigger word picks the variant:
 *   `rockthebox` → "classic" — hitting a wall ends the game.
 *   `rockthabox` → "wrap"    — the snake reappears on the opposite side.
 * Returns the mode, or `null` if `query` isn't a trigger word.
 *
 * Like `isGetShakyTrigger`, deliberately NOT a member of `COMMANDS` —
 * it must never surface in autocomplete. Exact, whitespace-tolerant,
 * case-insensitive match.
 */
export function rockTheBoxMode(query: string): SnakeMode | null {
  const q = query.trim().toLowerCase();
  if (q === "rockthebox") return "classic";
  if (q === "rockthabox") return "wrap";
  return null;
}

/**
 * `learningtofly` → the hidden Flappy-Bird game. Like the other game
 * triggers, NOT in `COMMANDS` / autocomplete — exact match only
 * (whitespace-tolerant, case-insensitive).
 */
export function isFlappyTrigger(query: string): boolean {
  return query.trim().toLowerCase() === "learningtofly";
}

/**
 * `spacer` → the hidden Space-Invaders game. Like the other game triggers,
 * NOT in `COMMANDS` / autocomplete — exact match only (whitespace-tolerant,
 * case-insensitive).
 */
export function isSpaceInvadersTrigger(query: string): boolean {
  return query.trim().toLowerCase() === "spacer";
}

/**
 * `bpm` → surface a "Detect BPM" row at the top of the list. Unlike
 * the game-mode triggers above, BPM mode is **Enter-activated**, not
 * instant-on-type: short word with too many possible false positives
 * (`bpms`, `bpmusic`, …) for an instant takeover. The trigger only
 * fires on the exact word, whitespace-tolerant + case-insensitive.
 *
 * Listed here next to its siblings; the App.tsx command-builder reads
 * this to decide whether to emit the bpm ListEntry row.
 */
/**
 * `x!` — the hidden full-screen spectacle (v0.133.0). Exact token, so it can
 * never be reached by autocomplete: you have to know it. Whitespace-tolerant
 * and case-insensitive like the other hidden triggers.
 */
export function isXTrigger(query: string): boolean {
  return parseXTrigger(query) !== null;
}

/**
 * `x!` → the app's own arsenal, `x!!` → today's headlines. Exact tokens, so
 * neither can be reached by autocomplete. Whitespace-tolerant.
 */
export function parseXTrigger(query: string): "features" | "news" | null {
  const m = /^\s*x(!{1,2})\s*$/i.exec(query);
  if (!m) return null;
  return m[1].length === 2 ? "news" : "features";
}

export function isBpmTrigger(query: string): boolean {
  return query.trim().toLowerCase() === "bpm";
}

/**
 * `equalizer` (alias `eq`) → surface an "Equalizer" row at the top of the
 * list. Enter-activated like `bpm` (same reasoning: short word, takeover is
 * heavy). Fires only on the exact whole word, whitespace-tolerant +
 * case-insensitive. Also a hidden trigger — not in the `COMMANDS` catalogue.
 */
export function isEqualizerTrigger(query: string): boolean {
  const q = query.trim().toLowerCase();
  // Any prefix of "equalizer" of at least two chars matches — so the row shows
  // the moment you type "eq" and stays visible through "equa…izer" instead of
  // flickering away between the exact "eq" and "equalizer" (the reported bug).
  return q.length >= 2 && "equalizer".startsWith(q);
}

/**
 * `2fa` → surface a "2FA / TOTP management" row that on Enter opens
 * the full overlay (add / import / export / delete entries). Exact
 * match, whitespace + case tolerant.
 */
export function is2faTrigger(query: string): boolean {
  const q = query.trim().toLowerCase();
  // Bare `otp` opens the same overlay as `2fa` (add / import / export / delete);
  // `otp <issuer>` / `2fa <issuer>` stay an autocomplete (parseOtpQuery
  // requires an argument).
  return q === "2fa" || q === "otp";
}

/**
 * `2fa add` / `otp add` → open the TOTP overlay straight on the Add form
 * (v0.104.0). An optional trailing argument pre-fills the Issuer field
 * (`2fa add GitHub` → `{ issuer: "GitHub" }`). Requires the literal word
 * `add` as its own token — `2fa addepar` stays an issuer search (the word
 * boundary is the space, so a company whose name merely starts with "add"
 * never gets hijacked into the form). Callers must check this BEFORE
 * `parseOtpQuery`, which would otherwise read `add` as an issuer query.
 */
export function parse2faAdd(query: string): { issuer: string } | null {
  const m = query.trim().match(/^(?:otp|2fa)\s+add(?:\s+(.+))?$/i);
  if (!m) return null;
  return { issuer: (m[1] ?? "").trim() };
}

/**
 * `otp <query>` / `2fa <query>` → autocomplete trigger for TOTP entries.
 * Returns the trimmed query portion (so `otp ama` / `2fa ama` → `"ama"`)
 * when the input is either keyword followed by a non-empty query;
 * otherwise null. Enter on a match copies the current code.
 *
 * Bare `otp` / `2fa` return null (they open the overlay via
 * `is2faTrigger` instead) so the two don't fight over the same input.
 */
export function parseOtpQuery(query: string): string | null {
  const m = query.match(/^(?:otp|2fa)\s+(.+)$/i);
  if (!m) return null;
  return m[1].trim() || null;
}

/**
 * Parse the kill command's argument into `{ force, pattern }`.
 * - `kill <pattern>`     → force=false, pattern=<pattern>
 * - `kill -9 <pattern>`  → force=true,  pattern=<pattern>
 * - `kill -9`            → force=true,  pattern=""   (show all, picker)
 * - `kill`               → force=false, pattern=""   (show all, picker)
 *
 * Pattern matching is case-insensitive substring on the process name.
 */
export function parseKillArg(arg: string): { force: boolean; pattern: string } {
  const trimmed = arg.trim();
  if (trimmed === "-9" || trimmed.startsWith("-9 ")) {
    return { force: true, pattern: trimmed.slice(2).trim() };
  }
  return { force: false, pattern: trimmed };
}

/** Parsed `timer` invocation: how many seconds + a display label
 *  ("12 min", "30 sec", "2 h") for the notification. */
export interface TimerSpec {
  seconds: number;
  label: string;
}

/**
 * Parse a `timer` command. Accepts (case-insensitive, whitespace-
 * forgiving):
 *
 *   `timer 12`        → 12 minutes (default unit when none given)
 *   `timer 12 m`
 *   `timer 12min`     → 12 minutes (`min` / `mins` / `m`)
 *   `timer 12 mins`
 *   `timer 30s`       → 30 seconds (`s` / `sec` / `secs` / `sek`)
 *   `timer 30 sek`
 *   `timer 2h`        → 2 hours (`h` / `hr` / `hrs` / `hour` / `hours`)
 *
 * Returns `null` for any unparseable / empty / zero / negative input.
 * The "default unit = minutes" choice reflects the dominant use case
 * (pomodoro / cooking / break).
 */
export function parseTimerArg(arg: string): TimerSpec | null {
  const trimmed = arg.trim();
  if (trimmed.length === 0) return null;
  // Number, optional whitespace, optional unit token.
  const m = trimmed.match(/^(\d+(?:[.,]\d+)?)\s*([a-zäöüß]*)$/i);
  if (!m) return null;
  const n = parseFloat(m[1].replace(",", "."));
  if (!Number.isFinite(n) || n <= 0) return null;
  const unit = m[2].toLowerCase();

  // Sub-second precision wouldn't be useful (notification latency
  // alone is ~100 ms). Round to nearest whole second after applying
  // the unit multiplier.
  const SECONDS = new Set([
    "s",
    "sec",
    "secs",
    "sek",
    "second",
    "seconds",
    "sekunde",
    "sekunden",
  ]);
  const MINUTES = new Set(["", "m", "min", "mins", "minute", "minutes", "minuten"]);
  const HOURS = new Set(["h", "hr", "hrs", "hour", "hours", "std", "stunde", "stunden"]);

  let seconds: number;
  let labelUnit: string;
  if (SECONDS.has(unit)) {
    seconds = Math.round(n);
    labelUnit = n === 1 ? "second" : "seconds";
  } else if (HOURS.has(unit)) {
    seconds = Math.round(n * 3600);
    labelUnit = n === 1 ? "hour" : "hours";
  } else if (MINUTES.has(unit)) {
    seconds = Math.round(n * 60);
    labelUnit = n === 1 ? "minute" : "minutes";
  } else {
    return null;
  }
  if (seconds < 1) return null;

  // Strip trailing `.0` so `12.0 min` displays as `12 minutes`.
  const numText = Number.isInteger(n) ? String(n) : String(n);
  const label = `${numText} ${labelUnit}`;
  return { seconds, label };
}

/**
 * Parse an `alarm <HH:MM>` argument into seconds-until-fire + a clock
 * label. 24-hour clock; fires at the NEXT occurrence (today if still in
 * the future, otherwise tomorrow). Accepts `H:MM` / `HH:MM`, and a bare
 * `H`/`HH` (→ `:00`). `now` is injectable for deterministic tests.
 */
export function parseAlarmArg(arg: string, now: Date = new Date()): TimerSpec | null {
  const m = arg.trim().match(/^(\d{1,2})(?::(\d{2}))?$/);
  if (!m) return null;
  const hh = parseInt(m[1], 10);
  const mm = m[2] != null ? parseInt(m[2], 10) : 0;
  if (hh > 23 || mm > 59) return null;

  const target = new Date(now);
  target.setHours(hh, mm, 0, 0);
  // Already passed today → the next occurrence is tomorrow.
  if (target.getTime() <= now.getTime()) {
    target.setDate(target.getDate() + 1);
  }
  const seconds = Math.round((target.getTime() - now.getTime()) / 1000);
  if (seconds < 1) return null;
  return { seconds, label: `${hh}:${String(mm).padStart(2, "0")}` };
}

/** Parse `pwgen <N>` length argument. Returns the integer length
 *  clamped to a sane range, or `null` for non-numeric / zero / too-big.
 *
 *  - Min: 4 chars (anything shorter is trivially brute-forceable).
 *  - Max: 128 chars (web password fields often cap there).
 */
export function parsePwgenArg(arg: string): number | null {
  const trimmed = arg.trim();
  if (!/^\d+$/.test(trimmed)) return null;
  const n = parseInt(trimmed, 10);
  if (!Number.isFinite(n) || n < 4 || n > 128) return null;
  return n;
}

/** A command's description in the app language. */
export function commandDescription(spec: CommandSpec): string {
  return locale() === "de" && spec.description_de ? spec.description_de : spec.description;
}
