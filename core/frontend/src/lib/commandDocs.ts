import { locale, t } from "./i18n";
// Inline-help registry — the CANONICAL source of truth for every search-bar
// power command (v0.84.273). One structured CommandDoc per command; `?` after
// a command renders this in the preview pane. The README command matrix and the
// Features tab are GENERATED from this file (scripts/gen-docs.mjs) — do not
// hand-edit those. Only `import type` here so the Node generator can load it.
//
// Coverage is enforced: commandDocs.test.ts asserts every non-hidden COMMANDS
// keyword has a doc (via `command`/`aliases`), each with a non-empty synopsis +
// description, ≥3 examples and ≥1 tip or caveat. A missing doc fails that test
// by name.

export interface Arg {
  name: string;
  required: boolean;
  description: string;
  default?: string;
}

export interface Flag {
  flag: string;
  value_type?: string;
  description: string;
  default?: string;
}

export interface Example {
  /** Tab-fillable into the search bar. */
  input: string;
  /** What it produces / does. */
  result: string;
  note?: string;
}

export interface CommandDoc {
  command: string;
  aliases: string[];
  category: string;
  version_added: string;
  /** One line — inline help + README.md matrix. */
  tagline: string;
  /** German matrix line for README.de.md (falls back to `tagline`). */
  tagline_de?: string;
  /** Grammar, monospace. */
  synopsis: string;
  description: string;
  arguments: Arg[];
  flags: Flag[];
  examples: Example[];
  tips: string[];
  caveats: string[];
  related: string[];
  /** Path to a docs/*.md with more detail, if any. */
  see_also?: string;
}

const CAT_WEB = "Translate & Search";
const CAT_IMG = "Images & Files";
const CAT_TEXT = "Text & Dev tools";
const CAT_SYS = "System";
const CAT_MEDIA = "Media & Screenshots";
const CAT_PROD = "Productivity";
const CAT_SEC = "Testing & Security";
const CAT_AV = "Audio & Smart home";
const CAT_INFO = "Info & Monitoring";
const CAT_FUN = "Fun";

