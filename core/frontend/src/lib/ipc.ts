import { invoke } from "@tauri-apps/api/core";
import type { BackupImportResult, ClipEntry, Note, Snippet } from "./types";
import type { RepoUrl } from "./repo-url";

// ── Clipboard history ────────────────────────────────────────────────────────

export function getHistory(limit = 500, offset = 0): Promise<ClipEntry[]> {
  return invoke("get_history", { limit, offset });
}

/** Fetch one entry with its **full** payload — including the image blob the
 *  slim history list omits. Used by the preview when an image clip is
 *  selected. Returns null if the row no longer exists. */
export function getClip(id: number): Promise<ClipEntry | null> {
  return invoke("get_clip", { id });
}

export function searchHistory(query: string, limit = 500): Promise<ClipEntry[]> {
  return invoke("search_history", { query, limit });
}

/** Paste a clipboard entry. Honours the `paste.plain_text_only` setting:
 *  HTML / RTF entries are downgraded to their plain-text preview when
 *  the toggle is on. Image / Files entries paste as-is. */
export function pasteEntry(id: number): Promise<void> {
  return invoke("paste_entry", { id });
}

/** Paste a clipboard entry preserving its original content type. Bypasses
 *  the plain-text setting — used by Shift+Enter as a one-shot override. */
export function pasteEntryFormatted(id: number): Promise<void> {
  return invoke("paste_entry_formatted", { id });
}

export function getPastePlainTextOnly(): Promise<boolean> {
  return invoke("get_paste_plain_text_only");
}

export function setPastePlainTextOnly(value: boolean): Promise<void> {
  return invoke("set_paste_plain_text_only", { value });
}

/** Read the persisted `ocr.save_source_image` flag. When `false`
 *  (the default since v0.26.3), the OCR pipeline persists only the
 *  recognised text to history; when `true`, the source PNG is also
 *  upserted so the user can re-OCR it later. */
export function getOcrSaveSourceImage(): Promise<boolean> {
  return invoke("get_ocr_save_source_image");
}

export function setOcrSaveSourceImage(value: boolean): Promise<void> {
  return invoke("set_ocr_save_source_image", { value });
}

// ── Screenshot preview window (CleanShot-X-style) ──────────────────────────

/** Path of the currently-pending captured PNG, or null if none. The
 *  preview React component calls this on mount to know which file to
 *  display in its thumbnail. */
export function getPendingScreenshotPath(): Promise<string | null> {
  return invoke("get_pending_screenshot_path");
}

/** Richer variant — includes the frontmost-app name captured at
 *  shot time + the current pin state. Used by the preview HUD to
 *  show the source-app chip and reflect the pinned visual state. */
export interface PendingScreenshotInfo {
  path: string;
  app_name: string | null;
  pinned: boolean;
}
export function getPendingScreenshotInfo(): Promise<PendingScreenshotInfo | null> {
  return invoke("get_pending_screenshot_info");
}

/** Read the pending screenshot's PNG bytes as a `data:image/png;base64,…`
 *  URL. The annotation editor loads this instead of `convertFileSrc` so
 *  the image is same-origin: on Windows the asset protocol both fails to
 *  render inside the editor webview and taints the canvas (breaking the
 *  Save path's `toDataURL()`). A data URL renders everywhere and never
 *  taints. Returns null when nothing is pending or the file is unreadable. */
export function getPendingScreenshotDataUrl(): Promise<string | null> {
  return invoke("get_pending_screenshot_data_url");
}

/** Set the pin state. While pinned, a subsequent screenshot does NOT
 *  replace the on-screen preview (the new PNG still goes to clipboard
 *  + history). Returns the resulting state. */
export function setScreenshotPinned(pinned: boolean): Promise<boolean> {
  return invoke("set_screenshot_pinned", { pinned });
}

/** Save: promote the temp PNG to ~/Downloads (with the captured app
 *  name baked into the filename), push to clipboard, push to history,
 *  close the preview window. */
export function screenshotPreviewSave(): Promise<void> {
  return invoke("screenshot_preview_save");
}

/** Copy: re-write the PNG to the clipboard. Preview stays open
 *  (unlike Save). Useful when the user has copied something else in
 *  the meantime and wants the screenshot back on the clipboard. */
export function screenshotPreviewCopy(): Promise<void> {
  return invoke("screenshot_preview_copy");
}

/** Discard: delete the temp PNG, close the preview window. No
 *  side effects on clipboard / Downloads / history. */
export function screenshotPreviewDiscard(): Promise<void> {
  return invoke("screenshot_preview_discard");
}

/** Edit: open the annotation editor window (arrows / text / rect /
 *  highlight / blur). The preview hides itself; the editor's Save
 *  bakes the annotated PNG to ~/Downloads + clipboard + history and
 *  re-shows the preview with the edited image. */
export function screenshotPreviewEdit(): Promise<void> {
  return invoke("screenshot_preview_edit");
}

// ── Screenshot editor ──────────────────────────────────────────────────────

/** Save the annotated PNG (base64 from canvas.toDataURL). Backend
 *  writes to ~/Downloads with `<App>-<ts>-edited.png`, pushes to
 *  clipboard + history, closes the editor, re-shows the preview. */
export function editorSave(pngB64: string, project?: string): Promise<string> {
  return invoke("editor_save", { pngB64, project: project ?? null });
}

/** Open a history picture in the screenshot editor (with its saved
 *  elements when it is a result the editor wrote). */
export function editorOpenClip(id: number): Promise<void> {
  return invoke("editor_open_clip", { id });
}

/** Open a picture file in the screenshot editor. */
export function editorOpenFile(path: string): Promise<void> {
  return invoke("editor_open_file", { path });
}

/** The saved document for the capture the editor shows, once. */
export function editorTakeProject(): Promise<string | null> {
  return invoke("editor_take_project");
}

/** A picture file to place on the canvas, as a PNG data URL. */
export function editorInsertImageFile(path: string): Promise<string> {
  return invoke("editor_insert_image_file", { path });
}

/** The picture on the clipboard as a PNG data URL, or null. */
export function editorClipboardImage(): Promise<string | null> {
  return invoke("editor_clipboard_image");
}

/** Copy the *edited* canvas (base64 PNG) straight to the clipboard —
 *  no file, no window close. Bound to Cmd/Ctrl+C in the editor.
 *  Returns the PNG byte size. */
export function editorCopy(pngB64: string): Promise<number> {
  return invoke("editor_copy", { pngB64 });
}

/** Persist the editor window size (logical px) so the next open restores
 *  it. Called from the editor's debounced resize listener. (v0.66.0) */
export function setEditorSize(width: number, height: number): Promise<void> {
  return invoke("set_editor_size", { width, height });
}

/** The screenshot editor's remembered styles as JSON (`null` before the
 *  first save). Parsed by `lib/editor-prefs.ts`. */
export function getEditorPrefs(): Promise<string | null> {
  return invoke("get_editor_prefs");
}

/** Text lines with word boxes of the screenshot being edited — the OCR
 *  helper's JSON, parsed by `lib/editor-ocr.ts::parseOcrLines`. Rejects with
 *  `ocr.words_unsupported` off macOS. */
export function editorOcrWords(): Promise<string> {
  return invoke("editor_ocr_words");
}

/** Save the screenshot editor's remembered styles (JSON object). */
export function setEditorPrefs(json: string): Promise<void> {
  return invoke("set_editor_prefs", { json });
}

/** Cancel: close the editor, re-show the preview with the original
 *  (unedited) capture. */
export function editorCancel(): Promise<void> {
  return invoke("editor_cancel");
}

/** Cursor-follow: if the cursor has crossed to a different monitor,
 *  re-position the preview window to the new monitor's bottom-left.
 *  Called from the preview React component while the window is open.
 *  Resolves to whether the pointer is over the preview — the window never
 *  becomes key, so the webview's own hover events do not fire. */
export function repositionPreviewToCursor(): Promise<boolean> {
  return invoke("reposition_preview_to_cursor");
}

// ── Input lock (macOS-lock-style chord-to-unlock) ──────────────────────────

/** Read the persisted unlock chord. Defaults to `["i", "r"]` on a
 *  fresh install or a malformed stored value. */
export function getInputLockChord(): Promise<string[]> {
  return invoke("get_input_lock_chord");
}

/** Persist a new unlock chord. Backend rejects empty / all-unparseable
 *  chords so the user can't lock themselves out via Settings. */
export function setInputLockChord(keys: string[]): Promise<void> {
  return invoke("set_input_lock_chord", { keys });
}

/** Activate the input lock — block all keyboard / mouse input until
 *  the configured chord is pressed. On macOS needs Accessibility (same
 *  grant the text-expander already uses). On Linux Wayland this
 *  returns an error (rdev's grab is X11-only). */
export function startInputLock(): Promise<void> {
  return invoke("start_input_lock");
}

// ── Wakelock (mouse-jiggle keep-awake) ─────────────────────────────────────

/** Toggle the wakelock. While active, the cursor jumps 1 px right
 *  and immediately back every 60 s — defeats idle-sleep timers and
 *  "away" detection (Teams, Slack, screen savers). Resolves with the
 *  resulting state. */
/** Toggle keep-awake. `source` ("wakelock" | "caffeine") only brands the
 *  on-screen status toast; both behave identically. `mode` (v0.116.0):
 *  "full" (default — screen forced on, the historical behaviour) or
 *  "dark" (screen may sleep, system stays awake — SSH/remote reachable). */
export function wakelockSet(
  enable: boolean,
  source?: string,
  mode?: "full" | "dark",
  keepPopup?: boolean,
): Promise<boolean> {
  return invoke("wakelock_set", {
    enable,
    source: source ?? "wakelock",
    mode: mode ?? "full",
    keepPopup: keepPopup ?? false,
  });
}

/** Wakelock status: on + which mode ("full" | "dark"). The
 *  `wakelock-changed` event carries the same shape. */
export interface WakelockStatus {
  on: boolean;
  mode: string;
}

/** Open the user's terminal (iTerm2 if installed, else Terminal.app) at the
 *  frontmost Finder window's folder. Returns the directory. macOS-only.
 *  Backend: `commands::finder_open_terminal`. */
export function finderOpenTerminal(): Promise<string> {
  return invoke("finder_open_terminal");
}

/** Markdown → PDF (same action as Ctrl+Shift+M). With `path`, converts that
 *  file; bare, converts the file-manager selection (macOS). Fire-and-forget:
 *  resolves once the conversion has been kicked off; the result surfaces via
 *  a system notification. Backend: `commands::md_to_pdf_run`. */
export function mdToPdfRun(path?: string): Promise<void> {
  return invoke("md_to_pdf_run", { path: path ?? null });
}

/** One file of a transcription batch. Mirrors `transcribe::FileJob`. */
export interface TranscribeFile {
  path: string;
  name: string;
  state: "queued" | "running" | "done" | "failed" | "cancelled";
  /** 0..1 — frames decoded / total, reported by Whisper. */
  progress: number;
  output: string | null;
  language: string | null;
  error: string | null;
  started_ms: number | null;
  finished_ms: number | null;
  /** The AI is correcting the finished text (v0.285.0). */
  fixing?: boolean;
  /** What the AI correction did. */
  fix_note?: string | null;
  /** Audio processed so far / the file's length in ms (0 = unknown). */
  done_ms?: number;
  total_ms?: number;
  /** Every file written for this input (TXT, SRT, VTT, MD — v0.294.0). */
  outputs?: string[];
  /** A format that could not be written. */
  out_note?: string | null;
  /** yt-dlp is fetching a link's audio. */
  downloading?: boolean;
  /** `--copy` put the text in the clipboard. */
  copied?: boolean;
}

/** A transcription job. Mirrors `transcribe::Job`. */
export interface TranscribeJob {
  id: number;
  phase: "starting" | "loading_model" | "running" | "finished" | "cancelled" | "failed";
  language: string | null;
  files: TranscribeFile[];
  error: string | null;
  started_ms: number;
  finished_ms: number | null;
}

/** AI correction of transcripts (Settings → AI). */
export interface TranscriptFixStatus {
  enabled: boolean;
  ready: boolean;
  provider: string;
}
export function transcriptFixStatus(): Promise<TranscriptFixStatus> {
  return invoke("transcript_fix_status");
}
export function setTranscriptFix(enabled: boolean): Promise<void> {
  return invoke("set_transcript_fix", { enabled });
}

/** Payload of `transcribe-done`. */
export interface TranscribeDone {
  id: number;
  ok: boolean;
  message: string;
}

/** Error sentinel: a job is already running (`transcribe::ERR_BUSY`). */
export const TRANSCRIBE_BUSY = "transcribe.busy";

/** Start a background Whisper transcription. Resolves with the first job
 *  snapshot; progress arrives as `transcribe-progress`, the end as
 *  `transcribe-done`. Rejects with `TRANSCRIBE_BUSY` while one runs. */
export function transcribeRun(arg: string): Promise<TranscribeJob> {
  return invoke("transcribe_run", { arg });
}

/** Transcribe files dropped onto the panel, with the flags of `arg`
 *  (`--format`, `--copy`, `--language`). Same answer as `transcribeRun`. */
export function transcribeRunPaths(paths: string[], arg: string): Promise<TranscribeJob> {
  return invoke("transcribe_run_paths", { paths, arg });
}

/** Copy the finished text of file `index` of the current job. */
export function transcribeCopyText(index: number): Promise<boolean> {
  return invoke("transcribe_copy_text", { index });
}

/** The current or last transcription job (null = none since app start). */
export function transcribeStatus(): Promise<TranscribeJob | null> {
  return invoke("transcribe_status");
}

/** Cancel the running transcription; finished transcripts stay. */
export function transcribeCancel(): Promise<boolean> {
  return invoke("transcribe_cancel");
}

/** A live dictation (`transcribe --start`). Mirrors `live_transcribe::LiveJob`. */
export interface LiveJob {
  id: number;
  state: "starting" | "recording" | "finalizing" | "done" | "failed" | "cancelled";
  language: string | null;
  started_ms: number;
  elapsed_ms: number;
  /** 0..1 input level. */
  level: number;
  /** Text of finished sentences — kept. */
  committed: string;
  /** The sentence still being spoken — replaced on every update. */
  partial: string;
  /** The accurate pass over the whole recording. */
  final_text: string | null;
  /** A model being loaded (first use downloads it). */
  loading_model: string | null;
  copied: boolean;
  error: string | null;
  /** Output volume before it was lowered for the recording (percent). */
  ducked_from?: number | null;
  /** `mic` = dictation, `system` = what this Mac plays (`--song`),
   *  `room` = a song on another device, through the microphone (`--room`). */
  source?: LiveSource;
  /** The song recognised during a song session (Shazam + lyrics catalogue). */
  song?: LiveSong | null;
  /** Shazam attempts so far (song sessions). */
  recognize_tries?: number;
  /** The AI is correcting the dictated text before it is copied (v0.285.0). */
  correcting?: boolean;
  /** What the AI correction did. */
  fix_note?: string | null;
  /** Hotkey dictation: typed at the cursor, or collected in its card. */
  place?: "cursor" | "card" | null;
  /** The text the session ended with (what was copied). */
  result?: string | null;
}

export type LiveSource = "mic" | "system" | "room";

export interface LiveSong {
  title: string;
  artist: string;
  cover_url: string;
  /** Catalogue lyrics; null = the catalogue has none for this song. */
  lyrics: string | null;
  /** The lyrics as the copy button writes them (title line + lyrics). */
  lyrics_clip?: string | null;
  /** The catalogue is still being asked. */
  lyrics_loading?: boolean;
}

/** Payload of `transcribe-live-done`. */
export interface LiveDone {
  id: number;
  ok: boolean;
  cancelled: boolean;
  text: string;
  error: string | null;
  /** Started by the hotkey: its overlay says how it ended. */
  insert?: boolean;
}

/** Start dictating; `arg` is the command argument (`--start [--language xx]`).
 *  Rejects with `TRANSCRIBE_BUSY` while a dictation or file job runs. */
export function transcribeLiveStart(arg: string): Promise<LiveJob> {
  return invoke("transcribe_live_start", { arg });
}
/** Stop recording; the text is finalized and copied. */
export function transcribeLiveStop(): Promise<LiveJob | null> {
  return invoke("transcribe_live_stop");
}
/** The current or last dictation (null = none since app start). */
export function transcribeLiveStatus(): Promise<LiveJob | null> {
  return invoke("transcribe_live_status");
}
/** Throw the dictation away — nothing is copied. */
/** Change a running dictation's language (`de` / `en` / `auto`). */
export function transcribeLiveSetLang(language: string): Promise<LiveJob | null> {
  return invoke("transcribe_live_set_lang", { language });
}

/** What is transcribing right now, so the popup reopens its panel. */
export function activeTranscription(): Promise<"meeting" | "dictation" | "file" | null> {
  return invoke("active_transcription");
}

export function transcribeLiveCancel(): Promise<boolean> {
  return invoke("transcribe_live_cancel");
}

/** Show an on-screen status toast (hide popup + animated flourish). Used for
 *  timer / alarm confirmations. Backend: `commands::show_status_toast`. */
export function showStatusToast(
  kind: string,
  on: boolean,
  title: string,
  subtitle: string,
): Promise<void> {
  return invoke("show_status_toast", { kind, on, title, subtitle });
}

export function wakelockGet(): Promise<WakelockStatus> {
  return invoke("wakelock_get");
}

// ── Bruno (Brutto-Netto-Rechner — German income-tax + SV) ─────────────

/** Per-user defaults applied to a bare `bruno <€>` invocation.
 *  Persistent via the SQLite settings table. Settings panel has a
 *  collapsible Bruno section that edits these. */
export interface BrunoDefaults {
  tax_class: number; // 1..6
  state: string; // German state ISO short
  children: number;
  is_church_member: boolean;
  /** Krankenkasse-Zusatzbeitrag in **percent** (e.g. 2.45 for TK 2025). */
  health_add: number;
  // ── Selbständigen-Defaults (nur fürs `f`-Suffix, v0.86.0) ──
  /** "gkv" (freiwillig, berechnet) | "pkv" (fester Beitrag). */
  kv_type: string;
  /** PKV-Monatsbeitrag in Euro (inkl. privater Pflegepflicht). */
  pkv_monthly: number;
  /** GKV mit Krankengeldanspruch (14,6 %) statt ermäßigt (14,0 %). */
  kv_sick_pay: boolean;
  /** "freiberufler" (keine GewSt) | "gewerbe". */
  business_type: string;
  /** Gewerbesteuer-Hebesatz in Prozent (z. B. 400). */
  hebesatz: number;
  /** Zusammenveranlagung → Splittingtarif. */
  self_married: boolean;
}

export function brunoGetDefaults(): Promise<BrunoDefaults> {
  return invoke("bruno_get_defaults");
}

export function brunoSetDefaults(defaults: BrunoDefaults): Promise<void> {
  return invoke("bruno_set_defaults", { defaults });
}

// ── Faker (fake-data generator, v0.84.270) ────────────────────────────
import type {
  CatalogEntry,
  FakerDefaults,
  FakerGenResult,
  FakerSpec,
} from "./faker";

export interface FakerLocaleOption {
  code: string;
  label: string;
}

/** The generator catalogue with a live sample per row. Backend: faker_catalog. */
export function fakerCatalog(): Promise<CatalogEntry[]> {
  return invoke("faker_catalog");
}

// ── Figlet (ASCII-art banners, v0.85.0) ───────────────────────────────
import type {
  FigletBanner,
  FigletDefaults,
  FigletFontMeta,
  FigletOpts,
  FigletSample,
} from "./figlet";

/** All font metadata (name/category/popular/pinned). Backend: figlet_fonts. */
export function figletFonts(): Promise<FigletFontMeta[]> {
  return invoke("figlet_fonts");
}

/** Render the big preview / copy payload for one font. Backend: figlet_render. */
export function figletRender(text: string, font: string, opts: FigletOpts): Promise<FigletBanner> {
  return invoke("figlet_render", { text, font, opts });
}

/** Compact samples of `text` for a window of fonts. Backend: figlet_gallery. */
export function figletGallery(
  text: string,
  fonts: string[],
  maxLines: number,
  maxCols: number,
): Promise<FigletSample[]> {
  return invoke("figlet_gallery", { text, fonts, maxLines, maxCols });
}

export function figletGetDefaults(): Promise<FigletDefaults> {
  return invoke("figlet_get_defaults");
}

export function figletSetDefaults(defaults: FigletDefaults): Promise<void> {
  return invoke("figlet_set_defaults", { defaults });
}

/** Generate all requested values in one call. Backend: faker_generate. */
export function fakerGenerate(spec: FakerSpec): Promise<FakerGenResult> {
  return invoke("faker_generate", {
    req: {
      generator: spec.generator,
      n: spec.n,
      locale: spec.locale ?? null,
      seed: spec.seed ?? null,
      args: spec.args ?? null,
      template: spec.template ?? null,
    },
  });
}

/** The selectable locales (code + label). Backend: faker_locales. */
export function fakerLocales(): Promise<FakerLocaleOption[]> {
  return invoke("faker_locales");
}

export function fakerGetDefaults(): Promise<FakerDefaults> {
  return invoke("faker_get_defaults");
}

export function fakerSetDefaults(defaults: FakerDefaults): Promise<void> {
  return invoke("faker_set_defaults", { defaults });
}

/** Paste generated text into the focused app; optionally store in history.
 *  Backend: paste_generated. */
export function pasteGenerated(text: string, saveHistory: boolean): Promise<void> {
  return invoke("paste_generated", { text, saveHistory });
}

// ── Security command builders (sec, v0.84.271) ────────────────────────
import type { SecCatalog, SecDefaults } from "./sec";

/** The pentest-tool catalogue (presets + flag help). Backend: sec_catalog. */
export function secCatalog(): Promise<SecCatalog> {
  return invoke("sec_catalog");
}

export function secGetDefaults(): Promise<SecDefaults> {
  return invoke("sec_get_defaults");
}

export function secSetDefaults(defaults: SecDefaults): Promise<void> {
  return invoke("sec_set_defaults", { defaults });
}

/** Open the user's terminal with `command` inserted (macOS; no tool subprocess).
 *  Backend: sec_open_in_terminal. `autoEnter=false` leaves it un-submitted. */
export function secOpenInTerminal(command: string, autoEnter: boolean): Promise<void> {
  return invoke("sec_open_in_terminal", { command, autoEnter });
}

/** Whether a path exists (wordlist existence check). Backend: sec_path_exists. */
export function secPathExists(path: string): Promise<boolean> {
  return invoke("sec_path_exists", { path });
}

// ── App launcher (Spotlight-like, macOS only in v0.37) ────────────────

export interface AppEntry {
  name: string;
  path: string;
  name_lower: string;
}

/** Return the cached app index (scanned once at startup). One-shot per
 *  popup mount; no polling. Empty on non-macOS. */
export function listApps(): Promise<AppEntry[]> {
  return invoke("list_apps");
}

/** Re-scan installed apps. Used by Settings → Apps → Refresh. Returns
 *  the new count. Also clears the icon cache. */
export function refreshApps(): Promise<number> {
  return invoke("refresh_apps");
}

/** Launch the app at `path` via macOS Launch Services. Activates the
 *  existing instance if the app is already running. */
export function launchApp(path: string): Promise<void> {
  return invoke("launch_app", { path });
}

/** Lazy icon fetch. Returns base64 PNG (128×128). First call per app
 *  shells out to `sips` (~50 ms); subsequent calls hit the in-memory
 *  cache (instant). */
export function getAppIcon(path: string): Promise<string> {
  return invoke("get_app_icon", { path });
}

// ── Timer (search-bar `timer N s|min|h`) ─────────────────────────────

export interface TimerView {
  id: number;
  label: string;
  remaining_secs: number;
  /** Wall-clock due time (ms since epoch). */
  fires_at_ms: number;
}

/** Start a new timer; backend spawns a worker thread that sleeps for
 *  `seconds` then fires macOS native notification + sound + emits a
 *  `timer-fired` event. Returns the new timer's id. */
export function startTimer(seconds: number, label: string): Promise<number> {
  return invoke("start_timer", { seconds, label });
}

/** Timer/alarm due at a wall-clock time (ms since epoch). */
export function startTimerAt(firesAtMs: number, label: string): Promise<number> {
  return invoke("start_timer_at", { firesAtMs, label });
}

/** Cancel an in-flight timer by id. Returns `true` if the id was
 *  active (was cancelled), `false` if it was unknown (already fired). */
export function cancelTimer(id: number): Promise<boolean> {
  return invoke("cancel_timer", { id });
}

/** Snapshot of currently-active timers. Used by the footer indicator
 *  to show count + (future) inline cancel buttons. */
export function listTimers(): Promise<TimerView[]> {
  return invoke("list_timers");
}

// ── Finder selection (macOS) ──────────────────────────────────────────

/** One item in the current Finder selection. `is_image` is a cheap
 *  extension test — good enough to decide whether to surface the
 *  Resize action. `size_bytes` is `null` when stat fails. */
export interface FinderItem {
  path: string;
  name: string;
  size_bytes: number | null;
  is_image: boolean;
}

/** Read the current Finder selection. Returns an empty list if
 *  nothing is selected. On macOS without Automation→Finder TCC
 *  permission this rejects with `"finder.automation_denied"`, which
 *  the frontend surfaces as a tailored "open System Settings" banner. */
export function getFinderSelection(): Promise<FinderItem[]> {
  return invoke("get_finder_selection");
}

/** Resize an image file with Lanczos3, writing the output next to
 *  the source as `<stem>-<W>x<H>.<ext>`. Returns the absolute path
 *  of the written file. */
export function resizeFile(path: string, width: number, height: number): Promise<string> {
  return invoke("resize_file", { path, width, height });
}

/** Dimensions + format of one selected file, for the `rz` preview. Every field
 *  is optional: an unreadable file is REPORTED, never silently dropped. */
export interface ImageInfo {
  path: string;
  width: number | null;
  height: number | null;
  format: string | null;
}

/** Dimensions of the clipboard image, or null when there is none. */
export function clipboardImageSize(): Promise<[number, number] | null> {
  return invoke("clipboard_image_size");
}

/** Header-only probe (no decode) of the given paths -- see the `rz` preview. */
export function imageSizes(paths: string[]): Promise<ImageInfo[]> {
  return invoke("image_sizes", { paths });
}

/** Optimise a single PNG file losslessly with oxipng. Writes the
 *  result next to the source as `<stem>-optim.png`. Returns the output
 *  path + before/after byte counts. Non-PNG sources reject with a
 *  clear error (oxipng is PNG-only). */
export function optimizeFile(
  path: string,
): Promise<{ path: string; before_bytes: number; after_bytes: number }> {
  return invoke("optimize_file", { path });
}

export interface ConvertPngResult {
  path: string;
  width: number;
  height: number;
  bytes: number;
}

/** Convert a single WebP, SVG, JPEG, GIF or BMP file into a sibling PNG
 *  (`<stem>.png`, or `<stem> 2.png` if taken). Backend: `commands::convert_to_png_file`. */
export function convertToPngFile(path: string): Promise<ConvertPngResult> {
  return invoke("convert_to_png_file", { path });
}

export interface NoSpeakerStatus {
  available: boolean;
  playing: boolean;
  preset: string | null;
  label: string | null;
  hz: number;
  progress: number;
  error: string | null;
}

/** Query Force Touch trackpad haptic-audio availability & playback state. */
export function nospeakerStatus(): Promise<NoSpeakerStatus> {
  return invoke("nospeaker_status");
}

/** Start playing a NoSpeaker preset (`melody`, `sweep`, `scale`, `beat`, `say`). */
export function nospeakerPlay(preset: string, text?: string): Promise<NoSpeakerStatus> {
  return invoke("nospeaker_play", { preset, text: text ?? null });
}

