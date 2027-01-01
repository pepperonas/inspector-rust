import { useCallback, useEffect, useLayoutEffect, useReducer, useRef, useState } from "react";
import type { RefObject } from "react";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import {
  ArrowUpRight,
  Check,
  Circle,
  Copy,
  Crop,
  FlipHorizontal2,
  FlipVertical2,
  RotateCcw,
  RotateCw,
  Droplets,
  Focus,
  Hash,
  Highlighter,
  Image as ImageIcon,
  ImagePlus,
  Minus,
  MousePointer2,
  PenTool,
  Redo2,
  Smile,
  Square,
  ShieldAlert,
  SquareSlash,
  Type,
  Undo2,
  X,
} from "lucide-react";
import {
  editorCancel,
  editorClipboardImage,
  editorCopy,
  editorInsertImageFile,
  editorOcrWords,
  editorSave,
  editorTakeProject,
  getEditorPrefs,
  getPendingScreenshotDataUrl,
  setEditorPrefs,
  setEditorSize,
} from "../lib/ipc";
import {
  DEFAULT_PREFS,
  addFavorite,
  parsePrefs,
  rememberStyle,
  removeFavorite,
  serializePrefs,
  styleFor,
  withLastTool,
  type EditorPrefs,
} from "../lib/editor-prefs";
import {
  COLOR_PRESETS,
  DEFAULT_STYLE,
  EMPTY_DOC,
  boundsOf,
  clampRectToImage,
  dragRect,
  handlesFor,
  makeDragAnnotation,
  moveAnnotation,
  nextStepNumber,
  normalizeAnnotation,
  resizeAnnotation,
  restyleAnnotation,
  canvasFont,
  type Annotation,
  type ArrowAnnotation,
  type ArrowStyle,
  type FillMode,
  type TextAnnotation,
  type TextStyle,
  type BackgroundSpec,
  type BlurAnnotation,
  type EditorDoc,
  type Orient,
  type Handle,
  type PenAnnotation,
  type Point,
  type Rect,
  type Style,
  type Tool,
} from "../lib/editor-geometry";
import { sceneLayout, toImagePoint, type SceneLayout } from "../lib/editor-background";
import { blurNeedsLayer, isSafeImageSrc, placeImage } from "../lib/editor-image";
import { resizeAnchors, snapMove, snapResize, type Guide } from "../lib/editor-guides";
import { parseProject, serializeProject } from "../lib/editor-project";
import { arrowCurve, arrowHead, arrowOutline } from "../lib/editor-arrows";
import { canRedo, canUndo, historyReducer, initHistory } from "../lib/editor-history";
import {
  ASPECTS,
  aspectCrop,
  aspectRatio,
  constrainAspect,
  forwardPoint,
  isIdentity,
  orientLines,
  orientedSize,
  transformDoc,
  type AspectId,
  type OrientOp,
} from "../lib/editor-transform";
import { autoRedact, parseOcrLines, snapDrawn, summarizeFindings, type FindingKind, type OcrLine } from "../lib/editor-ocr";
import {
  axisLock,
  duplicate,
  hitCandidates,
  marqueeIds,
  pasteClip,
  pickAt,
  pressSelection,
  removeIds,
  reorder,
  resizeBy,
  sidebarStyle,
} from "../lib/editor-selection";
import { t, useT, type MessageKey } from "../lib/i18n";
import { confirmDialog } from "../lib/confirm";

const KIND_LABEL: Record<FindingKind, MessageKey> = {
  email: "shot.kind_email",
  phone: "shot.kind_phone",
  iban: "shot.kind_iban",
  card: "shot.kind_card",
  secret: "shot.kind_secret",
  ip: "shot.kind_ip",
  "url-token": "shot.kind_url",
};

/**
 * Screenshot annotation editor (mounted in the `screenshot-editor`
 * Tauri window). Loads the currently-pending screenshot, renders it
 * onto a canvas, and lets the user layer annotation types on top.
 *
 * Since the CleanShot-X-parity rework the editor is **object-based**: the
 * `select` tool selects an existing annotation (click its body, or grab a
 * resize handle), moves it, resizes it, restyles it (the toolbar controls act
 * on the selection), or deletes it (Delete/Backspace). Undo/redo is a snapshot
 * history of the whole document (`lib/editor-history.ts`), so a move/resize/
 * restyle/delete is each an undoable step — not just "added the last shape".
 *
 * Geometry + the annotation data model live in `lib/editor-geometry.ts`
 * (pure, unit-tested); this component owns the canvas drawing + interaction.
 *
 * Save bakes the canvas to PNG and ships it to the backend, which writes it to
 * ~/Downloads, pushes to clipboard + history, and re-shows the preview.
 *
 * Hotkeys: V select · A/L/T/R/E/H/B/X/N/P/C/S/M tools · ⌘Z / ⌘⇧Z undo/redo ·
 * ⌘S save · ⌘C copy the IMAGE · ⌘D duplicate · ⌥⌘C / ⌥⌘V copy/paste the
 * selected elements · ⌘] ⌘[ forward/backward, ⌘⇧] ⌘⇧[ to front/back ·
 * + / − size · arrows nudge (⇧ = 10 px) · Delete/Backspace remove selection ·
 * Esc deselect/cancel. Mouse: click selects (outlined shapes by their edge),
 * clicking the selected spot again picks the next element underneath,
 * ⇧-click toggles, dragging on empty canvas with V draws a marquee, ⇧ while
 * moving locks the axis.
 */

type Interaction =
  | { kind: "draw"; start: Point; current: Point }
  /** Moves the whole selection. `cycle`: the press landed on an element that
   *  was already selected — if it ends without moving, the click moves on to
   *  the next element underneath instead. */
  | { kind: "move"; ids: string[]; startPt: Point; orig: Annotation[]; live: Annotation[]; cycle: boolean; guides?: Guide[] }
  /** Select-tool drag on empty canvas; `base` = selection kept with Shift. */
  | { kind: "marquee"; start: Point; current: Point; base: string[] }
  | { kind: "resize"; id: string; handle: Handle; startPt: Point; orig: Annotation; live: Annotation; guides?: Guide[] }
  | { kind: "pen"; points: Point[] }
  | { kind: "crop"; start: Point; current: Point }
  | null;

/** A curated sticker set (no dependency — just characters). */
const EMOJIS = [
  "😀", "😂", "😍", "🤔", "😎", "🤯", "👍", "👎", "🙏", "👀", "🙌", "👋",
  "🔥", "✅", "❌", "⭐", "❤️", "🎉", "💡", "⚠️", "🚀", "💯", "📌", "➡️",
] as const;

/** Backdrop presets (padding/radius in IMAGE px). Dependency-free solids +
 *  gradients — no bundled wallpaper images. */
const BACKGROUND_PRESETS: BackgroundSpec[] = [
  { kind: "solid", color: "#0f172a", padding: 48, radius: 16, shadow: true },
  { kind: "solid", color: "#ffffff", padding: 48, radius: 16, shadow: true },
  { kind: "gradient", color: "#6366f1", color2: "#ec4899", padding: 48, radius: 16, shadow: true },
  { kind: "gradient", color: "#0ea5e9", color2: "#22d3ee", padding: 48, radius: 16, shadow: true },
  { kind: "gradient", color: "#f59e0b", color2: "#ef4444", padding: 48, radius: 16, shadow: true },
  { kind: "gradient", color: "#10b981", color2: "#84cc16", padding: 48, radius: 16, shadow: true },
];

/** CSS background value for a preset swatch / the live editor frame. */
function backdropCss(bg: BackgroundSpec): string {
  return bg.kind === "gradient" && bg.color2 ? `linear-gradient(135deg, ${bg.color}, ${bg.color2})` : bg.color;
}

