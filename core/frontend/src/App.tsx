import { activeTranscription, appVersion, getHighlightColors, revealPath, setAudioOutput, setBoomConfig } from "./lib/ipc";
import { clipRow, Lru } from "./lib/stable";
import { resumeQuery } from "./lib/meeting";
import { useAudioRoute } from "./hooks/useAudioRoute";
import { audioRouteView } from "./lib/audio-route";
import { flagsOnly, isJobActive, isLiveActive, isLiveRecording, liveAction, liveRowLabel, modeOfSource, startArg, nextLiveJob } from "./lib/transcribe";

/** localStorage key of the argument-usage memory (Tab ranking). */
const ARG_USAGE_KEY = "ir.arg-usage.v1";
import type { ArgOption, ArgUsage } from "./lib/arg-complete";
import type { CompletionHint } from "./components/SearchBar";
import { commandLabel as spotifyLabel, parseSpotifyArg } from "./lib/spotify";
import { lazy, Suspense, useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState, type CSSProperties } from "react";
import { ChevronDown, GripVertical } from "lucide-react";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import { LogicalSize } from "@tauri-apps/api/dpi";

// Collapsed popup nub — compact grip + chevron pill so the overlay stays
// reachable and draggable while occupying almost no screen.
const POPUP_NUB_W = 64;
const POPUP_NUB_H = 38;
// PERFORMANCE-PLAN A4 (v0.166.0): every preview panel, tab panel, game and
// full-shell takeover below is `lazy` — the popup used to parse + JIT a single
// ~950 KB chunk at launch for surfaces most opens never touch. Only the
// open-path components stay eager (SearchBar, HistoryList, PreviewPanel,
// Footer). A lazy chunk loads from the local asset protocol in a few ms on
// first use, and the popup exists (hidden) long before the first hotkey, so
// hotkey→visible latency is untouched. Suspense boundaries sit per REGION
// (preview column / tab content / each takeover) so a first-time chunk load
// never blanks more than that region for a frame.
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { useTauriEvent } from "./hooks/useTauriEvent";
const FeaturesPanel = lazy(() => import("./components/FeaturesPanel").then((m) => ({ default: m.FeaturesPanel })));
const TimesheetPanel = lazy(() => import("./components/TimesheetPanel").then((m) => ({ default: m.TimesheetPanel })));
import { Footer } from "./components/Footer";
import { ErrorBoundary } from "./components/ErrorBoundary";
import { DelayedFallback } from "./components/DelayedFallback";
import { HistoryList } from "./components/HistoryList";
const NotesPanel = lazy(() => import("./components/NotesPanel").then((m) => ({ default: m.NotesPanel })));
import { PreviewPanel } from "./components/PreviewPanel";
const SpaceInvadersGame = lazy(() => import("./components/SpaceInvadersGame").then((m) => ({ default: m.SpaceInvadersGame })));
const BrightnessPanel = lazy(() => import("./components/BrightnessPanel").then((m) => ({ default: m.BrightnessPanel })));
const SoundPanel = lazy(() => import("./components/SoundPanel").then((m) => ({ default: m.SoundPanel })));
const HuePanel = lazy(() => import("./components/HuePanel").then((m) => ({ default: m.HuePanel })));
const NoSpeakerPanel = lazy(() => import("./components/NoSpeakerPanel").then((m) => ({ default: m.NoSpeakerPanel })));
const TrimPanel = lazy(() => import("./components/TrimPanel").then((m) => ({ default: m.TrimPanel })));
const StatsPanel = lazy(() => import("./components/StatsPanel").then((m) => ({ default: m.StatsPanel })));
const LocPanel = lazy(() => import("./components/LocPanel").then((m) => ({ default: m.LocPanel })));
const PagespeedPanel = lazy(() => import("./components/PagespeedPanel").then((m) => ({ default: m.PagespeedPanel })));
import type { AdbRequest } from "./components/AdbPanel";
import { ADB_SUB_ROWS, adbTarget, adbTargetLabel } from "./lib/adb-target";
const AdbPanel = lazy(() => import("./components/AdbPanel").then((m) => ({ default: m.AdbPanel })));
const DiskPanel = lazy(() => import("./components/DiskPanel").then((m) => ({ default: m.DiskPanel })));
const BluetoothCapturePanel = lazy(() => import("./components/BluetoothCapturePanel").then((m) => ({ default: m.BluetoothCapturePanel })));
const MailCheckPanel = lazy(() => import("./components/MailCheckPanel").then((m) => ({ default: m.MailCheckPanel })));
const CheatsheetPanel = lazy(() => import("./components/CheatsheetPanel").then((m) => ({ default: m.CheatsheetPanel })));
const ClockPanel = lazy(() => import("./components/ClockPanel").then((m) => ({ default: m.ClockPanel })));
const RickrollPanel = lazy(() => import("./components/RickrollPanel").then((m) => ({ default: m.RickrollPanel })));
const RepoPanel = lazy(() => import("./components/RepoPanel").then((m) => ({ default: m.RepoPanel })));
const NoSleepPanel = lazy(() => import("./components/NoSleepPanel").then((m) => ({ default: m.NoSleepPanel })));
const BenchPanel = lazy(() => import("./components/BenchPanel").then((m) => ({ default: m.BenchPanel })));
const AliasPanel = lazy(() => import("./components/AliasPanel").then((m) => ({ default: m.AliasPanel })));
const IrisPanel = lazy(() => import("./components/IrisPanel").then((m) => ({ default: m.IrisPanel })));
const BoomPanel = lazy(() => import("./components/BoomPanel").then((m) => ({ default: m.BoomPanel })));
const ConvertPanel = lazy(() => import("./components/ConvertPanel").then((m) => ({ default: m.ConvertPanel })));
const CalendarPanel = lazy(() => import("./components/CalendarPanel").then((m) => ({ default: m.CalendarPanel })));
const CleanPanel = lazy(() => import("./components/CleanPanel").then((m) => ({ default: m.CleanPanel })));
const SpotifyPanel = lazy(() => import("./components/SpotifyPanel").then((m) => ({ default: m.SpotifyPanel })));
const GithubPanel = lazy(() => import("./components/GithubPanel").then((m) => ({ default: m.GithubPanel })));
const TranscribePanel = lazy(() => import("./components/TranscribePanel").then((m) => ({ default: m.TranscribePanel })));
const MeetingPanel = lazy(() => import("./components/MeetingPanel").then((m) => ({ default: m.MeetingPanel })));
const TranscribeLivePanel = lazy(() => import("./components/TranscribeLivePanel").then((m) => ({ default: m.TranscribeLivePanel })));
const SnitchPanel = lazy(() => import("./components/SnitchPanel").then((m) => ({ default: m.SnitchPanel })));
const SnitchMapPanel = lazy(() => import("./components/SnitchMapPanel").then((m) => ({ default: m.SnitchMapPanel })));
const ShazamPanel = lazy(() => import("./components/ShazamPanel").then((m) => ({ default: m.ShazamPanel })));
const UptimePanel = lazy(() => import("./components/UptimePanel").then((m) => ({ default: m.UptimePanel })));
import { parseIrisArg, irisRowLabel, irisAction } from "./lib/iris";
import { irisStart, irisStop, irisStatus, irisSetThreshold } from "./lib/ipc";
import {
  retroGetConfig,
  retroPresetApply,
  retroPresets,
  retroRun,
  retroSelectPalette,
  retroSetConfig,
  retroToggleFocus,
  retroToggleLens,
} from "./lib/ipc";
import { findRetroPalette, parseRetroArg } from "./lib/retro";
import { feedbackPreview } from "./lib/copy-feedback";
const WeatherPanel = lazy(() => import("./components/WeatherPanel").then((m) => ({ default: m.WeatherPanel })));
const SpeedtestPanel = lazy(() =>
  import("./components/SpeedtestPanel").then((m) => ({ default: m.SpeedtestPanel })),
);
const TtsPanel = lazy(() => import("./components/TtsPanel").then((m) => ({ default: m.TtsPanel })));
const MusicPanel = lazy(() => import("./components/MusicPanel").then((m) => ({ default: m.MusicPanel })));
const IpPanel = lazy(() => import("./components/IpPanel").then((m) => ({ default: m.IpPanel })));
const TasksPanel = lazy(() => import("./components/TasksPanel").then((m) => ({ default: m.TasksPanel })));
const AutomationPanel = lazy(() =>
  import("./components/AutomationPanel").then((m) => ({ default: m.AutomationPanel })),
);
const AutomationCommandPreview = lazy(() =>
  import("./components/AutomationCommandPreview").then((m) => ({ default: m.AutomationCommandPreview })),
);
const PulsePanel = lazy(() =>
  import("./components/PulsePanel").then((m) => ({ default: m.PulsePanel })),
);
const ClaudeLimitsPanel = lazy(() =>
  import("./components/ClaudeLimitsPanel").then((m) => ({ default: m.ClaudeLimitsPanel })),
);
const TokensPanel = lazy(() => import("./components/TokensPanel").then((m) => ({ default: m.TokensPanel })));
const TimerPanel = lazy(() => import("./components/TimerPanel").then((m) => ({ default: m.TimerPanel })));
const ResizePanel = lazy(() => import("./components/ResizePanel").then((m) => ({ default: m.ResizePanel })));
const RetroPanel = lazy(() => import("./components/RetroPanel").then((m) => ({ default: m.RetroPanel })));
const DezibelPanel = lazy(() => import("./components/DezibelPanel").then((m) => ({ default: m.DezibelPanel })));
const GesturesPanel = lazy(() =>
  import("./components/GesturesPanel").then((m) => ({ default: m.GesturesPanel })),
);
const LumenPanel = lazy(() => import("./components/LumenPanel").then((m) => ({ default: m.LumenPanel })));
const RecordPanel = lazy(() => import("./components/RecordPanel").then((m) => ({ default: m.RecordPanel })));
const LogiPanel = lazy(() => import("./components/LogiPanel").then((m) => ({ default: m.LogiPanel })));
const BluetoothPanel = lazy(() => import("./components/BluetoothPanel").then((m) => ({ default: m.BluetoothPanel })));
const RandomPanel = lazy(() => import("./components/RandomPanel").then((m) => ({ default: m.RandomPanel })));
const CommandHelp = lazy(() => import("./components/CommandHelp"));
import {
  parseFigletCommand,
  galleryFonts,
  optsFromDefaults,
  type FigletFontMeta,
  type FigletDefaults,
  type FigletOpts,
} from "./lib/figlet";
import { discoRunning } from "./lib/disco-state";
import { SearchBar } from "./components/SearchBar";
const SettingsPanel = lazy(() => import("./components/SettingsPanel").then((m) => ({ default: m.SettingsPanel })));
const SnippetsPanel = lazy(() => import("./components/SnippetsPanel").then((m) => ({ default: m.SnippetsPanel })));
import { useClipboardHistory } from "./hooks/useClipboardHistory";
import { useFuzzySearch } from "./hooks/useFuzzySearch";
import { useKeyboardNav } from "./hooks/useKeyboardNav";
import { useNotes } from "./hooks/useNotes";
import { useSnippets } from "./hooks/useSnippets";
import { playCrtOn, playCrtOff, primeCrtHidden, crtOffMs, CRT_ON_MS } from "./lib/md3-motion";
import { currentAnimationStage } from "./lib/motion-stage";
import { detectSocial } from "./lib/social";
import { repoUrlEntry } from "./lib/repo-url";
import { typedTextEntry } from "./lib/typed-text";
import { findByName, matchAutomationKeyword, suggestAutomationKeywords, usesText } from "./lib/automation-keyword";
import { qrLinkEntry } from "./lib/qr-link";
import { pinnedClips } from "./lib/history-filter";
import { tryEvaluate } from "./lib/calc";
import { resolveFileWrite, touchLineCount } from "./lib/touch";
import { tryConvert } from "./lib/convert";
import {
  parseConvertArg,
  convertSuggestions,
  headline as convertHeadline,
  pasteNumber as convertPasteNumber,
  type ConvertParse,
} from "./lib/convert-cmd";
import { fxRates, type FxRates } from "./lib/ipc";
import { getGestureConfig, setGestureConfig } from "./lib/ipc";
import { parseGesturesArg } from "./lib/gestures-arg";
import { tryParseColor } from "./lib/colors";
import {
  COMMANDS,
  commandSuggestions,
  isCommandAvailable,
  lookupKeyword,
  isFlappyTrigger,
  isSpaceInvadersTrigger,
  isGetShakyTrigger,
  is2faTrigger,
  parse2faAdd,
  isBpmTrigger,
  parseXTrigger,
  isEqualizerTrigger,
  isOpenerTrigger,
  parseOtpQuery,
  rockTheBoxMode,
  DEFAULT_PWGEN_LENGTH,
  parseCommand,
  parseKillArg,
  parsePwgenArg,
  parseShotDelay,
  parseRandomArg,
  randomInt,
  parseWakelockRequest,
  parseTrackArg,
  parseDiscoArg,
  resizePresetSuggestions,
  translateUrl,
  isTranslateKind,
  TRANSLATE_LANGS,
  SEARCH_BANGS,
  fuzzyScore,
  formatBytes,
  type CommandKind,
  type ParsedCommand,
  commandDescription,
  canonicalKeyword,
} from "./lib/commands";
import { SHAZAM_VIEWS, shazamView } from "./lib/shazam-view";
import { filterKillProcesses, KILL_LIST_CAP } from "./lib/kill-filter";
import { looksLikeHelpQuery } from "./lib/help-trigger";
import type { HelpTarget } from "./lib/commandHelp";
import { clownAll, parseClownArg } from "./lib/clown";
import { slugify, generateUuids, sha256Hex, formatJson, decodeJwt } from "./lib/devtools";
const PongGame = lazy(() => import("./components/PongGame").then((m) => ({ default: m.PongGame })));
const SnakeGame = lazy(() => import("./components/SnakeGame").then((m) => ({ default: m.SnakeGame })));
const FlappyGame = lazy(() => import("./components/FlappyGame").then((m) => ({ default: m.FlappyGame })));
import { matchMemes, type MemeEntry } from "./lib/meme";
const BpmDetector = lazy(() => import("./components/BpmDetector").then((m) => ({ default: m.BpmDetector })));
const EqualizerVisualizer = lazy(() => import("./components/EqualizerVisualizer").then((m) => ({ default: m.EqualizerVisualizer })));
const TotpOverlay = lazy(() => import("./components/TotpOverlay").then((m) => ({ default: m.TotpOverlay })));
import {
  clearHistory,
  deleteEntry,
  setClipPinned,
  searchHistory,
  getPasteboardAccessDenied,
  hidePopup as hidePopupRaw,
  killProcess,
  listProcesses,
  optimizeClipboardImage,
  pasteEntry,
  pasteEntryFormatted,
  pasteSnippet,
  pasteText,
  figletFonts,
  figletGallery,
  figletRender,
  figletGetDefaults,
  figletCopyPng,
  figletSavePng,
  removeVowelsToClipboard,
  resizeClipboardImage,
  imageSizes,
  clipboardImageSize,
  type FinderItem,
  saveClipAsNote,
  systemLock,
  adjustVolume,
  servicesTakeHandoff,
  setSuppressHide,
  toggleMute,
  startInputLock,
  systemReboot,
  systemShutdown,
  wakelockGet,
  wakelockSet,
  type WakelockStatus,
  launchApp,
  listApps,
  type AppEntry,
  resizeFile,
  optimizeFile,
  convertToPngFile,
  getFinderSelection,
  finderTouch,
  finderMkdir,
  finderOpenTerminal,
  mdToPdfRun,
  transcribeRun,
  transcribeRunPaths,
  transcribeStatus,
  transcribeLiveStart,
  transcribeLiveStop,
  transcribeLiveStatus,
  transcribeLiveCancel,
  spotifyTopArtists,
  githubDashboard,
  TRANSCRIBE_BUSY,
  type TranscribeJob,
  type TranscribeDone,
  type LiveJob,
  type LiveDone,
  screenshotCapture,
  screenshotRepeatLast,
  listMemes,
  copyMeme,
  qrCopyPng,
  showStatusToast,
  type ShazamDone,
  type LyricsCapture,
  type CleanDone,
  trackStart,
  trackStop,
  trackStatus,
  brunoGetDefaults,
  fakerCatalog,
  fakerGenerate,
  fakerGetDefaults,
  pasteGenerated,
  secCatalog,
  secGetDefaults,
  secOpenInTerminal,
  startTimer,
  startTimerAt,
  listTimers,
  getThemePreference,
  getBoomConfig,
  translateText,
  getLineageHighlight,
  getCrtAnimation,
  type BrunoDefaults,
  type ProcessInfo,
} from "./lib/ipc";
import {
  parseFakerCommand,
  matchCatalog,
  formatValues,
  type CatalogEntry,
  type FakerDefaults,
} from "./lib/faker";
import {
  parseSecCommand,
  visiblePresets,
  matchPresets,
  type SecCatalog,
  type SecDefaults,
} from "./lib/sec";
import { confirmDialog } from "./lib/confirm";
import { computeBruno, computeBrunoSelf, formatBrunoBreakdown, formatBrunoSelfBreakdown, parseBrunoCommand, toggleSelfMode, type GermanState } from "./lib/bruno";
import { matchSettingsSection, suggestSettingsSections } from "./lib/settings-sections";
import { IS_MAC } from "./lib/platform";
import { useSleepStatus } from "./hooks/useSleepStatus";
import { useFreeSpace } from "./hooks/useFreeSpace";
import { useFinderContext, FINDER_CONTEXT_REFRESH } from "./hooks/useFinderContext";
import {
  describeSpec,
  isResizeQuery,
  parseResizeCommand,
  resizeQueryArg,
  targetSize,
} from "./lib/resize";
import { generatePassword, type PwgenMode } from "./lib/pwgen";
import { matchTotpEntries, totpCommandRows, sameCodes, msUntilNextRollover } from "./lib/totp";
import { applyHighlightColors, applyTheme, normaliseTheme } from "./lib/theme";
import { openUrl } from "@tauri-apps/plugin-opener";
import type { ClipEntry, FinderFileView, ListEntry, Snippet } from "./lib/types";
import { invoke } from "@tauri-apps/api/core";
import { locale, t, tn, useLang, useT, type MessageKey } from "./lib/i18n";
import { InlineMd } from "./components/InlineMd";
import { parseAlarm, parseTimer } from "./lib/alarm-parse";
import { alarmLabel, clockIn, spanUntil, timerLabel, timerQueryKind, whenText } from "./lib/timer-view";

type Tab = "history" | "snippets" | "notes" | "timesheet" | "features" | "settings";

/** Max font rows rendered in the figlet gallery at once (the long tail is
 *  reached by the `@font` fuzzy filter — search is the primary nav). */
const FIGLET_MAX_ROWS = 140;
/** Above this text length the gallery shows name-only rows (skips per-font
 *  sample rendering); the big preview still renders the selected font. */
const FIGLET_SAMPLE_TEXT_CAP = 28;