/** Stop any active NoSpeaker trackpad playback immediately. */
export function nospeakerStop(): Promise<NoSpeakerStatus> {
  return invoke("nospeaker_stop");
}

/** Create a file named `name` in the frontmost Finder/Explorer window's folder
 *  (or the Desktop if no window is open), optionally with `content` written into
 *  it (`touch <name> > <text>`). Returns the absolute path created. Needs the
 *  Automation→Finder TCC grant on macOS. Backend: `commands::finder_touch`. */
export function finderTouch(name: string, content = "", append = false): Promise<string> {
  return invoke("finder_touch", { name, content, append });
}

/** Create a folder named `name` in the frontmost Finder window's folder.
 *  Returns the absolute path created. Backend: `commands::finder_mkdir`. */
export function finderMkdir(name: string): Promise<string> {
  return invoke("finder_mkdir", { name });
}

/** Read the persisted theme preference — `"light"`, `"dark"`,
 *  `"apple-dark"`, or `"system"`. Defaults to `"system"` on a fresh install.
 *  Backend: `commands::get_theme_preference`. */
export function getThemePreference(): Promise<string> {
  return invoke("get_theme_preference");
}

/** Persist the theme preference. The backend rejects anything outside the
 *  whitelist. Backend: `commands::set_theme_preference`. */
export function setThemePreference(theme: string): Promise<void> {
  return invoke("set_theme_preference", { theme });
}

export interface HighlightColors {
  /** Primary highlight (`--color-accent`), `#rrggbb` or `""` for theme default. */
  accent: string;
  /** Command/calculator highlight (`--color-command`), `#rrggbb` or `""` for theme default. */
  command: string;
}

/** Read custom highlight colours (empty string = follow active theme). */
export function getHighlightColors(): Promise<HighlightColors> {
  return invoke("get_highlight_colors");
}

/** Persist custom highlight colours (`#rrggbb` or `""` for theme default). */
export function setHighlightColors(accent: string, command: string): Promise<void> {
  return invoke("set_highlight_colors", { accent, command });
}

/** App language: stored preference (system/en/de), the language the app
 *  shows, and the OS language. Backend: `commands::get_language`. */
export function getLanguage(): Promise<import("./i18n").LanguageInfo> {
  return invoke("get_language");
}

/** Persist the language preference; every window switches live via the
 *  `language-changed` event. Backend: `commands::set_language`. */
export function setLanguage(setting: import("./i18n").LangSetting): Promise<import("./i18n").LanguageInfo> {
  return invoke("set_language", { setting });
}

/** Master toggle for UI feedback sounds (expand click, OCR, screenshot,
 *  record start/stop, copy). Defaults to `true`. Backend:
 *  `commands::get_sound_enabled`. */
export function getSoundEnabled(): Promise<boolean> {
  return invoke("get_sound_enabled");
}

/** Persist + apply the feedback-sound toggle (takes effect immediately,
 *  no relaunch). Backend: `commands::set_sound_enabled`. */
/** Screenshot shutter style: "snap" (default) | "dslr" | "switch" | "off". */
/** A cue with a selectable sound besides the screenshot. */
export type SoundCue = "ocr" | "expand";
export interface CueSound {
  style: string;
  /** Every style, default first, "off" last. */
  styles: string[];
}
export function getCueSound(cue: SoundCue): Promise<CueSound> {
  return invoke("get_cue_sound", { cue });
}
/** Persists the style; the backend plays it once as a preview. */
export function setCueSound(cue: SoundCue, style: string): Promise<CueSound> {
  return invoke("set_cue_sound", { cue, style });
}

export type ScreenshotSoundStyle = "camera" | "snap" | "dslr" | "switch" | "off";

export function getScreenshotSound(): Promise<ScreenshotSoundStyle> {
  return invoke("get_screenshot_sound");
}

/** Persist + apply the style; the backend plays the new sound once as preview. */
export function setScreenshotSound(style: ScreenshotSoundStyle): Promise<ScreenshotSoundStyle> {
  return invoke("set_screenshot_sound", { style });
}

export function setSoundEnabled(enabled: boolean): Promise<void> {
  return invoke("set_sound_enabled", { enabled });
}

/** Popup overlay size — one of `"small"`, `"medium"`, `"large"`. Defaults
 *  to `"medium"` (the 700×500 the window ships with). Backend:
 *  `commands::get_window_size_preference`. */
export function getWindowSizePreference(): Promise<string> {
  return invoke("get_window_size_preference");
}

/** Persist the popup size and resize the live window. The backend rejects
 *  anything that isn't one of the three presets. Backend:
 *  `commands::set_window_size_preference`. */
export function setWindowSizePreference(size: string): Promise<void> {
  return invoke("set_window_size_preference", { size });
}

// ── Status toast (v0.51.0+) ────────────────────────────────────────────

/** Payload rendered by the transient on-screen status-toast window. */
export interface StatusToast {
  kind: string;
  on: boolean;
  title: string;
  subtitle: string;
}

/** Pull the latest status-toast payload (read by the toast window on
 *  mount + on each `status-toast-changed` event). */
export function getStatusToast(): Promise<StatusToast | null> {
  return invoke("get_status_toast");
}

/** Hide the toast window — called by its own auto-dismiss timer. */
export function hideStatusToast(): Promise<void> {
  return invoke("hide_status_toast");
}

/** The volume HUD's clickable rect (window-local CSS px), or null for a fully
 *  click-through toast (v0.197.0). */
export function statusToastHitRect(
  rect: { x: number; y: number; width: number; height: number } | null,
): Promise<void> {
  return invoke("status_toast_hit_rect", { rect });
}

/** After a drag on the volume HUD: hand key focus back (unless the popup is open). */
export function statusToastReleaseFocus(): Promise<void> {
  return invoke("status_toast_release_focus");
}

export function deleteEntry(id: number): Promise<void> {
  return invoke("delete_entry", { id });
}

/** Pin / unpin a clipboard entry (floats to top, exempt from pruning). */
export function setClipPinned(id: number, pinned: boolean): Promise<void> {
  return invoke("set_clip_pinned", { id, pinned });
}

/** Attach / update / clear a note on a clipboard entry ("" clears it). Noted
 *  entries are highlighted in the list and exempt from pruning. */
export function setClipNote(id: number, note: string): Promise<void> {
  return invoke("set_clip_note", { id, note });
}

export interface ClipboardPrivacy {
  /** Comma/newline-separated app-name substrings never captured from. */
  exclude_apps: string;
  /** Seconds after a copy to auto-wipe the clipboard (0 = off). */
  auto_clear_seconds: number;
}
export function getClipboardPrivacy(): Promise<ClipboardPrivacy> {
  return invoke("get_clipboard_privacy");
}
export function setClipboardPrivacy(p: ClipboardPrivacy): Promise<void> {
  return invoke("set_clipboard_privacy", {
    excludeApps: p.exclude_apps,
    autoClearSeconds: p.auto_clear_seconds,
  });
}

export function clearHistory(): Promise<void> {
  return invoke("clear_history");
}

export function toggleCapture(paused: boolean): Promise<void> {
  return invoke("toggle_capture", { paused });
}

export function getCaptureState(): Promise<boolean> {
  return invoke("get_capture_state");
}

export function hidePopup(): Promise<void> {
  return invoke("hide_popup");
}

/** Write `text` to the OS clipboard and paste it into the previously
 *  active app. Used by the inline calculator. */
export function pasteText(text: string): Promise<void> {
  return invoke("paste_text", { text });
}

/** Tell the backend to (not) auto-hide the popup on blur. Use while a
 *  native modal (file dialog) is open, then reset to `false`. */
export function setSuppressHide(suppress: boolean): Promise<void> {
  return invoke("set_suppress_hide", { suppress });
}

/** Persisted: does clicking outside the popup close it? Default true. */
export function getPopupCloseOnBlur(): Promise<boolean> {
  return invoke("get_popup_close_on_blur");
}

/** Set + persist the click-outside behaviour (live effect, no restart). */
export function setPopupCloseOnBlur(close: boolean): Promise<void> {
  return invoke("set_popup_close_on_blur", { close });
}

// ── Snippets ─────────────────────────────────────────────────────────────────

export function listSnippets(): Promise<Snippet[]> {
  return invoke("list_snippets");
}

/** Snippet count + on-disk footprint (bytes of the stored, encrypted columns). */
export interface SnippetStorage {
  count: number;
  bytes: number;
}

export function getSnippetStorage(): Promise<SnippetStorage> {
  return invoke("get_snippet_storage");
}

export function findSnippets(query: string): Promise<Snippet[]> {
  return invoke("find_snippets", { query });
}

/** Pass id = null to create, id = number to update. Returns the snippet id.
 *  categoryId = null puts the snippet in no group ("Ungrouped"). */
export function upsertSnippet(
  id: number | null,
  abbreviation: string,
  title: string,
  body: string,
  categoryId: number | null = null,
): Promise<number> {
  return invoke("upsert_snippet", { id, abbreviation, title, body, categoryId });
}

export function deleteSnippet(id: number): Promise<void> {
  return invoke("delete_snippet", { id });
}

// ── Snippet categories (groups) ───────────────────────────────────────────────

export interface SnippetCategory {
  id: number;
  name: string;
  sort_order: number;
  /** Number of snippets currently in this group. */
  count: number;
}

export function listSnippetCategories(): Promise<SnippetCategory[]> {
  return invoke("list_snippet_categories");
}

/** Create a group (or return the existing one if the name is taken). Returns its id. */
export function createSnippetCategory(name: string): Promise<number> {
  return invoke("create_snippet_category", { name });
}

export function renameSnippetCategory(id: number, name: string): Promise<void> {
  return invoke("rename_snippet_category", { id, name });
}

/** Delete a group. Its snippets are *ungrouped*, never deleted. */
export function deleteSnippetCategory(id: number): Promise<void> {
  return invoke("delete_snippet_category", { id });
}

/** Persist a new group order (array of category ids, top to bottom). */
export function reorderSnippetCategories(ids: number[]): Promise<void> {
  return invoke("reorder_snippet_categories", { ids });
}

/** Assign a snippet to a group (categoryId = null → ungroup). */
export function setSnippetCategory(id: number, categoryId: number | null): Promise<void> {
  return invoke("set_snippet_category", { id, categoryId });
}

export function pasteSnippet(id: number): Promise<void> {
  return invoke("paste_snippet", { id });
}

export interface ImportResult {
  imported: number;
  skipped: number;
  errors: string[];
}

/** Import snippets from a JSON string. Existing abbreviations get overwritten. */
export function importSnippets(json: string): Promise<ImportResult> {
  return invoke("import_snippets", { json });
}

/** Read a JSON file from the given path and import its snippets. Accepts a full
 *  IR backup (only its snippets + groups are applied), a snippets-only backup,
 *  or the lean `[{abbreviation,title,body}]` shape. Used by the file picker AND
 *  the Snippets-tab drag-and-drop. */
export function importSnippetsFromFile(path: string): Promise<ImportResult> {
  return invoke("import_snippets_from_file", { path });
}

/** Write all snippets + their groups to `path` as a snippets-only backup
 *  document — the exchange format for editing them in another app. Returns the
 *  number of snippets written. */
export function exportSnippetsToFile(path: string): Promise<number> {
  return invoke("export_snippets_to_file", { path });
}

/** Re-import the bundled default AI-prompt snippets. Existing snippets
 *  sharing an `abbreviation` get overwritten; user-added snippets with
 *  distinct abbreviations are untouched. Surfaced via the Snippets-tab
 *  "Restore defaults" button. */
export function restoreDefaultPrompts(): Promise<ImportResult> {
  return invoke("restore_default_prompts");
}

// ── Notes ────────────────────────────────────────────────────────────────────

export function listNotes(): Promise<Note[]> {
  return invoke("list_notes");
}

export function listNoteCategories(): Promise<string[]> {
  return invoke("list_note_categories");
}

/** Promote a clipboard entry to a persistent note. Returns the new note id. */
export function saveClipAsNote(
  clipId: number,
  title: string,
  category: string,
): Promise<number> {
  return invoke("save_clip_as_note", { clipId, title, category });
}

/** Create a from-scratch text note. Returns the new note id. */
export function createNote(
  title: string,
  body: string,
  category: string,
): Promise<number> {
  return invoke("create_note", { title, body, category });
}

/** Update a note's title / body / category. Body edits are ignored for
 *  image and files notes (the backend short-circuits). */
export function updateNote(
  id: number,
  title: string,
  body: string,
  category: string,
): Promise<void> {
  return invoke("update_note", { id, title, body, category });
}

export function deleteNote(id: number): Promise<void> {
  return invoke("delete_note", { id });
}

export function clearNotes(): Promise<void> {
  return invoke("clear_notes");
}

export function pasteNote(id: number): Promise<void> {
  return invoke("paste_note", { id });
}

// ── Backup (full app export / import) ────────────────────────────────────────

export interface BackupExportOptions {
  includeHistory?: boolean;
  includeSnippets?: boolean;
  includeNotes?: boolean;
  includeTotp?: boolean;
  includeSettings?: boolean;
  /** Timesheet tracking data — opt-in (bumps the file format to v3). */
  includeTimesheet?: boolean;
  /** If set, encrypt the backup with this password (AES-256-GCM + Argon2id). */
  password?: string;
}

/** Returns a pretty-printed JSON string (or encrypted envelope if password
 *  is provided). Each section is included only when the corresponding flag
 *  is true (or undefined — defaults to true for backwards compatibility). */
export function exportBackup(opts: BackupExportOptions = {}): Promise<string> {
  return invoke("export_backup", {
    includeHistory: opts.includeHistory ?? true,
    includeSnippets: opts.includeSnippets ?? true,
    includeNotes: opts.includeNotes ?? true,
    includeTotp: opts.includeTotp ?? true,
    includeSettings: opts.includeSettings ?? true,
    includeTimesheet: opts.includeTimesheet ?? false,
    password: opts.password ?? null,
  });
}

/** Build the backup JSON (with the same selective semantics as
 *  `exportBackup`) and write it directly to `path`. Returns the number
 *  of bytes written. */
export function saveBackupToFile(
  path: string,
  opts: BackupExportOptions = {},
): Promise<number> {
  return invoke("save_backup_to_file", {
    path,
    includeHistory: opts.includeHistory ?? true,
    includeSnippets: opts.includeSnippets ?? true,
    includeNotes: opts.includeNotes ?? true,
    includeTotp: opts.includeTotp ?? true,
    includeSettings: opts.includeSettings ?? true,
    includeTimesheet: opts.includeTimesheet ?? false,
    password: opts.password ?? null,
  });
}

/** Check if a backup file is encrypted (requires password to import). */
export function isBackupEncrypted(path: string): Promise<boolean> {
  return invoke("is_backup_encrypted", { path });
}

// ── Text expander ────────────────────────────────────────────────────────────

export interface ExpanderConfig {
  enabled: boolean;
  /** Tauri shortcut string, e.g. "Alt+Backquote", "Ctrl+Shift+E". */
  hotkey: string;
  /** True if the OS has granted Inspector Rust permission to synthesize keyboard
   *  events. macOS: Accessibility. Other OSes: always true. */
  accessibility_granted: boolean;
}

export function getExpanderConfig(): Promise<ExpanderConfig> {
  return invoke("get_expander_config");
}

/** Persist a new expander config and re-register the hotkey. The backend
 *  validates the hotkey string and errors out *before* writing settings if
 *  it's malformed, so the previous registration stays intact on failure. */
export function setExpanderConfig(
  enabled: boolean,
  hotkey: string,
): Promise<ExpanderConfig> {
  return invoke("set_expander_config", { enabled, hotkey });
}

/** Programmatically trigger an expand-at-cursor cycle. Used by the
 *  "Test now" button in settings. */
export function triggerExpandAtCursor(): Promise<void> {
  return invoke("trigger_expand_at_cursor");
}

// ── Passive auto-expansion (aText-style, v0.56.0) ──────────────────────────────

export type AutoExpandTrigger = "delimiter" | "immediate";

export interface AutoExpandConfig {
  /** Master on/off for the passive keystroke monitor. */
  enabled: boolean;
  /** When a complete abbreviation expands: after a delimiter (default) or
   *  the instant it's typed. */
  trigger: AutoExpandTrigger;
  /** Match abbreviations case-sensitively (default false). */
  match_case: boolean;
  /** Let an abbreviation fire even when glued to a longer word (default false). */
  expand_inside_words: boolean;
  /** A single Backspace right after an expansion restores the abbreviation. */
  undo_enabled: boolean;
}

export function getAutoExpandConfig(): Promise<AutoExpandConfig> {
  return invoke("get_auto_expand_config");
}

// ── Cloud sync with cue (cue.celox.io) ───────────────────────────────────────

export interface SyncConfig {
  /** Master on/off for the background sync worker. */
  enabled: boolean;
  /** cue base URL (default https://cue.celox.io). */
  url: string;
  /** Per-user sync token, generated in cue → Settings → Snippet-Sync. */
  token: string;
}

export interface SyncStatus {
  /** Last successful cycle (ms epoch), 0 = never. */
  last_ms: number;
  /** Empty when the last cycle succeeded. */
  last_error: string;
}

export function getSyncConfig(): Promise<SyncConfig> {
  return invoke("get_sync_config");
}

export function setSyncConfig(config: SyncConfig): Promise<SyncConfig> {
  return invoke("set_sync_config", { config });
}

export function getSyncStatus(): Promise<SyncStatus> {
  return invoke("get_sync_status");
}

export function syncNow(): Promise<void> {
  return invoke("sync_now");
}

// ── Device sync (shared folder, v0.139.0) ───────────────────────────────────

export interface DeviceSyncConfig {
  /** Master on/off. Default OFF — disabled means no thread work at all. */
  enabled: boolean;
  /** Absolute path of the shared folder (default: iCloud Drive). */
  folder: string;
  /** 2FA secrets travel only when this is ticked. Default off. */
  include_totp: boolean;
}

export interface DeviceSyncStatus {
  last_ms: number;
  last_error: string;
  device_id: string;
  /** Other devices' files currently in the folder. */
  peers: number;
  has_passphrase: boolean;
  folder_ok: boolean;
}

export interface DeviceSyncStats {
  peers_read: number;
  clips: number;
  snippets: number;
  notes: number;
  totp: number;
  published: boolean;
  skipped: string[];
}

export function getDeviceSyncConfig(): Promise<DeviceSyncConfig> {
  return invoke("get_device_sync_config");
}
export function setDeviceSyncConfig(config: DeviceSyncConfig): Promise<void> {
  return invoke("set_device_sync_config", { config });
}
export function getDeviceSyncStatus(): Promise<DeviceSyncStatus> {
  return invoke("get_device_sync_status");
}
/** Stored in THIS Mac's keychain; the same phrase must be entered on each. */
export function setDeviceSyncPassphrase(passphrase: string): Promise<void> {
  return invoke("set_device_sync_passphrase", { passphrase });
}
export function deviceSyncNow(): Promise<DeviceSyncStats> {
  return invoke("device_sync_now");
}

// ── Auto-backup — scheduled encrypted snapshots to a folder (v0.170.0) ──────

export interface AutoBackupConfig {
  enabled: boolean;
  /** Absolute destination folder (e.g. a Google Drive / iCloud folder). */
  folder: string;
  interval_min: number;
  /** How many timestamped snapshots to keep (older ones are pruned). */
  keep: number;
  encrypt: boolean;
  /** Clipboard history is the size driver; everything else is always included. */
  include_history: boolean;
  include_timesheet: boolean;
}
export interface AutoBackupStatus {
  last_ms: number;
  last_check_ms: number;
  next_check_ms: number;
  last_error: string;
  encrypt: boolean;
  has_password: boolean;
  folder_ok: boolean;
  snapshot_count: number;
}
export interface AutoBackupSnapshot {
  path: string;
  name: string;
  ts_ms: number;
  bytes: number;
  encrypted: boolean;
  /** Computer name of the Mac that wrote it; null for files from before v0.243.0. */
  device: string | null;
  /** Written by this Mac. */
  own: boolean;
}
export interface AutoBackupCycleOutcome {
  wrote: boolean;
  unchanged: boolean;
  bytes: number;
  pruned: number;
  path: string | null;
}

export function getAutoBackupConfig(): Promise<AutoBackupConfig> {
  return invoke("get_auto_backup_config");
}
export function setAutoBackupConfig(config: AutoBackupConfig): Promise<void> {
  return invoke("set_auto_backup_config", { config });
}
export function getAutoBackupStatus(): Promise<AutoBackupStatus> {
  return invoke("get_auto_backup_status");
}
/** Stored only in this Mac's keychain — never in a file or the settings table. */
export function setAutoBackupPassword(password: string): Promise<void> {
  return invoke("set_auto_backup_password", { password });
}
export function autoBackupListSnapshots(): Promise<AutoBackupSnapshot[]> {
  return invoke("auto_backup_list_snapshots");
}
export function autoBackupNow(): Promise<AutoBackupCycleOutcome> {
  return invoke("auto_backup_now");
}
export function autoBackupRestore(
  path: string,
  password: string | null,
  replace: boolean,
): Promise<BackupImportResult> {
  return invoke("auto_backup_restore", { path, password, replace });
}

/** Result of the live connection probe (Settings → Cloud-Sync checkmarks). */
export interface SyncProbe {
  /** The server answered HTTP at all. */
  reachable: boolean;
  /** The token was accepted (only meaningful when `reachable`). */
  authorized: boolean;
  /** Failure detail; "" when everything is fine. */
  message: string;
}

/** Probe the configured cue server + token — async, runs off the main thread. */
export function syncTestConnection(): Promise<SyncProbe> {
  return invoke("sync_test_connection");
}

/** Touchpad-gesture config (BetterTouchTool-style; opt-in, off by default).
 *  3-finger swipe up/down → volume, 3-finger tap → mute. */
export interface GestureConfig {
  enabled: boolean;
  fingers: number;
  volume_step: number;
  /** Tip-tap tab switching (rest one finger, tap another left/right). */
  tiptap: boolean;
  /** Suppress volume/mute for ~0.5 s after a keystroke (default on). */
  typing_guard: boolean;
  /** Per-gesture switches (default on). */
  volume: boolean;
  mute: boolean;
  /** Gesture-guard thresholds (all four levels); defaults reproduce the
   *  historic recogniser. Carried along unchanged when other fields are saved. */
  guard: GestureGuardConfig;
}

/** Edge zones as fractions of the pad (0.05 = 5 %). */
export interface GestureEdgeZones {
  left: number;
  right: number;
  top: number;
  bottom: number;
}

/** Mirrors `gestures::guard::GuardConfig`. */
export interface GestureGuardConfig {
  settle_ms: number;
  palm_size: number;
  palm_major: number;
  thumb_ratio: number;
  thumb_min_size: number;
  thumb_zone: number;
  edges_builtin: GestureEdgeZones;
  edges_external: GestureEdgeZones;
  palm_blocks_all: boolean;
  typing_single_ms: number;
  typing_burst_ms: number;
  burst_gap_ms: number;
  release_by_center: boolean;
  center_size: number;
  constant_count: boolean;
  coherence_min: number;
  swipe_min_move: number;
  early_min_move: number;
  min_speed: number;
  evenness_min: number;
  tap_window_ms: number;
  tap_hold_max_ms: number;
  tap_max_move: number;
  cooldown_ms: number;
}

export function getGestureConfig(): Promise<GestureConfig> {
  return invoke("get_gesture_config");
}

/** Persist a new gesture config and (re)start/stop the OS capture source. */
export function setGestureConfig(config: GestureConfig): Promise<GestureConfig> {
  return invoke("set_gesture_config", { config });
}

/** Recorder state for gesture traces. */
export interface GestureRecordStatus {
  recording: boolean;
  remaining_ms: number;
  frames: number;
}

/** A saved gesture trace (touch data + key-down times only). */
export interface GestureTraceFile {
  name: string;
  bytes: number;
  /** Saved by the "that was unintended" hotkey (last 3 s). */
  unintended: boolean;
}

/** One replayed outcome of a saved trace. */
export interface GestureReplayRow {
  t_ms: number;
  via: "frame" | "tick" | "tip_tap" | "external" | "click";
  /** Guard level that decided. */
  level: "classify" | "spatial" | "typing" | "plausibility" | "config";
  kind: string;
  fingers: number;
  /** `dispatched`, a guard reason (`typing_guard`, `finger_count_changed`, …),
   *  `config:<reason>` or `unmapped`. */
  verdict: string;
  action: string | null;
}

/** Record the raw touch frames for `secs` seconds (macOS). */
export function gestureRecordStart(secs: number): Promise<void> {
  return invoke("gesture_record_start", { secs });
}

export function gestureRecordStatus(): Promise<GestureRecordStatus> {
  return invoke("gesture_record_status");
}

export function gestureTraceList(): Promise<GestureTraceFile[]> {
  return invoke("gesture_trace_list");
}

/** Replay a saved trace against the current config. */
export function gestureTraceReplay(name: string): Promise<GestureReplayRow[]> {
  return invoke("gesture_trace_replay", { name });
}

/** Live view of the `gestures` panel (gesture guard Phase 4). */
export type GestureTouchClass = "unclear" | "finger" | "thumb" | "palm";
export type GestureLevel = "classify" | "spatial" | "typing" | "plausibility" | "config";
export type GestureKindName =
  | "swipe_up"
  | "swipe_down"
  | "swipe_left"
  | "swipe_right"
  | "tap"
  | "tip_tap_left"
  | "tip_tap_right"
  | "tap_top_left"
  | "tap_top_right"
  | "tap_bottom_left"
  | "tap_bottom_right"
  | "double_tap"
  | "click"
  | "pinch_in"
  | "pinch_out"
  | "rotate_left"
  | "rotate_right";

export interface GestureLiveTouch {
  id: number;
  /** 0..1, y grows downwards. */
  x: number;
  y: number;
  /** Ellipse axes (≈ mm) and angle (radians). */
  major: number;
  minor: number;
  angle: number;
  size: number;
  class: GestureTouchClass;
  in_edge: boolean;
}

export interface GestureLiveFrame {
  at_ms: number;
  device: number;
  touches: GestureLiveTouch[];
}

export interface GestureDeviceInfo {
  builtin: boolean | null;
  width_mm: number | null;
  height_mm: number | null;
}

export interface GestureLogEntry {
  seq: number;
  at_ms: number;
  device: number;
  level: GestureLevel;
  verdict: string;
  accepted: boolean;
  kind: GestureKindName | null;
  fingers: number | null;
  action: string | null;
  via: "frame" | "tick" | "tip_tap" | "external" | "click" | null;
  touch_id: number | null;
}

export interface GestureLiveSnapshot {
  contacts_supported: boolean;
  running: boolean;
  now_ms: number;
  frame: GestureLiveFrame | null;
  typing_block: boolean;
  await_center: boolean;
  devices: GestureDeviceInfo[];
  /** Newest first, at most 20. */
  log: GestureLogEntry[];
  recording: GestureRecordStatus;
  calibration: GestureCalibrationStatus;
}

/** What one calibration step measured (`gestures::calibrate::StepStats`). */
export interface GestureStepStats {
  count: number;
  size_p10: number;
  size_p90: number;
  ratio_p10: number;
  ratio_p90: number;
  y_p10: number;
}

/** One proposed threshold; `key` is a field of the guard config. */
export interface GestureCalibrationChange {
  key: "palm_size" | "thumb_ratio" | "thumb_min_size" | "thumb_zone";
  current: number;
  proposed: number;
}

export interface GestureCalibrationProposal {
  device: GestureDeviceInfo | null;
  palm: GestureStepStats | null;
  thumb: GestureStepStats | null;
  finger: GestureStepStats | null;
  changes: GestureCalibrationChange[];
  warnings: string[];
}

export type GestureCalibrationPhase =
  | { phase: "countdown"; remaining_ms: number }
  | { phase: "step"; step: number; steps: number; remaining_ms: number; step_ms: number }
  | { phase: "finished" };