export const COMMAND_DOCS: CommandDoc[] = [
  // ── Translate & Search ────────────────────────────────────────────────
  {
    command: "tr",
    aliases: ["tren", "trde", "trde2it", "trit2de", "trde2sp", "trsp2de", "trde2pl", "trpl2de"],
    category: CAT_WEB,
    version_added: "0.18.0",
    tagline: "Live translate in the preview — Enter copies, ⇧Enter opens Google Translate.",
    tagline_de: "Live-Übersetzung in der Preview — Enter kopiert, ⇧Enter öffnet Google Translate.",
    synopsis: "tr <text>   ·   tren|trde <text>   ·   trde2it|trit2de|trde2sp|trsp2de|trde2pl|trpl2de <text>",
    description:
      "Shows a live translation in the preview while you type (keyless Google gtx → MyMemory). Enter copies the result to the clipboard; Shift+Enter opens Google Translate in the browser with the text pre-filled. Click the source or target box to copy that side. Pasted line breaks appear as ↵ in the search field; translation, preview and copying preserve blank lines and indentation. The keyword picks the language pair: `tr` auto-detects → German; `tren` English→German, `trde` German→English; the `tr<a>2<b>` forms are fixed pairs between German and Italian/Spanish/Polish.",
    arguments: [{ name: "text", required: true, description: "The text to translate (rest of the line).", default: undefined }],
    flags: [],
    examples: [
      { input: "tr Feierabend", result: "Live DE→EN (or auto); Enter copies the English result." },
      { input: "tren cheerful", result: "English → German; ⇧Enter opens Google Translate." },
      { input: "trde2it Guten Morgen", result: "German → Italian (buongiorno)." },
    ],
    tips: [
      "`tr` auto-detects the source language, so it's the one to reach for when unsure.",
      "Click either language box in the preview to copy that text without leaving the popup.",
      "Paste multiline text after the keyword: ↵ marks line breaks in the search field; the preview and copied result keep real newlines, blank lines and indentation.",
    ],
    caveats: [
      "Live translate and ⇧Enter both send the text to an external provider (Google / MyMemory / Google Translate in the browser).",
    ],
    related: ["g"],
  },
  {
    command: "g",
    aliases: ["ddg", "gh", "yt", "npm", "crates", "so", "wiki"],
    category: CAT_WEB,
    version_added: "0.76.0",
    tagline: "Web-search bangs — open a site's search for the query.",
    tagline_de: "Web-Such-Bangs — die Suche einer Seite für die Anfrage öffnen.",
    synopsis: "g|ddg|gh|yt|npm|crates|so|wiki <query>",
    description:
      "A DuckDuckGo-style 'bang' opens a specific site's search results for your query in the browser: `g` Google, `ddg` DuckDuckGo, `gh` GitHub, `yt` YouTube, `npm` npm, `crates` crates.io, `so` Stack Overflow, `wiki` Wikipedia. Data-driven — adding a bang is one map entry.",
    arguments: [{ name: "query", required: true, description: "Search terms (rest of the line).", default: undefined }],
    flags: [],
    examples: [
      { input: "gh tauri clipboard", result: "Opens GitHub search for 'tauri clipboard'." },
      { input: "crates serde", result: "Opens crates.io search for 'serde'." },
      { input: "wiki Bauhaus", result: "Opens the Wikipedia search for 'Bauhaus'." },
    ],
    tips: ["The query is URL-encoded, so spaces and symbols are safe."],
    caveats: ["Opens your browser (the search request happens there)."],
    related: ["tr"],
  },

  // ── Images & Files ────────────────────────────────────────────────────
  {
    command: "rz",
    aliases: ["resize"],
    category: CAT_IMG,
    version_added: "0.84.72",
    tagline: "Resize the selected Finder image(s) (Lanczos3) → sibling files.",
    tagline_de: "Ausgewählte Finder-Bild(er) skalieren (Lanczos3) → Nachbardateien.",
    synopsis: "rz <N>   ·   rz <W>x<H>   ·   rz px|% <…>",
    description:
      "Resizes the image(s) currently selected in Finder (Lanczos3), writing `<name>-WxH.<ext>` next to each (PNG/JPEG/WebP/GIF/BMP). **One number is a percentage** (`rz 50` = half size), **two numbers are pixels** (`rz 1200x800`) — and a named mode always wins (`px`/`pixel`, `%`/`pc`/`percent`). In percent mode every image is scaled from **its own** size, so a mixed batch keeps its proportions. Reads the live selection — you don't have to be in finder-mode first. Falls back to the clipboard image (16 MP cap) when nothing usable is selected or Automation isn't granted. Typing `rz` shows the modes plus what each selected image will become.",
    arguments: [
      { name: "N | WxH", required: true, description: "One number = percent of the original; two numbers = absolute pixels. `200x200`, `200 x 200` and `200 200` are all accepted.", default: undefined },
    ],
    flags: [
      { flag: "px", description: "Force pixels — `px`, `pixel` or `pixels`. `rz px 50` is a 50×50 px square." },
      { flag: "%", description: "Force percent — `%`, `pc`, `pct`, `percent` or `prozent`. Also as a suffix: `rz 50%`." },
    ],
    examples: [
      { input: "rz 50", result: "Every selected image to half its own width and height." },
      { input: "rz 1200x800", result: "Each selected image → a 1200×800 sibling copy (pixels, unchanged)." },
      { input: "rz % 150x100", result: "Width to 150 %, height unchanged — axes scale separately." },
    ],
    tips: [
      "Type `rz` bare: the preview lists the modes and, for the current Finder selection, what each image turns into.",
      "`rz 50%` and `rz 50x25%` work too — a trailing percent sign flips both numbers to percent.",
    ],
    caveats: [
      "Needs the Finder Automation permission (macOS) for the selection; without it, falls back to the clipboard image — the preview says so rather than showing \"0 images\".",
      "Aspect ratio is not preserved in pixel mode — W and H are applied as given. Percent mode preserves it whenever both axes use the same value.",
      "The result is capped at 16 MP; a percentage that would exceed it is flagged per image in the preview.",
    ],
    related: ["optim"],
  },
  {
    command: "optim",
    aliases: ["optimize"],
    category: CAT_IMG,
    version_added: "0.84.71",
    tagline: "Compress the selected Finder image(s) → sibling files.",
    tagline_de: "Ausgewählte Finder-Bild(er) komprimieren → Nachbardateien.",
    synopsis: "optim",
    description:
      "Compresses the image(s) selected in Finder, writing `<name>-optim.<ext>` next to each — PNG losslessly via oxipng, JPEG re-encoded at q85 (kept only if smaller). Reads the live selection; falls back to the clipboard PNG → Downloads when nothing usable is selected or Automation isn't granted.",
    arguments: [],
    flags: [],
    examples: [
      { input: "optim", result: "Each selected PNG/JPEG → a smaller `-optim` sibling." },
      { input: "optim", result: "With no selection but a PNG on the clipboard → compressed PNG in ~/Downloads." },
      { input: "optim", result: "JPEGs are re-encoded at q85 and only kept if the result is actually smaller." },
    ],
    tips: ["PNG compression is lossless (oxipng) — safe for screenshots and logos."],
    caveats: ["Needs the Finder Automation permission for the selection path."],
    related: ["rz", "2png"],
  },
  {
    command: "2png",
    aliases: [],
    category: CAT_IMG,
    version_added: "0.278.0",
    tagline: "Convert WebP, SVG, JPEG, GIF or BMP to PNG beside the file.",
    tagline_de: "WebP, SVG, JPEG, GIF oder BMP neben der Datei in PNG umwandeln.",
    synopsis: "2png [path]",
    description:
      "Converts WebP, SVG, JPEG, GIF or BMP files to PNG next to each source (`<name>.png`, or `<name> 2.png` if that name is already taken). Without a path, converts the files currently selected in Finder/Explorer. SVGs are rasterised locally with system fonts — no external tools required.",
    arguments: [
      {
        name: "path",
        required: false,
        description: "Optional file path to convert; omit to use the live Finder/Explorer selection.",
      },
    ],
    flags: [],
    examples: [
      { input: "2png", result: "Converts every selected WebP/SVG/JPEG/GIF/BMP in Finder → `<name>.png` beside each." },
      { input: "2png ~/Downloads/logo.svg", result: "Rasterises `logo.svg` → `logo.png` in Downloads." },
      { input: "2png ~/Desktop/photo.webp", result: "Decodes `photo.webp` → `photo.png` on the Desktop." },
    ],
    tips: ["Also available in Finder's right-click Services menu as “IR: Convert to PNG”."],
    caveats: ["Needs the Finder Automation permission when called without a path."],
    related: ["optim", "rz", "2pdf"],
  },
  {
    command: "touch",
    aliases: [],
    category: CAT_IMG,
    version_added: "0.53.0",
    tagline: "Create a file in the front Finder/Explorer folder (optional content).",
    tagline_de: "Datei im vordersten Finder/Explorer-Ordner anlegen (opt. Inhalt).",
    synopsis: 'touch <name> [> text]  ·  touch "text" >[>] <file>',
    description:
      "Creates an empty file named `<name>` in the folder of the frontmost Finder window (macOS) / Explorer window (Windows), then reveals it. Two ways to give it content: the Unix way, `touch \"text\" > file` (same as `echo`), which writes the quoted text exactly — spaces, indentation, tabs and pasted line breaks; or the short way, `touch name > text`. `>` never overwrites an existing file; `>>` appends. Nested relative paths create intermediate directories; absolute paths and `..` traversal are rejected so it can't escape the folder.",
    arguments: [
      { name: "name", required: true, description: "File name; may be a nested relative path (`a/b/c.txt`).", default: undefined },
      { name: "> text", required: false, description: "Everything after the first `>` becomes the file's content. A pasted multi-line text keeps its line breaks (shown as ↵ in the search bar).", default: "(empty file)" },
    ],
    flags: [],
    examples: [
      { input: "touch notes.md", result: "Empty notes.md in the front Finder folder, selected." },
      { input: 'touch "# Notizen" > notiz.md', result: "notiz.md containing '# Notizen' and a newline, like echo." },
      { input: "touch hello.txt > das ist ein test", result: "hello.txt containing 'das ist ein test'." },
      { input: "touch src/app/index.ts", result: "Creates src/app/ then index.ts (intermediate dirs made)." },
      { input: "touch namen.txt > (paste a list)", result: "namen.txt with one list entry per line — the line breaks survive the single-line search bar as ↵." },
    ],
    tips: [
      "Works in the folder shown in the footer: a selected folder, the folder of a selected file, else the front Finder window (Desktop when none is open).",
      "Paste multi-line text after `>` (or the whole `touch x.txt > …` command): line breaks show as ↵ and are written as real newlines; indentation is kept.",
      "For an exact copy of formatted text use the quoted form `touch \"…\" > file` (or `echo`): nothing inside the quotes is trimmed.",
    ],
    caveats: ["macOS needs the Finder Automation grant. Windows paths are runtime-unverified."],
    related: ["echo", "mkdir", "terminal"],
  },
  {
    command: "echo",
    aliases: [],
    category: CAT_IMG,
    version_added: "0.201.0",
    tagline: "Write text into a file, Unix-style, keeping its formatting exactly.",
    tagline_de: "Text in eine Datei schreiben, wie in der Shell — Formatierung bleibt exakt.",
    synopsis: 'echo "text" > <file>  ·  echo "text" >> <file>',
    description:
      "Writes the text into `<file>` in the folder of the frontmost Finder window (macOS) / Explorer window (Windows) and reveals it. Everything between the quotes is kept exactly: spaces, indentation, tabs, and — when you paste a multi-line text — its line breaks (shown as ↵ in the single-line search bar). Quotes and `>` inside the text need no escaping: the text ends at the last quote that is followed by `> file`, so Markdown quotes and HTML work as they are. Like the shell's echo, the file ends with a newline. `>` creates a new file and never overwrites an existing one; `>>` appends.",
    arguments: [
      { name: '"text"', required: true, description: "Double or single quotes; `\\\"` inside double quotes is a quote. Without quotes the text runs up to the last `>`.", default: undefined },
      { name: "> file / >> file", required: true, description: "`>` new file, `>>` append. Nested paths like `docs/a.md` create the folders; a name with spaces goes in quotes.", default: undefined },
    ],
    flags: [],
    examples: [
      { input: 'echo "hallo welt" > hallo.txt', result: "hallo.txt containing 'hallo welt' and a newline." },
      { input: 'echo "(paste Markdown)" > notiz.md', result: "notiz.md with the pasted text, headings, quotes, indentation and line breaks unchanged." },
      { input: 'echo "noch ein Eintrag" >> log.txt', result: "Adds the line to the end of log.txt (creates it if missing)." },
      { input: 'echo "x" > "meine notiz.md"', result: "A file name with spaces." },
    ],
    tips: [
      "Type `echo \"`, paste the text, then type `\" > datei.md` — or paste the whole command at once.",
      "If the file already exists, nothing is overwritten and a message suggests `>>`.",
      "The target folder is the one shown in the footer — select a file in Finder and the new file lands next to it.",
    ],
    caveats: [
      "Only `\\\"` is unescaped; `\\n` stays a backslash and an n (as in the shell without -e) — paste real line breaks instead.",
      "macOS needs the Finder Automation grant. Windows paths are runtime-unverified.",
    ],
    related: ["touch", "mkdir"],
  },
  {
    command: "mkdir",
    aliases: [],
    category: CAT_IMG,
    version_added: "0.53.0",
    tagline: "Create a folder in the front Finder/Explorer folder.",
    tagline_de: "Ordner im vordersten Finder/Explorer-Ordner anlegen.",
    synopsis: "mkdir <name>",
    description:
      "Creates a folder named `<name>` in the frontmost Finder/Explorer folder and reveals it. Nested relative paths (`a/b/c`) create the intermediate directories; absolute paths and `..` are rejected.",
    arguments: [{ name: "name", required: true, description: "Folder name; may be a nested relative path.", default: undefined }],
    flags: [],
    examples: [
      { input: "mkdir assets", result: "New 'assets' folder in the front Finder folder." },
      { input: "mkdir src/components", result: "Creates src/ then components/." },
      { input: "mkdir 2026-07-invoices", result: "A dated folder for filing." },
    ],
    tips: ["Falls back to the Desktop when no file-manager window is open."],
    caveats: ["macOS needs the Finder Automation grant."],
    related: ["touch", "terminal"],
  },
  {
    command: "terminal",
    aliases: [],
    category: CAT_IMG,
    version_added: "0.53.0",
    tagline: "Open a terminal at the front Finder/Explorer folder.",
    tagline_de: "Terminal im vordersten Finder/Explorer-Ordner öffnen.",
    synopsis: "terminal",
    description:
      "Opens a terminal already `cd`'d into the frontmost Finder/Explorer folder. macOS prefers iTerm2, falling back to Terminal.app; Windows prefers Windows Terminal, then PowerShell, then cmd.exe.",
    arguments: [],
    flags: [],
    examples: [
      { input: "terminal", result: "iTerm2 (or Terminal.app) opens in the current Finder folder." },
      { input: "terminal", result: "With no Finder window open → opens at the Desktop." },
      { input: "terminal", result: "Windows: Windows Terminal at the current Explorer folder." },
    ],
    tips: ["Pairs well with `touch`/`mkdir` to scaffold then jump into a shell."],
    caveats: ["macOS needs the Finder Automation grant. Windows paths are runtime-unverified."],
    related: ["touch", "mkdir", "sec"],
  },

  // ── Text & Dev tools ──────────────────────────────────────────────────
  {
    command: "rmvvls",
    aliases: [],
    category: CAT_TEXT,
    version_added: "0.18.0",
    tagline: "Strip vowels from the text → clipboard.",
    tagline_de: "Vokale aus dem Text entfernen → Clipboard.",
    synopsis: "rmvvls <text>",
    description: "Removes all vowels (aeiou + AEIOU + ä/ö/ü) from the text and puts the result on the clipboard — a compact-writing / obfuscation gag. A toast confirms the copy and shows the result.",
    arguments: [{ name: "text", required: true, description: "The text to strip.", default: undefined }],
    flags: [],
    examples: [
      { input: "rmvvls Donaudampfschiff", result: "Dndmpfschff → clipboard." },
      { input: "rmvvls hello world", result: "hll wrld." },
      { input: "rmvvls Über Öl", result: "br l (umlauts count as vowels)." },
    ],
    tips: ["Handy for terse variable names or a quick cipher."],
    caveats: [],
    related: ["slug", "hash"],
  },
  {
    command: "uuid",
    aliases: [],
    category: CAT_TEXT,
    version_added: "0.76.0",
    tagline: "Generate random v4 UUID(s) → clipboard.",
    tagline_de: "Zufällige v4-UUID(s) erzeugen → Clipboard.",
    synopsis: "uuid [n]",
    description: "Generates one (or `n`) random version-4 UUIDs (via the Web Crypto CSPRNG) onto the clipboard, newline-separated for n>1.",
    arguments: [{ name: "n", required: false, description: "How many UUIDs.", default: "1" }],
    flags: [],
    examples: [
      { input: "uuid", result: "One UUID, e.g. 3f2504e0-4f89-41d3-9a0c-0305e82c3301." },
      { input: "uuid 5", result: "Five UUIDs, one per line." },
      { input: "uuid 100", result: "A bulk batch for seeding a table." },
    ],
    tips: ["For structured fake records use `faker uuid` / `faker user`."],
    caveats: [],
    related: ["faker", "hash", "slug"],
  },
  {
    command: "slug",
    aliases: [],
    category: CAT_TEXT,
    version_added: "0.76.0",
    tagline: "Slugify text (URL-safe, lowercase, hyphenated) → clipboard.",
    tagline_de: "Text sluggen (URL-sicher, klein, Bindestriche) → Clipboard.",
    synopsis: "slug <text>",
    description: "Turns the text into a URL-safe slug: lowercased, spaces → hyphens, non-alphanumerics stripped.",
    arguments: [{ name: "text", required: true, description: "The text to slugify.", default: undefined }],
    flags: [],
    examples: [
      { input: "slug Hello, World!", result: "hello-world" },
      { input: "slug My New Blog Post", result: "my-new-blog-post" },
      { input: "slug Über uns", result: "uber-uns" },
    ],
    tips: ["Turn a title into a filename- or URL-safe stem in one keystroke."],
    caveats: [],
    related: ["uuid", "hash"],
  },
  {
    command: "hash",
    aliases: [],
    category: CAT_TEXT,
    version_added: "0.76.0",
    tagline: "SHA-256 the text → clipboard (hex).",
    tagline_de: "Text als SHA-256 hashen → Clipboard (Hex).",
    synopsis: "hash <text>",
    description: "Computes the SHA-256 of the text (via Web Crypto) and puts the hex digest on the clipboard.",
    arguments: [{ name: "text", required: true, description: "The text to hash.", default: undefined }],
    flags: [],
    examples: [
      { input: "hash password123", result: "The 64-char hex SHA-256 digest." },
      { input: "hash ", result: "Hash of an empty string (e3b0c44…)." },
      { input: "hash contract-v2.pdf", result: "Hash of the literal text (not the file)." },
    ],
    tips: ["This hashes the typed text, not a file."],
    caveats: ["SHA-256 is a checksum, not password storage — don't treat it as such."],
    related: ["uuid", "slug"],
  },
  {
    command: "json",
    aliases: [],
    category: CAT_TEXT,
    version_added: "0.76.0",
    tagline: "Pretty-print the clipboard JSON → clipboard.",
    tagline_de: "Clipboard-JSON formatieren → Clipboard.",
    synopsis: "json",
    description: "Reads the clipboard, parses it as JSON, and writes back a 2-space pretty-printed version. Invalid JSON is left untouched with an error.",
    arguments: [],
    flags: [],
    examples: [
      { input: "json", result: 'Clipboard {"a":1,"b":[2,3]} → indented, readable JSON.' },
      { input: "json", result: "A minified API response becomes browsable." },
      { input: "json", result: "Invalid JSON on the clipboard → an error, clipboard unchanged." },
    ],
    tips: ["Copy a blob, run `json`, paste the formatted result."],
    caveats: ["Operates on the clipboard, not on typed input."],
    related: ["jwt"],
  },
  {
    command: "jwt",
    aliases: [],
    category: CAT_TEXT,
    version_added: "0.76.0",
    tagline: "Decode the clipboard JWT (header + payload) → clipboard.",
    tagline_de: "Clipboard-JWT dekodieren (Header + Payload) → Clipboard.",
    synopsis: "jwt",
    description: "Base64url-decodes the header and payload of a JWT on the clipboard and writes them back as readable JSON. Does NOT verify the signature.",
    arguments: [],
    flags: [],
    examples: [
      { input: "jwt", result: "Clipboard eyJhbGc… → decoded {header, payload} JSON." },
      { input: "jwt", result: "Inspect token claims (exp, sub, scopes) at a glance." },
      { input: "jwt", result: "A malformed token → error, clipboard unchanged." },
    ],
    tips: ["Great for eyeballing token expiry/claims during debugging."],
    caveats: ["Signature is NOT checked — decode only, never trust the contents as verified."],
    related: ["json"],
  },
  {
    command: "qr",
    aliases: [],
    category: CAT_TEXT,
    version_added: "0.76.0",
    tagline: "Generate a QR code — live preview, PNG and printable STL export.",
    tagline_de: "QR-Code erzeugen — Live-Vorschau, PNG- und druckbarer STL-Export.",
    synopsis: "qr <text>",
    description:
      "Renders text or URLs as a black-on-white QR code live in the preview. Enter copies PNG to the clipboard and history. Save PNG / Save STL writes directly to Downloads. Offline, with UTF-8 support. STL uses millimetres: 1 mm modules, two-module quiet zone, 0.8 mm base with rounded corners and 0.6 mm raised code. Pasting a bare link into the search bar offers the same QR row.",
    arguments: [{ name: "text", required: true, description: "The text/URL to encode.", default: undefined }],
    flags: [],
    examples: [
      { input: "qr https://celox.io", result: "A scannable QR of the URL; Enter copies the PNG." },
      { input: "qr WIFI:T:WPA;S:MyNet;P:secret;;", result: "A Wi-Fi join QR." },
      { input: "qr +49 170 1234567", result: "Encode a phone number." },
    ],
    tips: ["For STL, print a light base and switch to dark filament at 0.8 mm. STL stores no colours; test scanning the finished print."],
    caveats: ["Very long inputs make dense codes that scan poorly. Maximum 2331 UTF-8 bytes."],
    related: ["uuid"],
  },
  {
    command: "figlet",
    aliases: ["banner", "ascii"],
    category: CAT_TEXT,
    version_added: "0.85.0",
    tagline: "ASCII-art banners — live preview, browse hundreds of fonts, Enter copies.",
    tagline_de: "ASCII-Art-Banner — Live-Vorschau, Hunderte Fonts durchblättern, Enter kopiert.",
    synopsis: "figlet <text> [@font] [--width=n] [--center|--right]   ·   banner · ascii",
    description:
      "Turns text into a FIGlet ASCII-art banner. As you type, the selected font's banner renders live in the preview (monospace); the left list is a gallery where every row previews YOUR text in that font — arrow through it, or fuzzy-filter with `@name`. Enter copies the selected font's full banner to the clipboard (exactly the rendered text, newlines and all); Shift+Enter copies it as a tightly-cropped PNG image instead (theme-coloured, lands in history like any image clip). Hundreds of fonts are bundled and inflated lazily. Option chips (align / width / trim / comment-wrap / box border) apply without re-typing. Unrenderable characters are reported, never silently dropped.",
    arguments: [
      { name: "text", required: false, description: "The banner text. Bare `figlet` opens the gallery with a placeholder.", default: "(gallery)" },
    ],
    flags: [
      { flag: "@<font>", value_type: "name", description: "Jump to / fuzzy-filter a font (e.g. `@slant`, `@sla`).", default: "Settings default font" },
      { flag: "--width", value_type: "n", description: "Wrap width in columns (0 = no wrap).", default: "Settings default (80)" },
      { flag: "--center / --right / --left", value_type: undefined, description: "Alignment.", default: "left" },
      { flag: "--box", value_type: undefined, description: "Draw a box-drawing border around the banner.", default: "off" },
      { flag: "--comment", value_type: "slashes|hash|block|html", description: "Wrap the banner as a source comment.", default: "none" },
    ],
    examples: [
      { input: "figlet Hello", result: "A live banner in the default font + the font gallery." },
      { input: "figlet Deploy @slant", result: "Jumps straight to the 'slant' font." },
      { input: "figlet TODO @doom --box --comment=slashes", result: "A boxed, //-commented banner header for source." },
    ],
    tips: [
      "Tab fills the selected font as `@font` into the search bar so you can keep tweaking; Enter copies.",
      "Shift+Enter copies the banner as a PNG image, cropped tight to the glyphs and coloured like the preview — for chats/mails that mangle monospace text.",
      "Cmd/Ctrl+Shift+Enter renders the PNG with a TRANSPARENT background (glyphs in the theme text colour) and does both: saves it to ~/Downloads (`figlet-<text>-<ts>.png`, revealed) AND copies it to the clipboard. Any image already in history can also be saved via its Save button / Cmd+S in the preview.",
      "With hundreds of fonts, `@name` fuzzy-search is the fastest way to find one.",
    ],
    caveats: [
      "Most FIGlet fonts are ASCII-only — accented/emoji characters are skipped with a visible hint (German umlauts do work).",
      "Very wide banners scroll horizontally in the preview rather than wrapping (use --width to wrap on word boundaries).",
    ],
    related: ["qr"],
    see_also: "docs/figlet.md",
  },

  // ── System ────────────────────────────────────────────────────────────
  {
    command: "settings",
    aliases: ["config"],
    category: CAT_SYS,
    version_added: "0.87.1",
    tagline: "Open the Settings tab — optionally jump straight to a section.",
    tagline_de: "Öffnet den Settings-Tab — optional direkt zu einer Sektion springen.",
    synopsis: "settings [section]   ·   config [section]",
    description:
      "Opens Inspector Rust's Settings tab from the search bar. With an argument it deep-links to a section: the name is fuzzy-matched (exact > prefix > subsequence) against German AND English section names — `settings cue`, `settings sync`, `settings hotkeys`, `settings gesten` all work. The target section scrolls into view and flashes a highlight ring so you see exactly where you landed.",
    arguments: [
      { name: "section", required: false, description: "Section to jump to (fuzzy; DE/EN names) — e.g. cue · bruno · hotkeys · backup · gestures · timesheet.", default: "top of the Settings tab" },
    ],
    flags: [],
    examples: [
      { input: "settings", result: "Opens the Settings tab." },
      { input: "settings cue", result: "Jumps to Cloud-Sync (cue) — token, connection checkmarks, sync now." },
      { input: "settings hotkeys", result: "Jumps to Global shortcuts (rebindable action hotkeys)." },
    ],
    tips: [
      "German names work too: `settings gesten`, `settings zeiterfassung`, `settings aufräumen`.",
      "`config` is a drop-in alias if that's your muscle memory.",
    ],
    caveats: [],
    related: ["kill"],
  },
  {
    command: "kill",
    aliases: [],
    category: CAT_SYS,
    version_added: "0.19.0",
    tagline: "Live process picker — filter by name/PID, confirm, terminate.",
    tagline_de: "Live-Prozess-Picker — nach Name/PID filtern, bestätigen, beenden.",
    synopsis: "kill [-9] [pattern | pid]",
    description:
      "Lists running processes (sorted by memory, including Inspector Rust itself) as a live picker; the argument filters by name/exe substring (every whitespace token must match) or, when all-digits, by exact PID. Enter asks a native confirmation, then sends SIGTERM (or SIGKILL with `-9`; TerminateProcess on Windows).",
    arguments: [{ name: "pattern | pid", required: false, description: "Name/exe substring(s), or an exact numeric PID.", default: "(show all)" }],
    flags: [{ flag: "-9", value_type: undefined, description: "Force kill (SIGKILL) instead of SIGTERM.", default: "SIGTERM" }],
    examples: [
      { input: "kill", result: "The full process list, biggest memory first." },
      { input: "kill inspector", result: "Inspector Rust (and any other matching process)." },
      { input: "kill -9 1234", result: "Force-kill PID 1234 (after confirming)." },
    ],
    tips: ["Type a memory hog's name to find it fast; the list is sorted by RAM.", "`kill inspector rust` matches InspectorRust — every word is required, space optional in the process name."],
    caveats: ["Destructive — a native confirmation is required before the kill.", "Windows has no signals; `-9` and plain both map to a forced TerminateProcess.", "Unfiltered list is capped at 50 (highest memory); type a pattern to find quieter processes."],
    related: ["reboot", "shutdown", "lock"],
  },
  {
    command: "reboot",
    aliases: [],
    category: CAT_SYS,
    version_added: "0.19.0",
    tagline: "Reboot the machine (with confirmation).",
    tagline_de: "Rechner neu starten (mit Bestätigung).",
    synopsis: "reboot",
    description: "Restarts the computer after a native confirmation. macOS via loginwindow Apple Events; Windows `shutdown /r`; Linux `systemctl reboot`. No sudo.",
    arguments: [],
    flags: [],
    examples: [
      { input: "reboot", result: "Confirmation dialog → the machine reboots." },
      { input: "reboot", result: "Cancel the dialog → nothing happens." },
      { input: "reboot", result: "Same flow on Windows/Linux (logind)." },
    ],
    tips: [],
    caveats: ["Destructive to unsaved work — a confirmation is always shown."],
    related: ["shutdown", "lock"],
  },
  {
    command: "shutdown",
    aliases: [],
    category: CAT_SYS,
    version_added: "0.19.0",
    tagline: "Shut the machine down (with confirmation).",
    tagline_de: "Rechner herunterfahren (mit Bestätigung).",
    synopsis: "shutdown",
    description: "Powers off the computer after a native confirmation. macOS via loginwindow Apple Events; Windows `shutdown /s`; Linux `systemctl poweroff`. No sudo.",
    arguments: [],
    flags: [],
    examples: [
      { input: "shutdown", result: "Confirmation dialog → the machine powers off." },
      { input: "shutdown", result: "Cancel → nothing happens." },
      { input: "shutdown", result: "Same flow on Windows/Linux." },
    ],
    tips: [],
    caveats: ["Destructive to unsaved work — a confirmation is always shown."],
    related: ["reboot", "lock"],
  },
  {
    command: "lock",
    aliases: [],
    category: CAT_SYS,
    version_added: "0.19.0",
    tagline: "Lock the screen immediately.",
    tagline_de: "Bildschirm sofort sperren.",
    synopsis: "lock",
    description: "Locks the screen right away (no confirmation — it's cheap to undo). macOS `pmset displaysleepnow`; Windows LockWorkStation; Linux loginctl/xdg-screensaver.",
    arguments: [],
    flags: [],
    examples: [
      { input: "lock", result: "Screen locks instantly." },
      { input: "lock", result: "Quick way to step away securely." },
      { input: "lock", result: "Same on Windows/Linux." },
    ],
    tips: ["No confirmation — it's the one system command that's trivially reversible."],
    caveats: [],
    related: ["reboot", "shutdown", "freeze"],
  },
  {
    command: "mute",
    aliases: [],
    category: CAT_SYS,
    version_added: "0.19.0",
    tagline: "Toggle system output mute.",
    tagline_de: "System-Ausgabe stumm schalten (Toggle).",
    synopsis: "mute",
    description: "Toggles the system output mute state. macOS via CoreAudio (osascript fallback), boom-aware: while boom fronts the system the decision looks at the WHOLE path — default output or either bridge device muted counts as muted — and an unmute clears every device on it, then the state is read back so the HUD shows what the output actually reports. Windows the multimedia mute key; Linux wpctl/pactl (device-side toggle).",
    arguments: [],
    flags: [],
    examples: [
      { input: "mute", result: "Mutes if unmuted, unmutes if muted." },
      { input: "mute", result: "Silence a call notification fast." },
      { input: "mute", result: "Toggle back with the same command." },
    ],
    tips: [
      "Shift+↑/↓ in the popup nudges the volume by 5%; `sound` opens the full slider.",
      "If you ever hear nothing although the HUD says unmuted, the mute was sitting on the real output behind boom Audio — since v0.169.1 one more `mute` (or 3-finger tap) clears it everywhere; before, only System Settings could.",
      "Changing the volume while muted (up or down — gesture swipe, Shift+↑/↓, or the slider) unmutes, like the hardware volume keys (v0.169.2).",
    ],
    caveats: [],
    related: ["sound", "boom"],
  },
  {
    command: "freeze",
    aliases: [],
    category: CAT_SYS,
    version_added: "0.35.0",
    tagline: "Input lock — block keyboard + mouse until an unlock chord.",
    tagline_de: "Eingabesperre — Tastatur + Maus bis zum Entsperr-Chord blockieren.",
    synopsis: "freeze",
    description:
      "Blocks all keyboard/mouse/trackpad input until you enter the unlock chord (default: hold `i`, press `r`; configurable in Settings → Input Lock). Handy for wiping the keyboard/screen with a toddler or cat around. ⌥⌘Esc (Force Quit) always works as a safety hatch.",
    arguments: [],
    flags: [],
    examples: [
      { input: "freeze", result: "Input is blocked; the unlock chord releases it." },
      { input: "freeze", result: "Wipe the keyboard without triggering anything." },
      { input: "freeze", result: "⌥⌘Esc still works if you need out." },
    ],
    tips: ["Set your own unlock chord in Settings → Input Lock."],
    caveats: ["macOS requires the Accessibility permission (shared with the expander)."],
    related: ["lock"],
  },
  {
    command: "wakelock",
    aliases: ["caffeine"],
    category: CAT_SYS,
    version_added: "0.52.0",
    tagline: "Keep the Mac awake — full (screen on) or dark (screen may sleep).",
    tagline_de: "Mac wachhalten — voll (Bildschirm an) oder dark (Bildschirm darf schlafen).",
    synopsis: "wakelock on|off|dark [on|off]   ·   caffeine on|off|dark",
    description:
      "Prevents sleep, in two modes. **Full** (`wakelock on`): macOS spawns `caffeinate -disu` (real IOPM assertions) — system awake AND display forced on; Windows uses SetThreadExecutionState plus a periodic invisible F15 keypress (so the screensaver/lock don't engage); Linux a logind idle+sleep inhibitor. **Dark** (`wakelock dark`, v0.116.0): the system stays awake while the DISPLAY may sleep (`caffeinate -is` / system-only execution state / sleep-only inhibitor) — remote connections (SSH, Claude Code) stay reachable with the screen dark. The footer shows a red LED for full and a violet ☾ `srv` badge for dark; the ☾ is CLICKABLE and toggles dark mode directly.",
    arguments: [{ name: "on|off|dark", required: true, description: "`on`/`off` = full mode (also accepts 1/0/true/false). `dark` toggles the screen-may-sleep mode; `dark on` / `dark off` set it explicitly.", default: undefined }],
    flags: [],
    examples: [
      { input: "wakelock on", result: "Full keep-awake: screen stays on; red footer LED." },
      { input: "wakelock dark", result: "Dark wake toggles: screen may sleep, system stays awake — the footer shows \"Mac awake\"." },
      { input: "wakelock off", result: "Back to normal sleep behaviour (either mode)." },
      { input: "caffeine dark on", result: "Same dark mode via the alias." },
    ],
    tips: [
      "`caffeine` is a drop-in alias if that's the muscle memory you have.",
      "Dark wake is the server mode: walk away, let the screen sleep, stay reachable over SSH/Claude Code.",
      "A click on the footer's sleep control steps through normal → Mac awake → display on — no typing needed.",
    ],
    caveats: [
      "Dark wake does NOT survive closing the lid — clamshell sleep is OS-forced.",
      "The old `=1`/`=0` syntax was removed in v0.52.0 — use on/off.",
    ],
    related: ["stats", "uptime"],
  },

  // ── Productivity ──────────────────────────────────────────────────────
  {
    command: "bruno",
    aliases: [],
    category: CAT_PROD,
    version_added: "0.33.0",
    tagline: "German net-pay calculator — employees AND freelancers (tax year 2025).",
    tagline_de: "Netto-Rechner Deutschland — Angestellte UND Selbständige (Steuerjahr 2025).",
    synopsis: "bruno <€>[m|j]   ·   bruno frei|gewerbe|selbst <gewinn>[m]   ·   bruno frei <einnahmen>-<ausgaben>",
    description:
      "Computes German net pay (simplified §32a tariff, tax year 2025). Employee mode: gross salary with the employee share of social insurance; suffix `m` = monthly, `j` = yearly. Self-employed mode via a leading keyword — `frei` (Freiberufler, no Gewerbesteuer), `gewerbe` (Gewerbebetrieb, incl. Gewerbesteuer + the §35 income-tax credit) or `selbst` (uses the business type saved in Settings): the number is the yearly PROFIT (Gewinn) — or `einnahmen-ausgaben` — with voluntary GKV (min/max assessment bounds) or a fixed PKV premium, full care-insurance rate, no pension/unemployment contributions, and Grund- or Splittingtarif. Personal parameters come from Settings → Bruno. VAT is a pass-through (§19 small-business hint only). Not tax advice.",
    arguments: [
      { name: "mode", required: false, description: "`frei` (Freiberufler, no Gewerbesteuer) · `gewerbe` (with GewSt + §35) · `selbst` (business type from Settings). Omit for employee mode.", default: "employee" },
      { name: "€", required: true, description: "Yearly gross (employee) or yearly profit (self-employed); `einnahmen-ausgaben` computes the profit. Optional suffix `m` (monthly) / `j` (yearly).", default: undefined },
    ],
    flags: [],
    examples: [
      { input: "bruno 4500", result: "Employee net pay for €4500 gross with your Settings defaults." },
      { input: "bruno frei 80000", result: "Freiberufler: net from €80k yearly profit, no Gewerbesteuer." },
      { input: "bruno gewerbe 80000", result: "Gewerbebetrieb: same profit, incl. Gewerbesteuer + §35 credit." },
      { input: "bruno selbst 90000-15000", result: "Self-employed (Settings business type): €90k − €15k expenses → profit → net." },
    ],
    tips: [
      "Set tax class / Bundesland / children / church / health surcharge — and the self-employed options (KV type, GewSt-Hebesatz, Splitting) — in Settings → Bruno once. `frei`/`gewerbe` pin the business type inline; `selbst` uses the saved one.",
      "**Tab flips the mode** while the bruno row is selected — Angestellter ↔ Unternehmer without retyping the amount (it rewrites to `selbst`; `einnahmen-ausgaben` resolves into the profit that was on screen).",
      "Enter pastes the period-matched net amount; Shift+Enter copies the COMPLETE breakdown (assumptions + every deduction row + net) as aligned plain text — ready for a mail or note. Works in both modes.",
      "The preview's **Export row writes the breakdown as HTML or PDF** to Downloads — the shared report design (like `loc`/`pagespeed`), with signature and seal.",
      "`bruno frei 7000m` reads the €7 000 as MONTHLY profit.",
    ],
    caveats: [
      "A simplified model — not tax advice.",
      "Self-employed mode assumes no compulsory pension/unemployment insurance (exceptions like Künstlersozialkasse aren't modelled) and treats VAT as a pass-through.",
    ],
    related: ["loc", "faker"],
  },
  {
    command: "logi",
    aliases: ["mouse", "maus"],
    category: CAT_SYS,
    version_added: "0.257.0",
    tagline: "Logitech mouse settings — pointer speed, scroll wheel, buttons, battery.",
    tagline_de: "Logitech-Maus einstellen — Zeigergeschwindigkeit, Scrollrad, Tasten, Akku.",
    synopsis: "logi   ·   mouse   ·   maus",
    description:
      "Configures a Logitech mouse that is connected directly by Bluetooth, without Logi Options+. The panel shows the **battery**, sets the **pointer speed** (the DPI steps the mouse offers), the **scroll wheel** (SmartShift with its flick threshold, always line by line, or always free-spinning; reversed direction on the mouse itself) and gives the **buttons** actions: volume, mute, tab switching, any shortcut, any Inspector Rust action, an address or file, or an AI task. Each button can also take four **hold-and-move** actions (hold the button, move the mouse up, down, left or right) — the pointer returns to where it was. The mouse forgets these settings when it disconnects, so they are written again every time it connects. The same panel sits in Settings → Logitech mouse.",
    arguments: [],
    flags: [],
    examples: [
      { input: "logi", result: "The mouse panel — battery, DPI chips, wheel mode, one row per button." },
      { input: "mouse", result: "Same command." },
      { input: "settings logitech", result: "The same panel inside the Settings tab." },
      { input: "logi?", result: "This help." },
    ],
    tips: [
      "Give the thumb button “Hold and move” actions for volume (up/down) and tab switching (left/right) — the classic Options+ gesture button.",
      "Reverse the scroll direction here to keep natural scrolling on the trackpad and classic scrolling on the wheel.",
      "“Send a shortcut” reaches every macOS function that has a key combination, e.g. Mission Control.",
    ],
    caveats: [
      "macOS only, and only mice connected directly by Bluetooth — not through a Unifying or Bolt receiver.",
      "Quit Logi Options+ while using this: both set the same things and overwrite each other.",
      "A button with an action no longer does its own function, and a button with hold-and-move actions acts on release instead of on press.",
      "macOS may ask for the Input Monitoring permission before the app can talk to the mouse.",
    ],
    related: ["bluetooth", "gestures", "settings"],
  },
  {
    command: "bluetooth",
    aliases: ["bt"],
    category: CAT_SYS,
    version_added: "0.159.0",
    tagline: "Manage Bluetooth devices — connect, disconnect, unpair.",
    tagline_de: "Bluetooth-Geräte verwalten — verbinden, trennen, entkoppeln.",
    synopsis: "bluetooth   ·   bt",
    description:
      "Lists every paired Bluetooth device with its live connection state, straight from IOBluetooth — no external tool. Each row offers **Trennen/Verbinden** and an **unpair** action behind a two-stage confirm (unpairing deletes the pairing record; re-pairing needs the device's pairing mode again). The panel shows while the keyword is typed; Enter hands over the arrow keys (**↑↓** select, **⏎** connect/disconnect, **⌫ twice** unpairs, Esc back). The address is always shown, because a device can legitimately be paired twice (classic Bluetooth + LE).",
    arguments: [],
    flags: [],
    examples: [
      { input: "bt", result: "The paired-device list — connected ones first, with a green dot." },
      { input: "bluetooth", result: "Same command, long form." },
      { input: "bt?", result: "This help." },
    ],
    tips: [
      "Enter on a row toggles the connection — the quickest way to drop your speaker without opening System Settings.",
      "Devices with no Class-of-Device (typical for BLE) honestly read as \"Gerät\" rather than a guessed category.",
    ],
    caveats: [
      "macOS only (IOBluetooth).",
      "Connecting to a switched-off device blocks until the macOS timeout (~10 s) before failing.",
      "Unpairing uses a private macOS selector — there is no public API; if a future macOS removes it, the panel says so and points at System Settings.",
    ],
    related: ["sound", "boom"],
  },
  {
    command: "btsniff",
    aliases: ["btcap", "btcapture", "blecap"],
    category: CAT_SEC,
    version_added: "0.179.0",
    tagline: "Bluetooth protocol analyzer — live BLE scan + import/decode captures, byte-diff.",
    tagline_de:
      "Bluetooth-Protokoll-Analyzer — Live-BLE-Scan + Captures importieren/dekodieren, Byte-Diff.",
    synopsis: "btsniff   ·   btcap · btcapture · blecap",
    description:
      "A small Bluetooth protocol analyzer in the preview. Two modes: (1) **Live BLE scan** (macOS) — press *Capture starten* and CoreBluetooth logs every advertising device (identifier, name, RSSI, service UUIDs, manufacturer-data bytes) as a live packet, with a LIVE clock, pause/resume/stop/clear and auto-scroll; (2) **Import** a `.pklg` (macOS PacketLogger), `btsnoop_hci.log` (Android / BlueZ) or `.pcapng` (Wireshark) capture and decode HCI / ACL / L2CAP / ATT / GATT / SMP. Both feed one virtualised timeline (direction → TX / ← RX, protocol, handle, UUID); picking a packet opens an inspector with decoded fields, a hex dump, and a **byte-diff against the previous packet on the same handle** — so a value that keeps changing stands out. Filter by layer or direction, full-text search, JSON export. Distinct from the `bt` device manager — this analyses protocol data, it does not pair devices.",
    arguments: [],
    flags: [],
    examples: [
      { input: "btsniff", result: "Opens the analyzer — start a live BLE scan or import a capture file." },
      { input: "btcap", result: "Same command, short form." },
      { input: "btsniff?", result: "This help." },
    ],
    tips: [
      "The byte-diff highlights exactly the bytes that changed since the same device's last packet — the fastest way to find the payload field a beacon or an app is toggling.",
      "Filter to GATT to see only the value-bearing reads/writes/notifications and skip the connection-setup chatter.",
      "Pause freezes the VIEW only — the backend keeps capturing, and Resume flushes the buffered packets, so nothing is lost while you inspect.",
      "Drag a `btsnoop_hci.log` straight from Finder onto the panel to import it.",
    ],
    caveats: [
      "Live capture is a **BLE advertisement scanner**, not a wire sniffer of another app's traffic — macOS exposes no public promiscuous-HCI capture API. To reverse a phone app ↔ device session, record a `btsnoop_hci.log` on Android and import it here.",
      "Live scan is macOS-only (CoreBluetooth) and needs Bluetooth on + the Bluetooth permission; other platforms get a clean message and full file-import.",
      "Capture files are untrusted input: a corrupt or truncated file is parsed best-effort (the readable packets survive) rather than rejected.",
      "Export is JSON (the decoded analysis); the export filename is timestamp-only and any custom name is stripped of MAC-address runs — a device address never lands in a filename.",
    ],
    related: ["bluetooth", "sec"],
    see_also: "docs/bluetooth-capture.md",
  },
  {
    command: "mailcheck",
    aliases: ["emailcheck", "mailverify", "mxcheck"],
    category: CAT_INFO,
    version_added: "0.181.0",
    tagline: "Check e-mail deliverability — syntax, DNS/MX, and a non-invasive SMTP probe.",
    tagline_de:
      "E-Mail-Zustellbarkeit prüfen — Syntax, DNS/MX und eine nicht-invasive SMTP-Prüfung.",
    synopsis: "mailcheck <email>   ·   emailcheck · mailverify · mxcheck",
    description:
      "Runs layered, honest checks on an address and shows each stage in the preview: syntax, the domain, DNS resolution + MX records (a minimal DNS-over-UDP query, listed by preference), and — where port 25 is reachable — a non-invasive SMTP probe (EHLO, `MAIL FROM:<>`, `RCPT TO`, then QUIT; it never sends a mail or authenticates). It also flags known disposable domains and, from one extra RCPT in the same session, whether the server is catch-all. The headline is derived deterministically from the signals actually obtained — it never claims a mailbox 'exists', because most servers deliberately prevent recipient enumeration.",
    arguments: [
      { name: "email", required: true, description: "The address to check, e.g. hello@example.com." },
    ],
    flags: [],
    examples: [
      { input: "mailcheck hello@example.com", result: "Syntax ✓ · MX records · SMTP verdict · disposable/catch-all." },
      { input: "mxcheck user@sub.example.co.uk", result: "Same check (alias)." },
      { input: "mailcheck?", result: "This help." },
    ],
    tips: [
      "An 'Inconclusive' mailbox is the normal, honest result — most mail servers accept every recipient or hide whether a mailbox exists.",
      "A catch-all server accepts every address, so 'accepted' there does not confirm the specific mailbox — the panel says so.",
      "Outbound port 25 is often blocked (ISPs/cloud), so the SMTP stage may be unreachable; the DNS/MX result is still meaningful.",
    ],
    caveats: [
      "It never sends mail, never authenticates, and issues no aggressive probes — mailbox existence often cannot be verified, by design.",
      "The disposable-domain list is a curated heads-up, not exhaustive.",
      "All checks run in the Rust backend with short timeouts; nothing is stored or transmitted beyond the DNS/SMTP lookups themselves.",
    ],
    related: ["ip", "snitch"],
    see_also: "docs/mailcheck.md",
  },
  {
    command: "dezibel",
    aliases: ["db"],
    category: CAT_SYS,
    version_added: "0.154.0",
    tagline: "Live microphone loudness in dB (SPL estimate), animated in the preview.",
    tagline_de: "Live-Lautstärke vom Mikrofon in dB (SPL-Schätzung), animiert in der Vorschau.",
    synopsis: "dezibel    ·    db",
    description:
      "Opens the microphone and shows the current loudness as a positive **dB** value (SPL estimate based on dBFS + 90) in the preview: a large monospace number whose glow and scale follow the level, plus a meter bar. The underlying reading is dBFS, smoothed with a fast attack and a slow release, so peaks register while the display stays calm. Same audio path and same smoothing as the `bpm` detector's dB readout — the mic capture is native (cpal) and shared, so running `bpm` or `disco` at the same time does not open a second stream. Esc closes it and releases the microphone.",
    arguments: [],
    flags: [],
    examples: [
      { input: "dezibel", result: "Enter opens the meter; the number tracks the room live." },
      { input: "db", result: "Short form of the same command." },
      { input: "db?", result: "This help — the trailing ? never opens the microphone." },
    ],
    tips: [
      "A quiet room reads around 35–50 dB, speech around 60–75 dB, loud noise 80+ dB — rough guides, the exact number depends on the microphone and its input gain.",
      "Enter-activated on purpose: a panel that opens the microphone must not start from a stray keystroke.",
    ],
    caveats: [
      "The reading is relative to the input's full scale (SPL convention dBFS + 90 dB), not a calibrated sound-level meter.",
      "The first mic open makes macOS reconfigure the shared audio device; other apps can stutter briefly.",
    ],
    related: ["shazam", "sound"],
  },
  {
    command: "benchmark",
    aliases: ["performance"],
    category: CAT_SYS,
    version_added: "0.150.0",
    tagline: "CPU benchmark — preview, confirm, then single- and multi-core scores.",
    tagline_de: "CPU-Benchmark — Vorschau, bestätigen, dann Single- und Multi-Core-Werte.",
    synopsis: "benchmark",
    description:
      "Runs seven CPU workloads in the shape of Geekbench — integer sort, SHA-256, matrix multiply, an n-body step, a prime sieve, deflate compression and text analysis — first on one core, then across every thread the machine has. Typing the command only shows a **preview**: which disciplines will run, how long it will take and on how many threads. **Nothing is measured until you press the start button**, because the run saturates every core for about nine seconds. Each result carries the raw throughput AND a score relative to a fixed reference (1000 = the reference machine named in the report). Every system detail — device, OS, kernel, architecture, CPU, cores, RAM — is READ from the machine; anything that cannot be read says `nicht verfügbar` rather than showing a made-up number. Runs are saved as plain JSON, so a run from another Mac or a Linux box can be imported and put side by side with deltas. Export as HTML or PDF in the same house design as `loc` and `repo`.",
    arguments: [],
    flags: [],
    examples: [
      { input: "benchmark", result: "Shows the preview: disciplines, estimate, threads, this machine." },
      { input: "performance", result: "The same command under its second name." },
      { input: "benchmark", result: "After the run: tick two saved runs to compare them side by side.", note: "The first ticked run is the reference the deltas are measured against." },
    ],
    tips: [
      "⌘B starts the run while the panel has focus; Esc leaves without measuring.",
      "Import a run from another machine with the ⬆ button — it reads the JSON another copy of the app wrote.",
      "Close other heavy apps first: the score measures the machine, and a busy machine scores lower.",
    ],
    caveats: [
      "Repeated runs vary by roughly 5 % — a smaller difference is measurement noise, and the comparison marks it as such rather than presenting it as a result.",
      "A score of 1000 means the fixed reference machine named in the report. That reference is a yardstick so runs can be compared, not a statement about any product.",
      "Runs recorded under an older workload set are flagged in the comparison instead of being silently lined up against the current one.",
    ],
    related: ["stats", "uptime"],
  },
  {
    command: "timer",
    aliases: ["countdown"],
    category: CAT_PROD,
    version_added: "0.42.0",
    tagline: "Countdown timer with an optional label — fires an alarm on expiry.",
    tagline_de: "Countdown-Timer mit optionaler Beschriftung — löst bei Ablauf einen Alarm aus.",
    synopsis: "timer <duration> [label]",
    description:
      "Starts a countdown; on expiry it raises the alarm (a full-screen overlay you dismiss, or a native notification — Settings → Timer alarm). While you type, the preview shows when it will ring and every running timer and alarm, each with a cancel button. Timers are stored and survive a restart of the app.",
    arguments: [
      { name: "duration", required: true, description: "`25` (minutes), `90s`, `2h`, `1h30m`, or `10:00` (minutes:seconds).", default: undefined },
      { name: "label", required: false, description: "Any words after the duration name the timer.", default: undefined },
    ],
    flags: [],
    examples: [
      { input: "timer 25min Tee", result: "A 25-minute countdown named „Tee“." },
      { input: "timer 1h30m", result: "An hour and a half." },
      { input: "timer 10:00", result: "Ten minutes, written as minutes:seconds." },
      { input: "timer 90s", result: "90 seconds." },
    ],
    tips: ["Use `alarm` for a clock time or a date instead of a duration.", "Typing just `timer` lists the running timers and alarms."],
    caveats: ["A timer that came due while the app was closed rings at the next start and says when it should have rung."],
    related: ["alarm"],
  },
  {
    command: "alarm",
    aliases: ["wecker"],
    category: CAT_PROD,
    version_added: "0.42.0",
    tagline: "Alarm at a clock time or date, with an optional label.",
    tagline_de: "Wecker zu einer Uhrzeit oder einem Datum, mit optionaler Beschriftung.",
    synopsis: "alarm [day|date] <time> [label]",
    description:
      "Schedules the alarm for a wall-clock time. Without a day it is the next occurrence; a day can be `morgen`/`tomorrow`, `übermorgen`, a weekday (`fr`, `friday`), a date (`24.12.`, `24.12.2026`, `2026-12-24`), or a span (`in 2h`). While you type, the preview shows the exact moment it understood and the running alarms. Alarms are stored, ring on time after the Mac slept, and survive a restart.",
    arguments: [
      { name: "day|date", required: false, description: "`heute`, `morgen`, `übermorgen`, a weekday, `24.12.`, `24.12.2026`, `2026-12-24`, or `in <duration>`.", default: undefined },
      { name: "time", required: true, description: "24-hour clock: `7`, `7:30`, `18 Uhr`.", default: undefined },
      { name: "label", required: false, description: "Any words after the time name the alarm.", default: undefined },
    ],
    flags: [],
    examples: [
      { input: "alarm 7:30", result: "Next 7:30 — today if still ahead, else tomorrow." },
      { input: "alarm morgen 7:30 Zahnarzt", result: "Tomorrow 7:30, named „Zahnarzt“." },
      { input: "alarm fr 9", result: "Next Friday at 9:00." },
      { input: "alarm 24.12. 18:00 Bescherung", result: "Christmas Eve at 18:00 (next year once it has passed)." },
      { input: "alarm in 2h", result: "Two hours from now." },
    ],
    tips: ["`wecker` is the same command.", "A date without a year that has passed means next year; a date with a year in the past is refused."],
    caveats: [
      "A sleeping Mac is not woken for an alarm; it rings within seconds of waking. Keep the Mac awake (`wakelock`) if it must ring on time.",
      "Impossible dates (30.2.) are refused and named.",
    ],
    related: ["timer", "wakelock"],
  },
  {
    command: "pwgen",
    aliases: [],
    category: CAT_SEC,
    version_added: "0.40.0",
    tagline: "Password generator — CSPRNG, 4 modes.",
    tagline_de: "Passwort-Generator — CSPRNG, 4 Modi.",
    synopsis: "pwgen [N]",
    description:
      "Generates a strong password (Web Crypto CSPRNG, rejection-sampled to avoid modulo bias). Bare `pwgen` uses the default length; `pwgen 16` sets it. Four modes via preview buttons or ⌘/Ctrl+1…4: all (alnum+symbols), alnum, dict (CapitalisedWords + digits), leet (dict + vowel leet). Enter copies; Alt+Enter switches to alphanumeric + copies.",
    arguments: [{ name: "N", required: false, description: "Password length.", default: "12" }],
    flags: [],
    examples: [
      { input: "pwgen", result: "A 12-char password (all charset)." },
      { input: "pwgen 24", result: "A 24-char password." },
      { input: "pwgen 4", result: "Switch to dict/leet mode in the preview for a memorable one." },
    ],
    tips: ["This is the real (CSPRNG) generator — prefer it over `faker password`, which is a seedable toy."],
    caveats: [],
    related: ["faker", "uuid"],
  },

  // ── Testing & Security ────────────────────────────────────────────────
  {
    command: "faker",
    aliases: ["fake"],
    category: CAT_SEC,
    version_added: "0.84.270",
    tagline: "Realistic fake test data — 70+ generators, 14 locales, many formats.",
    tagline_de: "Realistische Fake-Testdaten — 70+ Generatoren, 14 Locales, viele Formate.",
    synopsis: "faker [gen] [n] [@locale] [--json|csv|sql[=table]|ts] [--seed=N]   ·   faker tpl \"<template>\" [n]",
    description:
      "Generates realistic test data. Bare `faker` lists 70+ generators with a live sample each; `faker <gen>` produces the default count, `faker <gen> <n>` n values. Composite records (person/user/address_full/company_full/order) plus scalars (names, emails, addresses, finance, lorem, dates, numbers, uuid…). Argument order is irrelevant; the default locale is DE_DE with an honest EN fallback shown when a generator isn't localised. `faker tpl \"…\"` renders a free template. ⌘/Ctrl+R rerolls. Also usable in snippets as `{faker:first_name}`.",
    arguments: [
      { name: "gen", required: false, description: "Generator name/alias (email, person, uuid, int…). Bare = catalogue.", default: "(catalogue)" },
      { name: "n", required: false, description: "How many values (1…10000).", default: "Settings default (1)" },
      { name: "range", required: false, description: "For numeric generators, e.g. `faker int 1..100`.", default: undefined },
    ],
    flags: [
      { flag: "@<locale>", value_type: "de|en|fr|it|pt|ja|zh|…", description: "Locale override for this call.", default: "Settings default (DE_DE)" },
      { flag: "--json", value_type: undefined, description: "JSON array output.", default: "plain" },
      { flag: "--csv", value_type: undefined, description: "CSV with header.", default: "plain" },
      { flag: "--sql", value_type: "[=table]", description: "INSERT statements (table defaults to the generator name).", default: undefined },
      { flag: "--ts", value_type: undefined, description: "TS object-literal array (test fixtures).", default: undefined },
      { flag: "--seed", value_type: "u64", description: "Reproducible output (same seed → byte-identical).", default: "(random, shown in preview)" },
    ],
    examples: [
      { input: "faker person 50 --csv @de", result: "50 German person records as valid CSV on the clipboard." },
      { input: "faker int 1..100", result: "A random integer in [1,100]." },
      { input: 'faker tpl "{name} <{email}>" 10', result: "10 rendered 'Name <email>' lines." },
    ],
    tips: [
      "⌘/Ctrl+R rerolls the preview with a fresh seed; the seed is shown so you can pin it with `--seed=`.",
      "`faker password` is a seedable toy — use `pwgen` for real passwords.",
    ],
    caveats: ["fake doesn't localise every generator in every locale; unsupported → EN, shown as a fallback chip."],
    related: ["pwgen", "uuid", "sec"],
    see_also: "docs/faker.md",
  },
  {
    command: "sec",
    aliases: ["nmap", "sqlmap", "feroxbuster", "ferox", "john"],
    category: CAT_SEC,
    version_added: "0.84.271",
    tagline: "Guided pentest-command builders — nmap · sqlmap · ferox · John.",
    tagline_de: "Geführte Pentest-Command-Builder — nmap · sqlmap · ferox · John.",
    synopsis: "sec [nmap|sqlmap|ferox|john] [preset] [target]   ·   <tool> [preset] [target]",
    description:
      "Assembles syntactically correct command lines for four standard tools from presets, with a plain-English cheat-sheet for every flag. Enter copies the (shell-quoted) command + pastes it — it never runs anything. ⌘/Ctrl+Enter opens your terminal (macOS) with the command inserted, un-submitted by default; sharp presets confirm first. Inspector Rust NEVER runs the tools, opens no sockets, spawns no tool subprocess. Authorized targets only. `sec john prepare` lists the *2john helpers.",
    arguments: [
      { name: "tool", required: false, description: "nmap · sqlmap · ferox · john (also directly, e.g. `nmap …`).", default: "(4-tool overview)" },
      { name: "preset", required: false, description: "A preset name (e.g. service, dump, dir, wordlist).", default: "(preset list)" },
      { name: "target", required: false, description: "Host/CIDR/URL/hash-file, shown in the command.", default: "‹placeholder›" },
    ],
    flags: [{ flag: "--key value", value_type: undefined, description: "Set an optional field by key (e.g. `--ports 1-1000`).", default: undefined }],
    examples: [
      { input: "nmap service 10.0.0.5", result: "Builds `nmap -sV -sC 10.0.0.5` + a flag cheat-sheet." },
      { input: "sec ferox dir http://host /usr/share/wordlists/common.txt", result: "A feroxbuster content-discovery command." },
      { input: "john wordlist hashes.txt", result: "`john --wordlist=<default> hashes.txt` (uses your Settings wordlist)." },
    ],
    tips: [
      "Enter copies; ⌘/Ctrl+Enter runs it in your terminal (opt-in, macOS).",
      "Set a scope note + default wordlist in Settings → Security.",
    ],
    caveats: [
      "The app builds text — it does not scan. Use only against systems you're authorized to test.",
      "The terminal hand-off is macOS-only (sh/bash quoting); elsewhere the command is clipboard-only.",
    ],
    related: ["faker", "terminal"],
    see_also: "docs/security-builder.md",
  },

  // ── Media & Screenshots ───────────────────────────────────────────────
  {
    command: "shot",
    aliases: ["shotfull", "shotwin", "shotlast"],
    category: CAT_MEDIA,
    version_added: "0.57.0",
    tagline: "Screenshot — region / full-screen / window / repeat, with a self-timer.",
    tagline_de: "Screenshot — Region / Vollbild / Fenster / Wiederholen, mit Selbstauslöser.",
    synopsis: "shot [seconds]   ·   shotfull [seconds]   ·   shotwin [seconds]   ·   shotlast",
    description:
      "Captures a screenshot to the clipboard + a floating preview (Save/Copy/Edit/Pin). `shot` = drag a region, `shotfull` = full screen, `shotwin` = the active window, `shotlast` = repeat the last mode. An optional self-timer delays the capture by N seconds.",
    arguments: [{ name: "seconds", required: false, description: "Self-timer delay before capture.", default: "0" }],
    flags: [],
    examples: [
      { input: "shot", result: "Drag a region; the capture lands on the clipboard with a preview." },
      { input: "shotfull 3", result: "Full-screen capture after a 3-second timer." },
      { input: "shotwin", result: "Capture the currently active window." },
    ],
    tips: ["The floating preview lets you annotate (Edit) or Pin the shot to the screen.", "`Ctrl+Shift+S` is the global region-screenshot hotkey."],
    caveats: ["macOS needs the Screen Recording permission."],
    related: ["trim", "2pdf"],
  },
  {
    command: "record",
    aliases: [],
    category: CAT_MEDIA,
    version_added: "0.228.0",
    tagline: "Record the screen or a window as an editable project.",
    tagline_de: "Bildschirm oder Fenster als nachbearbeitbares Projekt aufnehmen.",
    synopsis: "record [search]",
    description:
      "Records a display or a single window with ScreenCaptureKit — optionally with system audio, microphone, the **webcam** (its own `camera.mp4`) and pointer data kept separate so the cursor can be restyled later. Typing `record` lists every project (it scrolls), most recently edited first, with a thumbnail from the editor's filmstrip; text after `record` searches names and dates. **Enter** opens the recording HUD, where you pick the source, toggle the tracks and start; with a project selected (**↓**), **Enter** opens it in the **editor** — cut, reorder and duplicate clips, insert another recording, change speed, crop and style it — wallpaper, gradient, colour or own image, padding, rounded corners, shadow and a window/laptop/phone/monitor frame; restyle the recorded pointer (themes, own PNG, size, smoothing, click bounce and click sound); add zooms (**Z**, **Auto-zoom** zooms in on every click; a zoom can tilt the screen left/right or orbit it with the pointer), a **3D cursor**, built-in image **effects** (vignette, film grain, chromatic aberration, click ripple, spotlight, scanlines), transcribe it on the device for **captions** and cut by deleting words in the transcript (**T**), annotations (**A**: text in five bundled fonts with animations, images, arrows, blur or mosaic in a rectangle, oval or free shape), music (**M**) and a voiceover (**V**, native microphone) with levels, fades and loops; copy and paste regions (**⌘C/⌘X/⌘V**), save the look as a style preset, rebind every editor key (**?**) and switch projects (**⌘O**) — and export as MP4 (720p to 4K or source, 24/30/60 fps, H.264 or HEVC, with one-click settings for **YouTube, Shorts, Reels and TikTok**, a quality level or own bitrate, a caption file and a cover image) or GIF (15–30 fps, 480–1080 px wide, loop) to your Downloads folder. **F2** renames a project, **⌘⏎** shows it in Finder, **⌫** (twice) deletes it, **Open project…** opens any project folder, also outside the recordings folder. While a take runs the panel shows its phase and time with a Stop button. After a successful take the editor opens by itself (Settings → Recording). `Ctrl+Shift+Alt+S` opens the same HUD from anywhere.",
    arguments: [
      { name: "search", required: false, description: "Filters the project list by name or date (case- and accent-insensitive; `2026-11-02`, `march`, `demo`). With a search, Enter selects among the matches instead of opening the HUD.", default: undefined },
    ],
    flags: [],
    examples: [
      { input: "record", result: "All recordings, most recently edited first; Enter opens the HUD for a new one." },
      { input: "record + Enter", result: "Choose Screen or Window, set audio/cursor, press Record." },
      { input: "record, ↓, Enter", result: "Opens the selected project in the editor; Export writes an MP4 or GIF to Downloads." },
      { input: "record demo", result: "Only projects whose name or date contains \"demo\"; Enter selects the first match." },
      { input: "record, ↓, F2", result: "Renames the selected project in place; Enter saves, Esc cancels." },
      { input: "record?", result: "This help." },
      { input: "editor: Z, then drag the zoom block", result: "A zoom at the playhead; dragging moves it inside its clip, its edges shorten or lengthen it." },
      { input: "editor: A, then type", result: "A text annotation at the playhead; the Annotation tab sets font, size, colour and animation." },
      { input: "editor: L", result: "With a camera in the project: switches to another camera layout from the playhead; the Camera tab picks it." },
      { input: "editor: Effects → Add effect → Vignette", result: "Darkens the edges for a 2-s stretch at the playhead; drag it on the effects lane, tune it in the tab." },
      { input: "editor: Captions → Transcribe, then T", result: "Word-timed captions in preview and export; select words in the Transcript tab and press ⌫ to cut them out of the video." },
      { input: "ir-record export <project> --json", result: "Exports an MP4 from the terminal; NDJSON progress lines, the file path in the final `done` line." },
    ],
    tips: [
      "The hotkey `Ctrl+Shift+Alt+S` skips the search bar and opens the HUD directly.",
      "A new recording gets auto-zooms on its clicks the first time it opens (Settings → Recording); dashed blocks are planned, filled ones are yours — \"Remove auto-zooms\" keeps yours.",
      "Fixed focus: pick \"Fixed\" in the Zoom tab and click into the preview where the zoom should aim.",
      "Projects live in the folder set under Settings → Recording; each one is a plain folder you can back up or move — Open project… finds it wherever it is.",
      "Style presets are files in the recordings folder under `Presets/` — copy one to another Mac to share a look.",
      "Turn on Camera in the HUD to record the webcam as its own track; the editor's Camera tab sets picture-in-picture, dual frame, vertical or camera only, and the camera background (cut-out, blur or an own image). **L** changes the layout from the playhead.",
      "Captions and the transcript are local: the model is the one chosen in the `meeting` settings, and cut words stay struck through so one click restores the cut.",
      "Command line and AI clients: `ir-record` inside the app bundle drives the recorder (list, record, edit, export); `ir-record mcp` is an MCP server. Settings → Recording shows the path and the lines to copy (docs/record-cli.md).",
      "Every editor key can be changed: press `?` in the editor (or Settings → Recording); undo/redo, the arrows, Tab and Esc stay fixed.",
      "Turn off \"Open the editor after recording\" in Settings → Recording to get the Finder instead; a failed take always goes to the Finder.",
      "Edits are saved into the project itself — reopening the project in the editor brings them back; the recording is never changed.",
    ],
    caveats: [
      "Apple Silicon only, macOS 14+ — elsewhere the panel explains why recording is unavailable.",
      "Needs the Screen Recording permission; a voiceover needs the Microphone permission and the camera needs the Camera permission (asked once; a refusal leaves the camera off).",
      "One export at a time; cancelling deletes the partial file.",
      "Pointer style, click sound and auto-zoom need the take's pointer data; without it these controls are off.",
      "A project's thumbnail appears once the editor has opened it (the filmstrip is its source).",
    ],
    related: ["shot", "trim"],
  },
  {
    command: "trim",
    aliases: [],
    category: CAT_MEDIA,
    version_added: "0.84.28",
    tagline: "Trim a video/audio file — lossless-fast or frame-accurate.",
    tagline_de: "Video/Audio-Datei trimmen — verlustfrei-schnell oder frame-genau.",
    synopsis: "trim",
    description:
      "Opens a file picker, then a trim overlay with start/end sliders and a mode toggle: lossless (keyframe-snapped, `-c copy`, fast) or frame-accurate (re-encode). Saves a `<stem>-trim.<ext>` next to the source. Needs ffmpeg on PATH.",
    arguments: [],
    flags: [],
    examples: [
      { input: "trim", result: "Pick a file → set in/out → a trimmed sibling is written." },
      { input: "trim", result: "Lossless mode: instant, keyframe-snapped cut." },
      { input: "trim", result: "Frame-accurate mode: exact cut via re-encode." },
    ],
    tips: ["Lossless is fastest; switch to frame-accurate only when you need an exact boundary."],
    caveats: ["Requires ffmpeg installed on PATH."],
    related: ["shot", "2pdf"],
  },
  {
    command: "transcribe",
    aliases: ["ts"],
    category: CAT_MEDIA,
    version_added: "0.205.0",
    tagline: "Local audio/video or a video link → TXT, SRT, VTT or Markdown, or live dictation from the microphone.",
    tagline_de: "Audio/Video lokal oder ein Videolink → TXT, SRT, VTT oder Markdown, oder Live-Diktat vom Mikrofon.",
    synopsis: "transcribe [pfad | link | --start [--song | --room] | --stop] [--language <sprache>] [--format txt|srt|vtt|md] [--copy]",
    description: "Whisper (large-v3-turbo on the Mac's GPU, the same engine as `meeting`) transcribes German and English locally in the background. TXT beside source; existing files kept as name 2.txt. `--format` adds subtitles (SRT, WebVTT) with the time of every line, or a Markdown transcript — all formats of one run share one free name and nothing is ever overwritten. A YouTube/Instagram/TikTok/… **link** is fetched with yt-dlp (audio only) and its results land in ~/Downloads under the video's title. You can also **drop** audio/video files onto the panel. The panel shows each file's speed as a real-time factor and the time left; a finished file has a **Copy text** button, and `--copy` puts the text in the clipboard right away. Without a path: Finder selection. Language detected per file unless specified. `--start` dictates from the microphone instead: the text appears while you speak, the command then reads `transcribe --stop`, and Enter ends the recording — the text goes to the clipboard. `--song` writes down the lyrics of what this Mac plays: it records the system audio directly (not the microphone), so the music stays at full volume. `--room` does the same for a song playing on another device (stereo, phone, radio), through the microphone. In both song modes Shazam recognises the song along the way; stopping copies what was heard, and if the lyrics catalogue has the song, a **Copy lyrics** button copies its exact lyrics.",
    arguments: [{ name: "pfad", required: false, description: "Media path or a video/audio link (YouTube, Instagram, TikTok, X, Facebook, Dailymotion, ZDF, SoundCloud track); omit for Finder selection." }],
    flags: [
      { flag: "--language, -l", value_type: "language", description: "de, en or auto (detects German or English); before/after path; also for --start.", default: "de" },
      { flag: "--format", value_type: "txt|srt|vtt|md", description: "What to write; repeat it or list several (`--format srt,vtt`). TXT and MD carry the AI correction; SRT and VTT keep the raw text on its timeline.", default: "txt" },
      { flag: "--copy", description: "Also put the finished text in the clipboard (and history)." },
      { flag: "--start", description: "Dictate from the microphone; the text shows live in the preview." },
      { flag: "--stop", description: "End the dictation (Enter does it too while it records)." },
      { flag: "--song", description: "Lyrics from what this Mac plays — records the system audio instead of the microphone; implies --start. Also --lyrics, --system." },
      { flag: "--room", description: "Lyrics of a song on another device, heard through the microphone; implies --start. Also --raum, or --song --mic." },
    ],
    examples: [
      { input: "transcribe", result: "Finder selection → TXT." },
      { input: "transcribe --language de", result: "German speech → TXT." },
      { input: "transcribe ~/Videos/clip.mp4 -l en", result: "English speech → clip.txt." },
      { input: "transcribe ~/Videos/talk.mp4 --format srt", result: "Subtitles talk.srt with the time of every line (no TXT)." },
      { input: "transcribe --format txt,vtt,md", result: "Finder selection → TXT, WebVTT and a Markdown transcript, side by side." },
      { input: "transcribe https://www.youtube.com/watch?v=… --format srt", result: "Fetches the audio, writes <title>.srt to ~/Downloads." },
      { input: "transcribe ~/Memos/idee.m4a --copy", result: "idee.txt, and the text is in the clipboard." },
      { input: "ts --start --language de", result: "Dictate German; Enter stops, text → clipboard." },
      { input: "transcribe --song", result: "Writes down the lyrics of the song playing on this Mac; nothing is turned down." },
      { input: "transcribe --room", result: "Listens to the stereo through the microphone and writes the song down; the recognised song gets a Copy lyrics button." },
    ],
    tips: [
      "Use a language hint for short recordings.",
      "Drop audio/video files onto the panel to transcribe them; the flags you typed (--format, --copy, --language) apply.",
      "The preview shows each file's progress. Esc closes it — the batch keeps running; type transcribe again to look in.",
      "Dictation keeps running when the popup closes (red light in the footer); the bin icon discards it without copying.",
      "For a song that's in the lyrics catalogue, `lyrics` (shazam) gives the exact text; `transcribe --song` hears it — also for songs that aren't listed.",
      "Dictate into any app with ⌃⇧T, without opening the popup (change the keys in Settings → Global shortcuts). It understands German; the text appears at the cursor sentence by sentence, and after the stop — the same keys or the button — the AI corrects it in context. Without a text field the text collects in a small window: edit it, ⌘↩ copies.",
      "Names and terms you say often go into Settings → Dictation → Your vocabulary; both the recognition and the correction then spell them right.",
    ],
    caveats: ["Apple Silicon Macs only. Needs the speech model downloaded once (meeting → download, ~574 MB). German and English only. wav, m4a, mp3, aac, flac and mp4 are read directly; mov, mkv, webm, ogg and opus need ffmpeg. No speaker labels. Subtitle times are those of Whisper's segments (a few seconds to 15 s each), not per word. A link is downloaded first — Cancel takes effect once the download is done. Dictation stops after 60 min. `--song` needs the Screen Recording permission (macOS) and only hears this Mac — for a song from another device use --room (microphone, less exact than the system audio); instrumental passages stay empty. Song recognition sends a short audio fingerprint to Shazam."],
    related: ["2pdf", "trim"],
    see_also: "docs/transcribe.md",
  },
  {
    command: "2pdf",
    aliases: ["md2pdf"],
    category: CAT_MEDIA,
    version_added: "0.46.0",
    tagline: "Any document → paginated A4 PDF beside the source: Markdown, Word, Excel, CSV, HTML, JSON, logs, source code, images — never overwrites.",
    tagline_de: "Jedes Dokument → A4-PDF neben der Quelle: Markdown, Word, Excel, CSV, HTML, JSON, Logs, Quelltext, Bilder — überschreibt nie.",
    synopsis: "2pdf [--smart] [--dark] [--sign] [pfad]",
    description:
      "Converts a file to a PDF in the same folder under the same name (`foo.md` → `foo.pdf`). If `foo.pdf` already exists it is **never overwritten** — the new file becomes `foo 2.pdf`, `foo 3.pdf` …, the way the Finder names a kept duplicate. Without a path it converts the convertible file(s) selected in the Finder; with a path it converts that file. Every format lands on real **A4 pages** with 20/15 mm margins and page numbers. **Markdown** gets mrxdown's look: highlighted code, math (`$…$` via KaTeX), Mermaid diagrams, GitHub callouts, tables, footnotes, embedded local images, a title page from the frontmatter. **Source code** (Rust, Python, TypeScript, Swift, Go, shell, SQL, YAML and ~30 more), **JSON** (re-indented) and **plain text** become a listing with line numbers and syntax colours; **logs** get errors and warnings coloured. **CSV / TSV** become a table (delimiter detected, numbers right-aligned, header repeated on every page). **Excel** (`.xlsx`, `.xls`, `.ods`) becomes one table per sheet. **Word** (`.docx`, `.doc`, `.odt`, `.rtf`, also `.epub`, `.rst`, `.org`, `.ipynb`) is converted through pandoc when installed, else through macOS' own converter. **HTML** is printed as the page it is. **Images** are put on a page. Same as the `Ctrl+Shift+M` hotkey. `md2pdf` is the command's older name and does the same.",
    arguments: [
      {
        name: "pfad",
        required: false,
        description: "Path to the file (`~` works, quotes are stripped). A file with an unknown ending is taken when it is plain text. Omit to use the Finder selection.",
        default: "(Finder selection)",
      },
    ],
    flags: [
      { flag: "--smart", description: "Plans every page break (macOS): a heading never ends a page, code blocks, tables, pictures, diagrams and callouts stay whole when they fit on a page, a table longer than a page is cut between rows and gets its head again, and a new chapter starts a page when that leaves little room empty. Can be made the default in **Settings → 2pdf**; `--plain` then switches it off for one run. Also `--schlau`, `--einfach`." },
      { flag: "--dark", description: "GitHub's dark theme: dark page (margins included), light text, dark code colours and diagrams. Before or after the path; also `--dunkel`." },
      { flag: "--sign", description: "Prints a footer line on every page — bottom left, the page number moves to the right. The line is set in **Settings → 2pdf** (`settings 2pdf`); `{year}`, `{user}` and `{title}` are filled in. Unset, it reads `© {year} {user}`. Also `--footer`, `--fuss`." },
    ],
    examples: [
      { input: "2pdf", result: "Converts the file(s) selected in Finder → `name.pdf` beside each." },
      { input: "2pdf ~/notes/README.md", result: "Markdown → `~/notes/README.pdf` in mrxdown's look." },
      { input: "2pdf ~/Documents/Angebot.docx", result: "The Word document as a PDF: headings, lists, tables and pictures kept." },
      { input: "2pdf ~/Downloads/umsatz.xlsx", result: "One table per sheet, each sheet a bookmark in the PDF." },
      { input: "2pdf export.csv", result: "A table with the header on every page; number columns right-aligned." },
      { input: "2pdf src/main.rs", result: "A listing with line numbers and syntax colours." },
      { input: "2pdf --dark src/main.rs", result: "The same listing on a dark page." },
      { input: "2pdf server.log", result: "Numbered lines, errors red, warnings amber." },
      { input: "2pdf report.html", result: "The page as it is, on A4 pages — its scripts do not run." },
      { input: "2pdf --sign --smart ~/notes/handbuch.md", result: "Planned page breaks and your footer line on every page." },
      { input: "2pdf (README.pdf exists)", result: "Writes `README 2.pdf`; the existing PDF stays untouched." },
    ],
    tips: [
      "Links are clickable in the PDF: written links, bare addresses (`https://…`, `www.…`) and jumps to a heading (`[text](#heading)`, GitHub's anchor rules). Every heading is also a bookmark in the PDF's sidebar, and title and author land in the file's properties.",
      "A frontmatter block with `title:` (plus optional `subtitle`, `author`, `affiliation`, `date`, `abstract`) becomes a title page — exactly like mrxdown.",
      "A line with only `<!-- pagebreak -->` starts a new page there — with or without `--smart`.",
      "A typed path wins over the Finder selection, so you can convert a file without leaving the popup.",
      "The notification names the written file, so a `… 2.pdf` is visible right away.",
      "Word documents convert best with pandoc installed (`brew install pandoc`): real headings, tables and footnotes. Without it macOS' converter is used.",
    ],
    caveats: [
      "Remote images (`https://…`) are not loaded — the page runs offline under a strict content policy; local images are embedded. That also holds for HTML files: scripts in them never run, so a page that builds itself with JavaScript prints empty.",
      "Word and Excel files are converted for reading, not reproduced: page layout, fonts, charts, cell colours and formulas' formatting are not carried over (cells show their values).",
      "A table prints at most 5,000 rows and 60 columns per sheet; a note under it counts what was left out. Text files over 4 MB are refused.",
      "`--dark` and `--smart` do not apply to HTML files (they keep their own look). `--smart` needs macOS; elsewhere the flag is ignored.",
      "The old `.doc` format and `.rtfd` need macOS; `.epub`, `.rst`, `.org` and `.ipynb` need pandoc.",
      "Finder selection + Ctrl+Shift+M are macOS-only; on Windows pass a path (rendered by Edge). No Linux backend yet.",
    ],
    related: ["shot", "repo"],
  },
  {
    command: "meme",
    aliases: [],
    category: CAT_FUN,
    version_added: "0.70.0",
    tagline: "Browse your meme folder, copy the picked GIF/image.",
    tagline_de: "Meme-Ordner durchsuchen, gewähltes GIF/Bild kopieren.",
    synopsis: "meme [query]",
    description:
      "Fuzzy-browses a folder of GIFs/images (Settings → Meme library; default `~/My Drive/media/memes`) and copies the selected one on Enter — as a file-URL on macOS so animation is preserved when pasting into chat apps. The selected meme previews animated in the preview pane.",
    arguments: [{ name: "query", required: false, description: "Fuzzy filter over name + category folder.", default: "(all)" }],
    flags: [],
    examples: [
      { input: "meme", result: "The whole library; arrow through, Enter copies." },
      { input: "meme cat", result: "Only memes matching 'cat'." },
      { input: "meme facepalm", result: "Fuzzy-find a reaction GIF." },
    ],
    tips: ["Set the folder in Settings → Meme library (needed on Windows with a Drive letter path)."],
    caveats: ["A meme-less build (`build:*:nomeme`) omits this command entirely."],
    related: [],
  },
  {
    command: "shazam",
    aliases: ["lyrics"],
    category: CAT_MEDIA,
    version_added: "0.84.250",
    tagline: "Recognise the song playing from the mic.",
    tagline_de: "Den laufenden Song über das Mikro erkennen.",
    synopsis: "shazam [history|lyrics] · lyrics",
    description:
      "Records ~10 s from the microphone, generates a Shazam audio-signature, queries Shazam's public API, and shows the matched track (cover · title · artist · album · year) with Shazam/Spotify/YouTube links + lyrics. `shazam lyrics` (or just `lyrics`) identifies the song, fetches its lyrics from lrclib.net and puts them — headed by “Title – Artist” — into the clipboard and the clipboard history. `shazam history` opens past recognitions. Native mic capture (no webview) so playback isn't disturbed. The recognition runs in the backend, so it keeps going even if you close the overlay — the match is saved to history and (if the panel is closed) pops a toast.",
    arguments: [
      { name: "history", required: false, description: "Open the recognition history instead of listening.", default: "(listen)" },
      { name: "lyrics", required: false, description: "Identify, then copy the song's lyrics to the clipboard + history. Also `songtext`, or the `lyrics` keyword." },
    ],
    flags: [],
    examples: [
      { input: "shazam", result: "Listens ~10 s, then shows the matched song + links." },
      { input: "shazam history", result: "Your past recognitions with links + per-row delete." },
      { input: "lyrics", result: "Listens ~10 s, then the lyrics are in the clipboard and the history." },
      { input: "shazam", result: "⌘R re-records, Esc exits." },
    ],
    tips: [
      "⌘R re-records, ⌘L opens the LYRICS of the match (in-app via lrclib.net, browser-search fallback; a +DE toggle shows a German translation under each line), Enter copies “Title – Artist”.",
      "The Spotify button opens the song in the Spotify desktop app when it's installed, else the web player; Shazam (blue) / Spotify (green) / YouTube (red) are brand icons — hover for the tooltip.",
      "Close the overlay mid-listen and the recognition keeps running in the backend — the match still lands in history and a toast shows the song.",
      "`shazam history` opens your recognized-songs list directly — with a search field over title · artist · album · genre.",
    ],
    caveats: [
      "Needs a microphone + network (the recognition query). No match → a clear 'no match' state.",
      "Lyrics come from the lrclib.net catalogue, not from the audio — a song that isn't in it gets “No lyrics found” and a browser-search button.",
    ],
    related: [],
  },
  {
    command: "spotify",
    aliases: [],
    category: CAT_MEDIA,
    version_added: "0.206.0",
    tagline: "Spotify: now playing, local play history, export, control.",
    tagline_de: "Spotify: läuft gerade, lokaler Verlauf, Export, Steuerung.",
    synopsis: "spotify [now | history [today|yesterday|week|month|heute|gestern|woche|monat|artist <name>|<suche>] [export json|csv|md] | play | pause | stop | toggle | next | previous | volume <0-100> | seek <s>]",
    description:
      "Works with the Spotify desktop app — no account, no Web API, nothing leaves the Mac. Inspector records every play locally from Spotify's own playback notification: start, end, actually heard time, and listened / partial / skipped. Pause and resume stay one entry. `spotify` shows the current track with progress and controls, `spotify history` the log grouped by day with search, filters and export. Reads show while you type; controls and export run on Enter, including repeated commands while the panel is focused. `stop` pauses playback. German and English range words are always available regardless of the app language; choosing another range replaces the previous one and Tab cycles through ranges.",
    arguments: [
      { name: "now", required: false, description: "Current track, progress, controls and the last plays.", default: "(now)" },
      { name: "history", required: false, description: "Play log. Then: today / yesterday / week / month (also heute / gestern / woche / monat), artist <name>, free text (track, artist, album), export json|csv|md." },
      { name: "play | pause | stop | toggle | next | previous", required: false, description: "Control the Spotify app; stop is an alias for pause." },
      { name: "volume <0-100> | seek <s|m:ss>", required: false, description: "Spotify's own volume; jump to a position." },
    ],
    flags: [],
    examples: [
      { input: "spotify", result: "Now playing with cover (optional), progress, controls and the last 5 plays." },
      { input: "spotify history heute", result: "Today's plays, newest first, with heard time and status." },
      { input: "spotify history artist Kanye West", result: "Only plays by that artist." },
      { input: "spotify history export csv", result: "Whole history as CSV in ~/Downloads (never overwrites)." },
      { input: "spotify volume 40", result: "Enter sets Spotify's volume to 40." },
      { input: "spotify stop", result: "Enter pauses playback, just like spotify pause; repeated commands also work while the panel is focused." },
      { input: "spotify history today", result: "Today's plays, even when the app language is German. Tab switches to another interval instead of appending it." },
    ],
    tips: [
      "With the panel focused: ←/→ previous/next (Space plays/pauses once you clicked into the panel); in the history ↑/↓ scroll.",
      "listened = at least half the track or 4 minutes; skipped = under 30 s; in between partial. Plays under 5 s are not kept.",
      "Covers are off by default — they load from Spotify's image server (Settings → Spotify).",
    ],
    caveats: [
      "macOS only. The history needs no permission; live position and controls ask once for the Automation permission (Settings → Privacy → Automation).",
      "Only plays on this Mac's Spotify app are recorded — not the phone, not while Inspector isn't running.",
    ],
    related: ["shazam", "sound"],
    see_also: "docs/spotify.md",
  },
  {
    command: "github",
    aliases: [],
    category: CAT_INFO,
    version_added: "0.209.0",
    tagline: "GitHub analytics: account age, followers, stars and forks since creation, repository insights.",
    tagline_de: "GitHub-Statistik: Kontoalter, Follower, Sterne und Forks seit Erstellung, Repository-Insights.",
    synopsis: "github [stats | insights | repos [stars|forks|updated|name|growth7d|growth30d] | repo <name> | followers | stars | trending | refresh | export json|csv [private] | connect]",
    description:
      "Your own GitHub account at a glance: how long it exists, followers, total stars, repositories and forks with 24h / 7d / 30d / 90d / 1y changes, a ranking of your repositories, and charts of how they grew. Star and fork history reaches back to each repository's creation: Inspector reads GitHub's stargazer and fork lists (each entry has a date) in the background and keeps local snapshots in history.db from the day you connect. Followers have no dates on GitHub, so their history starts with the first refresh. Sign in through the browser (read-only, public data by default), with a personal access token, or reuse a `gh` login. Shows while you type, from the local cache; refresh, export and connect run on Enter.",
    arguments: [
      { name: "stats", required: false, description: "Dashboard: profile with account age, KPI cards, star and follower charts, stars per month, top repositories.", default: "(stats)" },
      { name: "insights", required: false, description: "Composition (own/forks, active/dormant/archived), how concentrated the stars are, forks and repositories over time, repositories created per year, fastest-growing repositories, topics, dormant repositories." },
      { name: "repos [sort]", required: false, description: "Every repository: stars, forks, watchers, open issues, language, updated. Sort by stars, forks, updated, name, growth7d, growth30d." },
      { name: "repo <name>", required: false, description: "One repository: age, size, topics, stars per month, fork ratio, last push; star, fork, watcher and issue history since creation; commits per week (52 weeks), releases and downloads, languages by code size, and views/clones when you have push access." },
      { name: "followers | stars | trending", required: false, description: "Follower history; stars by repository and the top 5 over time; repositories that gained stars this week." },
      { name: "refresh", required: false, description: "Ask GitHub now (at most once a minute; waits out an exhausted rate limit)." },
      { name: "export json|csv [private]", required: false, description: "Account, repositories and history to ~/Downloads. Private repositories only with `private`." },
      { name: "connect", required: false, description: "Sign in through the browser (device flow)." },
    ],
    flags: [],
    examples: [
      { input: "github", result: "Followers, total stars, repos and forks with their 30-day change — or “History collecting…” on day one." },
      { input: "github repos growth7d", result: "Your repositories, fastest-growing this week first." },
      { input: "github repo inspector-rust", result: "Stars since creation, commits per week, releases, languages and the repository's key rates." },
      { input: "github insights", result: "Account age, where your stars are, what's dormant and what grows fastest." },
      { input: "github export csv", result: "timestamp,repository,stars,forks,watchers,open_issues — public repositories only." },
      { input: "github refresh", result: "Enter fetches fresh numbers; the panel says when it last did." },
    ],
    tips: [
      "Charts open on the last year (1Y); with the panel focused, ←/→ switch the range (7D · 30D · 90D · 1Y · 5Y · ALL).",
      "Left of the dashed line a chart is reconstructed from GitHub's lists; right of it real snapshots count.",
      "Tab completes subcommands, sort keys and your repository names.",
      "A change shows as “—” until the history reaches back that far — never as a fake 0.",
    ],
    caveats: [
      "The reconstruction counts today's stargazers: stars that were removed again don't appear in the past part. GitHub lists at most 40,000 per repository.",
      "Views and clones need push access to the repository; without it those cards are left out.",
      "Private repositories need the `repo` scope (OAuth apps have no read-only one) or a fine-grained token with Metadata: read.",
    ],
    related: ["repo", "settings"],
    see_also: "docs/github.md",
  },

  // ── Cleanup / Display / Info ──────────────────────────────────────────
  {
    command: "clean",
    aliases: ["cleanup"],
    category: CAT_SYS,
    version_added: "0.60.0",
    tagline: "Reclaim disk space — cache/log/temp + developer junk, folder picker.",
    tagline_de: "Speicher freimachen — Cache/Log/Temp + Dev-Müll, Ordner-Picker.",
    synopsis: "clean",
    description:
      "A safety-first disk cleaner: a dry-run scan renders as a checkbox list of directories (size + largest files) grouped by category. Tick what to delete, press Enter twice (arm → confirm) to sweep only the checked categories. Strict allowlist, symlinks never followed, deletion is always file-by-file with re-validation. Levels Safe/Standard/Aggressive + developer targets (stale node_modules/target, JetBrains/Xcode leftovers, Docker/brew/pnpm) in Settings → Cleaning. Scan and delete keep running after Esc — reopen with `clean` to review a finished scan, or wait for the Cleaned toast.",
    arguments: [],
    flags: [],
    examples: [
      { input: "clean", result: "Scan → tick categories → Enter twice → space reclaimed." },
      { input: "clean", result: "Space toggles a row; A toggles all; the selected row shows its 3 largest files." },
      { input: "clean", result: "Downloads dupes / old installers are offered but pre-deselected." },
    ],
    tips: [
      "Configure the level + developer roots + per-category toggles in Settings → Cleaning.",
      "Esc mid-scan or mid-delete closes the overlay only — the job finishes in the background (toast when done).",
    ],
    caveats: ["It deletes user files — always dry-runs first and re-validates every path against a strict allowlist before deleting."],
    related: ["stats"],
    see_also: "docs/cleanup.md",
  },
  {
    command: "brightness",
    aliases: ["bri"],
    category: CAT_AV,
    version_added: "0.62.0",
    tagline: "Per-monitor brightness sliders in the preview.",
    tagline_de: "Helligkeits-Slider pro Monitor im Preview.",
    synopsis: "brightness   ·   bri",
    description:
      "Opens a brightness slider per monitor (+ an 'all' master) in the preview pane. macOS/Windows use software gamma dimming (works on the built-in panel AND external/adapter monitors); Linux uses DDC/CI. On EDR-capable Macs the slider runs past 100% into the display's HDR headroom. ↑/↓ pick a monitor, ←/→ adjust ±5, Enter hands the arrows back, Esc exits.",
    arguments: [],
    flags: [],
    examples: [
      { input: "brightness", result: "Sliders for each monitor; arrow keys adjust." },
      { input: "bri", result: "Same thing, shorter." },
      { input: "brightness", result: "On an XDR Mac, push past 100% for extra HDR brightness." },
    ],
    tips: ["Software dimming can only go darker than native — it reduces emitted light, not backlight."],
    caveats: ["Gamma dimming resets to 100% at logout (there's no 'read current backlight')."],
    related: ["sound", "stats"],
  },
  {
    command: "sound",
    aliases: ["audio"],
    category: CAT_AV,
    version_added: "0.80.0",
    tagline: "Audio output picker + a system volume slider.",
    tagline_de: "Audio-Ausgabe-Wähler + System-Lautstärke-Slider.",
    synopsis: "sound   ·   audio",
    description:
      "Opens an audio panel in the preview: a volume slider at the top (←/→ ∓5, or click/drag) and the list of output devices below (↑/↓ select, Enter switches the system default output, Esc exits). Shows directly on typing `sound`/`audio` — Enter only hands it keyboard focus.",
    arguments: [],
    flags: [],
    examples: [
      { input: "sound", result: "Volume slider + output device list." },
      { input: "audio", result: "Same panel (alias)." },
      { input: "sound", result: "Switch output from speakers to headphones." },
    ],
    tips: ["`mute` toggles mute; Shift+↑/↓ in the popup nudges volume without opening the panel."],
    caveats: ["Windows has no cheap volume read-back, so the slider hides there (device switching still works)."],
    related: ["mute", "boom"],
  },
  {
    command: "boom",
    aliases: [],
    category: CAT_AV,
    version_added: "0.84.143",
    tagline: "System-wide audio EQ + presets + volume boost.",
    tagline_de: "Systemweiter Audio-EQ + Presets + Lautstärke-Boost.",
    synopsis: "boom",
    description:
      "An inline audio-enhancement controller: a 10-band graphic EQ, 20 presets, pre-amp, volume boost, and 5 enhancement effects (bass/clarity/fidelity/ambience/night) applied to ALL system audio, with live in/out level meters. macOS installs a small virtual audio driver from the panel (one click); Windows drives Equalizer APO. Battery-aware: the bridge suspends after 60 s of silence.",
    arguments: [],
    flags: [],
    examples: [
      { input: "boom", result: "The EQ/preset panel; toggle on to enhance system audio." },
      { input: "boom", result: "Pick a genre preset, tweak the 10 bands." },
      { input: "boom", result: "Off = audio passes through untouched." },
    ],
    tips: [
      "macOS needs the one-time driver install (button in the panel).",
      "Picking **boom Audio** by hand in the macOS sound menu turns boom ON — the bridge starts and routes to the output you were just on (a manual selection used to be silence).",
    ],
    caveats: ["Distribution needs a signed driver; the bundled one is ad-hoc (loads locally)."],
    related: ["sound", "mute", "disco"],
  },
  {
    command: "hue",
    aliases: [],
    category: CAT_AV,
    version_added: "0.84.40",
    tagline: "Philips Hue lamp controller (local, LAN-only).",
    tagline_de: "Philips-Hue-Lampensteuerung (lokal, nur LAN).",
    synopsis: "hue",
    description:
      "An inline Hue controller in the preview: an 'All lamps' master + a row per lamp (Tab/↑↓ select, ←→ brightness, Enter/Space on/off, 1–8 colour presets). Local-first — all bridge traffic is plain HTTP on the LAN, discovery via SSDP; no Philips cloud. First use pairs by pressing the bridge's link button.",
    arguments: [],
    flags: [],
    examples: [
      { input: "hue", result: "Lamp list; arrow/number keys control brightness + colour." },
      { input: "hue", result: "First run: a connect card → press the bridge button to pair." },
      { input: "hue", result: "1–8 pick colour presets; the selected row auto-centres." },
    ],
    tips: ["`disco` beat-syncs the same lamps to your microphone."],
    caveats: ["Needs a Hue Bridge on your LAN; group commands are rate-limited (~1/s)."],
    related: ["disco", "boom"],
  },
  {
    command: "nospeaker",
    aliases: [],
    category: CAT_AV,
    version_added: "0.279.0",
    tagline: "Play tones, melodies, beats or speech through the MacBook Force Touch trackpad.",
    tagline_de: "Töne, Melodien, Beats oder Sprache über das Force-Touch-Trackpad abspielen.",
    synopsis: "nospeaker [text]",
    description:
      "Drives the MacBook Force Touch trackpad's haptic motor at 100 Hz – 4 kHz via MultitouchSupport so the glass vibrates audibly even when your Mac is muted (inspired by os6/nospeaker). Opens an inline player in the right preview with Start/Stop, short presets (Retro Chime, Sweep, Arpeggio, Haptic Beat) and formant-synthesised trackpad speech.",
    arguments: [
      {
        name: "text",
        required: false,
        description: "Optional phrase pre-filled in the trackpad speech input.",
      },
    ],
    flags: [],
    examples: [
      { input: "nospeaker", result: "Opens the right-side trackpad player with Start/Stop and presets." },
      { input: "nospeaker hello trackpad", result: "Pre-fills the speech box so the trackpad can say it." },
      { input: "nospeaker", result: "Press Space/Enter in the overlay to start or stop any selected preset." },
    ],
    tips: ["Mute your Mac and rest it on a desk — keep your fingers off the glass while playing."],
    caveats: ["macOS only; requires a Force Touch trackpad (MacBook 2015+ or Magic Trackpad 2+)."],
    related: ["sound", "boom"],
  },
  {
    command: "iris",
    aliases: [],
    category: CAT_AV,
    version_added: "0.102.0",
    tagline: "Red screen-edge glow whenever the microphone gets too loud.",
    tagline_de: "Rotes Glimmen an den Bildschirmrändern, sobald das Mikrofon zu laut wird.",
    synopsis: "iris [dB]   ·   iris 0",
    description:
      "Watches the default microphone in the background and lights a field of drifting red blobs around the edges of every screen while the level exceeds your threshold — a peripheral 'you are being loud' signal that needs no glance at a window. The overlays are click-through and never take focus, and no text is drawn, so the machine stays fully usable. Soft, punchy light flares fire along the edges of the screen on an irregular beat over a muted drifting field — strobing attack, shimmering hold, fast progressive fade, in the raspi5 dB-analysis page's warm red-to-amber palette; the middle of the screen always stays clear. Typing a number arms it immediately — no Enter — and editing the number retunes the running session live, marker included. When music plays, a built-in beat detector locks the strobe to the kicks — every monitor flashes on the same beat, harder kicks hit harder; without a detectable beat the impulses fall back to an irregular cadence that tightens with loudness. The threshold is SPL on the disco-controller convention (dBFS + 90), so a value that works on raspi5 means the same here.",
    arguments: [
      {
        name: "dB",
        required: false,
        description:
          "Threshold in SPL (30-100). Omit to toggle using the last saved value; 0 switches monitoring off.",
        default: "55 (the raspi5 warn_thr default)",
      },
    ],
    flags: [],
    examples: [
      { input: "iris 55", result: "Arms at 55 dB the moment you stop typing — no Enter — and shows the live meter." },
      { input: "iris", result: "Toggles: arms with the last threshold, or disarms a running session." },
      { input: "iris 0", result: "Switches monitoring off explicitly." },
      { input: "iris 72,5", result: "Arms at 72.5 dB — a comma decimal works too." },
    ],
    tips: [
      "Edit the number in the search bar to retune live — type `iris 50`, watch the meter, nudge to `iris 55`; every change applies without Enter and the threshold marker follows.",
      "Leaving the panel with Esc does NOT disarm: monitoring keeps running with the popup closed, which is the whole point. Use `iris` again or `iris 0` to stop it.",
      "The threshold is persisted, so a bare `iris` re-arms at the value you last tuned.",
    ],
    caveats: [
      "Monitoring never auto-starts after an app restart — opening the microphone silently at login would be a nasty surprise.",
      "A hysteresis of 2 dB plus a 400 ms minimum hold keeps the vignette from flickering at the threshold, so it stays lit slightly longer than the raw level would suggest.",
      "The vignette may not draw over an app running in native macOS fullscreen.",
    ],
    related: ["sound", "boom", "disco"],
  },
  {
    command: "disco",
    aliases: [],
    category: CAT_AV,
    version_added: "0.84.43",
    tagline: "Beat-sync Hue lamps to the mic — keeps running after close.",
    tagline_de: "Hue-Lampen zum Mikro beat-syncen — läuft nach dem Schließen weiter.",
    synopsis: "disco 1|0",
    description:
      "A mic-driven 'disco': on each confident beat it drives the lamps as a round-robin colour chase. `disco 1` = on, `disco 0` = off, bare `disco` = toggle. Modes rainbow/pulse/strobe + a sensitivity slider. The engine is a persistent singleton, so it keeps running after the popup closes.",
    arguments: [{ name: "1|0", required: false, description: "1 = on, 0 = off; omit to toggle.", default: "(toggle)" }],
    flags: [],
    examples: [
      { input: "disco 1", result: "Lamps start beat-syncing to the microphone." },
      { input: "disco 0", result: "Stops; lamps restored to warm white." },
      { input: "disco", result: "Toggles on/off." },
    ],
    tips: ["It reuses the same BpmAnalyzer as the `bpm` detector; tune sensitivity in the panel."],
    caveats: ["rAF is throttled while the window is hidden, so detection currently pauses while the popup is closed."],
    related: ["hue", "boom"],
  },

  // ── Info & Monitoring ─────────────────────────────────────────────────
  {
    command: "adb",
    aliases: ["android"],
    category: CAT_SYS,
    version_added: "0.119.0",
    tagline: "Control your Android phone — pair by QR, switches, remote, mirroring, apps, APK install.",
    tagline_de: "Android-Handy steuern — per QR koppeln, Schalter, Fernbedienung, Spiegeln, Apps, APK-Installation.",
    synopsis: "adb [koppeln|steuern|fernbedienung|apps|spiegeln|screenshot|aufnahme|installieren|neustart|logcat|dateien|shell|einstellungen|ports|werkbank]",
    description:
      "Five views behind numbered chips (⌘1–⌘5) under one device line. **Gerät** — model, Android version, battery (status, health, temperature, voltage), CPU, RAM and storage bars, Wi-Fi, copyable serial and build; the action bar takes a screenshot (→ Mac clipboard + history), records the screen (→ ~/Downloads), **mirrors** the phone through scrcpy (screen or camera, sound, recording, phone screen off, a single app on its own virtual display, real keyboard) and opens a restart menu (normal, recovery, bootloader — two clicks each). **Steuern** — every switch shows what the phone reports after a change: Wi-Fi, Bluetooth, mobile data, airplane mode, do not disturb, brightness, auto brightness, dark mode, screen timeout, rotation, font size, stay awake on the charger, three volumes, developer options (layout bounds, GPU overdraw, show touches, pointer location, animation speed, demo mode for clean screenshots) and a battery/doze simulation for testing apps with one reset button. **Fernbedienung** — navigation and media keys, D-pad, notifications and quick settings, text (ASCII), a link to open on the phone (a link on the Mac clipboard is offered), tap and swipe. **Apps** — search with version, enable/disable, background restriction, permissions one by one, save the APK with all its splits, clear data, uninstall (also keeping data); drop .apk/.apks/.apkm files or a folder of splits anywhere on the panel to install. **Koppeln** — QR code or six-digit code for wireless debugging, remembered phones, and the older USB → Wi-Fi way. **Werkbank** (`adb logcat`, `adb werkbank`, or the button in the action bar) is a separate window for longer work: **Logcat** streams the phone's logs live with buffers (main, system, crash, events, radio), a minimum level, an app (its process ids are followed), tag, text or `/regex/`, \"crashes only\" (stack traces stay with their exception), search with next/previous, pause, clear and save to Downloads; filters also apply to everything already received. **Dateien** (`adb dateien`) browses the phone: breadcrumbs, quick jumps (storage, DCIM, Download, Pictures, Documents, app data), hidden files on request, keyboard (↑↓, Enter, ⌫, Space marks, ⌘A, F2); download to Downloads, open with the Mac app, upload by button or by dropping files from Finder (a taken name becomes `name 2.ext`, nothing on the phone is overwritten), new folder, rename, delete (two clicks; storage roots are protected), progress with cancel; with root (`su`), folders outside shared storage too. **Shell** (`adb shell`): one session per window (state like `cd` stays), Enter runs, ↑↓ history remembered per phone, quick commands, root if available; a running command cannot be interrupted (no terminal) — restart ends it. **Einstellungen** (`adb einstellungen`): Android's settings in system, secure and global, search over key and value, edit by click (the phone's stored value is read back), new and delete; every change of the session is listed with Undo. **Netz & Ports** (`adb ports`): the phone's addresses, forward (Mac → phone, port or `localabstract:` socket) and reverse (phone → Mac), and the DevTools sockets of Chrome/WebViews with one-click forwarding.",
    arguments: [
      { name: "view or action", required: false, description: "A view (`steuern`, `fernbedienung`, `apps`, `koppeln`) or an action that runs on Enter (`spiegeln`, `screenshot`, `aufnahme`, `installieren`, `neustart`). German and English words work, and so do their beginnings.", default: "Gerät" },
    ],
    flags: [],
    examples: [
      { input: "adb", result: "Device overview with the action bar." },
      { input: "adb koppeln", result: "QR code to pair a phone over Wi-Fi — scan it, done." },
      { input: "adb steuern", result: "Switches with the phone's real state." },
      { input: "adb spiegeln", result: "Mirroring options; starts scrcpy in its own window." },
      { input: "adb installieren", result: "File picker for an APK (or drop it on the popup)." },
      { input: "adb logcat", result: "The Android workbench window with live logs: level, app, tag and text filters, crashes only, search." },
      { input: "adb dateien", result: "The workbench's file browser: folders of the phone, download, open, upload (also by dropping files), new folder, rename, delete." },
      { input: "adb shell", result: "A shell on the phone in the workbench, with history per phone; `adb einstellungen` and `adb ports` open the settings browser and network & ports." },
      { input: "android apps", result: "Same command under its second name." },
    ],
    tips: [
      "No cable needed on Android 11+: `adb koppeln`, scan the QR code under Wireless debugging.",
      "Demo mode gives a clean status bar (12:00, full signal) for store screenshots; the yellow banner resets every simulation at once.",
      "\"Only one app\" in the mirroring card starts the app on its own virtual display — the phone stays usable meanwhile (scrcpy 3+).",
      "Saving an APK pulls every split, so the backup can be installed again by dropping the folder on the panel.",
    ],
    caveats: [
      "Needs the adb binary (brew install android-platform-tools); mirroring needs scrcpy (brew install scrcpy) — both show an install hint when missing.",
      "`input text` can only deliver ASCII — umlauts/emoji are rejected with a hint, not silently garbled.",
      "Battery and doze simulation stay active until reset — the panel shows a banner while one is on.",
    ],
    related: ["stats", "btsniff"],
    see_also: "docs/adb.md",
  },
  {
    command: "repo",
    aliases: ["export"],
    category: CAT_INFO,
    version_added: "0.123.0",
    tagline: "Git repo stats + clone — paste a GitHub URL, get ranges, heatmap, hotspots, bus factor.",
    tagline_de: "Git-Repo-Statistik + Klonen — GitHub-URL einfügen: Zeiträume, Heatmap, Hotspots, Bus-Faktor.",
    synopsis: "repo [url|pfad]   ·   export [url|pfad]",
    description:
      "Analyses a git repository's history and shows it in the preview, oriented on the repo2viz project: KPI tiles (commits, contributors, active days, longest streak, lines added/removed), a month-activity sparkline, weekday and hour-of-day charts, commit-category bars (conventional commits), and the most-active files, file types and contributors. Give a GitHub URL (read-only bare clone), a local path, or nothing — then it uses the folder selected in Finder if it's a git repo. A bare GitHub repo URL typed or pasted into the search bar gets its own **Repo analysieren** row — no `repo` keyword needed (issue/PR links are ignored); a clip containing one shows the same button in its preview. Chips switch between **30 T / 90 T / 180 T / 1 J / Gesamt** instantly — ranges count back from the newest commit, not from today. At the very top, **Aktivität 24 h / 7 Tage** shows commits, lines, files, contributors and tags for the last 24 hours and 7 days (plus pushes, PRs and issues from the GitHub API for GitHub repos), each compared with the period before. Right under them, **Code-Änderungen** shows lines added / removed / net with a per-step bar chart; the time steps follow the range (days for 30 T, weeks for 90/180 T, months for 1 J / Gesamt). Extra cards: weekday × hour **heatmap**, a GitHub-style **contribution calendar** (1 J / Gesamt), **hotspots** (often changed, ≤ 2 authors), **bus factor** overall and per top-level folder, and **co-change** pairs. **⌘K** clones the repo into the clone folder (Settings → Repositories); an occupied name becomes `name (2)`, `name (3)` … — nothing is overwritten. ⌘E / ⌘P export the selected range as HTML / PDF to ~/Downloads without re-cloning.",
    arguments: [
      { name: "url|pfad", required: false, description: "A git URL or local path. Omit to analyse the Finder-selected .git folder.", default: "Finder selection" },
    ],
    flags: [],
    examples: [
      { input: "repo https://github.com/pepperonas/inspector-rust", result: "Clones read-only and shows the activity stats." },
      { input: "repo", result: "Analyses the folder selected in Finder (if it's a git repo)." },
      { input: "export https://github.com/user/projekt", result: "Writes user-projekt-activity.html to ~/Downloads." },
      { input: "https://github.com/pepperonas/repo2viz", result: "Repo row without any keyword — Enter analyses it." },
      { input: "repo https://github.com/o/r  → ⌘K", result: "Clones into ~/claude/r (or r (2) when taken) and reveals it." },
    ],
    tips: [
      "In the panel, ⌘E / ⌘P export the selected range as HTML / PDF; ⌘K clones the repo.",
      "Private repos work when `gh auth login` is done, or with a token in Settings → Repositories (stored encrypted on this Mac, never on a command line).",
      "Pushes count all branches, the git numbers only the main branch; the Events API returns at most 300 events (then the count reads ≥ n) and reports pushes with a delay of up to a few hours.",
      "Local repos are analysed in place (no clone) — instant for your own projects.",
      "Churn = lines added + removed; the hotspots are ranked by how often a file changed.",
    ],
    caveats: [
      "A GitHub URL is cloned once into a cache (max. 5 repos / 2 GB) — the next analysis only needs a `git fetch`; the first one of a very large repo takes a while.",
      "Needs git on PATH.",
    ],
    related: ["loc", "disk"],
    see_also: "docs/repo.md",
  },
  {
    command: "clown",
    aliases: [],
    category: CAT_FUN,
    version_added: "0.132.0",
    tagline: "tExT sO sChReIbEn — a gallery of silly text styles.",
    tagline_de: "TeXt sO sChrEibEn — Galerie alberner Textstile.",
    synopsis: "clown [text] [@style]",
    description:
      "Turns text into something sillier and lists EVERY style at once, each row showing your text already transformed — pick with the arrow keys, Enter pastes it. Styles: **Clown** (alternating case + occasional leet, the default), **Mock**, **Leet**, **Vaporwave** (fullwidth), **Double-struck**, **Fett**, **Schreibschrift**, **Kapitälchen**, **Kopfüber**, **Durchgestrichen**, **Klatschen** (👏 between words) and **Gesperrt**. Without an argument it takes the current clipboard text, so you don't have to retype a long passage. Every transform is deterministic — the same text always gives the same result, so the preview never flickers while you type.",
    arguments: [
      { name: "text", required: false, description: "The text to mangle. Omitted → the clipboard's text.", default: "clipboard" },
      { name: "@style", required: false, description: "Jump straight to one style, e.g. `@leet` — it floats to the top of the list.", default: "all styles" },
    ],
    flags: [],
    examples: [
      { input: "clown so schreiben kann", result: "sO sChrEibEn K4nN — plus every other style below it." },
      { input: "clown", result: "Takes the clipboard text and shows it in all styles." },
      { input: "clown hallo @upside", result: "ollɐɥ — the upside-down style first." },
    ],
    tips: [
      "Bare `clown` reads the clipboard — copy a paragraph, then just type `clown`.",
      "The list shows your text already transformed, so you pick by looking, not by guessing.",
    ],
    caveats: [
      "The Unicode styles (double-struck, script, small caps, …) are look-alike letters, not formatting: screen readers announce them character by character, some apps and fonts show boxes instead, and search/autocorrect no longer recognise the words. Fine for chats and toots — not for anything that matters.",
      "Small caps have no glyph for `q` and `x`, so those two stay plain; upside-down leaves unmapped characters as they are.",
    ],
    related: ["figlet", "faker"],
  },
  {
    command: "rickroll",
    aliases: [],
    category: CAT_FUN,
    version_added: "0.122.0",
    tagline: "You know the rules — and so do I.",
    tagline_de: "Du kennst die Regeln — und ich auch.",
    synopsis: "rickroll",
    description:
      "Plays Rick Astley's \"Never Gonna Give You Up\" — with sound — right in the preview column (from a BUNDLED, heavily compressed clip — 480p: zero network, and no YouTube-embed failures (the iframe died in the webview with Error 153). A scrolling lyric marquee runs beneath it; native player controls, a restart button and an open-in-browser fallback round it out.",
    arguments: [],
    flags: [],
    examples: [
      { input: "rickroll", result: "The video autoplays (with sound) in the preview." },
      { input: "rickroll → ↻ Nochmal", result: "Restarts the clip from the top." },
      { input: "rickroll → Browser", result: "Opens the video on YouTube instead." },
    ],
    tips: [
      "No sound? Some webviews block autoplay-with-sound — hit \"Im Browser abspielen\".",
      "\"↻ Nochmal\" reloads the clip from the top.",
    ],
    caveats: ["Needs a network connection — the video streams from YouTube."],
    related: [],
  },
  {
    command: "alias",
    aliases: [],
    category: CAT_SYS,
    version_added: "0.127.0",
    tagline: "Guided shell-alias builder — per-OS one-liners + direct create.",
    tagline_de: "Shell-Alias geführt anlegen — Befehl je OS + direkt anlegen.",
    synopsis: "alias [name]",
    description:
      "Opens a guided alias builder in the preview: enter the terminal command and the alias name, and the panel shows the exact one-liner that creates it on each OS — macOS (zsh, ~/.zshrc), Linux (bash, ~/.bashrc) and Windows (PowerShell $PROFILE). **It writes a shell FUNCTION instead of an alias when the command needs one, and says why:** a `cd` followed by another command becomes a subshell function, because as an alias it would leave YOUR shell sitting in that directory afterwards; a command reading `$1`/`$@` becomes one too, because an alias cannot receive arguments at all (the shell appends what you typed). A bare `cd` stays an alias — that one is supposed to move you. Every row has a copy button; the current OS's row has an extra create button that appends the alias to your shell config directly. Below the builder, the aliases already defined in your rc file are listed — searchable, alphabetical — with edit (fills the builder; the button flips to update) and delete. Quoting is handled for you — commands containing quotes survive verbatim.",
    arguments: [
      { name: "name", required: false, description: "Pre-fills the alias-name field.", default: "—" },
    ],
    flags: [],
    examples: [
      { input: "alias", result: "Opens the builder with empty fields." },
      { input: "alias gs", result: "Builder with the alias name pre-filled as gs." },
      { input: "alias kgc", result: "Type `git gc --aggressive` as the command → per-OS create one-liners." },
    ],
    tips: [
      "The create button writes to THIS machine's shell config (~/.zshrc here); copy the other rows for your other machines.",
      "A new alias applies in the next terminal — or after `source ~/.zshrc`.",
      "Editing an existing alias: click its pencil in the list — the create button becomes an update.",
      "Functions are listed, edited and deleted exactly like aliases; the editor shows the command you typed, not the subshell wrapper.",
      "Editing re-decides the form: adding a command after a `cd` turns the alias into a function, removing it turns it back.",
    ],
    caveats: [
      "Fish is refused honestly (different alias syntax) — the panel's zsh/bash lines don't apply there.",
      "Windows always creates a PowerShell *function* (Set-Alias can't carry arguments); for the `cd` case it uses Push-Location/Pop-Location, because a PS function runs in the caller's scope and would otherwise strand your prompt. Runtime-unverified per house convention.",
      "A definition is written on ONE line — that is what lets it be replaced and deleted in place; multi-line function bodies are not supported.",
    ],
    related: ["terminal", "touch"],
  },
  {
    command: "nosleep",
    aliases: [],
    category: CAT_SYS,
    version_added: "0.124.0",
    tagline: "Keep the Mac awake on AC — persistently (pmset profile).",
    tagline_de: "Mac am Netzteil dauerhaft wachhalten (pmset-Profil).",
    synopsis: "nosleep [on|off]",
    description:
      "Toggles the PERSISTENT AC idle-sleep profile: `pmset -c sleep 0` so the Mac never idle-sleeps on wall power, surviving reboots until you turn it off. The write goes through one admin prompt (no terminal sudo). The panel shows the live AC + battery sleep timeouts and a switch; `nosleep on` / `nosleep off` act straight away. Turning it off restores the timeout it overwrote. Different from `wakelock dark`, which is a session-only assertion that ends on the next reboot; nosleep changes the stored profile. Only the SYSTEM sleep on AC is locked — the display still sleeps normally.",
    arguments: [
      { name: "on|off", required: false, description: "on = never sleep on AC; off = restore the previous timeout. Omit to open the panel.", default: "panel" },
    ],
    flags: [],
    examples: [
      { input: "nosleep", result: "Opens the panel with the live AC/battery profile + a switch." },
      { input: "nosleep on", result: "pmset -c sleep 0 (admin prompt) — never idle-sleep on AC." },
      { input: "nosleep off", result: "Restores the previous AC sleep timeout." },
    ],
    tips: [
      "For just this session without admin rights, use `wakelock dark` instead.",
      "The footer shows \"Mac awake\" while this is active; its tooltip names the power settings as the cause.",
      "Only system sleep is locked — your display still sleeps on its own timer.",
    ],
    caveats: [
      "macOS only; writes the stored pmset profile and needs an admin prompt.",
      "`off` restores the timeout IR overwrote, or 1 minute if none was remembered.",
    ],
    related: ["wakelock", "stats"],
  },
  {
    command: "cheatsheet",
    aliases: ["spickzettel"],
    category: CAT_INFO,
    version_added: "0.277.0",
    tagline: "Every binding on one page — searchable, printable, portable.",
    tagline_de: "Alle Zuordnungen auf einer Seite — durchsuchbar, druckbar, mitnehmbar.",
    synopsis: "cheatsheet [search]",
    description:
      "Lists every binding of the app in the preview: touchpad gestures, keyboard rules, mouse rules, modifier keys (double taps, hyper key, moving windows) and Logitech buttons — each as trigger, action and where it applies; switched-off ones are dimmed. Words after the keyword filter the list. **PDF** prints the shown rows as a cheat sheet; **Export** saves all bindings as one file in Downloads, **Import** reads such a file (from another Mac) and replaces the parts it carries — everything is checked first, and scripts in it stay unapproved until you read them here.",
    arguments: [{ name: "search", required: false, description: "Words that every shown row must contain (trigger, action, app or group)." }],
    flags: [],
    examples: [
      { input: "spickzettel", result: "Every binding, grouped." },
      { input: "cheatsheet safari", result: "Only the bindings that apply in Safari (or name it)." },
      { input: "spickzettel maus", result: "The mouse rules and Logitech buttons." },
    ],
    tips: [
      "Export on one Mac, import on another — the Logitech buttons stay per Mac (they belong to the mouse that is connected).",
      "The PDF takes the filtered list, so a cheat sheet for one app is one search away.",
    ],
    caveats: ["An import replaces the gestures, keyboard rules, mouse rules and modifier keys of this Mac with the file's — export first if you may want them back."],
    related: ["gestures", "logi"],
  },
  {
    command: "clock",
    aliases: [],
    category: CAT_INFO,
    version_added: "0.121.0",
    tagline: "World clock — live times for the world's major cities.",
    tagline_de: "Weltzeituhr — Live-Zeiten der wichtigsten Städte.",
    synopsis: "clock",
    description:
      "A live world clock in the preview: a card per timezone with the current time (seconds ticking), the local date, a ±1-day chip when it's another calendar day there, the UTC offset, and a sun/moon wash for day vs night. Ships with a spread of major capitals; add any city via the autocomplete search (matches city, country or IANA timezone id) and remove one with the × on its card. Times come from the operating system's timezone database, so daylight-saving is always correct. Your set of clocks is saved and restored across sessions.",
    arguments: [],
    flags: [],
    examples: [
      { input: "clock", result: "The world-clock grid; type a city to add one." },
      { input: "clock → \"tokio\"", result: "Autocomplete → Enter adds Tokyo." },
      { input: "clock → \"pacific/auckland\"", result: "Any IANA zone works by typing its id." },
    ],
    tips: [
      "Type a country (\"japan\") or a raw timezone id (\"asia/dubai\") — not just city names.",
      "The ±1-day chip and UTC offset make scheduling across zones a glance, not mental math.",
      "Your clocks persist — the set you build is there next time.",
    ],
    caveats: [
      "Offsets and DST come from the OS timezone database; a very outdated macOS could lag a recent DST rule change.",
    ],
    related: ["calendar", "weather"],
  },
  {
    command: "meeting",
    aliases: ["mitschrift"],
    category: CAT_AV,
    version_added: "0.233.0",
    tagline: "Live transcription of microphone and system audio, with a ticker and crash-safe transcripts.",
    tagline_de: "Live-Transkription von Mikrofon und Systemton, mit Laufband und absturzsicheren Transkripten.",
    synopsis: "meeting   ·   mitschrift",
    description:
      "Transcribes **you** (microphone, `MIC`) and **the other side** (everything this Mac plays, `SYS`) at the same time, locally with Whisper large-v3-turbo on the GPU — nothing leaves the Mac. Every line is labelled with its source and written at once to `~/Documents/Transkripte/<date_time>/`: `transkript.txt` (`[19:45:12] MIC: …`), `transkript.jsonl` (times, source, language, confidence) and `session.json`; each line is synced to disk, so a crash or `kill -9` loses at most the sentence being spoken, and the next start reports the session as interrupted. A thin ticker at the top or bottom of the screen shows the text as it is spoken (grey while unsure, white once final) on every Space and over full-screen apps, and never takes a click. The language is detected per sentence, German or English. With speakers instead of headphones the microphone hears the other side too; those echo lines are dropped. Runs in the background: the popup can close, the tray icon turns red while recording.",
    arguments: [],
    flags: [],
    examples: [
      { input: "meeting", result: "Status, sources and past sessions; Enter starts." },
      { input: "meeting → Enter (running)", result: "Stops; the transcript folder stays." },
      { input: "⌃⇧⌥L", result: "Start or stop from anywhere, a toast confirms it." },
      { input: "⌃⇧⌥K", result: "Show or hide the ticker without stopping." },
    ],
    tips: [
      "The first start downloads the speech model once (574 MB); it is checked against its SHA-256.",
      "Switch either source off in the panel or the tray — e.g. only the system audio of a video.",
      "Raw audio of each sentence is kept (Settings, default 7 days) so it can be transcribed again.",
    ],
    caveats: [
      "Apple Silicon Macs only (Whisper runs on the GPU).",
      "macOS asks once for microphone and \u201csystem audio recording\u201d access.",
      "Speech detection, not speaker recognition: several people on one source share its label.",
    ],
    related: ["transcribe", "record"],
  },
  {
    command: "convert",
    aliases: ["cv"],
    category: CAT_PROD,
    version_added: "0.186.0",
    tagline: "Units and currencies — `cv 165 mph` lists every speed unit live, with unit autocomplete.",
    tagline_de: "Einheiten & Währungen — `cv 165 mph` zeigt alle Geschwindigkeiten live, mit Einheiten-Autocomplete.",
    synopsis: "cv [wert] [einheit] [in|to|nach ziel]   ·   convert …",
    description:
      "Converts while you type. `cv 165 mph` shows the whole category in the preview — km/h, m/s, knots, ft/s — with the typed value highlighted; add a target (`in kmh`, `to kn`, `nach mph`, `->`, `=`) and that row is highlighted and pasted by Enter. **Fourteen categories:** length, area, volume, mass, temperature, speed, time, data (SI **and** binary: GB vs GiB), energy, power, pressure, fuel consumption (L/100 km ↔ km/L ↔ mpg, reciprocal), angle and **currency** — ECB reference rates for ~30 currencies plus Bitcoin and Ether. While the unit is unfinished the list offers completions with a live sample (`cv 165 mp` → mph · Geschwindigkeit · 265,5 km/h), Tab fills. Bare `cv` opens a category browser: pick a category, type a value, choose a unit — the controls write back into the search bar, so the query is always the full state. Values accept both decimal conventions (`2,5` / `1.234,5` / `1,234.5`), arithmetic (`cv 2*60 km`) and currency symbols (`cv 20€`, `cv $5`).",
    arguments: [
      { name: "wert", required: false, description: "Number or arithmetic expression; omitted = 1.", default: "1" },
      { name: "einheit", required: false, description: "Source unit — id, symbol or name (`mph`, `km/h`, `knoten`, `°F`, `€`, `bitcoin`). Omit for the category browser." },
      { name: "ziel", required: false, description: "Target unit of the same category after `in`/`to`/`nach`/`->`/`=`; Enter pastes that value." },
    ],
    flags: [],
    examples: [
      { input: "cv 165 mph", result: "Every speed unit: 265,5418 km/h · 73,7616 m/s · 143,3811 kn …" },
      { input: "cv 20 usd in eur", result: "Today's ECB rate; Enter pastes the euro amount." },
      { input: "cv 72 f", result: "22,22 °C · 295,37 K — temperature is affine, not a factor." },
      { input: "cv 5 l/100km in mpg", result: "47,04 mpg (US) — consumption converts reciprocally." },
      { input: "cv", result: "Category browser with its own value + unit controls." },
    ],
    tips: [
      "`cv 165 m` is already metres, but the list still offers the longer units starting with m (mi, mm, mph …) — keep typing or Tab one in.",
      "`in` only becomes the target keyword once a complete value + unit precede it: `cv 5 in` is five inches, `cv 5 in in cm` converts them.",
      "In the preview: ←/→ switch category, ↑/↓ pick a row, Enter copies it (a plain `265.54176`, readable by spreadsheets); click a row to copy it too.",
      "Rates are cached (ECB 6 h, crypto 10 min) and still shown offline with their date — the ↻ button refetches.",
    ],
    caveats: [
      "ECB rates are reference rates published on working days around 16:00 CET — not a bank's buy/sell price. Crypto prices move by the minute. Not financial advice.",
      "US and imperial volumes differ (gal vs gal (UK), pt vs pt (UK)); the plain spellings mean US.",
      "Only the rate URLs are fetched (frankfurter.dev, api.coingecko.com); the amount you convert never leaves the machine.",
    ],
    related: ["bruno", "qr", "calendar"],
    see_also: "docs/convert.md",
  },
  {
    command: "disk",
    aliases: ["daisy"],
    category: CAT_INFO,
    version_added: "0.120.0",
    tagline: "DaisyDisk-style disk usage — a sunburst of what's eating your space.",
    tagline_de: "Speicher-Analyse à la DaisyDisk — Sunburst, was den Platz frisst.",
    synopsis: "disk [pfad]   ·   daisy [pfad]",
    description:
      "Scans a folder and draws its disk usage as a concentric sunburst (like the DaisyDisk app): each ring is a directory level, each segment a folder/file sized by the space it actually occupies on disk. The centre hub shows the hovered item's size + share; a volume bar shows free space and how much of the whole disk this folder accounts for. A **path bar** always names the folder on screen and every segment of it is clickable, so you can browse the whole disk without retyping — click a ring segment to zoom in, `⌫` or Esc to walk back out, past the folder you started in. A largest-files list sits below. **Deleting is DaisyDisk's collector, keyboard-first:** Space (or ＋) collects the selected row — folders and files alike, across folders — a bar shows the running total, and `⌘⌫` moves the whole collection to the Trash, two-stage (the first press arms and says so, the second commits). With nothing collected, `⌘⌫` acts on the selected row directly. The view is pruned in place and you stay exactly where you were — no re-scan, no jump back to the root. Bare `disk` scans the folder **selected in Finder**, else your home folder; `disk <pfad>` an explicit folder; `disk /` the whole volume (then free space shows too). On-disk size (allocated blocks), symlinks not followed, stays on one filesystem.",
    arguments: [
      { name: "pfad", required: false, description: "Folder to scan. Omit to use the Finder selection, else the home folder; `/` for the whole volume.", default: "Finder selection, else home" },
    ],
    flags: [],
    examples: [
      { input: "disk", result: "Sunburst of the folder selected in Finder — or your home folder." },
      { input: "disk /", result: "The whole boot volume, free space included." },
      { input: "daisy ~/Downloads", result: "Same view (alias) for a specific folder." },
    ],
    tips: [
      "Click a ring segment to zoom into that folder; `⌘↑` (or Esc) walks back out — past the scan root, so you can browse anywhere.",
      "**The list under the chart is the way into small folders.** The sunburst is area-proportional, so a 2 MB `src` next to a 20 GB `target` is a sub-pixel sliver you cannot click — the list has every child regardless of size (`↑↓` select, Enter opens).",
      "The path bar shows exactly which folder you are looking at; click any segment of it to jump straight there.",
      "**Deleting:** `⌘⏎` collects the selected row (folders and files, across folders), the bar shows the total, `⌘⌫` trashes the collection — press it once to arm, again to commit; Esc cancels. With an empty collector `⌘⌫` trashes the selected row alone. `⌫` alone still goes up a level.",
      "**Right-click a ring segment** for a context menu that names the exact folder/file and moves it to the Trash in one click — Finder's secondary-click, for when you don't want the collector. Esc or a click outside closes it.",
      "Every ＋ elsewhere (the hovered segment's detail row, the largest-files list) only COLLECTS — the sole thing that actually trashes is the collector's button or `⌘⌫`, so a stray click can never delete.",
      "After a delete the chart and list update in place and you stay in the same folder — the bytes now live in the Trash, so the folder's numbers drop while the volume's free space does not.",
      "Sizes are on-disk (allocated blocks), so they match what the volume readout says — not apparent size.",
    ],
    caveats: [
      "A full home/volume scan walks 10⁵–10⁶ files — it takes a few seconds (a live count shows progress).",
      "Scanning protected system paths under `/` may need Full Disk Access in System Settings; unreadable folders are skipped, never fatal.",
      "The chart is bounded (top folders per ring, ~5 rings) so it stays legible — the largest-files list is computed over everything.",
      "A folder far smaller than its siblings gets no visible arc at all. That is honest, not a bug — the chart shows proportion; use the list below it to get in.",
      "Trashing is the only way to delete here — everything goes to the Trash (recoverable) and disk space is freed only when you empty it. There is deliberately no permanent delete; that belongs to `clean` with its allowlist, not to a free file browser.",
      "An empty folder shows a plain \"empty\" state, not a chart. `disk /home` is special-cased: macOS's `/home` is an empty `autofs` mount, so it auto-opens your real home folder (`~`) instead.",
      "A folder you can't read (macOS: missing Full Disk Access) shows a \"Kein Zugriff\" card with a one-click **Full Disk Access öffnen** button — it isn't empty, the app just can't see into it.",
    ],
    related: ["loc", "stats"],
    see_also: "docs/disk.md",
  },
    {
    command: "pagespeed",
    aliases: [],
    category: CAT_INFO,
    version_added: "0.142.0",
    tagline: "Google PageSpeed Insights for a URL — desktop and mobile, side by side.",
    tagline_de: "Google PageSpeed Insights für eine URL — Desktop und Mobil nebeneinander.",
    synopsis: "pagespeed <url>",
    description:
      "Runs Google's PageSpeed Insights (Lighthouse) against a URL and shows the four category scores — Performance, Accessibility, Best Practices, SEO — plus the key metrics (FCP, LCP, TBT, CLS, Speed Index). **Both strategies are fetched, in parallel, and shown together**: a page is routinely fine on desktop and poor on mobile, and seeing only one half invites the wrong conclusion. The report exports as HTML or PDF — again with desktop AND mobile in one document. Scores follow Lighthouse's own bands (90–100 good, 50–89 needs improvement, 0–49 poor).\n\nAn **API key** is optional but effectively necessary: without one you share a small anonymous daily quota with everybody else. Set it in Settings → PageSpeed.",
    arguments: [
      { name: "url", required: true, description: "The page to analyse. A bare host is fine — `celox.io` becomes `https://celox.io`." },
    ],
    flags: [],
    examples: [
      { input: "pagespeed celox.io", result: "Desktop and mobile scores for https://celox.io." },
      { input: "pagespeed https://example.com/preise", result: "Analyses that exact page, not the domain root." },
      { input: "pagespeed localhost:3000", result: "Works for a dev server — if Google can reach it (it usually cannot)." },
    ],
    tips: [
      "Export puts **both** views in one HTML or PDF — that is the document you send a client.",
      "`⌘R` re-measures, `↑↓` scroll, Esc closes.",
      "The key goes in Settings → PageSpeed and never leaves the machine except as the API request's `key` parameter.",
    ],
    caveats: [
      "Two cold Lighthouse runs take 10–40 s each — they run in parallel, but this is not instant.",
      "**Without an API key the shared quota runs out quickly** ('Quota exceeded'). With a key, mind that Google keys can carry an **IP restriction** — such a key works only from the allowed address and reports exactly that.",
      "Google measures from its own infrastructure, so the page has to be publicly reachable; a local or intranet URL will usually fail.",
    ],
    related: ["loc", "repo"],
    see_also: "docs/pagespeed.md",
  },
{
    command: "loc",
    aliases: [],
    category: CAT_INFO,
    version_added: "0.117.0",
    tagline: "Lines-of-code statistics for the Finder selection — per language, with charts.",
    tagline_de: "Lines-of-Code-Statistik für die Finder-Auswahl — pro Sprache, mit Charts.",
    synopsis: "loc [pfad]",
    description:
      "Counts lines of code with tokei (~200 languages, real per-language syntax knowledge — block comments, strings, nested comments, embedded languages). Bare `loc` counts the folder(s) selected in Finder; `loc <pfad>` an explicit path. The preview shows totals (files / lines / code / comments / blanks), a stacked language bar, a donut chart of language shares, and a per-language table. Comments INCLUDE documentation (doc comments, Python docstrings). By default `.gitignore` is respected (inside git repos) and hidden files are skipped — a toggle counts everything, node_modules included.",
    arguments: [
      { name: "pfad", required: false, description: "Explicit folder/file to count. Omit it to use the live Finder selection (macOS).", default: "Finder selection" },
    ],
    flags: [],
    examples: [
      { input: "loc", result: "Counts the folder selected in Finder — language table + charts in the preview." },
      { input: "loc ~/claude/inspector-rust", result: "Counts an explicit path, no Finder needed." },
      { input: "loc src", result: "Relative paths resolve against the app's working dir — prefer absolute paths." },
    ],
    tips: [
      "Export als HTML, PDF oder PNG über die drei Knöpfe — die Datei landet in `~/Downloads` und wird im Finder gezeigt (Gestaltung: `docs/reports.md`).",
      "Der Pfad über der Statistik ist klickbar, und die Unterordner-Reihe darunter zählt einen Ordner tiefer — `⌘↑` geht wieder hoch.",
      "⌘R re-counts (e.g. after edits); the checkbox at the bottom includes ignored + hidden files.",
      "A folder's .gitignore only filters inside a git repo — a plain folder with a .gitignore counts everything.",
    ],
    caveats: [
      "Bare `loc` needs the Finder Automation permission (like Ctrl+Shift+F); `loc <pfad>` works without it.",
      "A separate docs-vs-comments split is not reliably possible across languages — documentation counts as comments (same as IntelliJ's Statistic plugin).",
    ],
    related: ["stats", "uptime"],
  },
  {
    command: "stats",
    aliases: [],
    category: CAT_INFO,
    version_added: "0.84.59",
    tagline: "Live system dashboard — overview, CPU per core, memory pressure, top apps, sensors, disks, net + history.",
    tagline_de: "Live-System-Dashboard — Übersicht, CPU je Kern, Speicherdruck, größte Verbraucher, Sensoren, Disks, Netz + Verlauf.",
    synopsis: "stats",
    description:
      "A read-only, auto-refreshing dashboard in the preview. On top, four tiles (CPU, memory, network, power) each with the last minute as a small curve; a click jumps to the card. **CPU**: user/system/idle split, every core with its load, performance and efficiency cores apart on Apple Silicon, the load in words, and the five apps using the most CPU. **Memory**: pressure as Normal/Raised/Critical, a stacked bar (wired, in use, compressed, cache, free), swap with its direction and rate, and the five apps using the most memory. Then battery & watts, temperatures by part of the machine (processor, graphics, battery, SSD, board — open a group for its single sensors), fans, volumes with read/write rate, network per interface with its address, host. Cards fold with a click on their header and stay folded. A Live/History toggle plots the last 1h/6h/24h/7d per metric (a background collector samples every 60 s). Numbers follow the app language.",
    arguments: [],
    flags: [],
    examples: [
      { input: "stats", result: "The live dashboard: readings every 1.5 s, the app lists every 3 s." },
      { input: "stats", result: "Press Enter, then `⌘2` (Ctrl+2 elsewhere) to jump to the memory card." },
      { input: "stats", result: "Toggle to History for per-metric line charts." },
    ],
    tips: [
      "After Enter: `↑`/`↓` scroll, `⌘1`…`⌘9` (Ctrl elsewhere) jump to a card — the number is shown next to each card title.",
      "CPU per app is in percent of one core, like Activity Monitor: 200 % is two full cores. Helper processes count towards their app.",
      "Sources degrade gracefully — missing sensors and their whole empty sections are omitted, never faked.",
    ],
    caveats: [
      "Fan RPM: macOS SMC / Linux hwmon only; Windows has no rootless fan API.",
      "The app lists show your own processes; system processes of other users are not readable without root. Memory pressure, the memory classes, core kinds and the user/system split are macOS only.",
    ],
    related: ["uptime", "clean", "snitch"],
  },
  {
    command: "gestures",
    aliases: ["gesten"],
    category: CAT_SYS,
    version_added: "0.190.0",
    tagline: "Gesture guard: live trackpad, thresholds per device, last decisions, calibration, recordings.",
    tagline_de: "Gesten-Schutz: Live-Trackpad, Schwellen je Gerät, letzte Entscheidungen, Kalibrierung, Aufnahmen.",
    synopsis: "gestures [on|off|calibrate|record]",
    description:
      "Shows how Inspector Rust's own trackpad gestures are filtered. The top half draws the trackpad live: every contact as an ellipse, coloured by how the guard classifies it (finger, thumb, palm, not yet decided), contacts that landed in an edge zone dashed, the edge zones themselves shaded. A badge says when a recent key press blocks volume and mute. Below are the sliders for the guard's thresholds — edge zones per device profile (built-in or external trackpad), palm size, thumb ratio, the typing windows, the cooldown — saved as you drag and applied to the running capture without a restart. The log lists the last 20 decisions: what was recognised, whether it fired, and if not, which level stopped it. `gestures on`/`off` switches the gestures themselves. `gestures calibrate` runs a guided measurement of about 20 seconds — palms resting as when typing, then the thumb alone, then three-finger taps and swipes — and proposes palm and thumb thresholds for this trackpad; they are only saved when you confirm. `gestures record` saves the next 30 seconds of raw touch data, and the hotkey ⌃⇧⌥G (rebindable) saves the last 3 seconds as an \"unintended\" report when a gesture fired by itself. Recordings hold touch data and the times of key presses, never which key; they stay in the app data folder and are listed, replayed and deleted in the panel. The view only polls while the panel is open.",
    arguments: [
      {
        name: "on|off|calibrate|record",
        required: false,
        description:
          "on/off switch the touchpad gestures (Enter). calibrate starts the guided calibration, record a 30-second recording. Without an argument the panel opens.",
      },
    ],
    flags: [],
    examples: [
      { input: "gestures", result: "Opens the panel: live trackpad, sliders, decision log." },
      { input: "gestures off", result: "Enter switches the touchpad gestures off." },
      { input: "gesten on", result: "German alias — switches them back on." },
      { input: "gestures calibrate", result: "Enter: 3-second countdown, three 6-second steps, then a proposal to confirm." },
      { input: "gestures record", result: "Enter: records the next 30 seconds; the file appears in the panel's list." },
    ],
    tips: [
      "Put your palm on the pad while the panel is open: it turns red and stops counting as a finger.",
      "Something fired by itself? Press ⌃⇧⌥G right away: the last 3 seconds are saved as an \"unintended\" report, together with what fired.",
      "Calibrate on each trackpad you use — palm and thumb sizes differ between a MacBook and a Magic Trackpad.",
    ],
    caveats: [
      "The live trackpad view, calibration and recording work on macOS and Windows (Precision Touchpad). On Linux libinput hands over finished gestures, not contacts — the panel shows the sliders and the log.",
      "Calibration proposes palm and thumb thresholds only; when two classes overlap on your trackpad it keeps the value and says why instead of guessing.",
    ],
    related: ["settings"],
  },
  {
    command: "lumen",
    aliases: [],
    category: CAT_INFO,
    version_added: "0.175.0",
    tagline: "Live ambient-light reading in lux, when the device exposes a sensor.",
    tagline_de: "Live-Umgebungshelligkeit in Lux, sofern das Gerät einen Sensor bereitstellt.",
    synopsis: "lumen",
    description:
      "Shows the device's ambient-light sensor live in the preview. The large lux value, lighting-condition label and logarithmic colour meter update several times per second, so both dark rooms and daylight remain readable on one scale. The panel appears as soon as the complete command is typed and stops polling when it closes.",
    arguments: [],
    flags: [],
    examples: [
      { input: "lumen", result: "Shows the current ambient illuminance in lux." },
      { input: "lumen", result: "Cover the sensor to watch the live value fall." },
      { input: "lumen?", result: "Shows this help without starting the live panel." },
    ],
    tips: [
      "The meter is logarithmic: a move from 5 to 50 lx remains as visible as a move from 500 to 5,000 lx.",
    ],
    caveats: [
      "Sensor availability depends on the hardware and OS. Unsupported devices show an explicit unavailable state instead of inventing a value.",
      "The reading describes light arriving at the device sensor, not display brightness or a calibrated photographic exposure meter.",
    ],
    related: ["brightness", "stats"],
  },
  {
    command: "tokens",
    aliases: [],
    category: CAT_INFO,
    version_added: "0.101.0",
    tagline: "Claude Code token usage — cost, projects, sessions & models.",
    tagline_de: "Claude-Code-Tokenverbrauch — Kosten, Projekte, Sessions & Modelle.",
    synopsis: "tokens",
    description:
      "Shows your Claude Code usage from the local Token Tracker dashboard (port 5010) in the preview: totals & API-equivalent cost, projects/sessions, and model breakdown. Opens on Today (fast parallel fetch); period chips Today / 7d / 30d / All; sessions load only when that list is opened; toggle cache tokens on/off. Needs the Token Tracker running — otherwise a start-hint card is shown. ↑/↓ scroll, R refresh, Esc exits.",
    arguments: [],
    flags: [],
    examples: [
      { input: "tokens", result: "Open the usage panel on Today (fast)." },
      { input: "tokens", result: "Switch to 7d for the week's spend." },
      { input: "tokens", result: "Switch to Models to see Opus vs Sonnet spend." },
    ],
    tips: [
      "Costs are API-equivalent estimates (cache tokens dominate) — not your Claude subscription bill.",
      "Start Token Tracker first (LaunchAgent io.celox.token-tracker or `node server.js` in that repo).",
      "A zero Today with yesterday’s totals shown means no Claude Code JSONL yet — Cursor/Composer isn’t tracked.",
    ],
    caveats: [
      "Requires the local Token Tracker on http://127.0.0.1:5010 — Inspector Rust does not parse ~/.claude JSONL itself.",
    ],
    related: ["stats", "track", "shazam"],
  },
  {
    command: "limits",
    aliases: ["usage"],
    category: CAT_INFO,
    version_added: "0.190.0",
    tagline: "Usage limits of Claude, Codex and Antigravity, with reset times.",
    tagline_de: "Nutzungslimits von Claude, Codex und Antigravity, mit Rücksetzzeit.",
    synopsis: "limits",
    description:
      "Shows the usage limits of your Claude subscription the way claude.ai → Settings → Usage does: the current session, the week across all models, per-model weekly limits, extra usage and the weekly split by surface (Claude Code, chats, …). Each limit has a bar, its percentage and when it resets (relative and absolute, Europe/Berlin). Since 0.196.0 each bar also shows whether you are on plan and where you will end up: a thin tick marks the even line through the window, a hatched stretch the projection to the reset (a red cap if it runs past 100 %), and a line underneath says e.g. „7 Punkte Reserve · voraussichtlich 78 % · Reset So 01:00“ or „leer Do ~14:20 (Mi 22 – Fr 9 Uhr)“. The projection comes from the Token Tracker when it runs (calibrated against your token history, with a fold-out chart of the week); otherwise it is a linear estimate from the current rate. Reads Claude Code's own login read-only and asks api.anthropic.com every 5 minutes while the panel is open (configurable, minimum 2). Below it: Codex (5-hour window and week, read from its local session files — as fresh as your last Codex turn) and Antigravity (whether its quota is used up and when it frees again, from its logs; it exposes no percentages). R refreshes, Esc exits.",
    arguments: [],
    flags: [],
    examples: [
      { input: "limits", result: "Session 6 % · week 2 % · resets in 2 h 31 min." },
      { input: "usage", result: "Same panel via the alias — also offered while typing (`us`, `usa` …)." },
      { input: "limits", result: "Press R to fetch now instead of waiting for the interval." },
      { input: "limits", result: "Week: '8 Punkte voraus · voraussichtlich 96 %' — the chevron folds out the week chart (with Token Tracker)." },
    ],
    tips: [
      "With Token Tracker running (≥ 0.8.0) the projection is calibrated against your own usage and previous weeks; the chart's open/closed state is remembered.",
      "Limit types this version doesn't know are still shown, under the API's raw name and marked 'unknown'.",
      "On a 429 the last values stay visible with their timestamp while the app backs off.",
    ],
    caveats: [
      "Uses an undocumented endpoint (the one Claude Code's /usage uses) — it can change without notice.",
      "Needs a Claude Code login; the token is only read, never refreshed or written. If it has expired, start Claude Code once.",
      "Codex values are only as fresh as the last Codex turn; Antigravity only tells when a quota block was hit, not how much is left.",
      "Without Token Tracker the projection is linear ('grobe Schätzung'): it assumes you keep today's pace. Anyone ahead of the even line then always runs out before the reset.",
    ],
    related: ["tokens", "stats"],
  },
  {
    command: "auto",
    aliases: ["automation"],
    category: CAT_PROD,
    version_added: "0.289.0",
    tagline: "Automations — paste a text at a point on the screen, then Enter or click, repeated until Esc.",
    tagline_de: "Automationen — Text an einen Punkt auf dem Bildschirm einfügen, dann Enter oder Klick, wiederholt bis Esc.",
    synopsis: "auto [name]",
    description:
      "Builds small automations from steps: click at a point, move the pointer, paste a text, press a key, wait, or run any action of the library (shortcut, menu item, snippet, script …). Points are picked with the loupe — the popup steps aside, you click where it should go. When the point lies in another app's window, it is pinned to that window: the run finds the window again and measures from its nearest corner, so moving or resizing it does not break the step. A „Bring app to front“ step launches or activates an app (WhatsApp, Chrome …) before the clicks, and the editor offers it as soon as the points live in one app. An optional app guard stops the run when another app comes to the front. A run repeats the steps a given number of times or until stopped, with a pause between runs. Esc always ends a run and is swallowed so it never reaches the app being typed into; moving the mouse yourself ends it too (can be switched off), and a time limit is optional. Under a text clip, „Automatisieren…“ prepares the usual case: click into the field, paste the text, press Enter. `auto <name>` + Enter starts that automation directly. An automation can also carry its own keyword (field „Kurzbefehl“ in the editor, 1–16 lower-case letters or digits, never a built-in command): typing `wa hallo Welt` shows a red row above app hits, Enter runs it, and `hallo Welt` replaces `{text}` in its Paste step — only in the run, the stored automation never changes. A paste text without `{text}` stays fixed; `{{` and `}}` give literal braces. An automation with `{text}` does not start without a text. The preview of such a row (and of `auto <name>`) reorders the steps: drag a handle or press ⌥↑/⌥↓ — even while typing in the search field; the order is saved once per move, ⌘Z undoes the last move, „Im Editor öffnen“ opens the editor, and Enter runs the new order. macOS only; needs the Accessibility permission.",
    arguments: [
      { required: false, name: "name", description: "Enter starts the automation with this name (exact, else the first that starts with it)." },
    ],
    flags: [],
    examples: [
      { input: "auto", result: "Your automations; ↑↓ choose, Enter runs, the pencil edits." },
      { input: "auto senden", result: "Starts the automation „Senden“ — the popup goes away, the steps run, Esc stops." },
      { input: "automation", result: "Same panel via the alias." },
      { input: "wa hallo Welt", result: "Runs the automation with the keyword `wa`; its Paste step pastes „hallo Welt“ in place of `{text}`." },
      { input: "wa", result: "Shows the steps of `wa`; ⌥↓ moves the selected step down and saves the new order." },
    ],
    tips: [
      "Typical chat loop: click into the input field, paste the text, Enter — every 30 s, 20 times.",
      "Points picked inside a window are pinned to it — the chat window may move or grow. Untick „Am Fenster festmachen“ for a fixed screen point.",
      "Put „Bring app to front“ first so the text never lands in another app; with the app guard on the same app, you can use other apps between runs.",
      "An „Action“ step can do anything a gesture or key rule can, e.g. ⌘S or a menu item.",
      "Wrong order? Type the keyword and drag the steps in the preview — no need to open the editor.",
      "Give a chat automation a keyword like `wa` and put `{text}` (button „{text} einsetzen“) into its Paste step — then `wa <message>` + Enter sends any message.",
    ],
    caveats: [
      "Points belong to this Mac's displays: automations are not synced to other Macs. A point on a display that is not connected, or in a window that is closed or too small, stops the run instead of clicking somewhere else.",
      "The pause between runs is at least 200 ms.",
      "Shell and AppleScript actions run only after they were saved on this Mac.",
    ],
    related: ["task", "cheatsheet"],
  },
  {
    command: "task",
    aliases: ["ki"],
    category: CAT_PROD,
    version_added: "0.191.0",
    tagline: "AI tasks — describe it, the AI writes the script, you approve, it runs on its own.",
    tagline_de: "KI-Tasks — beschreiben, die KI schreibt das Skript, du gibst frei, es läuft von selbst.",
    synopsis: "task [beschreibung]",
    description:
      "Lists your AI tasks and creates new ones. Describe in plain words what should happen; the AI (Claude via API key or the local Claude Code, Gemini or ChatGPT — Settings → KI-Anbieter) writes a script and picks the language (zsh, Bash, Python or AppleScript on macOS; PowerShell or Python on Windows). You review it — risky lines like deletions or sudo are flagged — and approve it. Then it runs on its own: every N minutes, at a time on chosen weekdays, when files appear in a folder, when the app starts or when the computer wakes. Every run is logged with exit code and output. An approval covers exactly the version you saw: any change to the script needs a new one. With a description (`task …`) Enter opens the editor pre-filled. Esc steps back.",
    arguments: [
      { required: false, name: "beschreibung", description: "Opens the editor with this description on Enter." },
    ],
    flags: [],
    examples: [
      { input: "task", result: "Your tasks with status, trigger and next run." },
      {
        input: "task lösche .dmg-Dateien im Downloads-Ordner, die älter als 14 Tage sind",
        result: "Editor pre-filled; ⌘⏎ lets the AI write the script.",
      },
      { input: "ki", result: "Same panel via the alias." },
    ],
    tips: [
      "A revision is shown as a diff against the approved version, so you only re-read what changed.",
      "\"Alle pausieren\" stops every automatic run at once; manual runs stay possible.",
      "Scripts get IR_TASK_NAME, IR_TASK_TRIGGER and (for folder tasks) IR_TASK_PATHS with the changed files.",
    ],
    caveats: [
      "Scripts run with your user rights — read them before approving. The risk hints are a help, not a guarantee.",
      "Each run has a time limit (default 120 s); a script that overruns is stopped together with everything it started.",
      "A schedule missed while the computer was off runs once when it's back, not once per missed slot.",
    ],
    related: ["alias", "settings"],
  },
  {
    command: "8bit",
    aliases: ["16bit"],
    category: CAT_INFO,
    version_added: "0.190.0",
    tagline: "Live retro overlay — your whole screen in 8-bit or 16-bit look.",
    tagline_de: "Live-Retro-Overlay — der ganze Bildschirm in 8- oder 16-Bit-Optik.",
    synopsis: "8bit [on | off | focus | lens | <palette> | <preset>]",
    description:
      "Captures the screen live and shows it through a full-screen, click-through overlay in retro style: pixelation, a fixed palette (8-bit: NES, C64, PICO-8, Game Boy, CGA, greyscale) or a reduced colour depth per channel (16-bit: SNES 5 bit, Mega Drive 3 bit, Amiga OCS 4 bit), Bayer dithering, scanlines, CRT curvature. You keep working normally: the overlay sits BELOW the menu bar, Dock, menus, dialogs and notifications (they stay real and are kept out of the capture), the active window is left real by default, and the whole overlay fades out the moment you type, scroll or drag, coming back after a short pause. The panel shows every setting plus a live preview; ↑↓ picks a row, ←→ changes it, Enter starts or stops the overlay. The active window can alternatively be drawn in fine pixels instead of left real, and a cursor lens shows the real screen (or fine pixels) under the mouse. Stage 2 adds retro dialog frames with pixel-font titles and a sprite cursor. `16bit` opens the panel in the 16-bit everyday mode.",
    arguments: [
      { required: false, name: "on | off", description: "Start or stop the overlay." },
      { required: false, name: "focus | lens", description: "Toggle the active-window exception or the cursor lens, also while the overlay runs." },
      { required: false, name: "<palette>", description: "Start with this palette, e.g. `gb`, `pico8`, `snes`; the mode follows from the palette." },
      { required: false, name: "<preset>", description: "Start a preset, e.g. `alltag`, `show`, `retro-arbeit` or one of yours." },
    ],
    flags: [],
    examples: [
      { input: "8bit", result: "Settings + live preview; Enter starts the overlay." },
      { input: "8bit gb", result: "Game Boy green, straight away." },
      { input: "16bit", result: "Opens in the readable 16-bit everyday mode." },
      { input: "8bit alltag", result: "Starts the preset “Alltag” (SNES, 2 pt, active window real)." },
      { input: "8bit lens", result: "Turns the cursor lens on or off while the overlay runs." },
    ],
    tips: [
      "Ctrl+Shift+Alt+8 starts and stops the overlay from any app (the emergency exit); Ctrl+Shift+Alt+9 toggles the active-window exception. Both are rebindable.",
      "For a full retro look while you only watch, switch “Beim Tippen/Scrollen ausblenden” off and set “Aktives Fenster zeigt” to “feine Pixel” — fine pixels cost a full-resolution capture.",
      "The tray menu has “Retro-Overlay beenden” as a second way out.",
    ],
    caveats: [
      "Needs the Screen Recording permission; the active-window exception also needs Accessibility. macOS shows its recording indicator while the overlay runs.",
      "A full-screen active window is a full-screen hole: on that display the overlay effectively disappears. Ctrl+Shift+Alt+9 turns the exception off for a full-screen show.",
      "On Windows the active window is left real too, but the overlay does not yet fade out while typing and still covers the taskbar.",
      "DRM-protected video (streaming services) is captured as black and stays black under the overlay.",
      "The real mouse cursor is drawn by the system above every window and stays visible; the sprite cursor appears next to it.",
      "Not available on Linux.",
    ],
    related: ["brightness", "iris"],
    see_also: "docs/8bit.md",
  },
  {
    command: "uptime",
    aliases: [],
    category: CAT_INFO,
    version_added: "0.84.64",
    tagline: "Live, animated uptime readout.",
    tagline_de: "Live-animierte Uptime-Anzeige.",
    synopsis: "uptime",
    description: "Shows the system uptime in a readable Dd HH:MM:SS.mmm clock (with a shimmering millisecond tail) plus the total seconds down to microseconds, both animated. Cheap — one lightweight call anchored to a rAF loop, no per-frame IPC.",
    arguments: [],
    flags: [],
    examples: [
      { input: "uptime", result: "e.g. 3d 04:12:07.318 — ticking live." },
      { input: "uptime", result: "The boot timestamp is shown underneath." },
      { input: "uptime", result: "Esc closes it." },
    ],
    tips: ["A cheap, pretty way to check how long the machine's been up; `stats` has the full picture."],
    caveats: [],
    related: ["stats"],
  },
  {
    command: "snitch",
    aliases: [],
    category: CAT_INFO,
    version_added: "0.84.246",
    tagline: "Network monitor + best-effort per-app blocker + world map (macOS).",
    tagline_de: "Netzwerk-Monitor + Best-Effort-Per-App-Blocker + Weltkarte (macOS).",
    synopsis: "snitch [map]",
    description:
      "`snitch` lists apps with live outbound connections and lets you best-effort-block an app (a root pf daemon, one prompt). `snitch map` shows a world map of the servers your machine talks to (offline dotted basemap, ip-api geolocation for public IPs only, live per-app throughput arcs). Honest scope: a real per-app firewall needs a NetworkExtension entitlement this app can't have, so blocking is best-effort, never a hard firewall.",
    arguments: [{ name: "map", required: false, description: "Open the world-map connections view (also `conn`/`show`/`world`).", default: "(app blocker)" }],
    flags: [],
    examples: [
      { input: "snitch", result: "Apps with live connections; toggle a block (first block prompts once for admin)." },
      { input: "snitch map", result: "A world map of the servers you're connected to." },
      { input: "snitch map", result: "Active servers glow with animated packet arcs from 'home'." },
    ],
    tips: ["Private/LAN IPs are never sent out — only public IPs are geolocated (ip-api)."],
    caveats: ["macOS only. Blocking is best-effort (fails open if the daemon dies); it can't scope to a single app the way Little Snitch does."],
    related: ["stats"],
  },
  {
    command: "weather",
    aliases: ["wetter"],
    category: CAT_INFO,
    version_added: "0.97.0",
    tagline: "Weather for your location — current, next 12 h + 5-day forecast, animated.",
    tagline_de: "Wetter für deinen Standort — aktuell, nächste 12 h + 5-Tage-Vorschau, animiert.",
    synopsis: "weather [city]",
    description:
      "Shows the current conditions, the next 12 hours (3-hour slots with temperature, condition and rain probability, labelled in the searched city's local time) and a 5-day forecast in the preview, with a weather-appropriate animation (sun, drifting clouds, falling rain/snow, lightning, mist). With no argument it uses your IP-geolocated location; `weather berlin` overrides it with a city. Powered by OpenWeatherMap — set a free API key in Settings → Weather (or paste it into the connect card the first time). Refreshes every 10 min; press ⌘R to refresh now, ↑/↓ scroll, Esc exits.",
    arguments: [
      {
        name: "city",
        required: false,
        description: "A city name to look up instead of your location, e.g. `weather berlin`.",
        default: "(your IP location)",
      },
    ],
    flags: [],
    examples: [
      { input: "weather", result: "Current conditions, next 12 h + 5-day forecast for where you are." },
      { input: "weather berlin", result: "Weather for Berlin." },
      { input: "weather new york", result: "Multi-word city names work too." },
    ],
    tips: [
      "Needs a free OpenWeatherMap API key — add it in Settings → Weather, or paste it into the connect card the panel shows the first time.",
      "Your location is resolved by IP (no GPS/permission); pass a city to override it.",
      "As you type a city (`weather darm`), matching major cities autocomplete — press Tab (or →) to fill it, or Enter to complete + show it.",
    ],
    caveats: ["Requires a network connection and a valid OpenWeather key."],
    related: ["stats", "uptime"],
  },
  {
    command: "calendar",
    aliases: ["cal"],
    category: CAT_PROD,
    version_added: "0.84.234",
    tagline: "Month-view calendar in the preview — which weekday was that date?",
    tagline_de: "Monatskalender im Preview — welcher Wochentag war das Datum?",
    synopsis: "calendar [month year]   ·   cal [month year]",
    description:
      "Shows a month calendar in the preview to research which weekday a date fell on. ←/→ month, ↑/↓ year, PgUp/PgDn month, ⌘T/Home today, click a day → a full-date readout + distance from today. The argument jumps the view: `cal märz 1990`, `cal 3.2024`, `cal 2024-03`, or a bare year. Monday-start weeks + ISO week numbers.",
    arguments: [{ name: "month year", required: false, description: "Jump target — DE/EN month names, `3.2024`, `2024-03`, or a bare year.", default: "(current month)" }],
    flags: [],
    examples: [
      { input: "cal märz 1990", result: "March 1990 — see which weekday any date was." },
      { input: "calendar 2024-03", result: "March 2024." },
      { input: "cal 1999", result: "Jumps to the year." },
    ],
    tips: ["Pure client-side date math — no network, works offline."],
    caveats: [],
    related: ["alarm", "timer"],
  },
  {
    command: "ip",
    aliases: [],
    category: CAT_INFO,
    version_added: "0.172.0",
    tagline: "Show your public IP, approximate location, network and a map.",
    tagline_de: "Öffentliche IP, ungefähren Standort, Netzwerk und Karte anzeigen.",
    synopsis: "ip",
    description:
      "Looks up the public IP seen by the provider and displays approximate city, region, country, coordinates, timezone, ISP and ASN. The preview includes an offline dotted world map and a link to OpenStreetMap. No result is stored; IP geolocation is approximate and usually identifies an ISP or city, not an address.",
    arguments: [],
    flags: [],
    examples: [
      { input: "ip", result: "Show the public IP and approximate location." },
      { input: "ip", result: "See ISP, ASN, timezone and coordinates." },
      { input: "ip", result: "Open the approximate location in OpenStreetMap." },
    ],
    tips: ["Press ⌘R to refresh and Esc to leave the panel."],
    caveats: ["Requires internet access; the lookup provider receives your public IP and the location can be inaccurate."],
    related: ["weather", "snitch"],
  },
  {
    command: "vorlesen",
    aliases: ["speak", "tts"],
    category: CAT_AV,
    version_added: "0.293.0",
    tagline: "Read a text or the clipboard aloud in German and English — and save it as M4A or MP3 (macOS).",
    tagline_de: "Text oder Zwischenablage auf Deutsch und Englisch vorlesen — und als M4A oder MP3 speichern (macOS).",
    synopsis: "vorlesen [--de | --en] [text]",
    description:
      "Reads the typed text, or the clipboard when nothing is typed. While you type, the preview shows what will be read: the cleaned text (Markdown, code blocks and links removed — a URL is read as \"link\"), the language per paragraph (German or English, detected automatically; a mixed text switches voice per paragraph), the voice, the length and, for OpenAI, a cost estimate. Sound starts only on Enter or the play button; Enter again stops. Two engines: OpenAI's gpt-4o-mini-tts (natural, needs the OpenAI key from Settings → AI providers; the text is sent to OpenAI) and the local macOS voices via say (the best installed voice per language: Premium before Enhanced before standard). Automatic uses OpenAI when a key is stored, else macOS, and any OpenAI failure falls back to the macOS voice with a note. Save as M4A or MP3 writes to Downloads (never over an existing file) and shows the file in Finder. `--de` or `--en` at the start or end forces one language for the whole text — no detection, that language's voice reads everything, and the preview says \"(forced)\". Text clips get a Read aloud button in the preview too.",
    arguments: [{ name: "text", required: false, description: "What to read. Empty = the clipboard." }],
    flags: [
      { flag: "--de", description: "Read everything in German (also `--deutsch`, `--german`). At the start or the end; alone = the clipboard in German.", default: "detected per paragraph" },
      { flag: "--en", description: "Read everything in English (also `--englisch`, `--english`). At the start or the end; alone = the clipboard in English.", default: "detected per paragraph" },
    ],
    examples: [
      { input: "vorlesen", result: "Shows the clipboard text with language, voice and length; Enter reads it aloud." },
      { input: "vorlesen Guten Morgen, the meeting starts at ten.", result: "Reads the typed text; Enter again stops." },
      { input: "vorlesen --en Kindergarten, Zeitgeist and Wanderlust", result: "Reads the whole text with the English voice, although it looks partly German; the preview says English (forced)." },
      { input: "vorlesen --de", result: "Reads the clipboard with the German voice, whatever language detection would say." },
      { input: "tts", note: "then Save as M4A", result: "Writes the clipboard text as an audio file to Downloads and shows it in Finder." },
      { input: "speak", note: "with an OpenAI key stored", result: "Reads with the OpenAI voice and shows the estimated cost." },
    ],
    tips: [
      "Download a Premium or Enhanced voice (System Settings → Accessibility → Spoken Content) — the panel's Download voices button opens the page. They sound far more natural than the standard voices.",
      "Reading keeps going when the popup closes; stop it with Enter on the command or the Stop button.",
      "Detection guesses wrong on short or mixed lines (names, product words)? Add `--de` or `--en`. Only exact flags at the very start or end count — `--fr` or a flag in the middle stays part of the text.",
    ],
    caveats: [
      "With OpenAI the text leaves the Mac. Use Settings → Read aloud → macOS voices only for private texts.",
      "MP3 with the macOS voice needs ffmpeg (brew install ffmpeg); M4A always works.",
    ],
    related: ["transcribe", "tr", "shazam"],
    see_also: "docs/tts.md",
  },
  {
    command: "music",
    aliases: ["musik"],
    category: CAT_AV,
    version_added: "0.297.0",
    tagline: "Generate licence-safe instrumental music locally with ACE-Step 1.5 (Apple Silicon) — from a style text, 2–4 variants side by side.",
    tagline_de: "Lizenzsichere Instrumentalmusik lokal mit ACE-Step 1.5 erzeugen (Apple Silicon) — aus einem Stil-Text, 2–4 Varianten nebeneinander.",
    synopsis: "music [style] [--like <file>] [--meta <file>] | music library",
    description:
      "Generates new instrumental tracks locally on the Apple GPU with ACE-Step 1.5 (MIT code and weights) — no cloud, no upload. Typing fills the form (style, tempo, key, length 10–150 s, 2–4 variants, random or fixed seed); Enter or Generate starts the job. The model loads once per job (about 20 s), the variants run one after another and appear side by side with a waveform, playback, generation time and real-time factor; the job keeps running when the popup closes (a toast says when it is done) and can be cancelled. Up to three jobs wait in a queue; a job only starts with 4.5 GB free disk, without critical memory pressure and while no transcription runs. On first use Enter sets up the engine (a private Python 3.12 environment with hash-pinned packages plus the 6.3 GB weights unless already present). File modes (--like/--meta, a dropped file or the Finder selection) first analyse a template on this Mac — tempo, key, loudness, energy, brightness and sections — and build an editable prompt from those numbers; the template's audio never reaches the generator. Every variant of a file-mode job is then compared with the template (the melody as a note line in any key and octave, and the harmony); a variant that is too close is marked and blocked, a cleared one (✓) exports like any other. Export writes WAV (48 kHz, 24-bit), M4A or MP3 into Downloads — never overwriting — normalised to −14 LUFS with the true peak at most −1 dBTP, and a licence receipt (JSON, optionally HTML or PDF) next to it; a loop export cuts 4–32 bars on the variant's own bar lines with a 30-ms crossfade so it repeats without a click (WAV only). `music library` lists earlier jobs with playback, export, star, delete and \"same seed again\".",
    arguments: [{ name: "style", required: false, description: "Genre, mood and instruments in plain words; `122 bpm`, a key (`a minor`, `am`, `a-moll`, `es-dur`), a length (`90s`, `2:30`, `2min`) and `x3` (variants 2–4) are picked out." }],
    flags: [
      { flag: "--like <file>", description: "Analyse a template and use its tempo, key, energy, brightness and section structure in the prompt (its audio never reaches the generator)." },
      { flag: "--meta <file>", description: "Take only tempo, key, energy and brightness from a file — no structure line." },
    ],
    examples: [
      { input: "music", result: "Shows the setup card on first use (Enter sets the engine up), afterwards the empty form." },
      { input: "music deep house 122 bpm warm x3", result: "Fills style, tempo and 3 variants; Enter generates three deep-house tracks side by side." },
      { input: "music lofi hip hop am 90s", result: "One-and-a-half-minute lo-fi in A minor, two variants." },
      { input: "music melodic techno --like ~/Desktop/ref.wav", result: "Enter analyses ref.wav (tempo, key, sections as a timeline), the second Enter generates new tracks from that prompt and checks each one against the template." },
      { input: "music --meta ~/Music/song.m4a", result: "Fills tempo and key from the song and adds energy and brightness words — no structure." },
      { input: "music library", result: "Earlier jobs with prompt, seed and playback; star keeps a job, delete asks twice, \"Same seed again\" queues it again, Export works from here too." },
      { input: "music deep house 122 bpm", note: "then Export → Seamless loop → 8 bars", result: "Measures the variant's bars, then writes deep-house-<seed>-loop8.wav plus .license.json into Downloads — loops without a click." },
      { input: "musik", note: "German alias", result: "Same as music." },
    ],
    tips: [
      "\"Same seeds again\" repeats a finished job with identical parameters — on the Apple GPU the result is close to, not bit-identical with, the first run.",
      "Weights that are already in ~/Library/Application Support/InspectorRust/models/music/checkpoints are hashed and reused — no second 6 GB download.",
      "Settings → Music generation shows the used space and removes the environment again (the weights stay).",
      "Drop an audio file on the popup or press \"Use Finder selection\" to pick a template without typing its path.",
      "The receipt names the model, its licences, the prompt, the seed and the loudness reached — keep it with the track.",
    ],
    caveats: [
      "Apple Silicon only (M1 or newer); Intel Macs, Windows and Linux are not supported.",
      "Generation needs about 11.5 GB of memory; on a 16 GB Mac memory pressure goes critical while it runs and other apps can slow down briefly.",
      "First use downloads about 6.8 GB (packages and weights) and needs that much free disk plus 4.5 GB reserve.",
      "AI-generated music is most likely not protected by copyright in the EU: you may use it commercially, but cannot stop others from using it.",
      "With a style text there is no copy check — a residual risk that a result resembles an existing piece remains.",
      "The similarity check is calibrated on synthetic test tracks; on real music a quiet or heavily syncopated melody, or a copy in a different rhythm, can be missed — the licence receipt states it as a residual risk. Variants checked before v0.301.0 stay blocked; start a new job from the template file.",
      "M4A and MP3 need ffmpeg (brew install ffmpeg); MP3 only when that ffmpeg has libmp3lame. Loops are WAV only — AAC and MP3 add a gap at the seam.",
    ],
    related: ["vorlesen", "record", "shazam"],
    see_also: "docs/music.md",
  },
  {
    command: "speedtest",
    aliases: [],
    category: CAT_INFO,
    version_added: "0.199.0",
    tagline: "Measure download, upload, latency and jitter — with a local history.",
    tagline_de: "Download, Upload, Latenz und Jitter messen — mit lokalem Verlauf.",
    synopsis: "speedtest",
    description:
      "Measures your internet connection against Cloudflare's public speed-test servers: latency and jitter from 20 small requests (Cloudflare's server time removed, so the ping matches speedtest.net), ping under load while the transfers run, then download and upload with growing transfers (100 kB up to 25 MB); the result is the 90th percentile of the transfers, as in Cloudflare's own test. A slow line stops early instead of sitting through the biggest transfers. Live progress shows while it runs; the result shows Mbit/s, a plain-language verdict, the server location and the change against your earlier runs. Every run is kept locally (last 200); the history shows median/min/max, one chart per metric and every value per run.",
    arguments: [],
    flags: [],
    examples: [
      { input: "speedtest", result: "Runs the test (10–20 s) and shows download, upload, latency and jitter." },
      { input: "speedtest", note: "then R", result: "Measures again; the history below compares the runs." },
      { input: "speedtest", note: "close with Esc mid-run", result: "The run keeps going; reopening the panel shows the result." },
    ],
    tips: [
      "Run it on cable and on Wi-Fi to see what the Wi-Fi costs you.",
      "Results are compared with the median of your earlier runs, so one odd run doesn't skew the comparison.",
    ],
    caveats: [
      "Cloudflare receives your public IP. A run transfers up to ~200 MB on a fast line — mind metered connections.",
      "Sequential single-connection transfers: on gigabit lines the result can stay below what parallel tests report.",
    ],
    related: ["ip", "snitch"],
  },
  {
    command: "pulse",
    aliases: [],
    category: CAT_INFO,
    version_added: "0.200.0",
    tagline: "Memory pressure, swap and SSD writes — live and as history, with causers and an endurance forecast (macOS).",
    tagline_de: "Speicherdruck, Swap und SSD-Schreiblast — live und als Verlauf, mit Verursachern und Lebensdauer-Prognose (macOS).",
    synopsis: "pulse",
    description:
      "A background sampler (on by default, starts with the app) reads memory pressure, swap, the VM counters (swap-outs/ins, compressions) and the internal SSD's write/read counters every 5 s, and the processes' memory footprint and disk writes every 30 s — directly from the kernel, no shell commands. The panel shows the live pressure level, swap used/total, the current rates, 15-minute sparklines and the five biggest consumers grouped by app (Gradle/Kotlin daemons, Docker and browser helpers fold together). The history (1 h · 24 h · 7 d · 30 d · 90 d) shows the pressure as a coloured band, SSD writes per hour/day with the estimated swap share, day cards and an endurance forecast against the drive's TBW rating. Raw samples stay in RAM for an hour; minute aggregates are kept 7 days, 15-minute ones 90 days, days forever, in a separate pulse.db written once a minute.",
    arguments: [],
    flags: [],
    examples: [
      { input: "pulse", result: "Live: pressure level, swap, swap-out and SSD write rates, top consumers." },
      { input: "pulse", note: "then Enter and →", result: "Switches to the history; keys 1–5 pick 1 h … 90 d." },
      { input: "pulse", note: "Settings → Pulse", result: "Turn sampling off, enable the red-pressure notification, set your drive's TBW." },
    ],
    tips: [
      "The swap share of the SSD writes is the number to watch: a large share means RAM is short, not that an app writes a lot.",
      "Install smartmontools (brew install smartmontools) to see the drive's own wear percentage and lifetime writes; the forecast then counts down from them.",
    ],
    caveats: [
      "Swap is written by the kernel and can't be attributed to a process; per-process write rates exclude it.",
      "Without admin rights, processes of other users (root daemons, kernel_task) can't be read.",
      "The forecast is an estimate from your 30-day average and the rated TBW (default 600 TB per TB of capacity) — real drives often outlast their rating.",
    ],
    related: ["stats", "disk", "clean"],
    see_also: "docs/pulse.md",
  },
  {
    command: "track",
    aliases: [],
    category: CAT_PROD,
    version_added: "0.84.77",
    tagline: "Time tracking — start/stop, opt-in, encrypted at rest (macOS).",
    tagline_de: "Zeiterfassung — Start/Stopp, opt-in, verschlüsselt (macOS).",
    synopsis: "track on|off",
    description:
      "Opt-in, offline, encrypted-at-rest time tracking. `track on`/`track off` starts/stops a session (a footer REC LED shows recording/idle); bare `track` (or Ctrl+Shift+Alt+H) opens the Timesheet tab. Tracks the frontmost app/window with retroactive idle auto-pause and an optional browser-tab bridge; a per-app breakdown, categories, and CSV/HTML export.",
    arguments: [{ name: "on|off", required: true, description: "Start or stop a tracking session.", default: undefined }],
    flags: [],
    examples: [
      { input: "track on", result: "Starts recording; the footer REC LED lights." },
      { input: "track off", result: "Stops the session." },
      { input: "track", result: "Opens the Timesheet tab (day/week view, export)." },
    ],
    tips: ["Window titles/URLs are AES-encrypted at rest; a denylist strips sensitive titles."],
    caveats: ["macOS is verified end-to-end; Windows/Linux active-window+idle are compile-validated but runtime-unverified."],
    related: ["stats"],
    see_also: "docs/timesheet.md",
  },
  {
    command: "rnd",
    aliases: ["random"],
    category: CAT_FUN,
    version_added: "0.68.0",
    tagline: "Roll a random number — shown in a status toast.",
    tagline_de: "Zufallszahl würfeln — in einem Status-Toast angezeigt.",
    synopsis: "rnd [max]   ·   rnd [min] [max]   ·   random …",
    description: "Rolls a random integer (CSPRNG, rejection-sampled) and shows it in a big status toast. No args = 1–6 (a die); one number = 1–N; two numbers = min–max (swapped if reversed).",
    arguments: [
      { name: "max", required: false, description: "Upper bound when given alone (range 1…max).", default: "6" },
      { name: "min max", required: false, description: "Two numbers = inclusive [min, max].", default: undefined },
    ],
    flags: [],
    examples: [
      { input: "rnd", result: "A die roll, 1–6." },
      { input: "rnd 100", result: "1–100." },
      { input: "rnd 10 20", result: "10–20 inclusive." },
    ],
    tips: ["`random` is a drop-in alias."],
    caveats: [],
    related: ["faker"],
  },
];

