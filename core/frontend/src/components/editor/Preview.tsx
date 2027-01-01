import { useEffect, useRef, useState, type ReactNode } from "react";
import { editorFrame, editorResize, type EditorFrame } from "../../lib/ipc";
import { fitPreview } from "../../lib/editor";

/** The helper renders the preview at most this large; the canvas scales it to the panel. */
const RENDER_MAX = { w: 1280, h: 720 };
const RESIZE_DEBOUNCE_MS = 250;

async function draw(canvas: HTMLCanvasElement, f: EditorFrame) {
  const ctx = canvas.getContext("2d");
  if (!ctx) return;
  if (canvas.width !== f.width) canvas.width = f.width;
  if (canvas.height !== f.height) canvas.height = f.height;
  const img = new ImageData(new Uint8ClampedArray(f.rgba), f.width, f.height);
  if (typeof createImageBitmap === "function") {
    const bmp = await createImageBitmap(img);
    ctx.drawImage(bmp, 0, 0);
    bmp.close();
  } else {
    ctx.putImageData(img, 0, 0);
  }
}

/**
 * Preview canvas: pulls `editor_frame` once per animation frame (never two requests in
 * flight), stops while the window is hidden or `active` is false, and tells the helper
 * the panel size (debounced). `children` cover the whole panel (crop mode, fatal state).
 */
export function Preview({
  ratio,
  active,
  playing = true,
  dim,
  overlay,
  children,
}: {
  ratio: number;
  active: boolean;
  /** When false (paused), polls at a gentle 120 ms cadence instead of 60 fps rAF. */
  playing?: boolean;
  dim: boolean;
  /** Drawn over the picture itself (the output frame), e.g. the zoom focus crosshair. */
  overlay?: ReactNode;
  children?: ReactNode;
}) {
  const box = useRef<HTMLDivElement>(null);
  const canvas = useRef<HTMLCanvasElement>(null);
  const [panel, setPanel] = useState({ w: 0, h: 0 });

  useEffect(() => {
    const el = box.current;
    if (!el || typeof ResizeObserver === "undefined") return;
    const ro = new ResizeObserver((entries) => {
      const r = entries[0]?.contentRect;
      if (r) setPanel({ w: r.width, h: r.height });
    });
    ro.observe(el);
    return () => ro.disconnect();
  }, []);

  // Render size follows the panel (device pixels), debounced so a window drag sends one.
  const sent = useRef("");
  useEffect(() => {
    if (!panel.w || !panel.h) return;
    const dpr = window.devicePixelRatio || 1;
    const size = fitPreview(panel.w * dpr, panel.h * dpr, ratio, RENDER_MAX.w, RENDER_MAX.h);
    const key = `${size.w}x${size.h}`;
    if (key === sent.current) return;
    const id = window.setTimeout(() => {
      sent.current = key;
      editorResize(size.w, size.h).catch(() => undefined);
    }, RESIZE_DEBOUNCE_MS);
    return () => window.clearTimeout(id);
  }, [panel, ratio]);

  const playingRef = useRef(playing);
  useEffect(() => {
    playingRef.current = playing;
  }, [playing]);
  // Shared across effect runs: toggling `active` off→on while a request is pending must not
  // start a second one.
  const inflight = useRef(false);
  const gen = useRef(0);
  useEffect(() => {
    if (!active) return;
    // A restarted helper counts generations from 0 again.
    gen.current = 0;
    let dead = false;
    let raf = 0;
    let timer = 0;
    const schedule = () => {
      if (dead) return;
      if (playingRef.current) {
        raf = requestAnimationFrame(loop);
      } else {
        timer = window.setTimeout(loop, 120);
      }
    };
    const loop = () => {
      raf = 0;
      timer = 0;
      if (dead) return;
      if (!inflight.current && document.visibilityState === "visible") {
        inflight.current = true;
        editorFrame(gen.current)
          .then(async (f) => {
            if (f && !dead && canvas.current) {
              gen.current = f.gen;
              await draw(canvas.current, f);
            }
          })
          .catch(() => undefined)
          .finally(() => {
            inflight.current = false;
          });
      }
      schedule();
    };
    raf = requestAnimationFrame(loop);
    return () => {
      dead = true;
      cancelAnimationFrame(raf);
      window.clearTimeout(timer);
    };
  }, [active]);

  const disp = fitPreview(panel.w, panel.h, ratio, Infinity, Infinity);
  return (
    <div ref={box} className="relative flex min-h-0 flex-1 items-center justify-center overflow-hidden bg-black/90">
      <div className="relative" style={{ width: disp.w, height: disp.h }}>
        <canvas
          ref={canvas}
          className={"h-full w-full bg-black " + (dim ? "opacity-40 grayscale" : "")}
          data-testid="ed-canvas"
        />
        {overlay}
      </div>
      {children}
    </div>
  );
}