export type GestureCalibrationStatus =
  | { state: "idle" }
  | { state: "running"; phase: GestureCalibrationPhase }
  | { state: "done"; proposal: GestureCalibrationProposal }
  | { state: "failed"; error: string };

/** Poll the live view (~30 Hz while the panel is visible). */
export function gestureLive(): Promise<GestureLiveSnapshot> {
  return invoke("gesture_live");
}

/** Save guard thresholds; macOS applies them to the running capture in place. */
export function gestureSetGuard(guard: GestureGuardConfig): Promise<GestureConfig> {
  return invoke("gesture_set_guard", { guard });
}

/** The guard's default thresholds (Rust `Default`). */
export function gestureDefaultGuard(): Promise<GestureGuardConfig> {
  return invoke("gesture_default_guard");
}

/** Gesture → action bindings (Settings → Touchpad gestures). */
export function gestureBindingsGet(): Promise<GestureBindingsView> {
  return invoke("gesture_bindings_get");
}
/** Save the whole list; the running capture uses it from the next gesture. */
/** Allow the stored script of one rule on this Mac (`scope`: gesture | logi | keys). */
export function actionsApprove(scope: "gesture" | "logi" | "keys" | "mouse" | "modkeys", id: string, seen: string[]): Promise<void> {
  return invoke("actions_approve", { scope, id, seen });
}

export function gestureBindingsSet(bindings: GestureBinding[]): Promise<GestureBindingsView> {
  return invoke("gesture_bindings_set", { bindings });
}
/** Back to the built-in set. */
export function gestureBindingsReset(): Promise<GestureBindingsView> {
  return invoke("gesture_bindings_reset");
}
/** "Show the gesture": while on, gestures are logged but not performed (max 15 s). */
export function gestureCapture(on: boolean): Promise<void> {
  return invoke("gesture_capture", { on });
}
/** The id an app-specific binding matches (macOS bundle id). */
export function appBundleId(path: string): Promise<string | null> {
  return invoke("app_bundle_id", { path });
}

export function gestureLiveClear(): Promise<void> {
  return invoke("gesture_live_clear");
}

/** Delete one saved recording. */
export function gestureTraceDelete(name: string): Promise<void> {
  return invoke("gesture_trace_delete", { name });
}

/** Delete every saved recording; resolves to how many. */
export function gestureTraceDeleteAll(): Promise<number> {
  return invoke("gesture_trace_delete_all");
}

/** Start the guided calibration (macOS); progress comes with `gestureLive`. */
export function gestureCalibrateStart(): Promise<void> {
  return invoke("gesture_calibrate_start");
}

/** Stop a calibration or discard its proposal. */
export function gestureCalibrateCancel(): Promise<void> {
  return invoke("gesture_calibrate_cancel");
}

/** Save the calibration's proposal onto the current thresholds. */
export function gestureCalibrateApply(): Promise<GestureConfig> {
  return invoke("gesture_calibrate_apply");
}

/** A configurable global action hotkey (OCR, screenshot, timesheet, …). */
export interface ActionHotkey {
  id: string;
  label: string;
  /** Effective binding spec ("" = disabled). */
  shortcut: string;
  default: string;
  is_default: boolean;
}

export function listActionHotkeys(): Promise<ActionHotkey[]> {
  return invoke("list_action_hotkeys");
}

/** Bind (or clear, with empty `shortcut`) an action hotkey. Rejects with a
 *  human message on conflict / parse failure. */
export function setActionHotkey(id: string, shortcut: string): Promise<void> {
  return invoke("set_action_hotkey", { id, shortcut });
}

export function resetActionHotkey(id: string): Promise<void> {
  return invoke("reset_action_hotkey", { id });
}

/** Window snapping (drag a window to a screen edge to snap it; macOS, opt-in). */
export interface WindowSnapConfig {
  enabled: boolean;
  /** Dwell (ms) before an edge zone arms — preview + snap only after the
   *  cursor rests in the zone this long; 0 = instant (v0.165.0). */
  dwell_ms: number;
}

export function getWindowSnapConfig(): Promise<WindowSnapConfig> {
  return invoke("get_window_snap_config");
}

export function setWindowSnapConfig(config: WindowSnapConfig): Promise<WindowSnapConfig> {
  return invoke("set_window_snap_config", { config });
}

/** Cursor wrap-around ("Infinity Monitor"): the pointer reappears on the
 *  opposite outer edge of the display arrangement. On by default; macOS only. */
export interface CursorWrapConfig {
  enabled: boolean;
  left: boolean;
  right: boolean;
  top: boolean;
  bottom: boolean;
  /** Points near a corner (along the pressed edge) where wrapping is suppressed
   *  so macOS Hot Corners stay reachable. */
  corner_deadzone_px: number;
  /** Wrap even while a mouse button is held (a drag). Off by default. */
  wrap_during_drag: boolean;
}

export function getCursorWrapConfig(): Promise<CursorWrapConfig> {
  return invoke("get_cursor_wrap_config");
}

export function setCursorWrapConfig(config: CursorWrapConfig): Promise<CursorWrapConfig> {
  return invoke("set_cursor_wrap_config", { config });
}

/** boom — system-wide audio enhancement (macOS, driverless). */
export interface BoomEffects {
  bass: number;
  fidelity: number;
  ambience: number;
  clarity: number;
  night: number;
}

export interface BoomConfig {
  enabled: boolean;
  preset: string;
  preamp_db: number;
  band_gains_db: number[];
  boost_pct: number;
  controlled_boost: boolean;
  effects: BoomEffects;
}

export interface BoomPreset {
  name: string;
  group: string;
  gains: number[];
}

export function boomAvailable(): Promise<boolean> {
  return invoke("boom_available");
}

/** Whether the "boom Audio" virtual driver is installed + loaded. */
export function boomDriverInstalled(): Promise<boolean> {
  return invoke("boom_driver_installed");
}

/** Install the bundled driver (admin prompt + coreaudiod restart). */
export function boomInstallDriver(): Promise<void> {
  return invoke("boom_install_driver");
}

/** Uninstall the driver (admin prompt + coreaudiod restart). */
export function boomUninstallDriver(): Promise<void> {
  return invoke("boom_uninstall_driver");
}

export function boomPresets(): Promise<BoomPreset[]> {
  return invoke("boom_presets");
}

/** Live level-meter readout (input/output RMS 0..1 + clip + output-mute). */
export interface BoomLevels {
  input: number;
  output: number;
  clip: boolean;
  /** boom Audio's output is muted — the "why is it silent" flag. */
  muted: boolean;
}

export function boomLevels(): Promise<BoomLevels> {
  return invoke("boom_levels");
}

/** Clear the mute on both bridge devices (boom panel's Unmute button). */
export function boomUnmute(): Promise<boolean> {
  return invoke("boom_unmute");
}

export function getBoomConfig(): Promise<BoomConfig> {
  return invoke("get_boom_config");
}

export function setBoomConfig(config: BoomConfig): Promise<BoomConfig> {
  return invoke("set_boom_config", { config });
}

// ── snitch — network monitor + best-effort per-app blocker (macOS) ──────────
export interface SnitchApp {
  key: string;
  command: string;
  pids: number[];
  connection_count: number;
  remotes: string[];
  blocked: boolean;
}
export interface SnitchConnection {
  pid: number;
  command: string;
  proto: string;
  remote_ip: string;
  remote_port: number;
  v6: boolean;
}
export interface GeoLocation {
  ip: string;
  lat: number;
  lon: number;
  country: string;
  city: string;
  isp: string;
}
export function snitchListApps(): Promise<SnitchApp[]> {
  return invoke("snitch_list_apps");
}
export function snitchConnections(): Promise<SnitchConnection[]> {
  return invoke("snitch_connections");
}
export function snitchGeolocate(ips: string[]): Promise<GeoLocation[]> {
  return invoke("snitch_geolocate", { ips });
}
export interface NetActivity {
  pid: number;
  bytes_per_sec: number;
}
export function snitchActivity(): Promise<NetActivity[]> {
  return invoke("snitch_activity");
}
export function snitchHome(): Promise<GeoLocation | null> {
  return invoke("snitch_home");
}

// ── Shazam song recognition ─────────────────────────────────────────────────
export interface ShazamMatch {
  title: string;
  artist: string;
  cover_url: string;
  shazam_url: string;
  genre: string;
  album: string;
  released: string;
  apple_music_url: string;
  spotify_url: string;
  youtube_url: string;
}
export interface ShazamHistoryEntry {
  id: number;
  recognized_at: number;
  title: string;
  artist: string;
  cover_url: string;
  shazam_url: string;
  spotify_url: string;
  youtube_url: string;
  genre: string;
  album: string;
  released: string;
}
/** Recognize a song from 16 kHz mono PCM (i16). null = no match. Persists to history. */
export function shazamRecognize(samples: Int16Array): Promise<ShazamMatch | null> {
  return invoke("shazam_recognize", { samples: Array.from(samples) });
}
/**
 * Record `seconds` NATIVELY (cpal, in Rust — bypasses the webview so playback
 * doesn't stutter), then recognize + persist. Emits `shazam-progress` (0..1)
 * events while recording. null = no match.
 */
export function shazamListen(seconds?: number): Promise<ShazamMatch | null> {
  return invoke("shazam_listen", { seconds });
}
/** Is a recognition currently running in the backend (survives panel close)? */
export function shazamIsListening(): Promise<boolean> {
  return invoke("shazam_is_listening");
}
/** Payload of the `shazam-done` event (emitted when a run finishes). */
export interface ShazamDone {
  matched: ShazamMatch | null;
  error: string | null;
}
/** `shazam lyrics`: identify the song, fetch its lyrics and copy them to the
 * clipboard + history — all in the backend (survives the panel closing).
 * Emits `shazam-progress` while recording and `lyrics-done` at the end. */
export interface LyricsCapture {
  matched: ShazamMatch | null;
  lyrics: string | null;
  copied: boolean;
  error: string | null;
}
export function lyricsCapture(seconds?: number): Promise<LyricsCapture> {
  return invoke("lyrics_capture", { seconds });
}
/** Open the matched song in Spotify — desktop app if installed, else web player. */
export function openSpotify(url: string, title: string, artist: string): Promise<void> {
  return invoke("open_spotify", { url, title, artist });
}
/** Start/stop native mic streaming (event `mic-audio`; shared by BPM + disco). */
export function micCaptureStart(): Promise<void> {
  return invoke("mic_capture_start");
}
export function micCaptureStop(): Promise<void> {
  return invoke("mic_capture_stop");
}
export function shazamHistoryList(limit?: number): Promise<ShazamHistoryEntry[]> {
  return invoke("shazam_history_list", { limit });
}

/** Lyrics for a recognized track (lrclib.net, anonymous — only artist + title
 *  are sent). `null` = the catalogue has no lyrics for this track. */
export function shazamLyrics(artist: string, title: string): Promise<string | null> {
  return invoke("shazam_lyrics", { artist, title });
}

/** One lyrics line/segment + its German translation (aligned by the translate API). */
export interface LyricSegment {
  orig: string;
  trans: string;
}
/** Bilingual lyrics: the detected source language (e.g. "en", "de") + segments. */
export interface TranslatedLyrics {
  src_lang: string;
  segments: LyricSegment[];
}
/** Lyrics translated to German (lrclib → keyless translate). `null` = no lyrics
 *  in the catalogue. When `src_lang === "de"` the track is already German
 *  (`trans` equals `orig`) and the UI shows the plain lyrics. */
export function shazamLyricsTranslated(
  artist: string,
  title: string,
): Promise<TranslatedLyrics | null> {
  return invoke("shazam_lyrics_translated", { artist, title });
}
/** A live translation result (Google gtx → MyMemory fallback, both keyless). */
export interface Translation {
  text: string;
  /** Detected source language, or "" when the provider doesn't report one. */
  detected_source: string;
  /** Which provider produced it: "google" | "mymemory". */
  provider: string;
}

/** Translate `text` from `source` → `target` for the live `tr*` preview. Rejects
 *  on timeout / rate-limit / network error — the caller then keeps the
 *  browser-open Google-Translate fallback. */
export function translateText(
  text: string,
  source: string,
  target: string,
): Promise<Translation> {
  return invoke("translate_text", { text, source, target });
}

export function shazamHistoryDelete(id: number): Promise<void> {
  return invoke("shazam_history_delete", { id });
}
export function shazamHistoryClear(): Promise<void> {
  return invoke("shazam_history_clear");
}
export function snitchSetBlocked(blocked: string[]): Promise<void> {
  return invoke("snitch_set_blocked", { blocked });
}
export function snitchIsArmed(): Promise<boolean> {
  return invoke("snitch_is_armed");
}
export function snitchArm(): Promise<void> {
  return invoke("snitch_arm");
}
export function snitchDisarm(): Promise<void> {
  return invoke("snitch_disarm");
}

/** Standard 10-band EQ centre-frequency labels (aligned to BANDS_10 in Rust). */
export const BOOM_BANDS = [
  "31",
  "62",
  "125",
  "250",
  "500",
  "1k",
  "2k",
  "4k",
  "8k",
  "16k",
];

/**
 * How the window palette is summoned.
 *
 * ⚠️ `zoom_hover` is the original Moom-style trigger and is no longer the
 * default: since macOS 15 the system itself opens its tiling menu on plain
 * hover over the green button, and there is no way to suppress it.
 */
export type PaletteTrigger = "zoom_hover" | "titlebar_modifier" | "hotkey";

/** Window palette (preset layouts + hex grid over a window; macOS, opt-in). */
export interface WindowPaletteConfig {
  enabled: boolean;
  cols: number;
  rows: number;
  trigger: PaletteTrigger;
  /** Hide macOS's own tiling menu at the green button (global
   *  `NSZoomButtonShowMenu = NO`) while the palette owns that hover. */
  hide_system_menu: boolean;
}

export interface PaletteContext {
  cols: number;
  rows: number;
  screen_w: number;
  screen_h: number;
}

export function getWindowPaletteConfig(): Promise<WindowPaletteConfig> {
  return invoke("get_window_palette_config");
}

export function setWindowPaletteConfig(
  config: WindowPaletteConfig,
): Promise<WindowPaletteConfig> {
  return invoke("set_window_palette_config", { config });
}

export function windowPaletteContext(): Promise<PaletteContext> {
  return invoke("window_palette_context");
}

export function windowPaletteApply(
  fx: number,
  fy: number,
  fw: number,
  fh: number,
): Promise<void> {
  return invoke("window_palette_apply", { fx, fy, fw, fh });
}

export function windowPaletteCancel(): Promise<void> {
  return invoke("window_palette_cancel");
}

/** Show the live screen-outline preview for a 0..1 fraction (frame on-screen). */
export function windowPalettePreview(
  fx: number,
  fy: number,
  fw: number,
  fh: number,
): Promise<void> {
  return invoke("window_palette_preview", { fx, fy, fw, fh });
}

export function windowPalettePreviewHide(): Promise<void> {
  return invoke("window_palette_preview_hide");
}

/** Keep-alive: whether the OS supervisor that auto-relaunches the app is installed. */
export function getKeepaliveEnabled(): Promise<boolean> {
  return invoke("get_keepalive_enabled");
}

/** Install / remove the keep-alive supervisor; returns the now-effective state. */
export function setKeepaliveEnabled(enabled: boolean): Promise<boolean> {
  return invoke("set_keepalive_enabled", { enabled });
}

/** Persist a new auto-expansion config and (re)arm/disarm the passive
 *  monitor. Returns the now-effective config. */
export function setAutoExpandConfig(config: AutoExpandConfig): Promise<AutoExpandConfig> {
  return invoke("set_auto_expand_config", { config });
}

// ── TOTP / 2FA (v0.47.0+) ──────────────────────────────────────────────

import type { TotpCode, TotpEntry } from "./totp";

export function totpList(): Promise<TotpEntry[]> {
  return invoke("totp_list");
}

export function totpAdd(args: {
  issuer: string;
  account: string;
  secret: string;
  digits?: number;
  period?: number;
  algorithm?: string;
}): Promise<TotpEntry> {
  return invoke("totp_add", args);
}

export function totpDelete(id: number): Promise<void> {
  return invoke("totp_delete", { id });
}

/** Persist a manual drag-reorder (ids top-to-bottom). */
export function totpSetOrder(ids: number[]): Promise<void> {
  return invoke("totp_set_order", { ids });
}

/** Update every field of an entry (incl. the secret). */
export function totpUpdate(args: {
  id: number;
  issuer: string;
  account: string;
  secret: string;
  digits?: number;
  period?: number;
  algorithm?: string;
}): Promise<void> {
  return invoke("totp_update", args);
}

/** Remove duplicate entries (same issuer+account+secret). Returns the count. */
export function totpRemoveDuplicates(): Promise<number> {
  return invoke("totp_remove_duplicates");
}

/** Delete every entry. Returns the count removed. */
export function totpDeleteAll(): Promise<number> {
  return invoke("totp_delete_all");
}

export function totpCurrentCode(
  id: number,
): Promise<{ code: string; seconds_remaining: number }> {
  return invoke("totp_current_code", { id });
}

/** Polling helper for the management overlay — one IPC fetches every
 *  entry's code in one round-trip. */
export function totpCurrentCodesAll(): Promise<TotpCode[]> {
  return invoke("totp_current_codes_all");
}

export interface TotpImportResult {
  added: number;
  skipped?: number;
  /** Parsed but failed validation at insert (empty issuer, bad secret, …). */
  failed?: number;
  error: string | null;
}

export function totpImport(input: string): Promise<TotpImportResult> {
  return invoke("totp_import", { input });
}

/** Import TOTP entries from a dropped file path (read + parsed in Rust). */
export function totpImportFile(path: string): Promise<TotpImportResult> {
  return invoke("totp_import_file", { path });
}

/** Returns a newline-separated list of `otpauth://` URIs. Plaintext —
 *  the user is responsible for storing safely. */
export function totpExport(): Promise<string> {
  return invoke("totp_export");
}

// ── Popup hotkey (v0.43.0+) ────────────────────────────────────────────

/** Read the user-configured popup hotkey (or default if never customised). */
export function getPopupHotkey(): Promise<string> {
  return invoke("get_popup_hotkey");
}

/** The hard-coded default hotkey string, useful for "Reset to default" buttons. */
export function getPopupHotkeyDefault(): Promise<string> {
  return invoke("get_popup_hotkey_default");
}

/** Set the popup hotkey. Backend validates against the reserved global
 *  shortcuts (OCR / Screenshot / Eyedropper / Finder / expander / direct
 *  slots) and re-registers; nothing is persisted if the new hotkey is
 *  rejected, so the previous hotkey stays armed. Returns the applied
 *  hotkey on success; rejects with a descriptive error on collision. */
export function setPopupHotkey(hotkey: string): Promise<string> {
  return invoke("set_popup_hotkey", { hotkey });
}

/** Read the second (clipboard-history) popup hotkey, default `Ctrl+Shift+V`.
 *  Empty string = disabled. */
export function getHistoryHotkey(): Promise<string> {
  return invoke("get_history_hotkey");
}
/** The hard-coded default for the clipboard-history hotkey. */
export function getHistoryHotkeyDefault(): Promise<string> {
  return invoke("get_history_hotkey_default");
}
/** Set the clipboard-history hotkey (empty string disables it). Validated +
 *  re-registered like the main popup hotkey. */
export function setHistoryHotkey(hotkey: string): Promise<string> {
  return invoke("set_history_hotkey", { hotkey });
}

export interface DiagnoseResult {
  captured: string;
  matched_abbreviation: string | null;
  paste_preview: string | null;
  /** Which capture mechanism was actually used. */
  path: "ax" | "uia" | "clipboard";
}

/** Capture the word before the cursor (select prev word + copy) and run
 *  the snippet lookup, but *don't* paste. Hides the popup first so the
 *  synthetic keystrokes target the prior frontmost app. Returns the raw
 *  captured text and the matched snippet abbreviation, if any. */
export function diagnoseExpandAtCursor(): Promise<DiagnoseResult> {
  return invoke("diagnose_expand_at_cursor");
}

// ── Direct hotkey → snippet slots ────────────────────────────────────────────

/** A "press this hotkey → paste this snippet's body" binding. Unlike the
 *  abbreviation expander it reads nothing — it just pastes — so it works in
 *  any app, including terminals. `abbreviation`/`title` are `null` if the
 *  bound snippet was deleted. */
export interface DirectSlot {
  /** Tauri shortcut string, e.g. "Alt+Digit2". */
  hotkey: string;
  snippet_id: number;
  abbreviation: string | null;
  title: string | null;
}

export function getDirectSlots(): Promise<DirectSlot[]> {
  return invoke("get_direct_slots");
}

/** Replace the whole direct-slot list. The backend validates snippet ids,
 *  re-registers the global shortcuts (rejecting collisions with the popup /
 *  OCR / abbreviation hotkeys and duplicates), then persists — nothing is
 *  written if registration fails, so the previous slots stay live on error.
 *  Returns the re-resolved list. */
export function setDirectSlots(
  slots: { hotkey: string; snippet_id: number }[],
): Promise<DirectSlot[]> {
  return invoke("set_direct_slots", { slots });
}

/** Cheap probe — returns true if synthetic-input permission is granted
 *  (macOS Accessibility / other OSes always true). Used for polling
 *  while the user is in System Settings granting access. */
export function getAccessibilityStatus(): Promise<boolean> {
  return invoke("get_accessibility_status");
}

/** Triggers the macOS "would like to control this computer" dialog and
 *  adds Inspector Rust to the Accessibility list. Returns the still-likely-
 *  false trusted state immediately after the prompt fires. No-op on
 *  Windows / Linux. */
export function requestAccessibilityGrant(): Promise<boolean> {
  return invoke("request_accessibility_grant");
}

/** Opens System Settings → Privacy & Security → Accessibility on macOS
 *  via `open x-apple.systempreferences:…`. No-op on other OSes. */
export function openAccessibilitySettings(): Promise<void> {
  return invoke("open_accessibility_settings");
}

/** Wipe stale TCC Accessibility/PostEvent entries for Inspector Rust (via
 *  `tccutil reset`) then fire the system "would like to control" prompt
 *  with the *current* cdhash. Use this when the System Settings toggle
 *  says "on" but Inspector Rust still asks for permission on every action —
 *  that means the toggle is for an older binary's cdhash. */
export function forceResetAndRequestGrant(): Promise<boolean> {
  return invoke("force_reset_and_request_grant");
}

/** Quit the app process. Used after granting Accessibility on macOS so
 *  the next launch picks up the fresh AXIsProcessTrusted state. */
export function quitApp(): Promise<void> {
  return invoke("quit_app");
}

/** Spawn a fresh Inspector Rust process and exit the current one. Used by the
 *  Settings panel's auto-restart prompt: the new process picks up the
 *  freshly granted Accessibility state which the running process can't
 *  see (macOS caches the trust check per-process). */
export function relaunchApp(): Promise<void> {
  return invoke("relaunch_app");
}

// ── Autostart (login item / LaunchAgent) ─────────────────────────────────────

/** Whether Inspector Rust is set to launch automatically on login.
 *  macOS: checks `~/Library/LaunchAgents/InspectorRust.plist`.
 *  Windows: checks the run-key registry entry. */
export function getAutostartEnabled(): Promise<boolean> {
  return invoke("get_autostart_enabled");
}

/** Toggle autostart. Returns the *now-effective* state read back from the
 *  OS (so the UI can reconcile against actual filesystem / registry state
 *  if the underlying call partially failed). The backend also emits the
 *  `autostart-changed` event with the same boolean — listen for it to
 *  keep tray + Settings in sync when one toggles the other. */
export function setAutostartEnabled(enabled: boolean): Promise<boolean> {
  return invoke("set_autostart_enabled", { enabled });
}

/** Read a backup JSON file from `path` and merge it into the live database.
 *  If the backup is encrypted, `password` must be provided. */
export function importBackup(
  path: string,
  password?: string,
): Promise<BackupImportResult> {
  return invoke("import_backup", { path, password: password ?? null });
}

/** Show the system-wide screen color picker (eyedropper). Returns
 *  immediately. The result arrives later via the Tauri event
 *  `"color-picked"` with payload `string | null` (`null` = cancelled).
 *
 *  - macOS: invokes Apple's NSColorSampler (the same magnifier-loupe
 *    used by Pages / Keynote / Sketch). 10.15+.
 *  - Windows: pops up a fullscreen overlay; click anywhere to sample. */
export function pickScreenColor(): Promise<void> {
  return invoke("pick_screen_color");
}

/** Tint an image clipboard entry to `hex` (with or without leading `#`).
 *  Creates a NEW history entry containing the recolored PNG; the
 *  original stays put. Returns the new entry id. The popup list
 *  auto-refreshes via the `clipboard-changed` event. */
export function recolorImageEntry(id: number, hex: string): Promise<number> {
  return invoke("recolor_image_entry", { id, hex });
}

/** Copy a frontend-rendered PNG (base64, no data: prefix) to the clipboard +
 *  history. Used by the `qr` command. Returns the new history row id. */
export function qrCopyPng(pngB64: string, label: string): Promise<number> {
  return invoke("qr_copy_png", { pngB64, label });
}

/** Copy a frontend-rendered figlet-banner PNG (base64, no data: prefix) to
 *  the clipboard + history — the figlet Shift+Enter path. Returns the new
 *  history row id. */
export function figletCopyPng(pngB64: string, label: string): Promise<number> {
  return invoke("figlet_copy_png", { pngB64, label });
}

/** Save a frontend-rendered figlet-banner PNG straight to
 *  `~/Downloads/figlet[-<slug>]-<ts>.png` (revealed in the file manager) —
 *  the figlet Cmd/Ctrl+Shift+Enter path. Returns the written path. */
export function figletSavePng(pngB64: string, label: string): Promise<string> {
  return invoke("figlet_save_png", { pngB64, label });
}

/** Returns max chromaticity (0..1) from a sample of opaque pixels in an
 *  image entry. ~0 means grayscale silhouette → tint will look clean.
 *  ~0.5+ means a saturated photo → tint will look weird. */
export function imageChromaticity(id: number): Promise<number> {
  return invoke("image_chromaticity", { id });
}

/** Background-remove an image entry via corner-sampled chroma-key.
 *  Saves the transparent PNG to `~/Downloads/inspector-rust-cutout-<ts>.png`
 *  and returns the absolute path. Leaves the history entry untouched. */
export function cutOutImageEntry(id: number): Promise<string> {
  return invoke("cut_out_image_entry", { id });
}

/** Same as `cutOutImageEntry` but reads the image from a file path on
 *  disk (any supported format: PNG, JPEG, WebP, GIF, BMP). Output is
 *  always PNG with alpha. Used when the selected entry is a single-file
 *  Files-typed clipboard entry pointing at an image. */
export function cutOutImageFile(path: string): Promise<string> {
  return invoke("cut_out_image_file", { path });
}

/** Save a clipboard image entry to `~/Downloads/inspector-rust-image-<ts>.png`
 *  unchanged. Companion to recolor — recolor produces a new history
 *  entry with the tinted image; this lets the user grab that entry as
 *  a real file on disk. Returns the saved absolute path. */
export function saveImageEntryToDownloads(id: number): Promise<string> {
  return invoke("save_image_entry_to_downloads", { id });
}

/** Result of an OCR run. `cancelled` distinguishes user-pressed-Esc
 *  from "ran but no text detected". `chars` is the unicode character
 *  count of the recognized text, included so toasts don't have to
 *  recalculate. */
export interface OcrResult {
  text: string;
  cancelled: boolean;
  chars: number;
}

/** Trigger the OCR pipeline: hide popup → interactive region pick
 *  (macOS `screencapture -i`) → OCR via Vision → write text to system
 *  clipboard → also push as a History entry. macOS only for now;
 *  Windows returns an error string. Blocks while the user is dragging
 *  the marquee.
 *
 *  Possible error sentinels (raw strings, switch on these):
 *    - "screen.permission_denied" — Screen Recording not granted
 *    - other — wrapped error message from the backend  */