export function ScreenshotEditor() {
  useT();
  const canvasRef = useRef<HTMLCanvasElement>(null);
  /** The decoded screenshot image. Kept in a ref because we need it
   *  for every redraw (background) and for blur (sampling source pixels). */
  const imgRef = useRef<HTMLImageElement | null>(null);

  const [imgReady, setImgReady] = useState(false);
  const [tool, setTool] = useState<Tool>("arrow");

  // Live drawing style. Changing a control also restyles the current
  // selection (see applyStyle). opacity/shadow/fontSize controls arrive in
  // later phases; the state exists now because new annotations carry them.
  const [color, setColor] = useState<string>(COLOR_PRESETS[0]);
  const [strokeWidth, setStrokeWidth] = useState<number>(DEFAULT_STYLE.width);
  const [opacity, setOpacity] = useState<number>(1);
  const [shadow, setShadow] = useState<boolean>(false);
  const [arrowStyle, setArrowStyle] = useState<ArrowStyle>(DEFAULT_STYLE.arrowStyle);
  const [fill, setFill] = useState<FillMode>(DEFAULT_STYLE.fill);
  const [textStyle, setTextStyle] = useState<TextStyle>(DEFAULT_STYLE.textStyle);
  const [fontSize, setFontSize] = useState<number>(DEFAULT_STYLE.fontSize);

  // ── Remembered settings (per tool, last tool, favourite colours) ──
  const prefsRef = useRef<EditorPrefs>(DEFAULT_PREFS);
  const [prefsReady, setPrefsReady] = useState(false);
  const [favorites, setFavorites] = useState<string[]>([]);
  const saveTimerRef = useRef<number | undefined>(undefined);
  const savePrefs = useCallback((p: EditorPrefs) => {
    prefsRef.current = p;
    window.clearTimeout(saveTimerRef.current);
    saveTimerRef.current = window.setTimeout(() => {
      saveTimerRef.current = undefined;
      void setEditorPrefs(serializePrefs(prefsRef.current)).catch((e) => console.error("editor: saving settings failed", e));
    }, 400);
  }, []);
  const loadStyle = useCallback((st: Style) => {
    setColor(st.color);
    setStrokeWidth(st.width);
    setOpacity(st.opacity);
    setShadow(st.shadow);
    setFontSize(st.fontSize);
    setArrowStyle(st.arrowStyle);
    setFill(st.fill);
    setTextStyle(st.textStyle);
  }, []);
  useEffect(() => {
    let alive = true;
    getEditorPrefs()
      .then((json) => {
        if (!alive) return;
        const p = parsePrefs(json);
        prefsRef.current = p;
        setFavorites(p.favorites);
        setTool(p.lastTool);
        loadStyle(styleFor(p, p.lastTool));
      })
      .catch((e) => console.error("editor: reading settings failed", e))
      .finally(() => alive && setPrefsReady(true));
    return () => {
      alive = false;
    };
  }, [loadStyle]);
  // Write a pending save right away when the editor closes.
  useEffect(
    () => () => {
      if (saveTimerRef.current !== undefined) {
        window.clearTimeout(saveTimerRef.current);
        void setEditorPrefs(serializePrefs(prefsRef.current)).catch(() => undefined);
      }
    },
    [],
  );
  // Switching tools brings back that tool's remembered style.
  useEffect(() => {
    if (!prefsReady) return;
    const p = withLastTool(prefsRef.current, tool);
    if (p !== prefsRef.current) savePrefs(p);
  }, [tool, prefsReady, savePrefs]);
  const [emoji, setEmoji] = useState<string>(EMOJIS[0]);
  // Background/padding wrapper. Component state (a presentation setting, not an
  // undoable drawing action); reset when the screenshot changes.
  const [background, setBackground] = useState<BackgroundSpec | null>(null);
  // Bumped when a placed picture finishes decoding, so the canvas redraws.
  const [pictureTick, setPictureTick] = useState(0);
  useEffect(() => {
    const f = () => setPictureTick((n) => n + 1);
    pictureListeners.add(f);
    return () => {
      pictureListeners.delete(f);
    };
  }, []);
  const styleObj: Style = { color, width: strokeWidth, opacity, shadow, fontSize, arrowStyle, fill, textStyle };

  // Undo/redo history over the whole document.
  const [hist, dispatch] = useReducer(
    (s: Parameters<typeof historyReducer<EditorDoc>>[0], a: Parameters<typeof historyReducer<EditorDoc>>[1]) =>
      historyReducer(s, a),
    undefined,
    () => initHistory(EMPTY_DOC),
  );
  const annotations = hist.present.annotations;
  const orient = hist.present.orient;
  /** Crop shape: `free`, or a fixed ratio the crop drag and the chips keep. */
  const [aspect, setAspect] = useState<AspectId>("free");

  const [selectedIds, setSelectedIds] = useState<string[]>([]);
  const setSelectedId = (id: string | null) => setSelectedIds(id ? [id] : []);
  /** The one selected element, when exactly one is selected (resize handles,
   *  style read-back). */
  const selectedId = selectedIds.length === 1 ? selectedIds[0] : null;
  /** Annotations copied with ⌥⌘C, pasted with ⌥⌘V; `pastes` offsets repeats. */
  const clipRef = useRef<{ items: Annotation[]; pastes: number }>({ items: [], pastes: 0 });
  const [interaction, setInteraction] = useState<Interaction>(null);

  /** Inline text-input state. Only non-null while the user is typing. */
  const [textInput, setTextInput] = useState<{ x: number; y: number; value: string } | null>(null);

  const [saving, setSaving] = useState(false);
  const [copied, setCopied] = useState(false);
  // Text recognition of the source image (word boxes) for snapping and
  // auto-redaction; started when an image loads. `gen` drops the answer for a
  // screenshot that has been replaced meanwhile.
  const [ocr, setOcr] = useState<
    { s: "idle" } | { s: "loading" } | { s: "ready"; lines: OcrLine[] } | { s: "error"; msg: string } | { s: "unsupported" }
  >({ s: "idle" });
  const ocrGen = useRef(0);
  const [notice, setNotice] = useState<string | null>(null);
  const noticeTimer = useRef<number | undefined>(undefined);
  const runOcr = useCallback(() => {
    const gen = ++ocrGen.current;
    setOcr({ s: "loading" });
    editorOcrWords()
      .then((json) => {
        if (gen === ocrGen.current) setOcr({ s: "ready", lines: parseOcrLines(json) });
      })
      .catch((e: unknown) => {
        if (gen !== ocrGen.current) return;
        const msg = String(e);
        setOcr(msg.includes("ocr.words_unsupported") ? { s: "unsupported" } : { s: "error", msg });
      });
  }, []);
  const showNotice = useCallback((text: string) => {
    setNotice(text);
    window.clearTimeout(noticeTimer.current);
    noticeTimer.current = window.setTimeout(() => setNotice(null), 4500);
  }, []);
  useEffect(() => () => window.clearTimeout(noticeTimer.current), []);
  const fitBoxRef = useRef<HTMLDivElement>(null);
  const idRef = useRef(0);
  const nextId = () => `a${++idRef.current}`;

  const annById = (id: string | null): Annotation | undefined =>
    id ? annotations.find((a) => a.id === id) : undefined;

  // On-screen scene layout: with a background the crop is baked into the padded
  // view; without one the canvas is the full image (crop shown as a dim
  // overlay instead). `null` until the image is loaded.
  const viewLayoutNow = (): SceneLayout | null => {
    const img = orientedSource(imgRef.current, orient);
    if (!img) return null;
    return sceneLayout(srcW(img), srcH(img), background ? hist.present.crop : null, background);
  };

  // Canvas→CSS pixel ratio: a Retina shot's backing store is 2× its display
  // size, so handle hit-radii and selection chrome must scale by this to stay
  // a consistent visual size.
  const pxRatio = useCallback(() => {
    const c = canvasRef.current;
    if (!c) return 1;
    const w = c.getBoundingClientRect().width;
    return w > 0 ? c.width / w : 1;
  }, []);

  // ── Commit helpers (each is one undoable history step) ───────────
  const commitAnns = useCallback(
    (anns: Annotation[]) => dispatch({ type: "commit", next: { ...hist.present, annotations: anns } }),
    [hist.present],
  );
  const commitAppend = useCallback((a: Annotation) => commitAnns([...annotations, a]), [commitAnns, annotations]);
  const commitReplace = useCallback(
    (id: string, a: Annotation) => commitAnns(annotations.map((x) => (x.id === id ? a : x))),
    [commitAnns, annotations],
  );
  const commitRemove = useCallback(
    (ids: string[]) => commitAnns(removeIds(annotations, ids)),
    [commitAnns, annotations],
  );
  /** Apply `f` to every selected element as ONE undo step. */
  const commitMapSelected = useCallback(
    (f: (a: Annotation) => Annotation) => {
      if (selectedIds.length === 0) return;
      const set = new Set(selectedIds);
      commitAnns(annotations.map((a) => (set.has(a.id) ? f(a) : a)));
    },
    [commitAnns, annotations, selectedIds],
  );
  /** Cover every sensitive finding (e-mail, phone, IBAN, keys …) with a
   *  redaction block — one undo step; the new blocks end up selected. */
  const redactSensitive = useCallback(() => {
    const img = orientedSource(imgRef.current, orient);
    if (ocr.s === "error" || ocr.s === "idle") {
      runOcr();
      return;
    }
    if (ocr.s !== "ready" || !img) return;
    const r = autoRedact(annotations, orientLines(ocr.lines, orient), srcW(img), srcH(img), () => `a${++idRef.current}`);
    if (r.added.length > 0) {
      commitAnns([...annotations, ...r.added]);
      setSelectedIds(r.added.map((a) => a.id));
    }
    if (r.findings.length === 0) showNotice(t("shot.redact_none"));
    else if (r.added.length === 0) showNotice(t("shot.redact_all_covered"));
    else
      showNotice(
        t("shot.redact_done", {
          n: r.added.length,
          list: summarizeFindings(r.fresh)
            .map(([k, n]) => `${n} ${t(KIND_LABEL[k])}`)
            .join(", "),
        }),
      );
  }, [ocr, annotations, orient, runOcr, commitAnns, showNotice]);
  const commitCrop = useCallback(
    (crop: Rect | null) => dispatch({ type: "commit", next: { ...hist.present, crop } }),
    [hist.present],
  );
  /** Turn or flip the whole screenshot — image, annotations and crop — as one
   *  undo step. */
  const reorient = useCallback(
    (op: OrientOp) => {
      const img = orientedSource(imgRef.current, orient);
      if (!img) return;
      dispatch({ type: "commit", next: transformDoc(hist.present, srcW(img), srcH(img), op) });
      setInteraction(null);
    },
    [hist.present, orient],
  );
  /** Pick a crop shape; a fixed ratio reshapes the crop right away (or makes
   *  the largest centred one) and switches to the crop tool. */
  const chooseAspect = useCallback(
    (id: AspectId) => {
      setAspect(id);
      const ratio = aspectRatio(id);
      const img = orientedSource(imgRef.current, orient);
      if (ratio === null || !img) return;
      commitCrop(aspectCrop(hist.present.crop, ratio, srcW(img), srcH(img)));
      setTool("crop");
    },
    [hist.present.crop, orient, commitCrop],
  );
  /** The crop rect a drag from `a` to `b` means under the chosen shape. */
  const cropRectOf = (a: Point, b: Point): Rect => {
    const ratio = aspectRatio(aspect);
    const img = orientedSource(imgRef.current, orient);
    if (ratio !== null && img) return constrainAspect(a, b, ratio, srcW(img), srcH(img));
    return dragRect(a, b);
  };

  // ── Fit the canvas into the viewport, deterministically ─────────
  const fitCanvas = useCallback(() => {
    const canvas = canvasRef.current;
    const box = fitBoxRef.current;
    if (!canvas || !box || !canvas.width || !canvas.height) return;
    const cs = getComputedStyle(box);
    const availW = box.clientWidth - parseFloat(cs.paddingLeft) - parseFloat(cs.paddingRight);
    const availH = box.clientHeight - parseFloat(cs.paddingTop) - parseFloat(cs.paddingBottom);
    if (availW <= 0 || availH <= 0) return;
    // The backing store is the SCENE size (image + any padding); scale that.
    const scale = Math.min(availW / canvas.width, availH / canvas.height, 1 / (window.devicePixelRatio || 1));
    canvas.style.width = `${Math.max(1, Math.round(canvas.width * scale))}px`;
    canvas.style.height = `${Math.max(1, Math.round(canvas.height * scale))}px`;
  }, []);

  useEffect(() => {
    if (!imgReady) return;
    fitCanvas();
    const box = fitBoxRef.current;
    if (!box) return;
    const ro = new ResizeObserver(() => fitCanvas());
    ro.observe(box);
    return () => ro.disconnect();
  }, [imgReady, fitCanvas]);

  // ── Load the pending screenshot on mount ─────────────────────────
  const loadImage = useCallback(async () => {
    const dataUrl = await getPendingScreenshotDataUrl().catch(() => null);
    if (!dataUrl) {
      console.error("editor: no pending screenshot data URL");
      return;
    }
    const img = new Image();
    img.onload = () => {
      imgRef.current = img;
      setImgReady(true);
      runOcr();
      // A result the editor saved earlier comes back with its elements.
      void editorTakeProject()
        .then((json) => {
          const project = json ? parseProject(json) : null;
          if (!project) return;
          for (const a of project.doc.annotations) {
            const n = /^a(\d+)$/.exec(a.id);
            if (n) idRef.current = Math.max(idRef.current, Number(n[1]));
          }
          dispatch({ type: "reset", present: project.doc });
          setBackground(project.background);
          setSelectedIds([]);
        })
        .catch(() => undefined);
    };
    img.onerror = (e) => console.error("editor: screenshot image failed to load", e);
    img.src = dataUrl;
  }, [runOcr]);

  useEffect(() => {
    void loadImage();
    let unlisten: UnlistenFn | undefined;
    void listen("editor-screenshot-changed", () => {
      dispatch({ type: "reset", present: EMPTY_DOC });
      setSelectedIds([]);
      setBackground(null);
      void loadImage();
    }).then((u) => {
      unlisten = u;
    });
    return () => unlisten?.();
  }, [loadImage]);

  // Drop a selection whose annotation vanished (undo past its creation, delete).
  useEffect(() => {
    const alive = selectedIds.filter((id) => annotations.some((a) => a.id === id));
    if (alive.length !== selectedIds.length) setSelectedIds(alive);
  }, [annotations, selectedIds]);

  // The sidebar shows the one selected element's style, else the active
  // tool's remembered style — so a selected element's colour never leaks
  // into the next drawing.
  useEffect(() => {
    if (!prefsReady) return;
    const one = selectedId ? hist.present.annotations.find((a) => a.id === selectedId) : undefined;
    loadStyle(sidebarStyle(prefsRef.current, tool, one));
    // Only when WHICH element is selected or the tool changes — not on edits.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [selectedId, tool, prefsReady]);
  // ── Redraw on every state change ─────────────────────────────────
  useEffect(() => {
    if (!imgReady) return;
    const canvas = canvasRef.current;
    const img = orientedSource(imgRef.current, orient);
    if (!canvas || !img) return;
    const layout = sceneLayout(srcW(img), srcH(img), background ? hist.present.crop : null, background);
    const W = Math.round(layout.width);
    const H = Math.round(layout.height);
    if (canvas.width !== W || canvas.height !== H) {
      canvas.width = W;
      canvas.height = H;
      fitCanvas();
    }
    const ctx = canvas.getContext("2d");
    if (!ctx) return;
    ctx.save();
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    ctx.clearRect(0, 0, W, H);
    ctx.restore();

    // Substitute the live-dragged annotation during a move/resize.
    let list = annotations;
    if (interaction && interaction.kind === "resize") {
      list = annotations.map((a) => (a.id === interaction.id ? interaction.live : a));
    } else if (interaction && interaction.kind === "move") {
      const live = new Map(interaction.live.map((a) => [a.id, a]));
      list = annotations.map((a) => live.get(a.id) ?? a);
    }
    const px = pxRatio();

    paintScene(ctx, img, list, layout, background, (c) => {
      // In-progress previews + selection chrome, in image space.
      if (interaction && interaction.kind === "draw" && tool !== "text" && tool !== "step") {
        const preview = makeDragAnnotation(tool, interaction.start, interaction.current, styleObj, "preview");
        if (preview) drawAnnotation(c, preview, img);
      }
      if (interaction && interaction.kind === "pen") {
        drawAnnotation(c, { id: "preview", type: "pen", points: interaction.points, color, width: strokeWidth, opacity, shadow }, img);
      }
      if (tool !== "crop") {
        const sel = list.filter((a) => selectedIds.includes(a.id));
        for (const a of sel) drawSelection(c, a, px, sel.length === 1);
      }
      if (interaction && interaction.kind === "marquee") drawMarquee(c, dragRect(interaction.start, interaction.current), px);
      if (interaction && (interaction.kind === "move" || interaction.kind === "resize") && interaction.guides?.length) drawGuides(c, interaction.guides, srcW(img), srcH(img), px);
    });

    // Crop chrome (dim outside + border) — only in the bg-off view (full image,
    // offset 0). With a background the crop is baked into the padded scene.
    if (!background) {
      const crop = interaction && interaction.kind === "crop" ? cropRectOf(interaction.start, interaction.current) : hist.present.crop;
      if (crop && (crop.w > 0 || crop.h > 0)) drawCropChrome(ctx, crop, W, H, px);
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [hist, interaction, selectedIds, tool, color, strokeWidth, opacity, shadow, fontSize, background, imgReady, fitCanvas, pxRatio, pictureTick]);

  // ── A second picture on the canvas ─────────────────────────────────
  const insertPicture = useCallback(
    (src: string) => {
      const img = orientedSource(imgRef.current, orient);
      if (!img || !isSafeImageSrc(src)) return;
      const probe = new Image();
      probe.onload = () => {
        const crop = hist.present.crop && hist.present.crop.w >= 1 && hist.present.crop.h >= 1 ? hist.present.crop : null;
        const area = crop ?? { x: 0, y: 0, w: srcW(img), h: srcH(img) };
        const r = placeImage(area.w, area.h, probe.naturalWidth, probe.naturalHeight);
        const id = nextId();
        pictureCache.set(src, probe);
        commitAnns([...hist.present.annotations, { id, type: "image", x: area.x + r.x, y: area.y + r.y, w: r.w, h: r.h, src }]);
        setSelectedIds([id]);
        setTool("select");
      };
      probe.onerror = () => console.error("editor: picture failed to decode");
      probe.src = src;
    },
    [orient, hist.present, commitAnns],
  );
  const insertRef = useRef(insertPicture);
  useEffect(() => {
    insertRef.current = insertPicture;
  }, [insertPicture]);
  const insertFile = useCallback((path: string) => {
    void editorInsertImageFile(path)
      .then((url) => insertRef.current(url))
      .catch((err) => console.error("editor: insert picture", err));
  }, []);
  const pickPicture = useCallback(async () => {
    const { open } = await import("@tauri-apps/plugin-dialog");
    const picked = await open({
      multiple: false,
      filters: [{ name: "Image", extensions: ["png", "jpg", "jpeg", "gif", "webp", "bmp", "tiff", "heic"] }],
    }).catch(() => null);
    if (typeof picked === "string") insertFile(picked);
  }, [insertFile]);
  // Pictures dropped onto the editor land on the canvas.
  useEffect(() => {
    let unlisten: UnlistenFn | undefined;
    void getCurrentWebviewWindow()
      .onDragDropEvent((ev) => {
        if (ev.payload.type !== "drop") return;
        for (const p of ev.payload.paths) if (/\.(png|jpe?g|gif|webp|bmp|tiff?|heic)$/i.test(p)) insertFile(p);
      })
      .then((u) => {
        unlisten = u;
      })
      .catch(() => undefined);
    return () => unlisten?.();
  }, [insertFile]);

  // ── Undo / Redo / Save / Cancel ──────────────────────────────────
  const undo = useCallback(() => dispatch({ type: "undo" }), []);
  const redo = useCallback(() => dispatch({ type: "redo" }), []);
  // Bake the final PNG on a FRESH offscreen canvas (content only — no
  // selection handles / crop chrome / in-progress preview, which live on the
  // on-screen canvas) and honour the crop viewport.
  const exportDataUrl = useCallback((): string | null => {
    const img = orientedSource(imgRef.current, orient);
    if (!img) return null;
    const crop = hist.present.crop && hist.present.crop.w >= 1 && hist.present.crop.h >= 1 ? hist.present.crop : null;
    const layout = sceneLayout(srcW(img), srcH(img), crop, background);
    const off = document.createElement("canvas");
    off.width = Math.max(1, Math.round(layout.width));
    off.height = Math.max(1, Math.round(layout.height));
    const ctx = off.getContext("2d");
    if (!ctx) return null;
    paintScene(ctx, img, hist.present.annotations, layout, background);
    return off.toDataURL("image/png");
  }, [hist.present, orient, background]);
  const save = useCallback(async () => {
    if (saving) return;
    const dataUrl = exportDataUrl();
    if (!dataUrl) return;
    setSaving(true);
    try {
      await editorSave(dataUrl, serializeProject(hist.present, background));
    } catch (e) {
      console.error("editor save failed", e);
    } finally {
      setSaving(false);
    }
  }, [saving, exportDataUrl, hist.present, background]);
  const cancel = useCallback(() => {
    void editorCancel().catch(() => undefined);
  }, []);
  const copy = useCallback(async () => {
    const dataUrl = exportDataUrl();
    if (!dataUrl) return;
    try {
      await editorCopy(dataUrl);
      setCopied(true);
      window.setTimeout(() => setCopied(false), 1200);
    } catch (e) {
      console.error("editor copy failed", e);
    }
  }, [exportDataUrl]);

  // Changing a style control also restyles the current selection.
  const applyColor = (c: string) => {
    setColor(c);
    remember({ color: c });
    commitMapSelected((a) => restyleAnnotation(a, { color: c }));
  };
  const applyWidth = (w: number) => {
    setStrokeWidth(w);
    remember({ width: w });
    commitMapSelected((a) => restyleAnnotation(a, { width: w }));
  };
  const applyOpacity = (o: number) => {
    setOpacity(o);
    remember({ opacity: o });
    commitMapSelected((a) => restyleAnnotation(a, { opacity: o }));
  };
  const applyFontSize = (n: number) => {
    setFontSize(n);
    remember({ fontSize: n });
    commitMapSelected((a) => restyleAnnotation(a, { fontSize: n }));
  };
  const applyShadow = (on: boolean) => {
    setShadow(on);
    remember({ shadow: on });
    commitMapSelected((a) => restyleAnnotation(a, { shadow: on }));
  };
  const applyArrowStyle = (v: ArrowStyle) => {
    setArrowStyle(v);
    remember({ arrowStyle: v });
    commitMapSelected((a) => restyleAnnotation(a, { arrowStyle: v }));
  };
  const applyFill = (v: FillMode) => {
    setFill(v);
    remember({ fill: v });
    commitMapSelected((a) => restyleAnnotation(a, { fill: v }));
  };
  const applyTextStyle = (v: TextStyle) => {
    setTextStyle(v);
    remember({ textStyle: v });
    commitMapSelected((a) => restyleAnnotation(a, { textStyle: v }));
  };
  /** Store a style change for the tool it belongs to: the one selected
   *  element's kind, else the active tool. Called by user actions only. */
  const remember = (patch: Partial<Style>) => {
    // Before the stored settings are loaded a write would replace them.
    if (!prefsReady) return;
    const one = selectedId ? annById(selectedId) : undefined;
    const target = (one ? one.type : tool) as Tool;
    const p = rememberStyle(prefsRef.current, target, patch);
    if (p !== prefsRef.current) savePrefs(p);
  };
  const pinColor = (c: string) => {
    if (!prefsReady) return;
    const p = addFavorite(prefsRef.current, c);
    setFavorites(p.favorites);
    savePrefs(p);
  };
  const unpinColor = (c: string) => {
    if (!prefsReady) return;
    const p = removeFavorite(prefsRef.current, c);
    setFavorites(p.favorites);
    savePrefs(p);
  };
  /** Which style variants the sidebar offers: those of the one selected
   *  element, else those of the active tool. */
  const variantKind = (() => {
    const one = selectedId ? annById(selectedId) : undefined;
    const kind = one ? one.type : tool;
    if (kind === "arrow") return "arrow" as const;
    if (kind === "rect" || kind === "ellipse") return "fill" as const;
    if (kind === "text") return "text" as const;
    return null;
  })();

  // ── Hotkeys ──────────────────────────────────────────────────────
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (textInput) return; // typing into the text overlay
      const mod = e.metaKey || e.ctrlKey;
      if (mod && e.key.toLowerCase() === "z" && !e.shiftKey) {
        e.preventDefault();
        undo();
      } else if (mod && e.key.toLowerCase() === "z" && e.shiftKey) {
        e.preventDefault();
        redo();
      } else if (mod && e.key.toLowerCase() === "s") {
        e.preventDefault();
        void save();
      } else if (mod && e.altKey && e.code === "KeyC") {
        // ⌥⌘C: copy the selected elements (⌘C stays "copy the image").
        e.preventDefault();
        if (selectedIds.length > 0) {
          clipRef.current = { items: annotations.filter((a) => selectedIds.includes(a.id)), pastes: 0 };
        }
      } else if (mod && e.altKey && e.code === "KeyV") {
        e.preventDefault();
        const clip = clipRef.current;
        if (clip.items.length > 0) {
          clip.pastes += 1;
          const r = pasteClip(annotations, clip.items, 16 * clip.pastes, nextId);
          commitAnns(r.annotations);
          setSelectedIds(r.ids);
        }
      } else if (mod && !e.altKey && e.code === "KeyV") {
        // ⌘V: place the picture on the clipboard (⌥⌘V pastes elements).
        e.preventDefault();
        void editorClipboardImage()
          .then((url) => url && insertPicture(url))
          .catch((err) => console.error("editor: clipboard picture", err));
      } else if (mod && e.key.toLowerCase() === "c") {
        e.preventDefault();
        void copy();
      } else if (mod && e.key.toLowerCase() === "d") {
        e.preventDefault();
        if (selectedIds.length > 0) {
          const r = duplicate(annotations, selectedIds, 16, nextId);
          commitAnns(r.annotations);
          setSelectedIds(r.ids);
        }
      } else if (mod && (e.code === "BracketRight" || e.code === "BracketLeft")) {
        e.preventDefault();
        if (selectedIds.length > 0) {
          const up = e.code === "BracketRight";
          commitAnns(reorder(annotations, selectedIds, e.shiftKey ? (up ? "front" : "back") : up ? "forward" : "backward"));
        }
      } else if (!mod && (e.key === "+" || e.key === "=" || e.key === "-")) {
        e.preventDefault();
        const dir = e.key === "-" ? -1 : 1;
        if (selectedIds.length > 0) commitMapSelected((a) => resizeBy(a, dir));
        else {
          const w = Math.min(24, Math.max(2, strokeWidth + dir));
          setStrokeWidth(w);
          remember({ width: w });
        }
      } else if ((e.key === "Delete" || e.key === "Backspace") && selectedIds.length > 0) {
        e.preventDefault();
        commitRemove(selectedIds);
        setSelectedIds([]);
      } else if ((e.key === "ArrowUp" || e.key === "ArrowDown" || e.key === "ArrowLeft" || e.key === "ArrowRight") && selectedIds.length > 0) {
        e.preventDefault();
        const step = e.shiftKey ? 10 : 1;
        const dx = e.key === "ArrowLeft" ? -step : e.key === "ArrowRight" ? step : 0;
        const dy = e.key === "ArrowUp" ? -step : e.key === "ArrowDown" ? step : 0;
        commitMapSelected((a) => moveAnnotation(a, dx, dy));
      } else if (e.key === "Escape") {
        e.preventDefault();
        if (selectedIds.length > 0) setSelectedIds([]);
        else if (annotations.length > 0) {
          void confirmDialog(t("shot.discard_confirm"), t("shot.discard_title")).then((ok) => {
            if (ok) cancel();
          });
        } else cancel();
      } else if (!mod && e.key.length === 1) {
        const key = e.key.toLowerCase();
        if (key === "v") setTool("select");
        else if (key === "a") setTool("arrow");
        else if (key === "l") setTool("line");
        else if (key === "t") setTool("text");
        else if (key === "r") setTool("rect");
        else if (key === "e") setTool("ellipse");
        else if (key === "h") setTool("highlight");
        else if (key === "b") setTool("blur");
        else if (key === "x") setTool("redact");
        else if (key === "n") setTool("step");
        else if (key === "p") setTool("pen");
        else if (key === "c") setTool("crop");
        else if (key === "s") setTool("spotlight");
        else if (key === "m") setTool("emoji");
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  });

  // Persist the editor window size (debounced).
  useEffect(() => {
    const win = getCurrentWebviewWindow();
    let timer: number | undefined;
    let unlisten: UnlistenFn | undefined;
    void win
      .onResized(({ payload }) => {
        if (timer) window.clearTimeout(timer);
        timer = window.setTimeout(() => {
          void (async () => {
            const sf = await win.scaleFactor().catch(() => 1);
            void setEditorSize(payload.width / sf, payload.height / sf).catch(() => undefined);
          })();
        }, 400);
      })
      .then((u) => {
        unlisten = u;
      });
    return () => {
      if (timer) window.clearTimeout(timer);
      unlisten?.();
    };
  }, []);

  // ── Mouse helpers ────────────────────────────────────────────────
  // Screen → IMAGE coordinates: scale into scene (canvas) space, then subtract
  // the layout offset so every handler keeps working in image space.
  const toCanvasCoords = (e: React.MouseEvent<HTMLCanvasElement>): Point => {
    const canvas = canvasRef.current;
    if (!canvas) return { x: 0, y: 0 };
    const rect = canvas.getBoundingClientRect();
    const sx = canvas.width / rect.width;
    const sy = canvas.height / rect.height;
    const scene = { x: (e.clientX - rect.left) * sx, y: (e.clientY - rect.top) * sy };
    const l = viewLayoutNow();
    return l ? toImagePoint(l, scene) : scene;
  };

  const grabHandle = (p: Point): Handle | null => {
    const a = annById(selectedId);
    if (!a) return null;
    const r = 9 * pxRatio();
    for (const h of handlesFor(a)) {
      if (Math.abs(p.x - h.x) <= r && Math.abs(p.y - h.y) <= r) return h.pos;
    }
    return null;
  };

  const placeStep = (p: Point) => {
    const a: Annotation = { id: nextId(), type: "step", x: p.x, y: p.y, number: nextStepNumber(annotations), color, size: fontSize, opacity, shadow };
    commitAppend(a);
    setSelectedId(a.id);
  };

  const onCanvasMouseDown = (e: React.MouseEvent<HTMLCanvasElement>) => {
    const p = toCanvasCoords(e);
    // Commit an open text input first (single-click semantics).
    if (textInput) {
      e.preventDefault();
      const v = textInput.value.trim();
      if (v.length > 0) {
        commitAppend({ id: nextId(), type: "text", x: textInput.x, y: textInput.y, text: v, color, size: fontSize, opacity, shadow, textStyle });
      }
      setTextInput(null);
      if (tool === "text") {
        setTextInput({ x: p.x, y: p.y, value: "" });
        return;
      }
      // else fall through into the tool branch
    }

    // Crop has its own gesture (independent of annotations).
    if (tool === "crop") {
      setInteraction({ kind: "crop", start: p, current: p });
      return;
    }

    // In EVERY tool (not just Select), grabbing a handle of the current
    // selection resizes it, and clicking an existing object selects + moves it
    // — so you can tweak a shape without first switching to the Select tool.
    const handle = grabHandle(p);
    if (handle && selectedId) {
      const orig = annById(selectedId);
      if (orig) {
        setInteraction({ kind: "resize", id: selectedId, handle, startPt: p, orig, live: orig });
        return;
      }
    }
    const tol = 6 * pxRatio();
    const under = hitCandidates(annotations, p, tol).map((h) => h.id);
    if (under.length > 0) {
      const press = pressSelection(selectedIds, under, pickAt(annotations, p, null, tol)!, e.shiftKey);
      setSelectedIds(press.next);
      const orig = annotations.filter((a) => press.next.includes(a.id));
      if (press.move && orig.length > 0) {
        setInteraction({ kind: "move", ids: press.next, startPt: p, orig, live: orig, cycle: press.cycle });
      }
      return;
    }

    // Empty space: the Select tool starts a marquee (Shift adds to the
    // selection); the other tools create a new object.
    if (tool === "select") {
      setInteraction({ kind: "marquee", start: p, current: p, base: e.shiftKey ? selectedIds : [] });
      if (!e.shiftKey) setSelectedIds([]);
      return;
    }
    setSelectedIds([]);
    if (tool === "text") {
      // Keep the browser from moving focus to the page after this press —
      // that would blur (and close) the text field we are about to focus.
      e.preventDefault();
      setTextInput({ x: p.x, y: p.y, value: "" });
      return;
    }
    if (tool === "step") {
      placeStep(p);
      return;
    }
    if (tool === "emoji") {
      const a: Annotation = { id: nextId(), type: "emoji", x: p.x, y: p.y, char: emoji, size: Math.max(48, fontSize), opacity, shadow };
      commitAppend(a);
      setSelectedId(a.id);
      return;
    }
    if (tool === "pen") {
      setInteraction({ kind: "pen", points: [p] });
      return;
    }
    setInteraction({ kind: "draw", start: p, current: p });
  };

  const onCanvasMouseMove = (e: React.MouseEvent<HTMLCanvasElement>) => {
    if (!interaction) return;
    const p = toCanvasCoords(e);
    if (interaction.kind === "draw") {
      setInteraction({ ...interaction, current: p });
    } else if (interaction.kind === "move") {
      const d = axisLock(p.x - interaction.startPt.x, p.y - interaction.startPt.y, e.shiftKey);
      // Alignment guides: edges and centres snap to other elements and to the
      // screenshot (⌘ held = place freely).
      const img = orientedSource(imgRef.current, orient);
      let { dx, dy } = d;
      let guides: Guide[] = [];
      if (img && !e.metaKey && interaction.orig.length > 0) {
        const own = interaction.orig.map(boundsOf);
        const x0 = Math.min(...own.map((r) => r.x));
        const y0 = Math.min(...own.map((r) => r.y));
        const moving = { x: x0, y: y0, w: Math.max(...own.map((r) => r.x + r.w)) - x0, h: Math.max(...own.map((r) => r.y + r.h)) - y0 };
        const targets = [
          { x: 0, y: 0, w: srcW(img), h: srcH(img) },
          ...annotations.filter((a) => !interaction.ids.includes(a.id)).map(boundsOf),
        ];
        const free = e.shiftKey ? { x: d.dx !== 0, y: d.dy !== 0 } : { x: true, y: true };
        ({ dx, dy, guides } = snapMove(moving, targets, d.dx, d.dy, 6 * pxRatio(), free));
      }
      setInteraction({ ...interaction, guides, live: interaction.orig.map((a) => moveAnnotation(a, dx, dy)) });
    } else if (interaction.kind === "marquee") {
      setInteraction({ ...interaction, current: p });
    } else if (interaction.kind === "resize") {
      // The dragged edge (or line end) snaps like a move does (⌘ = freely).
      let dx = p.x - interaction.startPt.x;
      let dy = p.y - interaction.startPt.y;
      let guides: Guide[] = [];
      const img = orientedSource(imgRef.current, orient);
      const anchors = resizeAnchors(interaction.orig, interaction.handle);
      if (img && anchors && !e.metaKey) {
        const targets = [
          { x: 0, y: 0, w: srcW(img), h: srcH(img) },
          ...annotations.filter((a) => a.id !== interaction.id).map(boundsOf),
        ];
        ({ dx, dy, guides } = snapResize(anchors, targets, dx, dy, 6 * pxRatio()));
      }
      setInteraction({ ...interaction, guides, live: resizeAnnotation(interaction.orig, interaction.handle, dx, dy) });
    } else if (interaction.kind === "pen") {
      setInteraction({ ...interaction, points: [...interaction.points, p] });
    } else if (interaction.kind === "crop") {
      setInteraction({ ...interaction, current: p });
    }
  };

  const onCanvasMouseUp = (e: React.MouseEvent<HTMLCanvasElement>) => {
    if (!interaction) return;
    if (interaction.kind === "draw") {
      const end = toCanvasCoords(e);
      const a = makeDragAnnotation(tool, interaction.start, end, styleObj, nextId());
      if (a && !isDegenerate(a)) {
        // The highlighter snaps to the words under the drag (⌥ = keep the rectangle);
        // a redaction never shrinks to the words (see snapDrawn).
        const img = orientedSource(imgRef.current, orient);
        const made =
          ocr.s === "ready" && img && !e.altKey
            ? snapDrawn(a, orientLines(ocr.lines, orient), srcW(img), srcH(img), nextId)
            : [a];
        commitAnns([...annotations, ...made]);
        setSelectedIds(made.map((m) => m.id));
      }
    } else if (interaction.kind === "resize") {
      commitReplace(interaction.id, normalizeAnnotation(interaction.live));
    } else if (interaction.kind === "move") {
      const p = toCanvasCoords(e);
      const moved = Math.hypot(p.x - interaction.startPt.x, p.y - interaction.startPt.y) > 2 * pxRatio();
      if (moved) {
        const live = new Map(interaction.live.map((a) => [a.id, normalizeAnnotation(a)]));
        commitAnns(annotations.map((a) => live.get(a.id) ?? a));
      } else if (interaction.cycle && selectedId) {
        // A plain click on the selected element: move on to the next one under it.
        const next = pickAt(annotations, p, { id: selectedId, at: p }, 6 * pxRatio());
        if (next) setSelectedIds([next]);
      }
    } else if (interaction.kind === "marquee") {
      const r = dragRect(interaction.start, interaction.current);
      const hit = r.w < 3 && r.h < 3 ? [] : marqueeIds(annotations, r);
      setSelectedIds([...interaction.base, ...hit.filter((id) => !interaction.base.includes(id))]);
    } else if (interaction.kind === "pen") {
      if (interaction.points.length > 1) {
        const a: Annotation = { id: nextId(), type: "pen", points: interaction.points, color, width: strokeWidth, opacity, shadow };
        commitAppend(a);
        setSelectedId(a.id);
      }
    } else if (interaction.kind === "crop") {
      const img = orientedSource(imgRef.current, orient);
      const r = cropRectOf(interaction.start, interaction.current);
      if (r.w < 5 && r.h < 5) {
        if (hist.present.crop) commitCrop(null); // a click clears an existing crop
      } else if (img) {
        commitCrop(clampRectToImage(r, srcW(img), srcH(img)));
      }
    }
    setInteraction(null);
  };

  const commitTextInput = () => {
    if (!textInput) return;
    const v = textInput.value.trim();
    if (v.length > 0) {
      commitAppend({ id: nextId(), type: "text", x: textInput.x, y: textInput.y, text: v, color, size: fontSize, opacity, shadow, textStyle });
    }
    setTextInput(null);
  };

  const cursor =
    tool === "select" ? "default" : tool === "text" ? "text" : tool === "blur" ? "cell" : "crosshair";

  // ── Render ────────────────────────────────────────────────────────
  return (
    <div className="flex h-screen w-screen flex-col bg-[var(--color-bg)] text-[var(--color-fg)]">
      <div className="flex shrink-0 items-center justify-between border-b border-[var(--color-border)] bg-[var(--color-surface)] px-3 py-2">
        <span className="text-[12px] font-semibold text-[var(--color-muted)]">{t("shot.edit")}</span>
        <div className="flex items-center gap-1">
          {notice && (
            <span role="status" className="md3-success-pop mr-1 max-w-[380px] truncate text-[11px] text-[var(--color-muted)]" title={notice}>
              {notice}
            </span>
          )}
          {ocr.s !== "unsupported" && (
            <button
              onClick={redactSensitive}
              disabled={ocr.s === "loading"}
              title={ocr.s === "error" ? t("shot.ocr_failed", { error: ocr.msg }) : t("shot.redact_auto_hint")}
              className="rounded-md border border-[var(--color-border)] px-2.5 py-1 text-[12px] hover:bg-[var(--color-bg)] disabled:opacity-60"
            >
              <span className="flex items-center gap-1">
                <ShieldAlert size={12} /> {ocr.s === "loading" ? t("shot.ocr_reading") : t("shot.redact_auto")}
              </span>
            </button>
          )}
          <div className="mx-1 h-5 w-px bg-[var(--color-border)]" />
          <IconButton onClick={undo} disabled={!canUndo(hist)} title={t("shot.undo_z")}>
            <Undo2 size={14} />
          </IconButton>
          <IconButton onClick={redo} disabled={!canRedo(hist)} title={t("shot.redo_z")}>
            <Redo2 size={14} />
          </IconButton>
          <div className="mx-2 h-5 w-px bg-[var(--color-border)]" />
          <button
            onClick={cancel}
            className="rounded-md border border-[var(--color-border)] px-3 py-1 text-[12px] hover:bg-[var(--color-bg)]"
          >
            <span className="flex items-center gap-1">
              <X size={12} /> {t("common.cancel")}
            </span>
          </button>
          <button
            onClick={() => void copy()}
            title={t("shot.copy_edited_image_to_clipboard")}
            className="rounded-md border border-[var(--color-border)] px-3 py-1 text-[12px] hover:bg-[var(--color-bg)]"
          >
            <span className="flex items-center gap-1">
              <Copy size={12} />{" "}
              {copied ? <span className="md3-success-pop">{t("shot.copied")}</span> : t("shot.copy_c")}
            </span>
          </button>
          <button
            onClick={save}
            disabled={saving}
            className="rounded-md bg-[var(--color-accent)] px-3 py-1 text-[12px] font-medium text-[var(--color-accent-fg)] hover:opacity-90 disabled:opacity-50"
          >
            <span className="flex items-center gap-1">
              <Check size={12} /> {saving ? t("shot.saving") : t("shot.save_s")}
            </span>
          </button>
        </div>
      </div>

      <div className="flex min-h-0 flex-1">
        <Toolbar
          tool={tool}
          setTool={setTool}
          color={color}
          setColor={applyColor}
          strokeWidth={strokeWidth}
          setStrokeWidth={applyWidth}
          opacity={opacity}
          setOpacity={applyOpacity}
          fontSize={fontSize}
          setFontSize={applyFontSize}
          shadow={shadow}
          setShadow={applyShadow}
          background={background}
          setBackground={setBackground}
          onReorient={reorient}
          onInsertPicture={() => void pickPicture()}
          aspect={aspect}
          onAspect={chooseAspect}
          variantKind={variantKind}
          favorites={favorites}
          onPin={() => pinColor(color)}
          onUnpin={unpinColor}
          arrowStyle={arrowStyle}
          setArrowStyle={applyArrowStyle}
          fill={fill}
          setFill={applyFill}
          textStyle={textStyle}
          setTextStyle={applyTextStyle}
        />
        <div
          ref={fitBoxRef}
          className="relative flex min-h-0 flex-1 items-center justify-center overflow-hidden bg-[#0f0f0f] p-4"
        >
          {imgReady ? (
            <div className="relative">
              {tool === "emoji" && <EmojiBar current={emoji} onPick={setEmoji} />}
              <canvas
                ref={canvasRef}
                onMouseDown={onCanvasMouseDown}
                onMouseMove={onCanvasMouseMove}
                onMouseUp={onCanvasMouseUp}
                onMouseLeave={(e) => {
                  if (interaction) onCanvasMouseUp(e);
                }}
                className="shadow-2xl"
                style={{ cursor }}
              />
              {textInput && (
                <TextInputOverlay
                  canvasRef={canvasRef}
                  input={textInput}
                  color={color}
                  fontSize={fontSize}
                  onChange={(v) => setTextInput((cur) => (cur ? { ...cur, value: v } : cur))}
                  onCommit={commitTextInput}
                  onCancel={() => setTextInput(null)}
                />
              )}
            </div>
          ) : (
            <span className="text-[12px] text-[var(--color-muted)]">{t("shot.loading_screenshot")}</span>
          )}
        </div>
      </div>
    </div>
  );
}

/** Reject a degenerate drag (a click, not a drag) so draw tools don't drop
 *  zero-size dots/lines. */
function isDegenerate(a: Annotation): boolean {
  if (a.type === "arrow" || a.type === "line") return Math.hypot(a.x2 - a.x1, a.y2 - a.y1) < 3;
  const b = boundsOf(a);
  return b.w < 3 && b.h < 3;
}

// ── Toolbar component ───────────────────────────────────────────────

function ToolBtn({
  t: toolId,
  icon,
  label,
  shortcut,
  active,
  onSelect,
}: {
  t: Tool;
  icon: React.ReactNode;
  label: string;
  shortcut: string;
  active: Tool;
  onSelect: (t: Tool) => void;
}) {
  return (
    <button
      onClick={() => onSelect(toolId)}
      title={`${label} (${shortcut})`}
      className={
        "flex h-10 w-10 items-center justify-center rounded-md border transition-colors " +
        (active === toolId
          ? "border-[var(--color-accent)] bg-[var(--color-accent)]/15 text-[var(--color-accent)]"
          : "border-[var(--color-border)] hover:bg-[var(--color-bg)]")
      }
    >
      {icon}
    </button>
  );
}

type VariantOption<V extends string> = { value: V; label: () => string; icon: React.ReactNode };

/** Small 24×24 previews of the four arrow styles (currentColor). */
const ARROW_VARIANTS: VariantOption<ArrowStyle>[] = [
  {
    value: "classic",
    label: () => t("shot.arrow_classic"),
    icon: <svg viewBox="0 0 24 24" width="16" height="16"><polygon fill="currentColor" points="3,19.5 3.8,20.3 15,10.6 16.6,12.2 20,4 11.8,7.4 13.4,9" /></svg>,
  },
  {
    value: "bold",
    label: () => t("shot.arrow_bold"),
    icon: <svg viewBox="0 0 24 24" width="16" height="16"><polygon fill="currentColor" points="2.5,19 5,21.5 14.5,12.5 17.5,15.5 21,3 8.5,6.5 11.5,9.5" /></svg>,
  },
  {
    value: "curved",
    label: () => t("shot.arrow_curved"),
    icon: (
      <svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" strokeWidth="2.4" strokeLinecap="round">
        <path d="M3 18 Q 5 6 15 7" />
        <polygon fill="currentColor" stroke="none" points="21,7 13.5,3.5 14,10.5" />
      </svg>
    ),
  },
  {
    value: "marker",
    label: () => t("shot.arrow_marker"),
    icon: (
      <svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" strokeWidth="2.4" strokeLinecap="round" strokeLinejoin="round">
        <path d="M3 19 C 6 12, 10 8, 20 6" />
        <path d="M14 3 L 20 6 L 15.5 11" />
      </svg>
    ),
  },
];

const FILL_VARIANTS: VariantOption<FillMode>[] = [
  {
    value: "outline",
    label: () => t("shot.fill_outline"),
    icon: <svg viewBox="0 0 24 24" width="16" height="16"><rect x="4" y="5" width="16" height="14" rx="1.5" fill="none" stroke="currentColor" strokeWidth="2.2" /></svg>,
  },
  {
    value: "filled",
    label: () => t("shot.fill_filled"),
    icon: <svg viewBox="0 0 24 24" width="16" height="16"><rect x="4" y="5" width="16" height="14" rx="1.5" fill="currentColor" /></svg>,
  },
  {
    value: "tint",
    label: () => t("shot.fill_tint"),
    icon: (
      <svg viewBox="0 0 24 24" width="16" height="16">
        <rect x="4" y="5" width="16" height="14" rx="1.5" fill="currentColor" fillOpacity="0.25" stroke="currentColor" strokeWidth="2.2" />
      </svg>
    ),
  },
];

const TEXT_VARIANTS: VariantOption<TextStyle>[] = [
  { value: "plain", label: () => t("shot.text_plain"), icon: <span style={{ fontSize: 13, fontWeight: 700 }}>A</span> },
  {
    value: "outline",
    label: () => t("shot.text_outline"),
    icon: (
      <svg viewBox="0 0 24 24" width="16" height="16">
        <text x="12" y="18" textAnchor="middle" fontSize="17" fontWeight="800" fill="none" stroke="currentColor" strokeWidth="1.6" fontFamily="-apple-system, sans-serif">
          A
        </text>
      </svg>
    ),
  },
  {
    value: "pill",
    label: () => t("shot.text_pill"),
    icon: (
      <span style={{ borderRadius: 999, background: "currentColor", padding: "0 4px", fontSize: 11, fontWeight: 700, lineHeight: "16px" }}>
        <span style={{ color: "var(--color-surface)" }}>A</span>
      </span>
    ),
  },
  {
    value: "box",
    label: () => t("shot.text_box"),
    icon: (
      <span style={{ borderRadius: 3, background: "rgba(0,0,0,0.8)", color: "#fff", padding: "0 4px", fontSize: 11, fontWeight: 700, lineHeight: "16px" }}>A</span>
    ),
  },
];

/** A 2-column grid of icon buttons choosing one style variant. */
function VariantGrid<V extends string>({
  label,
  value,
  onPick,
  options,
}: {
  label: string;
  value: V;
  onPick: (v: V) => void;
  options: VariantOption<V>[];
}) {
  return (
    <div className="mt-3 flex w-full flex-col items-center gap-1" role="radiogroup" aria-label={label}>
      <span className="text-center uppercase text-[var(--color-muted)]" style={{ fontSize: 9, lineHeight: 1.2, letterSpacing: "0.05em" }}>
        {label}
      </span>
      <div className="flex flex-col gap-1">
        {options.map((o) => (
          <button
            key={o.value}
            role="radio"
            aria-checked={o.value === value}
            title={o.label()}
            onClick={() => onPick(o.value)}
            className={
              "flex h-8 w-8 items-center justify-center rounded-md border " +
              (o.value === value
                ? "border-[var(--color-accent)] bg-[var(--color-accent)]/15 text-[var(--color-accent)]"
                : "border-[var(--color-border)] hover:bg-[var(--color-bg)]")
            }
          >
            {o.icon}
          </button>
        ))}
      </div>
    </div>
  );
}

function Toolbar({
  tool,
  setTool,
  color,
  setColor,
  strokeWidth,
  setStrokeWidth,
  opacity,
  setOpacity,
  fontSize,
  setFontSize,
  shadow,
  setShadow,
  background,
  setBackground,
  onReorient,
  onInsertPicture,
  aspect,
  onAspect,
  variantKind,
  favorites,
  onPin,
  onUnpin,
  arrowStyle,
  setArrowStyle,
  fill,
  setFill,
  textStyle,
  setTextStyle,
}: {
  tool: Tool;
  setTool: (t: Tool) => void;
  color: string;
  setColor: (c: string) => void;
  strokeWidth: number;
  setStrokeWidth: (n: number) => void;
  opacity: number;
  setOpacity: (n: number) => void;
  fontSize: number;
  setFontSize: (n: number) => void;
  shadow: boolean;
  setShadow: (on: boolean) => void;
  background: BackgroundSpec | null;
  setBackground: (b: BackgroundSpec | null) => void;
  onReorient: (op: OrientOp) => void;
  onInsertPicture: () => void;
  aspect: AspectId;
  onAspect: (id: AspectId) => void;
  variantKind: "arrow" | "fill" | "text" | null;
  favorites: string[];
  onPin: () => void;
  onUnpin: (c: string) => void;
  arrowStyle: ArrowStyle;
  setArrowStyle: (v: ArrowStyle) => void;
  fill: FillMode;
  setFill: (v: FillMode) => void;
  textStyle: TextStyle;
  setTextStyle: (v: TextStyle) => void;
}) {
  useT();
  return (
    <div className="flex w-14 shrink-0 flex-col items-center gap-1.5 overflow-y-auto border-r border-[var(--color-border)] bg-[var(--color-surface)] p-2">
      <ToolBtn t="select" icon={<MousePointer2 size={16} />} label={t("shot.select")} shortcut="V" active={tool} onSelect={setTool} />
      <div className="my-0.5 h-px w-8 bg-[var(--color-border)]" />
      <ToolBtn t="arrow" icon={<ArrowUpRight size={16} />} label={t("shot.arrow")} shortcut="A" active={tool} onSelect={setTool} />
      <ToolBtn t="line" icon={<Minus size={16} />} label={t("shot.line")} shortcut="L" active={tool} onSelect={setTool} />
      <ToolBtn t="text" icon={<Type size={16} />} label={t("shot.text")} shortcut="T" active={tool} onSelect={setTool} />
      <ToolBtn t="rect" icon={<Square size={16} />} label={t("shot.rectangle")} shortcut="R" active={tool} onSelect={setTool} />
      <ToolBtn t="ellipse" icon={<Circle size={16} />} label={t("shot.ellipse")} shortcut="E" active={tool} onSelect={setTool} />
      <ToolBtn t="highlight" icon={<Highlighter size={16} />} label={t("shot.highlight")} shortcut="H" active={tool} onSelect={setTool} />
      <ToolBtn t="blur" icon={<Droplets size={16} />} label={t("shot.blur")} shortcut="B" active={tool} onSelect={setTool} />
      <ToolBtn t="redact" icon={<SquareSlash size={16} />} label={t("shot.redact")} shortcut="X" active={tool} onSelect={setTool} />
      <ToolBtn t="step" icon={<Hash size={16} />} label={t("shot.step_badge")} shortcut="N" active={tool} onSelect={setTool} />
      <ToolBtn t="pen" icon={<PenTool size={16} />} label={t("shot.pen")} shortcut="P" active={tool} onSelect={setTool} />
      <ToolBtn t="emoji" icon={<Smile size={16} />} label={t("shot.emoji")} shortcut="M" active={tool} onSelect={setTool} />
      <ToolBtn t="spotlight" icon={<Focus size={16} />} label={t("shot.spotlight")} shortcut="S" active={tool} onSelect={setTool} />
      <ToolBtn t="crop" icon={<Crop size={16} />} label={t("shot.crop")} shortcut="C" active={tool} onSelect={setTool} />

      <div className="mt-3 grid grid-cols-2 place-items-center gap-1.5">
        {COLOR_PRESETS.map((c) => (
          <button
            key={c}
            onClick={() => setColor(c)}
            title={c}
            className={
              "h-5 w-5 rounded-full border-2 " +
              (color === c ? "border-[var(--color-accent)] scale-110" : "border-[var(--color-border)]")
            }
            style={{ backgroundColor: c }}
          />
        ))}
        {/* Custom colour — opens the native colour panel. */}
        <input
          type="color"
          value={/^#[0-9a-fA-F]{6}$/.test(color) ? color : "#ffffff"}
          onChange={(e) => setColor(e.target.value)}
          title={t("shot.custom_color")}
          className="h-5 w-5 cursor-pointer rounded-full border-2 border-dashed border-[var(--color-border)] bg-transparent p-0"
        />
      </div>

      {/* Favourite colours: click uses, right-click (or ⌥-click) removes. */}
      <div className="mt-1 grid grid-cols-2 place-items-center gap-1.5">
        {favorites.map((c) => (
          <button
            key={c}
            onClick={(e) => (e.altKey ? onUnpin(c) : setColor(c))}
            onContextMenu={(e) => {
              e.preventDefault();
              onUnpin(c);
            }}
            title={`${c} — ${t("shot.favorite_hint")}`}
            className={
              "h-5 w-5 rounded-md border-2 " +
              (color === c ? "border-[var(--color-accent)] scale-110" : "border-[var(--color-border)]")
            }
            style={{ backgroundColor: c }}
          />
        ))}
        <button
          onClick={onPin}
          title={t("shot.pin_color")}
          className="flex h-5 w-5 items-center justify-center rounded-md border border-dashed border-[var(--color-border)] text-[var(--color-muted)] hover:bg-[var(--color-bg)]"
          style={{ fontSize: 12, lineHeight: 1 }}
        >
          +
        </button>
      </div>

      {variantKind === "arrow" && (
        <VariantGrid label={t("shot.arrow_style")} value={arrowStyle} onPick={setArrowStyle} options={ARROW_VARIANTS} />
      )}
      {variantKind === "fill" && <VariantGrid label={t("shot.fill")} value={fill} onPick={setFill} options={FILL_VARIANTS} />}
      {variantKind === "text" && (
        <VariantGrid label={t("shot.text_style")} value={textStyle} onPick={setTextStyle} options={TEXT_VARIANTS} />
      )}

      <SliderRow label={t("shot.size")} min={2} max={24} value={strokeWidth} suffix="px" onChange={setStrokeWidth} />
      <SliderRow
        label={t("shot.opacity")}
        min={10}
        max={100}
        value={Math.round(opacity * 100)}
        suffix="%"
        onChange={(v) => setOpacity(v / 100)}
      />
      <SliderRow label={t("shot.font_size")} min={12} max={120} value={fontSize} onChange={setFontSize} />

      <button
        onClick={() => setShadow(!shadow)}
        title={t("shot.shadow")}
        className={
          "mt-3 flex h-8 w-8 items-center justify-center rounded-md border " +
          (shadow ? "border-[var(--color-accent)] bg-[var(--color-accent)]/15" : "border-[var(--color-border)] hover:bg-[var(--color-bg)]")
        }
      >
        <span
          className="h-3.5 w-3.5 rounded-[2px] bg-current"
          style={{ boxShadow: shadow ? "2px 2px 0 rgba(0,0,0,0.55)" : "none" }}
        />
      </button>

      {/* Turn / flip the whole screenshot, and the crop shape */}
      <div className="mt-3 flex w-full flex-col items-center gap-1 border-t border-[var(--color-border)] pt-2">
        <div className="grid grid-cols-2 place-items-center gap-1">
          {(
            [
              ["ccw", <RotateCcw size={15} />, "shot.rotate_ccw"],
              ["cw", <RotateCw size={15} />, "shot.rotate_cw"],
              ["flipH", <FlipHorizontal2 size={15} />, "shot.flip_h"],
              ["flipV", <FlipVertical2 size={15} />, "shot.flip_v"],
            ] as const
          ).map(([op, icon, key]) => (
            <button
              key={op}
              onClick={() => onReorient(op)}
              title={t(key)}
              aria-label={t(key)}
              data-testid={`orient-${op}`}
              className="flex h-8 w-8 items-center justify-center rounded-md border border-[var(--color-border)] hover:bg-[var(--color-bg)]"
            >
              {icon}
            </button>
          ))}
        </div>
        <button
          onClick={onInsertPicture}
          title={t("shot.insert_picture")}
          aria-label={t("shot.insert_picture")}
          data-testid="insert-picture"
          className="flex h-8 w-[4.25rem] items-center justify-center rounded-md border border-[var(--color-border)] hover:bg-[var(--color-bg)]"
        >
          <ImagePlus size={15} />
        </button>
        {tool === "crop" && (
          <div className="mt-1 flex w-full flex-col items-center gap-0.5" role="group" aria-label={t("shot.aspect")}>
            {ASPECTS.map((a) => (
              <button
                key={a.id}
                onClick={() => onAspect(a.id)}
                aria-pressed={aspect === a.id}
                data-testid={`aspect-${a.id}`}
                className={
                  "w-full rounded px-1 py-0.5 text-[10px] tabular-nums " +
                  (aspect === a.id ? "bg-[var(--color-accent)]/15 text-[var(--color-accent)]" : "hover:bg-[var(--color-bg)]")
                }
              >
                {a.id === "free" ? t("shot.aspect_free") : a.id}
              </button>
            ))}
          </div>
        )}
      </div>

      {/* Background / padding wrapper */}
      <div className="mt-3 flex w-full flex-col items-center gap-1 border-t border-[var(--color-border)] pt-2">
        <button
          onClick={() => setBackground(background ? null : BACKGROUND_PRESETS[0])}
          title={t("shot.background")}
          className={
            "flex h-8 w-8 items-center justify-center rounded-md border " +
            (background ? "border-[var(--color-accent)] bg-[var(--color-accent)]/15 text-[var(--color-accent)]" : "border-[var(--color-border)] hover:bg-[var(--color-bg)]")
          }
        >
          <ImageIcon size={15} />
        </button>
        {background && (
          <>
            <div className="mt-1 grid grid-cols-2 place-items-center gap-1">
              {BACKGROUND_PRESETS.map((p, i) => {
                const sel = background.kind === p.kind && background.color === p.color && background.color2 === p.color2;
                return (
                  <button
                    key={i}
                    onClick={() => setBackground({ ...p, padding: background.padding, radius: background.radius, shadow: background.shadow })}
                    className={"h-5 w-5 rounded border-2 " + (sel ? "border-[var(--color-accent)] scale-110" : "border-[var(--color-border)]")}
                    style={{ background: backdropCss(p) }}
                  />
                );
              })}
            </div>
            <SliderRow label={t("shot.padding")} min={0} max={160} value={background.padding} onChange={(v) => setBackground({ ...background, padding: v })} />
            <SliderRow label={t("shot.radius")} min={0} max={80} value={background.radius} onChange={(v) => setBackground({ ...background, radius: v })} />
            <button
              onClick={() => setBackground({ ...background, shadow: !background.shadow })}
              title={t("shot.shadow")}
              className={
                "mt-1 flex h-7 w-7 items-center justify-center rounded-md border " +
                (background.shadow ? "border-[var(--color-accent)] bg-[var(--color-accent)]/15" : "border-[var(--color-border)] hover:bg-[var(--color-bg)]")
              }
            >
              <span className="h-3 w-3 rounded-[2px] bg-current" style={{ boxShadow: background.shadow ? "2px 2px 0 rgba(0,0,0,0.55)" : "none" }} />
            </button>
          </>
        )}
      </div>
    </div>
  );
}

/** A compact labelled horizontal slider for the toolbar. */
function SliderRow({
  label,
  min,
  max,
  value,
  suffix,
  onChange,
}: {
  label: string;
  min: number;
  max: number;
  value: number;
  suffix?: string;
  onChange: (n: number) => void;
}) {
  return (
    <div className="mt-2 flex w-full flex-col items-center gap-0.5">
      <span className="text-[9px] uppercase tracking-wider text-[var(--color-muted)]">{label}</span>
      <input
        type="range"
        min={min}
        max={max}
        value={value}
        onChange={(e) => onChange(parseInt(e.target.value, 10))}
        className="w-11 cursor-pointer accent-[var(--color-accent)]"
      />
      <span className="text-[10px] tabular-nums text-[var(--color-muted)]">
        {value}
        {suffix ?? ""}
      </span>
    </div>
  );
}

function IconButton({
  onClick,
  disabled,
  title,
  children,
}: {
  onClick: () => void;
  disabled?: boolean;
  title: string;
  children: React.ReactNode;
}) {
  return (
    <button
      onClick={onClick}
      disabled={disabled}
      title={title}
      className="flex h-7 w-7 items-center justify-center rounded-md border border-[var(--color-border)] text-[var(--color-fg)] hover:bg-[var(--color-bg)] disabled:opacity-40"
    >
      {children}
    </button>
  );
}

/** Floating emoji/sticker palette, shown while the emoji tool is active. */
function EmojiBar({ current, onPick }: { current: string; onPick: (e: string) => void }) {
  return (
    <div className="absolute left-1/2 top-2 z-10 flex max-w-[92%] -translate-x-1/2 flex-wrap justify-center gap-1 rounded-lg border border-[var(--color-border)] bg-[var(--color-surface)] p-1.5 shadow-lg">
      {EMOJIS.map((e) => (
        <button
          key={e}
          onClick={() => onPick(e)}
          className={
            "flex h-7 w-7 items-center justify-center rounded text-[18px] leading-none " +
            (current === e ? "bg-[var(--color-accent)]/25 ring-1 ring-[var(--color-accent)]" : "hover:bg-[var(--color-bg)]")
          }
        >
          {e}
        </button>
      ))}
    </div>
  );
}

// ── Inline text input overlay ──────────────────────────────────────

export function TextInputOverlay({
  canvasRef,
  input,
  color,
  fontSize,
  onChange,
  onCommit,
  onCancel,
}: {
  canvasRef: RefObject<HTMLCanvasElement | null>;
  input: { x: number; y: number; value: string };
  color: string;
  fontSize: number;
  onChange: (v: string) => void;
  onCommit: () => void;
  onCancel: () => void;
}) {
  useT();
  const inputRef = useRef<HTMLInputElement>(null);
  const [geom, setGeom] = useState<{ left: number; top: number; fontPx: number } | null>(null);
  useLayoutEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const rect = canvas.getBoundingClientRect();
    const cssScaleX = rect.width / canvas.width;
    const cssScaleY = rect.height / canvas.height;
    setGeom({
      left: input.x * cssScaleX,
      top: input.y * cssScaleY - (fontSize * cssScaleY) / 2,
      fontPx: fontSize * cssScaleY,
    });
  }, [canvasRef, input.x, input.y, fontSize]);
  // Focus once the field exists: on the first render `geom` is still null and
  // nothing is rendered, so a mount-only focus never reached the input (you
  // had to click into it before typing).
  const shown = geom !== null;
  useEffect(() => {
    if (shown) inputRef.current?.focus();
  }, [shown]);
  if (!geom) return null;
  return (
    <input
      ref={inputRef}
      type="text"
      value={input.value}
      onChange={(e) => onChange(e.target.value)}
      onBlur={onCommit}
      onKeyDown={(e) => {
        if (e.key === "Enter") {
          e.preventDefault();
          onCommit();
        } else if (e.key === "Escape") {
          e.preventDefault();
          onCancel();
        }
        e.stopPropagation();
      }}
      style={{
        position: "absolute",
        left: geom.left,
        top: geom.top,
        fontSize: geom.fontPx,
        color,
        background: "rgba(0,0,0,0.4)",
        border: "1px dashed rgba(255,255,255,0.5)",
        padding: "2px 4px",
        outline: "none",
        minWidth: 80,
        fontFamily: "var(--font-sans, sans-serif)",
        fontWeight: 600,
      }}
      placeholder={t("shot.type_enter")}
    />
  );
}

// ── Drawing helpers ────────────────────────────────────────────────

function drawAnnotation(ctx: CanvasRenderingContext2D, a: Annotation, source: EditorSource) {
  ctx.save();
  const op = (a as { opacity?: number }).opacity;
  if (typeof op === "number") ctx.globalAlpha = op;
  if ((a as { shadow?: boolean }).shadow) {
    ctx.shadowColor = "rgba(0,0,0,0.45)";
    ctx.shadowBlur = 8;
    ctx.shadowOffsetY = 2;
  }
  switch (a.type) {
    case "arrow":
      drawArrow(ctx, a);
      break;
    case "line":
      ctx.strokeStyle = a.color;
      ctx.lineWidth = a.width;
      ctx.lineCap = "round";
      ctx.beginPath();
      ctx.moveTo(a.x1, a.y1);
      ctx.lineTo(a.x2, a.y2);
      ctx.stroke();
      break;
    case "rect":
    case "ellipse": {
      ctx.beginPath();
      if (a.type === "rect") ctx.rect(a.x, a.y, a.w, a.h);
      else ctx.ellipse(a.x + a.w / 2, a.y + a.h / 2, Math.abs(a.w / 2), Math.abs(a.h / 2), 0, 0, Math.PI * 2);
      const mode = a.fill ?? "outline";
      if (mode !== "outline") {
        ctx.save();
        ctx.fillStyle = a.color;
        if (mode === "tint") ctx.globalAlpha *= 0.18;
        ctx.fill();
        ctx.restore();
      }
      if (mode !== "filled") {
        ctx.strokeStyle = a.color;
        ctx.lineWidth = a.width;
        ctx.stroke();
      }
      break;
    }
    case "highlight":
      ctx.fillStyle = a.color;
      ctx.globalAlpha = 0.35;
      ctx.fillRect(a.x, a.y, a.w, a.h);
      break;
    case "blur":
      drawBlur(ctx, a, source);
      break;
    case "redact":
      ctx.fillStyle = "#000000";
      ctx.fillRect(a.x, a.y, a.w, a.h);
      break;
    case "step":
      drawStep(ctx, a);
      break;
    case "text":
      drawText(ctx, a);
      break;
    case "pen":
      drawPen(ctx, a);
      break;
    case "emoji":
      ctx.font = canvasFont(a.size, false);
      ctx.textAlign = "center";
      ctx.textBaseline = "middle";
      ctx.fillText(a.char, a.x, a.y);
      break;
    case "image": {
      const pic = pictureFor(a.src);
      if (pic) ctx.drawImage(pic, a.x, a.y, a.w, a.h);
      break;
    }
    case "spotlight":
      // Only the in-progress drag preview reaches here (committed spotlights
      // are drawn as the dim-with-hole layer in drawSceneContent). Show a
      // dashed outline so the region is visible while dragging.
      ctx.strokeStyle = "rgba(255,255,255,0.9)";
      ctx.lineWidth = 2;
      ctx.setLineDash([9, 6]);
      ctx.strokeRect(a.x, a.y, a.w, a.h);
      ctx.setLineDash([]);
      break;
  }
  ctx.restore();
}

/** Decoded pictures placed on the canvas, by source. A picture that is still
 *  decoding is skipped once; its load tells the editor to redraw. */
const pictureCache = new Map<string, HTMLImageElement>();
const pictureListeners = new Set<() => void>();
function pictureFor(src: string): HTMLImageElement | null {
  if (!isSafeImageSrc(src)) return null;
  let el = pictureCache.get(src);
  if (!el) {
    el = new Image();
    el.onload = () => pictureListeners.forEach((f) => f());
    el.src = src;
    pictureCache.set(src, el);
  }
  return el.complete && el.naturalWidth > 0 ? el : null;
}

/** The image the editor draws from: the captured screenshot, or a canvas
 *  with it turned/flipped per the document's `orient` (cached per image). */
type EditorSource = HTMLImageElement | HTMLCanvasElement;
const srcW = (s: EditorSource) => (s instanceof HTMLImageElement ? s.naturalWidth : s.width);
const srcH = (s: EditorSource) => (s instanceof HTMLImageElement ? s.naturalHeight : s.height);
const orientCache = new WeakMap<HTMLImageElement, { key: string; el: HTMLCanvasElement }>();
function orientedSource(img: HTMLImageElement | null, orient: Orient | undefined): EditorSource | null {
  if (!img || !orient || isIdentity(orient)) return img;
  const key = `${orient.rot}:${orient.flip}`;
  const hit = orientCache.get(img);
  if (hit && hit.key === key) return hit.el;
  const W = img.naturalWidth;
  const H = img.naturalHeight;
  const { w, h } = orientedSize(W, H, orient);
  const el = document.createElement("canvas");
  el.width = w;
  el.height = h;
  const ctx = el.getContext("2d");
  if (!ctx) return img;
  // Affine map from three captured points to where they are shown.
  const o = forwardPoint({ x: 0, y: 0 }, W, H, orient);
  const ex = forwardPoint({ x: 1, y: 0 }, W, H, orient);
  const ey = forwardPoint({ x: 0, y: 1 }, W, H, orient);
  ctx.setTransform(ex.x - o.x, ex.y - o.y, ey.x - o.x, ey.y - o.y, o.x, o.y);
  ctx.drawImage(img, 0, 0);
  orientCache.set(img, { key, el });
  return el;
}

/** Draw the full scene CONTENT (image + annotations) in IMAGE coordinates —
 *  no selection chrome, no crop dim, no in-progress preview, and no clear (the
 *  caller owns clearing + any crop/background transform + clip). Shared by the
 *  on-screen redraw and the offscreen export so the baked PNG is always clean. */
function drawSceneContent(ctx: CanvasRenderingContext2D, img: EditorSource, list: Annotation[]) {
  const layer = blurNeedsLayer(list) ? composeLayer(img) : null;
  if (layer) {
    // A blur reads the pixels BELOW it: compose the content on its own canvas
    // so each blur samples the screenshot plus every element drawn before it.
    const lctx = layer.getContext("2d");
    if (lctx) {
      for (const a of list) if (a.type !== "spotlight") drawAnnotation(lctx, a, layer);
      ctx.drawImage(layer, 0, 0);
    }
  } else {
    ctx.drawImage(img, 0, 0);
    for (const a of list) if (a.type !== "spotlight") drawAnnotation(ctx, a, img);
  }

  // Spotlight: a dim layer over the whole image with a transparent hole for
  // each spotlight rect, composited on top so the focused region shows at full
  // brightness. Built on its own layer (destination-out would otherwise erase
  // the content, not just the dim). This is CONTENT — it IS in the export.
  const spots = list.filter((a) => a.type === "spotlight");
  if (spots.length) {
    const layer = document.createElement("canvas");
    layer.width = srcW(img);
    layer.height = srcH(img);
    const lx = layer.getContext("2d");
    if (lx) {
      lx.fillStyle = "rgba(0,0,0,0.6)";
      lx.fillRect(0, 0, layer.width, layer.height);
      lx.globalCompositeOperation = "destination-out";
      for (const s of spots) if (s.type === "spotlight") lx.fillRect(s.x, s.y, s.w, s.h);
      ctx.drawImage(layer, 0, 0);
    }
  }
}

/** One reused canvas holding the screenshot, the base for composed blurs. */
let blurLayer: HTMLCanvasElement | null = null;
function composeLayer(img: EditorSource): HTMLCanvasElement {
  const c = blurLayer ?? (blurLayer = document.createElement("canvas"));
  c.width = srcW(img); // also clears it
  c.height = srcH(img);
  c.getContext("2d")?.drawImage(img, 0, 0);
  return c;
}

/** Fill the backdrop (solid or diagonal gradient) behind a padded screenshot. */
function fillBackdrop(ctx: CanvasRenderingContext2D, x: number, y: number, w: number, h: number, bg: BackgroundSpec) {
  if (bg.kind === "gradient" && bg.color2) {
    const g = ctx.createLinearGradient(x, y, x + w, y + h);
    g.addColorStop(0, bg.color);
    g.addColorStop(1, bg.color2);
    ctx.fillStyle = g;
  } else {
    ctx.fillStyle = bg.color;
  }
  ctx.fillRect(x, y, w, h);
}

/** Path a rounded rectangle (native roundRect when available, else manual). */
function roundRectPath(ctx: CanvasRenderingContext2D, r: Rect, radius: number) {
  const rad = Math.max(0, Math.min(radius, r.w / 2, r.h / 2));
  ctx.beginPath();
  if (typeof ctx.roundRect === "function") {
    ctx.roundRect(r.x, r.y, r.w, r.h, rad);
    return;
  }
  ctx.moveTo(r.x + rad, r.y);
  ctx.arcTo(r.x + r.w, r.y, r.x + r.w, r.y + r.h, rad);
  ctx.arcTo(r.x + r.w, r.y + r.h, r.x, r.y + r.h, rad);
  ctx.arcTo(r.x, r.y + r.h, r.x, r.y, rad);
  ctx.arcTo(r.x, r.y, r.x + r.w, r.y, rad);
  ctx.closePath();
}

/** Draw the whole scene (backdrop + optional shadow + rounded-clipped content)
 *  into `ctx` using `layout`. Shared by the on-screen redraw and the export so
 *  they can't diverge; `extra` paints in-progress previews / selection chrome
 *  in image space (offset-translated) after the content. */
function paintScene(
  ctx: CanvasRenderingContext2D,
  img: EditorSource,
  list: Annotation[],
  layout: SceneLayout,
  bg: BackgroundSpec | null,
  extra?: (ctx: CanvasRenderingContext2D) => void,
) {
  if (bg) fillBackdrop(ctx, 0, 0, layout.width, layout.height, bg);
  const contentRect: Rect = { x: layout.pad, y: layout.pad, w: layout.content.w, h: layout.content.h };
  ctx.save();
  if (bg) {
    if (bg.shadow) {
      ctx.save();
      ctx.shadowColor = "rgba(0,0,0,0.35)";
      ctx.shadowBlur = layout.pad * 0.5 + 12;
      ctx.shadowOffsetY = layout.pad * 0.2 + 4;
      ctx.fillStyle = "#000";
      roundRectPath(ctx, contentRect, layout.radius);
      ctx.fill();
      ctx.restore();
    }
    roundRectPath(ctx, contentRect, layout.radius);
    ctx.clip();
  }
  ctx.translate(layout.offsetX, layout.offsetY);
  drawSceneContent(ctx, img, list);
  ctx.restore();
  if (extra) {
    ctx.save();
    ctx.translate(layout.offsetX, layout.offsetY);
    extra(ctx);
    ctx.restore();
  }
}

function drawPen(ctx: CanvasRenderingContext2D, a: PenAnnotation) {
  if (a.points.length === 0) return;
  if (a.points.length === 1) {
    ctx.fillStyle = a.color;
    ctx.beginPath();
    ctx.arc(a.points[0].x, a.points[0].y, a.width / 2, 0, Math.PI * 2);
    ctx.fill();
    return;
  }
  ctx.strokeStyle = a.color;
  ctx.lineWidth = a.width;
  ctx.lineCap = "round";
  ctx.lineJoin = "round";
  ctx.beginPath();
  ctx.moveTo(a.points[0].x, a.points[0].y);
  for (let i = 1; i < a.points.length; i++) ctx.lineTo(a.points[i].x, a.points[i].y);
  ctx.stroke();
}

/** Dim everything outside the crop + a dashed border. Editor-only chrome —
 *  the export is cropped instead, so this is never baked in. `crop` is already
 *  normalised (dragRect / clampRectToImage). */
function drawCropChrome(ctx: CanvasRenderingContext2D, crop: Rect, W: number, H: number, px: number) {
  ctx.save();
  ctx.fillStyle = "rgba(0,0,0,0.5)";
  ctx.fillRect(0, 0, W, crop.y);
  ctx.fillRect(0, crop.y + crop.h, W, H - (crop.y + crop.h));
  ctx.fillRect(0, crop.y, crop.x, crop.h);
  ctx.fillRect(crop.x + crop.w, crop.y, W - (crop.x + crop.w), crop.h);
  ctx.strokeStyle = "#ffffff";
  ctx.lineWidth = 1.5 * px;
  ctx.setLineDash([6 * px, 4 * px]);
  ctx.strokeRect(crop.x, crop.y, crop.w, crop.h);
  ctx.setLineDash([]);
  ctx.restore();
}

/** Dashed outline + square handles around the selected annotation. Sizes are
 *  scaled by `px` (canvas→CSS ratio) so they read consistently on Retina. */
function drawGuides(ctx: CanvasRenderingContext2D, guides: Guide[], w: number, h: number, px: number) {
  ctx.save();
  ctx.strokeStyle = "#ec4899";
  ctx.lineWidth = 1 * px;
  ctx.setLineDash([4 * px, 3 * px]);
  ctx.beginPath();
  for (const g of guides) {
    if (g.axis === "x") {
      ctx.moveTo(g.at, 0);
      ctx.lineTo(g.at, h);
    } else {
      ctx.moveTo(0, g.at);
      ctx.lineTo(w, g.at);
    }
  }
  ctx.stroke();
  ctx.restore();
}

function drawMarquee(ctx: CanvasRenderingContext2D, r: Rect, px: number) {
  ctx.save();
  ctx.fillStyle = "rgba(59,130,246,0.12)";
  ctx.strokeStyle = "#3b82f6";
  ctx.lineWidth = 1 * px;
  ctx.fillRect(r.x, r.y, r.w, r.h);
  ctx.strokeRect(r.x, r.y, r.w, r.h);
  ctx.restore();
}

function drawSelection(ctx: CanvasRenderingContext2D, a: Annotation, px: number, withHandles = true) {
  const b = boundsOf(a);
  ctx.save();
  ctx.strokeStyle = "#3b82f6";
  ctx.lineWidth = 1.5 * px;
  ctx.setLineDash([6 * px, 4 * px]);
  ctx.strokeRect(b.x, b.y, b.w, b.h);
  ctx.setLineDash([]);
  const s = 5 * px;
  for (const h of withHandles ? handlesFor(a) : []) {
    ctx.fillStyle = "#ffffff";
    ctx.strokeStyle = "#3b82f6";
    ctx.lineWidth = 1.5 * px;
    ctx.beginPath();
    if (h.pos === "mid") ctx.arc(h.x, h.y, s * 1.2, 0, Math.PI * 2);
    else ctx.rect(h.x - s, h.y - s, s * 2, s * 2);
    ctx.fill();
    ctx.stroke();
  }
  ctx.restore();
}

function drawStep(
  ctx: CanvasRenderingContext2D,
  a: { x: number; y: number; number: number; color: string; size: number },
) {
  const r = a.size;
  ctx.save();
  ctx.fillStyle = a.color;
  ctx.beginPath();
  ctx.arc(a.x, a.y, r, 0, Math.PI * 2);
  ctx.fill();
  ctx.fillStyle = "#ffffff";
  ctx.font = canvasFont(r * 1.1, true);
  ctx.textAlign = "center";
  ctx.textBaseline = "middle";
  ctx.fillText(String(a.number), a.x, a.y + 1);
  ctx.restore();
}

/** A bold, dynamic arrow (CleanShot-X style): ONE filled shape — a shaft that
 *  tapers from a thin tail to the head base, flowing into a sharp triangular
 *  head. Drawn as a single rounded-join polygon so it reads clean at any size. */
function polyPath(ctx: CanvasRenderingContext2D, pts: { x: number; y: number }[], close: boolean) {
  ctx.beginPath();
  pts.forEach((p, i) => (i === 0 ? ctx.moveTo(p.x, p.y) : ctx.lineTo(p.x, p.y)));
  if (close) ctx.closePath();
}

/** Draw an arrow in its style (see `lib/editor-arrows.ts` for the geometry).
 *  `bold` and `curved` carry a white rim for contrast on any background;
 *  `bold` always casts a shadow. */
function drawArrow(ctx: CanvasRenderingContext2D, a: ArrowAnnotation) {
  const style = a.style ?? "classic";
  ctx.lineJoin = "round";
  ctx.lineCap = "round";
  if (style === "classic" || style === "bold") {
    const pts = arrowOutline(a);
    if (pts.length === 0) return;
    if (style === "bold") {
      ctx.shadowColor = "rgba(0,0,0,0.4)";
      ctx.shadowBlur = Math.max(6, a.width * 1.2);
      ctx.shadowOffsetY = 2;
      polyPath(ctx, pts, true);
      ctx.strokeStyle = "#ffffff";
      ctx.lineWidth = Math.max(3, a.width * 0.8);
      ctx.stroke();
      ctx.shadowColor = "transparent";
    }
    polyPath(ctx, pts, true);
    ctx.fillStyle = a.color;
    ctx.fill();
    return;
  }
  const shaft = arrowCurve(a);
  const head = arrowHead(a);
  if (style === "curved") {
    polyPath(ctx, shaft, false);
    ctx.strokeStyle = "#ffffff";
    ctx.lineWidth = a.width + Math.max(3, a.width * 0.7);
    ctx.stroke();
    polyPath(ctx, [head.left, head.tip, head.right], true);
    ctx.lineWidth = Math.max(3, a.width * 0.7);
    ctx.stroke();
    ctx.shadowColor = "transparent";
    polyPath(ctx, shaft, false);
    ctx.strokeStyle = a.color;
    ctx.lineWidth = a.width;
    ctx.stroke();
    polyPath(ctx, [head.left, head.tip, head.right], true);
    ctx.fillStyle = a.color;
    ctx.fill();
    return;
  }
  // marker: one felt-pen stroke + an open chevron.
  ctx.strokeStyle = a.color;
  ctx.lineWidth = a.width;
  polyPath(ctx, shaft, false);
  ctx.stroke();
  polyPath(ctx, [head.left, head.tip, head.right], false);
  ctx.stroke();
}

/** Perceived brightness 0..1 of a #rrggbb colour (for text on a pill). */
function luminance(hex: string): number {
  const m = /^#([0-9a-f]{2})([0-9a-f]{2})([0-9a-f]{2})$/i.exec(hex);
  if (!m) return 0;
  const [r, g, b] = [m[1], m[2], m[3]].map((h) => parseInt(h, 16) / 255);
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

function drawText(ctx: CanvasRenderingContext2D, a: TextAnnotation) {
  const style = a.textStyle ?? "plain";
  ctx.font = canvasFont(a.size, true);
  ctx.textBaseline = "middle";
  if (style === "pill" || style === "box") {
    const w = ctx.measureText(a.text).width;
    const padX = a.size * 0.4;
    const h = a.size * 1.35;
    const box: Rect = { x: a.x - padX, y: a.y - h / 2, w: w + 2 * padX, h };
    ctx.save();
    roundRectPath(ctx, box, style === "pill" ? h / 2 : a.size * 0.22);
    ctx.fillStyle = style === "pill" ? a.color : "rgba(0,0,0,0.72)";
    ctx.fill();
    ctx.restore();
    ctx.shadowColor = "transparent";
    ctx.fillStyle = style === "pill" ? (luminance(a.color) > 0.6 ? "#111111" : "#ffffff") : a.color;
    ctx.fillText(a.text, a.x, a.y);
    return;
  }
  if (style === "outline") {
    ctx.lineJoin = "round";
    ctx.lineWidth = Math.max(2, a.size * 0.16);
    ctx.strokeStyle = luminance(a.color) > 0.35 ? "rgba(0,0,0,0.85)" : "rgba(255,255,255,0.9)";
    ctx.strokeText(a.text, a.x, a.y);
  }
  ctx.fillStyle = a.color;
  ctx.fillText(a.text, a.x, a.y);
}

function drawBlur(ctx: CanvasRenderingContext2D, a: BlurAnnotation, source: EditorSource) {
  const x = Math.round(a.x);
  const y = Math.round(a.y);
  const w = Math.round(a.w);
  const h = Math.round(a.h);
  if (w < 1 || h < 1) return;
  const off = document.createElement("canvas");
  off.width = w;
  off.height = h;
  const offCtx = off.getContext("2d");
  if (!offCtx) return;
  offCtx.drawImage(source, x, y, w, h, 0, 0, w, h);
  const imgData = offCtx.getImageData(0, 0, w, h);
  const block = Math.round(a.blockSize);
  for (let by = 0; by < h; by += block) {
    for (let bx = 0; bx < w; bx += block) {
      const o = (by * w + bx) * 4;
      const r = imgData.data[o];
      const g = imgData.data[o + 1];
      const b = imgData.data[o + 2];
      ctx.fillStyle = `rgb(${r},${g},${b})`;
      ctx.fillRect(x + bx, y + by, Math.min(block, w - bx), Math.min(block, h - by));
    }
  }
}
