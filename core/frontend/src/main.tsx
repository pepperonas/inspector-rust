import React, { Suspense } from "react";
import ReactDOM from "react-dom/client";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import "./styles.css";
import { initMotion } from "./lib/motion-stage";
import { initI18n } from "./lib/i18n";
import { initOverlayTheme, initWindowChrome } from "./lib/window-chrome";
import { ErrorBoundary } from "./components/ErrorBoundary";
import { DelayedFallback } from "./components/DelayedFallback";

// Animation layer (v0.163.0): synchronous `@starting-style` feature detection
// (`has-enter-anim` on the root — old WKWebView shows elements instantly
// instead of hanging in a half state) + the persisted Full/Reduced/Off stage.
// Runs in EVERY window so the status toast / screenshot preview honour the
// stage too, before the first render paints.
initMotion();

// Inspector Rust runs in many Tauri windows depending on what the user is
// doing. The default `popup` window is the clipboard browser (`<App />`);
// everything else (screenshot preview/editor/pins, status toast, record
// overlay + stop bar, audio-swap, trim, colour loupe, alarm, snap overlay,
// window palette) is an auxiliary window routed by `window.label`.
//
// EVERY window component is `React.lazy` so Vite code-splits each into its
// own chunk (v0.84.228): with static imports every transient window — the
// ~1.6 s status toast, a screenshot pin, the record stop bar — parsed and
// evaluated the ENTIRE popup bundle (games, BPM audio graphs, stats charts,
// timesheet, …) just to render a handful of DOM nodes. App is lazy too:
// leaving it in the eager entry chunk would put the full popup bundle right
// back into every auxiliary window. The popup webview is created once at app
// start and reused, so its chunk loads once at startup — hotkey-to-visible
// latency is unaffected. Chunk loads are local asset fetches (no network).
const App = React.lazy(() => import("./App"));
const ScreenshotPreview = React.lazy(() =>
  import("./components/ScreenshotPreview").then((m) => ({ default: m.ScreenshotPreview })),
);
const ScreenshotEditor = React.lazy(() =>
  import("./components/ScreenshotEditor").then((m) => ({ default: m.ScreenshotEditor })),
);
const ScreenshotPin = React.lazy(() =>
  import("./components/ScreenshotPin").then((m) => ({ default: m.ScreenshotPin })),
);
const StatusToast = React.lazy(() =>
  import("./components/StatusToast").then((m) => ({ default: m.StatusToast })),
);
const SnapOverlay = React.lazy(() =>
  import("./components/SnapOverlay").then((m) => ({ default: m.SnapOverlay })),
);
const WindowPalette = React.lazy(() =>
  import("./components/WindowPalette").then((m) => ({ default: m.WindowPalette })),
);
const BrightnessOverlay = React.lazy(() =>
  import("./components/BrightnessOverlay").then((m) => ({ default: m.BrightnessOverlay })),
);
const RecordHud = React.lazy(() => import("./components/RecordHud").then((m) => ({ default: m.RecordHud })));
const RecordCountdown = React.lazy(() =>
  import("./components/RecordCountdown").then((m) => ({ default: m.RecordCountdown })),
);
const RecordBar = React.lazy(() => import("./components/RecordBar").then((m) => ({ default: m.RecordBar })));
const RecordRegionPicker = React.lazy(() =>
  import("./components/RecordRegionPicker").then((m) => ({ default: m.RecordRegionPicker })),
);
const RecordRegionFrame = React.lazy(() =>
  import("./components/RecordRegionPicker").then((m) => ({ default: m.RecordRegionFrame })),
);
const RecordNotes = React.lazy(() => import("./components/RecordNotes").then((m) => ({ default: m.RecordNotes })));
const RecordEditor = React.lazy(() =>
  import("./components/RecordEditor").then((m) => ({ default: m.RecordEditor })),
);
const AudioSwapOverlay = React.lazy(() =>
  import("./components/AudioSwapOverlay").then((m) => ({ default: m.AudioSwapOverlay })),
);
const TrimOverlay = React.lazy(() =>
  import("./components/TrimOverlay").then((m) => ({ default: m.TrimOverlay })),
);
const ColorLoupe = React.lazy(() =>
  import("./components/ColorLoupe").then((m) => ({ default: m.ColorLoupe })),
);
const TranscribeTicker = React.lazy(() =>
  import("./components/TranscribeTicker").then((m) => ({ default: m.TranscribeTicker })),
);
const DictationOverlay = React.lazy(() =>
  import("./components/DictationOverlay").then((m) => ({ default: m.DictationOverlay })),
);
const IrisOverlay = React.lazy(() =>
  import("./components/IrisOverlay").then((m) => ({ default: m.IrisOverlay })),
);
// XOverlay was the one eager import (v0.133.0): it pulls `commandDocs.ts`
// (~116 KB source) and so put the full command docs into the ENTRY chunk
// every transient window parses.
const XOverlay = React.lazy(() =>
  import("./components/XOverlay").then((m) => ({ default: m.XOverlay })),
);
const AndroidWorkbench = React.lazy(() =>
  import("./components/AndroidWorkbench").then((m) => ({ default: m.AndroidWorkbench })),
);
const AlarmOverlay = React.lazy(() =>
  import("./components/AlarmOverlay").then((m) => ({ default: m.AlarmOverlay })),
);