export function ocrRegion(): Promise<OcrResult> {
  return invoke("ocr_region");
}

/** Result of a screenshot region capture. `cancelled` separates user
 *  pressed-Esc from "captured N bytes". `bytes` is the PNG payload size
 *  so a "saved 12.3 KB" toast can be rendered without re-measuring. */
export interface ScreenshotResult {
  cancelled: boolean;
  bytes: number;
}

/** Trigger the screenshot pipeline: hide popup → interactive region
 *  pick (macOS `screencapture -i`) → write PNG to system clipboard →
 *  also push as a History entry. No OCR step, so regions with no text
 *  (a button, a chart, a photo) still produce a usable payload.
 *  macOS only for now; Windows returns an error string. Blocks while
 *  the user is dragging the marquee.
 *
 *  Possible error sentinels (raw strings, switch on these):
 *    - "screen.permission_denied" — Screen Recording not granted
 *    - other — wrapped error message from the backend  */
export function screenshotRegion(): Promise<ScreenshotResult> {
  return invoke("screenshot_region");
}

/** Capture in a specific mode with an optional self-timer (v0.57.0).
 *  mode = "region" | "fullscreen" | "window". Same staging/preview flow
 *  as `screenshotRegion`. Remembers the mode for `screenshotRepeatLast`. */
export function screenshotCapture(
  mode: "region" | "fullscreen" | "window",
  delaySeconds = 0,
): Promise<ScreenshotResult> {
  return invoke("screenshot_capture", { mode, delaySeconds });
}

/** Repeat the last capture mode (defaults to region). (v0.57.0) */
export function screenshotRepeatLast(): Promise<ScreenshotResult> {
  return invoke("screenshot_repeat_last");
}

// ── Pin to screen (v0.59.0) ────────────────────────────────────────────────

/** Pin the current pending screenshot as a floating always-on-top window.
 *  Returns the new pin window's label. Multiple pins may coexist. */
export function pinCurrentScreenshot(): Promise<string> {
  return invoke("pin_current_screenshot");
}

/** Resolve the PNG path for a pin label (the pin window calls this with its
 *  own window.label). */
export function getPinImage(label: string): Promise<string | null> {
  return invoke("get_pin_image", { label });
}

/** Close a pin window + delete its cached PNG. */
export function closePin(label: string): Promise<void> {
  return invoke("close_pin", { label });
}

// ── Cleaning workflow (v0.60.0) ────────────────────────────────────────────

export type CleanerLevel = "safe" | "standard" | "aggressive";

export interface CleanItem {
  path: string;
  size: number;
  category: string;
}
export interface CleanPlan {
  items: CleanItem[];
  total_bytes: number;
  /** [key, label, bytes] per scanned category. */
  categories: [string, string, number][];
}
/** One selectable row: a directory the scan's files were rolled up into (or a
 *  command pseudo-item like the Docker build cache). `path` is the selection
 *  key handed back to `cleaner_execute`. */
export interface CleanDir {
  path: string;
  size: number;
  count: number;
  category: string;
}
/** What a scan returns: aggregated rows only. The file-granular plan stays in
 *  the backend (a cache scan is 100k+ files — see `PlanStore`, v0.84.264). */
export interface CleanPlanView {
  dirs: CleanDir[];
  total_bytes: number;
  categories: [string, string, number][];
}
export interface CleanResult {
  deleted: number;
  freed_bytes: number;
  errors: string[];
}
/** Snapshot of the in-flight / pending clean job (survives overlay close). */
export interface CleanStatus {
  phase: "idle" | "scanning" | "executing" | string;
  view: CleanPlanView | null;
}
/** Payload of the `clean-done` event (scan or execute finished). */
export interface CleanDone {
  kind: "scan" | "execute" | string;
  view: CleanPlanView | null;
  result: CleanResult | null;
  error: string | null;
}
export interface CleanerConfig {
  level: CleanerLevel;
  min_age_days: number;
  /** category key → enabled override. */
  categories: Record<string, boolean>;
  /** Project folders searched for stale build artifacts (absolute paths). */
  dev_roots: string[];
  /** A project counts as stale after this many days untouched. */
  stale_days: number;
}
export interface CleanerCategory {
  key: string;
  label: string;
  level: CleanerLevel;
  roots: string[];
  default_enabled: boolean;
}

/** Reconnect helper — phase + pending scan view after Esc mid-job. */
export function cleanerStatus(): Promise<CleanStatus> {
  return invoke("cleaner_status");
}
/** Read-only dry-run: what would be deleted + how much. Deletes nothing.
 *  Survives overlay close; emits `clean-done` when finished. */
export function cleanerScan(): Promise<CleanPlanView> {
  return invoke("cleaner_scan");
}
/** Delete the files under the ticked directory rows (`CleanDir.path` values).
 *  Every path is re-validated against the allowlist in the backend.
 *  Survives overlay close; emits `clean-done` when finished. */
export function cleanerExecute(selected: string[]): Promise<CleanResult> {
  return invoke("cleaner_execute", { selected });
}
export function getCleanerConfig(): Promise<CleanerConfig> {
  return invoke("get_cleaner_config");
}
export function setCleanerConfig(config: CleanerConfig): Promise<CleanerConfig> {
  return invoke("set_cleaner_config", { config });
}
export function cleanerCategories(): Promise<CleanerCategory[]> {
  return invoke("cleaner_categories");
}

// ── Meme picker (v0.70.0) ──────────────────────────────────────────────────

import type { MemeEntry } from "./meme";

/** Scan the configured meme library (recursive). */
export function listMemes(): Promise<MemeEntry[]> {
  return invoke("list_memes");
}

/** Copy a meme file to the clipboard (animation preserved on macOS). */
export function copyMeme(path: string): Promise<void> {
  return invoke("copy_meme", { path });
}

/** The footer of `md2pdf --sign` (Settings → Markdown → PDF). */
export interface Md2pdfFooter {
  /** What is stored; "" = unset, the default applies. */
  template: string;
  default_template: string;
  /** The line as it would be printed today. */
  preview: string;
}

export function getMd2pdfFooter(): Promise<Md2pdfFooter> {
  return invoke("get_md2pdf_footer");
}

/** Save the footer template (blank resets to the default). */
export function setMd2pdfFooter(template: string): Promise<Md2pdfFooter> {
  return invoke("set_md2pdf_footer", { template });
}

/** Whether md2pdf plans its page breaks without `--smart`. */
export function getMd2pdfSmart(): Promise<boolean> {
  return invoke("get_md2pdf_smart");
}

export function setMd2pdfSmart(enabled: boolean): Promise<boolean> {
  return invoke("set_md2pdf_smart", { enabled });
}

/** The configured meme library directory (resolved default if unset). */
export function getMemeDir(): Promise<string> {
  return invoke("get_meme_dir");
}

/** Persist the meme library directory (blank resets to the default). */
export function setMemeDir(dir: string): Promise<void> {
  return invoke("set_meme_dir", { dir });
}

// ── Monitor brightness (v0.62.0) ───────────────────────────────────────────

export interface MonitorInfo {
  id: number;
  name: string;
  /** 0–100, current. */
  brightness: number;
  /** Whether the monitor answered DDC (slider usable). */
  supports_ddc: boolean;
  /** Slider upper bound (%). 100 = SDR only; > 100 on macOS EDR-capable displays. */
  edr_max: number;
}

/** Enumerate DDC monitors + current brightness (slow; call once on open). */
export function listBrightnessMonitors(): Promise<MonitorInfo[]> {
  return invoke("list_brightness_monitors");
}
export function getMonitorBrightness(id: number): Promise<number> {
  return invoke("get_monitor_brightness", { id });
}
export function setMonitorBrightness(id: number, percent: number): Promise<void> {
  return invoke("set_monitor_brightness", { id, percent });
}
/** Drive the EDR boost for monitor `id` to the full slider value (≤ 100 / 0 = off).
 *  macOS EDR-capable displays only; a no-op elsewhere. */
export function setEdrLevel(id: number, percent: number): Promise<void> {
  return invoke("set_edr_level", { id, percent });
}
/** Hide the popup + open the brightness slider overlay window. */
export function brightnessOpen(): Promise<void> {
  return invoke("brightness_open");
}
export function brightnessClose(): Promise<void> {
  return invoke("brightness_close");
}

// ── Audio output device (v0.80.0) ───────────────────────────────────────────

export interface AudioDevice {
  /** Opaque per-platform id (CoreAudio AudioDeviceID on macOS, MMDevice id on Windows). */
  id: string;
  name: string;
  is_default: boolean;
  /** Coarse connection kind (`builtin`, `bluetooth`, `usb`, `hdmi`, …; `""`
   *  when unknown). macOS only. */
  transport?: string;
}
/** Footer audio menu: outputs + boom state + where the bridge actually plays. */
export interface AudioRoute {
  devices: AudioDevice[];
  boom_enabled: boolean;
  boom_installed: boolean;
  boom_device: string | null;
  boom_target: string | null;
}
export function audioRoute(): Promise<AudioRoute> {
  return invoke("audio_route");
}
/** List the system audio output devices, marking the current default. */
export function listAudioOutputs(): Promise<AudioDevice[]> {
  return invoke("list_audio_outputs");
}
/** Set the default audio output device by its id. */
export function setAudioOutput(id: string): Promise<void> {
  return invoke("set_audio_output", { id });
}

// ── System stats (`stats` command) ──────────────────────────────────────────

export interface DiskStat {
  name: string;
  mount: string;
  fs: string;
  total: number;
  available: number;
  removable: boolean;
  kind: string;
}
export interface TempStat {
  label: string;
  celsius: number;
}
export interface FanStat {
  label: string;
  rpm: number;
}
export interface BatteryStat {
  percent: number;
  state: string;
  /** Instantaneous power draw in watts (discharge while on battery), if reported. */
  power_watts: number | null;
  time_to_empty_secs: number | null;
  time_to_full_secs: number | null;
  health_percent: number | null;
  cycle_count: number | null;
  temperature_c: number | null;
  vendor: string | null;
  model: string | null;
}
export interface SystemStats {
  host_name: string | null;
  os_name: string | null;
  kernel: string | null;
  cpu_arch: string | null;
  uptime_secs: number;
  cpu_brand: string;
  cpu_usage: number;
  cpu_freq_mhz: number;
  physical_cores: number | null;
  logical_cores: number;
  per_core: number[];
  /** `[1m, 5m, 15m]` — Unix only (null on Windows). */
  load_avg: [number, number, number] | null;
  mem_total: number;
  mem_used: number;
  mem_available: number;
  swap_total: number;
  swap_used: number;
  disks: DiskStat[];
  net_rx_per_sec: number;
  net_tx_per_sec: number;
  temps: TempStat[];
  fans: FanStat[];
  battery: BatteryStat | null;
  /** Share of the last poll interval spent in user / system code (macOS). */
  cpu_user?: number | null;
  cpu_system?: number | null;
  /** Performance / efficiency core counts (Apple Silicon). */
  perf_cores?: number | null;
  eff_cores?: number | null;
  memory?: MemDetail | null;
  disk_io?: DiskIo | null;
  net_ifaces?: NetIface[];
}
export interface MemDetail {
  /** 0 normal, 1 raised, 2 critical. */
  pressure: number;
  wired: number;
  active: number;
  inactive: number;
  compressed: number;
  free: number;
  swapout_bps: number;
  swapin_bps: number;
}
export interface DiskIo {
  read_bps: number;
  write_bps: number;
}
export interface NetIface {
  name: string;
  rx_per_sec: number;
  tx_per_sec: number;
  addr: string | null;
}
export interface ProcRow {
  name: string;
  /** Percent of ONE core: 250 = two and a half cores. */
  cpu_pct: number;
  mem: number;
  procs: number;
}
export interface TopProcs {
  by_cpu: ProcRow[];
  by_mem: ProcRow[];
  /** False on the first call: CPU shares need two readings. */
  cpu_ready: boolean;
}
/** The apps using the most CPU and memory right now. */
export function statsTopProcesses(): Promise<TopProcs> {
  return invoke("stats_top_processes");
}
/** One live snapshot of system stats (CPU/mem/disks/net/temps/fans/battery). */
export function getSystemStats(): Promise<SystemStats> {
  return invoke("get_system_stats");
}

export interface AmbientLightReading {
  lux: number;
  source: string;
}

/** Current illuminance, or null when this device exposes no supported sensor. */
export function getAmbientLight(): Promise<AmbientLightReading | null> {
  return invoke("get_ambient_light");
}

/** One downsampled point of system-stats history (core time-series). */
export interface StatsHistoryPoint {
  ts: number; // unix seconds
  cpu: number; // %
  mem: number; // %
  net_rx: number; // bytes/s
  net_tx: number; // bytes/s
  power: number | null; // watts
  cpu_temp: number | null; // °C
  battery: number | null; // %
}

export interface StatsHistory {
  points: StatsHistoryPoint[];
  range_secs: number;
  sample_count: number;
  interval_secs: number;
}

/** Downsampled system-stats history over the last `rangeSecs` seconds. */
export function getStatsHistory(rangeSecs: number): Promise<StatsHistory> {
  return invoke("get_stats_history", { rangeSecs });
}

/** System uptime in whole seconds (the live `uptime` command anchors this to a
 * high-resolution timer and animates the sub-second digits). */
export function getUptimeSecs(): Promise<number> {
  return invoke("get_uptime_secs");
}

// ── Timer / alarm ────────────────────────────────────────────────────────────

export type AlarmStyle = "overlay" | "notification";
/** How a fired timer alerts: the loud dismiss-to-stop overlay (default) or the
 *  legacy OS notification. */
export function getAlarmStyle(): Promise<AlarmStyle> {
  return invoke("get_alarm_style");
}
export function setAlarmStyle(style: AlarmStyle): Promise<void> {
  return invoke("set_alarm_style", { style });
}
/** The fired-timer label for the alarm overlay (null if no alarm is active). */
export function alarmOverlayLabel(): Promise<string | null> {
  return invoke("alarm_overlay_label");
}
/** Silence + dismiss the active alarm (the overlay's Stop button). */
export function stopAlarm(): Promise<void> {
  return invoke("stop_alarm");
}

// ── Timesheet / time tracking ────────────────────────────────────────────────

export interface TrackStatus {
  active: boolean;
  session_id: number | null;
  paused: boolean;
  /** Manually paused (session active, nothing recorded until resume). */
  manual_paused: boolean;
  since: number | null;
  active_app: string | null;
}
export interface TrackEvent {
  id: number;
  session_id: number;
  app_name: string;
  app_id: string | null;
  window_title: string | null;
  url: string | null;
  host: string | null;
  category: string | null;
  project: string | null;
  source: string;
  is_idle: boolean;
  started_at: number;
  ended_at: number | null;
  duration_s: number | null;
}
export interface TrackBucket {
  key: string;
  seconds: number;
}
export interface ClaudeAgg {
  project: string;
  seconds: number;
  tokens_in: number;
  tokens_out: number;
}
export interface AppDetail {
  label: string;
  seconds: number;
  count: number;
}
export interface AppBreakdown {
  app: string;
  seconds: number;
  /** "browser" → details are hosts; otherwise window titles. */
  source: string;
  /** The app's current category (from its events), if any. */
  category: string | null;
  details: AppDetail[];
}
export interface DayReport {
  date: string;
  events: TrackEvent[];
  total_active_s: number;
  total_idle_s: number;
  session_count: number;
  longest_focus_s: number;
  focus_segments: number;
  by_app: TrackBucket[];
  by_category: TrackBucket[];
  by_host: TrackBucket[];
  /** Time per project tag (manual + Claude); a cross-cut, may overlap active. */
  by_project: TrackBucket[];
  /** Claude-Code usage per project (separate from the focus/browser totals). */
  claude: ClaudeAgg[];
  /** Per-app usage with an expandable detail list (browser → hosts; else titles). */
  app_breakdown: AppBreakdown[];
}
export interface DaySummary {
  date: string;
  active_s: number;
  idle_s: number;
  /** Active seconds per local hour 0..23 — for the heatmap. */
  hours: number[];
  /** This day's category breakdown — for stacked daily bars. */
  by_category: TrackBucket[];
}
export interface RangeReport {
  from: string;
  to: string;
  days: DaySummary[];
  total_active_s: number;
  total_idle_s: number;
  by_category: TrackBucket[];
  by_app: TrackBucket[];
  by_project: TrackBucket[];
}
export interface TrackEventPatch {
  app_name?: string;
  /** "" clears the column; non-empty sets it. */
  category?: string;
  project?: string;
  window_title?: string;
  is_idle?: boolean;
  started_at?: number;
  ended_at?: number;
}

export function trackStart(label?: string): Promise<number> {
  return invoke("track_start", { label: label ?? null });
}
/** Manually pause/resume recording without ending the session. */
export function trackSetPaused(paused: boolean): Promise<void> {
  return invoke("track_set_paused", { paused });
}

export function trackStop(): Promise<void> {
  return invoke("track_stop");
}
export function trackStatus(): Promise<TrackStatus> {
  return invoke("track_status");
}
export function trackGetDay(date: string): Promise<DayReport> {
  return invoke("track_get_day", { date });
}
/** Range/week report over the inclusive local-day range [from, to]. */
export function trackGetRange(from: string, to: string): Promise<RangeReport> {
  return invoke("track_get_range", { from, to });
}

// ── Consolidated slots ───────────────────────────────────────────────────────

/** How a slot's project was determined (see tracking/slots.rs). */
export type SlotOrigin = "tagged" | "claude" | "title" | "neighbour" | "unassigned";

export interface SlotApp {
  app: string;
  seconds: number;
}

/** One consolidated, bookable block derived from the raw focus events. */
export interface Slot {
  start_ms: number;
  end_ms: number;
  project: string | null;
  label: string;
  description: string;
  origin: SlotOrigin;
  apps: SlotApp[];
  event_ids: number[];
  active_s: number;
  span_s: number;
  confidence: number;
}

export interface SlotConfig {
  bridge_gap_s: number;
  noise_s: number;
  min_break_s: number;
  min_slot_s: number;
  grid_min: number;
  neighbour_gap_s: number;
  /** `project name = bcsbook shortcut`, one per line. */
  project_map: string;
  /** Master toggle for the private-app filter (default on). */
  private_filter: boolean;
  /** Apps/hosts hidden from slots + exports, one pattern per line. */
  private_apps: string;
}

/** Consolidated slots for a local day — recomputed, never stored. */
export function trackSlots(date: string): Promise<Slot[]> {
  return invoke("track_slots", { date });
}
/** Slots per day over the inclusive range [from, to]. */
export function trackSlotsRange(from: string, to: string): Promise<[string, Slot[]][]> {
  return invoke("track_slots_range", { from, to });
}
export function getSlotConfig(): Promise<SlotConfig> {
  return invoke("get_slot_config", {});
}
export function setSlotConfig(config: SlotConfig): Promise<void> {
  return invoke("set_slot_config", { config });
}

export interface BcsRow {
  shortcut: string;
  from: string;
  to: string;
  description: string;
  label?: string;
  hours?: number;
}

export interface BcsPushResult {
  written: number;
  added: number;
  skipped: number;
  unmapped: string[];
  base_url: string;
}

/** What a push would send, without sending it. */
export function trackBcsbookPreview(date: string): Promise<[BcsRow[], string[]]> {
  return invoke("track_bcsbook_preview", { date });
}
/** Hand the day's slots to bcsbook. `replace` overwrites the whole day there. */
export function trackPushBcsbook(
  date: string,
  baseUrl: string | null,
  replace: boolean,
): Promise<BcsPushResult> {
  return invoke("track_push_bcsbook", { date, baseUrl, replace });
}
/** Project-grouped customer export over [from, to] (dates) as csv|html.
 *  `project` "" = all projects; `detail` = summary | daily | full. */
export function trackExportProjects(
  format: "csv" | "html",
  from: string,
  to: string,
  project: string,
  detail: "summary" | "daily" | "full",
): Promise<string> {
  return invoke("track_export_projects", { format, from, to, project, detail });
}
export function trackUpdateEvent(id: number, patch: TrackEventPatch): Promise<void> {
  return invoke("track_update_event", { id, patch });
}
export function trackDeleteEvent(id: number): Promise<void> {
  return invoke("track_delete_event", { id });
}
export function trackMergeEvents(ids: number[]): Promise<number | null> {
  return invoke("track_merge_events", { ids });
}
export function trackSetCategory(appName: string, category: string): Promise<void> {
  return invoke("track_set_category", { appName, category });
}
/** All app→category rules as [appName, category] pairs. */
export function trackCategoryRules(): Promise<[string, string][]> {
  return invoke("track_category_rules");
}
export function trackDeleteCategoryRule(appName: string): Promise<void> {
  return invoke("track_delete_category_rule", { appName });
}
/** Distinct category names ever used — for assign autocomplete. */
export function trackDistinctCategories(): Promise<string[]> {
  return invoke("track_distinct_categories");
}
/** Assign a project to the given events (empty string clears). Returns count. */
export function trackSetProject(ids: number[], project: string): Promise<number> {
  return invoke("track_set_project", { ids, project });
}
/** Distinct project names ever used — for assign autocomplete. */
export function trackDistinctProjects(): Promise<string[]> {
  return invoke("track_distinct_projects");
}
export function trackClearAll(): Promise<void> {
  return invoke("track_clear_all");
}
/** Manually add a completed time entry (start/end in unix ms). */
export function trackAddEvent(args: {
  appName: string;
  category?: string | null;
  project?: string | null;
  windowTitle?: string | null;
  startedAt: number;
  endedAt: number;
}): Promise<number> {
  return invoke("track_add_event", {
    appName: args.appName,
    category: args.category ?? null,
    project: args.project ?? null,
    windowTitle: args.windowTitle ?? null,
    startedAt: args.startedAt,
    endedAt: args.endedAt,
  });
}
/** Tidy a day: delete idle spans + sub-`minSeconds` fragments. Returns count. */
/** Tidy a whole local-date range (inclusive) in one call — see trackCleanupDay. */
export function trackCleanupRange(
  from: string,
  to: string,
  minSeconds: number,
): Promise<number> {
  return invoke("track_cleanup_range", { from, to, minSeconds });
}

export function trackCleanupDay(date: string, minSeconds: number): Promise<number> {
  return invoke("track_cleanup_day", { date, minSeconds });
}
/** Export `[from, to)` (unix ms) to ~/Downloads as `csv` or self-contained
 *  `html`; reveals the file. Returns the written path. */
export function trackExport(
  format: "csv" | "html" | "pdf",
  from: number,
  to: number,
): Promise<string> {
  return invoke("track_export", { format, from, to });
}

export interface BridgeInfo {
  port: number;
  token: string;
}
/** Loopback-bridge connection info for the browser extension. */
export function trackBridgeInfo(): Promise<BridgeInfo> {
  return invoke("track_bridge_info");
}
/** Rotate the bridge token; returns the new token. */
export function trackBridgeRegenerate(): Promise<string> {
  return invoke("track_bridge_regenerate");
}
/** Write the browser extension to ~/Downloads and reveal it (load unpacked in
 *  Chrome). Returns the folder path. */
export function trackExportExtension(): Promise<string> {
  return invoke("track_export_extension");
}

export interface TimesheetConfig {
  idle_seconds: number;
  retention_days: number;
  claude_watcher: boolean;
  denylist: string;
  daily_goal_minutes: number;
}
export function getTimesheetConfig(): Promise<TimesheetConfig> {
  return invoke("get_timesheet_config");
}
export function setTimesheetConfig(config: TimesheetConfig): Promise<void> {
  return invoke("set_timesheet_config", { config });
}

// ── Color loupe (custom eyedropper with live hex under the loupe) ────────────

export interface LoupeData {
  /** Base64 PNG snapshot of the cursor's display, magnified by the overlay. */
  b64: string;
  /** true = modal "pick from screen" flow; false = clipboard/history eyedropper. */
  event_mode: boolean;
}
/** The loupe overlay fetches its snapshot + mode on mount. */
export function colorLoupeData(): Promise<LoupeData | null> {
  return invoke("color_loupe_data");
}
/** Commit the picked hex (clipboard+history or `color-picked` event per mode). */
export function colorLoupePick(hex: string): Promise<void> {
  return invoke("color_loupe_pick", { hex });
}
/** Dismiss the loupe without picking. */
export function colorLoupeCancel(): Promise<void> {
  return invoke("color_loupe_cancel");
}

// ── Philips Hue (`hue` command, v0.84.40) ───────────────────────────────────

export interface HueStatus {
  /** Bridge IP + username stored AND the bridge answered a light list. */
  connected: boolean;
  /** Stored bridge IP, if any. */
  bridge_ip: string | null;
  /** A username exists (paired) — may still be unreachable. */
  paired: boolean;
}

export interface HueLight {
  id: string;
  name: string;
  on: boolean;
  /** 0–100. */
  brightness: number;
  reachable: boolean;
  /** Render the colour swatches for this lamp. */
  supports_color: boolean;
  /** Render the brightness slider for this lamp. */
  dimmable: boolean;
}

/** Sentinel from `huePair` when the bridge link button wasn't pressed. */
export const HUE_LINK_BUTTON = "hue.link_button";

export function hueStatus(): Promise<HueStatus> {
  return invoke("hue_status");
}
/** Best-effort local SSDP bridge discovery (~3 s); returns an IP or null. */
export function hueDiscover(): Promise<string | null> {
  return invoke("hue_discover");
}
export function hueSetBridgeIp(ip: string): Promise<void> {
  return invoke("hue_set_bridge_ip", { ip });
}
/** Pair with the bridge at `ip` — the link button must be pressed first. */
export function huePair(ip: string): Promise<void> {
  return invoke("hue_pair", { ip });
}
export function hueForget(): Promise<void> {
  return invoke("hue_forget");
}
export function hueListLights(): Promise<HueLight[]> {
  return invoke("hue_list_lights");
}
export function hueSetLight(
  id: string,
  on: boolean,
  brightness: number | null,
  hex: string | null,
): Promise<void> {
  return invoke("hue_set_light", { id, on, brightness, hex });
}
export function hueSetAll(
  on: boolean,
  brightness: number | null,
  hex: string | null,
): Promise<void> {
  return invoke("hue_set_all", { on, brightness, hex });
}

// ── Weather (`weather` command) ─────────────────────────────────────────────

/** Animation-friendly sky classification (mirrors Rust `WeatherKind`). */
export type WeatherKind =
  | "clear-day"
  | "clear-night"
  | "clouds"
  | "drizzle"
  | "rain"
  | "thunderstorm"
  | "snow"
  | "mist";

export interface WeatherCurrent {
  temp: number;
  feels_like: number;
  temp_min: number;
  temp_max: number;
  humidity: number;
  pressure: number;
  /** m/s for metric. */
  wind_speed: number;
  wind_deg: number | null;
  description: string;
  icon: string;
  kind: WeatherKind;
  sunrise: number;
  sunset: number;
}

export interface WeatherDaily {
  dt: number;
  /** `YYYY-MM-DD`. */
  date: string;
  temp_min: number;
  temp_max: number;
  icon: string;
  kind: WeatherKind;
  description: string;
}

/** One 3-hour slot of the "next 12 h" strip (v0.106.0). */
export interface WeatherHourly {
  /** Unix seconds (UTC) of the slot start. */
  dt: number;
  temp: number;
  icon: string;
  kind: WeatherKind;
  description: string;
  /** Probability of precipitation, 0–1. */
  pop: number;
}

export interface WeatherReport {
  location: string;
  lat: number;
  lon: number;
  current: WeatherCurrent;
  /** The next ~12 hours as 3-hour slots (up to 5). */
  hourly: WeatherHourly[];
  daily: WeatherDaily[];
  /** The LOCATION's UTC offset in seconds (for labelling the hourly slots). */
  tz_offset: number;
  units: string;
}