/** Look up a doc by command name or alias (case-insensitive). */
export function lookupDoc(name: string): CommandDoc | undefined {
  const n = name.trim().toLowerCase();
  return (
    COMMAND_DOCS.find((d) => d.command === n) ??
    COMMAND_DOCS.find((d) => d.aliases.some((a) => a.toLowerCase() === n))
  );
}

/** Docs grouped by category, in first-seen order — for the `?` index. */
/** Category label in the app language. The English constants above are the
 *  stable keys used by `category:` fields; this maps them for display. */
const CATEGORY_KEY: Record<string, string> = {
  [CAT_WEB]: "cmdcat.web",
  [CAT_IMG]: "cmdcat.img",
  [CAT_TEXT]: "cmdcat.text",
  [CAT_SYS]: "cmdcat.sys",
  [CAT_MEDIA]: "cmdcat.media",
  [CAT_PROD]: "cmdcat.prod",
  [CAT_SEC]: "cmdcat.sec",
  [CAT_AV]: "cmdcat.av",
  [CAT_INFO]: "cmdcat.info",
  [CAT_FUN]: "cmdcat.fun",
};

/** Localised category label (falls back to the English key). */
export function localizedCategory(cat: string): string {
  const key = CATEGORY_KEY[cat];
  return key ? t(key as Parameters<typeof t>[0]) : cat;
}

/** The command's one-line description in the app language. */
export function localizedTagline(doc: CommandDoc): string {
  return locale() === "de" && doc.tagline_de ? doc.tagline_de : doc.tagline;
}

export function groupedIndex(): { category: string; docs: CommandDoc[] }[] {
  const groups: { category: string; docs: CommandDoc[] }[] = [];
  for (const d of COMMAND_DOCS) {
    let g = groups.find((x) => x.category === d.category);
    if (!g) {
      g = { category: d.category, docs: [] };
      groups.push(g);
    }
    g.docs.push(d);
  }
  // Entries within each category read alphabetically by command name.
  for (const g of groups) g.docs.sort((a, b) => a.command.localeCompare(b.command));
  return groups.map((g) => ({ category: localizedCategory(g.category), docs: g.docs }));
}