const label = getCurrentWebviewWindow().label;
initWindowChrome(label);
initOverlayTheme(label);

function Mount() {
  if (label === "screenshot-preview") return <ScreenshotPreview />;
  if (label === "screenshot-editor") return <ScreenshotEditor />;
  if (label === "status-toast") return <StatusToast />;
  if (label === "brightness-overlay") return <BrightnessOverlay />;
  if (label === "record-hud") return <RecordHud />;
  if (label === "record-countdown") return <RecordCountdown />;
  if (label === "record-bar") return <RecordBar />;
  if (label === "record-notes") return <RecordNotes />;
  if (label === "record-region") return <RecordRegionPicker />;
  if (label === "record-region-frame") return <RecordRegionFrame />;
  if (label === "record-editor") return <RecordEditor />;
  if (label === "android-workbench") return <AndroidWorkbench />;
  if (label === "audio-swap") return <AudioSwapOverlay />;
  if (label === "trim-overlay") return <TrimOverlay />;
  if (label === "color-loupe") return <ColorLoupe />;
  if (label === "alarm-overlay") return <AlarmOverlay />;
  if (label === "x-overlay") return <XOverlay />;
  if (label.startsWith("screenshot-pin-")) return <ScreenshotPin />;
  if (label.startsWith("iris-overlay-")) return <IrisOverlay />;
  if (label.startsWith("transcribe-ticker-")) return <TranscribeTicker />;
  if (label.startsWith("dictation-overlay-")) return <DictationOverlay />;
  if (label === "snap-overlay") return <SnapOverlay />;
  if (label === "window-palette") return <WindowPalette />;
  return <App />;
}

const root = ReactDOM.createRoot(document.getElementById("root") as HTMLElement);
// Zero-i18n transient overlays render immediately without blocking first paint
// on `get_language` IPC + parsing a 350 KB locale catalogue.
const ZERO_I18N_WINDOWS =
  label === "snap-overlay" ||
  label === "color-loupe" ||
  label === "record-countdown" ||
  label.startsWith("iris-overlay-");

const renderApp = () => {
  root.render(
    <React.StrictMode>
      <ErrorBoundary>
        <Suspense fallback={<DelayedFallback />}>
          <Mount />
        </Suspense>
      </ErrorBoundary>
    </React.StrictMode>,
  );
};

if (ZERO_I18N_WINDOWS) {
  renderApp();
} else {
  // Language before the first paint: nothing should flash in the wrong one.
  // initI18n never rejects (it falls back to English).
  void initI18n().finally(renderApp);
}