export interface WeatherConfig {
  /** An API key is stored (the key itself never crosses IPC). */
  has_key: boolean;
  units: string;
}

/** Sentinel from `weatherFetch` when no API key is configured. */
export const WEATHER_NO_KEY = "weather.no_key";

/** Fetch current + 5-day forecast. Empty/undefined `city` → IP-located. */
export function weatherFetch(city?: string): Promise<WeatherReport> {
  return invoke("weather_fetch", { city: city && city.trim() ? city.trim() : null });
}
export function getWeatherConfig(): Promise<WeatherConfig> {
  return invoke("get_weather_config");
}

// ── Token usage (`tokens` command) ──────────────────────────────────────────

export interface TokenUsageOverview {
  total_tokens: number;
  input_tokens: number;
  output_tokens: number;
  cache_read_tokens: number;
  cache_create_tokens: number;
  estimated_cost: number;
  input_cost: number;
  output_cost: number;
  cache_read_cost: number;
  cache_create_cost: number;
  sessions: number;
  total_active_min: number;
  avg_active_min_per_day: number;
  active_days: number;
  messages: number;
  rate_limit_hits: number;
  lines_added: number;
  lines_removed: number;
  lines_written: number;
  period_from: string | null;
  period_to: string | null;
}

export interface TokenUsageModel {
  model: string;
  label: string;
  total_tokens: number;
  input_tokens: number;
  output_tokens: number;
  cache_read_tokens: number;
  cache_create_tokens: number;
  cost: number;
  messages: number;
}

export interface TokenUsageProject {
  name: string;
  total_tokens: number;
  input_tokens: number;
  output_tokens: number;
  cache_read_tokens: number;
  cache_create_tokens: number;
  cost: number;
  messages: number;
  sessions: number;
  lines_added: number;
  lines_removed: number;
  lines_written: number;
  first_ts: string | null;
  last_ts: string | null;
}

export interface TokenUsageSession {
  id: string;
  project: string;
  models: string[];
  first_ts: string;
  last_ts: string;
  duration_min: number;
  active_min: number;
  messages: number;
  total_tokens: number;
  cost: number;
}

export interface TokenUsageDayPeek {
  date: string;
  total_tokens: number;
  estimated_cost: number;
  messages: number;
  sessions: number;
}

export interface TokenUsageSnapshot {
  overview: TokenUsageOverview;
  models: TokenUsageModel[];
  projects: TokenUsageProject[];
  sessions: TokenUsageSession[];
  from: string | null;
  to: string;
  /** Yesterday's totals when period is `today` (empty-state hint). */
  prior_day?: TokenUsageDayPeek | null;
  /** Whether `sessions` was populated (lazy). */
  sessions_loaded: boolean;
}

/** Sentinel when Token Tracker isn't listening on :5010. */
export const TOKENS_UNREACHABLE = "tokens.unreachable";

/** Fetch Claude Code usage from the local Token Tracker. */
export function tokenUsageFetch(
  period: "today" | "7d" | "30d" | "all" = "today",
  includeSessions = false,
): Promise<TokenUsageSnapshot> {
  return invoke("token_usage_fetch", {
    period,
    includeSessions,
  });
}

// ── Claude subscription limits (`limits` / `usage`) ────────────────────────

export interface ClaudeLimit {
  id: string;
  name: string;
  kind: string;
  group: string | null;
  percent: number;
  resets_at: string | null;
  severity: string | null;
  active: boolean;
  /** false = a limit type this build doesn't know (shown under its raw name). */
  known: boolean;
  money: { used: number; limit: number; currency: string } | null;
  /** Window length in minutes (null = unknown limit type). */
  window_minutes: number | null;
  /** Pace + projection (v0.196.0): Token Tracker's, else linear. */
  forecast: LimitForecast | null;
}

/** Projection contract (Token Tracker `/api/usage-limits`, version 1) plus
 *  `source`, which Inspector Rust sets. Times are ISO strings. */
export interface LimitForecast {
  version: number;
  basis: "calibrated" | "snapshots" | "linear" | "none" | string;
  confidence: "good" | "rough" | "none" | string;
  status: "reserve" | "ahead" | "exhausts" | "idle" | "unknown" | string;
  window: { start: string; end: string } | null;
  now: string | null;
  pace: { planPercent: number; deltaPoints: number } | null;
  atReset: { median: number; low: number; high: number } | null;
  exhaustsAt: { median: string | null; early: string | null; late: string | null } | null;
  k: number | null;
  notes: string[];
  series: {
    actual: [string, number][];
    measured: [string, number][];
    forecast: [string, number, number, number][];
    ghosts: { start: string; points: [number, number][] }[];
  } | null;
  /** `tracker` | `local` */
  source: string;
}

export interface ClaudeLimitsReport {
  limits: ClaudeLimit[];
  extra: {
    enabled: boolean;
    used: number;
    limit: number;
    currency: string;
    percent: number;
    disabled_reason: string | null;
  } | null;
  breakdown: { name: string; percent: number }[];
  legacy: boolean;
}

export interface ClaudeLimitsStatus {
  report: ClaudeLimitsReport | null;
  fetched_at_ms: number | null;
  error: string | null;
  error_detail: string | null;
  retry_at_ms: number | null;
  poll_minutes: number;
  /** Codex limits from its local session files (null = no Codex data). */
  codex: { plan: string | null; as_of: string | null; limits: ClaudeLimit[] } | null;
  /** Antigravity's last recorded quota block (null = not installed). */
  antigravity: { blocked: boolean; resets_at: string | null; hit_at: string | null } | null;
}

/** Cached-or-fresh Claude limits (Rust decides whether the network is due). */
export function claudeLimitsStatus(force = false): Promise<ClaudeLimitsStatus> {
  return invoke("claude_limits_status", { force });
}

/** Ids of limits whose window chart is open (persisted, v0.196.0). */
export function getLimitsForecastOpen(): Promise<string[]> {
  return invoke("get_limits_forecast_open");
}

export function setLimitsForecastOpen(ids: string[]): Promise<void> {
  return invoke("set_limits_forecast_open", { ids });
}

/** Set the poll interval (minutes, clamped 2..60); returns the applied value. */
export function setClaudeLimitsPoll(minutes: number): Promise<number> {
  return invoke("set_claude_limits_poll", { minutes });
}

// ── Retro overlay `8bit` / `16bit` (settings + presets) ────────────────────

export type RetroDither = "off" | "bayer2" | "bayer4" | "bayer8";

export interface RetroModeSettings {
  palette: string;
  pixel_pt: number;
  dither: RetroDither;
  dither_strength: number;
  focus: boolean;
  /** Active window shown as the REAL window (a hole), not fine pixels. */
  focus_native: boolean;
  focus_pixel_pt: number;
  focus_border: boolean;
  lens: boolean;
  lens_radius_pt: number;
  lens_view: "original" | "focus";
  scanlines: boolean;
  scanline_intensity: number;
  crt: boolean;
  crt_strength: number;
  opacity: number;
  retro_frames: boolean;
  sprite_cursor: boolean;
}

export interface RetroConfig {
  mode: "8bit" | "16bit";
  eight: RetroModeSettings;
  sixteen: RetroModeSettings;
  target: "current" | "all";
  fps: number;
  /** Fade the overlay out while typing/scrolling/dragging. */
  retreat: boolean;
}

export interface RetroPreset {
  name: string;
  mode: "8bit" | "16bit";
  settings: RetroModeSettings;
  builtin: boolean;
}

export const retroGetConfig = (): Promise<RetroConfig> => invoke("retro_get_config");
export const retroSetConfig = (config: RetroConfig): Promise<RetroConfig> =>
  invoke("retro_set_config", { config });
export const retroReset = (): Promise<RetroConfig> => invoke("retro_reset");
export const retroPresets = (): Promise<RetroPreset[]> => invoke("retro_presets");
export const retroPresetSave = (name: string): Promise<RetroPreset[]> =>
  invoke("retro_preset_save", { name });
export const retroPresetDelete = (name: string): Promise<RetroPreset[]> =>
  invoke("retro_preset_delete", { name });
export const retroPresetApply = (name: string): Promise<RetroConfig> =>
  invoke("retro_preset_apply", { name });
export const retroSelectPalette = (id: string): Promise<RetroConfig> =>
  invoke("retro_select_palette", { id });

export interface RetroStatus {
  running: boolean;
  supported: boolean;
  screen_permission: boolean;
  accessibility: boolean;
  note: string | null;
}
export const retroStatus = (): Promise<RetroStatus> => invoke("retro_status");
/** `on` / `off` / `toggle` — returns at once; `retro-state-changed` follows. */
export const retroRun = (action: "on" | "off" | "toggle"): Promise<void> =>
  invoke("retro_run", { action });
export const retroToggleFocus = (): Promise<boolean | null> => invoke("retro_toggle_focus");
export const retroToggleLens = (): Promise<boolean | null> => invoke("retro_toggle_lens");
export const retroPreviewStart = (): Promise<void> => invoke("retro_preview_start");
export const retroPreviewStop = (): Promise<void> => invoke("retro_preview_stop");
export const retroOpenPermission = (kind: "screen" | "accessibility"): Promise<void> =>
  invoke("retro_open_permission", { kind });

// ── Clipboard-history cap ───────────────────────────────────────────────────

export interface HistoryLimit {
  /** Current cap. */
  max: number;
  /** Smallest allowed cap. */
  min: number;
  /** Largest allowed cap. */
  ceiling: number;
}

export function getHistoryMax(): Promise<HistoryLimit> {
  return invoke("get_history_max");
}

// ── nosleep — persistent AC sleep profile (v0.124.0, macOS) ─────────────────

export interface NoSleepStatus {
  supported: boolean;
  ac_sleep: number | null;
  battery_sleep: number | null;
  ac_disabled: boolean;
}

export function nosleepStatus(): Promise<NoSleepStatus> {
  return invoke("nosleep_status");
}
/** Toggle the persistent AC sleep lock (admin prompt). Returns the new state. */
export function nosleepSet(disable: boolean): Promise<NoSleepStatus> {
  return invoke("nosleep_set", { disable });
}

/** `alias` — create the shell alias on THIS machine (append to rc / $PROFILE).
 *  Resolves to a human success message; rejects with a human error (duplicate,
 *  fish shell, invalid name). */
export function aliasCreate(name: string, command: string, overwrite: boolean): Promise<string> {
  return invoke("alias_create", { name, command, overwrite });
}

/** One alias definition from the shell-startup chain (rc + sourced files). */
export interface AliasEntry {
  name: string;
  command: string;
  /** Display label of the defining file, e.g. `~/.claude/aliases/aliases.zsh`. */
  file: string;
  /** Defined in the primary rc file (where new aliases are appended). */
  primary: boolean;
}

/** The aliases defined in the current rc file (empty on Windows). */
export function aliasList(): Promise<AliasEntry[]> {
  return invoke("alias_list");
}

/** Remove an alias from the rc file; a miss rejects with a clear message. */
export function aliasDelete(name: string): Promise<string> {
  return invoke("alias_delete", { name });
}

// ── repo — git activity stats (v0.123.0; ranges + clone v0.183.0) ──────────

export type RangeKey = "d30" | "d90" | "d180" | "y1" | "all";
export interface RepoMonth { month: string; commits: number }
export interface RepoFile { path: string; changes: number; churn: number }
export interface RepoExt { ext: string; commits: number; churn: number }
export interface RepoAuthor { name: string; commits: number; churn: number }
export interface RepoCat { cat: string; commits: number }
export interface RepoDayCount { date: string; commits: number }
export interface RepoHotspot { path: string; changes: number; authors: number }
export interface RepoDirStat { dir: string; commits: number; authors: number; bus_factor: number }
export interface RepoCoChange { a: string; b: string; count: number }
export interface ActivityCounts { commits: number; insertions: number; deletions: number; files: number; authors: number; tags: number }
export interface RecentActivity { now: number; day: ActivityCounts; day_prev: ActivityCounts; week: ActivityCounts; week_prev: ActivityCounts }
export interface GithubCounts { pushes: number; prs_opened: number; prs_merged: number; issues_opened: number; issues_closed: number }
/** Per kind: data complete only for items newer than this (Unix s); null = complete. */
export interface GithubCoverage { pushes: number | null; prs: number | null; issues: number | null }
export interface GithubActivity { day: GithubCounts; day_prev: GithubCounts; week: GithubCounts; week_prev: GithubCounts; coverage: GithubCoverage }
export interface RepoBucket { start: string; commits: number; insertions: number; deletions: number }
export interface RepoStats {
  name: string;
  source: string;
  commits: number;
  contributors: number;
  first_commit: string;
  last_commit: string;
  active_days: number;
  insertions: number;
  deletions: number;
  by_weekday: number[];
  by_hour: number[];
  by_month: RepoMonth[];
  top_files: RepoFile[];
  top_exts: RepoExt[];
  top_authors: RepoAuthor[];
  categories: RepoCat[];
  longest_streak: number;
  avg_msg_len: number;
  heatmap: number[][];
  calendar: RepoDayCount[];
  hotspots: RepoHotspot[];
  bus_factor: number;
  dir_bus_factor: RepoDirStat[];
  co_change: RepoCoChange[];
  /** Gapless per-range series (day / Monday-week / month buckets). */
  timeline: RepoBucket[];
  granularity: "day" | "week" | "month" | "";
}
export interface RangedStats { range: RangeKey; stats: RepoStats }
export interface RepoAnalysis { name: string; source: string; github: RepoUrl | null; ranges: RangedStats[]; recent: RecentActivity }
export interface RepoConfig { clone_dir: string; has_token: boolean; gh_available: boolean }
export interface RepoProgress { op: "analyze" | "clone"; phase: string; percent: number }

/** Analyse a repo. `target`: a git URL, a local path, or null for the
 *  Finder-selected .git folder. Sentinel "repo.no_target" = nothing to scan. */
export function repoAnalyze(target: string | null): Promise<RepoAnalysis> {
  return invoke("repo_analyze", { target });
}
/** Write one range's stats to ~/Downloads (no re-clone); returns the path. */
export function repoExport(
  stats: RepoStats,
  range: RangeKey,
  format: "html" | "pdf" = "html",
  recent?: RecentActivity,
  github: GithubActivity | null = null,
): Promise<string> {
  return invoke("repo_export", { stats, range, format, recent, github });
}
/** GitHub pushes / PRs / issues for 24 h and 7 days (+ previous periods). */
export function repoGithubActivity(owner: string, repo: string, now?: number): Promise<GithubActivity> {
  // Pass the analysis' `now` so git and GitHub rows describe the same windows.
  return invoke("repo_github_activity", { owner, repo, now });
}
/** Clone into the configured folder (`name (2)` … when taken); returns the path. */
export function repoClone(url: string): Promise<string> {
  return invoke("repo_clone", { url });
}
export function getRepoConfig(): Promise<RepoConfig> {
  return invoke("get_repo_config");
}
export function setRepoCloneDir(dir: string): Promise<void> {
  return invoke("set_repo_clone_dir", { dir });
}
export function setGithubToken(token: string): Promise<void> {
  return invoke("set_github_token", { token });
}

// ── clock — world clock zone persistence (v0.121.0) ─────────────────────────

/** Raw persisted zones JSON ("" when never set — normalise on the frontend). */
export function getClockZones(): Promise<string> {
  return invoke("get_clock_zones");
}
export function setClockZones(zonesJson: string): Promise<void> {
  return invoke("set_clock_zones", { zonesJson });
}

// ── disk / daisy — DaisyDisk-style usage (v0.120.0) ─────────────────────────

export interface DiskNode {
  name: string;
  size: number;
  is_dir: boolean;
  other?: boolean;
  child_count: number;
  children?: DiskNode[];
}
export interface DiskTopFile {
  path: string;
  size: number;
}
export interface DiskScan {
  root_path: string;
  root_name: string;
  total: number;
  volume_mount: string;
  volume_total: number;
  volume_free: number;
  is_volume_root: boolean;
  tree: DiskNode;
  top_files: DiskTopFile[];
  items: number;
  /** The scanned folder itself was unreadable (macOS: missing Full Disk
   *  Access). Omitted by the backend when false. */
  access_denied?: boolean;
}
export interface DiskScanProgress {
  items: number;
  bytes: number;
}

/** Scan a folder (blank → home dir). Emits `disk-scan-progress` while walking. */
export function diskScan(path: string | null): Promise<DiskScan> {
  return invoke("disk_scan", { path });
}
/** Move a scanned path to the Trash (the DaisyDisk collector). */
export function diskTrash(path: string): Promise<void> {
  return invoke("disk_trash", { path });
}
/** Per-path outcome of a collector run (mirrors Rust `TrashReport`). */
export interface DiskTrashReport {
  trashed: string[];
  failed: { path: string; error: string }[];
}
/** Move a whole collection to the Trash in one go (v0.169.0). One failure
 *  never aborts the rest — read the report. */
export function diskTrashMany(paths: string[]): Promise<DiskTrashReport> {
  return invoke("disk_trash_many", { paths });
}

// ── adb — Android device control (v0.119.0) ─────────────────────────────────

export interface AdbDevice {
  serial: string;
  /** "device" | "unauthorized" | "offline" (verbatim from adb). */
  state: string;
  model: string;
  wifi: boolean;
}

export interface AdbStatus {
  found: boolean;
  devices: AdbDevice[];
  recording: boolean;
}

export interface AdbDashboard {
  model: string;
  manufacturer: string;
  android_version: string;
  sdk: string;
  build_id: string;
  uptime_secs: number;
  battery_level: number | null;
  battery_status: string;
  battery_health: string;
  battery_temp_c: number | null;
  battery_voltage_mv: number | null;
  mem_total_kb: number;
  mem_used_kb: number;
  storage_total_kb: number;
  storage_used_kb: number;
  wifi_ssid: string;
  ip: string;
  rssi_dbm: number | null;
  resolution: string;
  dpi: string;
  brightness: number | null;
  volume_media: number | null;
}

export function adbStatus(): Promise<AdbStatus> {
  return invoke("adb_status");
}
export function adbDashboard(serial: string): Promise<AdbDashboard> {
  return invoke("adb_dashboard", { serial });
}
/** what: brightness | volume_media/ring/alarm | wifi | bluetooth | airplane |
 *  dnd | screen_wake/sleep/lock (the audited ADBOSS command forms). */
export function adbSet(serial: string, what: string, value: number): Promise<void> {
  return invoke("adb_set", { serial, what, value });
}
export function adbKey(serial: string, keycode: string): Promise<void> {
  return invoke("adb_key", { serial, keycode });
}
export function adbText(serial: string, text: string): Promise<void> {
  return invoke("adb_text", { serial, text });
}
export function adbTap(serial: string, x: number, y: number): Promise<void> {
  return invoke("adb_tap", { serial, x, y });
}
export function adbSwipe(
  serial: string,
  x1: number,
  y1: number,
  x2: number,
  y2: number,
  durMs: number,
): Promise<void> {
  return invoke("adb_swipe", { serial, x1, y1, x2, y2, durMs });
}
/** Device screenshot → Mac clipboard + history (canonical PNG path). */
export function adbScreenshot(serial: string): Promise<void> {
  return invoke("adb_screenshot", { serial });
}
export function adbRecordStart(serial: string): Promise<void> {
  return invoke("adb_record_start", { serial });
}
/** Stops, pulls to ~/Downloads and reveals; returns the local path. */
export function adbRecordStop(): Promise<string> {
  return invoke("adb_record_stop");
}
export function adbPackages(serial: string, includeSystem: boolean): Promise<string[]> {
  return invoke("adb_packages", { serial, includeSystem });
}
/** action: launch | stop | clear | disable | enable | uninstall. */
export function adbAppAction(serial: string, action: string, pkg: string): Promise<string> {
  return invoke("adb_app_action", { serial, action, package: pkg });
}
/** Returns the device's WLAN IP (best-effort) for the connect step. */
export function adbWifiTcpip(serial: string, port: number): Promise<string> {
  return invoke("adb_wifi_tcpip", { serial, port });
}
export function adbWifiConnect(ipPort: string): Promise<string> {
  return invoke("adb_wifi_connect", { ipPort });
}
export function adbWifiDisconnect(serial: string): Promise<void> {
  return invoke("adb_wifi_disconnect", { serial });
}

// ── loc — lines-of-code statistics (v0.117.0) ───────────────────────────────

export interface LocLanguage {
  name: string;
  files: number;
  code: number;
  comments: number;
  blanks: number;
  /** Share of all code lines, 0..100. */
  code_pct: number;
}

export interface LocReport {
  root_label: string;
  paths: string[];
  respected_ignores: boolean;
  languages: LocLanguage[];
  total_files: number;
  total_code: number;
  total_comments: number;
  total_blanks: number;
  total_lines: number;
  inaccurate: boolean;
  /** Immediate subdirectory names — what the panel offers to descend into. */
  subdirs: string[];
}

/** Count lines of code. Omitted `paths` → the live Finder selection (macOS).
 *  Sentinels: "loc.no_selection" (nothing selected), the Finder Automation
 *  sentinel, or a plain error string. */
export function locCount(paths: string[] | null, respectIgnores: boolean): Promise<LocReport> {
  return invoke("loc_count", { paths, respectIgnores });
}

/** Export the loc report to ~/Downloads and reveal it. Returns the path.
 *  One HTML renderer in Rust feeds all three formats, so they cannot drift. */
export function locExport(report: LocReport, format: "html" | "pdf" | "png"): Promise<string> {
  return invoke("loc_export", { report, format });
}

// ── System sleep status (footer indicator, v0.114.0, macOS) ─────────────────

export interface SleepStatus {
  /** false on non-macOS or when `pmset` failed — hide the indicator. */
  supported: boolean;
  /** The ACTIVE pmset profile has `sleep 0` — idle sleep never happens. */
  sleep_disabled: boolean;
  /** ≥1 counted PreventUserIdleSystemSleep assertion is active. */
  prevented: boolean;
  /** ≥1 counted assertion has no timeout (held until its process lets go). */
  indefinite: boolean;
  /** Largest assertion timeout in seconds = time until sleep is possible. */
  max_timeout_secs: number | null;
  /** The display is held on (an assertion, or the profile's `displaysleep 0`). */
  display_on?: boolean;
  /** Who holds the display on. */
  display_holders?: string[];
  /** Deduplicated holder names with counts, e.g. ["caffeinate ×4", "sharingd"]. */
  holders: string[];
}

export function getSleepStatus(): Promise<SleepStatus> {
  return invoke("get_sleep_status");
}

// ── Free disk space (footer, v0.195.0) ─────────────────────────────────────

export interface FreeSpace {
  /** Volume name as the OS shows it, e.g. "Macintosh HD". */
  name: string;
  mount: string;
  /** Bytes available now (macOS: incl. purgeable, as in System Settings). */
  available: number;
  total: number;
}

export function getFreeSpace(): Promise<FreeSpace | null> {
  return invoke("get_free_space");
}

// ── CRT popup animation duration (v0.113.0) ─────────────────────────────────

export interface CrtAnimation {
  /** Power-on duration in ms; `0` = animation off. The power-off is derived. */
  ms: number;
  min: number;
  max: number;
  default_ms: number;
}

export function getCrtAnimation(): Promise<CrtAnimation> {
  return invoke("get_crt_animation");
}
/** Persist the duration (clamped backend-side, `0` = off); returns the stored value. */
export function setCrtAnimation(ms: number): Promise<number> {
  return invoke("set_crt_animation", { ms });
}

// ── Animation stage: Full / Reduced / Off (v0.163.0) ────────────────────────

export function getAnimationStage(): Promise<string> {
  return invoke("get_animation_stage");
}
/** Persist the stage (whitelisted backend-side); returns the stored value and
 *  broadcasts `animation-stage-changed` to every window. */
export function setAnimationStage(stage: string): Promise<string> {
  return invoke("set_animation_stage", { stage });
}

/** Size / dead-space readout of history.db (PERFORMANCE-PLAN A1). */
export interface DbSpace {
  bytes: number;
  freelist_pages: number;
  page_count: number;
}
export function getDbSpace(): Promise<DbSpace> {
  return invoke("db_space");
}
/** Full VACUUM on demand (seconds on a large file; runs off the main thread). */
export function compactDb(): Promise<DbSpace> {
  return invoke("db_compact");
}

/** Set the cap (clamped backend-side) and prune now; returns the stored value. */
export function setHistoryMax(max: number): Promise<number> {
  return invoke("set_history_max", { max });
}
export function setWeatherConfig(
  apiKey: string | null,
  units: string | null,
): Promise<void> {
  return invoke("set_weather_config", { apiKey, units });
}

// ── Audio swap (replace / overlay a video's audio) ───────────────────────────

export type SwapMode = "replace" | "mix";

/** ffmpeg mux spec (camelCase → Rust `SwapSpec`). Times in seconds. */
export interface SwapSpec {
  mode: SwapMode;
  startSeconds: number;
  audioIn: number;
  audioOut: number | null;
  overlayVolume: number;
  originalVolume: number;
  videoSeconds: number;
}

/** Sentinels surfaced by the audio-swap commands. */
export const ERR_NO_YTDLP = "audioswap.no_ytdlp";
export const ERR_NO_FFMPEG_SWAP = "audioswap.no_ffmpeg";

/** The Finder-selected video the overlay should preload (or null). */
export function audioSwapGetSelectedVideo(): Promise<string | null> {
  return invoke("audio_swap_get_selected_video");
}
/** Media duration in seconds (video or audio), or null if unreadable. */
export function audioSwapProbe(path: string): Promise<number | null> {
  return invoke("audio_swap_probe", { path });
}
/** Whether yt-dlp is installed (gates the YouTube field). */
export function audioSwapYtdlpAvailable(): Promise<boolean> {
  return invoke("audio_swap_ytdlp_available");
}
/** Download a URL's audio via yt-dlp; returns the produced file path. */
export function audioSwapDownloadYoutube(url: string): Promise<string> {
  return invoke("audio_swap_download_youtube", { url });
}
/** Mux the audio into the video; returns the output path (revealed in Finder). */
export function audioSwapApply(
  video: string,
  audio: string,
  spec: SwapSpec,
): Promise<string> {
  return invoke("audio_swap_apply", { video, audio, spec });
}
/** Close the audio-swap overlay window. */
export function audioSwapCancelOverlay(): Promise<void> {
  return invoke("audio_swap_cancel_overlay");
}

// ── Social download + trim ───────────────────────────────────────────────────

export type DlMode = "video" | "audio";

/** Whether yt-dlp is installed (gates the download buttons). */
export function socialYtdlpAvailable(): Promise<boolean> {
  return invoke("social_ytdlp_available");
}
/** Download a social-media URL (video/audio) → Downloads; returns the path. */
export interface SocialMeta {
  url: string;
  title: string;
  uploader: string;
  duration_s: number | null;
  thumbnail: string | null;
  description: string;
  /** A playlist (SoundCloud set / track page): its size as the site reports
   *  it; null for a single item. */
  track_count: number | null;
  /** A playlist's track URLs in order (bounded); empty for a single item. */
  entries: string[];
}

/** Title/channel/duration/thumbnail/description for one link (yt-dlp, ~4 s). */
export function socialMetadata(url: string): Promise<SocialMeta> {
  return invoke("social_metadata", { url });
}

import type { BenchRun, MachineInfo } from "./bench";

export interface BenchPlan {
  workloads: string[];
  estimated_seconds: number;
  threads: number;
  baseline_machine: string;
  machine: MachineInfo;
}