function App() {
  // Re-render the whole shell on a language switch. `t` changes identity per
  // language, so the memos below that build text list it as a dependency.
  const t = useT();
  const { entries, refresh: refreshHistory } = useClipboardHistory();
  const { snippets, categories: snippetCategories, refresh: refreshSnippets } = useSnippets();
  const { notes, categories: noteCategories, refresh: refreshNotes } = useNotes();
  const [query, setQuery] = useState("");
  const [selected, setSelected] = useState(0);
  // Measured width of the absolute tab strip → published as `--tab-reserve` on
  // the header so the search input / title reserve exactly enough room (see the
  // header block below). 0 until TabBar reports; the class fallback covers that.
  const [tabStripW, setTabStripW] = useState(0);

  // Collapse/move the popup overlay (top-left chevron + drag-by-top-strip).
  // Collapsing shrinks the whole window to a tiny nub in x AND y so it's out of
  // the way while something runs in the background; the chevron expands it back.
  // `expandedSizeRef` remembers the size to restore; `collapsedRef` mirrors the
  // state for the window-shown handler (closure-stale-safe).
  const [collapsed, setCollapsed] = useState(false);
  const collapsedRef = useRef(false);
  const expandedSizeRef = useRef<{ w: number; h: number } | null>(null);
  const collapseBusyRef = useRef(false);
  const nubDraggedRef = useRef(false);

  const handleNubPointerDown = useCallback((e: React.PointerEvent<HTMLButtonElement>) => {
    if (!collapsedRef.current || e.button !== 0) return;
    const startX = e.screenX;
    const startY = e.screenY;
    nubDraggedRef.current = false;
    const cleanup = () => {
      window.removeEventListener("pointermove", onMove);
      window.removeEventListener("pointerup", cleanup);
      window.removeEventListener("pointercancel", cleanup);
    };
    const onMove = (ev: PointerEvent) => {
      if (Math.hypot(ev.screenX - startX, ev.screenY - startY) < 4) return;
      nubDraggedRef.current = true;
      cleanup();
      void getCurrentWebviewWindow()
        .startDragging()
        .catch(() => undefined)
        .finally(() => {
          window.setTimeout(() => {
            nubDraggedRef.current = false;
          }, 250);
        });
    };
    window.addEventListener("pointermove", onMove);
    window.addEventListener("pointerup", cleanup);
    window.addEventListener("pointercancel", cleanup);
  }, []);

  // Remember the expanded (preset) size once, so expanding restores it exactly.
  useEffect(() => {
    void (async () => {
      try {
        const win = getCurrentWebviewWindow();
        const s = await win.outerSize();
        const sf = await win.scaleFactor();
        if (!collapsedRef.current) {
          expandedSizeRef.current = { w: Math.round(s.width / sf), h: Math.round(s.height / sf) };
        }
      } catch {
        /* window API unavailable — collapse falls back to a default size */
      }
    })();
  }, []);

  const toggleCollapsed = useCallback(async () => {
    if (collapseBusyRef.current) return;
    collapseBusyRef.current = true;
    const win = getCurrentWebviewWindow();
    const next = !collapsedRef.current;
    try {
      if (next) {
        // Capture the current (expanded) size before shrinking.
        try {
          const s = await win.outerSize();
          const sf = await win.scaleFactor();
          expandedSizeRef.current = { w: Math.round(s.width / sf), h: Math.round(s.height / sf) };
        } catch {
          /* keep whatever expandedSizeRef already holds */
        }
        collapsedRef.current = true;
        setCollapsed(true);
        // Keep the nub visible even when focus leaves (so you can use the app
        // behind it); cleared on expand. Independent of the close-on-blur pref.
        void setSuppressHide(true).catch(() => undefined);
        await win.setSize(new LogicalSize(POPUP_NUB_W, POPUP_NUB_H));
      } else {
        collapsedRef.current = false;
        setCollapsed(false);
        const e = expandedSizeRef.current ?? { w: 700, h: 500 };
        await win.setSize(new LogicalSize(e.w, e.h));
        void setSuppressHide(false).catch(() => undefined);
      }
    } catch (err) {
      console.error("toggle collapse", err);
      collapsedRef.current = !next;
      setCollapsed(!next);
    } finally {
      collapseBusyRef.current = false;
    }
  }, []);
  // Key-repeat guard (animation layer, Etappe 2/3): true while an arrow key
  // auto-repeats. The selection indicator + the preview crossfade switch to
  // instant so neither lags behind held-key navigation; a short settle
  // timeout (re-armed per repeat event — there is no reliable keyup for the
  // END of auto-repeat across focus changes) flips back to animated.
  const [navInstant, setNavInstant] = useState(false);
  // Ref mirror for the preview-crossfade effect: it keys on the selected
  // entry and must READ the guard without re-running on its changes.
  const navInstantRef = useRef(false);
  const navInstantTimer = useRef<number | null>(null);
  const noteNavRepeat = useCallback((repeating: boolean) => {
    if (!repeating) return; // a fresh, discrete press glides
    setNavInstant(true);
    navInstantRef.current = true;
    if (navInstantTimer.current !== null) window.clearTimeout(navInstantTimer.current);
    // 160 ms: longer than any OS auto-repeat interval (~30-80 ms), shorter
    // than a deliberate second press.
    navInstantTimer.current = window.setTimeout(() => {
      setNavInstant(false);
      navInstantRef.current = false;
    }, 160);
  }, []);
  const [activeTab, setActiveTab] = useState<Tab>("history");
  // `settings <section>` deep-link: SettingsPanel scrolls to this id +
  // briefly highlights the section. The nonce retriggers on repeat jumps.
  const [settingsJump, setSettingsJump] = useState<{ id: string; nonce: number } | null>(null);
  /** True briefly after each popup open — drives the list-entrance cascade. */
  const [listEntrance, setListEntrance] = useState(true);
  const listEntranceTimerRef = useRef<number | undefined>(undefined);
  /** Preview crossfade (v0.88.0): restart the enter animation on selection
   *  change WITHOUT remounting the panel (a remount would refetch images). */
  const previewFadeRef = useRef<HTMLDivElement | null>(null);
  // Hidden game easter eggs — when non-null, the whole popup is replaced
  // by the matching game. `"pong"` ← typing `getshaky`; the two snake
  // modes ← `rockthebox` (walls kill) / `rockthabox` (wrap-around).
  // Exited only with Esc (handled inside the game).
  const [gameMode, setGameMode] = useState<
    "pong" | "snake-classic" | "snake-wrap" | "space" | "flappy" | null
  >(null);
  // BPM detector overlay state. Separate from `gameMode` because it
  // has different lifecycle semantics: audio teardown, mic
  // permission, and Enter-to-start (vs gameMode's type-to-start).
  const [bpmMode, setBpmMode] = useState(false);
  // Equalizer overlay state — mirrors bpmMode; `equalizer`/`eq` → spectrum viz.
  const [equalizerMode, setEqualizerMode] = useState(false);
  // Brightness mode — Enter on the `brightness` command row renders the
  // sliders in the right preview column (no separate window). `brightnessFocus`
  // is whether the arrow keys currently drive the sliders (true) or the left
  // list (false); Enter toggles between the two.
  const [brightnessMode, setBrightnessMode] = useState(false);
  const [brightnessFocus, setBrightnessFocus] = useState(false);
  // Sound mode — Enter on the `sound` command row renders the audio
  // output-device picker in the right preview column; `soundFocus` is whether
  // the arrow keys drive the picker (true) or the left list (false).
  const [soundMode, setSoundMode] = useState(false);
  const [soundFocus, setSoundFocus] = useState(false);
  // Hue mode — Enter on the `hue` command row renders the Philips Hue lamp
  // controls in the right preview column; `hueFocus` is whether the arrow keys
  // drive the panel (true) or the left list (false).
  const [hueMode, setHueMode] = useState(false);
  const [hueFocus, setHueFocus] = useState(false);
  const [nospeakerMode, setNospeakerMode] = useState(false);
  const [nospeakerFocus, setNospeakerFocus] = useState(false);
  const [trimMode, setTrimMode] = useState(false);
  const [trimFocus, setTrimFocus] = useState(false);
  // Stats mode — Enter on the `stats` command row renders the live
  // system-stats panel in the right preview column. Read-only, so `statsFocus`
  // just routes Esc to the panel; there's no selection model.
  const [statsMode, setStatsMode] = useState(false);
  const [statsFocus, setStatsFocus] = useState(false);
  // Lumen mode — lightweight read-only ambient-light polling. It appears as
  // soon as the complete command is typed and unmounts when the query changes.
  const [lumenMode, setLumenMode] = useState(false);
  // Gestures mode — the gesture-guard panel (live trackpad, sliders, log).
  // Shows while the command is typed; `gestures on|off` acts on Enter.
  // `gesturesRev` remounts the panel after an on/off so it re-reads the config.
  const [gesturesMode, setGesturesMode] = useState(false);
  const [gesturesRev, setGesturesRev] = useState(0);
  // `gestures calibrate|record` + Enter: the (remounted) panel starts it once.
  const [gesturesStart, setGesturesStart] = useState<"calibrate" | "record" | null>(null);
  // Iris mode — the mic-triggered red screen vignette. Unlike the other inline
  // panels this one is a TOGGLE: Enter arms it (and opens the calibration
  // panel), Enter on an already-armed session disarms it. The panel is only
  // ever shown while armed, because the live level it plots streams solely
  // during capture — typing `iris` must never open the microphone by itself.
  const [irisMode, setIrisMode] = useState(false);
  const [irisActive, setIrisActive] = useState(false);
  // boom mode — Enter on the `boom` row renders the audio-enhancement controller
  // (EQ / presets / boost) in the right preview column.
  const [boomMode, setBoomMode] = useState(false);
  const [boomFocus, setBoomFocus] = useState(false);
  // Uptime mode — Enter on the `uptime` row renders the live, microsecond-
  // animated uptime odometer in the right preview column.
  const [uptimeMode, setUptimeMode] = useState(false);
  const [uptimeFocus, setUptimeFocus] = useState(false);
  // Weather mode — Enter on the `weather` row renders the current-conditions +
  // 5-day forecast panel (animated) in the right preview column. The command
  // arg (`weather berlin`) is a city override; empty = IP-located.
  const [weatherMode, setWeatherMode] = useState(false);
  const [weatherFocus, setWeatherFocus] = useState(false);
  const [ipMode, setIpMode] = useState(false);
  const [ipFocus, setIpFocus] = useState(false);
  // loc mode (v0.117.0) — Enter on the `loc` row counts the Finder selection
  // (or the typed path) with tokei and renders the language statistic in the
  // preview column. Enter-activated: tokei walks a whole directory tree.
  const [locMode, setLocMode] = useState(false);
  const [locFocus, setLocFocus] = useState(false);
  const [pagespeedMode, setPagespeedMode] = useState(false);
  const [pagespeedFocus, setPagespeedFocus] = useState(false);
  // adb mode (v0.119.0) — Android device control (ADBOSS companion). The arg
  // preselects the view (`adb remote` / `adb apps` / `adb wifi`).
  const [adbMode, setAdbMode] = useState(false);
  const [adbFocus, setAdbFocus] = useState(false);
  const [adbRequest, setAdbRequest] = useState<AdbRequest>({ view: "device", n: 0 });
  // disk/daisy mode (v0.120.0) — DaisyDisk-style usage sunburst. The arg is a
  // path override; bare `disk` scans the home dir.
  const [speedtestMode, setSpeedtestMode] = useState(false);
  const [speedtestFocus, setSpeedtestFocus] = useState(false);
  const [diskMode, setDiskMode] = useState(false);
  const [diskFocus, setDiskFocus] = useState(false);
  // btsniff mode — Bluetooth capture analyzer. Show-while-typed (like adb);
  // Enter hands the panel keyboard focus for list navigation.
  const [btsniffMode, setBtsniffMode] = useState(false);
  const [btsniffFocus, setBtsniffFocus] = useState(false);
  // mailcheck mode — layered e-mail deliverability check. Enter-activated (it
  // does DNS/SMTP), the email arg drives the panel.
  const [mailcheckMode, setMailcheckMode] = useState(false);
  const [mailcheckFocus, setMailcheckFocus] = useState(false);
  // clock mode (v0.121.0) — world clock. Enter-activated (the search field
  // needs focus for autocomplete).
  const [cheatMode, setCheatMode] = useState(false);
  const [cheatFocus, setCheatFocus] = useState(false);
  const [clockMode, setClockMode] = useState(false);
  const [clockFocus, setClockFocus] = useState(false);
  const [meetingMode, setMeetingMode] = useState(false);
  const [meetingFocus, setMeetingFocus] = useState(false);
  const [meetingRun, setMeetingRun] = useState(0);
  // rickroll mode (v0.122.0) — plays the video in the preview.
  const [rickMode, setRickMode] = useState(false);
  const [rickFocus, setRickFocus] = useState(false);
  // repo mode (v0.123.0) — git activity stats (repo2viz-style). `autoExport`
  // is set by the `export` command to write the HTML right after analysing.
  const [repoMode, setRepoMode] = useState(false);
  const [repoFocus, setRepoFocus] = useState(false);
  const [repoAutoExport, setRepoAutoExport] = useState(false);
  // nosleep mode (v0.124.0) — persistent AC sleep-profile toggle (macOS).
  const [nosleepMode, setNosleepMode] = useState(false);
  const [nosleepFocus, setNosleepFocus] = useState(false);
  const [benchMode, setBenchMode] = useState(false);
  const [benchFocus, setBenchFocus] = useState(false);
  const [aliasMode, setAliasMode] = useState(false);
  const [aliasFocus, setAliasFocus] = useState(false);
  const [tokensMode, setTokensMode] = useState(false);
  const [pulseMode, setPulseMode] = useState(false);
  const [pulseFocus, setPulseFocus] = useState(false);
  const [limitsMode, setLimitsMode] = useState(false);
  const [limitsFocus, setLimitsFocus] = useState(false);
  // task / ki (AI tasks) — show-while-typed; Enter hands focus to the panel.
  const [taskMode, setTaskMode] = useState(false);
  const [taskFocus, setTaskFocus] = useState(false);
  const [autoMode, setAutoMode] = useState(false);
  const [autoFocus, setAutoFocus] = useState(false);
  const [autoRun, setAutoRun] = useState(0);
  const [autoDraft, setAutoDraft] = useState<import("./lib/automation").Automation | null>(null);
  // Stored automations — read once and on every save/delete, so their own
  // keywords (`wa hello`) work in the search bar.
  const [automations, setAutomations] = useState<import("./lib/automation").Automation[]>([]);
  const clearAutoDraft = useCallback(() => setAutoDraft(null), []);
  const [tokensFocus, setTokensFocus] = useState(false);
  // Calendar mode — typing `calendar`/`cal` renders the month view in the
  // right preview column directly (like `sound`); Enter hands the arrow keys
  // to it (←→ month, ↑↓ year).
  const [calendarMode, setCalendarMode] = useState(false);
  const [calendarFocus, setCalendarFocus] = useState(false);
  // Clean mode — Enter on `clean` renders the category picker in the right
  // preview column (scan → checkbox selection → two-stage delete). Enter-only
  // (not while-typing) because the scan walks the whole cache dir.
  const [cleanMode, setCleanMode] = useState(false);
  const [cleanFocus, setCleanFocus] = useState(false);
  // Mirror of `cleanMode` for the global `clean-done` listener (scan/execute
  // survive Esc — toast when the panel is closed).
  const cleanModeRef = useRef(cleanMode);
  useEffect(() => {
    cleanModeRef.current = cleanMode;
  }, [cleanMode]);
  // Transcribe mode — the per-file progress of the background Whisper job in
  // the preview column. The job lives in Rust and survives Esc / overlay-hide;
  // App owns the one `transcribe-progress` subscription and hands the
  // snapshot down. The ref mirrors let event handlers read the live values.
  // Spotify — the panel shows while `spotify …` is typed (reads only); Enter
  // focuses it and bumps `spotifyRun`, which runs a control / export.
  const [spotifyFocus, setSpotifyFocus] = useState(false);
  const [spotifyRun, setSpotifyRun] = useState(0);
  // GitHub — same model: shown while typed (local cache), Enter focuses it
  // and bumps `githubRun` (refresh / export / connect).
  const [githubFocus, setGithubFocus] = useState(false);
  const [githubRun, setGithubRun] = useState(0);
  // `vorlesen` shows while typed; Enter bumps this to start / stop reading.
  const [ttsRun, setTtsRun] = useState(0);
  // `music` shows while typed (nothing runs); Enter bumps this to start the
  // setup (stage 1) — the panel handles each value once.
  const [musicRun, setMusicRun] = useState(0);
  const [transcribeMode, setTranscribeMode] = useState(false);
  const [transcribeFocus, setTranscribeFocus] = useState(false);
  const [transcribeJob, setTranscribeJob] = useState<TranscribeJob | null>(null);
  const transcribeModeRef = useRef(transcribeMode);
  const transcribeJobRef = useRef(transcribeJob);
  useEffect(() => {
    transcribeModeRef.current = transcribeMode;
    transcribeJobRef.current = transcribeJob;
  }, [transcribeMode, transcribeJob]);
  // Live dictation (`transcribe --start` / `--stop`) — a session in Rust like
  // the file job; `transcribeLive` = its panel is in the preview column.
  const [transcribeLive, setTranscribeLive] = useState(false);
  const [liveJob, setLiveJob] = useState<LiveJob | null>(null);
  const [liveStartError, setLiveStartError] = useState<string | null>(null);
  const transcribeLiveRef = useRef(transcribeLive);
  const liveJobRef = useRef(liveJob);
  useEffect(() => {
    transcribeLiveRef.current = transcribeLive;
    liveJobRef.current = liveJob;
  }, [transcribeLive, liveJob]);
  // Snitch mode — `snitch` (app blocker) / `snitch map` (world map). Enter
  // opens; the arg picks which view. macOS-only command.
  const [snitchMode, setSnitchMode] = useState<null | "apps" | "map">(null);
  const [snitchFocus, setSnitchFocus] = useState(false);
  // Shazam mode — `shazam` records ~10 s + identifies the song; `shazam
  // history` opens the recognized-songs history. null = closed.
  const [shazamMode, setShazamMode] = useState<null | "listen" | "history" | "lyrics">(null);
  const [shazamFocus, setShazamFocus] = useState(false);
  // Mirror of `shazamMode` for the global `shazam-done` listener (reads the
  // live value without re-subscribing). null = the Shazam panel is closed, so
  // a background recognition that finished should surface as a status toast.
  const shazamModeRef = useRef(shazamMode);
  useEffect(() => {
    shazamModeRef.current = shazamMode;
  }, [shazamMode]);
  // Bumped on EVERY shazam dispatch. The mounted panel reacts to this — a
  // mode change alone can't cover the click on the row matching the current
  // mode (after the panel's internal Listen⇄History toggle the prop wouldn't
  // change at all), which left the click silently ignored.
  const [shazamSignal, setShazamSignal] = useState(0);
  // 2FA management overlay state (separate from `bpmMode`/`gameMode`
  // — same fullscreen-takeover pattern but with its own polling
  // lifecycle for live TOTP codes).
  const [totpMode, setTotpMode] = useState(false);
  // Where the overlay opens: `2fa` → the list, `2fa add [issuer]` / the
  // preview's "＋ Add account" button → straight on the Add form (issuer
  // pre-filled). Consumed once at TotpOverlay mount — the overlay only
  // mounts when totpMode flips true, so no signal/key dance is needed.
  const [totpInitial, setTotpInitial] = useState<{
    tab: "list" | "add";
    issuer: string;
  }>({ tab: "list", issuer: "" });
  // Cached TOTP entries + live codes for the `otp <query>` autocomplete.
  // Polled while the popup is visible so codes stay current in the list.
  const [totpEntries, setTotpEntries] = useState<import("./lib/totp").TotpEntry[]>([]);
  const [totpCodes, setTotpCodes] = useState<Map<number, import("./lib/totp").TotpCode>>(
    new Map(),
  );
  // Filter snippets in memory (zero per-keystroke IPC round-trip and zero 2nd
  // full App.tsx re-render). Mirrors Rust `snippets::find_by_query`:
  // abbreviation prefix → title contains → body contains, limit 10.
  const matchingSnippets = useMemo((): Snippet[] => {
    const q = query.trim().toLowerCase();
    if (!q) return [];
    const LIMIT = 10;
    const prefixHits: Snippet[] = [];
    const titleHits: Snippet[] = [];
    const bodyHits: Snippet[] = [];
    for (const s of snippets) {
      if (s.abbreviation.toLowerCase().startsWith(q)) {
        prefixHits.push(s);
      } else if (s.title.toLowerCase().includes(q)) {
        titleHits.push(s);
      } else if (s.body.toLowerCase().includes(q)) {
        bodyHits.push(s);
      }
    }
    prefixHits.sort((a, b) => a.abbreviation.localeCompare(b.abbreviation));
    titleHits.sort((a, b) => a.abbreviation.localeCompare(b.abbreviation));
    return [...prefixHits, ...titleHits, ...bodyHits].slice(0, LIMIT);
  }, [query, snippets]);
  const [version, setVersion] = useState<string | undefined>(undefined);
  // Sticky banner shown when a paste fails. `"ax"` = macOS Accessibility
  // not granted (we surface it as a clear "fix this in Settings" CTA);
  // `"other"` = anything else (rare; shown as a generic "Paste failed").
  // Auto-dismisses after 8 s.
  const [pasteError, setPasteError] = useState<null | "ax" | "other">(null);
  // Same idea but for OCR — fired by the Rust hotkey handler when
  // Cmd+Shift+O fails because Screen Recording isn't granted.
  // The popup auto-shows + this flag flips → banner directs the
  // user into Settings → Permissions to fix the underlying TCC state.
  const [ocrPermissionMissing, setOcrPermissionMissing] = useState(false);
  // Same pattern again, for the text expander: the Rust hotkey handler
  // fires this when the expander hotkey is pressed but macOS Accessibility
  // isn't granted — otherwise the whole cycle silently no-ops and the
  // hotkey looks dead. We pop the popup + switch to Settings + show this
  // banner so the fix is one click away.
  const [expanderPermissionMissing, setExpanderPermissionMissing] = useState(false);
  // Finder selection (macOS only) — populated by the Ctrl+Shift+F
  // hotkey via the `finder-selection-loaded` event. When non-null,
  // the popup is in "finder-mode": Finder files take over the list
  // and `rz <W>x<H>` runs against them instead of the clipboard.
  // `null` (not `[]`) is the inactive marker — `[]` means
  // "selection loaded, but Finder had nothing selected" → we still
  // want to show the empty-state hint.
  const [finderFiles, setFinderFiles] = useState<FinderFileView[] | null>(null);
  const [finderAutomationDenied, setFinderAutomationDenied] = useState(false);
  const [pasteboardDenied, setPasteboardDenied] = useState(false);
  useEffect(() => {
    let cancelled = false;
    const probe = () => {
      void getPasteboardAccessDenied()
        .then((denied) => {
          if (!cancelled) setPasteboardDenied(denied);
        })
        .catch(() => undefined);
    };
    probe();
    let unshow: UnlistenFn | undefined;
    void listen("window-shown", probe).then((u) => {
      if (cancelled) u();
      else unshow = u;
    });
    return () => {
      cancelled = true;
      unshow?.();
    };
  }, []);
  // App launcher (v0.37.0+). Indexed list of installed apps; the
  // backend scans once at startup. We fetch the list on popup mount
  // (cheap — already in memory) and run a fuzzy match per keystroke
  // entirely client-side. No icons until the row is selected.
  const [installedApps, setInstalledApps] = useState<AppEntry[]>([]);
  useEffect(() => {
    void listApps()
      .then(setInstalledApps)
      .catch(() => undefined);
  }, []);

  // Wakelock state for the footer LED (v0.36.0+). Loaded once on
  // mount; subsequently refreshed by the `wakelock-changed` event
  // emitted by the backend after every `wakelock_set` call. No
  // polling — purely event-driven.
  // System sleep status for the footer (macOS; polls only while visible).
  const sleepStatus = useSleepStatus();
  const freeSpace = useFreeSpace();
  const finderCtx = useFinderContext();
  const { route: audioRouteState, refresh: refreshAudioRoute } = useAudioRoute();
  const audioView = useMemo(
    () => (audioRouteState ? audioRouteView(audioRouteState) : null),
    [audioRouteState],
  );
  // boom's bridge (re)starts a beat after the switch — read twice so the
  // label lands on the real target instead of "startet…".
  const refreshAudioSoon = useCallback(() => {
    refreshAudioRoute();
    window.setTimeout(refreshAudioRoute, 450);
    window.setTimeout(refreshAudioRoute, 1500);
  }, [refreshAudioRoute]);
  const [wakelockActive, setWakelockActive] = useState(false);
  // Dark wake (v0.116.0): system awake, DISPLAY free to sleep — the footer's
  // clickable ☾ toggles it. Mutually exclusive with the full wakelock (both
  // views of the same backend state; `applyWakelockStatus` splits them). The
  // ref mirrors the state for the toggle handlers (they run outside render).
  const [darkWake, setDarkWake] = useState(false);
  const darkWakeRef = useRef(false);
  const applyWakelockStatus = useCallback((st: WakelockStatus) => {
    const dark = st.on && st.mode === "dark";
    setWakelockActive(st.on && !dark);
    setDarkWake(dark);
    darkWakeRef.current = dark;
  }, []);
  // v0.39.0+: count of active timers, displayed in the footer next to
  // the wakelock LED. Refreshed by `timers-changed` + `timer-fired`
  // events the backend emits. Also fetched once on mount.
  const [activeTimerCount, setActiveTimerCount] = useState(0);
  // Timesheet tracking footer indicator — updated on mount + the
  // `track-status-changed` event the tracker emits.
  const [trackStatusState, setTrackStatusState] = useState<{
    active: boolean;
    paused: boolean;
  }>({
    active: false,
    paused: false,
  });
  // Brief banner when a timer fires (4 s dwell) — separate from the
  // OS-native macOS notification so the user gets feedback even if
  // the popup is open at fire time.
  // An OBJECT, not the bare label: two timers with the same label ("Timer
  // done") would otherwise set an identical string, the 4 s effect would not
  // restart, and the second banner vanished after the first one's remainder.
  const [timerFired, setTimerFired] = useState<{ label: string } | null>(null);
  const timerFiredLabel = timerFired?.label ?? null;
  // pwgen mode toggle (v0.40.0+). Persists across keystrokes so the
  // user can type `pwgen 16`, click `dict` once in the preview pane,
  // then re-type lengths without losing the mode. Re-generation is
  // driven by query + mode + a `pwgenSeed` bump that activates on
  // mode-switch and on Enter (for explicit re-rolls).
  const [pwgenMode, setPwgenMode] = useState<PwgenMode>("all");
  const [pwgenSeed, setPwgenSeed] = useState(0);
  // User-edited password (v0.65.0). Keyed by the generation it belongs to
  // (seed/query/mode) so any regenerate / mode-switch / length-change
  // automatically discards a stale edit — no manual clearing needed.
  const [pwgenEdit, setPwgenEdit] = useState<{
    seed: number;
    query: string;
    mode: PwgenMode;
    value: string;
  } | null>(null);
  // True while the password field has focus — disables the global keyboard
  // nav so typing edits the password instead of moving the selection.
  const [pwgenEditing, setPwgenEditing] = useState(false);
  // Editing the selected snippet inline in the preview column (v0.84.265).
  // Holds the snippet id so a selection change can't leave a stale editor open.
  const [snippetEditingId, setSnippetEditingId] = useState<number | null>(null);
  const [snippetPrefill, setSnippetPrefill] = useState<{ body: string; nonce: number } | null>(null);
  const searchRef = useRef<HTMLInputElement>(null);
  const shellRef = useRef<HTMLDivElement>(null);
  // Configured CRT power-on duration (Settings → Appearance → Popup animation;
  // 0 = off). Held in a REF, not state: `playCrtOn` runs synchronously inside
  // the `window-shown` handler, so the value must be readable without a render
  // and without an await. Seeded from the setting on mount and kept fresh by
  // the `crt-animation-changed` event (see below).
  const crtMsRef = useRef(CRT_ON_MS);

  // Animation stage (v0.163.0): with the effective stage below "full", the CRT
  // power-on/off is skipped entirely — `playCrtOn/Off` treat ms <= 0 as the
  // instant settle path and `primeCrtHidden` skips priming. Read via the
  // motion-stage singleton (never IPC) for the same reason as crtMsRef: the
  // open animation starts synchronously inside the window-shown handler.
  const effectiveCrtMs = () =>
    currentAnimationStage() === "full" ? crtMsRef.current : 0;

  // Dismiss = the reverse of the summon (§ signature transition): play the CRT
  // TV power-OFF on the shell, *then* hide the OS window — so closing mirrors
  // the power-on instead of snapping out. Under reduced motion / no WAAPI,
  // `playCrtOff` resolves instantly, so there's no added dismiss latency. (The
  // Rust focus-loss path hides without this on purpose — clicking away should
  // be immediate.) All `hidePopup()` callers route through here.
  // Hide-race hardening (v0.88.1): Esc key-repeat / fast close-reopen used to
  // leave STALE hide calls in flight — each awaits the 130 ms exit animation
  // before the IPC, so a straggler could fire AFTER the popup was re-shown and
  // close the fresh popup instantly. Guards: one hide in flight at a time, and
  // a show-generation check after the animation — re-shown meanwhile → the
  // stale hide is dropped. The animation await is capped at 200 ms so a hung
  // `finished` promise can never block hiding.
  const showGenRef = useRef(0);
  // True while the shell sits in the CRT-hidden state (primed dot / finished
  // power-off) — i.e. the content is INVISIBLE even if the window is shown.
  const crtHiddenRef = useRef(false);
  const hidingRef = useRef(false);
  const hidePopup = useCallback(async () => {
    if (hidingRef.current) return;
    hidingRef.current = true;
    const gen = showGenRef.current;
    try {
      const offMs = crtOffMs(effectiveCrtMs());
      await Promise.race([
        playCrtOff(shellRef.current, offMs),
        // Cap the await at the CRT power-off duration + margin so a hung
        // `finished` can't block hiding; the show-generation guard below drops
        // a straggler if the popup was re-shown meanwhile.
        new Promise((r) => window.setTimeout(r, offMs + 90)),
      ]);
      if (showGenRef.current !== gen) return; // re-shown → stale hide, drop it
      crtHiddenRef.current = true;
      try {
        await hidePopupRaw();
      } catch (e) {
        // The window is still on screen but its content just powered off —
        // an invisible always-on-top window. Bring the content back.
        console.error("hide_popup failed", e);
        crtHiddenRef.current = false;
        playCrtOn(shellRef.current, effectiveCrtMs());
      }
    } finally {
      hidingRef.current = false;
    }
  }, []);

  // Pulled once via the custom `app_version` command (NOT the core:app plugin —
  // see the Rust doc comment: that route can be silently ACL-rejected).
  // Failure (e.g. browser dev preview without Tauri context) is silent —
  // the footer just hides the version chip.
  useEffect(() => {
    appVersion()
      .then(setVersion)
      .catch(() => undefined);
  }, []);

  // Pre-warm the shared audio context shortly after startup (popup window is
  // created hidden at launch, so this runs at a harmless moment). Without it
  // the context + its output unit spun up lazily on the FIRST bpm/disco start
  // — a CoreAudio device reconfiguration right while the user was listening
  // to music, which through the boom bridge audibly stuttered the playback.
  // Delayed a beat so it never competes with startup work. **Gated on boom
  // being enabled (v0.84.240):** the ring-drain the warm context protects
  // against only exists through boom's bridge — and a permanently running
  // silent output unit makes coreaudiod hold a PreventUserIdleSystemSleep
  // assertion (the Mac never idle-sleeps → overnight battery drain). Without
  // boom the context stays lazy, like pre-v0.84.238.
  useEffect(() => {
    const id = window.setTimeout(() => {
      void getBoomConfig()
        .then((cfg) => {
          if (!cfg.enabled) return;
          return import("./lib/warm-audio").then((m) => m.prewarmAudio());
        })
        .catch(() => undefined);
    }, 2000);
    return () => window.clearTimeout(id);
  }, []);

  // boom's idle gate (Rust) parks/wakes the warm context alongside its own
  // bridge: a suspended context releases the webview's sleep assertion AND
  // frees boom Audio of our own silent client so the gate's no-other-clients
  // probe can pass. `suspendWarmIfIdle` refuses while a mic is live (bpm/disco
  // running), which makes boom's probe fail and its bridge keep running.
  useEffect(() => {
    let cancelled = false;
    const unlistens: UnlistenFn[] = [];
    const hook = (event: string, run: (m: typeof import("./lib/warm-audio")) => void) => {
      void listen(event, () => {
        void import("./lib/warm-audio").then(run);
      }).then((u) => {
        if (cancelled) u();
        else unlistens.push(u);
      });
    };
    hook("warm-audio-suspend", (m) => m.suspendWarmIfIdle());
    hook("warm-audio-resume", (m) => m.resumeWarm());
    return () => {
      cancelled = true;
      unlistens.forEach((u) => u());
    };
  }, []);

  // Apply the persisted theme preference as early as possible. The
  // popup window is created hidden and only shown on the hotkey, so
  // this IPC round-trip finishes long before the user sees anything —
  // no flash-of-wrong-theme. If the IPC fails (dev preview), the CSS
  // baseline (no data-theme attr → follow OS) is a sane fallback.
  useEffect(() => {
    getThemePreference()
      .then((t) => applyTheme(normaliseTheme(t)))
      .catch(() => undefined);
    getHighlightColors()
      .then((c) => applyHighlightColors(c))
      .catch(() => undefined);
  }, []);

  // Device sync brought settings from another Mac: re-read the theme and
  // rebuild an open Settings tab so it shows the new values. Language, CRT
  // and animation stage arrive through their own events from Rust.
  const [settingsRev, setSettingsRev] = useState(0);
  useTauriEvent<string[]>("settings-synced", () => {
    getThemePreference()
      .then((t) => applyTheme(normaliseTheme(t)))
      .catch(() => undefined);
    getHighlightColors()
      .then((c) => applyHighlightColors(c))
      .catch(() => undefined);
    setSettingsRev((n) => n + 1);
  });

  const loadAutomations = useCallback(() => {
    invoke<{ list: import("./lib/automation").Automation[] }>("automation_list")
      .then((v) => setAutomations(v.list))
      .catch(() => undefined);
  }, []);
  useEffect(() => loadAutomations(), [loadAutomations]);
  useTauriEvent("automation-changed", () => loadAutomations());

  // Auto-dismiss the paste-failure banner.
  useEffect(() => {
    if (!pasteError) return;
    const id = window.setTimeout(() => setPasteError(null), 8000);
    return () => window.clearTimeout(id);
  }, [pasteError]);

  const localFilteredClips = useFuzzySearch(entries, query);
  // Full-DB search fallback beyond the 1,000-row in-memory window: when the
  // user has >1,000 stored clips and types a query, fetch matching older rows
  // asynchronously and merge them after the instant local matches.
  const [olderMatches, setOlderMatches] = useState<ClipEntry[]>([]);
  useEffect(() => {
    const q = query.trim();
    if (entries.length < 1000 || q.length < 2) {
      setOlderMatches((prev) => (prev.length === 0 ? prev : []));
      return;
    }
    let cancelled = false;
    const timer = window.setTimeout(() => {
      void searchHistory(q, 200)
        .then((rows) => {
          if (!cancelled) setOlderMatches(rows);
        })
        .catch(() => undefined);
    }, 180);
    return () => {
      cancelled = true;
      window.clearTimeout(timer);
    };
  }, [entries.length, query]);
  const filteredClips = useMemo(() => {
    if (olderMatches.length === 0) return localFilteredClips;
    const seen = new Set(localFilteredClips.map((c) => c.id));
    const extras = olderMatches.filter((c) => !seen.has(c.id));
    return extras.length === 0 ? localFilteredClips : [...localFilteredClips, ...extras];
  }, [localFilteredClips, olderMatches]);

  // Pinned-only view: a toggle in the history toolbar collapses the list to
  // just the pinned clips (★). While on, the whole custom-command/snippet/
  // launcher stack is suppressed — it's a pure "my pinned clips" browser (the
  // query still filters within them). `pinnedCount` (total pins, query-
  // independent) drives the toolbar badge.
  const [pinnedOnly, setPinnedOnly] = useState(false);
  const pinnedCount = useMemo(
    () => entries.reduce((n, e) => (e.pinned ? n + 1 : n), 0),
    [entries],
  );
  const togglePinnedOnly = useCallback(() => {
    setPinnedOnly((v) => !v);
    setSelected(0);
  }, []);

  // Game easter eggs: the instant the query is exactly a magic word,
  // transform the popup into that game. No Enter needed — finishing
  // the word IS the trigger (the words are unmistakable, no false
  // positives). Hidden from autocomplete entirely (see commands.ts).
  useEffect(() => {
    if (isGetShakyTrigger(query)) {
      setGameMode("pong");
      return;
    }
    const snake = rockTheBoxMode(query);
    if (snake) {
      setGameMode(snake === "wrap" ? "snake-wrap" : "snake-classic");
      return;
    }
    if (isSpaceInvadersTrigger(query)) {
      setGameMode("space");
      return;
    }
    if (isFlappyTrigger(query)) setGameMode("flappy");
  }, [query]);

  // Inline calculator: when the query parses as a math expression with at
  // least one operator/function/constant, surface the result as the top
  // list item (Alfred-style).
  const calcResult = useMemo(() => tryEvaluate(query), [query]);
  // Inline unit / number-base / epoch converter — renders as a calc row too.
  // Only consulted when the calculator itself didn't match (they're mutually
  // exclusive in practice: `5 km in mi` has no operator, `2+2` has no unit).
  const convertResult = useMemo(
    () => (calcResult ? null : tryConvert(query)),
    [query, calcResult],
  );
  // Inline hex-color preview: same idea — when the query parses as a
  // hex color (#RGB, #RGBA, RRGGBB, RRGGBBAA, …) prepend a color row.
  // Calc and color are mutually exclusive in practice (a math expression
  // can't also be a valid hex literal because of operator characters).
  const colorResult = useMemo(() => tryParseColor(query), [query]);

  // Power-command palette: parse the query into either a complete
  // command (runnable on Enter) or autocomplete suggestions.
  // Gate commands by OS: a command whose backend doesn't exist on this
  // platform (e.g. `freeze` off macOS) is dropped here so it never surfaces as
  // a runnable row or a suggestion — the user can't trigger a guaranteed
  // failure. On macOS every command is available, so this is a no-op there.
  const parsedCommand: ParsedCommand | null = useMemo(() => {
    const parsed = parseCommand(query);
    return parsed && isCommandAvailable(parsed.spec) ? parsed : null;
  }, [query]);
  const commandSuggestionList = useMemo(
    () => commandSuggestions(query).filter((c) => isCommandAvailable(c)),
    [query],
  );

  // ── Live translation preview (v0.93.0) ────────────────────────────────────
  // When a `tr*` command is being typed, fetch the translation in the
  // background (debounced + cached) and show it in the preview — no need to
  // press Enter. Enter copies the translation to the clipboard; Shift+Enter
  // opens Google Translate in the browser. A failed fetch (timeout/rate-limit/
  // network) leaves Shift+Enter as the browser fallback. Backed by
  // `translate_text` (Google gtx → MyMemory, both keyless).
  type LiveTranslation =
    | { status: "loading" }
    | { status: "ok"; text: string; provider: string; detectedSource: string }
    | { status: "error" };
  const [liveTranslation, setLiveTranslation] = useState<LiveTranslation | null>(null);

  // Configured CRT duration (v0.113.0). Seeded once on mount and refreshed by
  // the backend event, NOT re-read per open: the value is consumed
  // synchronously by `playCrtOn`, so an in-flight read at animation time would
  // simply arrive too late. The only writer is the Settings tab in this very
  // webview, and it emits `crt-animation-changed` — so the ref is always
  // current by the time the popup is shown again.
  useEffect(() => {
    void getCrtAnimation()
      .then((c) => {
        crtMsRef.current = c.ms;
      })
      .catch(() => undefined);
  }, []);
  useTauriEvent<number>("crt-animation-changed", (e) => {
    if (typeof e.payload === "number") crtMsRef.current = e.payload;
  });

  // Lineage rails in the history list (v0.93.1). Re-read whenever the History
  // tab comes back into view — the only place the setting can be changed is the
  // Settings tab, so returning here is exactly when a fresh value is needed
  // (no event plumbing, and it can't go stale).
  const [lineageHighlight, setLineageHighlight] = useState(true);
  useEffect(() => {
    if (activeTab !== "history") return;
    void getLineageHighlight().then(setLineageHighlight).catch(() => undefined);
  }, [activeTab]);
  const translateCacheRef = useRef<
    Lru<string, { text: string; provider: string; detectedSource: string }>
  >(new Lru(100));
  const translateSeqRef = useRef(0);
  // The active translate request as a stable signature (kind + arg), null when
  // the current input isn't a translate command.
  const translateReq = useMemo(() => {
    const cmd = parsedCommand;
    if (!cmd || !isTranslateKind(cmd.spec.kind)) return null;
    const pair = TRANSLATE_LANGS[cmd.spec.kind];
    if (!pair) return null;
    const text = cmd.arg;
    if (!text.trim()) return null;
    return { sl: pair.sl, tl: pair.tl, text };
  }, [parsedCommand]);
  const translateKey = translateReq
    ? `${translateReq.sl}|${translateReq.tl}|${translateReq.text}`
    : null;
  useEffect(() => {
    // Bump the sequence in EVERY branch: an in-flight fetch for an older text
    // must not land after the input moved on to a cached text or away from
    // `tr` entirely — only bumping on the fetch path let a slow response
    // overwrite the preview (and Enter then copied the wrong translation).
    const seq = ++translateSeqRef.current;
    if (!translateReq || translateKey === null) {
      setLiveTranslation(null);
      return;
    }
    // Cache hit → show instantly (identical repeated queries never re-fetch).
    const cached = translateCacheRef.current.get(translateKey);
    if (cached) {
      setLiveTranslation({ status: "ok", ...cached });
      return;
    }
    setLiveTranslation({ status: "loading" });
    const timer = window.setTimeout(() => {
      translateText(translateReq.text, translateReq.sl, translateReq.tl)
        .then((r) => {
          if (seq !== translateSeqRef.current) return; // a newer query superseded this
          const entry = { text: r.text, provider: r.provider, detectedSource: r.detected_source };
          translateCacheRef.current.set(translateKey, entry);
          setLiveTranslation({ status: "ok", ...entry });
        })
        .catch(() => {
          if (seq === translateSeqRef.current) setLiveTranslation({ status: "error" });
        });
    }, 350);
    return () => window.clearTimeout(timer);
    // translateReq is derived from translateKey; depend on the stable key only.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [translateKey]);

  // ── Inline help (`?`): render command docs in the preview column ──────
  // `commandHelp` (which pulls the 172 KB `commandDocs` registry) is loaded
  // lazily on the first `?`-shaped query so popup startup skips parsing it.
  const [helpMod, setHelpMod] = useState<typeof import("./lib/commandHelp") | null>(null);
  const maybeHelp = useMemo(() => looksLikeHelpQuery(query), [query]);
  useEffect(() => {
    if (!maybeHelp || helpMod) return;
    let cancelled = false;
    void import("./lib/commandHelp")
      .then((m) => {
        if (!cancelled) setHelpMod(m);
      })
      .catch(() => undefined);
    return () => {
      cancelled = true;
    };
  }, [maybeHelp, helpMod]);
  const helpTarget: HelpTarget | null = useMemo(
    () => (maybeHelp && helpMod ? helpMod.parseHelpQuery(query) : null),
    [maybeHelp, helpMod, query],
  );
  // `?`-index rows for the LEFT list: every documented command (optionally
  // full-text-filtered via `? <term>`), navigable with ↑/↓ — the preview
  // renders the selected row's full doc live (keyboard-first help, v0.87.2).
  const helpEntries: ListEntry[] = useMemo(() => {
    if (helpTarget?.kind !== "index" || !helpMod) return [];
    return helpMod.searchDocs(helpTarget.filter).map((d) => ({
      kind: "help",
      data: { command: d.command, tagline: d.tagline, category: d.category },
    }));
  }, [helpTarget, helpMod]);

  // ── Kill-mode: live process picker ──────────────────────────────────
  // When the parsed command is `kill`, we override the whole combined
  // list with the process picker — the user is clearly in destructive
  // mode and showing clipboard history would just be noise. The picker
  // fetches the live process snapshot on every refresh; cached for the
  // current query.
  const isKillMode = parsedCommand?.spec.kind === "kill";
  const killArgs = useMemo(
    () => (isKillMode ? parseKillArg(parsedCommand!.arg) : null),
    [isKillMode, parsedCommand],
  );
  const [processSnapshot, setProcessSnapshot] = useState<ProcessInfo[]>([]);
  useEffect(() => {
    if (!isKillMode) {
      setProcessSnapshot([]);
      return;
    }
    let cancelled = false;
    listProcesses()
      .then((procs) => {
        if (!cancelled) setProcessSnapshot(procs);
      })
      .catch((e) => {
        console.error("list_processes failed", e);
        if (!cancelled) setProcessSnapshot([]);
      });
    return () => {
      cancelled = true;
    };
    // Re-fetch only when entering/leaving kill mode or when the pattern
    // changes meaningfully — the snapshot is small (~200 processes) and
    // cheap to refresh, but no point hammering it on every keypress.
  }, [isKillMode]);

  const killTargetEntries: ListEntry[] = useMemo(() => {
    if (!isKillMode || !killArgs) return [];
    // Cap at KILL_LIST_CAP — anything more is noise; refine the pattern.
    return filterKillProcesses(processSnapshot, killArgs.pattern)
      .slice(0, KILL_LIST_CAP)
      .map(
        (p): ListEntry => ({
          kind: "kill-target",
          data: {
            pid: p.pid,
            name: p.name,
            memory_mb: p.memory_mb,
            exe: p.exe,
            force: killArgs.force,
          },
        }),
      );
  }, [isKillMode, killArgs, processSnapshot]);

  // Meme mode — `meme [query]` takes over the list with the meme library,
  // fuzzy-filtered by the query. The library is fetched once on entering the
  // mode (a recursive folder scan; cheap but no point per-keystroke). The
  // selected row previews (animated) on the right; Enter copies the file.
  const isMemeMode = parsedCommand?.spec.kind === "meme";
  const memeArg = isMemeMode ? parsedCommand!.arg : "";
  const [memeLibrary, setMemeLibrary] = useState<MemeEntry[]>([]);
  useEffect(() => {
    if (!isMemeMode) {
      setMemeLibrary([]);
      return;
    }
    let cancelled = false;
    listMemes()
      .then((m) => {
        if (!cancelled) setMemeLibrary(m);
      })
      .catch((e) => {
        console.error("list_memes failed", e);
        if (!cancelled) setMemeLibrary([]);
      });
    return () => {
      cancelled = true;
    };
  }, [isMemeMode]);

  const memeEntries: ListEntry[] = useMemo(() => {
    if (!isMemeMode) return [];
    return matchMemes(memeArg, memeLibrary).map(
      (m): ListEntry => ({ kind: "meme", data: m }),
    );
  }, [isMemeMode, memeArg, memeLibrary]);

  // ── Clown-mode: whole-list style gallery (like meme/figlet) ──────────
  // `clown <text>` lists every style with a live sample; bare `clown` falls
  // back to the CLIPBOARD so long text doesn't have to be retyped. The
  // transforms are pure + deterministic, so the list is stable while typing.
  const isClownMode = parsedCommand?.spec.kind === "clown";
  const clownParsed = useMemo(
    () => parseClownArg(isClownMode ? (parsedCommand?.arg ?? "") : ""),
    [isClownMode, parsedCommand],
  );
  const [clownClipboard, setClownClipboard] = useState("");
  useEffect(() => {
    // Only read the clipboard when there's no text to work with — never
    // pre-emptively, and never while the user is typing an argument.
    if (!isClownMode || clownParsed.text !== "") {
      setClownClipboard("");
      return;
    }
    let cancelled = false;
    import("@tauri-apps/plugin-clipboard-manager")
      .then(({ readText }) => readText())
      .then((t) => {
        if (!cancelled) setClownClipboard((t ?? "").trim());
      })
      .catch(() => {
        if (!cancelled) setClownClipboard("");
      });
    return () => {
      cancelled = true;
    };
  }, [isClownMode, clownParsed.text]);

  const clownText = clownParsed.text || clownClipboard;
  const clownEntries: ListEntry[] = useMemo(() => {
    if (!isClownMode || clownText === "") return [];
    const all = clownAll(clownText).map(
      ({ style, output }): ListEntry => ({
        kind: "clown",
        data: { key: style.key, name: style.name, hint: style.hint, output },
      }),
    );
    // `clown hi @leet` floats that style to the top (figlet's @font model).
    const sel = clownParsed.style;
    if (!sel) return all;
    const idx = all.findIndex((e) => e.kind === "clown" && e.data.key === sel);
    return idx <= 0 ? all : [all[idx], ...all.slice(0, idx), ...all.slice(idx + 1)];
  }, [isClownMode, clownText, clownParsed.style]);

  // ── Figlet-mode: whole-list font gallery (like meme/kill) ────────────
  // The left list becomes font rows (each a live sample of the text); the big
  // banner of the selected font renders in the preview. Enter copies it.
  const isFigletMode = parsedCommand?.spec.kind === "figlet";
  const figletArg = isFigletMode ? parsedCommand!.arg : "";
  const figletParsed = useMemo(() => parseFigletCommand(figletArg), [figletArg]);

  const [figletFontList, setFigletFontList] = useState<FigletFontMeta[]>([]);
  const [figletDefaults, setFigletDefaults] = useState<FigletDefaults | null>(null);
  // Load the catalogue + defaults on first entry into figlet mode; refresh on
  // the defaults-changed event (Settings → Figlet).
  useEffect(() => {
    if (!isFigletMode || figletFontList.length > 0) return;
    void figletFonts().then(setFigletFontList).catch(() => undefined);
    void figletGetDefaults().then(setFigletDefaults).catch(() => undefined);
  }, [isFigletMode, figletFontList.length]);
  useEffect(() => {
    let cancelled = false;
    let unlisten: UnlistenFn | undefined;
    void listen("figlet-defaults-changed", () => {
      void figletFonts().then(setFigletFontList).catch(() => undefined);
      void figletGetDefaults().then(setFigletDefaults).catch(() => undefined);
    }).then((u) => {
      if (cancelled) u();
      else unlisten = u;
    });
    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, []);

  // Effective render opts = defaults ← command --flags ← chip overrides.
  const [figletOptsOverride, setFigletOptsOverride] = useState<Partial<FigletOpts>>({});
  const figletOpts: FigletOpts = useMemo(() => {
    const base: FigletOpts = figletDefaults
      ? optsFromDefaults(figletDefaults)
      : { width: 80, align: "left", trim: true, comment: "none", boxed: false };
    return { ...base, ...figletParsed.opts, ...figletOptsOverride };
  }, [figletDefaults, figletParsed.opts, figletOptsOverride]);
  useEffect(() => {
    if (!isFigletMode) setFigletOptsOverride({});
  }, [isFigletMode]);

  // Ordered gallery: pinned→popular→rest (or fuzzy matches for a @font query);
  // the default font floats to the top when there's no query. Capped for perf.
  const figletOrderedFonts = useMemo(() => {
    const ordered = galleryFonts(figletParsed.fontQuery, figletFontList);
    if (!figletParsed.fontQuery && figletDefaults) {
      const i = ordered.findIndex((f) => f.name === figletDefaults.font);
      if (i > 0) {
        const [d] = ordered.splice(i, 1);
        ordered.unshift(d);
      }
    }
    return ordered.slice(0, FIGLET_MAX_ROWS);
  }, [figletParsed.fontQuery, figletFontList, figletDefaults]);

  // Batched, debounced gallery samples for the visible fonts (cached per text).
  // Long text → name-only rows (the big preview still renders the selection).
  const [figletSamples, setFigletSamples] = useState<Map<string, string>>(new Map());
  useEffect(() => {
    if (!isFigletMode) return;
    const text = figletParsed.text;
    if (!text.trim() || text.length > FIGLET_SAMPLE_TEXT_CAP) {
      setFigletSamples(new Map());
      return;
    }
    const names = figletOrderedFonts.map((f) => f.name);
    if (names.length === 0) return;
    let alive = true;
    const t = window.setTimeout(() => {
      figletGallery(text, names, 3, 44)
        .then((samples) => {
          if (!alive) return;
          const m = new Map<string, string>();
          for (const s of samples) m.set(s.font, s.sample);
          setFigletSamples(m);
        })
        .catch(() => undefined);
    }, 120);
    return () => {
      alive = false;
      window.clearTimeout(t);
    };
  }, [isFigletMode, figletParsed.text, figletOrderedFonts]);

  const figletEntries: ListEntry[] = useMemo(() => {
    if (!isFigletMode) return [];
    return figletOrderedFonts.map(
      (f): ListEntry => ({
        kind: "figlet-font",
        data: { ...f, sample: figletSamples.get(f.name) ?? "" },
      }),
    );
  }, [isFigletMode, figletOrderedFonts, figletSamples]);

  // Leave brightness mode automatically once the query is no longer the
  // `brightness` command (e.g. the user cleared / retyped the search field).
  const isBrightnessCmd = parsedCommand?.spec.kind === "brightness";
  useEffect(() => {
    // Show-while-fully-typed (v0.130.0): the complete keyword already
    // renders the panel in the preview; Enter only hands it keyboard focus.
    if (isBrightnessCmd && !brightnessMode) {
      setBrightnessMode(true);
    } else if (!isBrightnessCmd && brightnessMode) {
      setBrightnessMode(false);
      setBrightnessFocus(false);
    }
  }, [isBrightnessCmd, brightnessMode]);

  // Same auto-exit for sound mode.
  const isSoundCmd = parsedCommand?.spec.kind === "sound";
  useEffect(() => {
    // Show the audio panel in the preview *directly* when `sound`/`audio` is
    // typed (no Enter needed to see it); Enter only hands it keyboard focus.
    if (isSoundCmd && !soundMode) {
      setSoundMode(true);
    } else if (!isSoundCmd && soundMode) {
      setSoundMode(false);
      setSoundFocus(false);
    }
  }, [isSoundCmd, soundMode]);

  // Same show-while-typing for the alias builder (pure UI — no side effects
  // until a button is pressed); Enter only hands it keyboard focus.
  const isAliasCmd = parsedCommand?.spec.kind === "alias";
  // The benchmark preview is pure UI — it lists what WOULD run and measures
  // nothing until the start button is pressed. Enter only hands over focus.
  const isBenchCmd = parsedCommand?.spec.kind === "benchmark";
  useEffect(() => {
    if (isBenchCmd && !benchMode) {
      setBenchMode(true);
    } else if (!isBenchCmd && benchMode) {
      setBenchMode(false);
      setBenchFocus(false);
    }
  }, [isBenchCmd, benchMode]);
  useEffect(() => {
    if (isAliasCmd && !aliasMode) {
      setAliasMode(true);
    } else if (!isAliasCmd && aliasMode) {
      setAliasMode(false);
      setAliasFocus(false);
    }
  }, [isAliasCmd, aliasMode]);

  // Same auto-exit for hue mode.
  const isHueCmd = parsedCommand?.spec.kind === "hue";
  useEffect(() => {
    // Show-while-fully-typed (v0.130.0): the complete keyword already
    // renders the panel in the preview; Enter only hands it keyboard focus.
    if (isHueCmd && !hueMode) {
      setHueMode(true);
    } else if (!isHueCmd && hueMode) {
      setHueMode(false);
      setHueFocus(false);
    }
  }, [isHueCmd, hueMode]);

  const isNospeakerCmd = parsedCommand?.spec.kind === "nospeaker";
  useEffect(() => {
    if (isNospeakerCmd && !nospeakerMode) {
      setNospeakerMode(true);
    } else if (!isNospeakerCmd && nospeakerMode) {
      setNospeakerMode(false);
      setNospeakerFocus(false);
    }
  }, [isNospeakerCmd, nospeakerMode]);

  const isTrimCmd = parsedCommand?.spec.kind === "trim";
  useEffect(() => {
    if (isTrimCmd && !trimMode) {
      setTrimMode(true);
    } else if (!isTrimCmd && trimMode) {
      setTrimMode(false);
      setTrimFocus(false);
    }
  }, [isTrimCmd, trimMode]);

  // Same auto-exit for stats mode.
  const isStatsCmd = parsedCommand?.spec.kind === "stats";
  useEffect(() => {
    // Show-while-fully-typed (v0.130.0): the complete keyword already
    // renders the panel in the preview; Enter only hands it keyboard focus.
    if (isStatsCmd && !statsMode) {
      setStatsMode(true);
    } else if (!isStatsCmd && statsMode) {
      setStatsMode(false);
      setStatsFocus(false);
    }
  }, [isStatsCmd, statsMode]);

  const isGesturesCmd = parsedCommand?.spec.kind === "gestures";
  useEffect(() => {
    if (isGesturesCmd && !gesturesMode) {
      setGesturesMode(true);
    } else if (!isGesturesCmd && gesturesMode) {
      setGesturesMode(false);
      setGesturesStart(null);
    }
  }, [isGesturesCmd, gesturesMode]);

  const isLumenCmd = parsedCommand?.spec.kind === "lumen";
  useEffect(() => {
    if (isLumenCmd && !lumenMode) {
      setLumenMode(true);
    } else if (!isLumenCmd && lumenMode) {
      setLumenMode(false);
    }
  }, [isLumenCmd, lumenMode]);

  // Same auto-exit for iris mode (the panel, not the monitoring — that keeps
  // running in the background on purpose).
  const isIrisCmd = parsedCommand?.spec.kind === "iris";
  useEffect(() => {
    if (!isIrisCmd && irisMode) {
      setIrisMode(false);
    }
  }, [isIrisCmd, irisMode]);

  // The number typed in the search bar drives the session LIVE (debounced):
  // `iris 50` arms the moment you stop typing — no Enter (v0.102.4, explicit
  // request; supersedes the earlier "typing never opens the mic" rule for the
  // number-carrying form) — and editing 50 → 55 retunes the running session,
  // so the meter's threshold marker follows what you type.
  //
  // Deliberately asymmetric: only a VALID POSITIVE NUMBER acts live. A bare
  // `iris`, `iris 0` or garbage never live-arm and never live-disarm — the
  // transient states while editing a number (`iris 5`, an empty arg) must not
  // kill the session, and a bare `iris` that auto-armed would make the Enter
  // toggle unusable (typing it would instantly re-arm). Disarming stays on
  // Enter. The 350 ms debounce also keeps the transient `iris 5` of a fast
  // "50" from ever being applied.
  const irisArg = isIrisCmd ? (parsedCommand?.arg ?? "") : "";
  useEffect(() => {
    if (!isIrisCmd) return;
    const a = parseIrisArg(irisArg);
    const t = setTimeout(() => {
      if (a.kind === "on") {
        if (irisActive) {
          void irisSetThreshold(a.threshold).catch(() => undefined);
        } else {
          irisStart(a.threshold)
            .then(() => {
              setIrisActive(true);
              setIrisMode(true);
            })
            .catch(() => undefined);
        }
      } else if (irisActive) {
        // Deleting the number down to a bare `iris` (or typing `iris 0`)
        // disarms LIVE too (v0.102.6, explicit request — supersedes the
        // v0.102.4 asymmetry that reserved disarm for Enter). Quietly: no
        // toast, no popup-hide — the user is mid-typing. The 350 ms debounce
        // still keeps a fast "select number, type new number" edit from
        // bouncing through a disarm. After a live-disarm the row label flips
        // to "scharfschalten", so an Enter re-arming is announced, not a trap.
        irisStop()
          .then(() => {
            setIrisActive(false);
            setIrisMode(false);
          })
          .catch(() => undefined);
      }
    }, 350);
    return () => clearTimeout(t);
  }, [isIrisCmd, irisActive, irisArg]);

  // Keep the armed/disarmed flag honest so the command row can say which way
  // Enter will flip. Re-read whenever the `iris` command comes into view.
  useEffect(() => {
    if (!isIrisCmd) return;
    let alive = true;
    irisStatus()
      .then((st) => {
        if (!alive) return;
        setIrisActive(!!st?.active);
        // A session armed earlier (even before this popup opened) shows its
        // live meter as soon as `iris` is typed — no mic side-effect, the
        // capture is already running.
        if (st?.active) setIrisMode(true);
      })
      .catch(() => {});
    return () => {
      alive = false;
    };
  }, [isIrisCmd]);

  // Same auto-exit for boom mode.
  const isBoomCmd = parsedCommand?.spec.kind === "boom";
  useEffect(() => {
    // Show-while-fully-typed (v0.130.0): the complete keyword already
    // renders the panel in the preview; Enter only hands it keyboard focus.
    if (isBoomCmd && !boomMode) {
      setBoomMode(true);
    } else if (!isBoomCmd && boomMode) {
      setBoomMode(false);
      setBoomFocus(false);
    }
  }, [isBoomCmd, boomMode]);

  // Same auto-exit for uptime mode.
  const isUptimeCmd = parsedCommand?.spec.kind === "uptime";
  useEffect(() => {
    // Show-while-fully-typed (v0.130.0): the complete keyword already
    // renders the panel in the preview; Enter only hands it keyboard focus.
    if (isUptimeCmd && !uptimeMode) {
      setUptimeMode(true);
    } else if (!isUptimeCmd && uptimeMode) {
      setUptimeMode(false);
      setUptimeFocus(false);
    }
  }, [isUptimeCmd, uptimeMode]);

  // Weather shows while fully typed (v0.130.0) — ONE debounced fetch for the
  // complete keyword is fine; the city arg drives the panel's refetch, and
  // the city autocomplete rows keep working until Enter hands focus over.
  const isWeatherCmd = parsedCommand?.spec.kind === "weather";
  useEffect(() => {
    if (isWeatherCmd && !weatherMode) {
      setWeatherMode(true);
    } else if (!isWeatherCmd && weatherMode) {
      setWeatherMode(false);
      setWeatherFocus(false);
    }
  }, [isWeatherCmd, weatherMode]);
  const isIpCmd = parsedCommand?.spec.kind === "ip";
  useEffect(() => {
    if (isIpCmd && !ipMode) setIpMode(true);
    else if (!isIpCmd && ipMode) {
      setIpMode(false);
      setIpFocus(false);
    }
  }, [isIpCmd, ipMode]);
  const isLocCmd = parsedCommand?.spec.kind === "loc";
  useEffect(() => {
    if (!isLocCmd && locMode) {
      setLocMode(false);
      setLocFocus(false);
    }
  }, [isLocCmd, locMode]);
  const isPagespeedCmd = parsedCommand?.spec.kind === "pagespeed";
  useEffect(() => {
    if (!isPagespeedCmd && pagespeedMode) {
      setPagespeedMode(false);
      setPagespeedFocus(false);
    }
  }, [isPagespeedCmd, pagespeedMode]);
  const isNosleepCmd = parsedCommand?.spec.kind === "nosleep";
  // Show-while-fully-typed — but ONLY the bare form: the panel acts on an
  // `on`/`off` arg immediately (admin prompt!), so those stay Enter-only.
  const nosleepBare = isNosleepCmd && (parsedCommand?.arg ?? "").trim() === "";
  useEffect(() => {
    if (nosleepBare && !nosleepMode) {
      setNosleepMode(true);
    } else if (!isNosleepCmd && nosleepMode) {
      setNosleepMode(false);
      setNosleepFocus(false);
    }
  }, [nosleepBare, isNosleepCmd, nosleepMode]);
  const isRepoCmd =
    parsedCommand?.spec.kind === "repo" || parsedCommand?.spec.kind === "repo-export";
  useEffect(() => {
    if (!isRepoCmd && repoMode) {
      setRepoMode(false);
      setRepoFocus(false);
    }
  }, [isRepoCmd, repoMode]);
  const isRickCmd = parsedCommand?.spec.kind === "rickroll";
  useEffect(() => {
    // Show-while-fully-typed (v0.130.0): the complete keyword already
    // renders the panel in the preview; Enter only hands it keyboard focus.
    if (isRickCmd && !rickMode) {
      setRickMode(true);
    } else if (!isRickCmd && rickMode) {
      setRickMode(false);
      setRickFocus(false);
    }
  }, [isRickCmd, rickMode]);
  const isCheatCmd = parsedCommand?.spec.kind === "cheatsheet";
  useEffect(() => {
    // Show-while-typed: the panel only reads; words after the keyword filter.
    if (isCheatCmd && !cheatMode) {
      setCheatMode(true);
    } else if (!isCheatCmd && cheatMode) {
      setCheatMode(false);
      setCheatFocus(false);
    }
  }, [isCheatCmd, cheatMode]);
  const isClockCmd = parsedCommand?.spec.kind === "clock";
  useEffect(() => {
    // Show-while-fully-typed (v0.130.0): the complete keyword already
    // renders the panel in the preview; Enter only hands it keyboard focus.
    if (isClockCmd && !clockMode) {
      setClockMode(true);
    } else if (!isClockCmd && clockMode) {
      setClockMode(false);
      setClockFocus(false);
    }
  }, [isClockCmd, clockMode]);
  const isMeetingCmd = parsedCommand?.spec.kind === "meeting";
  useEffect(() => {
    // Show-while-typed: the panel only reads status; Enter starts or stops.
    if (isMeetingCmd && !meetingMode) {
      setMeetingMode(true);
    } else if (!isMeetingCmd && meetingMode) {
      setMeetingMode(false);
      setMeetingFocus(false);
    }
  }, [isMeetingCmd, meetingMode]);
  const isSpeedtestCmd = parsedCommand?.spec.kind === "speedtest";
  useEffect(() => {
    if (!isSpeedtestCmd && speedtestMode) {
      setSpeedtestMode(false);
      setSpeedtestFocus(false);
    }
  }, [isSpeedtestCmd, speedtestMode]);
  const isDiskCmd = parsedCommand?.spec.kind === "disk";
  useEffect(() => {
    if (!isDiskCmd && diskMode) {
      setDiskMode(false);
      setDiskFocus(false);
    }
  }, [isDiskCmd, diskMode]);
  const isMailcheckCmd = parsedCommand?.spec.kind === "mailcheck";
  useEffect(() => {
    // Enter-activated (network) — auto-close when the query stops being mailcheck.
    if (!isMailcheckCmd && mailcheckMode) {
      setMailcheckMode(false);
      setMailcheckFocus(false);
    }
  }, [isMailcheckCmd, mailcheckMode]);
  const isBtsniffCmd = parsedCommand?.spec.kind === "btsniff";
  useEffect(() => {
    // Show-while-fully-typed: the analyzer panel has no heavy mount side-effect
    // (nothing reads a file until the user imports), so it renders in the
    // preview as soon as the keyword is complete; Enter hands it focus.
    if (isBtsniffCmd && !btsniffMode) {
      setBtsniffMode(true);
    } else if (!isBtsniffCmd && btsniffMode) {
      setBtsniffMode(false);
      setBtsniffFocus(false);
    }
  }, [isBtsniffCmd, btsniffMode]);
  const isAdbCmd = parsedCommand?.spec.kind === "adb";
  useEffect(() => {
    // Show-while-fully-typed (v0.130.0): the complete keyword already
    // renders the panel in the preview; Enter only hands it keyboard focus.
    if (isAdbCmd && !adbMode) {
      setAdbMode(true);
    } else if (!isAdbCmd && adbMode) {
      setAdbMode(false);
      setAdbFocus(false);
    }
  }, [isAdbCmd, adbMode]);
  const isTokensCmd = parsedCommand?.spec.kind === "tokens";
  useEffect(() => {
    // Show-while-fully-typed (v0.130.0): the complete keyword already
    // renders the panel in the preview; Enter only hands it keyboard focus.
    if (isTokensCmd && !tokensMode) {
      setTokensMode(true);
    } else if (!isTokensCmd && tokensMode) {
      setTokensMode(false);
      setTokensFocus(false);
    }
  }, [isTokensCmd, tokensMode]);
  const isTaskCmd = parsedCommand?.spec.kind === "task";
  useEffect(() => {
    // Show-while-fully-typed: the panel only reads the task list; nothing
    // is generated or run until the user acts inside it.
    if (isTaskCmd && !taskMode) {
      setTaskMode(true);
    } else if (!isTaskCmd && taskMode) {
      setTaskMode(false);
      setTaskFocus(false);
    }
  }, [isTaskCmd, taskMode]);

  const isAutoCmd = parsedCommand?.spec.kind === "auto";
  // `auto <name>` naming a stored automation: the preview with its steps
  // (reorderable) instead of the list; Enter runs it.
  const autoHit = useMemo(
    () => (isAutoCmd ? findByName(automations, parsedCommand?.arg ?? "") : null),
    [isAutoCmd, automations, parsedCommand],
  );
  useEffect(() => {
    // Show-while-typed: the panel only reads the stored list; nothing runs
    // until Enter or a click.
    if (isAutoCmd && !autoMode) {
      setAutoMode(true);
    } else if (!isAutoCmd && autoMode) {
      setAutoMode(false);
      setAutoFocus(false);
    }
  }, [isAutoCmd, autoMode]);

  const isPulseCmd = parsedCommand?.spec.kind === "pulse";
  useEffect(() => {
    // Show-while-typed: the panel only reads the sampler's RAM ring.
    if (isPulseCmd && !pulseMode) {
      setPulseMode(true);
    } else if (!isPulseCmd && pulseMode) {
      setPulseMode(false);
      setPulseFocus(false);
    }
  }, [isPulseCmd, pulseMode]);

  const isLimitsCmd = parsedCommand?.spec.kind === "limits";
  useEffect(() => {
    // Show-while-typed: the panel only reads a cache unless the poll is due.
    if (isLimitsCmd && !limitsMode) {
      setLimitsMode(true);
    } else if (!isLimitsCmd && limitsMode) {
      setLimitsMode(false);
      setLimitsFocus(false);
    }
  }, [isLimitsCmd, limitsMode]);

  // Random mode shows the rolled number directly in the preview while `rnd`/
  // `random` is typed (like `calendar`); a Roll-again button re-rolls, Enter
  // pastes the shown number. `randomValueRef` holds what the panel currently
  // shows so the dispatch pastes exactly it.
  const [randomMode, setRandomMode] = useState(false);
  const randomValueRef = useRef<number | null>(null);
  // `rz` preview: which modes exist + what the CURRENT Finder selection turns
  // into. Reading the selection spawns osascript (~300 ms), so it is fetched
  // ONCE when the command becomes active and debounced -- never per keystroke.
  // ⚠️ Keyed off the QUERY, not the parsed command: `rz` alone is not a
  // complete command (`requiresArg: true`), so the panel would never appear
  // for the bare keyword — which is precisely when the modes need explaining.
  const isResizeCmd = isResizeQuery(query);
  const timerQ = timerQueryKind(query);
  const [resizeSel, setResizeSel] = useState<{
    files: FinderItem[];
    readable: boolean;
  } | null>(null);
  useEffect(() => {
    if (!isResizeCmd) {
      setResizeSel(null);
      return;
    }
    let cancelled = false;
    const id = window.setTimeout(() => {
      void getFinderSelection()
        .then((sel) => {
          if (!cancelled) setResizeSel({ files: sel.filter((f) => f.is_image), readable: true });
        })
        .catch(() => {
          // Automation denied / no Finder -- report it, do not pretend "0 images".
          if (!cancelled) setResizeSel({ files: [], readable: false });
        });
    }, 250);
    return () => {
      cancelled = true;
      window.clearTimeout(id);
    };
  }, [isResizeCmd]);

  // `bluetooth` / `bt` -- manage paired devices inline. Shows while fully
  // typed (the `sound` pattern: listing is a cheap sync read, no radio scan);
  // Enter only hands the arrow keys over. Actions stay explicit clicks/keys.
  const isRecordCmd = parsedCommand?.spec.kind === "record";
  const [recordMode, setRecordMode] = useState(false);
  const [recordFocus, setRecordFocus] = useState(false);
  // Bumped by each `record` dispatch; the panel opens the HUD (or explains
  // why it can't — e.g. a take is already running) once per bump.
  const [recordOpenSignal, setRecordOpenSignal] = useState(0);
  useEffect(() => {
    if (isRecordCmd && !recordMode) setRecordMode(true);
    else if (!isRecordCmd && recordMode) {
      setRecordMode(false);
      setRecordFocus(false);
    }
  }, [isRecordCmd, recordMode]);

  const isBluetoothCmd = parsedCommand?.spec.kind === "bluetooth";
  const [bluetoothMode, setBluetoothMode] = useState(false);
  const [bluetoothFocus, setBluetoothFocus] = useState(false);
  useEffect(() => {
    if (isBluetoothCmd && !bluetoothMode) setBluetoothMode(true);
    else if (!isBluetoothCmd && bluetoothMode) {
      setBluetoothMode(false);
      setBluetoothFocus(false);
    }
  }, [isBluetoothCmd, bluetoothMode]);

  // `logi` / `mouse` -- Logitech mouse settings. Shows while fully typed (the
  // panel reads a cached status); Enter hands it the keyboard.
  const isLogiCmd = parsedCommand?.spec.kind === "logi";
  const [logiMode, setLogiMode] = useState(false);
  const [logiFocus, setLogiFocus] = useState(false);
  useEffect(() => {
    if (isLogiCmd && !logiMode) setLogiMode(true);
    else if (!isLogiCmd && logiMode) {
      setLogiMode(false);
      setLogiFocus(false);
    }
  }, [isLogiCmd, logiMode]);

  // `dezibel` / `db` -- live mic loudness in the preview. Enter-activated on
  // purpose: the house rule is that a panel which OPENS THE MICROPHONE must
  // never start from a stray keystroke (same as `shazam` and bare `iris`).
  // `8bit` / `16bit` — retro overlay settings + live preview. Shows while
  // typed (the preview is a passive, low-rate capture); Enter on the row runs
  // the parsed action (toggle / on / off / palette / preset / focus / lens).
  const retroKind = parsedCommand?.spec.kind;
  const isRetroCmd = retroKind === "8bit" || retroKind === "16bit";
  const [retroMode, setRetroMode] = useState(false);
  const [retroFocus, setRetroFocus] = useState(false);
  const [retroPresetNames, setRetroPresetNames] = useState<string[]>(["Show", "Alltag", "Retro-Arbeit"]);
  useEffect(() => {
    if (isRetroCmd && !retroMode) {
      setRetroMode(true);
      void retroPresets()
        .then((ps) => setRetroPresetNames(ps.map((p) => p.name)))
        .catch(() => {});
    } else if (!isRetroCmd && retroMode) {
      setRetroMode(false);
      setRetroFocus(false);
    }
  }, [isRetroCmd, retroMode]);

  const isDezibelCmd = parsedCommand?.spec.kind === "dezibel";
  const [dezibelMode, setDezibelMode] = useState(false);
  useEffect(() => {
    // Leaving the command releases the mic by unmounting the panel.
    if (!isDezibelCmd && dezibelMode) setDezibelMode(false);
  }, [isDezibelCmd, dezibelMode]);

  const isRandomCmd = parsedCommand?.spec.kind === "random";
  useEffect(() => {
    if (isRandomCmd && !randomMode) setRandomMode(true);
    else if (!isRandomCmd && randomMode) setRandomMode(false);
  }, [isRandomCmd, randomMode]);

  // Calendar mode shows directly while `calendar`/`cal` is typed (no Enter
  // needed — like `sound`); Enter only hands it keyboard focus.
  const isCalendarCmd = parsedCommand?.spec.kind === "calendar";
  useEffect(() => {
    if (isCalendarCmd && !calendarMode) {
      setCalendarMode(true);
    } else if (!isCalendarCmd && calendarMode) {
      setCalendarMode(false);
      setCalendarFocus(false);
    }
  }, [isCalendarCmd, calendarMode]);

  // Convert (`convert` / `cv`) shows directly while typed — pure maths, rates
  // cached in Rust — and Enter only hands the panel the arrow keys.
  const isConvertCmd = parsedCommand?.spec.kind === "convert";
  const [convertMode, setConvertMode] = useState(false);
  const [convertFocus, setConvertFocus] = useState(false);
  useEffect(() => {
    if (isConvertCmd && !convertMode) setConvertMode(true);
    else if (!isConvertCmd && convertMode) {
      setConvertMode(false);
      setConvertFocus(false);
    }
  }, [isConvertCmd, convertMode]);
  const convertParse: ConvertParse = useMemo(
    () => (isConvertCmd ? parseConvertArg(parsedCommand?.arg ?? "") : { kind: "browse" }),
    [isConvertCmd, parsedCommand],
  );
  // Exchange rates: fetched when the command opens (Rust serves the cache —
  // 6 h ECB / 10 min crypto — so this is cheap after the first call).
  const [fx, setFx] = useState<FxRates | null>(null);
  const [fxLoading, setFxLoading] = useState(false);
  const fxAtRef = useRef(0);
  const loadFx = useCallback((force: boolean) => {
    setFxLoading(true);
    fxAtRef.current = Date.now();
    fxRates(force)
      .then((r) => setFx(r))
      .catch(() => undefined)
      .finally(() => setFxLoading(false));
  }, []);
  useEffect(() => {
    if (isConvertCmd && Date.now() - fxAtRef.current > 5 * 60 * 1000) loadFx(false);
  }, [isConvertCmd, loadFx]);
  const fxEurPer = fx?.eur_per;
  const convertRates = useMemo(
    () => (fxEurPer && Object.keys(fxEurPer).length > 0 ? fxEurPer : undefined),
    [fxEurPer],
  );

  // Clean mode auto-exits when the query is no longer the `clean` command
  // (it is entered via Enter, not while typing — the scan is heavy).
  const isCleanCmd = parsedCommand?.spec.kind === "clean";

  // Transcribe: leaving the command closes the panel (the job keeps running);
  // TYPING the command while a job runs reconnects to it without a keypress —
  // only on that edge, so Esc can close it while the query stays.
  const isSpotifyCmd = parsedCommand?.spec.kind === "spotify";
  const spotifyCmd = useMemo(
    () => (isSpotifyCmd ? parseSpotifyArg(parsedCommand?.arg ?? "") : null),
    [isSpotifyCmd, parsedCommand?.arg],
  );
  useEffect(() => {
    if (!isSpotifyCmd) setSpotifyFocus(false);
  }, [isSpotifyCmd]);
  const isGithubCmd = parsedCommand?.spec.kind === "github";
  const isVorlesenCmd = parsedCommand?.spec.kind === "vorlesen";
  const isMusicCmd = parsedCommand?.spec.kind === "music";
  // The grammar loads with the first `github` — not in the start-up chunk
  // (check-bundle.mjs budget).
  const [githubMod, setGithubMod] = useState<typeof import("./lib/github") | null>(null);
  useEffect(() => {
    if (isGithubCmd && !githubMod) void import("./lib/github").then(setGithubMod);
  }, [isGithubCmd, githubMod]);
  const githubCmd = useMemo(
    () => (isGithubCmd && githubMod ? githubMod.parseGithubArg(parsedCommand?.arg ?? "") : null),
    [isGithubCmd, githubMod, parsedCommand?.arg],
  );
  useEffect(() => {
    if (!isGithubCmd) setGithubFocus(false);
  }, [isGithubCmd]);
  const isTranscribeCmd = parsedCommand?.spec.kind === "transcribe";
  const transcribeLiveArg = isTranscribeCmd ? liveAction(parsedCommand?.arg ?? "") : null;
  useEffect(() => {
    if (!isTranscribeCmd) {
      setTranscribeMode(false);
      setTranscribeFocus(false);
      setTranscribeLive(false);
    } else if (transcribeLiveArg || isLiveActive(liveJobRef.current)) {
      // `--start` / `--stop` typed, or a dictation running: its panel.
      setTranscribeLive(true);
      setTranscribeMode(false);
    } else {
      setTranscribeLive(false);
      if (isJobActive(transcribeJobRef.current)) setTranscribeMode(true);
    }
  }, [isTranscribeCmd, transcribeLiveArg]);
  useEffect(() => {
    if (!isCleanCmd && cleanMode) {
      setCleanMode(false);
      setCleanFocus(false);
    }
  }, [isCleanCmd, cleanMode]);

  // Snitch mode auto-exits when the query is no longer the `snitch` command.
  const isSnitchCmd = parsedCommand?.spec.kind === "snitch";
  // Show-while-fully-typed (v0.130.0): the arg picks the view exactly like
  // the dispatch branch does; Enter only hands over keyboard focus.
  const snitchView: null | "apps" | "map" = isSnitchCmd
    ? /\b(map|conn|show|world)/i.test(parsedCommand?.arg ?? "")
      ? "map"
      : "apps"
    : null;
  useEffect(() => {
    if (snitchView && snitchMode !== snitchView) {
      setSnitchMode(snitchView);
    } else if (!snitchView && snitchMode) {
      setSnitchMode(null);
      setSnitchFocus(false);
    }
  }, [snitchView, snitchMode]);

  // Shazam mode auto-exits when the query is no longer the `shazam` command
  // (Enter-activated — it opens the mic, not shown while typing).
  const isShazamCmd = parsedCommand?.spec.kind === "shazam";
  useEffect(() => {
    if (!isShazamCmd && shazamMode) {
      setShazamMode(null);
      setShazamFocus(false);
    }
  }, [isShazamCmd, shazamMode]);

  // Faker: catalogue (fetched once, cached for pure-TS parsing) + defaults
  // (re-fetched on the settings-changed event) + a reroll signal (⌘/Ctrl+R).
  // Declared before `commandEntry` because its faker case reads them.
  const [fakerCat, setFakerCat] = useState<CatalogEntry[]>([]);
  const [fakerDefaults, setFakerDefaults] = useState<FakerDefaults | null>(null);
  const [fakerReroll, setFakerReroll] = useState(0);
  useEffect(() => {
    void fakerCatalog().then(setFakerCat).catch(() => undefined);
    void fakerGetDefaults().then(setFakerDefaults).catch(() => undefined);
    let cancelled = false;
    let unlisten: UnlistenFn | undefined;
    void listen("faker-defaults-changed", () => {
      void fakerGetDefaults().then(setFakerDefaults).catch(() => undefined);
      void fakerCatalog().then(setFakerCat).catch(() => undefined);
    }).then((u) => {
      if (cancelled) u();
      else unlisten = u;
    });
    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, []);
  const fakerDef: FakerDefaults = useMemo(
    () =>
      fakerDefaults ?? {
        locale: "DE_DE",
        count: 1,
        format: "plain",
        pinned: [],
        save_history: true,
      },
    [fakerDefaults],
  );

  // Security builders: catalogue (fetched once) + defaults (event-refreshed).
  const [secCat, setSecCat] = useState<SecCatalog>({ tools: [], common_wordlists: [], john_formats: [] });
  const [secDefaultsRaw, setSecDefaultsRaw] = useState<SecDefaults | null>(null);
  useEffect(() => {
    void secCatalog().then(setSecCat).catch(() => undefined);
    void secGetDefaults().then(setSecDefaultsRaw).catch(() => undefined);
    let cancelled = false;
    let unlisten: UnlistenFn | undefined;
    void listen("sec-defaults-changed", () => {
      void secGetDefaults().then(setSecDefaultsRaw).catch(() => undefined);
    }).then((u) => {
      if (cancelled) u();
      else unlisten = u;
    });
    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, []);
  const secDef: SecDefaults = useMemo(
    () =>
      secDefaultsRaw ?? {
        wordlist: "",
        output_dir: "",
        timing: "",
        threads: 0,
        rate: 0,
        john_line: "jumbo",
        terminal: "iterm",
        auto_enter: false,
        scope_note: "",
        save_history: true,
      },
    [secDefaultsRaw],
  );

  const commandEntry: ListEntry | null = useMemo(() => {
    if (!parsedCommand) return null;
    // kill / meme take over the whole list, not a single command row.
    if (parsedCommand.spec.kind === "kill") return null;
    if (parsedCommand.spec.kind === "meme") return null;
    if (parsedCommand.spec.kind === "clown") return null;
    const { spec, arg } = parsedCommand;
    let label: string;
    let hint: string;
    switch (spec.kind) {
      case "translate-en":
      case "translate-de":
      case "translate-auto":
      case "translate-de-it":
      case "translate-it-de":
      case "translate-de-es":
      case "translate-es-de":
      case "translate-de-pl":
      case "translate-pl-de": {
        const pair = TRANSLATE_LANGS[spec.kind]!;
        label = t("cmd.tr.label", { target: pair.target, arg });
        hint = t("cmd.tr.hint");
        break;
      }
      case "websearch": {
        const bang = SEARCH_BANGS[spec.keyword];
        label = t("cmd.search.label", { site: bang?.name ?? spec.keyword, arg });
        hint = bang ? t("cmd.search.hint", { site: bang.name }) : t("cmd.search.hint_generic");
        break;
      }
      case "uuid": {
        const n = Math.max(1, Math.min(parseInt(arg, 10) || 1, 100));
        label = tn("cmd.uuid.label", n);
        hint = t("cmd.uuid.hint");
        break;
      }
      case "slug":
        label = `Slugify: "${arg}" → "${slugify(arg)}"`;
        hint = t("cmd.slug.hint");
        break;
      case "hash":
        label = t("cmd.hash.label", { arg });
        hint = t("cmd.hash.hint");
        break;
      case "json":
        label = t("cmd.json.label");
        hint = t("cmd.json.hint");
        break;
      case "jwt":
        label = t("cmd.jwt.label");
        hint = t("cmd.jwt.hint");
        break;
      case "qr":
        label = t("cmd.qr.label", { arg });
        hint = t("cmd.qr.hint");
        break;
      case "faker": {
        // A complete generator → runnable command row (+ FakerPreview on the
        // right). Bare `faker` / a partial / unknown name yields no command row
        // — the catalogue suggestions (fakerCatalogEntries) cover those.
        const parsed = parseFakerCommand(arg, fakerCat, fakerDef);
        if (parsed.kind !== "spec") return null;
        const s = parsed.spec;
        label =
          s.mode === "template"
            ? t("cmd.faker.template", { n: s.n })
            : `${s.n} × ${s.generator} · ${s.format}`;
        hint = t("cmd.faker.hint");
        break;
      }
      case "sec": {
        // A complete tool+preset → runnable command row (+ SecPreview). Bare
        // `sec`/`nmap`, a preset list, or non-command prose yield no row (the
        // preset suggestions / history cover those).
        const parsed = parseSecCommand(spec.keyword, arg, secCat, secDef);
        if (parsed.kind !== "built") return null;
        label = parsed.command;
        hint = parsed.sharp
          ? t("cmd.sec.hint_sharp")
          : t("cmd.sec.hint");
        break;
      }
      case "resize": {
        const spec = parseResizeCommand(arg);
        label = spec
          ? t("cmd.rz.label", { spec: describeSpec(spec) })
          : t("cmd.rz.invalid", { arg });
        hint = spec
          ? spec.mode === "pct"
            ? t("cmd.rz.hint_pct")
            : t("cmd.rz.hint_px")
          : t("cmd.rz.example");
        break;
      }
      case "record":
        label = t("cmd.record.label");
        hint = t("cmd.record.hint");
        break;
      case "bluetooth":
        label = t("cmd.bt.label");
        hint = t("cmd.bt.hint");
        break;
      case "logi":
        label = t("cmd.logi.label");
        hint = t("cmd.logi.hint");
        break;
      case "8bit":
      case "16bit": {
        const a = parseRetroArg(spec.keyword, arg, retroPresetNames);
        switch (a.kind) {
          case "panel":
            label = spec.kind === "16bit" ? t("cmd.retro.toggle16") : t("cmd.retro.toggle");
            hint = t("cmd.retro.panel_hint");
            break;
          case "on":
            label = t("cmd.retro.on");
            hint = t("cmd.retro.on_hint");
            break;
          case "off":
            label = t("cmd.retro.off");
            hint = t("cmd.retro.off_hint");
            break;
          case "focus":
            label = t("cmd.retro.focus");
            hint = t("cmd.retro.focus_hint");
            break;
          case "lens":
            label = t("cmd.retro.lens");
            hint = t("cmd.retro.lens_hint");
            break;
          case "palette":
            label = t("cmd.retro.palette", { palette: findRetroPalette(a.id)?.name ?? a.id });
            hint = a.mode === "8bit" ? t("cmd.retro.8bit") : t("cmd.retro.16bit");
            break;
          case "preset":
            label = t("cmd.retro.preset", { name: a.name });
            hint = t("cmd.retro.preset_hint");
            break;
          case "unknown":
            label = t("cmd.retro.unknown", { text: a.text });
            hint = t("cmd.retro.palettes");
            break;
        }
        break;
      }
      case "dezibel":
        label = t("cmd.db.label");
        hint = t("cmd.db.hint");
        break;
      case "optim":
        label = t("cmd.optim.label");
        hint =
          t("cmd.optim.hint");
        break;
      case "2png": {
        const trimmed = arg.trim();
        label = trimmed
          ? t("cmd.2png.label_path", { path: trimmed })
          : t("cmd.2png.label");
        hint = t("cmd.2png.hint");
        break;
      }
      case "rmvvls": {
        const preview = arg.replace(/[aeiouAEIOUäöüÄÖÜ]/g, "");
        label = t("cmd.rmvvls.label", { arg, preview });
        hint = t("cmd.rmvvls.hint");
        break;
      }
      case "reboot":
        label = t("cmd.reboot.label");
        hint = t("cmd.power.hint");
        break;
      case "shutdown":
        label = t("cmd.shutdown.label");
        hint = t("cmd.power.hint");
        break;
      case "lock":
        label = t("cmd.lock.label");
        hint = t("cmd.lock.hint");
        break;
      case "mute":
        label = t("cmd.mute.label");
        hint = t("cmd.mute.hint");
        break;
      case "freeze":
        label = t("cmd.freeze.label");
        hint = t("cmd.freeze.hint");
        break;
      case "wakelock": {
        const req = parseWakelockRequest(arg);
        if (req === null) {
          label = t("cmd.wakelock.invalid", { arg });
          hint = t("cmd.wakelock.example");
        } else if (req.dark) {
          const turningOn = req.on ?? !darkWake;
          label = turningOn
            ? t("cmd.wakelock.dark_on")
            : t("cmd.wakelock.dark_off");
          hint = turningOn ? t("cmd.wakelock.dark_hint") : "";
        } else {
          label = req.on
            ? t("cmd.wakelock.on")
            : t("cmd.wakelock.off");
          hint = req.on ? t("cmd.wakelock.on_hint") : "";
        }
        break;
      }
      case "touch":
      case "echo": {
        const w = resolveFileWrite(spec.kind, arg);
        if (!w) {
          label = t("cmd.touch.missing", { cmd: spec.kind });
          hint = t("cmd.touch.missing_hint");
          break;
        }
        const tlines = touchLineCount(w.content);
        const lines = tlines > 0 ? tn("cmd.touch.lines", tlines) : "";
        label = w.append
          ? lines
            ? t("cmd.touch.append_lines", { name: w.name, lines })
            : t("cmd.touch.append", { name: w.name })
          : w.content
            ? t("cmd.touch.create_with", { name: w.name, what: lines || t("cmd.touch.content") })
            : t("cmd.touch.create", { name: w.name });
        hint = t("cmd.touch.hint");
        break;
      }
      case "mkdir":
        label = t("cmd.mkdir.label", { arg });
        hint = t("cmd.mkdir.hint");
        break;
      case "terminal":
        label = t("cmd.terminal.label");
        hint = t("cmd.terminal.hint");
        break;
      case "timer": {
        const tm = parseTimer(arg);
        if (!tm) {
          label = t("cmd.timer.invalid", { arg });
          hint = t("cmd.timer.unit");
        } else {
          label = t("cmd.timer.label", { label: timerLabel(tm.duration, tm.label) });
          hint = t("cmd.timer.hint", { time: clockIn(tm.seconds) });
        }
        break;
      }
      case "alarm": {
        const a = parseAlarm(arg);
        if (!a.ok) {
          label = t("cmd.alarm.invalid", { arg });
          hint = t(`tm.err.${a.reason}` as "tm.err.time");
        } else {
          label = t("cmd.alarm.label", {
            label: a.label ? `${whenText(a.firesAt)} · ${a.label}` : whenText(a.firesAt),
          });
          hint = t("cmd.alarm.hint", { span: spanUntil(a.firesAt) });
        }
        break;
      }
      case "spotify":
        label = spotifyLabel(parseSpotifyArg(arg));
        hint = commandDescription(spec);
        break;
      case "github":
        label = githubCmd && githubMod ? githubMod.commandLabel(githubCmd) : "GitHub";
        hint = commandDescription(spec);
        break;
      case "transcribe":
        if (liveAction(arg) || isLiveActive(liveJob)) {
          label = liveRowLabel(liveJob, arg);
          hint = t("trx.live.title");
          break;
        }
        label = t("cmd.finder_target", { cmd: spec.keyword, target: arg || t("cmd.finder_selection") });
        hint = commandDescription(spec);
        break;
      case "md2pdf":
        label = t("cmd.finder_target", { cmd: spec.keyword, target: arg || t("cmd.finder_selection") });
        hint = commandDescription(spec);
        break;
      case "shot-region": {
        const delay = parseShotDelay(arg);
        label = delay > 0 ? t("cmd.shot.region_in", { n: delay }) : t("cmd.shot.region");
        hint = t("cmd.shot.region_hint");
        break;
      }
      case "shot-full": {
        const delay = parseShotDelay(arg);
        label =
          delay > 0
            ? t("cmd.shot.full_in", { n: delay })
            : t("cmd.shot.full");
        hint = t("cmd.shot.full_hint");
        break;
      }
      case "shot-window": {
        const delay = parseShotDelay(arg);
        label =
          delay > 0
            ? t("cmd.shot.window_in", { n: delay })
            : t("cmd.shot.window");
        hint = t("cmd.shot.window_hint");
        break;
      }
      case "shot-last":
        label = t("cmd.shot.last");
        hint = t("cmd.shot.last_hint");
        break;
      case "clean":
        label = t("cmd.clean.label");
        hint = t("cmd.clean.hint");
        break;
      case "snitch": {
        const mapMode = /\b(map|conn|show|world)/i.test(arg ?? "");
        label = mapMode ? t("cmd.snitch.map") : t("cmd.snitch.apps");
        hint = mapMode
          ? t("cmd.snitch.map_hint")
          : t("cmd.snitch.apps_hint");
        break;
      }
      case "shazam": {
        const view = shazamView(arg, parsedCommand?.spec.keyword);
        label =
          view === "history" ? t("cmd.shazam.history") : view === "lyrics" ? t("cmd.shazam.lyrics") : t("cmd.shazam.identify");
        hint =
          view === "history"
            ? t("cmd.shazam.history_hint")
            : view === "lyrics"
              ? t("cmd.shazam.lyrics_hint")
              : t("cmd.shazam.identify_hint");
        break;
      }
      case "brightness":
        label = t("cmd.brightness.label");
        hint = t("cmd.brightness.hint");
        break;
      case "sound":
        label = t("cmd.sound.label");
        hint = t("cmd.sound.hint");
        break;
      case "hue":
        label = t("cmd.hue.label");
        hint = t("cmd.hue.hint");
        break;
      case "nospeaker":
        label = t("cmd.nospeaker.label");
        hint = t("cmd.nospeaker.hint");
        break;
      case "iris": {
        const a = parseIrisArg(arg);
        label = irisRowLabel(a, irisActive);
        hint = irisActive
          ? t("cmd.iris.running")
          : t("cmd.iris.idle");
        break;
      }
      case "stats":
        label = t("cmd.stats.label");
        hint = t("cmd.stats.hint");
        break;
      case "gestures": {
        const a = parseGesturesArg(arg);
        label =
          a === "on"
            ? t("cmd.gestures.on")
            : a === "off"
              ? t("cmd.gestures.off")
              : a === "calibrate"
                ? t("cmd.gestures.calibrate")
                : a === "record"
                  ? t("cmd.gestures.record")
                  : t("cmd.gestures.label");
        hint =
          a === "unknown"
            ? t("cmd.gestures.unknown")
            : t("cmd.gestures.hint");
        break;
      }
      case "lumen":
        label = t("cmd.lumen.label");
        hint = t("cmd.lumen.hint");
        break;
      case "boom":
        label = t("cmd.boom.label");
        hint = t("cmd.boom.hint");
        break;
      case "uptime":
        label = t("cmd.uptime.label");
        hint = t("cmd.uptime.hint");
        break;
      case "nosleep": {
        const a = arg.trim().toLowerCase();
        label = a === "on" ? t("cmd.nosleep.on") : a === "off" ? t("cmd.nosleep.off") : t("cmd.nosleep.label");
        hint = t("cmd.nosleep.hint");
        break;
      }
      case "alias": {
        label = arg ? t("cmd.alias.label_arg", { arg }) : t("cmd.alias.label");
        hint = t("cmd.alias.hint");
        break;
      }
      case "repo":
        label = arg ? t("cmd.repo.label_arg", { arg }) : t("cmd.repo.label");
        hint = t("cmd.repo.hint");
        break;
      case "repo-export":
        label = arg ? t("cmd.repoexport.label_arg", { arg }) : t("cmd.repoexport.label");
        hint = t("cmd.repoexport.hint");
        break;
      case "rickroll":
        label = "🎵 Never Gonna Give You Up";
        hint = t("cmd.rickroll.hint");
        break;
      case "cheatsheet":
        label = t("cmd.cheatsheet.label");
        hint = t("cmd.cheatsheet.hint");
        break;
      case "clock":
        label = t("cmd.clock.label");
        hint = t("cmd.clock.hint");
        break;
      case "meeting":
        label = t("cmd.meeting.label");
        hint = t("cmd.meeting.hint");
        break;
      case "vorlesen":
        label = arg ? t("cmd.vorlesen.label_arg", { arg }) : t("cmd.vorlesen.label");
        hint = t("cmd.vorlesen.hint");
        break;
      case "music":
        label = arg ? t("cmd.music.label_arg", { arg }) : t("cmd.music.label");
        hint = t("cmd.music.hint");
        break;
      case "speedtest":
        label = t("cmd.speedtest.label");
        hint = t("cmd.speedtest.hint");
        break;
      case "disk":
        label = arg ? t("cmd.disk.label_arg", { arg }) : t("cmd.disk.label");
        hint = t("cmd.disk.hint");
        break;
      case "btsniff":
        label = t("cmd.btsniff.label");
        hint = t("cmd.btsniff.hint");
        break;
      case "mailcheck":
        label = arg ? t("cmd.mailcheck.label_arg", { arg }) : t("cmd.mailcheck.label");
        hint = t("cmd.mailcheck.hint");
        break;
      case "adb": {
        label = adbTargetLabel(adbTarget(arg));
        hint = t("cmd.adb.hint");
        break;
      }
      case "pagespeed":
        label = `PageSpeed: ${arg}`;
        hint = t("cmd.pagespeed.hint");
        break;
      case "loc":
        label = arg ? t("cmd.loc.label_arg", { arg }) : t("cmd.loc.label");
        hint = t("cmd.loc.hint");
        break;
      case "weather":
        label = arg ? t("cmd.weather.label_arg", { arg }) : t("cmd.weather.label");
        hint = t("cmd.weather.hint");
        break;
      case "ip":
        label = t("cmd.ip.label");
        hint = t("cmd.ip.hint");
        break;
      case "task":
        label = arg ? t("cmd.task.label_arg", { arg }) : t("cmd.task.label");
        hint = arg
          ? t("cmd.task.hint_arg")
          : t("cmd.task.hint");
        break;
      case "auto":
        label = arg ? t("cmd.auto.label_arg", { arg }) : t("cmd.auto.label");
        hint = arg ? t("cmd.auto.hint_arg") : t("cmd.auto.hint");
        break;
      case "pulse":
        label = t("cmd.pulse.label");
        hint = t("cmd.pulse.hint");
        break;
      case "limits":
        label = t("cmd.limits.label");
        hint = t("cmd.limits.hint");
        break;
      case "tokens":
        label = t("cmd.tokens.label");
        hint = t("cmd.tokens.hint");
        break;
      case "convert": {
        const p = convertParse;
        if (p.kind === "ready") {
          const h = convertHeadline(p, convertRates);
          label = h ? `${h.from} = ${h.to}` : t("cmd.cv.loading", { unit: p.unit.name });
          hint = p.target
            ? t("cmd.cv.target_hint")
            : t("cmd.cv.all_hint");
        } else if (p.kind === "value") {
          label = t("cmd.cv.need_unit", { arg });
          hint = t("cmd.cv.example");
        } else if (p.kind === "invalid") {
          label = t("cmd.cv.invalid");
          hint = t("cmd.cv.syntax");
        } else {
          label = t("cmd.cv.label");
          hint = t("cmd.cv.hint");
        }
        break;
      }
      case "calendar":
        label = arg ? t("cmd.calendar.label_arg", { arg }) : t("cmd.calendar.label");
        hint = t("cmd.calendar.hint");
        break;
      case "track": {
        const m = parseTrackArg(arg);
        label =
          m === "on"
            ? t("cmd.track.on")
            : m === "off"
              ? t("cmd.track.off")
              : m === "open"
                ? t("cmd.track.open")
                : t("cmd.track.invalid");
        hint = m
          ? t("cmd.track.hint")
          : t("cmd.track.example");
        break;
      }
      case "settings": {
        const section = matchSettingsSection(arg);
        label = section ? t("cmd.settings.label_section", { section: section.label }) : t("cmd.settings.label");
        hint = section
          ? t("cmd.settings.hint_section")
          : t("cmd.settings.hint");
        break;
      }
      case "trim":
        label = arg ? t("cmd.trim.label_arg", { arg }) : t("cmd.trim.label");
        hint = t("cmd.trim.hint");
        break;
      case "disco": {
        const on = parseDiscoArg(arg);
        const willRun = on === null ? !discoRunning() : on;
        label = willRun ? t("cmd.disco.on") : t("cmd.disco.off");
        hint = willRun
          ? t("cmd.disco.on_hint")
          : t("cmd.disco.off_hint");
        break;
      }
      case "random": {
        const r = parseRandomArg(arg);
        label = r
          ? t("cmd.random.label", { min: r.min, max: r.max })
          : t("cmd.random.invalid", { arg });
        hint = r
          ? t("cmd.random.hint")
          : t("cmd.random.example");
        break;
      }
      case "pwgen":
        // Pwgen is rendered as its own ListEntry kind further down (with `mode`
        // + `password` baked in) — opt out of the generic command row.
        return null;
      case "bruno":
        // Bruno has its own `bruno` ListEntry (live net-pay calc) — opt out.
        return null;
      default:
        // ROBUST FALLBACK (v0.84.63): any command kind WITHOUT a tailored case
        // above still gets a runnable command row, so every custom command keeps
        // its always-highest priority (spliced above fuzzy clips) and its red
        // accent — even if someone forgets to add a tailored case. (This is what
        // the v0.84.59 `stats`/`trim` bug was: `default` used to `return null`,
        // so a forgotten kind produced NO row and a clip won Enter.) Only kinds
        // with a DEDICATED `ListEntry` opt out via an explicit `return null`
        // above (`pwgen`, `bruno`); whole-list takeovers (`kill`, `meme`) are
        // handled before this switch. Tailored cases above just give nicer
        // labels/hints than this generic fallback.
        label = arg ? `${spec.keyword} ${arg}` : spec.syntax;
        hint = commandDescription(spec);
        break;
    }
    return {
      kind: "command",
      data: {
        commandKind: spec.kind,
        rawInput: query,
        arg,
        label,
        hint,
      },
    };
  }, [parsedCommand, query, fakerCat, fakerDef, secCat, secDef, irisActive, darkWake, convertParse, convertRates, retroPresetNames, githubCmd, githubMod, liveJob, t]);

  // Hidden `opener` easter egg — typing the word surfaces a random
  // German pickup-line from the embedded top-100 list (curated from the
  // nice-to-be-nice VPS DB). The current pick lives in `openerIndex`;
  // `null` means the trigger is inactive. On *first* activation we seed
  // deterministically from the query (re-typing "opener" lands on the
  // same line, predictable). The user then walks the list with ← / →
  // (see the keydown effect below) — subsequent query changes while
  // the trigger still matches do NOT re-seed, so cycling state is
  // preserved as the user adds extra characters.
  const [openerIndex, setOpenerIndex] = useState<number | null>(null);
  // Last ←/→ switch direction, fed into the preview's directional slide-in.
  const [openerDir, setOpenerDir] = useState<1 | -1>(1);
  const openerActiveRef = useRef(false);
  // The list is loaded on first use: a hidden easter egg shouldn't cost every
  // popup open its 7 KB (the start-up chunk has a budget, check-bundle.mjs).
  const [openers, setOpeners] = useState<readonly string[] | null>(null);
  useEffect(() => {
    const isActive = isOpenerTrigger(query);
    if (isActive && !openerActiveRef.current) {
      void import("./lib/openers").then((m) => {
        setOpeners(m.TOP_OPENERS);
        // Still in the trigger when the module arrives? Then seed the pick.
        if (!openerActiveRef.current) return;
        const seeded = m.pickOpenerIndex(query);
        setOpenerIndex(seeded >= 0 ? seeded : 0);
      });
    } else if (!isActive && openerActiveRef.current) {
      setOpenerIndex(null);
    }
    openerActiveRef.current = isActive;
  }, [query]);

  const openerEntry: ListEntry | null = useMemo(() => {
    if (openerIndex === null || !openers) return null;
    return { kind: "opener", data: { text: openers[openerIndex], dir: openerDir } };
  }, [openerIndex, openerDir, openers]);

  const suggestionEntries: ListEntry[] = useMemo(
    () =>
      commandSuggestionList.map((spec) => ({
        kind: "command-suggestion",
        data: {
          keyword: spec.keyword,
          syntax: spec.syntax,
          description: commandDescription(spec),
          // Append a trailing space whenever the command takes an argument
          // (required OR optional — detected from the syntax having more than
          // just the keyword), so completing e.g. `pwgen` lands the caret at
          // `pwgen ` ready for the length. Arg-less commands (optim, lock, …)
          // stay bare.
          completion:
            spec.syntax.trim() !== spec.keyword ? `${spec.keyword} ` : spec.keyword,
        },
      })),
    [commandSuggestionList],
  );

  // An automation's own keyword (`wa hello world`). Built-in commands always
  // win: a complete built-in command means no automation row at all.
  const automationRunEntry: ListEntry | null = useMemo(() => {
    if (parsedCommand) return null;
    const m = matchAutomationKeyword(query, automations);
    if (!m) return null;
    return {
      kind: "automation-run",
      data: { automation: m.automation, text: m.text, needsText: usesText(m.automation) },
    };
  }, [query, automations, parsedCommand]);

  // Keywords still being typed (`wh` → `whatsapp`): fill the keyword on
  // Enter/Tab like any other command suggestion.
  const automationSuggestionEntries: ListEntry[] = useMemo(
    () =>
      automationRunEntry || parsedCommand
        ? []
        : suggestAutomationKeywords(query, automations).map(
            (a): ListEntry => ({
              kind: "command-suggestion",
              data: {
                keyword: a.keyword ?? "",
                syntax: usesText(a) ? `${a.keyword} <text>` : (a.keyword ?? ""),
                description: t("list.autorun.suggest", { name: a.name }),
                completion: `${a.keyword} `,
              },
            }),
          ),
    [query, automations, automationRunEntry, parsedCommand, t],
  );

  // Context-aware presets — currently just resize (`rz <preset>`).
  // Surface as `command-suggestion` rows so the existing nav UX
  // (highlight, Tab/→ to autocomplete, Enter to run) just works.
  // Enter on a *complete* command-suggestion runs it (see activate
  // handler) rather than just filling the input.
  const resizePresetEntries: ListEntry[] = useMemo(() => {
    const presets = resizePresetSuggestions(query);
    return presets.map(
      (p): ListEntry => ({
        kind: "command-suggestion",
        data: {
          keyword: p.label.split(" · ")[0],
          syntax: p.label,
          description: p.description,
          completion: p.completion,
        },
      }),
    );
  }, [query]);

  // City autocomplete for `weather <partial>` (v0.100.0). While typing a city
  // (before the panel takes focus), matching major cities surface as
  // command-suggestion rows — Tab/→ fills `weather <City>`, Enter completes AND
  // opens the panel (both reuse the generic command-suggestion handlers). They
  // REPLACE the raw `weather <partial>` command row in `combined` when present,
  // so the top (biggest) city is the default selection.
  const weatherArg = isWeatherCmd ? (parsedCommand?.arg ?? "") : "";
  // Settings-search suggestions (v0.164.0, macOS/Android pattern): matching
  // Settings sections surface as jump rows in the main list — max 2, from 3
  // typed characters, exact/prefix/word-start only (never fuzzy — the pure
  // `suggestSettingsSections` guards the clip search against noise).
  const settingsSectionEntries: ListEntry[] = useMemo(
    () =>
      suggestSettingsSections(query).map(
        (sec): ListEntry => ({
          kind: "settings-section",
          data: { id: sec.id, label: sec.label },
        }),
      ),
    // `sec.label` reads the catalogue through a getter; `t` changes identity
    // per language, which is what has to invalidate this list.
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [query, t],
  );

  // The city list loads on the first `weather`: ~13 KB of data that the
  // start-up chunk (budget, check-bundle.mjs) shouldn't carry for everyone.
  const [citiesMod, setCitiesMod] = useState<typeof import("./lib/cities") | null>(null);
  useEffect(() => {
    if (isWeatherCmd && !citiesMod) void import("./lib/cities").then(setCitiesMod);
  }, [isWeatherCmd, citiesMod]);
  const weatherCitySuggestionEntries: ListEntry[] = useMemo(() => {
    if (!isWeatherCmd || weatherFocus || !citiesMod) return [];
    const q = weatherArg.trim();
    if (q.length < 1) return [];
    return citiesMod.matchCities(q, 6).map(
      (c): ListEntry => ({
        kind: "command-suggestion",
        data: {
          keyword: c.name,
          syntax: `${c.name} · ${c.country}`,
          description: t("cmd.weather.city", { city: c.name }),
          completion: `weather ${c.name}`,
        },
      }),
    );
  }, [isWeatherCmd, weatherFocus, weatherArg, citiesMod, t]);

  // `cv` unit autocomplete: an unfinished unit (`cv 165 mp`), the longer
  // units a short one starts (`cv 165 m` → mi, mm, mph …) and an open target
  // (`cv 165 mph in k`). Tab/→ and Enter fill the query; the preview follows.
  const convertSuggestionEntries: ListEntry[] = useMemo(() => {
    if (!isConvertCmd || convertFocus) return [];
    const kw = parsedCommand?.spec.keyword ?? "cv";
    return convertSuggestions(convertParse, convertRates).map(
      (sug): ListEntry => ({
        kind: "command-suggestion",
        data: {
          keyword: sug.unit.symbol,
          syntax: `${sug.unit.symbol} · ${sug.unit.name}`,
          description: sug.sample,
          completion: `${kw} ${sug.arg}`,
        },
      }),
    );
  }, [isConvertCmd, convertFocus, parsedCommand, convertParse, convertRates]);

  // Faker catalogue rows (bare `faker` list, or fuzzy matches for a partial /
  // unknown generator). Rendered as command-suggestion rows (like the resize
  // presets): each shows the generator + a live sample, Tab/→ fills the name,
  // Enter runs it. Suppressed once the arg is a complete spec (the command row
  // + FakerPreview take over then).
  const fakerCatalogEntries: ListEntry[] = useMemo(() => {
    if (!parsedCommand || parsedCommand.spec.kind !== "faker") return [];
    const arg = parsedCommand.arg;
    const parsed = parseFakerCommand(arg, fakerCat, fakerDef);
    if (parsed.kind === "spec") return []; // complete → command row handles it
    // Fuzzy on the first word (the generator candidate); bare → whole catalogue,
    // pinned generators floated to the top.
    const first = arg.trim().split(/\s+/)[0] ?? "";
    const pinned = new Set(fakerDef.pinned);
    const matches = matchCatalog(first, fakerCat);
    const ordered = [
      ...matches.filter((e) => pinned.has(e.name)),
      ...matches.filter((e) => !pinned.has(e.name)),
    ];
    // Show the whole catalogue for bare `faker` (composites live at the end —
    // the productivity lever — so no low cap that would hide them); the list
    // narrows as the user types.
    return ordered.slice(0, 100).map(
      (e): ListEntry => ({
        kind: "command-suggestion",
        data: {
          keyword: e.name,
          syntax: `${e.name}${e.composite ? ` ${t("cmd.faker.record")}` : ""}`,
          description: t("cmd.faker.desc", { desc: e.description, sample: e.sample }),
          completion: `faker ${e.name} `,
        },
      }),
    );
  }, [parsedCommand, fakerCat, fakerDef, t]);

  // Security-builder rows: the 4-tool overview (bare `sec`) or a tool's preset
  // list (`nmap`, `sec nmap`, partial preset). Command-suggestion rows — Tab/→
  // fills, Enter opens. Suppressed once a full command is built (SecPreview
  // takes over), or when the parse is a non-command (`nmap output parsen`).
  const secPresetEntries: ListEntry[] = useMemo(() => {
    if (!parsedCommand || parsedCommand.spec.kind !== "sec") return [];
    const parsed = parseSecCommand(parsedCommand.spec.keyword, parsedCommand.arg, secCat, secDef);
    if (parsed.kind === "built" || parsed.kind === "not-command") return [];
    if (parsed.kind === "tool-overview") {
      return secCat.tools
        .filter((tool) => tool.name !== "gobuster") // gobuster is the extensibility proof, not a headline tool
        .map(
          (tool): ListEntry => ({
            kind: "command-suggestion",
            data: {
              keyword: tool.name,
              syntax: tool.name,
              description: t("cmd.sec.tool_desc", { n: tool.presets.filter((p) => p.category !== "prepare").length, binary: tool.binary }),
              completion: `sec ${tool.name} `,
            },
          }),
        );
    }
    if (parsed.kind === "preset-list") {
      const presets = matchPresets(parsed.query, visiblePresets(parsed.tool, secDef, parsed.prepare));
      return presets.map(
        (p): ListEntry => ({
          kind: "command-suggestion",
          data: {
            keyword: `${parsed.tool.name} ${p.name}`,
            syntax: `${parsed.tool.name} ${p.name}${p.sharp ? " ⚠" : ""}`,
            description: p.purpose,
            completion: `${parsed.tool.name} ${p.name} `,
          },
        }),
      );
    }
    return [];
  }, [parsedCommand, secCat, secDef, t]);

  // In finder-mode (Ctrl+Shift+F just fired), the file list takes the
  // top of the result list. A complete `rz <W>x<H>` command still
  // shows as the runnable command row above the files so the user
  // sees what's about to fire.
  const finderFileEntries: ListEntry[] = useMemo(() => {
    if (!finderFiles) return [];
    return finderFiles.map((f): ListEntry => ({ kind: "finder-file", data: f }));
  }, [finderFiles]);

  // Bruno (Brutto→Netto). User's persisted defaults override the
  // ship defaults; we fetch them once on mount and refresh after the
  // Settings panel saves. `null` while loading — falls back to the
  // pure-TS defaults so the user can still use `bruno` before the
  // IPC round-trip completes.
  const [brunoDefaults, setBrunoDefaults] = useState<BrunoDefaults | null>(null);
  useEffect(() => {
    void brunoGetDefaults()
      .then(setBrunoDefaults)
      .catch(() => undefined);
    let cancelled = false;
    let unlisten: UnlistenFn | undefined;
    void listen("bruno-defaults-changed", () => {
      void brunoGetDefaults()
        .then(setBrunoDefaults)
        .catch(() => undefined);
    }).then((u) => {
      if (cancelled) u();
      else unlisten = u;
    });
    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, []);
  const brunoEntry: ListEntry | null = useMemo(() => {
    const parsed = parseBrunoCommand(query);
    if (!parsed) return null;
    const d = brunoDefaults ?? {
      tax_class: 1,
      state: "nw",
      children: 0,
      is_church_member: false,
      health_add: 2.45,
      kv_type: "gkv",
      pkv_monthly: 600,
      kv_sick_pay: false,
      business_type: "freiberufler",
      hebesatz: 400,
      self_married: false,
    };
    if (parsed.self) {
      // Selbständigen-Rechnung (`f`-Suffix): eigener Rechenkern; die
      // employee-förmigen Kopf-Felder spiegeln die Kernzahlen, damit
      // Zeilen-Rendering + Enter-Paste unverändert funktionieren.
      // A `frei`/`gewerbe` keyword pins the business type; `selbst`/`f` fall
      // back to the saved Settings default.
      const businessType =
        parsed.businessType ?? (d.business_type === "gewerbe" ? "gewerbe" : "freiberufler");
      const sr = computeBrunoSelf({
        yearlyProfit: parsed.yearlyGross,
        state: d.state as GermanState,
        children: d.children,
        isChurchMember: d.is_church_member,
        healthAdd: d.health_add,
        kvType: d.kv_type === "pkv" ? "pkv" : "gkv",
        pkvMonthly: d.pkv_monthly,
        kvSickPay: d.kv_sick_pay,
        businessType,
        hebesatz: d.hebesatz,
        married: d.self_married,
      });
      return {
        kind: "bruno",
        data: {
          yearlyGross: sr.yearlyProfit,
          period: parsed.period,
          netYear: sr.netYear,
          netMonth: sr.netMonth,
          totalDeductions: sr.totalDeductions,
          deductionRate: sr.deductionRate,
          marginalRate: sr.marginalRate,
          social: { health: sr.health, care: sr.care, pension: 0, unemployment: 0 },
          incomeTax: sr.incomeTax,
          soli: sr.soli,
          churchTax: sr.churchTax,
          taxClass: d.tax_class,
          state: d.state,
          children: d.children,
          isChurchMember: d.is_church_member,
          self: {
            ...sr,
            businessType,
            hebesatz: d.hebesatz,
            kvType: d.kv_type === "pkv" ? "pkv" : "gkv",
            kvSickPay: d.kv_sick_pay,
            children: d.children,
            isChurchMember: d.is_church_member,
            married: d.self_married,
            state: d.state,
            expenses: parsed.expenses,
          },
        },
      };
    }
    const result = computeBruno({
      yearlyGross: parsed.yearlyGross,
      taxClass: Math.min(6, Math.max(1, d.tax_class)) as 1 | 2 | 3 | 4 | 5 | 6,
      state: d.state as GermanState,
      children: d.children,
      isChurchMember: d.is_church_member,
      healthAdd: d.health_add,
    });
    return {
      kind: "bruno",
      data: {
        yearlyGross: result.yearlyGross,
        period: parsed.period,
        netYear: result.netYear,
        netMonth: result.netMonth,
        totalDeductions: result.totalDeductions,
        deductionRate: result.deductionRate,
        marginalRate: result.marginalRate,
        social: {
          health: result.social.health,
          care: result.social.care,
          pension: result.social.pension,
          unemployment: result.social.unemployment,
        },
        incomeTax: result.incomeTax,
        soli: result.soli,
        churchTax: result.churchTax,
        taxClass: d.tax_class,
        state: d.state,
        children: d.children,
        isChurchMember: d.is_church_member,
      },
    };
  }, [query, brunoDefaults]);

  // App launcher: pick the single best-matching installed app for the
  // current query. Spotlight-like — one app surfaces at the top of
  // the list if and only if it scores above the threshold. Avoids
  // crowding the popup with marginal matches.
  //
  // Heuristic: exact prefix match (case-insensitive) wins; otherwise
  // longest-prefix wins; ties broken alphabetically. Skipping fuse.js
  // here keeps the per-keystroke cost negligible (<1 ms for ~300
  // apps) and the match feel is more "Spotlight" — a typo doesn't
  // surface a random app, only true prefixes do.
  const appEntry: ListEntry | null = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (q.length < 1 || installedApps.length === 0) return null;
    // Don't fight for the top slot with a complete power command
    // (e.g. `kill safari` should kill, not launch Safari). Reuse the already-
    // memoised parse instead of calling parseCommand again.
    if (parsedCommand) return null;
    // Exact prefix → substring → **fuzzy subsequence** (the app launcher is
    // fuzzy on purpose; clipboard history is not — see `useFuzzySearch`). E.g.
    // `vsc` fuzzy-matches "Visual Studio Code", `term` substring-matches
    // Terminal. Abandon only if even the fuzzy pass misses.
    const exactPrefix = installedApps.find((a) => a.name_lower.startsWith(q));
    let match = exactPrefix ?? installedApps.find((a) => a.name_lower.includes(q));
    const score = exactPrefix
      ? 0
      : match
        ? match.name_lower.split(/\s+/).some((w) => w.startsWith(q))
          ? 0.2
          : 0.5
        : 0.7;
    if (!match) {
      // First-char-anchored ordered subsequence (3+ chars); pick the best score.
      let best: (typeof installedApps)[number] | null = null;
      let bestScore = Infinity;
      for (const a of installedApps) {
        const s = fuzzyScore(a.name_lower, q);
        if (s !== null && s < bestScore) {
          bestScore = s;
          best = a;
        }
      }
      if (best) match = best;
    }
    if (!match) return null;
    return {
      kind: "app",
      data: { name: match.name, path: match.path, score },
    };
  }, [query, installedApps, parsedCommand]);

  // The typed text below the app hit, so it can be transformed (lib/typed-text.ts).
  const typedTextRow = useMemo(() => typedTextEntry(query, appEntry !== null), [query, appEntry]);

  // Combine: in kill mode, the process picker takes over the entire
  // list (no point mixing clipboard history with process rows — they
  // can't be activated the same way and would just confuse selection).
  // Otherwise: command/suggestion first, then calc / color, then
  // snippets, then history clips.
  // pwgen entry — surfaces when the query parses as `pwgen <N>`.
  // Re-evaluates on query / mode / seed change; password regenerates
  // each render because `generatePassword` calls CSPRNG.
  const pwgenEntry: ListEntry | null = useMemo(() => {
    const parsed = parsedCommand;
    if (!parsed || parsed.spec.kind !== "pwgen") return null;
    // Bare `pwgen` → default length; an explicit `pwgen 16` overrides it.
    // An invalid arg (`pwgen abc`) yields no action row.
    const len =
      parsed.arg.trim() === "" ? DEFAULT_PWGEN_LENGTH : parsePwgenArg(parsed.arg);
    if (!len) return null;
    const generated = generatePassword(pwgenMode, len);
    // Use the user's edited value iff it belongs to THIS generation
    // (same seed/query/mode); otherwise a fresh random. Stale edits
    // (after a reroll / mode-switch / length-change) are ignored.
    const edited =
      pwgenEdit &&
      pwgenEdit.seed === pwgenSeed &&
      pwgenEdit.query === query &&
      pwgenEdit.mode === pwgenMode
        ? pwgenEdit.value
        : null;
    return {
      kind: "pwgen",
      data: {
        length: len,
        mode: pwgenMode,
        password: edited ?? generated,
      },
    };
    // Seed dep so explicit re-rolls (Enter) regenerate even when
    // query + mode are unchanged; pwgenEdit dep folds in user edits.
  }, [parsedCommand, query, pwgenMode, pwgenSeed, pwgenEdit]);

  // bpm trigger — exact `bpm` (whitespace + case tolerant) surfaces
  // a "Detect BPM" row at the top. Enter activates → bpmMode = true →
  // <BpmDetector /> takes over the popup body.
  // `x!` — hidden full-screen spectacle. Enter-activated like the games, so a
  // stray keystroke can never black out the whole screen.
  const xhypeEntry: ListEntry | null = useMemo(() => {
    const mode = parseXTrigger(query);
    if (!mode) return null;
    return {
      kind: "xhype",
      data: {
        label:
          mode === "news"
            ? t("xhype.news")
            : t("xhype.label"),
        mode,
      },
    };
  }, [query, t]);

  const bpmEntry: ListEntry | null = useMemo(() => {
    if (!isBpmTrigger(query)) return null;
    return {
      kind: "bpm",
      data: { label: t("bpm.row") },
    };
  }, [query, t]);

  // equalizer trigger — exact `equalizer`/`eq` surfaces an "Equalizer" row.
  // Enter activates → equalizerMode = true → <EqualizerVisualizer /> takes
  // over the popup body (same shape as bpm).
  const equalizerEntry: ListEntry | null = useMemo(() => {
    if (!isEqualizerTrigger(query)) return null;
    return {
      kind: "equalizer",
      data: { label: t("eq.row") },
    };
  }, [query, t]);

  // 2FA command rows — exact `2fa` surfaces the manager row + a visible
  // `2fa add` sub-row (snitch/shazam sub-command pattern); `2fa add
  // [issuer]` (v0.104.0) makes the ADD form the primary row instead, the
  // sub-row pointing back at the manager. The which-rows-for-which-query
  // logic is the pure, unit-tested `lib/totp.ts::totpCommandRows`.
  // The rows carry translated labels; `t` changes per language.
  // eslint-disable-next-line react-hooks/exhaustive-deps
  const totpRows = useMemo(() => totpCommandRows(query), [query, t]);
  const totpManageEntry: ListEntry | null = useMemo(
    () => (totpRows.manage ? { kind: "totp-manage", data: totpRows.manage } : null),
    [totpRows],
  );
  const totpSubEntry: ListEntry | null = useMemo(
    () => (totpRows.sub ? { kind: "command-suggestion", data: totpRows.sub } : null),
    [totpRows],
  );

  // `otp <query>` autocomplete: fuzzy-match against issuer/account.
  // Suppressed while the query is the `add` sub-command — `parseOtpQuery`
  // would read the word `add` (and any prefill after it) as an issuer search.
  //
  // Fetch cadence (2026-09-26): the entry list ONCE per otp session, codes
  // only at the next period ROLLOVER — not every second. The old 1 s poll
  // stored a fresh array + Map each tick, which rebuilt the whole `combined`
  // list (+ lineage) and re-rendered every visible row, and made Rust
  // AES-decrypt every secret each second. The "Ns remaining" text ticks
  // locally in <TotpSecondsLeft>.
  const otpQuery = totpRows.manage?.mode === "add" ? null : parseOtpQuery(query);
  useEffect(() => {
    if (otpQuery === null) return;
    let cancelled = false;
    let timer: number | undefined;
    let periods: number[] = [];
    const refreshCodes = async () => {
      try {
        const { totpCurrentCodesAll } = await import("./lib/ipc");
        const codes = await totpCurrentCodesAll();
        if (cancelled) return;
        setTotpCodes((cur) => (sameCodes(cur, codes) ? cur : new Map(codes.map((c) => [c.id, c]))));
      } catch (e) {
        if (!cancelled) console.warn("totp codes failed", e);
      }
      if (!cancelled) timer = window.setTimeout(refreshCodes, msUntilNextRollover(periods, Date.now()));
    };
    void (async () => {
      try {
        const { totpList } = await import("./lib/ipc");
        const entries = await totpList();
        if (cancelled) return;
        periods = entries.map((e) => e.period);
        setTotpEntries(entries);
      } catch (e) {
        if (!cancelled) console.warn("totp list failed", e);
      }
      void refreshCodes();
    })();
    return () => {
      cancelled = true;
      window.clearTimeout(timer);
    };
  }, [otpQuery !== null]); // eslint-disable-line react-hooks/exhaustive-deps

  const totpAutocompleteEntries: ListEntry[] = useMemo(() => {
    if (otpQuery === null) return [];
    const matched = matchTotpEntries(otpQuery, totpEntries);
    return matched.slice(0, 8).map((e): ListEntry => {
      const c = totpCodes.get(e.id);
      return {
        kind: "totp",
        data: {
          id: e.id,
          issuer: e.issuer,
          account: e.account,
          digits: e.digits,
          period: e.period,
          code: c?.code ?? "…",
          seconds_remaining: c?.seconds_remaining ?? 0,
        },
      };
    });
  }, [otpQuery, totpEntries, totpCodes]);

  // Pasting a supported social-media URL (including X / Twitter) into the search bar
  // surfaces a download suggestion at the top; the preview offers video/audio.
  const socialEntry = useMemo<ListEntry | null>(() => {
    const t = detectSocial(query);
    return t ? { kind: "social", data: t } : null;
  }, [query]);

  // A bare GitHub repo URL → "Repo analysieren" row (v0.183.0). Enter opens
  // the `repo` panel via dispatchCommand, so the panel/canonicalisation path
  // is the one the `repo` command already uses.
  const repoUrlRow = useMemo<ListEntry | null>(
    () => repoUrlEntry(query, !!parsedCommand),
    [query, parsedCommand],
  );
  // A pasted link also follows the `qr` workflow: the same command row
  // `qr <link>` produces (preview, Enter copies PNG, Save PNG / STL).
  const qrLinkRow = useMemo<ListEntry | null>(
    () => qrLinkEntry(query, !!parsedCommand),
    [query, parsedCommand],
  );
  // Same steps as the `repo` branch of dispatchCommand (canonical query +
  // panel on + focus) — dispatchCommand lives inside `activate`, so the
  // clip-preview button needs its own component-level entry point.
  // The preview's "Automate…": open the editor with the text prepared.
  const openAutomation = useCallback((text: string) => {
    void import("./lib/automation").then((m) => {
      setAutoDraft(m.quickDraft(text, "enter"));
      setQuery("auto");
      setAutoMode(true);
      setAutoFocus(true);
    });
  }, []);

  // An automation's preview → "Open in the editor": the stored automation
  // (with the order shown there) opens in the `auto` editor.
  const editAutomation = useCallback((a: import("./lib/automation").Automation) => {
    setAutoDraft(a);
    setQuery("auto");
    setAutoMode(true);
    setAutoFocus(true);
  }, []);

  const openRepoPanel = useCallback((webUrl: string) => {
    setQuery(`repo ${webUrl}`);
    setRepoAutoExport(false);
    setRepoMode(true);
    setRepoFocus(true);
  }, []);

  // Memoised so unrelated state changes (pwgen editing, brightness/sound focus,
  // toast state, …) don't rebuild the whole list and hand a fresh array
  // reference to HistoryList / the virtualizer every render. Every input below
  // is itself memoised, so this only recomputes when the list truly changes.
  // `snitch` has two views (app blocker + connections map). Surface the OTHER
  // one as a visible, selectable sub-row so both are discoverable the moment
  // you type `snitch` — no need to know the `map` keyword. commandEntry renders
  // the primary (blocker, or the map when the arg already targets it); this is
  // its counterpart, spliced right after it. Enter runs it; Tab autocompletes.
  // `adb` has five views; surface the three arg-selected ones as sub-rows so
  // `adb remote` / `adb apps` / `adb wifi` are discoverable without knowing
  // the keywords (the snitch/shazam pattern). Only on the BARE keyword — with
  // an arg the main row already names the target view.
  const adbSubEntries: ListEntry[] = useMemo(() => {
    if (!isAdbCmd || (parsedCommand?.arg ?? "").trim() !== "") return [];
    return ADB_SUB_ROWS.map((r) => ({ keyword: `adb ${r.word}`, description: t(r.key) })).map((e) => ({
      kind: "command-suggestion" as const,
      data: { keyword: e.keyword, syntax: e.keyword, description: e.description, completion: e.keyword },
    }));
  }, [isAdbCmd, parsedCommand, t]);

  const snitchSubEntry: ListEntry | null = useMemo(() => {
    if (!isSnitchCmd) return null;
    const mapMode = /\b(map|conn|show|world)/i.test(parsedCommand?.arg ?? "");
    return mapMode
      ? {
          kind: "command-suggestion",
          data: {
            keyword: "snitch",
            syntax: "snitch",
            description: t("cmd.snitch.sub_apps"),
            completion: "snitch",
          },
        }
      : {
          kind: "command-suggestion",
          data: {
            keyword: "snitch map",
            syntax: "snitch map",
            description: t("cmd.snitch.sub_map"),
            completion: "snitch map",
          },
        };
  }, [isSnitchCmd, parsedCommand, t]);

  // `shazam` has two views (recognize + history). Surface the OTHER as a
  // visible sub-row so `shazam history` is discoverable without knowing the
  // keyword (same pattern as snitchSubEntry). Enter runs it; Tab autocompletes.
  const shazamSubEntries: ListEntry[] = useMemo(() => {
    if (!isShazamCmd) return [];
    const view = shazamView(parsedCommand?.arg, parsedCommand?.spec.keyword);
    return SHAZAM_VIEWS.filter((v) => v.view !== view).map(
      (v): ListEntry => ({
        kind: "command-suggestion",
        data: {
          keyword: v.completion,
          syntax: v.completion,
          description: t(v.descKey),
          completion: v.completion,
        },
      }),
    );
  }, [isShazamCmd, parsedCommand, t]);

  // Wrapped once per clip-list change, not on every `combined` rebuild
  // (query, snippets, command rows… each rebuilt all ~1000 wrappers).
  const clipRows = useMemo(
    () => filteredClips.map(clipRow),
    [filteredClips],
  );

  // ── Argument completion — data (v0.214.0) ─────────────────────────────
  // For commands with parameters, the fixed argument words complete. The
  // candidates become selectable ROWS in the list below, so this is built
  // BEFORE `combined`. The inline ghost + Tab/→ shortcut live further down
  // (they follow the selected row). Registry + rules: lib/arg-complete.ts.
  // Rows for enumerated args only — free-value commands (`iris`, `timer`, …)
  // keep just the ghost (FREE_VALUE_ARG_KINDS) so Enter never hijacks a
  // custom number.
  const [argUsage, setArgUsage] = useState<{ usage: ArgUsage; now: number }>(() => {
    try {
      const raw = localStorage.getItem(ARG_USAGE_KEY);
      return { usage: raw ? (JSON.parse(raw) as ArgUsage) : {}, now: Date.now() };
    } catch {
      return { usage: {}, now: Date.now() };
    }
  });
  // Live value lists for completion slots (artists of the Spotify history),
  // loaded the first time a slot needs them.
  const [argSources, setArgSources] = useState<Partial<Record<string, readonly ArgOption[]>>>({});
  // The command comes from the first word as typed — not only from the
  // parsed command, which is null for `wakelock ` (a required argument is
  // still missing — exactly when completion helps most). lookupKeyword is an
  // EXACT match, so a non-null argSpec means the first word IS this command:
  // the argument completion applies regardless of which row is selected.
  const argSpec = useMemo(() => {
    const word = query.trimStart().split(/\s/)[0] ?? "";
    const spec = word ? lookupKeyword(word) : undefined;
    return spec && isCommandAvailable(spec) ? spec : null;
  }, [query]);
  // The completer (registry + rules) loads with the first recognised command
  // word — not needed before, and the start-up chunk has a budget.
  const [argMod, setArgMod] = useState<typeof import("./lib/arg-complete") | null>(null);
  useEffect(() => {
    if (argSpec && !argMod) void import("./lib/arg-complete").then(setArgMod);
  }, [argSpec, argMod]);
  const argCtx = useMemo(
    () => ({
      sources: argSources,
      usage: argUsage.usage,
      now: argUsage.now,
      // Dictation: offer what the next Enter should do first.
      prefer: isLiveRecording(liveJob) ? ["--stop", "--start"] : ["--start", "--stop"],
    }),
    [argSources, argUsage, liveJob],
  );
  const argComplete = useMemo(
    () => (argMod && argSpec ? argMod.completeArg(argSpec.kind, query, argCtx) : null),
    [argMod, argSpec, query, argCtx],
  );
  const neededSource = argMod && argSpec ? argMod.missingSource(argSpec.kind, query, argCtx) : null;
  useEffect(() => {
    if (!argMod || !neededSource) return;
    const key = neededSource;
    const load: Promise<readonly ArgOption[]> | null =
      key === argMod.SOURCE_SPOTIFY_ARTISTS
        ? spotifyTopArtists(300).then((list) =>
            list.map((a) => ({ value: a.artist, hint: t("spotify.plays_hint", { n: a.plays }) })),
          )
        : key === argMod.SOURCE_GITHUB_REPOS
          ? githubDashboard("all", "stars").then((d) =>
              (d?.rows ?? []).map((r) => ({ value: r.name, hint: `★ ${r.stars}${r.private ? " · private" : ""}` })),
            )
          : null;
    if (!load) return;
    let cancelled = false;
    void load
      .then((list) => {
        if (!cancelled) setArgSources((s) => ({ ...s, [key]: list }));
      })
      .catch(() => undefined);
    return () => {
      cancelled = true;
    };
  }, [argMod, neededSource]);
  // Suggestions become rows once the user is in argument territory — a space
  // after the keyword (so a bare `spotify` keeps its command row + ghost and
  // Enter still opens its panel). The list is the ONE suggestion surface:
  // ↑/↓ browse it, Tab/→ fill the selected word, Enter fills and — when the
  // word ends the command — runs it (see `activate`). Free-value commands
  // (`iris`, `pwgen`, …) and a ready Spotify control keep their rows hidden
  // so Enter never hijacks a typed number; Tab opens them on request
  // (`argMenuFor` = the line the menu was opened on, closed by typing or Esc).
  const [argMenuFor, setArgMenuFor] = useState<string | null>(null);
  const argMenuOpen = argMenuFor !== null && argMenuFor === query;
  const argSuggestionEntries: ListEntry[] = useMemo(() => {
    if (!argMod || !argSpec) return [];
    const { cands, range } = argMod.suggestionRows(argSpec.kind, query, argComplete, argMenuOpen);
    return cands.map(
      (c): ListEntry => ({
        kind: "arg-suggestion",
        data: {
          value: c.value,
          hint: c.hint,
          completion: c.completion,
          hasNext: !!c.hasNext,
          ...(!range && c.fix && argComplete ? { fix: argComplete.partial.trim() } : {}),
        },
      }),
    );
  }, [argMod, argSpec, argComplete, argMenuOpen, query]);

  const combined: ListEntry[] = useMemo(() => {
    if (isKillMode) return killTargetEntries;
    if (isMemeMode) return memeEntries;
    if (isClownMode) return clownEntries;
    if (helpTarget?.kind === "index") return helpEntries;
    if (isFigletMode) return figletEntries;
    // Pinned-only browser: just the pinned clips (still query-filtered), and
    // nothing else — no commands, snippets, launcher hits or calc rows.
    if (pinnedOnly) {
      return pinnedClips(filteredClips).map(clipRow);
    }
    // Argument suggestions take over the whole list (like the kill/meme
    // pickers) so ↓/↑ walk through the options instead of dropping into the
    // clipboard history — the whole point of this mode. Only when a command
    // with enumerated parameters is being typed (inArgTerritory + candidates);
    // bare keywords and free-value commands fall through to the normal list.
    if (argSuggestionEntries.length > 0) return argSuggestionEntries;
    return [
      // Custom commands have the HIGHEST priority. A complete command
      // (commandEntry) takes the top slot, and partial command *suggestions*
      // rank right below it — both above the app-launcher hit. Otherwise an
      // app with the same name (typing `term` fuzzy-matches Terminal.app)
      // would outrank the `terminal` command and you'd launch the app
      // instead of opening a terminal in the current Finder folder.
      // For `weather <partial>`, the matching-city suggestions REPLACE the raw
      // command row (whose Enter would just fetch the partial and fail), so the
      // top city is the default selection → Enter/Tab completes it. A city not
      // in the list yields no suggestions → the normal command row runs (and
      // OpenWeather tries the typed name).
      ...(weatherCitySuggestionEntries.length > 0
        ? weatherCitySuggestionEntries
        : convertParse.kind === "partial" && convertSuggestionEntries.length > 0
          ? convertSuggestionEntries
          : commandEntry
            ? [commandEntry]
            : []),
      // An automation's own keyword ranks like a complete command (above
      // suggestions and the app hit); its fuzzy suggestions join the
      // command suggestions.
      ...(automationRunEntry ? [automationRunEntry] : []),
      ...(convertParse.kind !== "partial" ? convertSuggestionEntries : []),
      ...(snitchSubEntry ? [snitchSubEntry] : []),
      ...adbSubEntries,
      ...shazamSubEntries,
      ...suggestionEntries,
      ...automationSuggestionEntries,
      ...(socialEntry ? [socialEntry] : []),
      ...(repoUrlRow ? [repoUrlRow] : []),
      ...(qrLinkRow ? [qrLinkRow] : []),
      ...(openerEntry ? [openerEntry] : []),
      // EVERY keyword-triggered custom command outranks the app-launcher hit.
      // These dedicated command rows (bruno/pwgen/bpm/2fa+otp/rz) must therefore
      // come BEFORE `appEntry` — otherwise an app whose name fuzzy-matches the
      // keyword wins (e.g. the "OTP Manager" app beating the `otp` command, or
      // Terminal.app beating `terminal`). Custom commands ALWAYS have priority.
      ...(brunoEntry ? [brunoEntry] : []),
      ...(pwgenEntry ? [pwgenEntry] : []),
      ...(xhypeEntry ? [xhypeEntry] : []),
      ...(bpmEntry ? [bpmEntry] : []),
      ...(equalizerEntry ? [equalizerEntry] : []),
      ...(totpManageEntry ? [totpManageEntry] : []),
      ...(totpSubEntry ? [totpSubEntry] : []),
      ...totpAutocompleteEntries,
      ...resizePresetEntries,
      ...fakerCatalogEntries,
      ...secPresetEntries,
      ...(appEntry ? [appEntry] : []),
      // Directly below the app: the typed text itself, transformable.
      ...(typedTextRow ? [typedTextRow] : []),
      // Settings jumps sit right after the app-launcher hit: both are
      // NAVIGATION, and clips below stay the primary result set.
      ...settingsSectionEntries,
      ...finderFileEntries,
      ...(calcResult ? [{ kind: "calc", data: calcResult } as ListEntry] : []),
      ...(convertResult ? [{ kind: "calc", data: convertResult } as ListEntry] : []),
      ...(colorResult ? [{ kind: "color", data: colorResult } as ListEntry] : []),
      ...matchingSnippets.map((s): ListEntry => ({ kind: "snippet", data: s })),
      ...clipRows,
    ];
  }, [
    isKillMode,
    killTargetEntries,
    isMemeMode,
    memeEntries,
    isClownMode,
    clownEntries,
    isFigletMode,
    figletEntries,
    helpTarget,
    helpEntries,
    pinnedOnly,
    argSuggestionEntries,
    commandEntry,
    automationRunEntry,
    automationSuggestionEntries,
    snitchSubEntry,
    adbSubEntries,
    shazamSubEntries,
    suggestionEntries,
    socialEntry,
    qrLinkRow,
    repoUrlRow,
    openerEntry,
    appEntry,
    typedTextRow,
    brunoEntry,
    pwgenEntry,
    bpmEntry,
    xhypeEntry,
    equalizerEntry,
    totpManageEntry,
    totpSubEntry,
    totpAutocompleteEntries,
    resizePresetEntries,
    weatherCitySuggestionEntries,
    convertSuggestionEntries,
    convertParse,
    settingsSectionEntries,
    fakerCatalogEntries,
    secPresetEntries,
    finderFileEntries,
    calcResult,
    convertResult,
    colorResult,
    matchingSnippets,
    filteredClips,
    clipRows,
  ]);

  // Social download: Tab toggles video↔audio for a selected YouTube `social`
  // row; the global Enter bumps `socialRunSignal` so the preview bar runs the
  // chosen mode (and shows its progress animation). `socialMode` drives the
  // highlighted button in the preview.
  const [socialMode, setSocialMode] = useState<"video" | "audio">("video");
  const [socialRunSignal, setSocialRunSignal] = useState(0);
  const selectedSocial =
    combined[selected]?.kind === "social" ? combined[selected] : null;
  const selectedSocialUrl =
    selectedSocial?.kind === "social" ? selectedSocial.data.url : null;
  const selectedSocialIsYt =
    selectedSocial?.kind === "social" && selectedSocial.data.platform === "youtube";
  // Reset to video whenever the selected social URL changes (new suggestion).
  useEffect(() => {
    setSocialMode("video");
  }, [selectedSocialUrl]);
  // Tab (capture phase, before useKeyboardNav's bubble handler) flips the mode.
  useEffect(() => {
    if (!selectedSocialIsYt || gameMode) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Tab") return;
      if (e.metaKey || e.ctrlKey || e.altKey) return;
      e.preventDefault();
      e.stopPropagation();
      setSocialMode((m) => (m === "video" ? "audio" : "video"));
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [selectedSocialIsYt, gameMode]);

  // Tab flips Angestellter ↔ Unternehmer while the bruno row is selected.
  // ⚠️ Until now the ONLY way to change mode was retyping the amount with or
  // without the `f` suffix — the calculation was reachable but the switch was
  // not. Capture phase + `stopPropagation`, exactly like the social toggle
  // above, so `useKeyboardNav`'s bubble handler never sees the Tab.
  const selectedIsBruno = combined[selected]?.kind === "bruno";
  useEffect(() => {
    if (!selectedIsBruno || gameMode) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Tab") return;
      if (e.metaKey || e.ctrlKey || e.altKey) return;
      e.preventDefault();
      e.stopPropagation();
      setQuery((q) => toggleSelfMode(q));
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [selectedIsBruno, gameMode]);

  // ← / → cycle through openers while the opener row is selected. Only
  // wired when that's actually true so the search-bar input's normal
  // cursor-movement on Left/Right still works for every other row.
  // Boolean dep (not `combined`) keeps the listener stable across the
  // 60×/sec re-renders that happen while the user types.
  const selectedIsOpener = combined[selected]?.kind === "opener";
  useEffect(() => {
    if (!selectedIsOpener) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "ArrowRight" && e.key !== "ArrowLeft") return;
      if (e.shiftKey || e.metaKey || e.ctrlKey || e.altKey) return;
      e.preventDefault();
      e.stopPropagation();
      const delta = e.key === "ArrowRight" ? 1 : -1;
      const n = openers?.length ?? 0;
      if (n === 0) return;
      setOpenerDir(delta);
      setOpenerIndex((cur) => (cur === null ? 0 : (((cur + delta) % n) + n) % n));
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [selectedIsOpener, openers]);

  // Cmd+1…4 (macOS) / Ctrl+1…4 (Win/Linux) while a `pwgen` entry is
  // selected → switch mode + regenerate (no copy, no popup-hide). The
  // user keeps tapping until they see a password they like, then
  // presses Enter to copy + hide. Reuses the `pwgenMode` + `pwgenSeed`
  // state — the existing useMemo at line ~562 re-derives the password
  // from `(query, pwgenMode, pwgenSeed)`, so bumping the seed *and*
  // the mode triggers a fresh generation.
  //   ⌘/Ctrl+1 → all chars
  //   ⌘/Ctrl+2 → alphanumeric (no symbols)
  //   ⌘/Ctrl+3 → dictionary (English words + digit padding)
  //   ⌘/Ctrl+4 → leetspeak
  // Uses `e.code` (Digit1…4) instead of `e.key` so this still works on
  // German Mac keyboards where Alt+1 would otherwise type `¡`.
  //
  // **0.43.4 change:** moved from Alt+1…4 to Cmd/Ctrl+1…4 specifically
  // to dodge the collision with the default text-expander hotkey
  // (`Alt+Digit1`). Alt+1 was forwarded through a Tauri event since the
  // Carbon dispatcher swallowed the keydown; now there's no collision
  // and the keydown reaches the webview directly for all four digits.
  //
  // No collision with `TransformBar`'s Cmd/Ctrl+1…9 (text transforms)
  // because that listener is only mounted when the selected entry is a
  // *text* row — pwgen rows have no text content, so the transform
  // listener is unmounted and Cmd/Ctrl+1…4 is free.
  const selectedPwgen =
    combined[selected]?.kind === "pwgen"
      ? (combined[selected] as Extract<(typeof combined)[number], { kind: "pwgen" }>)
      : null;
  useEffect(() => {
    if (!selectedPwgen) return;
    const codeToMode: Record<string, PwgenMode> = {
      Digit1: "all",
      Digit2: "alnum",
      Digit3: "dict",
      Digit4: "leet",
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.repeat) return;
      // CmdOrCtrl semantic: Cmd alone on macOS, Ctrl alone elsewhere.
      // Reject the other modifier so we don't fire on accidental
      // Cmd+Ctrl combos, and reject Alt+Shift to keep digit-typing
      // shortcuts free.
      const modOk = IS_MAC ? e.metaKey && !e.ctrlKey : e.ctrlKey && !e.metaKey;
      if (!modOk || e.altKey || e.shiftKey) return;
      const newMode = codeToMode[e.code];
      if (!newMode) return;
      e.preventDefault();
      e.stopPropagation();
      setPwgenMode(newMode);
      setPwgenSeed((s) => s + 1);
      console.info(
        `pwgen → ${IS_MAC ? "Cmd" : "Ctrl"}+${e.code.slice(-1)} switched to ${newMode} + regenerated`,
      );
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [selectedPwgen]);

  // Belt-and-suspenders: if a user has a global expander / direct-slot
  // hotkey on a Cmd/Ctrl+Digit1…4 combo (unusual but possible) the
  // Carbon dispatcher would still swallow the keydown before our JS
  // handler sees it. The Rust handler forwards the hotkey string via
  // `expander-hotkey-forwarded` whenever it fires while we own focus —
  // route Cmd+Digit1…4 / Ctrl+Digit1…4 to the same mode-switch path.
  // The handler reads `selectedPwgen` through a ref: the listener is
  // subscribed once (empty deps), so a direct capture would be a stale
  // closure permanently stuck on the initial `null` (dead code); a deps
  // array would re-subscribe on every keystroke instead.
  const selectedPwgenRef = useRef(selectedPwgen);
  useEffect(() => {
    selectedPwgenRef.current = selectedPwgen;
  }, [selectedPwgen]);
  useTauriEvent<string>("expander-hotkey-forwarded", (e) => {
    if (!selectedPwgenRef.current) return;
    const hotkey = e.payload;
    const m = hotkey.match(/^(Cmd|Ctrl)\+Digit([1-4])$/i);
    if (!m) return;
    const digit = Number(m[2]) as 1 | 2 | 3 | 4;
    const modes: PwgenMode[] = ["all", "alnum", "dict", "leet"];
    const newMode = modes[digit - 1];
    setPwgenMode(newMode);
    setPwgenSeed((s) => s + 1);
    console.info(`pwgen ← forwarded ${hotkey} → ${newMode} + regenerated`);
  });

  // Tab / → autocomplete on a focused `command-suggestion` row. Fills
  // `query` with the suggestion's `completion` (e.g. `rz 1920x1080`)
  // and parks the caret at the end so the user can keep editing
  // *before* hitting Enter to run. → only intercepts when the caret
  // is already at the end of the input — otherwise → still moves
  // the caret within the typed text as normal.
  const selectedSuggestion =
    combined[selected]?.kind === "command-suggestion" ? combined[selected] : null;
  useEffect(() => {
    if (!selectedSuggestion || gameMode) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Tab" && e.key !== "ArrowRight") return;
      if (e.shiftKey || e.metaKey || e.ctrlKey || e.altKey) return;
      const input = searchRef.current;
      if (!input) return;
      if (e.key === "ArrowRight") {
        const atEnd =
          input.selectionStart === input.value.length &&
          input.selectionEnd === input.value.length;
        if (!atEnd) return;
      }
      if (selectedSuggestion.kind !== "command-suggestion") return;
      const completion = selectedSuggestion.data.completion;
      if (completion === input.value) return; // nothing to fill
      e.preventDefault();
      e.stopPropagation();
      setQuery(completion);
      // `alias`: autocompleting is already the intent to build one — hand the
      // focus straight to the panel's COMMAND field instead of parking the
      // caret in the search bar (user request v0.128.0).
      if (/^alias(\s|$)/.test(completion)) {
        setAliasMode(true);
        setAliasFocus(true);
        return;
      }
      requestAnimationFrame(() => {
        searchRef.current?.focus();
        const len = completion.length;
        searchRef.current?.setSelectionRange(len, len);
      });
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [selectedSuggestion, gameMode]);

  // ── Argument completion — UI (v0.207.0; rows v0.214.0; list-only v0.218.0)
  // The data (argComplete, argSuggestionEntries) is built above `combined`
  // because the candidates are selectable ROWS in the list. Here live the
  // inline ghost and the keys. The list is the only suggestion surface — no
  // floating hint, no zsh-style cycling inside the input:
  //   rows visible → Tab/→ fill the selected row (Enter: see `activate`);
  //   no rows yet  → Tab opens them (`keyword ` / the free-value menu),
  //                  → takes the ghost word directly (fish-style).
  // The ghost follows the selected row, so ghost, row and Enter agree.
  const selectedArgRow =
    argSuggestionEntries.length > 0 && combined[selected]?.kind === "arg-suggestion"
      ? combined[selected]
      : null;
  const completionHint: CompletionHint | null = useMemo(() => {
    if (selectedArgRow && selectedArgRow.kind === "arg-suggestion") {
      const d = selectedArgRow.data;
      return {
        ghost: d.fix || !argMod
          ? ""
          : argMod.ghostSuffix(query, { value: d.value, hint: d.hint, completion: d.completion }),
      };
    }
    if (!argComplete || argComplete.candidates.length === 0) return null;
    const first = argComplete.candidates[0];
    // A typo fix replaces the typed word — there is nothing to append.
    return { ghost: first.fix || !argMod ? "" : argMod.ghostSuffix(query, first) };
  }, [argMod, selectedArgRow, argComplete, query]);
  const putCaretAtEnd = useCallback((line: string) => {
    requestAnimationFrame(() => {
      searchRef.current?.focus();
      searchRef.current?.setSelectionRange(line.length, line.length);
    });
  }, []);
  // Fill the chosen argument word into the search bar (+ a trailing space
  // when it has further options so the next level appears).
  const fillArg = useCallback((completion: string, hasNext: boolean) => {
    const next = completion + (hasNext ? " " : "");
    setQuery(next);
    putCaretAtEnd(next);
  }, [putCaretAtEnd]);
  // Reach the selected arg row from the global key handler without
  // re-subscribing the listener every render (`combined` is a fresh array
  // each render). Written in an effect, never during render.
  const selectedArgRef = useRef<{ completion: string; hasNext: boolean } | null>(null);
  useEffect(() => {
    const sel = combined[selected];
    selectedArgRef.current =
      argSuggestionEntries.length > 0 && sel?.kind === "arg-suggestion"
        ? { completion: sel.data.completion, hasNext: sel.data.hasNext }
        : null;
  }, [combined, selected, argSuggestionEntries]);
  useEffect(() => {
    if (gameMode) return;
    const rows = argSuggestionEntries.length > 0;
    if (!rows && !argComplete) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.defaultPrevented) return;
      if (e.key === "Escape" && argMenuOpen) {
        // Esc closes a menu Tab opened — one step back, not the popup.
        e.preventDefault();
        e.stopPropagation();
        setArgMenuFor(null);
        return;
      }
      const tab = e.key === "Tab";
      if (!tab && e.key !== "ArrowRight") return;
      if (e.shiftKey || e.metaKey || e.ctrlKey || e.altKey) return;
      const input = searchRef.current;
      if (!input) return;
      if (!tab) {
        // → only takes a visible ghost, and only from the end of the line.
        const atEnd = input.selectionStart === input.value.length && input.selectionEnd === input.value.length;
        if (!atEnd || !completionHint?.ghost) return;
      }
      if (rows) {
        const sel = selectedArgRef.current;
        if (!sel) return;
        e.preventDefault();
        e.stopPropagation();
        fillArg(sel.completion, sel.hasNext);
        return;
      }
      if (!argMod || !argSpec) return;
      if (!tab) {
        const first = argComplete?.candidates[0];
        if (!first) return;
        e.preventDefault();
        e.stopPropagation();
        fillArg(first.completion, first.hasNext ?? false);
        return;
      }
      // Tab with no rows yet: open them in the list.
      const open = argMod.tabOpens(argSpec.kind, input.value, argComplete);
      if (!open) return;
      e.preventDefault();
      e.stopPropagation();
      setQuery(open.line);
      setArgMenuFor(open.menu ? open.line : null);
      putCaretAtEnd(open.line);
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [argMod, argSpec, argComplete, argMenuOpen, completionHint, gameMode, argSuggestionEntries, fillArg, putCaretAtEnd]);

  // Tab / → on a selected figlet-font row fills `@font` into the search bar
  // (rz-preset semantics) so the user can keep tweaking the text before Enter.
  const selectedFigletFont =
    isFigletMode && combined[selected]?.kind === "figlet-font" ? combined[selected] : null;
  useEffect(() => {
    if (!selectedFigletFont || gameMode) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Tab" && e.key !== "ArrowRight") return;
      if (e.shiftKey || e.metaKey || e.ctrlKey || e.altKey) return;
      const input = searchRef.current;
      if (!input) return;
      if (e.key === "ArrowRight") {
        const atEnd =
          input.selectionStart === input.value.length &&
          input.selectionEnd === input.value.length;
        if (!atEnd) return;
      }
      if (selectedFigletFont.kind !== "figlet-font") return;
      const keyword = parsedCommand?.spec.keyword ?? "figlet";
      const completion = [keyword, figletParsed.text, `@${selectedFigletFont.data.name}`]
        .filter(Boolean)
        .join(" ");
      if (completion === input.value) return;
      e.preventDefault();
      e.stopPropagation();
      setQuery(completion);
      requestAnimationFrame(() => {
        searchRef.current?.focus();
        searchRef.current?.setSelectionRange(completion.length, completion.length);
      });
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [selectedFigletFont, gameMode, parsedCommand, figletParsed.text]);

  useEffect(() => {
    setSelected(0);
  }, [query, entries.length]);

  // Selecting a different row (or typing) closes the inline editor. Without
  // this, clicking another row while editing would hide the editor but leave
  // `snippetEditingId` set — and the list navigation gate would stay closed.
  useEffect(() => {
    setSnippetEditingId(null);
  }, [selected, query]);

  // Cmd/Ctrl+E on a selected snippet row → edit it inline in the preview.
  useEffect(() => {
    if (activeTab !== "history" || snippetEditingId !== null) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "e" || !(e.metaKey || e.ctrlKey)) return;
      const target = combined[selected];
      if (target?.kind !== "snippet") return;
      e.preventDefault();
      e.stopPropagation();
      setSnippetEditingId(target.data.id);
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [activeTab, snippetEditingId, combined, selected]);

  // Cmd/Ctrl+R while a `faker` command row is selected → reroll (new seed).
  // Preventing default also stops the webview from reloading.
  useEffect(() => {
    if (activeTab !== "history") return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "r" || !(e.metaKey || e.ctrlKey) || e.shiftKey || e.altKey) return;
      const target = combined[selected];
      if (target?.kind !== "command" || target.data.commandKind !== "faker") return;
      e.preventDefault();
      e.stopPropagation();
      setFakerReroll((n) => n + 1);
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [activeTab, combined, selected]);

  // Cmd/Ctrl+Enter on a `sec` command row → terminal hand-off (opt-in). Sharp
  // presets confirm first (always, regardless of auto-enter). Inspector Rust
  // opens the terminal with the command inserted — it runs no tool itself.
  useEffect(() => {
    if (activeTab !== "history") return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Enter" || !(e.metaKey || e.ctrlKey)) return;
      const target = combined[selected];
      if (target?.kind !== "command" || target.data.commandKind !== "sec") return;
      e.preventDefault();
      e.stopPropagation();
      const parsed = parseSecCommand(
        target.data.rawInput.split(/\s+/)[0] || "sec",
        target.data.arg,
        secCat,
        secDef,
      );
      if (parsed.kind !== "built") return;
      void (async () => {
        if (parsed.sharp) {
          const ok = await confirmDialog(
            t("sec.confirm", { tool: parsed.tool.name, command: parsed.command, tags: parsed.tags.join(", ") }),
            t("sec.confirm_title"),
          );
          if (!ok) return;
        }
        try {
          await secOpenInTerminal(parsed.command, secDef.auto_enter);
          await hidePopup();
        } catch (err) {
          // macOS-only; elsewhere the command is already copyable via Enter.
          setPasteError("other");
          console.error("sec hand-off failed", err);
        }
      })();
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [activeTab, combined, selected, secCat, secDef, hidePopup, t]);

  // Enter-while-unfocused (close_on_blur OFF): the native `esc_watch` tap emits
  // this because the webview can't see the key while another app holds focus.
  // Activate the currently-selected row (paste the clip/snippet), exactly as a
  // focused Enter would — the paste path hides the popup, so the overlay closes.
  // Reads the LATEST activate(selected) via a ref so the `[]`-dep listener never
  // goes stale as the selection changes.
  const activateSelectedRef = useRef<() => void>(() => {});
  useTauriEvent("popup-activate-selected", () => activateSelectedRef.current(), []);

  // Esc-while-unfocused: the same native tap emits this instead of hiding the
  // window directly from Rust (v0.126.1) — routing through `hidePopup` plays
  // the CRT power-off like every other close (the direct hide snapped the
  // overlay away without the signature animation). WAAPI runs fine in a
  // visible-but-unfocused webview; the in-flight/show-generation guards in
  // `hidePopup` apply as usual. Rust keeps a 1.2 s native fallback in case
  // this handler never runs (wedged webview).
  useTauriEvent("popup-dismiss", () => void hidePopup(), [hidePopup]);

  // Handle window-shown (hotkey): reset to history tab. v0.38.2+:
  // these use `useTauriEvent` instead of the inline let-then-async
  // pattern — the hook guards against the unmount-before-listen-
  // resolves race that would otherwise leak listeners across the
  // app's lifetime.
  useTauriEvent("window-shown", () => {
    showGenRef.current += 1; // invalidate any in-flight hide (see hidePopup)
    // A fresh open is always expanded — if it was hidden while collapsed,
    // restore the window to its expanded size + clear the collapsed state.
    if (collapsedRef.current) {
      collapsedRef.current = false;
      setCollapsed(false);
      const e = expandedSizeRef.current ?? { w: 700, h: 500 };
      void getCurrentWebviewWindow().setSize(new LogicalSize(e.w, e.h)).catch(() => undefined);
      void setSuppressHide(false).catch(() => undefined);
    }
    setActiveTab("history");
    setQuery("");
    setSelected(0);
    // A meeting, dictation or file transcription still running reopens its
    // panel, so stopping it or changing its settings is one look away. Only
    // while the line is still empty — never over what the user started typing.
    void activeTranscription()
      .then((kind) => {
        const q = resumeQuery(kind);
        if (q) setQuery((cur) => (cur === "" ? q : cur));
      })
      .catch(() => undefined);
    // Staggered list entrance (v0.88.0): cascade the visible rows in on each
    // popup OPEN (never per keystroke). The class is removed after the
    // animation so later virtualizer updates render instantly.
    setListEntrance(true);
    // Clear the previous open's timer: a quick close→reopen otherwise let the
    // OLD timeout cut the new entrance short.
    window.clearTimeout(listEntranceTimerRef.current);
    listEntranceTimerRef.current = window.setTimeout(
      () => setListEntrance(false),
      effectiveCrtMs() + 120,
    );
    // Reconcile the footer keep-awake LED to the true state on every open.
    // `wakelock on` / `caffeine on` hide the popup before the footer can
    // observe the `wakelock-changed` event, so re-fetch here — guarantees
    // the status shows next time the popup opens, regardless of the keyword
    // used (or an external change). Same robustness as the timer count.
    void wakelockGet()
      .then(applyWakelockStatus)
      .catch(() => undefined);
    // CRT TV power-ON — the popup's signature open: a bright dot blooms out
    // of the tube, snaps into a scanline, and the shell stretches out of it.
    // Re-played on every open; no-op under prefers-reduced-motion.
    // Started SYNCHRONOUSLY, not inside the rAF below (v0.107.0): WAAPI does
    // not need a frame boundary, and waiting for one delayed the whole reveal
    // by a full frame (~8–16 ms) on the single path where latency is felt
    // most. Focus keeps its rAF — the input must exist and be laid out.
    playCrtOn(shellRef.current, effectiveCrtMs());
    crtHiddenRef.current = false;
    requestAnimationFrame(() => {
      searchRef.current?.focus();
      searchRef.current?.select();
    });
  });

  // Unveil guard (2026-09-27, "overlay sometimes doesn't appear"). The shell
  // is primed invisible while hidden and only `window-shown` powers it on. If
  // the window ever becomes visible WITHOUT that event, the popup is an
  // invisible always-on-top window: the hotkey sees it as open (so the press
  // "does nothing") and it swallows clicks over its area. WebKit reports the
  // window's visibility to the page, so react to it becoming visible or
  // focused — after a beat, so a normal open's own window-shown wins first.
  useEffect(() => {
    let timer: number | undefined;
    const check = () => {
      window.clearTimeout(timer);
      timer = window.setTimeout(() => {
        if (!crtHiddenRef.current || hidingRef.current || document.hidden) return;
        crtHiddenRef.current = false;
        playCrtOn(shellRef.current, effectiveCrtMs());
      }, 180);
    };
    const onVis = () => {
      if (!document.hidden) check();
    };
    document.addEventListener("visibilitychange", onVis);
    window.addEventListener("focus", check);
    return () => {
      window.clearTimeout(timer);
      document.removeEventListener("visibilitychange", onVis);
      window.removeEventListener("focus", check);
    };
  }, []); // eslint-disable-line react-hooks/exhaustive-deps

  // The meeting hotkey hit something only the app can resolve (model not
  // downloaded, no microphone access): show the meeting panel.
  useTauriEvent("open-meeting", () => {
    setActiveTab("history");
    setQuery("meeting");
  });

  // Handle tray "Manage Snippets": switch to snippets tab.
  useTauriEvent(
    "open-snippets-tab",
    () => {
      setActiveTab("snippets");
      void refreshSnippets();
    },
    [refreshSnippets],
  );

  // Cloud sync applied remote snippet changes in the background: reload the
  // list and bump the search-preview revision so open previews re-read.
  useTauriEvent(
    "snippets-synced",
    () => {
      void refreshSnippets();
    },
    [refreshSnippets],
  );

  // Handle tray "Manage Notes": switch to notes tab.
  useTauriEvent(
    "open-notes-tab",
    () => {
      setActiveTab("notes");
      void refreshNotes();
    },
    [refreshNotes],
  );

  // Ctrl+Shift+Alt+H global hotkey: open the Timesheet (time-tracking) tab.
  useTauriEvent("open-timesheet-tab", () => {
    setActiveTab("timesheet");
  });

  // Tray → "Settings" quick action.
  useTauriEvent("open-settings-tab", () => {
    setActiveTab("settings");
  });

  // A Shazam recognition finished. It runs in the backend, so it keeps going
  // even after the overlay is closed — when that happens (panel closed), a
  // match surfaces as a status toast so you see it kept listening. If the
  // panel is open it shows the result itself (no toast).
  useTauriEvent<ShazamDone>("shazam-done", (e) => {
    if (shazamModeRef.current !== null) return; // panel open → it handles it
    const m = e.payload?.matched;
    if (!m) return; // background no-match / error: stay silent
    void showStatusToast("shazam", true, `🎵 ${m.title}`, m.artist);
  });

  // `shazam lyrics` finished in the background: the lyrics are already in the
  // clipboard — say so (or that there were none) when the panel is closed.
  useTauriEvent<LyricsCapture>("lyrics-done", (e) => {
    if (shazamModeRef.current !== null) return; // panel open → it shows it
    const m = e.payload?.matched;
    if (!m) return;
    void showStatusToast(
      "shazam",
      !!e.payload.copied,
      e.payload.copied ? t("shazam.lyrics_toast_copied") : t("shazam.lyrics_toast_none"),
      `${m.title} – ${m.artist}`,
    );
  });

  // Clean scan/execute finished. Jobs run in the backend and survive Esc —
  // when the panel is closed, surface a status toast (scan ready / cleaned /
  // failed). Open panel handles the result itself (no toast duplication).
  // Transcription job: one subscription for the whole app. The panel renders
  // the snapshot; when the job ends while the panel is closed, a status toast
  // reports it (the open panel shows the result itself).
  useEffect(() => {
    void transcribeStatus()
      .then((j) => {
        if (j) setTranscribeJob((cur) => cur ?? j);
      })
      .catch(() => undefined);
  }, []);
  // Start a run. The progress event can overtake the invoke's answer, so the
  // returned first snapshot never replaces a newer one of the same job.
  const startTranscribe = useCallback(async (arg: string) => {
    try {
      const j = await transcribeRun(arg);
      setTranscribeJob((cur) => (cur && cur.id === j.id ? cur : j));
    } catch (e) {
      if (String(e) !== TRANSCRIBE_BUSY) console.warn("transcribe:", e);
    }
  }, []);
  // Files dropped onto the panel run with the command's flags (`--format`,
  // `--copy`, `--language`), read through a ref so typing doesn't re-arm the
  // panel's drop listener.
  const transcribeArgRef = useRef("");
  const transcribeArgNow = isTranscribeCmd ? (parsedCommand?.arg ?? "") : "";
  useEffect(() => {
    transcribeArgRef.current = transcribeArgNow;
  }, [transcribeArgNow]);
  const dropTranscribe = useCallback(async (paths: string[]) => {
    try {
      const j = await transcribeRunPaths(paths, flagsOnly(transcribeArgRef.current));
      setTranscribeJob((cur) => (cur && cur.id === j.id ? cur : j));
    } catch (e) {
      if (String(e) !== TRANSCRIBE_BUSY) console.warn("transcribe:", e);
    }
  }, []);
  useTauriEvent<TranscribeJob>("transcribe-progress", (e) => {
    // Skip re-rendering the entire 7k-line App while the transcribe panel is
    // closed; opening the panel re-fetches the latest snapshot below.
    if (e.payload && transcribeModeRef.current) setTranscribeJob(e.payload);
  });
  useEffect(() => {
    if (!transcribeMode) return;
    void transcribeStatus()
      .then((j) => {
        if (j) setTranscribeJob(j);
      })
      .catch(() => undefined);
  }, [transcribeMode]);
  useEffect(() => {
    void transcribeLiveStatus()
      .then((j) => {
        if (j) setLiveJob((cur) => cur ?? j);
      })
      .catch(() => undefined);
  }, []);
  useTauriEvent<LiveJob>("transcribe-live", (e) => {
    const j = e.payload;
    if (j) setLiveJob((cur) => nextLiveJob(cur, j, transcribeLiveRef.current));
  });
  // The panel skipped reports while it was not shown: fetch the current one.
  useEffect(() => {
    if (!transcribeLive) return;
    void transcribeLiveStatus()
      .then((j) => {
        if (j) setLiveJob(j);
      })
      .catch(() => undefined);
  }, [transcribeLive]);
  useTauriEvent<LiveDone>("transcribe-live-done", (e) => {
    const d = e.payload;
    if (!d || d.cancelled) return;
    // After the stop, Enter starts the next dictation.
    // Song mode stays song mode for the next start.
    const next = `transcribe ${startArg(modeOfSource(liveJobRef.current?.source))}`;
    setQuery((q) => (/^transcribe\s+--stop\b/.test(q.trim()) ? next : q));
    if (d.insert || transcribeLiveRef.current) return;
    void showStatusToast("transcribe", d.ok, t("trx.live.toast"), d.ok ? t("trx.live.toast_copied") : (d.error ?? ""));
  });
  // Start a dictation: the command flips to `transcribe --stop`, so the next
  // Enter ends it. Errors (busy, bad flag, no Whisper) show in the panel.
  const startDictation = useCallback(async (arg: string) => {
    setLiveStartError(null);
    try {
      const j = await transcribeLiveStart(arg);
      setLiveJob((cur) => (cur && cur.id === j.id ? cur : j));
      setQuery("transcribe --stop");
    } catch (e) {
      const msg = String(e).replace(/^Error:\s*/, "");
      setLiveStartError(msg === TRANSCRIBE_BUSY ? t("trx.live.busy") : msg);
    }
  }, []);
  const stopDictation = useCallback(async () => {
    const j = await transcribeLiveStop().catch(() => null);
    if (j) setLiveJob(j);
  }, []);
  useTauriEvent<TranscribeDone>("transcribe-done", (e) => {
    if (transcribeModeRef.current || !e.payload) return;
    void showStatusToast("transcribe", e.payload.ok, t("transcribe.toast"), e.payload.message);
  });

  useTauriEvent<CleanDone>("clean-done", (e) => {
    if (cleanModeRef.current) return;
    const d = e.payload;
    if (!d) return;
    if (d.kind === "execute" && d.result) {
      const freed = t("clean.toast.freed", { size: formatBytes(d.result.freed_bytes) });
      void showStatusToast(
        "clean",
        true,
        t("clean.toast.cleaned"),
        d.result.errors.length ? `${freed} · ${tn("clean.toast.skipped", d.result.errors.length)}` : freed,
      );
    } else if (d.kind === "scan" && d.view) {
      void showStatusToast(
        "clean",
        true,
        t("clean.toast.scan_ready"),
        t("clean.toast.scan_detail", { size: formatBytes(d.view.total_bytes) }),
      );
    } else if (d.error && d.kind === "execute") {
      void showStatusToast("clean", false, t("clean.toast.failed"), d.error);
    }
  });

  // Backend fires this when the OCR shortcut is pressed but the
  // Screen Recording TCC grant is missing. Switch to Settings (which
  // shows the Permissions overview) and surface a banner so the
  // failure isn't silent.
  useTauriEvent("ocr-permission-needed", () => {
    setOcrPermissionMissing(true);
    setActiveTab("settings");
  });

  // Auto-dismiss the OCR-permission banner after a longer window —
  // 15 s gives the user time to read + click into System Settings.
  useEffect(() => {
    if (!ocrPermissionMissing) return;
    const id = window.setTimeout(() => setOcrPermissionMissing(false), 15000);
    return () => window.clearTimeout(id);
  }, [ocrPermissionMissing]);

  // Backend fires this when the text-expander hotkey is pressed but the
  // Accessibility grant is missing. Switch to Settings (where the
  // Accessibility banner + "Force re-grant" button live) and surface a
  // banner so the failed expansion isn't silent.
  useTauriEvent("expander-permission-needed", () => {
    setExpanderPermissionMissing(true);
    setActiveTab("settings");
  });

  useEffect(() => {
    if (!expanderPermissionMissing) return;
    const id = window.setTimeout(() => setExpanderPermissionMissing(false), 15000);
    return () => window.clearTimeout(id);
  }, [expanderPermissionMissing]);

  // Expander safety-block notifications (v0.34.0+). Backend emits
  // `expander-blocked` with one of:
  //   - "password" : focused field is a password / secure text field;
  //                  we refuse to leak the snippet body into it.
  //   - "secure_input": macOS IsSecureEventInputEnabled is true
  //                     (system-wide secure-input flag — typically a
  //                     sudo prompt). CGEventPost is dropped anyway,
  //                     so we bail loudly instead of failing silently.
  // Surfaced as a 4-second floating toast at the bottom of the popup
  // so the user *knows* the expansion was blocked rather than
  // wondering why nothing happened.
  const [expanderBlocked, setExpanderBlocked] = useState<
    null | "password" | "secure_input" | "terminal" | "terminal-empty"
  >(null);
  useTauriEvent<string>("expander-blocked", (e) => {
    const reason = e.payload;
    if (
      reason === "password" ||
      reason === "secure_input" ||
      reason === "terminal" ||
      reason === "terminal-empty"
    ) {
      setExpanderBlocked(reason);
    }
  });
  useEffect(() => {
    if (!expanderBlocked) return;
    // Terminal banner gets longer dwell time — the popup just opened,
    // user needs to read the hint + decide to search vs. configure
    // a direct-slot. Password / secure-input are dismiss-and-forget.
    const dwell = expanderBlocked.startsWith("terminal") ? 8000 : 4000;
    const id = window.setTimeout(() => setExpanderBlocked(null), dwell);
    return () => window.clearTimeout(id);
  }, [expanderBlocked]);

  // Finder selection hotkey (Ctrl+Shift+F) — backend reads the
  // selection, opens the popup, then fires this event with the items.
  // We switch into "finder-mode": the list is replaced by the files,
  // and `rz <W>x<H>` runs against them via the resize_file IPC.
  // Hidden trigger words (`getshaky`, `rockthebox`, …) and the OCR /
  // expander permission banners share the same overlay-event pattern.
  useEffect(() => {
    // v0.38.2: cancelled-flag pattern — sequential `await`s mean two
    // potential leak points (if component unmounts between them), and
    // even the first listener can leak if we unmount before its
    // promise resolves.
    let cancelled = false;
    let unlistenLoaded: UnlistenFn | undefined;
    let unlistenDenied: UnlistenFn | undefined;
    (async () => {
      const u1 = await listen<FinderFileView[]>("finder-selection-loaded", (e) => {
        setFinderFiles(e.payload ?? []);
        setFinderAutomationDenied(false);
        setActiveTab("history");
        setQuery("");
        setSelected(0);
        requestAnimationFrame(() => searchRef.current?.focus());
      });
      if (cancelled) {
        u1();
        return;
      }
      unlistenLoaded = u1;
      const u2 = await listen("finder-automation-needed", () => {
        setFinderAutomationDenied(true);
        setFinderFiles([]);
        setActiveTab("history");
      });
      if (cancelled) {
        u2();
        return;
      }
      unlistenDenied = u2;
    })();
    return () => {
      cancelled = true;
      unlistenLoaded?.();
      unlistenDenied?.();
    };
  }, []);

  // Reset transient UI on popup-hidden — i.e. *while the window is hidden*,
  // not on the next show. The popup window is hidden, not destroyed, so its
  // React state survives between sessions; resetting on show meant the stale
  // query / tab / selection painted for one frame before the reset applied
  // (a visible flash). Doing it here means the window is already clean when
  // it next becomes visible. (The window-shown handler still re-focuses the
  // search bar + reconciles the wakelock LED.)
  useTauriEvent("popup-hidden", () => {
    setFinderFiles(null);
    setFinderAutomationDenied(false);
    setActiveTab("history");
    setQuery("");
    setSelected(0);
    setPinnedOnly(false);
    setPwgenEditing(false);
    setSnippetEditingId(null);
    // The TOTP overlay is transient too — its Enter-copies-top-match hides the
    // popup, and the next open must start on the normal history view.
    setAutoMode(false);
    setAutoFocus(false);
    setTotpMode(false);
    setConvertMode(false);
    setConvertFocus(false);
    setLocMode(false);
    setLocFocus(false);
    setAdbMode(false);
    setAdbFocus(false);
    setDiskMode(false);
    setDiskFocus(false);
    setSpeedtestMode(false);
    setSpeedtestFocus(false);
    setPulseMode(false);
    setPulseFocus(false);
    setBtsniffMode(false);
    setBtsniffFocus(false);
    setMailcheckMode(false);
    setMailcheckFocus(false);
    setClockMode(false);
    setClockFocus(false);
    setRickMode(false);
    setRickFocus(false);
    setRepoMode(false);
    setRepoFocus(false);
    setNosleepMode(false);
    setNosleepFocus(false);
    setAliasMode(false);
    setAliasFocus(false);
    setSpotifyFocus(false);
    setGithubFocus(false);
    // The transcription itself keeps running — only the view closes.
    setTranscribeMode(false);
    setTranscribeFocus(false);
    // ⚠️ Explicit: a mic panel surviving a click-away hide would keep the
    // native capture running invisibly (the bpm/equalizer lesson, v0.105.0).
    setDezibelMode(false);
    setBluetoothMode(false);
    setBluetoothFocus(false);
    setLogiMode(false);
    setLogiFocus(false);
    setRecordMode(false);
    setRecordFocus(false);
    // The calibration panel is transient like the other view modes. The
    // monitoring itself is NOT stopped here — running while the popup is
    // closed is the entire point of the command.
    setIrisMode(false);
    // Prime the shell to the CRT power-off END state (a collapsed bright dot)
    // WHILE hidden — so the OS `show()` (which reveals the window before the
    // window-shown handler runs) shows the dark tube + dot, never a flash of
    // full-opacity content, before `playCrtOn` blooms it. `playCrtOn` clears it.
    primeCrtHidden(shellRef.current, effectiveCrtMs());
    crtHiddenRef.current = true;
  });

  // Wakelock LED state. v0.37.1+: register the `wakelock-changed`
  // event listener BEFORE firing the initial `wakelock_get` IPC, and
  // skip the initial value if an event already arrived. Pre-0.37.1
  // had a ~10 ms race: if the user toggled wakelock while
  // `wakelockGet()` was in flight, the event fired (setState→new),
  // then wakelockGet returned and reverted with the stale value. No
  // polling — wakelock toggles are user-driven, never spontaneous.
  useEffect(() => {
    // v0.38.2: cancelled flag + plus the v0.37.1 eventAlreadyFired
    // flag — two separate concerns that look similar:
    //   cancelled        = "component unmounted, don't touch state"
    //   eventAlreadyFired = "an event-driven update landed, the
    //                        initial-fetch's stale value would
    //                        clobber it"
    let cancelled = false;
    let unlisten: UnlistenFn | undefined;
    let eventAlreadyFired = false;
    void listen<WakelockStatus>("wakelock-changed", (e) => {
      if (cancelled) return;
      eventAlreadyFired = true;
      applyWakelockStatus(e.payload);
    }).then((u) => {
      if (cancelled) u();
      else unlisten = u;
    });
    void wakelockGet()
      .then((v) => {
        if (!cancelled && !eventAlreadyFired) applyWakelockStatus(v);
      })
      .catch(() => undefined);
    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, [applyWakelockStatus]);

  // Timer state: count active timers (footer badge) + show a banner
  // when one fires. Both via simple useTauriEvent — no special
  // ordering needed since the count is recomputed via list_timers
  // on every change.
  useEffect(() => {
    void listTimers()
      .then((ts) => setActiveTimerCount(ts.length))
      .catch(() => undefined);
  }, []);
  useTauriEvent("timers-changed", () => {
    void listTimers()
      .then((ts) => setActiveTimerCount(ts.length))
      .catch(() => undefined);
  });

  // Timesheet tracking footer indicator — fetch on mount + on every
  // tracker status change (start/stop/idle-pause emit `track-status-changed`).
  useEffect(() => {
    void trackStatus()
      .then((s) =>
        setTrackStatusState({ active: s.active, paused: s.paused || s.manual_paused }),
      )
      .catch(() => undefined);
  }, []);
  useTauriEvent("track-status-changed", () => {
    void trackStatus()
      .then((s) =>
        setTrackStatusState({ active: s.active, paused: s.paused || s.manual_paused }),
      )
      .catch(() => undefined);
  });
  useTauriEvent<{ id: number; label: string }>("timer-fired", (e) => {
    setTimerFired({ label: e.payload?.label ?? t("timer.done") });
  });
  useEffect(() => {
    if (!timerFired) return;
    const id = window.setTimeout(() => setTimerFired(null), 4000);
    return () => window.clearTimeout(id);
  }, [timerFired]);

  // Preview crossfade restart — keyed on the selected entry identity.
  const previewCrossfadeKey =
    combined[selected] !== undefined ? `${combined[selected].kind}-${selected}` : "";
  useEffect(() => {
    const el = previewFadeRef.current;
    if (!el) return;
    // Key-repeat guard (Etappe 3): while a held arrow auto-repeats, the
    // crossfade is suspended — restarting a fade per repeat tick reads as
    // flicker and costs a style-recalc every ~50 ms. The stale class from
    // the last discrete change simply stays (no restart = no animation).
    if (navInstantRef.current) return;
    el.classList.remove("md3-preview-in");
    void el.offsetWidth; // reflow → the re-add restarts the animation
    el.classList.add("md3-preview-in");
  }, [previewCrossfadeKey]);

  const activate = async (i: number, shiftKey = false, altKey = false, metaKey = false) => {
    const target = combined[i];
    if (!target) return;

    // Run a parsed power-command by kind. Returns `true` if it handled the
    // kind — so a fuzzy `command-suggestion` Enter can RUN a complete
    // command in one keystroke (and otherwise fall back to autocompleting
    // the input). Shared by the `command` row and `command-suggestion` row.
    const dispatchCommand = async (
      commandKind: CommandKind,
      arg: string,
      keyword?: string,
    ): Promise<boolean> => {
      // Remember the argument words of what actually ran — Tab offers
      // habits first next time.
      if (arg.trim() && argMod) {
        const mod = argMod;
        setArgUsage(({ usage }) => {
          const now = Date.now();
          const next = mod.recordUse(usage, commandKind, `${commandKind} ${arg}`, { sources: argSources }, now);
          try {
            localStorage.setItem(ARG_USAGE_KEY, JSON.stringify(next));
          } catch {
            /* storage full / blocked — ranking just stays as it was */
          }
          return { usage: next, now };
        });
      }
      // INVARIANT — inline preview-panel commands must canonicalise the query
      // to their keyword the moment they open. Every one of these renders in
      // the preview column and stays open only while the query still parses to
      // that command (a `!isXCmd` auto-exit effect). Entering the mode from a
      // *partial* fuzzy suggestion (Enter on the `snitch`/`clean`/… hint while
      // the field still reads `sni`/`clea`) would otherwise trip that effect
      // instantly and the panel would flash open-then-closed. Canonicalising
      // here — ONCE, for the whole family — guarantees consistent behaviour so
      // a new panel command can't forget it (the bug that hid `snitch`/`clean`
      // behind a partial suggestion). Keep any typed argument for the commands
      // whose arg selects a sub-view (`calendar <date>`, `snitch map`).
      const PANEL_KINDS: CommandKind[] = [
        "brightness", "sound", "hue", "nospeaker", "trim", "stats", "lumen", "gestures", "boom", "uptime", "weather", "ip", "speedtest", "pulse", "tokens", "limits", "task", "auto", "calendar", "clean", "snitch", "shazam", "iris", "loc", "adb", "disk", "btsniff", "mailcheck", "clock", "cheatsheet", "rickroll", "repo", "repo-export", "nosleep", "alias", "pagespeed", "benchmark", "dezibel", "bluetooth", "logi", "convert", "8bit", "16bit", "transcribe", "spotify", "github", "record", "meeting", "vorlesen", "music",
      ];
      if (PANEL_KINDS.includes(commandKind)) {
        const keepArg =
          commandKind === "calendar" ||
          commandKind === "convert" ||
          commandKind === "snitch" ||
          commandKind === "shazam" ||
          commandKind === "weather" ||
          commandKind === "iris" ||
          commandKind === "loc" ||
          commandKind === "adb" ||
          commandKind === "disk" ||
          commandKind === "mailcheck" ||
          commandKind === "cheatsheet" ||
          commandKind === "repo" ||
          commandKind === "repo-export" ||
          commandKind === "nosleep" ||
          commandKind === "pagespeed" ||
          commandKind === "8bit" ||
          commandKind === "16bit" ||
          commandKind === "alias" ||
          commandKind === "task" ||
          commandKind === "auto" ||
          commandKind === "transcribe" ||
          commandKind === "spotify" ||
          commandKind === "github" ||
          commandKind === "vorlesen" ||
          commandKind === "music" ||
          commandKind === "record" ||
          commandKind === "gestures";
        const keyword = canonicalKeyword(commandKind);
        setQuery(keepArg && arg ? `${keyword} ${arg}` : keyword);
      }
      if (commandKind === "record") {
        setRecordMode(true);
        // `record <search>` + Enter selects among the matches; bare `record` opens the HUD.
        if (arg.trim()) setRecordFocus(true);
        else setRecordOpenSignal((n) => n + 1);
        return true;
      }
      if (commandKind === "bluetooth") {
        setBluetoothMode(true);
        setBluetoothFocus(true);
        return true;
      }
      if (commandKind === "logi") {
        setLogiMode(true);
        setLogiFocus(true);
        return true;
      }
      if (commandKind === "8bit" || commandKind === "16bit") {
        setRetroMode(true);
        setRetroFocus(true);
        const a = parseRetroArg(commandKind, arg, retroPresetNames);
        try {
          switch (a.kind) {
            case "panel":
              if (commandKind === "16bit") {
                const c = await retroGetConfig();
                if (c.mode !== "16bit") await retroSetConfig({ ...c, mode: "16bit" });
              }
              await retroRun("toggle");
              break;
            case "on":
            case "off":
              await retroRun(a.kind);
              break;
            case "focus":
              await retroToggleFocus();
              break;
            case "lens":
              await retroToggleLens();
              break;
            case "palette":
              await retroSelectPalette(a.id);
              await retroRun("on");
              break;
            case "preset":
              await retroPresetApply(a.name);
              await retroRun("on");
              break;
            case "unknown":
              break;
          }
        } catch (e) {
          console.warn("retro:", e);
        }
        return true;
      }
      if (commandKind === "dezibel") {
        setDezibelMode(true);
        return true;
      }
      if (commandKind === "lumen") {
        setLumenMode(true);
        return true;
      }
      if (commandKind === "gestures") {
        setGesturesMode(true);
        const a = parseGesturesArg(arg);
        if (a === "on" || a === "off") {
          try {
            const cfg = await getGestureConfig();
            await setGestureConfig({ ...cfg, enabled: a === "on" });
            setGesturesRev((r) => r + 1);
          } catch (e) {
            console.warn("gestures:", e);
          }
        } else if (a === "calibrate" || a === "record") {
          setGesturesStart(a);
          setGesturesRev((r) => r + 1);
        }
        return true;
      }
      if (isTranslateKind(commandKind)) {
        // Enter → copy the live translation; ⇧Enter → open Google Translate.
        if (shiftKey) {
          await openUrl(translateUrl(commandKind, arg));
          await hidePopup();
          return true;
        }
        const pair = TRANSLATE_LANGS[commandKind];
        const src = arg;
        if (!pair || !src.trim()) return true;
        const cacheKey = `${pair.sl}|${pair.tl}|${src}`;
        let out: string | null =
          liveTranslation?.status === "ok" ? liveTranslation.text : null;
        if (!out) {
          out = translateCacheRef.current.get(cacheKey)?.text ?? null;
        }
        if (!out) {
          try {
            const r = await translateText(src, pair.sl, pair.tl);
            out = r.text;
            translateCacheRef.current.set(cacheKey, {
              text: r.text,
              provider: r.provider,
              detectedSource: r.detected_source ?? "",
            });
          } catch (e) {
            setPasteError("other");
            console.error("translate copy failed", e);
            return true;
          }
        }
        try {
          const { writeText } = await import("@tauri-apps/plugin-clipboard-manager");
          await writeText(out);
          await hidePopup();
        } catch (e) {
          setPasteError("other");
          console.error("translate clipboard write failed", e);
        }
      } else if (commandKind === "websearch") {
        const bang = SEARCH_BANGS[keyword ?? ""];
        if (!bang) {
          setPasteError("other");
          return true;
        }
        await openUrl(bang.url(arg));
        await hidePopup();
      } else if (
        commandKind === "uuid" ||
        commandKind === "slug" ||
        commandKind === "hash" ||
        commandKind === "json" ||
        commandKind === "jwt"
      ) {
        // Dev quick-tools: compute a result and put it on the clipboard. uuid /
        // slug / hash transform the argument; json / jwt transform whatever is
        // currently on the clipboard. The result lands in history too.
        try {
          const { writeText, readText } =
            await import("@tauri-apps/plugin-clipboard-manager");
          let out: string;
          if (commandKind === "uuid") {
            out = generateUuids(parseInt(arg, 10) || 1);
          } else if (commandKind === "slug") {
            out = slugify(arg);
          } else if (commandKind === "hash") {
            out = await sha256Hex(arg);
          } else if (commandKind === "json") {
            out = formatJson((await readText()) ?? "");
          } else {
            out = decodeJwt((await readText()) ?? "");
          }
          await writeText(out);
          // showStatusToast hides the popup itself and confirms the copy — a
          // bare clipboard write gave no sign that anything happened.
          const what: Record<string, string> = {
            uuid: "UUID",
            slug: "Slug",
            hash: "SHA-256",
            json: t("copy.json_formatted"),
            jwt: t("copy.jwt_decoded"),
          };
          await showStatusToast("copy", true, t("copy.toast"), `${what[commandKind]} · ${feedbackPreview(out)}`);
        } catch (e) {
          setPasteError("other");
          console.error(`${commandKind} failed`, e);
          return true;
        }
      } else if (commandKind === "faker") {
        // Parse → generate ALL values (full n) → format → paste into the
        // focused app. Only a complete spec runs; catalogue/partial/unknown
        // yields false so the caller fills the input instead.
        const parsed = parseFakerCommand(arg, fakerCat, fakerDef);
        if (parsed.kind !== "spec") return false;
        try {
          const result = await fakerGenerate(parsed.spec);
          const text = formatValues(result, parsed.spec.format);
          await pasteGenerated(text, fakerDef.save_history);
        } catch (e) {
          setPasteError("other");
          console.error("faker failed", e);
          return true;
        }
      } else if (commandKind === "sec") {
        // Enter = copy the built command + paste into the focused app (the
        // overriding-safe default — never runs anything). Only a fully-built
        // command runs; overview/preset-list/prose yields false → fill input.
        const parsed = parseSecCommand(keyword ?? "sec", arg, secCat, secDef);
        if (parsed.kind !== "built") return false;
        try {
          await pasteGenerated(parsed.command, secDef.save_history);
        } catch (e) {
          setPasteError("other");
          console.error("sec copy failed", e);
          return true;
        }
      } else if (commandKind === "qr") {
        // Render the QR to a PNG and copy it to the clipboard (+ history).
        try {
          // The encoder loads on first use (it is not part of the start-up bundle).
          const { qrPngBase64 } = await import("./lib/qr");
          const png = qrPngBase64(arg);
          const label = arg.length > 48 ? `${arg.slice(0, 48)}…` : arg;
          await qrCopyPng(png, label);
          await hidePopup();
        } catch (e) {
          setPasteError("other");
          console.error("qr failed", e);
          return true;
        }
      } else if (commandKind === "resize") {
        const spec = parseResizeCommand(arg);
        if (!spec) {
          setPasteError("other");
          return true;
        }
        // Resize the image(s) currently selected in Finder/Explorer — writes
        // <name>-WxH.<ext> next to each source. Reads the LIVE selection (you
        // don't need to be in finder-mode). Falls back to the clipboard image
        // when nothing usable is selected / the selection can't be read.
        let didSelection = false;
        try {
          const sel = finderFiles ?? (await getFinderSelection());
          const imgs = sel.filter((f) => f.is_image);
          if (imgs.length > 0) {
            // ⚠️ Percent is per image: each source has its own size, so the
            // batch cannot share one target. Probe once (header-only), then
            // compute every target with the SAME pure `targetSize` the
            // preview used — the preview must not be able to promise a size
            // the run does not deliver.
            const probes =
              spec.mode === "pct" ? await imageSizes(imgs.map((f) => f.path)) : [];
            const results = await Promise.all(
              imgs.map((f) => {
                let w = spec.x;
                let h = spec.y;
                if (spec.mode === "pct") {
                  const p = probes.find((q) => q.path === f.path);
                  if (p?.width == null || p.height == null) return Promise.resolve("");
                  const t = targetSize({ w: p.width, h: p.height }, spec);
                  w = t.w;
                  h = t.h;
                }
                return resizeFile(f.path, w, h).catch((e) => {
                  console.error("resize_file failed", f.path, e);
                  return "";
                });
              }),
            );
            didSelection = results.some((r) => r);
          }
        } catch (e) {
          console.debug("resize: finder selection unavailable", e);
        }
        if (!didSelection) {
          let w = spec.x;
          let h = spec.y;
          if (spec.mode === "pct") {
            const size = await clipboardImageSize();
            if (!size) {
              setPasteError("other");
              return true;
            }
            const t = targetSize({ w: size[0], h: size[1] }, spec);
            w = t.w;
            h = t.h;
          }
          await resizeClipboardImage(w, h);
        }
        await hidePopup();
      } else if (commandKind === "optim") {
        // Compress the image(s) currently selected in Finder/Explorer — writes
        // <stem>-optim.<ext> next to each source (PNG lossless via oxipng; JPEG
        // re-encoded, kept only if smaller). Reads the LIVE selection (you don't
        // need to be in finder-mode). Falls back to the clipboard PNG when
        // nothing usable is selected / the selection can't be read.
        const optimizable = (path: string) => /\.(png|jpe?g)$/i.test(path);
        let didSelection = false;
        try {
          const sel = finderFiles ?? (await getFinderSelection());
          const imgs = sel.filter((f) => f.is_image && optimizable(f.path));
          if (imgs.length > 0) {
            const results = await Promise.all(
              imgs.map((f) =>
                optimizeFile(f.path).catch((e) => {
                  console.error("optimize_file failed", f.path, e);
                  return null;
                }),
              ),
            );
            didSelection = results.some(Boolean);
          }
        } catch (e) {
          // No selection / Automation not granted → fall through to clipboard.
          console.debug("optim: finder selection unavailable", e);
        }
        if (!didSelection) {
          await optimizeClipboardImage();
        }
        await hidePopup();
      } else if (commandKind === "2png") {
        // Convert WebP, SVG, JPEG, GIF or BMP → sibling `<stem>.png` (or ` 2.png`).
        // Takes an explicit path argument or falls back to the live Finder/Explorer selection.
        const convertible = (path: string) => /\.(webp|svg|jpe?g|gif|bmp)$/i.test(path);
        const explicit = arg.trim();
        if (explicit) {
          try {
            const res = await convertToPngFile(explicit);
            const name = res.path.split(/[\\/]/).pop() ?? res.path;
            await showStatusToast("file", true, t("cmd.2png.label"), `${name} (${res.width}×${res.height})`);
          } catch (e) {
            await showStatusToast("file", false, t("cmd.2png.label"), String(e));
            return true;
          }
          await hidePopup();
        } else {
          let targets: string[] = [];
          try {
            const sel = finderFiles ?? (await getFinderSelection());
            targets = sel.map((f) => f.path).filter(convertible);
          } catch (e) {
            console.debug("2png: finder selection unavailable", e);
          }
          if (targets.length === 0) {
            await showStatusToast("file", false, t("cmd.2png.label"), t("cmd.2png.none"));
            return true;
          }
          let ok = 0;
          let failed = 0;
          await Promise.all(
            targets.map((p) =>
              convertToPngFile(p).then(
                () => {
                  ok += 1;
                },
                (e) => {
                  console.error("convert_to_png_file failed", p, e);
                  failed += 1;
                },
              ),
            ),
          );
          const subtitle =
            failed === 0
              ? t("services.done", { n: ok })
              : t("services.done_failed", { n: ok, failed });
          await showStatusToast("file", ok > 0, t("cmd.2png.label"), subtitle);
          await hidePopup();
        }
      } else if (commandKind === "rmvvls") {
        const out = await removeVowelsToClipboard(arg);
        // The toast hides the popup itself and says what was copied.
        await showStatusToast("copy", true, t("copy.toast"), `${t("transform.remove_vowels")} · ${feedbackPreview(out)}`);
      } else if (commandKind === "reboot") {
        // Destructive: real native confirmation (window.confirm is unreliable
        // in the webview — it can auto-pass without showing anything).
        if (
          !(await confirmDialog(
            t("power.restart_confirm"),
            t("power.restart_title"),
          ))
        ) {
          return true;
        }
        await systemReboot();
        await hidePopup();
      } else if (commandKind === "shutdown") {
        if (
          !(await confirmDialog(
            t("power.off_confirm"),
            t("power.off_title"),
          ))
        ) {
          return true;
        }
        await systemShutdown();
        await hidePopup();
      } else if (commandKind === "lock") {
        // No confirmation: locking is cheap to undo (just type password).
        await systemLock();
        await hidePopup();
      } else if (commandKind === "mute") {
        // Toggle — no confirmation, trivially reversible.
        await toggleMute();
        await hidePopup();
      } else if (commandKind === "freeze") {
        // Input lock — backend hides the popup itself, then blocks all
        // keyboard / mouse input until the unlock chord is pressed.
        try {
          await startInputLock();
        } catch (e) {
          setPasteError("other");
          console.error("input lock failed", e);
        }
      } else if (commandKind === "wakelock") {
        const req = parseWakelockRequest(arg);
        if (req === null) {
          setPasteError("other");
          return true;
        }
        // The backend hides the popup itself, then plays the on-screen
        // status flourish (status_toast). Calling hidePopup() here would
        // fire app.hide() on macOS and swallow that toast, so don't.
        // `source` only brands the toast (Caffeine vs Wakelock).
        const source = keyword === "caffeine" ? "caffeine" : "wakelock";
        // `wakelock dark` (no on/off) toggles against the CURRENT dark state.
        const on = req.on ?? !darkWakeRef.current;
        await wakelockSet(on, source, req.dark ? "dark" : "full");
      } else if (commandKind === "touch" || commandKind === "echo" || commandKind === "mkdir") {
        // Create a file / folder in the active file-manager window's folder
        // (Finder on macOS, Explorer on Windows). For `touch`, an optional
        // `> <text>` writes that content into the new file:
        //   touch hallo.txt > das ist ein test
        try {
          let path: string;
          if (commandKind === "touch" || commandKind === "echo") {
            // Line breaks come back from their ↵ markers (lib/touch.ts).
            const w = resolveFileWrite(commandKind, arg);
            if (!w) return true; // incomplete — the row says what's missing
            path = await finderTouch(w.name, w.content, w.append);
          } else {
            path = await finderMkdir(arg);
          }
          console.info("created", path);
          window.dispatchEvent(new Event(FINDER_CONTEXT_REFRESH));
        } catch (e) {
          const msg = String(e);
          if (msg.startsWith("touch.exists:")) {
            // `>` never overwrites; say so instead of a generic error.
            const file = msg.slice("touch.exists:".length).split(/[\\/]/).pop() ?? "";
            await showStatusToast("file", false, t("file.exists", { file }), t("file.exists_hint"));
            return true;
          }
          setPasteError("other");
          console.error(`${commandKind} failed`, e);
          return true;
        }
        await hidePopup();
      } else if (commandKind === "terminal") {
        // Open the terminal at the frontmost Finder window's folder.
        try {
          const dir = await finderOpenTerminal();
          console.info("opened terminal at", dir);
        } catch (e) {
          setPasteError("other");
          console.error("terminal failed", e);
          return true;
        }
        await hidePopup();
      } else if (commandKind === "trim") {
        // Inline audio/video trimmer in the right preview column (auto-loads Finder selection).
        setTrimMode(true);
        setTrimFocus(true);
        return true;
      } else if (commandKind === "track") {
        // Time tracking: `track on` starts a session, `track off` ends it.
        // (Bare `track` opens the timesheet — the tab lands in a later step;
        // for now it shows the current status.)
        const m = parseTrackArg(arg);
        try {
          if (m === "on") {
            await trackStart();
            await showStatusToast("track", true, t("track.toast.on"), t("track.toast.on_detail"));
          } else if (m === "off") {
            await trackStop();
            await showStatusToast("track", false, t("track.toast.off"), t("track.toast.off_detail"));
          } else if (m === "open") {
            // Bare `track` → open the Timesheet tab on today.
            setQuery("");
            setActiveTab("timesheet");
          } else {
            setPasteError("other");
          }
        } catch (e) {
          setPasteError("other");
          console.error("track command failed", e);
        }
        return true;
      } else if (commandKind === "settings") {
        // Open the Settings tab; an argument deep-links to a section
        // (fuzzy: `settings cue`, `settings hotkeys`, `settings gesten`).
        const section = matchSettingsSection(arg);
        setQuery("");
        setSettingsJump(section ? { id: section.id, nonce: Date.now() } : null);
        setActiveTab("settings");
        return true;
      } else if (commandKind === "timer") {
        const tm = parseTimer(arg);
        if (!tm) {
          setPasteError("other");
          return true;
        }
        const name = timerLabel(tm.duration, tm.label);
        await startTimer(tm.seconds, name);
        // showStatusToast hides the popup + plays the flourish (don't also
        // call hidePopup — that would swallow the toast on macOS).
        await showStatusToast("timer", true, t("toast.timer_set"), name);
      } else if (commandKind === "alarm") {
        const a = parseAlarm(arg);
        if (!a.ok) {
          setPasteError("other");
          return true;
        }
        await startTimerAt(a.firesAt, alarmLabel(a.firesAt, a.label));
        await showStatusToast(
          "alarm",
          true,
          t("toast.alarm_set"),
          a.label ? `${whenText(a.firesAt)} · ${a.label}` : whenText(a.firesAt),
        );
      } else if (commandKind === "vorlesen") {
        // Shown already; Enter starts reading (or stops a running one).
        setTtsRun((n) => n + 1);
      } else if (commandKind === "music") {
        // Shown already; Enter starts the engine setup when it is missing.
        setMusicRun((n) => n + 1);
      } else if (commandKind === "github") {
        // Shown already; Enter hands it the keys and runs refresh / export /
        // connect (a view needs no action).
        setGithubFocus(true);
        setGithubRun((n) => n + 1);
      } else if (commandKind === "spotify") {
        // The panel is already showing; Enter hands it the keys and runs the
        // command's action (control / export) — reads need no Enter.
        setSpotifyFocus(true);
        setSpotifyRun((n) => n + 1);
      } else if (commandKind === "transcribe" && (liveAction(arg) || isLiveActive(liveJobRef.current))) {
        // Live dictation. While it records, Enter ALWAYS stops it — whatever
        // the row says — so stopping never depends on what was typed.
        setTranscribeLive(true);
        setTranscribeMode(false);
        if (isLiveRecording(liveJobRef.current)) await stopDictation();
        else if (!isLiveActive(liveJobRef.current) && liveAction(arg) === "start") await startDictation(arg);
      } else if (commandKind === "transcribe") {
        // The overlay stays open with the per-file progress; Esc closes it and
        // the batch keeps running. A running job is shown, never restarted.
        setTranscribeMode(true);
        setTranscribeFocus(true);
        if (!isJobActive(transcribeJobRef.current)) await startTranscribe(arg);
      } else if (commandKind === "md2pdf") {
        try {
          await mdToPdfRun(arg || undefined);
        } catch (e) {
          await showStatusToast(commandKind, false, commandKind, String(e));
          return true;
        }
        await hidePopup();
      } else if (
        commandKind === "shot-region" ||
        commandKind === "shot-full" ||
        commandKind === "shot-window" ||
        commandKind === "shot-last"
      ) {
        // Screenshot capture modes (v0.57.0). The backend hides the popup +
        // runs the same staging → clipboard → floating-preview flow.
        const delay = parseShotDelay(arg);
        try {
          if (commandKind === "shot-last") {
            await screenshotRepeatLast();
          } else {
            const mode =
              commandKind === "shot-full"
                ? "fullscreen"
                : commandKind === "shot-window"
                  ? "window"
                  : "region";
            await screenshotCapture(mode, delay);
          }
        } catch (e) {
          setPasteError("other");
          console.error("screenshot failed", e);
          return true;
        }
        // Backend hides the popup; region mode also drives its own UI.
      } else if (commandKind === "brightness") {
        // Render the sliders inline in the right preview column and give the
        // arrow keys to them — the popup stays open. A repeated Enter (handled
        // inside BrightnessPanel) hands the arrows back to the left list.
        // (Query canonicalisation is centralised at the top of dispatchCommand.)
        setBrightnessMode(true);
        setBrightnessFocus(true);
        return true;
      } else if (commandKind === "sound") {
        // Inline output-device picker in the preview column (like brightness).
        setSoundMode(true);
        setSoundFocus(true);
        return true;
      } else if (commandKind === "hue") {
        // Inline Philips Hue lamp controls in the preview column.
        setHueMode(true);
        setHueFocus(true);
        return true;
      } else if (commandKind === "nospeaker") {
        // Inline Force Touch trackpad player in the preview column.
        setNospeakerMode(true);
        setNospeakerFocus(true);
        return true;
      } else if (commandKind === "iris") {
        // Resolve against the LIVE backend state, never against React state:
        // the popup may have been reopened long after arming, and an external
        // change must not desync the toggle. (v0.102.2: the previous version
        // also handed the panel keyboard focus on arm, which disabled the list
        // nav — so the second Enter never even reached here and `iris 55`
        // followed by `iris` left it armed.)
        const live = await irisStatus().catch(() => null);
        const action = irisAction(parseIrisArg(arg), !!live?.active);
        try {
          switch (action.kind) {
            case "disarm":
              await irisStop();
              setIrisActive(false);
              setIrisMode(false);
              setQuery("");
              // Hides the popup + plays the flourish, so no separate hidePopup().
              await showStatusToast("iris", false, t("iris.toast.off"), t("iris.toast.off_detail"));
              break;
            case "retune":
              await irisSetThreshold(action.threshold);
              setIrisActive(true);
              setIrisMode(true);
              break;
            case "arm":
              await irisStart(action.threshold);
              setIrisActive(true);
              setIrisMode(true);
              break;
            case "none":
              setIrisActive(false);
              setIrisMode(false);
              break;
          }
        } catch (e) {
          await showStatusToast("iris", false, t("iris.toast.failed"), String(e));
        }
        return true;
      } else if (commandKind === "stats") {
        // Inline live system-stats panel in the preview column (read-only).
        setStatsMode(true);
        setStatsFocus(true);
        return true;
      } else if (commandKind === "boom") {
        // Inline audio-enhancement controller in the preview column.
        setBoomMode(true);
        setBoomFocus(true);
        return true;
      } else if (commandKind === "uptime") {
        // Inline live animated uptime odometer in the preview column.
        setUptimeMode(true);
        setUptimeFocus(true);
        return true;
      } else if (commandKind === "nosleep") {
        setNosleepMode(true);
        setNosleepFocus(true);
        return true;
      } else if (commandKind === "alias") {
        // Panel is already visible (show-while-typing); Enter hands it focus
        // so the input fields are reachable by keyboard.
        setAliasMode(true);
        setAliasFocus(true);
        return true;
      } else if (commandKind === "repo" || commandKind === "repo-export") {
        setRepoAutoExport(commandKind === "repo-export");
        setRepoMode(true);
        setRepoFocus(true);
        return true;
      } else if (commandKind === "rickroll") {
        setRickMode(true);
        setRickFocus(true);
        return true;
      } else if (commandKind === "cheatsheet") {
        setCheatMode(true);
        setCheatFocus(true);
        return true;
      } else if (commandKind === "clock") {
        setClockMode(true);
        setClockFocus(true);
        return true;
      } else if (commandKind === "meeting") {
        setMeetingMode(true);
        setMeetingFocus(true);
        setMeetingRun((n) => n + 1);
        return true;
      } else if (commandKind === "disk") {
        setDiskMode(true);
        setDiskFocus(true);
        return true;
      } else if (commandKind === "speedtest") {
        setSpeedtestMode(true);
        setSpeedtestFocus(true);
        return true;
      } else if (commandKind === "btsniff") {
        setBtsniffMode(true);
        setBtsniffFocus(true);
        return true;
      } else if (commandKind === "mailcheck") {
        setMailcheckMode(true);
        setMailcheckFocus(true);
        return true;
      } else if (commandKind === "adb") {
        // Android panel; the arg picks a view or asks for an action.
        const target = adbTarget(arg);
        setAdbRequest((r) => ({ view: target.view, action: target.action, n: r.n + 1 }));
        setAdbMode(true);
        setAdbFocus(true);
        return true;
      } else if (commandKind === "loc") {
        // Lines-of-code statistic for the Finder selection / typed path.
        setLocMode(true);
        setLocFocus(true);
        return true;
      } else if (commandKind === "pagespeed") {
        // Two cold Lighthouse runs — Enter-activated, never while typing.
        setPagespeedMode(true);
        setPagespeedFocus(true);
        return true;
      } else if (commandKind === "weather") {
        // Inline animated weather panel (current + 5-day) in the preview column.
        setWeatherMode(true);
        setWeatherFocus(true);
        return true;
      } else if (commandKind === "ip") {
        setIpMode(true);
        setIpFocus(true);
        return true;
      } else if (commandKind === "task") {
        setTaskMode(true);
        setTaskFocus(true);
        return true;
      } else if (commandKind === "auto") {
        // `auto <name>` + Enter: run it straight away (the preview shows it).
        const hit = findByName(automations, arg);
        if (hit && !autoFocus) {
          try {
            const m = await import("./lib/automation");
            await m.automationRun(hit.id);
          } catch (e) {
            void showStatusToast("automation", false, t("auto.run_failed"), String(e));
          }
          return true;
        }
        setAutoMode(true);
        setAutoFocus(true);
        setAutoRun((n) => n + 1);
        return true;
      } else if (commandKind === "pulse") {
        setPulseMode(true);
        setPulseFocus(true);
        return true;
      } else if (commandKind === "limits") {
        setLimitsMode(true);
        setLimitsFocus(true);
        return true;
      } else if (commandKind === "tokens") {
        // Inline Claude Code usage from the local Token Tracker.
        setTokensMode(true);
        setTokensFocus(true);
        return true;
      } else if (commandKind === "convert") {
        // With a target: paste that number. Otherwise hand the arrows to the
        // preview (←→ category, ↑↓ row, Enter pastes the chosen row).
        const p = parseConvertArg(arg);
        if (p.kind === "ready" && p.target) {
          const h = convertHeadline(p, convertRates);
          if (h) {
            await pasteText(convertPasteNumber(h.value, h.toUnit));
            await hidePopup();
            return true;
          }
        }
        setConvertMode(true);
        setConvertFocus(true);
        return true;
      } else if (commandKind === "calendar") {
        // Inline month-view calendar in the preview column.
        setCalendarMode(true);
        setCalendarFocus(true);
        return true;
      } else if (commandKind === "disco") {
        // Toggle the persistent beat-sync engine (runs even after the popup
        // closes). `disco 1`/`0` force on/off; bare `disco` toggles. Fire-and-
        // forget; the engine surfaces its own error (e.g. no bridge) in the
        // hue panel. Close the popup so the lights take the stage.
        const on = parseDiscoArg(arg);
        const want = on === null ? !discoRunning() : on;
        // Loaded on demand — the engine pulls the BPM analyser + mic feed.
        const { discoEngine } = await import("./lib/disco-engine");
        if (want) void discoEngine.start();
        else discoEngine.stop();
        await hidePopup();
        return true;
      } else if (commandKind === "random") {
        // The RandomPanel shows the rolled number live in the preview; Enter
        // pastes EXACTLY that number (fall back to a fresh roll if the panel
        // hasn't reported one yet). Re-rolling is the panel's button.
        const r = parseRandomArg(arg);
        if (!r) {
          setPasteError("other");
          return true;
        }
        const n = randomValueRef.current ?? randomInt(r.min, r.max);
        await pasteText(String(n));
        await hidePopup();
      } else if (commandKind === "clean") {
        // Open the interactive category picker in the preview column (scan →
        // checkbox selection → two-stage delete). Replaces the old
        // all-or-nothing window.confirm, which offered no choice (and native
        // confirm is unreliable in the Tauri webview — the TOTP-delete lesson).
        setCleanMode(true);
        setCleanFocus(true);
      } else if (commandKind === "snitch") {
        // `snitch` → app blocker; `snitch map`/`connections`/`show` → world map.
        const mapMode = /\b(map|conn|show|world)/i.test(arg ?? "");
        setSnitchMode(mapMode ? "map" : "apps");
        setSnitchFocus(true);
      } else if (commandKind === "shazam") {
        // `shazam` → record + identify; `shazam history` → the history list;
        // `shazam lyrics` (or the `lyrics` keyword) → identify + copy lyrics.
        const view = shazamView(arg, keyword);
        if (keyword === "lyrics") setQuery("shazam lyrics");
        setShazamMode(view);
        setShazamSignal((n) => n + 1);
        setShazamFocus(true);
      } else {
        // Not dispatched here (e.g. pwgen has its own preview ListEntry,
        // kill runs in kill-mode). Let the caller decide what to do.
        return false;
      }
      return true;
    };

    try {
      // Argument-suggestion row. A word with further options descends (fill
      // + trailing space → the next level appears). A word that ends the
      // command RUNS it in the same keystroke — the command-suggestion rule;
      // Tab / → fill without running when the line is still to be edited.
      // Commands dispatchCommand doesn't own (kill → kill mode) just fill.
      if (target.kind === "arg-suggestion") {
        const { completion, hasNext } = target.data;
        const parsed = hasNext ? null : parseCommand(completion);
        if (parsed && isCommandAvailable(parsed.spec)) {
          setQuery(completion);
          if (await dispatchCommand(parsed.spec.kind, parsed.arg, parsed.spec.keyword)) return;
        }
        fillArg(completion, hasNext);
        return;
      }
      // bpm trigger — Enter swaps the popup body for the BPM
      // detector overlay (asks for mic permission, starts listening).
      // No paste, no clipboard write; the popup stays open until the
      // user hits Esc inside the detector.
      if (target.kind === "bpm") {
        setBpmMode(true);
        return;
      }
      // x! — the full-screen spectacle runs in its OWN window (it covers the
      // whole panel, menu bar included), so the popup just gets out of the way.
      if (target.kind === "xhype") {
        // The command hides the popup itself — calling `hidePopup()` here
        // would fire `app.hide()`, which hides the fresh overlay too (and
        // deactivates the app, so it couldn't take key focus).
        await invoke("x_overlay_open", { mode: target.data.mode }).catch(() => undefined);
        return;
      }
      // equalizer trigger — Enter swaps the popup body for the live
      // spectrum visualizer (same mic + pin/Esc behaviour as bpm).
      if (target.kind === "equalizer") {
        setEqualizerMode(true);
        return;
      }
      // 2FA management overlay — Enter swaps the popup body for the
      // TOTP manager (list / add / import / export). Esc returns.
      // mode "add" (`2fa add [issuer]`) lands straight on the Add form.
      if (target.kind === "totp-manage") {
        setTotpInitial({
          tab: target.data.mode === "add" ? "add" : "list",
          issuer: target.data.issuer ?? "",
        });
        setTotpMode(true);
        return;
      }
      // TOTP autocomplete row — Enter copies the 6-digit code to
      // the clipboard + hides the popup (analog to pwgen Enter).
      if (target.kind === "totp") {
        const { writeText } = await import("@tauri-apps/plugin-clipboard-manager");
        await writeText(target.data.code);
        await hidePopup();
        console.info(`totp → copied ${target.data.issuer} code`);
        return;
      }
      // pwgen has special Enter semantics: copies the password (no
      // paste — explicit, since the user is rarely typing into a
      // focused-app password field directly from Inspector Rust's
      // popup). Alt+Enter switches mode to alphanumeric + re-rolls
      // + copies, all in one shot.
      if (target.kind === "pwgen") {
        let modeToCopy: PwgenMode = target.data.mode;
        let passwordToCopy = target.data.password;
        if (altKey) {
          modeToCopy = "alnum";
          setPwgenMode("alnum");
          // Regenerate with the new mode so the user actually gets
          // alnum on their clipboard, not whatever was on screen.
          passwordToCopy = generatePassword("alnum", target.data.length);
          setPwgenSeed((s) => s + 1);
        }
        const { writeText } = await import("@tauri-apps/plugin-clipboard-manager");
        await writeText(passwordToCopy);
        await hidePopup();
        // Acknowledge in console for the user's debugging convenience.
        console.info(`pwgen → copied ${target.data.length}-char ${modeToCopy} password`);
        return;
      }
      if (target.kind === "snippet") {
        await pasteSnippet(target.data.id);
      } else if (target.kind === "calc") {
        await pasteText(target.data.display);
      } else if (target.kind === "color") {
        await pasteText(target.data.pasteValue);
      } else if (target.kind === "opener") {
        // Easter-egg paste — drop the German opener into the focused app.
        await pasteText(target.data.text);
      } else if (target.kind === "typed-text") {
        // The typed text as-is (transforms go through the preview's bar).
        await pasteText(target.data.text);
      } else if (target.kind === "app") {
        // Spotlight-like launch. macOS Launch Services activates an
        // already-running instance instead of spawning a duplicate.
        await launchApp(target.data.path);
        await hidePopup();
      } else if (target.kind === "settings-section") {
        // Settings-search jump (v0.164.0): the exact sequence the `settings`
        // command runs — Settings tab + scroll-and-highlight deep link.
        setQuery("");
        setSettingsJump({ id: target.data.id, nonce: Date.now() });
        setActiveTab("settings");
        return;
      } else if (target.kind === "bruno") {
        // SHIFT+Enter copies the COMPLETE breakdown (assumptions + every
        // deduction row + net, exactly what the preview shows) as aligned
        // plain text to the clipboard — for mails/notes.
        if (shiftKey) {
          const { writeText } = await import("@tauri-apps/plugin-clipboard-manager");
          const text = target.data.self
            ? formatBrunoSelfBreakdown(target.data.self)
            : formatBrunoBreakdown(target.data);
          await writeText(text);
          await hidePopup();
          return;
        }
        // Plain Enter: paste the net amount — period-matched. Typing
        // `bruno 5000m` → user is thinking monthly → paste monthly net.
        // Typing `bruno 60000` → yearly. German number format (de-DE Intl).
        const v =
          target.data.period === "monthly" ? target.data.netMonth : target.data.netYear;
        const formatted = new Intl.NumberFormat(locale(), {
          style: "currency",
          currency: "EUR",
          maximumFractionDigits: 2,
        }).format(v);
        await pasteText(formatted);
      } else if (target.kind === "command-suggestion") {
        // Fuzzy/prefix command suggestion. If the completion is already a
        // complete, runnable command (no-arg commands like wakelock /
        // freeze / lock, or a resize preset), RUN it directly on Enter —
        // that's the one-keystroke fuzzy invoke. Tab / → autocompletes
        // without running (handled by the global keydown effect below).
        // Anything still needing an argument (or pwgen, which shows a live
        // preview) yields `false` from dispatchCommand → fill the input.
        // The 2fa sub-rows aren't catalogue commands (hidden trigger), so
        // parseCommand can't run them — dispatch them here: `2fa add` opens
        // the overlay straight on the Add form (its Issuer field is
        // autofocused, so typing there IS the prefill), `2fa` on the list.
        {
          const addCompletion = parse2faAdd(target.data.completion);
          if (addCompletion || is2faTrigger(target.data.completion)) {
            setTotpInitial({
              tab: addCompletion ? "add" : "list",
              issuer: addCompletion?.issuer ?? "",
            });
            setTotpMode(true);
            return;
          }
        }
        const parsed = parseCommand(target.data.completion);
        // `cv` unit completions only FILL — the preview already shows the
        // result, and a target completion must not paste on the same Enter.
        const isConvertFill = parsed?.spec.kind === "convert" && /\s\S/.test(parsed.arg);
        if (
          parsed &&
          !isConvertFill &&
          (await dispatchCommand(parsed.spec.kind, parsed.arg, parsed.spec.keyword))
        ) {
          return;
        }
        setQuery(target.data.completion);
        requestAnimationFrame(() => {
          searchRef.current?.focus();
          const len = target.data.completion.length;
          searchRef.current?.setSelectionRange(len, len);
        });
        return;
      } else if (target.kind === "command") {
        // Runnable power command — dispatch by kind (shared with the
        // fuzzy command-suggestion path above). Pass the typed keyword so
        // the wakelock toast can brand itself Caffeine vs Wakelock.
        const kw = target.data.rawInput.trim().split(/\s+/)[0]?.toLowerCase();
        await dispatchCommand(target.data.commandKind, target.data.arg, kw);
        return;
      } else if (target.kind === "kill-target") {
        // Destructive: confirm before killing. The dialog shows the
        // exact PID + name so the user can't mistake which process
        // they're terminating.
        const { pid, name, force } = target.data;
        const sig = force ? t("preview.kill.sigkill") : t("preview.kill.sigterm");
        if (!(await confirmDialog(`${name}\nPID ${pid}\nSignal: ${sig}`, t("kill.confirm_title")))) {
          return;
        }
        await killProcess(pid, force);
        // Stay open — the user might want to kill another one. Just
        // refresh the snapshot by triggering a re-fetch.
        setProcessSnapshot((cur) => cur.filter((p) => p.pid !== pid));
        return;
      } else if (target.kind === "finder-file") {
        // Open the file in the system default app. The popup hides
        // so focus snaps to whichever app takes it (Preview, etc.).
        await openUrl(`file://${target.data.path}`);
        await hidePopup();
      } else if (target.kind === "clown") {
        // Paste the transformed text (and keep it in history like the other
        // generators). `pasteGenerated` hides the popup itself.
        await pasteGenerated(target.data.output, true);
      } else if (target.kind === "meme") {
        // Copy the meme file to the clipboard (animation preserved), then
        // hide so the user can paste it wherever they were.
        try {
          await copyMeme(target.data.path);
        } catch (e) {
          setPasteError("other");
          console.error("copy_meme failed", e);
          return;
        }
        await hidePopup();
      } else if (target.kind === "figlet-font") {
        // Render the selected font's FULL banner (with the current chip opts).
        // Enter pastes it as text; SHIFT+Enter copies it as a tightly-cropped,
        // theme-coloured PNG (clipboard + history) — for targets that mangle
        // monospace; CMD/CTRL+SHIFT+Enter renders it with a TRANSPARENT
        // background (glyphs in the theme text colour) and does BOTH — saves
        // it to ~/Downloads (revealed) AND copies it to the clipboard.
        try {
          const banner = await figletRender(figletParsed.text, target.data.name, figletOpts);
          if (!banner.text.trim()) return; // nothing to render (empty/all-unsupported)
          if (shiftKey) {
            // Loaded on demand: only the PNG export needs it, and the
            // start-up chunk has a size budget (scripts/check-bundle.mjs).
            const { bannerPngBase64, themePngColors } = await import("./lib/figlet-png");
            const png = bannerPngBase64(banner.text, themePngColors(metaKey));
            if (!png) return;
            if (metaKey) {
              // Copy first (clipboard + history), then save + reveal — the
              // reveal steals focus, so it must be the last visible action.
              await figletCopyPng(png, figletParsed.text);
              await figletSavePng(png, figletParsed.text);
            } else {
              await figletCopyPng(png, figletParsed.text);
            }
            await hidePopup();
          } else {
            await pasteGenerated(banner.text, figletDefaults?.save_history ?? true);
          }
        } catch (e) {
          setPasteError("other");
          console.error("figlet_render/paste failed", e);
        }
        return;
      } else if (target.kind === "social") {
        // Download the Tab-selected mode (video by default; YouTube also offers
        // audio — Tab flips it). Routed through the preview bar via a run signal
        // so its progress animation shows; the popup stays open and the backend
        // reveals the file in Finder on completion.
        setSocialRunSignal((n) => n + 1);
        return;
      } else if (target.kind === "automation-run") {
        // `wa hello world`: run with the typed text as `{text}` (Rust renders
        // a copy and hides the popup). Without a text for a `{text}`
        // automation nothing starts — the row and the preview say why.
        if (target.data.needsText && !target.data.text) return;
        try {
          const m = await import("./lib/automation");
          await m.automationRun(target.data.automation.id, target.data.text || null);
        } catch (e) {
          void showStatusToast("automation", false, t("auto.run_failed"), String(e));
        }
        return;
      } else if (target.kind === "repo-url") {
        await dispatchCommand("repo", target.data.web_url);
        return;
      } else if (target.kind === "help") {
        // `?`-index row: put the command into the search bar, ready to use —
        // with a trailing space when it takes an argument, so typing continues
        // seamlessly. The popup stays open.
        const spec = COMMANDS.find((c) => c.keyword === target.data.command);
        const needsArg = spec ? spec.syntax.trim() !== spec.keyword : false;
        const completion = target.data.command + (needsArg ? " " : "");
        setQuery(completion);
        requestAnimationFrame(() => {
          searchRef.current?.focus();
          searchRef.current?.setSelectionRange(completion.length, completion.length);
        });
        return;
      } else {
        // Clipboard entry. Shift+Enter overrides the plain-text setting
        // and forces the original content type (HTML/RTF formatted paste).
        if (shiftKey) {
          await pasteEntryFormatted(target.data.id);
        } else {
          await pasteEntry(target.data.id);
        }
      }
    } catch (e) {
      console.error("activate failed", e);
      // The backend returns the sentinel "ax.permission_denied" when
      // Accessibility isn't granted, so we can show a tailored prompt
      // pointing the user at the Settings tab.
      const msg = String(e);
      if (msg.includes("ax.permission_denied")) {
        setPasteError("ax");
      } else {
        setPasteError("other");
      }
    }
  };

  // Keep the "activate the selected row" ref current for the native
  // Enter-while-unfocused event (popup-activate-selected). Written in an effect
  // (never during render) so it captures the latest `activate` + `selected`.
  useEffect(() => {
    activateSelectedRef.current = () => void activate(selected);
  });

  // A macOS service handed something over (`services.rs`): a command for the
  // search field (run it when it asks for that), or text for a new snippet.
  // Asked for on the event and once at start — a service can launch the app.
  const serviceRunRef = useRef<string | null>(null);
  const takeServiceHandoff = useCallback(() => {
    void servicesTakeHandoff()
      .then((h) => {
        if (!h) return;
        if (h.snippet !== null) {
          setSnippetPrefill({ body: h.snippet, nonce: Date.now() });
          setActiveTab("snippets");
          return;
        }
        setActiveTab("history");
        serviceRunRef.current = h.run ? h.query : null;
        setQuery(h.query);
      })
      .catch(() => undefined);
  }, []);
  useTauriEvent("service-handoff", takeServiceHandoff, [takeServiceHandoff]);
  useEffect(() => {
    takeServiceHandoff();
  }, [takeServiceHandoff]);
  // Run the handed-over command once its row leads the list (as Enter would).
  useEffect(() => {
    const wanted = serviceRunRef.current;
    if (!wanted || query !== wanted) return;
    const first = combined[0];
    if (first && first.kind === "command") {
      serviceRunRef.current = null;
      void activate(0);
    }
    // `activate` is recreated every render; the effect is keyed on the list.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [combined, query]);

  const onSaveAsNote = async (i: number) => {
    const target = combined[i];
    if (!target || target.kind !== "clip") return;
    try {
      await saveClipAsNote(target.data.id, "", "");
      await refreshNotes();
    } catch (e) {
      console.error("save as note failed", e);
    }
  };

  const onDeleteClip = async (i: number) => {
    const target = combined[i];
    if (!target || target.kind !== "clip") return;
    try {
      await deleteEntry(target.data.id);
      await refreshHistory();
    } catch (e) {
      console.error("delete entry failed", e);
    }
  };

  const onTogglePin = async (i: number, pinned: boolean) => {
    const target = combined[i];
    if (!target || target.kind !== "clip") return;
    try {
      await setClipPinned(target.data.id, pinned);
      // The backend emits clipboard-changed, but refresh eagerly so the row
      // re-orders without waiting for the event round-trip.
      await refreshHistory();
    } catch (e) {
      console.error("toggle pin failed", e);
    }
  };

  const onClearAllHistory = async () => {
    try {
      await clearHistory();
      await refreshHistory();
    } catch (e) {
      console.error("clear history failed", e);
    }
  };

  useKeyboardNav({
    length: combined.length,
    selected,
    setSelected,
    onEnter: (shiftKey, altKey, metaKey) => void activate(selected, shiftKey, altKey, metaKey),
    onEscape: () => {
      // Standard launcher UX: 1st Esc clears active query or pinned filter;
      // 2nd Esc hides the popup.
      if (query.trim().length > 0) {
        setQuery("");
        return;
      }
      if (pinnedOnly) {
        setPinnedOnly(false);
        return;
      }
      void hidePopup();
    },
    // Shift+↑ / Shift+↓ adjust the system output volume by ±5 points,
    // grid-snapped backend-side so repeated presses land on clean multiples
    // of 5. Fire-and-forget — macOS plays its volume feedback.
    onShiftArrow: (direction) => {
      void adjustVolume(direction === "up" ? 5 : -5).catch((e) =>
        console.error("adjust_volume failed", e),
      );
    },
    onNavRepeat: noteNavRepeat,
    // In game mode the game owns the keyboard — disable the popup nav
    // handler so Esc / arrows don't double-fire. BPM mode + TOTP mode
    // own it too (Esc inside each overlay calls its own onExit).
    enabled:
      activeTab === "history" &&
      !gameMode &&
      !bpmMode &&
      !bluetoothFocus &&
      !logiFocus &&
      !recordFocus &&
      !equalizerMode &&
      !totpMode &&
      !pwgenEditing &&
      // The inline snippet editor owns the keyboard while it's open — otherwise
      // Enter would paste the snippet instead of saving the edit.
      snippetEditingId === null &&
      !brightnessFocus &&
      !soundFocus &&
      !hueFocus &&
      !statsFocus &&
      !boomFocus &&
      !uptimeFocus &&
      !weatherFocus &&
      !locFocus &&
      !pagespeedFocus &&
      !adbFocus &&
      !diskFocus &&
      !speedtestFocus &&
      !btsniffFocus &&
      !mailcheckFocus &&
      !clockFocus &&
      !cheatFocus &&
      !meetingFocus &&
      !rickFocus &&
      !repoFocus &&
      !nosleepFocus &&
      !aliasFocus &&
      !benchFocus &&
      !tokensFocus &&
      !limitsFocus &&
      !pulseFocus &&
      !taskFocus &&
      !autoFocus &&
      !retroFocus &&
      !calendarFocus &&
      !convertFocus &&
      !cleanFocus &&
      !transcribeFocus &&
      !githubFocus &&
      !snitchFocus &&
      !shazamFocus,
  });

  // Global Esc fallback (v0.87.6): Esc must close the popup on EVERY tab.
  // The list-nav handler above only runs on the History tab, so Settings /
  // Snippets / Notes / Timesheet / Features had NO Esc path at all. This
  // listener runs in the BUBBLE phase and only when no specialised handler
  // consumed the event (games, inline panels, overlays and the list nav all
  // preventDefault their Esc — their back/exit semantics stay untouched).
  // A focused form field (not the main search box) blurs first — the "back"
  // step — so the second Esc closes the popup.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Escape" || e.repeat || e.defaultPrevented || e.isComposing) return;
      const el = document.activeElement as HTMLElement | null;
      if (
        el &&
        el !== searchRef.current &&
        (el.tagName === "INPUT" ||
          el.tagName === "TEXTAREA" ||
          el.tagName === "SELECT" ||
          el.isContentEditable)
      ) {
        e.preventDefault();
        el.blur();
        return;
      }
      e.preventDefault();
      void hidePopup();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [hidePopup]);


  const current = combined[selected] ?? null;

  // Game mode — a hidden easter egg fully takes over the app-shell. The
  // game owns all input (mouse + keys); Esc inside it calls onExit,
  // which drops us back to the normal popup with a cleared search field.
  if (gameMode) {
    const exitGame = () => {
      setGameMode(null);
      setQuery("");
      setSelected(0);
      requestAnimationFrame(() => searchRef.current?.focus());
    };
    return (
      <div className="flex h-screen w-screen p-2">
        <div className="app-shell fade-in flex h-full w-full flex-col">
          <ErrorBoundary compact onReset={exitGame}>
          <Suspense fallback={<DelayedFallback />}>
          {gameMode === "pong" ? (
            <PongGame onExit={exitGame} />
          ) : gameMode === "space" ? (
            <SpaceInvadersGame onExit={exitGame} />
          ) : gameMode === "flappy" ? (
            <FlappyGame onExit={exitGame} />
          ) : (
            <SnakeGame onExit={exitGame} wrap={gameMode === "snake-wrap"} />
          )}
          </Suspense>
          </ErrorBoundary>
        </div>
      </div>
    );
  }

  // BPM mode — Enter on the `bpm` row takes over the app-shell with
  // the microphone-driven BPM detector. Esc inside the component
  // calls onExit (audio teardown handled there), which drops us back
  // to the normal popup with a cleared query.
  if (bpmMode) {
    const exitBpm = () => {
      setBpmMode(false);
      setQuery("");
      setSelected(0);
      // Drop any pin so click-outside dismiss works normally again.
      void setSuppressHide(false).catch(() => undefined);
      requestAnimationFrame(() => searchRef.current?.focus());
    };
    return (
      <div className="flex h-screen w-screen p-2">
        <div className="app-shell md3-pop-in flex h-full w-full flex-col">
          <Suspense fallback={null}>
          <BpmDetector onExit={exitBpm} />
          </Suspense>
        </div>
      </div>
    );
  }

  // Equalizer mode — Enter on the `equalizer`/`eq` row takes over the
  // app-shell with the microphone-driven spectrum visualizer. Same shape as
  // BPM mode: Esc inside the component calls onExit (audio teardown + pin
  // release handled there).
  if (equalizerMode) {
    const exitEqualizer = () => {
      setEqualizerMode(false);
      setQuery("");
      setSelected(0);
      void setSuppressHide(false).catch(() => undefined);
      requestAnimationFrame(() => searchRef.current?.focus());
    };
    return (
      <div className="flex h-screen w-screen p-2">
        <div className="app-shell md3-pop-in flex h-full w-full flex-col">
          <Suspense fallback={null}>
          <EqualizerVisualizer onExit={exitEqualizer} />
          </Suspense>
        </div>
      </div>
    );
  }

  // 2FA management — full overlay with list / add / import / export.
  if (totpMode) {
    const exitTotp = () => {
      setTotpMode(false);
      setQuery("");
      setSelected(0);
      requestAnimationFrame(() => searchRef.current?.focus());
    };
    return (
      <div className="flex h-screen w-screen p-2">
        <div className="app-shell md3-pop-in flex h-full w-full flex-col">
          <Suspense fallback={null}>
          <TotpOverlay
            onExit={exitTotp}
            onHidePopup={hidePopup}
            initialTab={totpInitial.tab}
            initialIssuer={totpInitial.issuer}
          />
          </Suspense>
        </div>
      </div>
    );
  }

  return (
    <div className="flex h-screen w-screen p-2">
      <div ref={shellRef} className="app-shell fade-in flex h-full w-full flex-col">
        {/* Top strip: collapse toggle (top-left, animated chevron) + a drag
            handle across the rest, so the overlay can be folded to a nub and
            moved out of the way while something runs in the background. Kept
            slim so it barely changes the familiar header. */}
        <div className={"flex shrink-0 items-center " + (collapsed ? "h-full justify-center" : "h-[22px]")}>
          <button
            onPointerDown={handleNubPointerDown}
            onClick={() => {
              if (nubDraggedRef.current) {
                nubDraggedRef.current = false;
                return;
              }
              void toggleCollapsed();
            }}
            title={collapsed ? t("shell.expand") : t("shell.collapse")}
            aria-label={collapsed ? t("shell.expand_aria") : t("shell.collapse_aria")}
            className={
              "flex items-center justify-center gap-1 text-[var(--color-muted)] hover:text-[var(--color-fg)] " +
              (collapsed ? "h-full w-full cursor-grab active:cursor-grabbing" : "h-full shrink-0 px-1.5")
            }
          >
            {collapsed && <GripVertical size={12} className="opacity-55" />}
            <ChevronDown
              size={collapsed ? 16 : 14}
              className={
                "transition-transform duration-(--duration-slow) ease-sharp motion-reduce:transition-none " +
                (collapsed ? "" : "rotate-180")
              }
            />
          </button>
          {!collapsed && <div data-tauri-drag-region className="h-full flex-1" />}
        </div>
        {/* Everything below the strip is hidden while collapsed (the window is
            a tiny nub then); only the strip's chevron remains, to expand. */}
        {!collapsed && (
          <>
        {/* Paste-failure banner — sticky at the top, click-to-dismiss. */}
        {pasteError && (
          <Banner
            className={
              "flex items-start gap-2 border-b px-4 py-2 text-[12px] " +
              (pasteError === "ax"
                ? "border-amber-500/40 bg-amber-500/10"
                : "border-red-500/40 bg-red-500/10")
            }
          >
            <span className="flex-1">
              {pasteError === "ax" ? (
                <InlineMd text={t("banner.paste_ax")} />
              ) : (
                <b>{t("banner.paste_failed")}</b>
              )}
            </span>
            {pasteError === "ax" && (
              <button
                onClick={() => {
                  setActiveTab("settings");
                  setPasteError(null);
                }}
                className="rounded bg-amber-500/30 px-2 py-0.5 text-[11px] font-medium hover:bg-amber-500/40"
              >
                {t("cmd.settings.label")}
              </button>
            )}
            <button
              onClick={() => setPasteError(null)}
              className="rounded px-1.5 text-[var(--color-muted)] hover:bg-[var(--color-surface)]"
              title={t("common.dismiss")}
            >
              ×
            </button>
          </Banner>
        )}

        {pasteboardDenied && (
          <Banner className="flex items-start gap-2 border-b border-amber-500/40 bg-amber-500/10 px-4 py-2 text-[12px]">
            <span className="flex-1">
              <InlineMd text={t("banner.pasteboard_denied")} />
            </span>
            <button
              onClick={() => setActiveTab("settings")}
              className="rounded bg-amber-500/30 px-2 py-0.5 text-[11px] font-medium hover:bg-amber-500/40"
            >
              {t("cmd.settings.label")}
            </button>
          </Banner>
        )}

        {ocrPermissionMissing && (
          <Banner className="flex items-start gap-2 border-b border-amber-500/40 bg-amber-500/10 px-4 py-2 text-[12px]">
            <span className="flex-1">
              <InlineMd text={t("banner.ocr")} />
            </span>
            <button
              onClick={() => {
                setActiveTab("settings");
                setOcrPermissionMissing(false);
              }}
              className="rounded bg-amber-500/30 px-2 py-0.5 text-[11px] font-medium hover:bg-amber-500/40"
            >
              {t("cmd.settings.label")}
            </button>
            <button
              onClick={() => setOcrPermissionMissing(false)}
              className="rounded px-1.5 text-[var(--color-muted)] hover:bg-[var(--color-surface)]"
              title={t("common.dismiss")}
            >
              ×
            </button>
          </Banner>
        )}

        {expanderPermissionMissing && (
          <Banner className="flex items-start gap-2 border-b border-amber-500/40 bg-amber-500/10 px-4 py-2 text-[12px]">
            <span className="flex-1">
              <InlineMd text={t("banner.expander_ax")} />
            </span>
            <button
              onClick={() => setExpanderPermissionMissing(false)}
              className="rounded px-1.5 text-[var(--color-muted)] hover:bg-[var(--color-surface)]"
              title={t("common.dismiss")}
            >
              ×
            </button>
          </Banner>
        )}

        {finderAutomationDenied && (
          <Banner className="flex items-start gap-2 border-b border-amber-500/40 bg-amber-500/10 px-4 py-2 text-[12px]">
            <span className="flex-1">
              <InlineMd text={t("banner.finder")} />
            </span>
            <button
              onClick={() => setFinderAutomationDenied(false)}
              className="rounded px-1.5 text-[var(--color-muted)] hover:bg-[var(--color-surface)]"
              title={t("common.dismiss")}
            >
              ×
            </button>
          </Banner>
        )}

        {expanderBlocked && (
          <Banner className="flex items-start gap-2 border-b border-amber-500/40 bg-amber-500/10 px-4 py-2 text-[12px]">
            <span className="flex-1">
              {expanderBlocked === "password" ? (
                <InlineMd text={t("banner.expander_password")} />
              ) : expanderBlocked === "secure_input" ? (
                <InlineMd text={t("banner.expander_secure")} />
              ) : expanderBlocked === "terminal-empty" ? (
                <InlineMd text={t("banner.expander_empty")} />
              ) : (
                <InlineMd text={t("banner.expander_nomatch")} />
              )}
            </span>
            <button
              onClick={() => setExpanderBlocked(null)}
              className="rounded px-1.5 text-[var(--color-muted)] hover:bg-[var(--color-surface)]"
              title={t("common.dismiss")}
            >
              ×
            </button>
          </Banner>
        )}

        {timerFiredLabel && (
          <Banner className="flex items-start gap-2 border-b border-[var(--color-accent)]/60 bg-[var(--color-accent)]/15 px-4 py-2 text-[12px]">
            <span className="flex-1">
              ⏰ <b>{t("banner.timer_done", { label: timerFiredLabel })}</b>{" "}
              <span className="text-[var(--color-muted)]">
                {t("banner.timer_done_hint")}
              </span>
            </span>
            <button
              onClick={() => setTimerFired(null)}
              className="rounded px-1.5 text-[var(--color-muted)] hover:bg-[var(--color-surface)]"
              title={t("common.dismiss")}
            >
              ×
            </button>
          </Banner>
        )}

        {/* Header — fixed height, tab buttons anchored top-right.
            TabBar measures its own rendered width and reports it here; we
            publish it as `--tab-reserve` so the search input / title (and the
            clear button) reserve exactly enough room and never sit under the
            tabs. +28px = the strip's right-3 offset (12) + a 16px gap, so the
            clear × lands with clear air to the left of the tabs. Falls back to
            the class default (260px) for the single pre-measure frame. */}
        <div
          className="relative shrink-0"
          style={
            tabStripW > 0
              ? ({ "--tab-reserve": `${tabStripW + 28}px` } as CSSProperties)
              : undefined
          }
        >
          {activeTab === "history" ? (
            <SearchBar
              ref={searchRef}
              value={query}
              onChange={setQuery}
              calcMode={calcResult !== null || convertResult !== null}
              completion={completionHint}
            />
          ) : (
            <div className="flex h-14 items-center border-b border-[var(--color-border)] pl-4 pr-[var(--tab-reserve,260px)]">
              <span className="text-[15px] font-semibold">
                {t(TAB_KEYS[activeTab])}
              </span>
            </div>
          )}
          <TabBar
            active={activeTab}
            onWidth={setTabStripW}
            onSelect={(tab) => {
              setActiveTab(tab);
              if (tab === "snippets") void refreshSnippets();
              if (tab === "notes") void refreshNotes();
            }}
          />
        </div>

        {/* Content — keyed on the active tab so it replays the MD3
            emphasized-decelerate enter transition on every tab switch. */}
        <div key={activeTab} className="panel-enter flex min-h-0 flex-1 flex-col">
          <ErrorBoundary compact onReset={() => setActiveTab("history")}>
          <Suspense fallback={<DelayedFallback />}>
          {activeTab === "history" ? (
            <div className="flex min-h-0 flex-1">
              <div
                className={
                  "w-2/5 border-r border-[var(--color-border)]" +
                  (listEntrance ? " md3-list-enter" : "")
                }
              >
                <HistoryList
                  entries={combined}
                  selectedIndex={selected}
                  onSelect={setSelected}
                  onActivate={activate}
                  onSaveAsNote={onSaveAsNote}
                  onDeleteClip={onDeleteClip}
                  onTogglePin={onTogglePin}
                  onClearAll={onClearAllHistory}
                  lineageHighlight={lineageHighlight}
                  pinnedOnly={pinnedOnly}
                  pinnedCount={pinnedCount}
                  onTogglePinnedOnly={togglePinnedOnly}
                  navInstant={navInstant}
                />
              </div>
              <div className="w-3/5 min-w-0">
                <ErrorBoundary compact onReset={() => { setQuery(""); setSelected(0); }}>
                <Suspense fallback={<DelayedFallback />}>
                {(() => {
                  const previewNode = (
                    <div ref={previewFadeRef} className="h-full min-h-0">
                      <PreviewPanel
                        entry={current}
                        pwgenMode={pwgenMode}
                        onPwgenModeChange={(m) => {
                          setPwgenMode(m);
                          setPwgenSeed((s) => s + 1);
                        }}
                        onPwgenReroll={() => setPwgenSeed((s) => s + 1)}
                        onPwgenEdit={(value) =>
                          setPwgenEdit({ seed: pwgenSeed, query, mode: pwgenMode, value })
                        }
                        onPwgenEditingChange={setPwgenEditing}
                        onPwgenCommit={async () => {
                          if (current?.kind !== "pwgen") return;
                          const { writeText } =
                            await import("@tauri-apps/plugin-clipboard-manager");
                          await writeText(current.data.password);
                          await hidePopup();
                        }}
                        socialMode={socialMode}
                        onSocialModeChange={setSocialMode}
                        socialRunSignal={socialRunSignal}
                        onAnalyzeRepo={openRepoPanel}
                        onAutomate={openAutomation}
                        onEditAutomation={editAutomation}
                        fakerCatalog={fakerCat}
                        fakerDefaults={fakerDef}
                        fakerReroll={fakerReroll}
                        secCatalog={secCat}
                        secDefaults={secDef}
                        figletText={figletParsed.text}
                        figletOpts={figletOpts}
                        onFigletOptsChange={(patch) =>
                          setFigletOptsOverride((prev) => ({ ...prev, ...patch }))
                        }
                        liveTranslation={liveTranslation}
                        onTotpAdd={(issuer) => {
                          setTotpInitial({ tab: "add", issuer: issuer ?? "" });
                          setTotpMode(true);
                        }}
                        snippetCategories={snippetCategories}
                        snippetEditing={
                          current?.kind === "snippet" && snippetEditingId === current.data.id
                        }
                        onSnippetEdit={() => {
                          if (current?.kind === "snippet") setSnippetEditingId(current.data.id);
                        }}
                        onSnippetSaved={async () => {
                          await refreshSnippets();
                          setSnippetEditingId(null);
                          // Hand the keyboard back to the list so Enter pastes the
                          // edited version straight away — the query is untouched.
                          searchRef.current?.focus();
                        }}
                        onSnippetEditCancel={() => {
                          setSnippetEditingId(null);
                          searchRef.current?.focus();
                        }}
                      />
                    </div>
                  );
                  // When the user arrows off row 0 onto a clipboard clip / snippet /
                  // app / settings row, never let a show-while-typed command panel
                  // lock out the selected entry's preview.
                  const previewSelectedRow =
                    selected > 0 &&
                    current != null &&
                    current.kind !== "command" &&
                    current.kind !== "command-suggestion" &&
                    current.kind !== "arg-suggestion" &&
                    current.kind !== "help";
                  if (helpTarget) {
                    return (
                      <div className="md3-pop-in h-full">
                        <CommandHelp
                          target={(() => {
                            // Index mode: the preview follows the list selection —
                            // arrow through commands, read their full docs live.
                            if (helpTarget.kind === "index" && helpMod) {
                              const sel = combined[selected];
                              if (sel?.kind === "help") {
                                const doc = helpMod.lookupDoc(sel.data.command);
                                if (doc) return { kind: "doc", doc } as HelpTarget;
                              }
                            }
                            return helpTarget;
                          })()}
                          onNavigate={(q) => {
                            setQuery(q);
                            requestAnimationFrame(() => searchRef.current?.focus());
                          }}
                        />
                      </div>
                    );
                  }
                  if (previewSelectedRow) return previewNode;
                  return brightnessMode ? (
                  <div className="md3-pop-in h-full">
                    <BrightnessPanel
                      focused={brightnessFocus}
                      onUnfocus={() => {
                        setBrightnessFocus(false);
                        requestAnimationFrame(() => searchRef.current?.focus());
                      }}
                      onExit={() => {
                        setBrightnessMode(false);
                        setBrightnessFocus(false);
                        requestAnimationFrame(() => searchRef.current?.focus());
                      }}
                    />
                  </div>
                ) : soundMode ? (
                  <div className="md3-pop-in h-full">
                    <SoundPanel
                      focused={soundFocus}
                      onExit={() => {
                        setSoundMode(false);
                        setSoundFocus(false);
                        requestAnimationFrame(() => searchRef.current?.focus());
                      }}
                    />
                  </div>
                ) : hueMode ? (
                  <div className="md3-pop-in h-full">
                    <HuePanel
                      focused={hueFocus}
                      onExit={() => {
                        setHueMode(false);
                        setHueFocus(false);
                        requestAnimationFrame(() => searchRef.current?.focus());
                      }}
                    />
                  </div>
                ) : nospeakerMode ? (
                  <div className="md3-pop-in h-full">
                    <NoSpeakerPanel
                      focused={nospeakerFocus}
                      initialText={parsedCommand?.spec.kind === "nospeaker" ? parsedCommand.arg : ""}
                      onExit={() => {
                        setNospeakerMode(false);
                        setNospeakerFocus(false);
                        requestAnimationFrame(() => searchRef.current?.focus());
                      }}
                    />
                  </div>
                ) : trimMode ? (
                  <div className="md3-pop-in h-full">
                    <TrimPanel
                      focused={trimFocus}
                      initialPath={parsedCommand?.spec.kind === "trim" ? parsedCommand.arg : ""}
                      finderPaths={finderFiles?.map((f) => f.path)}
                      onExit={() => {
                        setTrimMode(false);
                        setTrimFocus(false);
                        requestAnimationFrame(() => searchRef.current?.focus());
                      }}
                    />
                  </div>
                ) : irisMode ? (
                  <div className="md3-pop-in h-full">
                    <IrisPanel />
                  </div>
                ) : statsMode ? (
                  <div className="md3-pop-in h-full">
                    <StatsPanel
                      focused={statsFocus}
                      onExit={() => {
                        setStatsMode(false);
                        setStatsFocus(false);
                        requestAnimationFrame(() => searchRef.current?.focus());
                      }}
                    />
                  </div>
                ) : gesturesMode ? (
                  <div className="md3-pop-in h-full">
                    <GesturesPanel key={gesturesRev} start={gesturesStart} />
                  </div>
                ) : lumenMode ? (
                  <div className="md3-pop-in h-full">
                    <LumenPanel />
                  </div>
                ) : boomMode ? (
                  <div className="md3-pop-in h-full">
                    <BoomPanel
                      focused={boomFocus}
                      onInteract={() =>
                        requestAnimationFrame(() => searchRef.current?.focus())
                      }
                      onExit={() => {
                        setBoomMode(false);
                        setBoomFocus(false);
                        requestAnimationFrame(() => searchRef.current?.focus());
                      }}
                    />
                  </div>
                ) : uptimeMode ? (
                  <div className="md3-pop-in h-full">
                    <UptimePanel
                      focused={uptimeFocus}
                      onExit={() => {
                        setUptimeMode(false);
                        setUptimeFocus(false);
                        requestAnimationFrame(() => searchRef.current?.focus());
                      }}
                    />
                  </div>
                ) : benchMode ? (
                  <div className="md3-pop-in h-full">
                    <BenchPanel
                      focused={benchFocus}
                      onExit={() => {
                        setBenchMode(false);
                        setBenchFocus(false);
                        requestAnimationFrame(() => searchRef.current?.focus());
                      }}
                    />
                  </div>
                ) : aliasMode ? (
                  <div className="md3-pop-in h-full">
                    <AliasPanel
                      arg={isAliasCmd ? (parsedCommand?.arg ?? "") : ""}
                      focused={aliasFocus}
                      onExit={() => {
                        setAliasMode(false);
                        setAliasFocus(false);
                        requestAnimationFrame(() => searchRef.current?.focus());
                      }}
                    />
                  </div>
                ) : nosleepMode ? (
                  <div className="md3-pop-in h-full">
                    <NoSleepPanel
                      arg={isNosleepCmd ? (parsedCommand?.arg ?? "") : ""}
                      focused={nosleepFocus}
                      onExit={() => {
                        setNosleepMode(false);
                        setNosleepFocus(false);
                        setAliasMode(false);
                        setAliasFocus(false);
                        requestAnimationFrame(() => searchRef.current?.focus());
                      }}
                    />
                  </div>
                ) : repoMode ? (
                  <div className="md3-pop-in h-full">
                    <RepoPanel
                      arg={isRepoCmd ? (parsedCommand?.arg ?? "") : ""}
                      autoExport={repoAutoExport}
                      focused={repoFocus}
                      onExit={() => {
                        setRepoMode(false);
                        setRepoFocus(false);
                        requestAnimationFrame(() => searchRef.current?.focus());
                      }}
                    />
                  </div>
                ) : rickMode ? (
                  <div className="md3-pop-in h-full">
                    <RickrollPanel
                      focused={rickFocus}
                      onExit={() => {
                        setRickMode(false);
                        setRickFocus(false);
                        requestAnimationFrame(() => searchRef.current?.focus());
                      }}
                    />
                  </div>
                ) : meetingMode ? (
                  <div className="md3-pop-in h-full">
                    <MeetingPanel
                      focused={meetingFocus}
                      runSignal={meetingRun}
                      onExit={() => {
                        setMeetingMode(false);
                        setMeetingFocus(false);
                        requestAnimationFrame(() => searchRef.current?.focus());
                      }}
                    />
                  </div>
                ) : cheatMode ? (
                  <div className="md3-pop-in h-full">
                    <CheatsheetPanel
                      filter={parsedCommand?.spec.kind === "cheatsheet" ? (parsedCommand.arg ?? "") : ""}
                      focused={cheatFocus}
                      onExit={() => {
                        setCheatMode(false);
                        setCheatFocus(false);
                        requestAnimationFrame(() => searchRef.current?.focus());
                      }}
                    />
                  </div>
                ) : clockMode ? (
                  <div className="md3-pop-in h-full">
                    <ClockPanel
                      focused={clockFocus}
                      onExit={() => {
                        setClockMode(false);
                        setClockFocus(false);
                        requestAnimationFrame(() => searchRef.current?.focus());
                      }}
                    />
                  </div>
                ) : speedtestMode ? (
                  <div className="md3-pop-in h-full">
                    <SpeedtestPanel
                      focused={speedtestFocus}
                      onExit={() => {
                        setSpeedtestMode(false);
                        setSpeedtestFocus(false);
                        requestAnimationFrame(() => searchRef.current?.focus());
                      }}
                    />
                  </div>
                ) : diskMode ? (
                  <div className="md3-pop-in h-full">
                    <DiskPanel
                      arg={isDiskCmd ? (parsedCommand?.arg ?? "") : ""}
                      focused={diskFocus}
                      onExit={() => {
                        setDiskMode(false);
                        setDiskFocus(false);
                        requestAnimationFrame(() => searchRef.current?.focus());
                      }}
                    />
                  </div>
                ) : btsniffMode ? (
                  <div className="md3-pop-in h-full">
                    <BluetoothCapturePanel
                      focused={btsniffFocus}
                      onExit={() => {
                        setBtsniffMode(false);
                        setBtsniffFocus(false);
                        requestAnimationFrame(() => searchRef.current?.focus());
                      }}
                    />
                  </div>
                ) : mailcheckMode ? (
                  <div className="md3-pop-in h-full">
                    <MailCheckPanel
                      email={isMailcheckCmd ? (parsedCommand?.arg ?? "") : ""}
                      focused={mailcheckFocus}
                      onExit={() => {
                        setMailcheckMode(false);
                        setMailcheckFocus(false);
                        requestAnimationFrame(() => searchRef.current?.focus());
                      }}
                    />
                  </div>
                ) : adbMode ? (
                  <div className="md3-pop-in h-full">
                    <AdbPanel
                      request={adbRequest}
                      focused={adbFocus}
                      onExit={() => {
                        setAdbMode(false);
                        setAdbFocus(false);
                        requestAnimationFrame(() => searchRef.current?.focus());
                      }}
                    />
                  </div>
                ) : pagespeedMode ? (
                  <div className="md3-pop-in h-full">
                    <PagespeedPanel
                      focused={pagespeedFocus}
                      arg={isPagespeedCmd ? (parsedCommand?.arg ?? "") : ""}
                      onExit={() => {
                        setPagespeedMode(false);
                        setPagespeedFocus(false);
                        requestAnimationFrame(() => searchRef.current?.focus());
                      }}
                    />
                  </div>
                ) : locMode ? (
                  <div className="md3-pop-in h-full">
                    <LocPanel
                      focused={locFocus}
                      arg={isLocCmd ? (parsedCommand?.arg ?? "") : ""}
                      onExit={() => {
                        setLocMode(false);
                        setLocFocus(false);
                        requestAnimationFrame(() => searchRef.current?.focus());
                      }}
                    />
                  </div>
                ) : ipMode ? (
                  <div className="md3-pop-in h-full">
                    <IpPanel
                      focused={ipFocus}
                      onExit={() => {
                        setIpMode(false);
                        setIpFocus(false);
                        requestAnimationFrame(() => searchRef.current?.focus());
                      }}
                    />
                  </div>
                ) : weatherMode ? (
                  <div className="md3-pop-in h-full">
                    <WeatherPanel
                      focused={weatherFocus}
                      arg={isWeatherCmd ? (parsedCommand?.arg ?? "") : ""}
                      onInteract={() =>
                        requestAnimationFrame(() => searchRef.current?.focus())
                      }
                      onExit={() => {
                        setWeatherMode(false);
                        setWeatherFocus(false);
                        requestAnimationFrame(() => searchRef.current?.focus());
                      }}
                    />
                  </div>
                ) : autoMode && autoHit && !autoFocus ? (
                  <div className="md3-pop-in h-full">
                    <AutomationCommandPreview
                      key={autoHit.id}
                      automation={autoHit}
                      text=""
                      onOpenEditor={editAutomation}
                    />
                  </div>
                ) : autoMode ? (
                  <div className="md3-pop-in h-full">
                    <AutomationPanel
                      arg={isAutoCmd ? (parsedCommand?.arg ?? "") : ""}
                      focused={autoFocus}
                      runSignal={autoRun}
                      draft={autoDraft}
                      onDraftConsumed={clearAutoDraft}
                      onExit={() => {
                        setAutoMode(false);
                        setAutoFocus(false);
                        setQuery("");
                        requestAnimationFrame(() => searchRef.current?.focus());
                      }}
                    />
                  </div>
                ) : taskMode ? (
                  <div className="md3-pop-in h-full">
                    <TasksPanel
                      arg={isTaskCmd ? (parsedCommand?.arg ?? "") : ""}
                      focused={taskFocus}
                      onExit={() => {
                        setTaskMode(false);
                        setTaskFocus(false);
                        requestAnimationFrame(() => searchRef.current?.focus());
                      }}
                      onOpenSettings={() => {
                        setQuery("");
                        setSettingsJump({ id: "ai", nonce: Date.now() });
                        setActiveTab("settings");
                      }}
                    />
                  </div>
                ) : pulseMode ? (
                  <div className="md3-pop-in h-full">
                    <PulsePanel
                      focused={pulseFocus}
                      onOpenSettings={() => {
                        setSettingsJump({ id: "pulse", nonce: Date.now() });
                        setActiveTab("settings");
                      }}
                      onExit={() => {
                        setPulseMode(false);
                        setPulseFocus(false);
                        requestAnimationFrame(() => searchRef.current?.focus());
                      }}
                    />
                  </div>
                ) : limitsMode ? (
                  <div className="md3-pop-in h-full">
                    <ClaudeLimitsPanel
                      focused={limitsFocus}
                      onExit={() => {
                        setLimitsMode(false);
                        setLimitsFocus(false);
                        requestAnimationFrame(() => searchRef.current?.focus());
                      }}
                    />
                  </div>
                ) : tokensMode ? (
                  <div className="md3-pop-in h-full">
                    <TokensPanel
                      focused={tokensFocus}
                      onExit={() => {
                        setTokensMode(false);
                        setTokensFocus(false);
                        requestAnimationFrame(() => searchRef.current?.focus());
                      }}
                    />
                  </div>
                ) : recordMode ? (
                  <div className="md3-pop-in h-full">
                    <RecordPanel
                      focused={recordFocus}
                      query={isRecordCmd ? (parsedCommand?.arg ?? "") : ""}
                      openSignal={recordOpenSignal}
                      onRequestFocus={() => setRecordFocus(true)}
                      onExit={() => {
                        setRecordFocus(false);
                        requestAnimationFrame(() => searchRef.current?.focus());
                      }}
                    />
                  </div>
                ) : bluetoothMode ? (
                  <div className="md3-pop-in h-full">
                    <BluetoothPanel
                      focused={bluetoothFocus}
                      onExit={() => {
                        setBluetoothFocus(false);
                        requestAnimationFrame(() => searchRef.current?.focus());
                      }}
                    />
                  </div>
                ) : logiMode ? (
                  <div className="md3-pop-in h-full">
                    <LogiPanel
                      focused={logiFocus}
                      onExit={() => {
                        setLogiFocus(false);
                        requestAnimationFrame(() => searchRef.current?.focus());
                      }}
                    />
                  </div>
                ) : retroMode ? (
                  <div className="md3-pop-in h-full">
                    <RetroPanel
                      focused={retroFocus}
                      keyword={retroKind === "16bit" ? "16bit" : "8bit"}
                      onExit={() => {
                        setRetroFocus(false);
                        requestAnimationFrame(() => searchRef.current?.focus());
                      }}
                    />
                  </div>
                ) : dezibelMode ? (
                  <div className="md3-pop-in h-full">
                    <DezibelPanel />
                  </div>
                ) : timerQ ? (
                  <div className="md3-pop-in h-full">
                    <TimerPanel kind={timerQ.kind} arg={timerQ.arg} />
                  </div>
                ) : isResizeCmd ? (
                  <div className="md3-pop-in h-full">
                    <ResizePanel
                      arg={resizeQueryArg(query)}
                      files={resizeSel?.files ?? null}
                      selectionReadable={resizeSel?.readable ?? true}
                    />
                  </div>
                ) : randomMode ? (
                  <div className="md3-pop-in h-full">
                    <RandomPanel
                      arg={isRandomCmd ? (parsedCommand?.arg ?? "") : ""}
                      onValue={(n) => {
                        randomValueRef.current = n;
                      }}
                      onInteract={() =>
                        requestAnimationFrame(() => searchRef.current?.focus())
                      }
                    />
                  </div>
                ) : convertMode ? (
                  <div className="md3-pop-in h-full">
                    <ConvertPanel
                      parse={convertParse}
                      rates={convertRates}
                      fx={fx}
                      fxLoading={fxLoading}
                      focused={convertFocus}
                      onArgChange={(a) => {
                        const kw = parsedCommand?.spec.keyword ?? "cv";
                        setQuery(a ? `${kw} ${a}` : kw);
                      }}
                      onPick={(text) => {
                        void pasteText(text).then(() => hidePopup());
                      }}
                      onRefreshRates={() => loadFx(true)}
                      onEngage={() => setConvertFocus(true)}
                      onInteract={() => {
                        // Keep typing in the panel's own value field; any
                        // other click hands focus back to the search bar.
                        const el = document.activeElement as HTMLElement | null;
                        if (el && (el.tagName === "INPUT" || el.tagName === "SELECT")) return;
                        requestAnimationFrame(() => searchRef.current?.focus());
                      }}
                      onExit={() => {
                        setConvertFocus(false);
                        requestAnimationFrame(() => searchRef.current?.focus());
                      }}
                    />
                  </div>
                ) : calendarMode ? (
                  <div className="md3-pop-in h-full">
                    <CalendarPanel
                      focused={calendarFocus}
                      arg={isCalendarCmd ? (parsedCommand?.arg ?? "") : ""}
                      onInteract={() =>
                        requestAnimationFrame(() => searchRef.current?.focus())
                      }
                      onExit={() => {
                        setCalendarMode(false);
                        setCalendarFocus(false);
                        requestAnimationFrame(() => searchRef.current?.focus());
                      }}
                    />
                  </div>
                ) : spotifyCmd ? (
                  <div className="md3-pop-in h-full">
                    <SpotifyPanel
                      cmd={spotifyCmd}
                      focused={spotifyFocus}
                      runSignal={spotifyRun}
                      onQuery={(q) => setQuery(q)}
                      onExit={() => {
                        setSpotifyFocus(false);
                        requestAnimationFrame(() => searchRef.current?.focus());
                      }}
                    />
                  </div>
                ) : isMusicCmd ? (
                  <div className="md3-pop-in h-full">
                    <MusicPanel arg={parsedCommand?.arg ?? ""} runSignal={musicRun} />
                  </div>
                ) : isVorlesenCmd ? (
                  <div className="md3-pop-in h-full">
                    <TtsPanel text={parsedCommand?.arg ?? ""} runSignal={ttsRun} />
                  </div>
                ) : githubCmd ? (
                  <div className="md3-pop-in h-full">
                    <GithubPanel
                      cmd={githubCmd}
                      focused={githubFocus}
                      runSignal={githubRun}
                      onQuery={(q) => setQuery(q)}
                      onExit={() => {
                        setGithubFocus(false);
                        requestAnimationFrame(() => searchRef.current?.focus());
                      }}
                    />
                  </div>
                ) : transcribeLive ? (
                  <div className="md3-pop-in h-full">
                    <TranscribeLivePanel
                      job={liveJob}
                      startError={liveStartError}
                      onStart={(mode) =>
                        void startDictation(
                          mode && mode !== "dictate"
                            ? startArg(mode)
                            : liveAction(parsedCommand?.arg ?? "") === "start"
                              ? (parsedCommand?.arg ?? "--start")
                              : "--start",
                        )
                      }
                      onStop={() => void stopDictation()}
                      onCancel={() => void transcribeLiveCancel()}
                      onCopy={(text) =>
                        void import("@tauri-apps/plugin-clipboard-manager").then((m) => m.writeText(text))
                      }
                    />
                  </div>
                ) : transcribeMode ? (
                  <div className="md3-pop-in h-full">
                    <TranscribePanel
                      job={transcribeJob}
                      focused={transcribeFocus}
                      onRestart={() => void startTranscribe(isTranscribeCmd ? (parsedCommand?.arg ?? "") : "")}
                      onDropFiles={dropTranscribe}
                      onExit={() => {
                        setTranscribeMode(false);
                        setTranscribeFocus(false);
                        requestAnimationFrame(() => searchRef.current?.focus());
                      }}
                    />
                  </div>
                ) : cleanMode ? (
                  <div className="md3-pop-in h-full">
                    <CleanPanel
                      focused={cleanFocus}
                      onInteract={() =>
                        requestAnimationFrame(() => searchRef.current?.focus())
                      }
                      onExit={() => {
                        setCleanMode(false);
                        setCleanFocus(false);
                        requestAnimationFrame(() => searchRef.current?.focus());
                      }}
                    />
                  </div>
                ) : snitchMode === "apps" ? (
                  <div className="md3-pop-in h-full">
                    <SnitchPanel
                      focused={snitchFocus}
                      onInteract={() =>
                        requestAnimationFrame(() => searchRef.current?.focus())
                      }
                      onExit={() => {
                        setSnitchMode(null);
                        setSnitchFocus(false);
                        requestAnimationFrame(() => searchRef.current?.focus());
                      }}
                    />
                  </div>
                ) : snitchMode === "map" ? (
                  <div className="md3-pop-in h-full">
                    <SnitchMapPanel
                      focused={snitchFocus}
                      onExit={() => {
                        setSnitchMode(null);
                        setSnitchFocus(false);
                        requestAnimationFrame(() => searchRef.current?.focus());
                      }}
                    />
                  </div>
                ) : shazamMode ? (
                  <div className="md3-pop-in h-full">
                    <ShazamPanel
                      focused={shazamFocus}
                      initialView={shazamMode === "history" ? "history" : "recognize"}
                      captureLyrics={shazamMode === "lyrics"}
                      viewSignal={shazamSignal}
                      onExit={() => {
                        setShazamMode(null);
                        setShazamFocus(false);
                        requestAnimationFrame(() => searchRef.current?.focus());
                      }}
                    />
                  </div>
                ) : previewNode;
                })()}
                </Suspense>
                </ErrorBoundary>
              </div>
            </div>
          ) : activeTab === "snippets" ? (
            <SnippetsPanel snippets={snippets} categories={snippetCategories} onRefresh={refreshSnippets} prefill={snippetPrefill} />
          ) : activeTab === "notes" ? (
            <NotesPanel
              notes={notes}
              categories={noteCategories}
              onRefresh={refreshNotes}
            />
          ) : activeTab === "timesheet" ? (
            <TimesheetPanel />
          ) : activeTab === "features" ? (
            <FeaturesPanel
              onTryCommand={(cmd) => {
                setActiveTab("history");
                setQuery(cmd);
                requestAnimationFrame(() => searchRef.current?.focus());
              }}
            />
          ) : (
            <SettingsPanel
              key={settingsRev}
              jumpTo={settingsJump}
              onBackupImported={async () => {
                // After a Backup → Import, refresh every list that might
                // have new rows. History reloads itself via the
                // `clipboard-changed` event the watcher emits, but Notes
                // and Snippets need an explicit nudge.
                await Promise.all([refreshHistory(), refreshSnippets(), refreshNotes()]);
              }}
            />
          )}
          </Suspense>
          </ErrorBoundary>
        </div>

        <Footer
          version={version}
          finderContext={finderCtx}
          audio={
            audioView && {
              view: audioView,
              onOpen: refreshAudioRoute,
              onSelect: (id) => void setAudioOutput(id).catch(() => undefined).finally(refreshAudioSoon),
              onToggleBoom: () =>
                void getBoomConfig()
                  .then((c) => setBoomConfig({ ...c, enabled: !c.enabled }))
                  .catch(() => undefined)
                  .finally(refreshAudioSoon),
            }
          }
          onRevealFolder={(dir) => void revealPath(dir).catch(() => undefined)}
          wakelockActive={wakelockActive}
          activeTimerCount={activeTimerCount}
          trackingActive={trackStatusState.active}
          dictating={isLiveRecording(liveJob)}
          trackingPaused={trackStatusState.paused}
          sleepStatus={sleepStatus}
          freeSpace={freeSpace}
          darkWake={darkWake}
          onWakeMode={(next) => {
            // The footer's sleep menu picks a mode (v0.294.1): off · Mac
            // awake (dark) · display on (full). keepPopup:
            // the user is mid-session in the popup — it STAYS OPEN, the toast
            // flourish still pops, and the LED/tooltip update via the
            // `wakelock-changed` event (v0.130.0). The typed `wakelock`
            // command keeps the historical hide-then-toast flow.
            void wakelockSet(next !== "off", "wakelock", next === "full" ? "full" : "dark", true);
          }}
        />
          </>
        )}
      </div>
    </div>
  );
}

const TAB_ITEMS = [
  ["history", "tab.history"],
  ["snippets", "tab.snippets"],
  ["notes", "tab.notes"],
  ["timesheet", "tab.timesheet"],
  ["features", "tab.features"],
  ["settings", "tab.settings"],
] as const satisfies ReadonlyArray<readonly [string, MessageKey]>;

type TabId = (typeof TAB_ITEMS)[number][0];
const TAB_KEYS = Object.fromEntries(TAB_ITEMS) as Record<TabId, MessageKey>;

/** Header tab bar with a SLIDING pill indicator (v0.88.0): the accent pill is
 *  one shared element that glides under the active tab (measured left/width,
 *  transform+width transition on the MD3 emphasized curve) instead of each
 *  button repainting its own background. Buttons keep the tactile press. */
/** Top-of-popup notice (permission / paste / timer banners). The freshly
 *  appearing banner UNFOLDS via grid-template-rows 0fr → 1fr
 *  (`banner-expand`, Etappe 6) — the one sanctioned layout animation:
 *  the only clean CSS way to animate an unknown height. Replaces the
 *  md3-banner-in drop-in. */
function Banner({ className, children }: { className: string; children: React.ReactNode }) {
  return (
    <div className="banner-expand">
      <div className={className}>{children}</div>
    </div>
  );
}

function TabBar({
  active,
  onSelect,
  onWidth,
}: {
  active: TabId;
  onSelect: (tab: TabId) => void;
  /** Report the strip's rendered width so the header can reserve exactly that
      much room for the input/title — no hard-coded number to keep in sync. */
  onWidth?: (w: number) => void;
}) {
  // The labels change width with the language — re-measure the pill then.
  const lang = useLang();
  const btnRefs = useRef<Partial<Record<TabId, HTMLButtonElement | null>>>({});
  const rootRef = useRef<HTMLDivElement>(null);
  const [pill, setPill] = useState<{ x: number; w: number } | null>(null);

  useLayoutEffect(() => {
    const el = btnRefs.current[active];
    if (!el) return;
    setPill({ x: el.offsetLeft, w: el.offsetWidth });
  }, [active, lang]);

  // Measure pre-paint + keep it fresh (font load / DPI / window resize). A
  // ResizeObserver re-reporting the same width is a no-op setState (React
  // bails), so this can't loop. `onWidth` is App's setState → stable identity.
  useLayoutEffect(() => {
    const el = rootRef.current;
    if (!el || !onWidth) return;
    const report = () => onWidth(el.offsetWidth);
    report();
    const ro = new ResizeObserver(report);
    ro.observe(el);
    return () => ro.disconnect();
  }, [onWidth]);

  return (
    <div
      ref={rootRef}
      role="tablist"
      className="absolute right-3 top-1/2 flex -translate-y-1/2 gap-1"
    >
      {/* The gliding indicator — behind the labels. */}
      {pill && (
        <span
          aria-hidden
          className="absolute top-0 left-0 h-full rounded bg-[var(--color-accent)] transition-[transform,width] duration-(--duration-base) ease-sharp motion-reduce:transition-none"
          style={{ transform: `translateX(${pill.x}px)`, width: pill.w }}
        />
      )}
      {TAB_ITEMS.map(([id, labelKey]) => (
        <button
          key={id}
          role="tab"
          aria-selected={active === id}
          ref={(el) => {
            btnRefs.current[id] = el;
          }}
          onClick={() => onSelect(id)}
          className={
            "relative z-10 rounded px-2 py-1 text-[11px] font-medium whitespace-nowrap transition-colors duration-200 active:scale-90 " +
            (active === id
              ? "text-[var(--color-accent-fg)]"
              : "text-[var(--color-muted)] hover:bg-[var(--color-surface)] hover:text-[var(--color-fg)]")
          }
        >
          {t(labelKey)}
        </button>
      ))}
    </div>
  );
}

export default App;