/** What the preview shows BEFORE anything runs. */
export function benchPlan(): Promise<BenchPlan> {
  return invoke("bench_plan");
}
/** Runs the benchmark (~9 s, saturates every core) and files the result. */
export function benchRun(): Promise<BenchRun> {
  return invoke("bench_run");
}
export function benchHistory(): Promise<BenchRun[]> {
  return invoke("bench_history");
}
export function benchDelete(id: string): Promise<void> {
  return invoke("bench_delete", { id });
}
/** Import a run another machine produced (its JSON file). */
export function benchImport(path: string): Promise<BenchRun> {
  return invoke("bench_import", { path });
}
/** One id = a run report; several = a comparison, first one is the reference. */
export function benchExport(ids: string[], format: "html" | "pdf"): Promise<string> {
  return invoke("bench_export", { ids, format });
}

/** Show one file in Finder/Explorer. */
export function revealPath(path: string): Promise<void> {
  return invoke("reveal_path", { path });
}

/** Download the small audio-only proxy used for scrubbing the trim range in the
 *  preview. Lands in the app cache (inside the asset-protocol scope) and is
 *  reused for the same URL. Returns its local path. */
/** One deduction row of the Bruno export. */
export interface BrunoLine {
  label: string;
  value: number;
}

/** The finished Bruno breakdown, exactly as the popup showed it — the export
 *  renders, it never computes (bruno computes in TS). */
export interface BrunoReportPayload {
  mode: "employee" | "self";
  base_year: number;
  net_year: number;
  net_month: number;
  deduction_rate: number;
  marginal_rate: number;
  taxes: BrunoLine[];
  social: BrunoLine[];
  assumptions: string;
}

/** Bruno breakdown → HTML/PDF in the shared report design (Downloads, revealed). */
export function brunoExport(report: BrunoReportPayload, format: "html" | "pdf"): Promise<string> {
  return invoke("bruno_export", { report, format });
}

/** One paired Bluetooth device (macOS). `kind` is best-effort from the
 *  Class-of-Device — LE devices broadcast none and read as "Gerät". */
export interface BtDevice {
  name: string;
  address: string;
  connected: boolean;
  kind: string;
}

export function bluetoothList(): Promise<BtDevice[]> {
  return invoke("bluetooth_list");
}
/** ⚠️ Blocks server-side until the OS timeout (~10 s on an off device). */
export function bluetoothConnect(address: string): Promise<void> {
  return invoke("bluetooth_connect", { address });
}
export function bluetoothDisconnect(address: string): Promise<void> {
  return invoke("bluetooth_disconnect", { address });
}
/** Unpair — removes the pairing record; re-pairing needs the device's pairing
 *  mode again. Uses a private selector server-side (no public unpair API). */
export function bluetoothUnpair(address: string): Promise<void> {
  return invoke("bluetooth_unpair", { address });
}

export function socialAudioProxy(url: string): Promise<string> {
  return invoke("social_audio_proxy", { url });
}

export function socialDownload(
  url: string,
  mode: DlMode,
  /** Batch downloads pass false — see the Rust doc for why revealing each
   *  file would kill the queue that started it. */
  reveal = true,
  /** Optional trim range in seconds. ⚠️ Absent = the download is exactly what it
   *  was before the trim feature existed (pinned on the Rust side). */
  section?: [number, number],
  /** File name to use instead of yt-dlp's metadata (ZDF page videos). */
  title?: string,
  /** Sub-folder of Downloads (a SoundCloud set's name). Absent = Downloads. */
  folder?: string,
): Promise<string> {
  return invoke("social_download", { url, mode, reveal, section, title, folder });
}

/** One video embedded on a zdfheute article. */
export interface PageVideo {
  id: string;
  url: string;
  title: string;
  description: string;
  thumbnail: string | null;
}
/** Every video on a zdfheute article — yt-dlp alone finds only the lead one.
 *  Empty for any other page. */
export function zdfPageVideos(url: string): Promise<PageVideo[]> {
  return invoke("zdf_page_videos", { url });
}

export interface TrimFileInfo {
  duration: number;
  is_video: boolean;
}
/** Open the trim overlay window. */
export function trimOpenOverlay(): Promise<void> {
  return invoke("trim_open_overlay");
}
/** Close the trim overlay window. */
export function trimCancelOverlay(): Promise<void> {
  return invoke("trim_cancel_overlay");
}
/** Duration + whether the file has video, for the trim timeline. */
export function trimFileInfo(path: string): Promise<TrimFileInfo | null> {
  return invoke("trim_file_info", { path });
}

export interface TrimPreview {
  path: string;
  preview_path: string | null;
  duration: number;
  is_video: boolean;
  peaks: number[];
}

/** Probe a media file, stage a cache hardlink for inline playback, and extract waveform peaks. */
export function trimPreparePreview(path: string): Promise<TrimPreview> {
  return invoke("trim_prepare_preview", { path });
}
/** Trim a file to [start, end] (seconds); returns the output path (revealed).
 *  When `audioOnly` is true, extracts only the audio track as `<stem>-audio.m4a`. */
export function trimApply(
  input: string,
  start: number,
  end: number,
  lossless: boolean,
  audioOnly = false,
): Promise<string> {
  return invoke("trim_apply", { input, start, end, lossless, audioOnly });
}

/** Fire the eyedropper (macOS NSColorSampler loupe / Windows GDI overlay)
 *  *without* opening the popup or modal. The picked hex (`#RRGGBB`) lands
 *  on the system clipboard and as a Text History entry. Backend dispatches
 *  asynchronously — this promise resolves immediately once the picker
 *  is queued. Parallel to `ocrRegion` / `screenshotRegion` — the
 *  global-shortcut UX, not the modal UX. */
export function eyedropperToClipboard(): Promise<void> {
  return invoke("eyedropper_to_clipboard");
}

// ── Power commands (rz / optim / rmvvls) ──────────────────────────────

/** Result of `rz <W>x<H>`. */
export interface ResizeResult {
  width: number;
  height: number;
  bytes: number;
}

/** Resize the clipboard image to `width × height` using Lanczos3
 *  sampling. The resized PNG replaces the clipboard contents and is
 *  also pushed to History. Backend: `commands::resize_clipboard_image`. */
export function resizeClipboardImage(
  width: number,
  height: number,
): Promise<ResizeResult> {
  return invoke("resize_clipboard_image", { width, height });
}

/** Result of `optim`. `path` is the saved file, `before_bytes` /
 *  `after_bytes` let the UI show a "saved 12.3 KB → 8.1 KB" toast. */
export interface OptimResult {
  path: string;
  before_bytes: number;
  after_bytes: number;
}

/** Read the clipboard PNG, run through oxipng (lossless), save to
 *  `~/Downloads/inspector-rust-optim-<ts>.png`. Backend:
 *  `commands::optimize_clipboard_image`. */
export function optimizeClipboardImage(): Promise<OptimResult> {
  return invoke("optimize_clipboard_image");
}

/** Strip vowels (aeiou + AEIOU + ä/ö/ü/Ä/Ö/Ü) from `text` and write
 *  the result to the clipboard + History. Returns the stripped string
 *  for the UI to display. Backend: `commands::remove_vowels_to_clipboard`. */
export function removeVowelsToClipboard(text: string): Promise<string> {
  return invoke("remove_vowels_to_clipboard", { text });
}

// ── System commands (kill / reboot / shutdown / lock) ────────────────

/** One row from the kill-picker process list. */
export interface ProcessInfo {
  pid: number;
  name: string;
  memory_mb: number;
  exe: string;
}

/** Snapshot of currently-running processes, sorted by memory desc.
 *  Excludes the Inspector Rust process itself. Backend:
 *  `commands::list_processes`. */
export function listProcesses(): Promise<ProcessInfo[]> {
  return invoke("list_processes");
}

/** Send SIGTERM (graceful) or SIGKILL (force) to a process. Errors
 *  if the PID is unknown or we don't have permission. Backend:
 *  `commands::kill_process`. */
export function killProcess(pid: number, force: boolean): Promise<void> {
  return invoke("kill_process", { pid, force });
}

/** Restart the system gracefully (osascript → loginwindow). macOS-only;
 *  Windows returns "not implemented". Backend: `commands::system_reboot`. */
export function systemReboot(): Promise<void> {
  return invoke("system_reboot");
}

/** Power down the system gracefully. macOS-only; same semantics as
 *  reboot but a different Apple Event. Backend: `commands::system_shutdown`. */
export function systemShutdown(): Promise<void> {
  return invoke("system_shutdown");
}

/** Lock the screen (`pmset displaysleepnow`). macOS-only; no privilege
 *  required. Backend: `commands::system_lock`. */
export function systemLock(): Promise<void> {
  return invoke("system_lock");
}

/** Adjust system output volume by `delta` percentage points (+ louder,
 *  − quieter). Returns the new level (0–100). Bound to Shift+↑ / Shift+↓
 *  in the popup. macOS-only; Windows errors. Backend:
 *  `commands::adjust_volume`. */
export function adjustVolume(delta: number): Promise<number> {
  return invoke("adjust_volume", { delta });
}

/** Read the current system output volume (0–100), or null if no read-back
 *  (e.g. Windows). Backend: `commands::get_system_volume`. */
export function getSystemVolume(): Promise<number | null> {
  return invoke("get_system_volume");
}

/** Set the system output volume to an absolute level (0–100); returns the
 *  applied level, or null if unsupported. Backend: `commands::set_system_volume`. */
export function setSystemVolume(level: number): Promise<number | null> {
  return invoke("set_system_volume", { level });
}

/** Toggle system output mute. Returns the new state (`true` = now
 *  muted). The `mute` search-bar command. macOS-only. Backend:
 *  `commands::toggle_mute`. */
export function toggleMute(): Promise<boolean> {
  return invoke("toggle_mute");
}

/** Commit an already-transformed string to the clipboard + a new Text
 *  history entry. Used by the string-manipulation transforms
 *  (`Cmd/Ctrl+1…9` on a selected text entry — see `lib/text-transform.ts`).
 *  Backend: `commands::commit_transformed_text`. */
export function commitTransformedText(
  text: string,
  sourceId?: number | null,
  kind?: string | null,
): Promise<void> {
  return invoke("commit_transformed_text", {
    text,
    sourceId: sourceId ?? null,
    kind: kind ?? null,
  });
}

/** Whether the history list draws the lineage rails that connect a derived
 *  copy to the clip it came from (v0.93.1, default on). */
export function getLineageHighlight(): Promise<boolean> {
  return invoke("get_lineage_highlight");
}

/** Persist the lineage-rail preference. */
export function setLineageHighlight(value: boolean): Promise<void> {
  return invoke("set_lineage_highlight", { value });
}

// ── macOS Screen Recording permission ──────────────────────────────────────

/** Whether Inspector Rust currently has Screen Recording (TCC ScreenCapture)
 *  granted. Required for OCR to work — `screencapture -i` is attributed
 *  to Inspector Rust, so without this the marquee never appears. Always
 *  `true` on non-macOS. */
export function getScreenRecordingStatus(): Promise<boolean> {
  return invoke("get_screen_recording_status");
}

/** Trigger the macOS Screen Recording prompt. Returns the (almost
 *  always false) status immediately after firing. */
export function requestScreenRecordingGrant(): Promise<boolean> {
  return invoke("request_screen_recording_grant");
}

/** Open System Settings → Privacy & Security → Screen Recording. */
export function openScreenRecordingSettings(): Promise<void> {
  return invoke("open_screen_recording_settings");
}

/** Reset the Screen Recording TCC entry for Inspector Rust (no sudo) and
 *  re-fire the prompt. Use when System Settings shows Inspector Rust as
 *  enabled but the running process still sees the policy as denied. */
export function forceResetScreenRecordingGrant(): Promise<boolean> {
  return invoke("force_reset_screen_recording_grant");
}

// ── Automation → Finder (macOS) ────────────────────────────────────────

/** Whether Inspector Rust can read the Finder selection (Automation →
 *  Finder TCC grant). Probes by running a no-op `tell application "Finder"`
 *  script; macOS fires the Automation prompt on the first uninitialised
 *  call ever, then this is silent on every subsequent check. Always
 *  `true` on non-macOS. */
export function getFinderAutomationStatus(): Promise<boolean> {
  return invoke("get_finder_automation_status");
}

/** True on macOS 15.4+ when Pasteboard privacy is set to "Always Deny". */
export function getPasteboardAccessDenied(): Promise<boolean> {
  return invoke("get_pasteboard_access_denied");
}

/** Open System Settings → Privacy & Security → Automation, the pane
 *  with the per-app sub-toggles. */
export function openFinderAutomationSettings(): Promise<void> {
  return invoke("open_finder_automation_settings");
}

/** Open System Settings → Privacy & Security → Full Disk Access — used by `disk`
 *  when a scan's root is permission-denied. */
export function openFullDiskAccess(): Promise<void> {
  return invoke("open_full_disk_access_settings");
}

/** `tccutil reset AppleEvents` for Inspector Rust + re-probe (which
 *  re-fires the Automation prompt). Use when System Settings shows the
 *  toggle on but Inspector Rust still can't see the Finder selection. */
export function forceResetFinderAutomationGrant(): Promise<boolean> {
  return invoke("force_reset_finder_automation_grant");
}

// ── Linux desktop shortcuts (GNOME/Cinnamon) ───────────────────────────────

export interface LinuxShortcutCandidate {
  binding: string;
  display: string;
  free: boolean;
}

export interface LinuxShortcutRow {
  id: string;
  name: string;
  arg: string;
  candidates: LinuxShortcutCandidate[];
  chosen: string;
  chosen_display: string;
}

export interface LinuxShortcutSetupScan {
  desktop: string;
  profile: string;
  can_configure: boolean;
  message: string | null;
  terminal_profiles_to_fix: number;
  rows: LinuxShortcutRow[];
  saved_summary: string | null;
}

export function linuxScanDesktopShortcuts(): Promise<LinuxShortcutSetupScan> {
  return invoke("linux_scan_desktop_shortcuts");
}

export function linuxApplyDesktopShortcuts(
  bindings: Array<{ id: string; binding: string }>,
): Promise<void> {
  return invoke("linux_apply_desktop_shortcuts", { bindings });
}

export function linuxWebHotkeyToGsettings(shortcut: string): Promise<string> {
  return invoke("linux_web_hotkey_to_gsettings", { shortcut });
}

// ------------------------------------------------------------------- iris

/** Live state of the `iris` mic-triggered screen vignette. */
export type IrisStatus = {
  active: boolean;
  /** SPL on the disco-controller convention (`dBFS + 90`). */
  threshold_spl: number;
  over: boolean;
  min_spl: number;
  max_spl: number;
};

/** Arm iris. Omit the threshold to reuse the last saved one. Returns the
 *  clamped threshold actually applied. */
export function irisStart(thresholdSpl?: number): Promise<number> {
  return invoke("iris_start", { thresholdSpl });
}

export function irisStop(): Promise<void> {
  return invoke("iris_stop");
}

export function irisStatus(): Promise<IrisStatus> {
  return invoke("iris_status");
}

/** Retune a running session (or persist for the next arm). */
export function irisSetThreshold(thresholdSpl: number): Promise<number> {
  return invoke("iris_set_threshold", { thresholdSpl });
}

// ── pagespeed — Google PageSpeed Insights (v0.142.0) ────────────────────────

export interface PsCategory { id: string; label: string; score: number | null }
export interface PsMetric { id: string; label: string; display: string; score: number | null }
export interface PsRun {
  strategy: string;
  categories: PsCategory[];
  metrics: PsMetric[];
  final_url: string;
  fetch_time: string;
  lighthouse_version: string;
}
export interface PageSpeedReport {
  url: string;
  desktop: PsRun | null;
  mobile: PsRun | null;
  /** Why a strategy is missing — never silently empty. */
  errors: string[];
}

/** Analyse a URL. Both strategies run in parallel in the backend. */
export function pagespeedAnalyze(url: string): Promise<PageSpeedReport> {
  return invoke("pagespeed_analyze", { url });
}
/** Export desktop AND mobile as one document. Returns the written path. */
export function pagespeedExport(report: PageSpeedReport, format: "html" | "pdf"): Promise<string> {
  return invoke("pagespeed_export", { report, format });
}
/** Only WHETHER a key is stored — the key itself never crosses IPC. */
export function getPagespeedKey(): Promise<boolean> {
  return invoke("get_pagespeed_key");
}
export function setPagespeedKey(key: string): Promise<void> {
  return invoke("set_pagespeed_key", { key });
}

/** Save QR output to Downloads. Returns the written path. */
export function qrSave(output: { pngB64: string } | { matrix: boolean[][] }): Promise<string> {
  return invoke("qr_save", output);
}

export interface IpReport {
  ip: string;
  city?: string;
  region?: string;
  country?: string;
  country_code?: string;
  postal?: string;
  latitude?: number;
  longitude?: number;
  timezone?: string;
  organization?: string;
  asn?: string;
}

/** Fetch public IP and approximate location; no result is persisted. */
export function ipFetch(): Promise<IpReport> {
  return invoke("ip_fetch");
}

/** Result of one speed test (`speedtest`; backend speedtest.rs). Rates in
 *  bits/s; a phase that failed is `null`, never 0. */
export interface SpeedtestResult {
  at: number;
  download_bps: number | null;
  upload_bps: number | null;
  /** Idle latency: network round trip, Cloudflare's server time removed. */
  latency_ms: number | null;
  jitter_ms: number | null;
  /** Latency while the download / upload runs (one loaded connection). */
  loaded_down_ms: number | null;
  loaded_up_ms: number | null;
  /** Cloudflare data centre (IATA code, e.g. "TXL"). */
  colo: string | null;
  country: string | null;
  ip: string | null;
}

export interface SpeedtestHistoryEntry {
  id: number;
  at: number;
  download_bps: number | null;
  upload_bps: number | null;
  latency_ms: number | null;
  jitter_ms: number | null;
  loaded_down_ms: number | null;
  loaded_up_ms: number | null;
  colo: string | null;
  country: string | null;
}

/** `speedtest-progress` payload. `value`: ms for latency, bits/s otherwise. */
export interface SpeedtestProgress {
  phase: "meta" | "latency" | "download" | "upload";
  fraction: number;
  value: number | null;
}

/** Run a speed test (10–20 s). Rejects with `speedtest.busy` while one runs. */
export function speedtestRun(): Promise<SpeedtestResult> {
  return invoke("speedtest_run");
}

export function speedtestRunning(): Promise<boolean> {
  return invoke("speedtest_running");
}

export function speedtestHistory(limit?: number): Promise<SpeedtestHistoryEntry[]> {
  return invoke("speedtest_history", { limit });
}

export function speedtestClearHistory(): Promise<void> {
  return invoke("speedtest_clear_history");
}

/** Exchange rates for `convert` / `cv`: every rate as the EUR value of ONE
 *  unit (`EUR: 1`, `USD: 0.85…`, `BTC: 73319`). Backend: `fx_rates.rs`. */
export interface FxRates {
  eur_per: Record<string, number>;
  ecb_date: string | null;
  ecb_fetched_ms: number | null;
  crypto_fetched_ms: number | null;
  stale: boolean;
  error: string | null;
}

export function fxRates(force = false): Promise<FxRates> {
  return invoke("fx_rates", { force });
}

// ── btsniff: Bluetooth capture analyzer ──────────────────────────────────────
import type {
  BtPacketDetail,
  CaptureStats,
  OpenResult,
} from "./bluetooth-capture";

/** Load + parse a capture file (.pklg / btsnoop / pcapng) into the session. */
export function btsniffOpenFile(path: string): Promise<OpenResult> {
  return invoke("btsniff_open_file", { path });
}

/** Inspector detail for one packet (bytes + decoded fields + byte-diff mask). */
export function btsniffPacket(index: number): Promise<BtPacketDetail> {
  return invoke("btsniff_packet", { index });
}

/** The current session summary. */
export function btsniffStats(): Promise<CaptureStats> {
  return invoke("btsniff_stats");
}

/** Serialise the loaded session to JSON and write it to `path`. */
export function btsniffExportJson(path: string): Promise<void> {
  return invoke("btsniff_export_json", { path });
}

/** The timestamped default export filename (no device data). */
export function btsniffDefaultFilename(): Promise<string> {
  return invoke("btsniff_default_filename");
}

/** Sanitise a user-edited export filename (strips paths + MAC addresses). */
export function btsniffSanitizeFilename(name: string): Promise<string> {
  return invoke("btsniff_sanitize_filename", { name });
}

// ── btsniff live capture (Stage 2) ────────────────────────────────────────────
import type {
  BtPacketDetail as BtLiveDetail,
  LiveStatus,
  SetupStatus,
} from "./bluetooth-capture";

/** Whether a live capture backend exists on this platform (§16). */
export function btsniffSetupStatus(): Promise<SetupStatus> {
  return invoke("btsniff_setup_status");
}

export function btsniffLiveStart(): Promise<LiveStatus> {
  return invoke("btsniff_live_start");
}

export function btsniffLiveStop(): Promise<LiveStatus> {
  return invoke("btsniff_live_stop");
}

/** Freeze the VIEW only — the backend keeps capturing into the buffer (§9). */
export function btsniffLivePause(): Promise<LiveStatus> {
  return invoke("btsniff_live_pause");
}

export function btsniffLiveResume(): Promise<LiveStatus> {
  return invoke("btsniff_live_resume");
}

export function btsniffLiveClear(): Promise<LiveStatus> {
  return invoke("btsniff_live_clear");
}

export function btsniffLiveStatus(): Promise<LiveStatus> {
  return invoke("btsniff_live_status");
}

/** Inspector detail for a live packet, by its stable index. */
export function btsniffLivePacket(index: number): Promise<BtLiveDetail> {
  return invoke("btsniff_live_packet", { index });
}

export function btsniffLiveExportJson(path: string): Promise<void> {
  return invoke("btsniff_live_export_json", { path });
}

// ── mailcheck ─────────────────────────────────────────────────────────────────
import type { MailCheckResult } from "./mailcheck";

/** Layered e-mail deliverability check (syntax → DNS/MX → non-invasive SMTP). */
export function mailcheckRun(email: string): Promise<MailCheckResult> {
  return invoke("mailcheck_run", { email });
}

/** App version (e.g. "0.185.0") via a custom command — see `app_version`. */
export function appVersion(): Promise<string> {
  return invoke<string>("app_version");
}

// ── AI tasks (task / ki) ──────────────────────────────────────────────────────
import type { GestureBinding, GestureBindingsView } from "./gesture-bindings";
import type { AiConfig, AiProviderId, AiProviderStatus, AiTask, AiTaskDraft, AiTaskRun, AiTasksState, Generated, ScriptLanguage } from "./tasks";

export function aiProviderStatus(): Promise<AiProviderStatus[]> {
  return invoke("ai_provider_status");
}
/** Store (or, with an empty key, remove) a provider's API key in the keychain. */
export function aiSetKey(provider: AiProviderId, key: string): Promise<void> {
  return invoke("ai_set_key", { provider, key });
}
export function aiTestProvider(provider: AiProviderId): Promise<string> {
  return invoke("ai_test_provider", { provider });
}
export function aiGetConfig(): Promise<AiConfig> {
  return invoke("ai_get_config");
}
export function aiSetConfig(config: AiConfig): Promise<void> {
  return invoke("ai_set_config", { config });
}
export function aiTasksState(): Promise<AiTasksState> {
  return invoke("ai_tasks_state");
}
/** Ask the AI for a script — a draft; nothing is saved or run. */
export function aiTaskGenerate(args: {
  provider: AiProviderId;
  description: string;
  previousLanguage?: ScriptLanguage | null;
  previousScript?: string | null;
  feedback?: string | null;
}): Promise<Generated> {
  return invoke("ai_task_generate", {
    provider: args.provider,
    description: args.description,
    previousLanguage: args.previousLanguage ?? null,
    previousScript: args.previousScript ?? null,
    feedback: args.feedback ?? null,
  });
}
export function aiTaskSave(draft: AiTaskDraft): Promise<AiTask> {
  return invoke("ai_task_save", { draft });
}
/** Approve exactly the version whose hash the user was shown. */
export function aiTaskApprove(id: number, hash: string): Promise<AiTask> {
  return invoke("ai_task_approve", { id, hash });
}
export function aiTaskRevoke(id: number): Promise<void> {
  return invoke("ai_task_revoke", { id });
}
export function aiTaskSetEnabled(id: number, enabled: boolean): Promise<void> {
  return invoke("ai_task_set_enabled", { id, enabled });
}
export function aiTaskDelete(id: number): Promise<void> {
  return invoke("ai_task_delete", { id });
}
export function aiTasksSetPaused(paused: boolean): Promise<void> {
  return invoke("ai_tasks_set_paused", { paused });
}
export function aiTaskRunNow(id: number): Promise<AiTaskRun | null> {
  return invoke("ai_task_run_now", { id });
}
export function aiTaskRuns(id: number, limit?: number): Promise<AiTaskRun[]> {
  return invoke("ai_task_runs", { id, limit: limit ?? null });
}

// ── pulse (backend pulse/) ─────────────────────────────────────────────────

/** One 5-s sample from the pulse sampler. Rates per second. */
export interface PulseSample {
  ts: number;
  dur: number;
  /** 1 normal, 2 warn, 4 critical (0 unknown). */
  pressure: number;
  swap_used: number;
  swap_total: number;
  swapout_bps: number;
  swapin_bps: number;
  pageout_bps: number;
  compress_ps: number;
  decompress_ps: number;
  ssd_write_bps: number;
  ssd_read_bps: number;
  /** Estimated swap share of the SSD writes. */
  swap_write_bps: number;
  cpu_pct: number | null;
  thermal: number;
  wired: number;
  active: number;
  inactive: number;
  free: number;
  compressor: number;
}

export interface PulseGroup {
  name: string;
  footprint: number;
  write_bps: number;
  procs: number;
}

export interface PulseOverhead {
  samples: number;
  sample_avg_ms: number;
  sample_max_ms: number;
  scans: number;
  scan_avg_ms: number;
  scan_max_ms: number;
  rows_written: number;
  cpu_secs: number;
  cpu_pct: number;
  running_secs: number;
}

export interface PulseSmart {
  percentage_used: number | null;
  data_written_bytes: number | null;
  model: string | null;
  at: number;
}

export interface PulseLive {
  supported: boolean;
  enabled: boolean;
  latest: PulseSample | null;
  recent: PulseSample[];
  groups: PulseGroup[];
  groups_at: number;
  unreadable: number;
  disk_found: boolean;
  capacity: number | null;
  overhead: PulseOverhead;
  db_bytes: number;
  smart: PulseSmart | null;
  smartctl_present: boolean | null;
  last_error: string | null;
}

export interface PulseCauser {
  name: string;
  written: number;
  peak_footprint: number;
}

/** One aggregate bucket (1 min, 15 min, hour or day). */
export interface PulseAgg {
  ts: number;
  secs: number;
  p_normal: number;
  p_warn: number;
  p_crit: number;
  swap_min: number;
  swap_avg: number;
  swap_max: number;
  swap_total: number;
  written: number;
  read: number;
  swap_written: number;
  swapped_in: number;
  compressions: number;
  cpu_avg: number | null;
  causers: PulseCauser[];
}

export interface PulseForecast {
  tbw_bytes: number;
  per_day: number;
  days: number;
  lifetime_written: number | null;
  years: number | null;
}

export type PulseRange = "1h" | "24h" | "7d" | "30d" | "90d";

export interface PulseHistory {
  range: PulseRange;
  bucket_secs: number;
  buckets: PulseAgg[];
  total: PulseAgg;
  days: PulseAgg[];
  forecast: PulseForecast | null;
}

export interface PulseConfig {
  enabled: boolean;
  notify: boolean;
  notify_minutes: number;
  /** 0 = automatic (600 TB per TB of capacity). */
  tbw_tb: number;
}

export function pulseLive(): Promise<PulseLive> {
  return invoke("pulse_live");
}

export function pulseHistory(range: PulseRange): Promise<PulseHistory> {
  return invoke("pulse_history", { range });
}

export function getPulseConfig(): Promise<PulseConfig> {
  return invoke("get_pulse_config");
}

export function setPulseConfig(config: PulseConfig): Promise<PulseConfig> {
  return invoke("set_pulse_config", { config });
}

/** Working folder + selection of the front Finder/Explorer window — the
 *  folder touch/echo/mkdir/terminal/daisy act on (footer chip). */
export interface FinderContext {
  dir: string;
  selected: string[];
  selected_count: number;
  from_selection: boolean;
}

export function finderContext(): Promise<FinderContext> {
  return invoke("finder_context");
}

// ── Spotify (macOS) — local play history + control ──────────────────────
// Backend: core/rust-lib/src/spotify/. Reference: docs/spotify.md.

export type SpotifyControl = "play" | "pause" | "toggle" | "next" | "previous" | "volume" | "seek";
export type SpotifyPlayerState = "playing" | "paused" | "stopped" | "not_running";
export type SpotifyPermission = "granted" | "denied" | "undetermined" | "unknown";

export interface SpotifyNowTrack {
  uri: string;
  name: string;
  artist: string;
  album: string;
  duration_ms: number | null;
  artwork_url: string | null;
}

/** Mirrors `spotify::macos::Now`. */
export interface SpotifyNow {
  installed: boolean;
  running: boolean;
  permission: SpotifyPermission;
  state: SpotifyPlayerState;
  track: SpotifyNowTrack | null;
  position_ms: number | null;
  volume: number | null;
  at_ms: number;
  source: "applescript" | "recorder";
  played_ms: number | null;
  history_enabled: boolean;
  artwork_enabled: boolean;
  error: string | null;
}

/** Mirrors `spotify::store::PlayRow`. */
export interface SpotifyPlayRow {
  id: number;
  started_at: number;
  ended_at: number;
  track_uri: string;
  track: string;
  artist: string;
  album: string;
  duration_ms: number | null;
  played_ms: number;
  status: "listened" | "partial" | "skipped" | "playing" | "paused";
  artwork_url: string | null;
  open: boolean;
}

export interface SpotifyHistoryQuery {
  text?: string | null;
  artist?: string | null;
  since_ms?: number | null;
  until_ms?: number | null;
  limit?: number | null;
  offset?: number | null;
}

export interface SpotifyHistoryPage {
  rows: SpotifyPlayRow[];
  total: number;
  played_ms: number;
}

export interface SpotifyConfig {
  history: boolean;
  artwork: boolean;
}

export const SPOTIFY_NOT_INSTALLED = "spotify.not_installed";
export const SPOTIFY_NOT_RUNNING = "spotify.not_running";
export const SPOTIFY_DENIED = "spotify.automation_denied";

/** `ask` = user-initiated: the macOS Automation prompt may appear. */
export function spotifyNow(ask: boolean): Promise<SpotifyNow> {
  return invoke("spotify_now", { ask });
}

export function spotifyControl(action: SpotifyControl, value?: number): Promise<void> {
  return invoke("spotify_control", { action, value: value ?? null });
}

export function spotifyHistory(query: SpotifyHistoryQuery): Promise<SpotifyHistoryPage> {
  return invoke("spotify_history", { query });
}

/** Writes to ~/Downloads (never overwrites), reveals it, returns the path. */
export function spotifyHistoryExport(format: "json" | "csv" | "md", query: SpotifyHistoryQuery): Promise<string> {
  return invoke("spotify_history_export", { format, query });
}

export interface SpotifyArtistCount {
  artist: string;
  plays: number;
}

/** Most played artists (Tab completion of `spotify history artist`). */
export function spotifyTopArtists(limit: number): Promise<SpotifyArtistCount[]> {
  return invoke("spotify_top_artists", { limit });
}

export function spotifyHistoryClear(): Promise<number> {
  return invoke("spotify_history_clear");
}

export function getSpotifyConfig(): Promise<SpotifyConfig> {
  return invoke("get_spotify_config");
}

export function setSpotifyConfig(config: SpotifyConfig): Promise<void> {
  return invoke("set_spotify_config", { config });
}

export function spotifyOpenAutomationSettings(): Promise<void> {
  return invoke("spotify_open_automation_settings");
}

// ── GitHub analytics (v0.209.0) ───────────────────────────────────────────
// Backend: core/rust-lib/src/github/. Reference: docs/github.md. No token
// ever crosses this boundary.

export type GithubSortKey = "stars" | "forks" | "updated" | "name" | "growth7d" | "growth30d";
export type GithubTokenSource = "oauth" | "pat" | "gh";
export type GithubPoint = [number, number];

export interface GithubRateLimit {
  limit: number;
  remaining: number;
  reset_at_ms: number;
}

export type GithubDeviceView =
  | { state: "idle" }
  | { state: "waiting"; user_code: string; verification_uri: string; expires_at_ms: number }
  | { state: "failed"; message: string };

export interface GithubConfig {
  auto_refresh: boolean;
  interval_h: number;
  private_repos: boolean;
}

export interface GithubStatus {
  connected: boolean;
  source: GithubTokenSource | null;
  client_id_configured: boolean;
  pat_stored: boolean;
  gh_available: boolean;
  user_id: number | null;
  login: string | null;
  name: string | null;
  avatar_url: string | null;
  html_url: string | null;
  last_ok_ms: number | null;
  last_checked_ms: number | null;
  last_error: string | null;
  rate: GithubRateLimit | null;
  scopes: string | null;
  next_refresh_ms: number | null;
  rate_limited_until: number | null;
  refreshing: boolean;
  device: GithubDeviceView;
  config: GithubConfig;
}

export interface GithubRepo {
  id: number;
  name: string;
  full_name: string;
  private: boolean;
  archived: boolean;
  fork: boolean;
  language: string | null;
  html_url: string;
  description: string | null;
  license: string | null;
  stars: number;
  forks: number;
  watchers: number | null;
  open_issues: number;
  updated_at_ms: number | null;
  pushed_at_ms: number | null;
  created_at_ms: number | null;
  size_kb: number | null;
  topics: string[];
  homepage: string | null;
  default_branch: string | null;
}

export interface GithubRepoRow extends GithubRepo {
  growth_7d: number | null;
  growth_30d: number | null;
}

export interface GithubDeltas {
  d24h: number | null;
  d7d: number | null;
  d30d: number | null;
  d90d: number | null;
  d1y: number | null;
}

export interface GithubKpi {
  key: "followers" | "stars" | "repos" | "forks";
  value: number;
  deltas: GithubDeltas;
}

export interface GithubProfile {
  login: string;
  name: string | null;
  avatar_url: string | null;
  html_url: string | null;
  created_at_ms: number | null;
  bio: string | null;
  company: string | null;
  location: string | null;
  blog: string | null;
  hireable: boolean | null;
  public_gists: number;
  public_repos: number;
  private_repos: number;
  followers: number;
  following: number;
}

/** A month (UTC start, ms) and what it gained; null = before the history. */
export type GithubMonthGain = [number, number | null];

export interface GithubBackfillStatus {
  done: number;
  total: number;
  truncated: number;
  stars_complete: boolean;
}

export interface GithubDashboard {
  user_id: number;
  profile: GithubProfile | null;
  kpis: GithubKpi[];
  followers: GithubPoint[];
  stars: GithubPoint[];
  forks: GithubPoint[];
  repos: GithubPoint[];
  rows: GithubRepoRow[];
  growth: { id: number; name: string; points: GithubPoint[] }[];
  history_since_ms: number | null;
  reconstructed_from_ms: number | null;
  snapshot_count: number;
  private_count: number;
  star_gains: GithubMonthGain[];
  backfill: GithubBackfillStatus;
}

export interface GithubSynced {
  synced_ms: number;
  synced_value: number;
  count: number;
  truncated: boolean;
}

export interface GithubRepoDetail {
  repo: GithubRepo;
  stars: GithubPoint[];
  forks: GithubPoint[];
  watchers: GithubPoint[];
  open_issues: GithubPoint[];
  star_deltas: GithubDeltas;
  fork_deltas: GithubDeltas;
  first_seen_ms: number | null;
  stars_synced: GithubSynced | null;
  forks_synced: GithubSynced | null;
  star_gains: GithubMonthGain[];
}

export interface GithubTraffic {
  count: number;
  uniques: number;
  days: GithubPoint[];
}

export interface GithubRepoExtras {
  commits: GithubPoint[] | null;
  commits_pending: boolean;
  releases: { count: number; latest_tag: string | null; latest_ms: number | null; downloads: number; dates: number[] } | null;
  languages: [string, number][] | null;
  views: GithubTraffic | null;
  clones: GithubTraffic | null;
  fetched_ms: number | null;
}

export interface GithubRefreshResult {
  gate: { kind: "go" } | { kind: "too_soon"; next_at_ms: number } | { kind: "rate_limited"; reset_at_ms: number };
  fetched: boolean;
  account_snapshot: boolean;
  repo_snapshots: number;
  watchers_checked?: number;
  backfill?: { lists: number; pages: number; stopped_by_rate: boolean };
}

export function githubStatus(): Promise<GithubStatus> {
  return invoke("github_status");
}
export function githubDeviceStart(): Promise<GithubDeviceView> {
  return invoke("github_device_start");
}
export function githubDeviceCancel(): Promise<void> {
  return invoke("github_device_cancel");
}
export function githubDisconnect(): Promise<void> {
  return invoke("github_disconnect");
}
export function githubRefresh(force: boolean): Promise<GithubRefreshResult> {
  return invoke("github_refresh", { force });
}
export function githubDashboard(range: string, sort: GithubSortKey): Promise<GithubDashboard | null> {
  return invoke("github_dashboard", { range, sort });
}
export function githubRepo(query: string, range: string): Promise<GithubRepoDetail> {
  return invoke("github_repo", { query, range });
}
export function githubRepoExtras(query: string): Promise<GithubRepoExtras> {
  return invoke("github_repo_extras", { query });
}
export function githubExport(format: "json" | "csv", includePrivate: boolean): Promise<string> {
  return invoke("github_export", { format, includePrivate });
}
export function getGithubConfig(): Promise<GithubConfig> {
  return invoke("get_github_config");
}
export function setGithubConfig(config: GithubConfig): Promise<GithubConfig> {
  return invoke("set_github_config", { config });
}

// ── record (stage 1) ────────────────────────────────────────────────────────
export type RecordPhaseName = "idle" | "picking" | "countdown" | "recording" | "paused" | "finishing";
export type RecordCursorMode = "editable-overlay" | "system";
export interface RecordStatus {
  supported: boolean;
  reason: string | null;
  phase: RecordPhaseName;
  elapsedMs: number;
  projectDir: string | null;
  source: string | null;
  lowDiskMinutes: number | null;
  /** The take runs without (or lost) its camera: why. */
  cameraWarning?: string | null;
  /** The chosen microphone is missing and the default input is recorded instead. */
  micWarning?: string | null;
}
/** A microphone; `id` is what the `micDevice` setting stores. */
export interface MicDevice { id: string; name: string; isDefault: boolean }
/** The HUD's microphone meter. `level` is 0..1. */
export interface MicLevel { level: number; dbfs: number; fellBack: boolean; live: boolean }
/** Webcam quality the device is asked for ("ideal", never forced). */
export type CameraQuality = "1080p" | "1440p" | "2160p";
export interface CameraDevice {
  /** `AVCaptureDevice.uniqueID`. */
  id: string;
  name: string;
  builtin: boolean;
}
export type CameraAuth = "authorized" | "denied" | "restricted" | "not-determined";
export interface RecordStartOptions {
  systemAudio: boolean;
  mic: boolean;
  cursorMode: RecordCursorMode;
  countdown: boolean;
  title: string;
  camera: boolean;
  /** Empty = the default device. */
  cameraDevice: string;
  cameraQuality: CameraQuality;
  /** Empty = the system default input. */
  micDevice?: string;
  /** Record the camera alone (no screen source needed). */
  cameraOnly?: boolean;
}
export interface RecordConfig {
  /** Empty = the system default input. */
  micDevice?: string;
  projectDir: string;
  countdown: boolean;
  cursorMode: RecordCursorMode;
  systemAudio: boolean;
  mic: boolean;  /** After a successful take, open the editor instead of the Finder (default on). */
  openEditor: boolean;
  /** The first time a take opens in the editor, plan zooms at its clicks once (default on). */
  autoZoom: boolean;
  /** Record the webcam as its own file (default off). */
  camera: boolean;
  /** Empty = the default device. */
  cameraDevice: string;
  cameraQuality: CameraQuality;
}
export interface RecordNotes {
  text: string;
  font: number;
  speed: number;
}
export interface RecordFinished {
  dir: string;
  status: "ready" | "failed" | "cancelled";
  failure: string | null;
}
export function recordStatus(): Promise<RecordStatus> {
  return invoke("record_status");
}
export function recordOpenHud(): Promise<void> {
  return invoke("record_open_hud");
}
export function recordPickSource(kind: "display" | "window"): Promise<void> {
  return invoke("record_pick_source", { kind });
}
/** Free-area source: the drag overlay on the display under the cursor (window `record-region`). */
export function recordPickRegion(): Promise<void> {
  return invoke("record_pick_region");
}
/** The overlay confirmed an area (window-local points). */
export function recordRegionChosen(r: { x: number; y: number; w: number; h: number }): Promise<void> {
  return invoke("record_region_chosen", { x: r.x, y: r.y, w: r.w, h: r.h });
}
export function recordRegionCancel(): Promise<void> {
  return invoke("record_region_cancel");
}
export function recordStart(opts: RecordStartOptions): Promise<RecordStatus> {
  return invoke("record_start", { opts });
}
export function recordPause(): Promise<RecordStatus> {
  return invoke("record_pause");
}
export function recordResume(): Promise<RecordStatus> {
  return invoke("record_resume");
}
export function recordStop(): Promise<string> {
  return invoke("record_stop");
}
export function recordCancel(): Promise<void> {
  return invoke("record_cancel");
}
export type RecordProjectStatus = "recording" | "ready" | "incomplete" | "failed";
export interface RecordProjectItem {
  dir: string;
  title: string;
  createdAt: number;
  /** Last edit (editor save / end of take); 0 when unknown — the list then uses `createdAt`. */
  updatedAt?: number;
  durationMs: number;
  status: RecordProjectStatus;
  failure: string | null;
  /** The take running right now (its files are not final yet). */
  active: boolean;
  /** The project open in the editor (Rust compares canonical paths). */
  openInEditor?: boolean;
  /** `data:image/jpeg;base64,…` from the editor's filmstrip; null → placeholder. */
  thumb?: string | null;
}
/** Path of `ir-record` in the installed bundle; null in a dev build. */
export function recordCliPath(): Promise<string | null> {
  return invoke("record_cli_path");
}
/** All projects, most recently edited first (no row cap). */
export function recordListProjects(): Promise<RecordProjectItem[]> {
  return invoke("record_list_projects");
}
/** Renames a project (its title only); resolves with the stored title. */
export function recordRenameProject(dir: string, title: string): Promise<string> {
  return invoke("record_rename_project", { dir, title });
}
/** "Open project…": native folder picker; the validated folder, or null when cancelled. */
export function recordOpenDialog(): Promise<string | null> {
  return invoke("record_open_dialog");
}
export function recordRevealProject(dir: string): Promise<void> {
  return invoke("record_reveal_project", { dir });
}
export function recordDeleteProject(dir: string): Promise<void> {
  return invoke("record_delete_project", { dir });
}
/** Video capture devices (built-in and external). */
export function recordCameraDevices(): Promise<CameraDevice[]> {
  return invoke("record_camera_devices");
}
export function recordMicDevices(): Promise<MicDevice[]> {
  return invoke("record_mic_devices");
}
/** Starts (or keeps) the HUD's level meter on `device` (empty = the default input). */
export function recordMicMeterStart(device: string): Promise<void> {
  return invoke("record_mic_meter_start", { device });
}
export function recordMicMeterStop(): Promise<void> {
  return invoke("record_mic_meter_stop");
}
/** The meter's newest level; `null` when no meter runs. Polling keeps it alive. */
export function recordMicLevel(): Promise<MicLevel | null> {
  return invoke("record_mic_level");
}
/** Starts (or keeps) the HUD's live camera picture (empty = the default camera). */
export function recordCameraPreviewStart(device: string): Promise<void> {
  return invoke("record_camera_preview_start", { device });
}
export function recordCameraPreviewStop(): Promise<void> {
  return invoke("record_camera_preview_stop");
}
/** 8 bytes generation (LE) + JPEG, empty when nothing newer than `since`. */
export function recordCameraPreviewFrame(since: number): Promise<ArrayBuffer> {
  return invoke("record_camera_preview_frame", { since });
}
/** The camera permission as it stands (never asks). */
export function recordCameraAuth(): Promise<CameraAuth> {
  return invoke("record_camera_auth");
}
/** Shows the system camera dialog when undecided; resolves with the answer. */
export function recordCameraRequest(): Promise<CameraAuth> {
  return invoke("record_camera_request");
}
/** System Settings → Privacy & Security → Camera. */
export function recordOpenCameraSettings(): Promise<void> {
  return invoke("record_open_camera_settings");
}
export function getRecordConfig(): Promise<RecordConfig> {
  return invoke("get_record_config");
}
export function setRecordConfig(config: RecordConfig): Promise<RecordConfig> {
  return invoke("set_record_config", { config });
}
/** Emitted with the stored map whenever a window saves the editor shortcuts. */
export const EV_RECORD_SHORTCUTS = "record-shortcuts-changed";
/** The editor key map's stored deviations (`{}` = all defaults; see lib/editor-shortcuts.ts). */
export function getRecordShortcuts(): Promise<unknown> {
  return invoke("get_record_shortcuts");
}
export function setRecordShortcuts(shortcuts: object): Promise<unknown> {
  return invoke("set_record_shortcuts", { shortcuts });
}
export function recordOpenNotes(): Promise<void> {
  return invoke("record_open_notes");
}
export function recordCloseNotes(): Promise<void> {
  return invoke("record_close_notes");
}
export function getRecordNotes(): Promise<RecordNotes> {
  return invoke("get_record_notes");
}
export function setRecordNotes(notes: RecordNotes): Promise<void> {
  return invoke("set_record_notes", { notes });
}

// ── record (stage 2): editor ────────────────────────────────────────────────
export type RecordAspect = "source" | "auto" | "16:9" | "9:16" | "1:1" | "4:3" | "3:4" | "21:9";
export type RecordOutputTarget = "p720" | "p1080" | "p1440" | "p2160" | "source";
export interface RecordEditClip {
  startMs: number;
  endMs: number;
  /** `null`/absent = the project's own take; an id = `<project>/takes/<id>/`. */
  source?: string | null;
}
export interface RecordSpeedRegion { clip: number; startMs: number; endMs: number; speed: number }
export interface RecordCropRect { x: number; y: number; w: number; h: number }
export type RecordBackground =
  | { kind: "wallpaper"; id: string }
  | { kind: "gradient"; angleDeg: number; stops: string[] }
  | { kind: "color"; color: string }
  | { kind: "image"; file: string };
export type RecordWallpaperMotion = "none" | "drift" | "aurora" | "waves";
export type RecordFrame = "none" | "window" | "laptop" | "phone" | "monitor";
export type RecordFrameTheme = "light" | "dark";
export interface RecordAppearance {
  background: RecordBackground;
  backgroundMotion: RecordWallpaperMotion;
  /** Percent, 0…100. */
  padding: number;
  /** px, 0…64. */
  radiusPx: number;
  shadow: number;
  backgroundBlur: number;
  motionBlur: number;
  frame: RecordFrame;
  frameTheme: RecordFrameTheme;
  /** Blurs the far side of a tilted zoom; only has an effect with a rotated zoom. */
  depthOfField: boolean;
}
export interface RecordCustomCursor { file: string; hotspotX: number; hotspotY: number }
export interface RecordCursorStyle {
  show: boolean;
  autoHide: boolean;
  theme: string;
  custom: RecordCustomCursor | null;
  size: number;
  smoothing: number;
  motionBlur: number;
  clickBounce: number;
  clickImpact: boolean;
  clickSound: boolean;
  clickSoundGainDb: number;
  /** Draws the pointer as a 3D object. */
  model3d: boolean;
}
export type RecordFocusMode = "manual" | "auto";
export type RecordZoomOrigin = "manual" | "auto";
/** The compositor's 3D camera presets for a zoom; absent/null = flat. */
export type RecordZoomRotation = "left" | "right" | "orbit";
export interface RecordZoomRegion {
  id: string;
  clip: number;
  /** SOURCE ms of the clip, like speed regions. */
  startMs: number;
  endMs: number;
  /** 1…6, see `ZOOM_DEPTHS` in lib/editor. */
  depth: number;
  customScale: number | null;
  focusX: number;
  focusY: number;
  focusMode: RecordFocusMode;
  origin: RecordZoomOrigin;
  hideCursor: boolean;
  rotation?: RecordZoomRotation | null;
}
export type RecordTextAlign = "left" | "center" | "right";
export type RecordTextAnimation = "none" | "fade" | "rise" | "pop" | "slide-left" | "typewriter" | "pulse";
export type RecordArrowDirection =
  | "up" | "down" | "left" | "right" | "up-right" | "up-left" | "down-right" | "down-left";
export type RecordBlurStyle = "blur" | "mosaic";
export type RecordBlurShape = "rectangle" | "oval" | "freehand";
export type RecordBlurTint = "white" | "black";
export interface RecordTextBody {
  content: string;
  color: string;
  background: string;
  fontSize: number;
  fontFamily: string;
  bold: boolean;
  italic: boolean;
  underline: boolean;
  align: RecordTextAlign;
  animation: RecordTextAnimation;
}
export interface RecordBlurBody {
  style: RecordBlurStyle;
  shape: RecordBlurShape;
  color: RecordBlurTint;
  intensity: number;
  blockSize: number;
  /** Free-form outline, percent (0…100) of the annotation box. */
  points: [number, number][];
}
export type RecordAnnotationBody =
  | ({ kind: "text" } & RecordTextBody)
  | { kind: "image"; file: string }
  | { kind: "arrow"; direction: RecordArrowDirection; color: string; strokeWidth: number }
  | ({ kind: "blur" } & RecordBlurBody);
export type RecordAnnotationKind = RecordAnnotationBody["kind"];
export interface RecordAnnotation {
  id: string;
  clip: number;
  /** SOURCE ms of the clip, like zooms. */
  startMs: number;
  endMs: number;
  /** Box in percent (0…100) of the frame (blur: of the screen). */
  x: number;
  y: number;
  w: number;
  h: number;
  zIndex: number;
  body: RecordAnnotationBody;
}
export type RecordTrackKind = "music" | "voiceover";
export interface RecordAudioTrack {
  id: string;
  kind: RecordTrackKind;
  /** File name under `<project>/assets/`. */
  file: string;
  clip: number;
  /** SOURCE ms in the anchor clip. */
  startMs: number;
  /** Length of the file. */
  durationMs: number;
  offsetMs: number;
  /** Voiceover: the recorded length. */
  spanMs: number | null;
  gainDb: number;
  looped: boolean;
  fadeInMs: number;
  fadeOutMs: number;
  muted: boolean;
  label: string;
}
/** Camera layout presets (upstream names, `layout::LayoutPreset`). */
export type RecordLayoutPreset = "picture-in-picture" | "dual-frame" | "vertical-stack" | "camera-only" | "no-webcam";
export type RecordCameraAnchor =
  | "top-left" | "top" | "top-right" | "left" | "right" | "bottom-left" | "bottom" | "bottom-right";
export type RecordCameraMask = "square" | "rectangle";
export type RecordCameraBgMode = "none" | "transparent" | "blur" | "custom";
export interface RecordCameraBackground {
  mode: RecordCameraBgMode;
  /** 0…1, used by `blur`. */
  blur: number;
  /** Used by `custom`. */
  custom: RecordBackground;
}
/** The camera's look for the whole video (`editor::CameraStyle`). */
export interface RecordCameraStyle {
  preset: RecordLayoutPreset;
  /** Percent of the frame's short side, 15…60. */
  sizePct: number;
  mask: RecordCameraMask;
  /** 0…1; `null` = the mask's standard (square 0.7, rectangle 0.4). */
  roundness: number | null;
  mirror: boolean;
  /** Shrink during a zoom (picture-in-picture only). */
  reactiveZoom: boolean;
  anchor: RecordCameraAnchor;
  /** Placed freely in the preview: the box's centre in fractions (0…1) of the output; absent /
   *  `null` = placed by `anchor` (choosing an anchor clears it). Picture-in-picture only. */
  position?: { x: number; y: number } | null;
  /** Framing in fractions of the camera frame; `null` = the whole frame. */
  crop: RecordCropRect | null;
  background: RecordCameraBackground;
}
/** From `startMs` (SOURCE ms of `clip`) until the clip's next region, the camera uses `preset`. */
export interface RecordLayoutRegion {
  id: string;
  clip: number;
  startMs: number;
  preset: RecordLayoutPreset;
}
/** One word of a transcript, times in SOURCE ms of its recording. */
export interface RecordTranscriptWord {
  id: string;
  startMs: number;
  endMs: number;
  /** What is shown; empty hides the word from the captions. */
  text: string;
  /** What the recognizer heard, set once the word was corrected (absent otherwise). */
  originalText?: string | null;
}
/** The words of one recording (`source` null = the project's own take, else a take id). */
export interface RecordTranscript {
  source: string | null;
  lang: string;
  words: RecordTranscriptWord[];
}
export type RecordCaptionAnchorV = "top" | "bottom";
export type RecordCaptionAnchorH = "left" | "center" | "right";
/** The captions' look and place (`record/captions.rs`). `insetY`/`insetX` null = the output
 *  aspect's standard, resolved at every scene build (never frozen). */
export interface RecordCaptionSettings {
  enabled: boolean;
  fontSize: number;
  fontFamily: string;
  bold: boolean;
  color: string;
  plate: boolean;
  plateColor: string;
  plateOpacity: number;
  anchorV: RecordCaptionAnchorV;
  anchorH: RecordCaptionAnchorH;
  insetY: number | null;
  insetX: number | null;
  minWords: number;
  maxWords: number;
  lang: "auto" | "de" | "en";
}
export type RecordEffectValue = number | boolean | string;
/** A shader effect over a stretch of one clip (SOURCE ms); `values` holds only the user's overrides. */
export interface RecordEffectRegion {
  id: string;
  clip: number;
  startMs: number;
  endMs: number;
  effect: string;
  values: Record<string, RecordEffectValue>;
}
export interface RecordEffectSpan {
  /** Index into `doc.effects` (Rust's mapping). */
  index: number;
  id: string;
  effect: string;
  programmeStartMs: number;
  programmeEndMs: number;
  row: number;
}
export interface RecordEditDoc {
  version: number;
  clips: RecordEditClip[];
  speed: RecordSpeedRegion[];
  crop: (RecordCropRect | null)[];
  output: { aspect: RecordAspect };
  micGainDb: number;
  appearance: RecordAppearance;
  cursor: RecordCursorStyle;
  zooms: RecordZoomRegion[];
  autoZoomDone: boolean;
  annotations: RecordAnnotation[];
  audioTracks: RecordAudioTrack[];
  /** Level of the recorded system sound, dB. */
  systemGainDb: number;
  camera: RecordCameraStyle;
  layoutRegions: RecordLayoutRegion[];
  /** Shader effect regions (v6); at most one effect at a time on the programme. */
  effects?: RecordEffectRegion[];
  /** One transcript per recording (v5); captions are derived from it, never stored. */
  transcripts: RecordTranscript[];
  captions: RecordCaptionSettings;
  /** The project's other formats (v8); the root holds the active one. Opaque to the UI — Rust
   *  switches (`editorVariant`). */
  variants?: { aspect: RecordAspect }[];
  /** Noise suppression on the recorded microphone (v7): 0/absent = off, else 50, 75 or 100. */
  micDenoise?: number;
}
export interface RecordEditorView {
  doc: RecordEditDoc;
  programmeMs: number;
  clips: { progStartMs: number; progEndMs: number }[];
  speed: { index: number; progStartMs: number; progEndMs: number }[];
  /** Zoom regions in programme ms (`index` into `doc.zooms`; Rust's mapping). */
  zooms: { index: number; progStartMs: number; progEndMs: number }[];
  /** Annotations in programme ms (`index` into `doc.annotations`; Rust's mapping). */
  annotationSpans?: { index: number; progStartMs: number; progEndMs: number }[];
  /** Layout regions in programme ms (`index` into `doc.layoutRegions`; Rust's mapping): from the
   *  region's start until the clip's next region or the clip's end. */
  layoutSpans?: { index: number; progStartMs: number; progEndMs: number }[];
  /** Effect regions in programme ms (Rust's mapping); the effects lane draws these. */
  effects?: RecordEffectSpan[];
  /** Per clip: whether it has a camera (Rust's `clip_camera`; empty outside an editor session). */
  clipCameras?: boolean[];
  /** Recorded clicks on the programme clock (the preview's click sound). */
  clickHits: RecordClickHit[];
  /** Per clip: the screen's box in the output `[x, y, w, h]` (fractions). */
  screenRects: [number, number, number, number][];
  /** Per clip: the picture-in-picture camera box `[x, y, w, h]` (fractions of the output; Rust's
   *  layout), `null` for a clip without a camera. Empty outside an editor session. */
  cameraRects?: ([number, number, number, number] | null)[];
  /** Rust's 1080p output size `[w, h]` — the preview's shape (never re-derived in TS). */
  outputSize: [number, number];
  /** Inserted takes by id (what a clip's `source` names), for the audio preview. */
  takes?: Record<string, RecordTakeMeta>;
  /** Every music/voiceover entry on the programme clock (Rust's projection, muted included). */
  tracks?: RecordTrackSpan[];
  /** Waveforms on the programme clock, filled as peaks arrive (`record-editor-waveforms`). */
  waveforms?: RecordWaveSpan[];
  /** Every format of the project in list order; the active one is `doc.output.aspect`. */
  formats?: RecordAspect[];
  /** Playing recordings with a microphone file, as folders relative to the project (`""` = own take). */
  micSources?: string[];
  /** Those of `micSources` whose noise-suppressed file for `doc.micDenoise` exists. */
  denoised?: string[];
}
/** One entry of a music/voiceover track on the programme clock (`index` into `doc.audioTracks`). */
export interface RecordTrackSpan {
  index: number;
  /** Which repeat of a looping track. */
  repeat: number;
  progStartMs: number;
  progEndMs: number;
  /** The window of the file this entry plays (file ms). */
  fileStartMs: number;
  fileEndMs: number;
  fadeInMs: number;
  fadeOutMs: number;
  gainDb: number;
  kind: "music" | "voiceover";
  muted: boolean;
}
/** A waveform on the programme clock: `[min, max]` pairs spread over `progStartMs..progEndMs`. */
export interface RecordWaveSpan {
  kind: "mic" | "system" | "track";
  clip: number | null;
  track: number | null;
  repeat: number;
  progStartMs: number;
  progEndMs: number;
  peaks: number[];
}
/** Payload of `record-editor-waveforms`: the session's waveforms once peaks have arrived. */
export interface RecordWaveformsEvent {
  sessionId: number;
  waveforms: RecordWaveSpan[];
}
/** An inserted take (`<project>/takes/<id>/`). */
export interface RecordTakeMeta {
  durationMs: number;
  width: number;
  height: number;
  systemAudio: boolean;
  hasMic: boolean;
  micOffsetMs: number;
  hasCursor: boolean;
  /** Camera file size `[w, h]` (`camera.mp4`), null without a camera. */
  camera?: [number, number] | null;
  cameraOffsetMs?: number;
}
export interface RecordClickHit {
  progMs: number;
  /** The cue's own level; the user's click volume (dB) is applied on top. */
  gain: number;
  release: boolean;
}
export interface RecordingMeta {
  source: "display" | "window" | "region" | "camera";
  sourceLabel: string;
  width: number;
  height: number;
  fps: number;
  durationMs: number;
  systemAudio: boolean;
  mic: { offsetMs: number; sampleRate: number } | null;
  cursorMode: RecordCursorMode;
  pauses: [number, number][];
  /** The webcam file (`camera.mp4`), when one was recorded. */
  camera?: RecordCameraMeta | null;
  /** Only for `source: "region"`: the recorded rectangle (display-local points). */
  region?: { x: number; y: number; w: number; h: number };
}
export interface RecordCameraMeta {
  width: number;
  height: number;
  fps: number;
  offsetMs: number;
  deviceName: string;
  /** Programme time (ms) the camera dropped out at. */
  endedEarlyMs?: number;
}
export interface EditorInit {
  /** The session this view belongs to; `editorUpdate` names it (a foreign one is refused). */
  sessionId: number;
  project: { dir: string; title: string; createdAt: number; durationMs: number; status: RecordProjectStatus; failure: string | null };
  meta: RecordingMeta;
  view: RecordEditorView;
  /** The preview could not start (helper error); the editor offers a restart. */
  helperError: string | null;
}
export interface EditorSourcePos { clip: number; sourceMs: number }
export interface EditorPlayback {
  playing: boolean;
  positionMs: number;
  programmeMs: number;
  exporting: boolean;
  helperError: string | null;
  /** Where the playhead is in the recording (Rust's mapping) and the speed there. */
  source: EditorSourcePos | null;
  speed: number;
}
export interface EditorExportOptions {
  kind: "mp4" | "gif";
  target: RecordOutputTarget;
  fps: number;
  codec: "h264" | "hevc";
  gifWidth: number;
  loopForever: boolean;
  /** The platform the export is for (names the file). */
  preset?: RecordPlatform | null;
  quality?: RecordQuality;
  /** Mbit/s when `quality` is `custom`. */
  bitrateMbps?: number | null;
  loudness?: RecordLoudness;
  captionsSidecar?: "srt" | "vtt" | null;
}
export type RecordPlatform = "youtube" | "shorts" | "reels" | "tiktok";
export type RecordQuality = "auto" | "small" | "standard" | "high" | "max" | "custom";
export type RecordLoudness = "-16" | "-14";
export interface RecordPlatformSpec {
  id: RecordPlatform;
  aspect: RecordAspect;
  target: RecordOutputTarget;
  fps: number;
  quality: RecordQuality;
  loudness: RecordLoudness;
  maxDurationS: number | null;
  softDurationS: number | null;
  suffix: string;
}
/** What an export with given options will produce (computed in Rust). */
export interface EditorExportInfo {
  width: number;
  height: number;
  codec: "h264" | "hevc";
  bitrateBps: number | null;
  forcedHevc: boolean;
  upscale: number | null;
  programmeMs: number;
  durationWarning: ["toolong" | "long", number] | null;
  estimatedBytes: number | null;
  hasCaptions: boolean;
}
/** A decoded `editor_frame` response; `null` when nothing newer exists. */
export interface EditorFrame { gen: number; width: number; height: number; rgba: Uint8ClampedArray }

/** Layout: gen u64 LE, w u32 LE, h u32 LE, RGBA. An empty buffer means "nothing newer". */
export function decodeEditorFrame(buf: ArrayBuffer): EditorFrame | null {
  if (buf.byteLength < 16) return null;
  const v = new DataView(buf);
  const gen = Number(v.getBigUint64(0, true));
  const width = v.getUint32(8, true);
  const height = v.getUint32(12, true);
  if (width === 0 || height === 0 || buf.byteLength !== 16 + width * height * 4) return null;
  return { gen, width, height, rgba: new Uint8ClampedArray(buf, 16) };
}
/** Opens `dir` in the editor. `fromEditor`: switching inside the editor (⌘O) — no popup to close. */
export function editorOpen(dir: string, opts?: { fromEditor?: boolean }): Promise<EditorInit> {
  return invoke("editor_open", opts?.fromEditor ? { dir, fromEditor: true } : { dir });
}
export function editorCurrent(): Promise<EditorInit | null> {
  return invoke("editor_current");
}
export function editorUpdate(sessionId: number, doc: RecordEditDoc): Promise<RecordEditorView> {
  return invoke("editor_update", { sessionId, doc });
}
/** Millisecond positions cross the IPC as `u64`: a fraction would be rejected by serde. */
const ms = (v: number) => Math.max(0, Math.round(Number.isFinite(v) ? v : 0));
export function editorSeek(programmeMs: number): Promise<EditorSourcePos | null> {
  return invoke("editor_seek", { programmeMs: ms(programmeMs) });
}
/** Programme → source on the open document; does not move the playhead. */
export function editorToSource(programmeMs: number): Promise<EditorSourcePos | null> {
  return invoke("editor_to_source", { programmeMs: ms(programmeMs) });
}
/** Whether the editor's render helper can run the camera background cut-out (model + runtime present). */
export function editorSegmentationAvailable(): Promise<boolean> {
  return invoke("editor_segmentation_available");
}
/** Appends the auto-zoom planner's zooms; the caller records the answer as one undo step. */
export function editorAutoZoom(sessionId: number): Promise<RecordEditorView> {
  return invoke("editor_auto_zoom", { sessionId });
}
/** Makes the noise-suppressed microphone files the open document asks for (seconds per recorded
 *  minute at most); the answer's `micSources`/`denoised` say what is there. */
export function editorDenoise(sessionId: number): Promise<RecordEditorView> {
  return invoke("editor_denoise", { sessionId });
}
/** A pause or a filler word that could be cut: source ms of clip `clip` (Rust's `autocut`). */
export interface RecordCutSuggestion {
  id: string;
  kind: "silence" | "filler";
  clip: number;
  startMs: number;
  endMs: number;
  /** Where it starts in the finished video. */
  programmeMs: number;
  /** The filler word; empty for a pause. */
  text: string;
}
export interface RecordAutocutOpts {
  silences?: boolean;
  fillers?: boolean;
  minGapMs?: number;
  padMs?: number;
}
export interface RecordAutocutResult {
  suggestions: RecordCutSuggestion[];
  hasMic: boolean;
  /** A microphone waveform is still being read: pauses may be missing. */
  micPending: boolean;
  hasTranscript: boolean;
}
/** Pauses and filler words of the open project that could be cut. Changes nothing. */
export function editorAutocutSuggest(sessionId: number, opts: RecordAutocutOpts): Promise<RecordAutocutResult> {
  return invoke("editor_autocut_suggest", { sessionId, opts });
}
/** Progress of `editorTranscribe` (`record-editor-transcribe`): `done` of `total` recordings,
 *  `source` = the one running (`null` = the project's own take), its position in the audio
 *  file, recordings without sound in `skipped`; `finished` (and a stopping `error`) on the last event. */
export interface RecordTranscribeProgress {
  sessionId: number;
  done: number;
  total: number;
  source: string | null;
  fileDoneMs: number;
  fileTotalMs: number;
  skipped: (string | null)[];
  error: string | null;
  finished: boolean;
}
export const EV_RECORD_TRANSCRIBE = "record-editor-transcribe";
/** The finished transcripts (corrections already carried over against the document as it was at
 *  the start), recordings without sound, and the error that stopped the run after at least one
 *  recording had finished. The caller merges `transcripts` into its LATEST document (replacing the
 *  one with the same `source`) and records one undo step via `editorUpdate`. */
export interface RecordTranscribeResult {
  transcripts: RecordTranscript[];
  skipped: (string | null)[];
  error: string | null;
  cancelled: boolean;
}
/** Transcribes every recording the clips play (model from the meeting settings); does not change
 *  the document itself. Errors (nothing finished): `record.editor.transcribe_busy`,
 *  `record.editor.no_audio`, `model.missing`, `transcribe.file_cancelled`, helper sentinels. */
export function editorTranscribe(sessionId: number, lang: "auto" | "de" | "en"): Promise<RecordTranscribeResult> {
  return invoke("editor_transcribe", { sessionId, lang });
}
/** Stops the editor's transcription; recordings already done are kept. */
export function editorTranscribeCancel(): Promise<boolean> {
  return invoke("editor_transcribe_cancel");
}
/** Clip `from` to position `to` (with everything on it); Rust answers with the new view. */
export function editorMoveClip(sessionId: number, from: number, to: number): Promise<RecordEditorView> {
  return invoke("editor_move_clip", { sessionId, from, to });
}
/** A copy of clip `index` right behind it. */
export function editorDuplicateClip(sessionId: number, index: number): Promise<RecordEditorView> {
  return invoke("editor_duplicate_clip", { sessionId, index });
}
/** One file of the presets folder; a broken one (`ok: false`) can only be deleted or shown. */
export interface RecordPresetEntry {
  name: string;
  /** File name inside the presets folder: the handle the preset commands take. */
  file: string;
  ok: boolean;
  /** Reason key (`record.editor.preset_*`) when `ok` is false. */
  error: string | null;
}
export interface RecordPresetsList {
  presets: RecordPresetEntry[];
  /** The preset new projects start with (null: the standard look). */
  defaultFile: string | null;
}
export function recordPresetsList(): Promise<RecordPresetsList> {
  return invoke("record_presets_list");
}
/** Saves the open document's look (background, frame, pointer, camera look, aspect) as a preset. */
export function recordPresetSave(sessionId: number, name: string): Promise<RecordPresetEntry> {
  return invoke("record_preset_save", { sessionId, name });
}
/** Applies a preset to the open document; the caller records the answer as one undo step. */
export function recordPresetApply(sessionId: number, file: string): Promise<RecordEditorView> {
  return invoke("record_preset_apply", { sessionId, file });
}
export function recordPresetRename(file: string, name: string): Promise<RecordPresetEntry> {
  return invoke("record_preset_rename", { file, name });
}
export function recordPresetDelete(file: string): Promise<void> {
  return invoke("record_preset_delete", { file });
}
/** The preset new projects start with; null clears it. */
export function recordPresetSetDefault(file: string | null): Promise<void> {
  return invoke("record_preset_set_default", { file });
}
export function recordPresetsReveal(): Promise<void> {
  return invoke("record_presets_reveal");
}
/** Copies another finished project into the open one and appends it as a clip. */
export function editorImportTake(sessionId: number, projectDir: string): Promise<RecordEditorView> {
  return invoke("editor_import_take", { sessionId, projectDir });
}
/** A running voiceover take (see `editorVoiceoverStart`). */
export interface EditorVoiceoverState {
  sessionId: number;
  /** File name under `<project>/assets/`. */
  file: string;
  programmeMs: number;
  /** The take ends by itself after this long (the programme's end). */
  maxMs: number;
  clip: number;
  sourceMs: number;
}
/** `record-voiceover-level`, about 10× a second while a take runs; `ended` once at the programme's end. */
export interface EditorVoiceoverLevel { rms: number; elapsedMs: number; ended: boolean }
export const EV_VOICEOVER_LEVEL = "record-voiceover-level";
/** `{ sessionId }`: the take ended by itself (pause, seek, stall, programme end) and was laid
 * under the programme; `editorVoiceoverStop` hands out the resulting view once. */
export const EV_VOICEOVER_FINISHED = "record-voiceover-finished";
/** Records a voiceover from `programmeMs` (native microphone); Rust also starts the preview there.
 * The take follows that one run of the preview: pausing, seeking or reaching the end ends it. */
export function editorVoiceoverStart(sessionId: number, programmeMs: number): Promise<EditorVoiceoverState> {
  return invoke("editor_voiceover_start", { sessionId, programmeMs: ms(programmeMs) });
}
/** Ends the take (or collects one that ended by itself) and adds it as a voiceover track;
 * record the answer as one undo step. */
export function editorVoiceoverStop(sessionId: number): Promise<RecordEditorView> {
  return invoke("editor_voiceover_stop", { sessionId });
}
/** Ends the take without a track (its file is removed). */
export function editorVoiceoverCancel(sessionId: number): Promise<void> {
  return invoke("editor_voiceover_cancel", { sessionId });
}
/** Where a track edge drag puts the track (`null`: Rust's document no longer has it there). */
export interface EditorTrackEdge {
  clip: number;
  startMs: number;
  offsetMs: number;
  spanMs: number | null;
}
/** Resolves an edge drag of track `id` (at `index`) to programme `programmeMs` in Rust: the
 * file window as the mix plays it (a voiceover skips what a cut removed). No side effects. */
export function editorTrackEdge(
  sessionId: number,
  index: number,
  id: string,
  edge: "start" | "end",
  programmeMs: number,
): Promise<EditorTrackEdge | null> {
  return invoke("editor_track_edge", { sessionId, index, id, edge, programmeMs });
}
/** Source → programme on the open document; does not move the playhead. */
export function editorToProgramme(clip: number, sourceMs: number): Promise<number> {
  return invoke("editor_to_programme", { clip, sourceMs: ms(sourceMs) });
}
export function editorPlay(playing: boolean): Promise<EditorPlayback> {
  return invoke("editor_play", { playing });
}
export function editorPosition(): Promise<EditorPlayback | null> {
  return invoke("editor_position");
}
export async function editorFrame(sinceGen: number): Promise<EditorFrame | null> {
  const buf = await invoke<ArrayBuffer>("editor_frame", { sinceGen });
  return decodeEditorFrame(buf);
}
export function editorResize(w: number, h: number): Promise<void> {
  return invoke("editor_resize", { w, h });
}
export function editorThumbs(count: number): Promise<string[]> {
  return invoke("editor_thumbs", { count });
}
/** Resolves with the target path; the outcome arrives as `record-export-*` events. */
/** Wallpapers and pointer themes of the inspector (paths for `convertFileSrc`). */
export interface EditorAssets {
  wallpapers: { id: string; thumb: string }[];
  themes: { id: string; preview: string }[];
  hasCursorData: boolean;
  /** Click sound press / release WAVs (null when the bundle lacks them). */
  clickDown: string | null;
  clickUp: string | null;
  /** The bundled annotation fonts (absolute paths; the picker shows each name in its face). */
  fonts?: { family: string; regular: string; bold: string }[];
}
export function editorAssets(): Promise<EditorAssets> {
  return invoke("editor_assets");
}
/** A file copied into the project: its name under `assets/`, music also its length. */
export interface EditorImportedAsset {
  file: string;
  durationMs?: number;
}
/** Copies a picked file into the project's `assets/` (music: MP3, M4A, AAC, WAV, FLAC ≤ 200 MB,
 * its length read through the render helper). */
export function editorImportAsset(sessionId: number, src: string, kind: "image" | "cursor" | "audio"): Promise<EditorImportedAsset> {
  return invoke("editor_import_asset", { sessionId, src, kind });
}
/** Which of the project's formats an export is for (`null`/absent = the active one), and
 *  whether it ends without Finder window and toast (all but the last of a batch). */
export interface EditorExportTarget {
  variant?: RecordAspect | null;
  quiet?: boolean;
}
export function editorExport(opts: EditorExportOptions & EditorExportTarget): Promise<string> {
  return invoke("editor_export", { opts });
}
/** Switches to, adds or removes one of the project's formats; the answer is one undo step. */
export function editorVariant(sessionId: number, op: "switch" | "add" | "remove", aspect: RecordAspect): Promise<RecordEditorView> {
  return invoke("editor_variant", { sessionId, op, aspect });
}
export function editorExportInfo(opts: EditorExportOptions & EditorExportTarget): Promise<EditorExportInfo> {
  return invoke("editor_export_info", { opts });
}
/** Saves the frame at `programmeMs` as a cover image into Downloads; resolves to its path. */
export function editorExportCover(opts: EditorExportOptions, programmeMs: number): Promise<string> {
  return invoke("editor_export_cover", { opts, programmeMs });
}
export function editorPlatformPresets(): Promise<RecordPlatformSpec[]> {
  return invoke("editor_platform_presets");
}
export function editorCancelExport(): Promise<void> {
  return invoke("editor_cancel_export");
}
export function editorRestart(): Promise<EditorPlayback> {
  return invoke("editor_restart");
}
export function editorClose(): Promise<void> {
  return invoke("editor_close");
}

// ── meeting: live transcription of microphone + system audio ────────────────

export type MeetingSource = "mic" | "sys";
export type MeetingSourceStatus = "starting" | "running" | "lost" | "off";

export interface TickerConfig {
  visible: boolean;
  position: "top" | "bottom";
  display: string | null;
  width_pct: number;
  font_px: number;
  opacity: number;
  speed_px_s: number;
  /** One scrolling line, a short pill, or several wrapped lines. */
  mode: TickerMode;
  /** Dragged position as fractions of the free space; null = docked. */
  place: [number, number] | null;
}

export type TickerMode = "bar" | "mini" | "max";

export interface TickerPatch {
  mode?: TickerMode;
  visible?: boolean;
  save_place?: boolean;
  reset_place?: boolean;
}

/** The ticker's own buttons (mode, off, remember / reset its place). */
export function tickerUpdate(patch: TickerPatch): Promise<MeetingConfig> {
  return invoke("ticker_update", { patch });
}

export interface MeetingConfig {
  mic: boolean;
  sys: boolean;
  mic_device: string | null;
  model: string;
  lang: "auto" | "de" | "en";
  root: string | null;
  keep_audio: boolean;
  audio_days: number;
  dedupe: "auto" | "always" | "never";
  dedupe_threshold: number;
  ticker: TickerConfig;
}

export interface MeetingLine {
  source: MeetingSource;
  seq: number;
  start_ms: number;
  lang: string;
  text: string;
}

export interface MeetingState {
  running: boolean;
  starting: boolean;
  dir: string | null;
  started_ms: number | null;
  sources: Partial<Record<MeetingSource, { state: MeetingSourceStatus; detail: string | null; level: number }>>;
  lines: MeetingLine[];
  hypotheses: Partial<Record<MeetingSource, { stable: string; pending: string }>>;
  warnings: string[];
  error: string | null;
  line_count: number;
  download: { model: string; done: number; total: number; error: string | null } | null;
  recovered: string[];
}

export interface MeetingSession {
  dir: string;
  meta: {
    started_ms: number;
    ended_ms: number | null;
    status: "running" | "completed" | "aborted";
    model: string;
    sources: MeetingSource[];
  };
  lines: number;
}

export interface MeetingModel {
  id: string;
  file: string;
  bytes: number;
  installed: boolean;
}

export function meetingStart(sources?: MeetingSource[]): Promise<MeetingState> {
  return invoke("meeting_start", { sources: sources ?? null });
}
export function meetingStop(): Promise<void> {
  return invoke("meeting_stop");
}
export function meetingStatus(): Promise<MeetingState> {
  return invoke("meeting_status");
}
export function meetingSetSource(source: MeetingSource, on: boolean): Promise<void> {
  return invoke("meeting_set_source", { source, on });
}
export function meetingSessions(): Promise<MeetingSession[]> {
  return invoke("meeting_sessions");
}
export function getMeetingConfig(): Promise<MeetingConfig> {
  return invoke("get_meeting_config");
}
export function setMeetingConfig(config: MeetingConfig): Promise<MeetingConfig> {
  return invoke("set_meeting_config", { config });
}
export function meetingModelStatus(): Promise<MeetingModel[]> {
  return invoke("meeting_model_status");
}
export function meetingModelDownload(model: string): Promise<void> {
  return invoke("meeting_model_download", { model });
}
export function meetingModelCancel(): Promise<void> {
  return invoke("meeting_model_cancel");
}
export function meetingInputDevices(): Promise<string[]> {
  return invoke("meeting_input_devices");
}
export function meetingDisplays(): Promise<string[]> {
  return invoke("meeting_displays");
}

// ── Logitech mouse (`logi`) ──────────────────────────────────────────────────

/** Cached status + stored configuration (no device traffic). */
export function logiView(): Promise<import("./logi").LogiView> {
  return invoke("logi_view");
}
/** Reads battery and settings from the mouse again. */
export function logiRefresh(): Promise<import("./logi").LogiView> {
  return invoke("logi_refresh");
}
/** Saves the configuration and writes it to the connected mouse. */
export function logiSetConfig(config: import("./logi").LogiConfig): Promise<import("./logi").LogiView> {
  return invoke("logi_set_config", { config });
}
/** Asks for Input Monitoring; opens its settings pane when not granted. */
export function logiRequestAccess(): Promise<boolean> {
  return invoke("logi_request_access");
}

/** Keyboard rules (shortcut → action) with what the editor shows about them. */
export interface KeysView {
  rules: import("./key-rules").KeyRule[];
  /** Ids of rules whose script was not approved on this Mac. */
  unapproved: string[];
  /** Ids of rules whose shortcut the system refused. */
  failed: string[];
  per_app: boolean;
  tap_ok: boolean;
}
export function keysGet(): Promise<KeysView> {
  return invoke("keys_get");
}
/** Save the whole list; the shortcuts are registered at once. */
export function keysSet(rules: import("./key-rules").KeyRule[]): Promise<KeysView> {
  return invoke("keys_set", { rules });
}

/** One macOS service ("IR: …") for the list in Settings. */
export interface ServiceView {
  id: string;
  title: string;
  description: string;
}
export function servicesList(): Promise<ServiceView[]> {
  return invoke("services_list");
}
/** Have macOS read the services again; optionally open the keyboard settings. */
export function servicesRefresh(openSettings: boolean): Promise<void> {
  return invoke("services_refresh", { openSettings });
}

/** The file the trim window should load (handed over by a macOS service); once. */
export function trimTakePreset(): Promise<string | null> {
  return invoke("trim_take_preset");
}

/** What a macOS service handed to the popup; taken once. */
export interface ServiceHandoff {
  query: string;
  run: boolean;
  snippet: string | null;
}
export function servicesTakeHandoff(): Promise<ServiceHandoff | null> {
  return invoke("services_take_handoff");
}

/** The mouse rules and what the editor needs to know about them. */
export interface MouseRulesView {
  rules: import("./mouse-rules").MouseRule[];
  /** Ids of rules whose script was not approved on this Mac. */
  unapproved: string[];
  supported: boolean;
  tap_ok: boolean;
  /** The Accessibility permission the rules need is granted. */
  accessibility: boolean;
}
export function mouseRulesGet(): Promise<MouseRulesView> {
  return invoke("mouse_rules_get");
}
/** Save the whole list; it applies at once. */
export function mouseRulesSet(rules: import("./mouse-rules").MouseRule[]): Promise<MouseRulesView> {
  return invoke("mouse_rules_set", { rules });
}

/** Modifier keys: double taps, hyper key, moving windows. */
export interface ModKeysView {
  config: import("./modkeys").ModKeysConfig;
  unapproved: string[];
  supported: boolean;
  tap_ok: boolean;
  accessibility: boolean;
}
export function modkeysGet(): Promise<ModKeysView> {
  return invoke("modkeys_get");
}
export function modkeysSet(config: import("./modkeys").ModKeysConfig): Promise<ModKeysView> {
  return invoke("modkeys_set", { config });
}

/** What an import of a bindings file changed. */
export interface BindingsImportSummary {
  gestures: number;
  keys: number;
  mouse: number;
  modkey_taps: number;
  /** Rules whose script waits for approval on this Mac. */
  unapproved: number;
  /** Rules that open a file or program here: imported switched off. */
  switched_off: number;
}
/** Save every binding as a file in ~/Downloads; returns the path. */
export function bindingsExport(): Promise<string> {
  return invoke("bindings_export");
}
export function bindingsImport(path: string): Promise<BindingsImportSummary> {
  return invoke("bindings_import", { path });
}
/** The cheat sheet as a PDF (or HTML) in ~/Downloads; returns the path. */
export function cheatsheetExport(rows: import("./cheatsheet").CheatRow[], title: string, subject: string, format: "pdf" | "html" = "pdf"): Promise<string> {
  return invoke("cheatsheet_export", { rows, title, subject, format });
}
