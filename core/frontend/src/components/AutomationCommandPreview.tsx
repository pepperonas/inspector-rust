import {
  useCallback,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
  type PointerEvent as ReactPointerEvent,
  type ReactNode,
} from "react";
import {
  AppWindow,
  ClipboardPaste,
  GripVertical,
  Keyboard,
  MousePointerClick,
  Move,
  Pencil,
  Timer,
  Undo2,
  Workflow,
  Zap,
} from "lucide-react";
import {
  automationSave,
  automationSummary,
  reorderSteps,
  setPendingSave,
  stepSummary,
  type Automation,
  type Step,
  type StepKind,
} from "../lib/automation";
import { renderText, usesText } from "../lib/automation-keyword";
import { keyOrigin } from "../lib/panel-keys";
import { useT } from "../lib/i18n";

/** The steps as they will run: `{text}` filled in, a copy of each step. */
export function renderedSteps(a: Automation, text: string): Step[] {
  return a.steps.map((s) => renderStep(s, text));
}

function renderStep(s: Step, text: string): Step {
  return s.type === "paste" ? { ...s, text: renderText(s.text, text) } : s;
}

/** Pause between the last move and the save — a run of ⌥↓ presses saves once. */
export const SAVE_DELAY_MS = 300;
/** Pointer this close to the list's top/bottom edge scrolls it while dragging. */
const EDGE_PX = 28;
const SCROLL_STEP_PX = 10;

const STEP_ICON: Record<StepKind, typeof Move> = {
  activate_app: AppWindow,
  click_at: MousePointerClick,
  move_to: Move,
  paste: ClipboardPaste,
  key: Keyboard,
  wait: Timer,
  action: Zap,
};

/** A step plus a key that travels with it, so a moved row keeps its DOM node. */
interface Item {
  key: number;
  step: Step;
}

interface Drag {
  pointerId: number;
  from: number;
  to: number;
  dy: number;
  /** Placeholder line, px from the top of the list content. */
  line: number | null;
}

type SaveState = "idle" | "pending" | "saving" | "saved";

/** The rendered rows by item key (looked up, not kept: the DOM is the truth). */
function rowsOf(list: HTMLElement | null): Map<number, HTMLElement> {
  const rows = new Map<number, HTMLElement>();
  if (!list) return rows;
  for (const el of list.querySelectorAll<HTMLElement>("[data-key]")) rows.set(Number(el.dataset.key), el);
  return rows;
}

function itemsOf(steps: Step[]): Item[] {
  return steps.map((step, key) => ({ key, step }));
}

function stepsSig(a: Automation): string {
  return `${a.id}\u0000${JSON.stringify(a.steps)}`;
}

/**
 * Preview of an automation started by its own keyword (`wa hello world`) or
 * named with `auto <name>`: what it is, the text that will be pasted, and its
 * steps with the typed text filled in. The order can be changed right here —
 * drag a row by its handle or press ⌥↑/⌥↓ — and is saved once per move.
 * Lazy — only loads when such a row is selected.
 */
export function AutomationCommandPreview({
  automation,
  text,
  onOpenEditor,
}: {
  automation: Automation;
  text: string;
  /** "Open in the editor": the automation as shown (new order included). */
  onOpenEditor?: (a: Automation) => void;
}) {
  const t = useT();
  const needsText = usesText(automation);
  const missing = needsText && !text;

  const [items, setItems] = useState<Item[]>(() => itemsOf(automation.steps));
  const [synced, setSynced] = useState(() => stepsSig(automation));
  // True from a move until its save has landed: the stored list is older than
  // what is on screen, so a refreshed prop must not undo the move.
  const [dirty, setDirty] = useState(false);
  const [prev, setPrev] = useState<Item[] | null>(null);
  const [sel, setSel] = useState(0);
  const [drag, setDrag] = useState<Drag | null>(null);
  const [save, setSave] = useState<SaveState>("idle");
  const [error, setError] = useState<string | null>(null);

  // Adopt the stored order when it changed outside (another automation, an
  // edit in the editor) — never over an unsaved move.
  const sig = stepsSig(automation);
  if (sig !== synced && !dirty) {
    setSynced(sig);
    // Our own save coming back: same steps, keep the rows and the undo.
    const same = JSON.stringify(items.map((i) => i.step)) === JSON.stringify(automation.steps);
    if (!same) {
      setItems(itemsOf(automation.steps));
      setPrev(null);
      setSel(0);
      setDrag(null);
    }
  }

  const rootRef = useRef<HTMLDivElement>(null);
  const listRef = useRef<HTMLOListElement>(null);
  const flipFrom = useRef<Map<number, number> | null>(null);
  const timer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const latest = useRef({ automation, items });
  const dragRef = useRef<{ pointerId: number; from: number; to: number; startY: number; startScroll: number } | null>(null);

  useEffect(() => {
    latest.current = { automation, items };
  });

  const writeNow = useCallback((next: Item[]): Promise<unknown> => {
    const a = latest.current.automation;
    setSave("saving");
    return automationSave({ ...a, steps: next.map((i) => i.step) })
      .then((v) => {
        setPendingSave(a.id, null);
        setSave("saved");
        setError(null);
        setDirty(false);
        return v;
      })
      .catch((e) => {
        setPendingSave(a.id, null);
        setSave("idle");
        setError(String(e));
        // Show what is really stored again: the next render adopts the prop.
        setDirty(false);
        setSynced("");
        throw e;
      });
  }, []);

  const schedule = useCallback(
    (next: Item[]) => {
      const id = latest.current.automation.id;
      if (timer.current) clearTimeout(timer.current);
      const flush = () => {
        if (timer.current) clearTimeout(timer.current);
        timer.current = null;
        return writeNow(next);
      };
      setPendingSave(id, flush);
      setSave("pending");
      timer.current = setTimeout(() => {
        timer.current = null;
        setPendingSave(id, null);
        writeNow(next).catch(() => {});
      }, SAVE_DELAY_MS);
    },
    [writeNow],
  );

  // Leaving the preview (another row, popup closed) writes a pending move now.
  useEffect(
    () => () => {
      if (!timer.current) return;
      clearTimeout(timer.current);
      timer.current = null;
      const { automation: a, items: now } = latest.current;
      setPendingSave(a.id, null);
      automationSave({ ...a, steps: now.map((i) => i.step) }).catch(() => {});
    },
    [],
  );

  /** Remember where every row is now, so the next layout can glide from there. */
  const captureRows = () => {
    const tops = new Map<number, number>();
    for (const [key, el] of rowsOf(listRef.current)) tops.set(key, el.getBoundingClientRect().top);
    flipFrom.current = tops;
  };

  const commit = useCallback(
    (next: Item[], undo: Item[] | null) => {
      captureRows();
      setItems(next);
      setPrev(undo);
      setDirty(true);
      setError(null);
      schedule(next);
    },
    [schedule],
  );

  const move = useCallback(
    (from: number, to: number) => {
      const cur = latest.current.items;
      const next = reorderSteps(cur, from, to);
      if (next === cur) return;
      commit(next, cur);
      setSel(to);
    },
    [commit],
  );

  const undo = useCallback(() => {
    if (!prev) return;
    const movedKey = latest.current.items[sel]?.key;
    commit(prev, null);
    const at = prev.findIndex((i) => i.key === movedKey);
    if (at >= 0) setSel(at);
  }, [prev, sel, commit]);

  // FLIP: rows that changed place glide from where they were (transform only).
  useLayoutEffect(() => {
    const from = flipFrom.current;
    flipFrom.current = null;
    if (!from) return;
    for (const [key, el] of rowsOf(listRef.current)) {
      const was = from.get(key);
      if (was === undefined) continue;
      const delta = was - el.getBoundingClientRect().top;
      if (!delta) continue;
      el.style.transition = "none";
      el.style.transform = `translateY(${delta}px)`;
      void el.getBoundingClientRect();
      el.style.transition = "transform var(--duration-fast) var(--ease-sharp)";
      el.style.transform = "";
    }
  }, [items]);

  // Keys. The search field keeps the focus: ⌥↑/⌥↓ and ⌘Z are chords and
  // can't be typing, so they work from there; plain ↑/↓ belong to the result
  // list unless the preview itself has the focus (Tab).
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.defaultPrevented || e.isComposing || dragRef.current) return;
      const origin = keyOrigin(e.target);
      const inside = !!rootRef.current && e.target instanceof Node && rootRef.current.contains(e.target);
      const reach = origin === "search" || inside;
      if (!reach || origin === "field") return;
      const arrow = e.key === "ArrowUp" ? -1 : e.key === "ArrowDown" ? 1 : 0;
      const n = latest.current.items.length;
      if (arrow && e.altKey && !e.metaKey && !e.ctrlKey) {
        e.preventDefault();
        const to = sel + arrow;
        if (to >= 0 && to < n) move(sel, to);
      } else if (arrow && inside && !e.altKey && !e.metaKey && !e.ctrlKey && !e.shiftKey) {
        e.preventDefault();
        setSel((s) => Math.min(Math.max(s + arrow, 0), Math.max(n - 1, 0)));
      } else if ((e.metaKey || e.ctrlKey) && !e.altKey && !e.shiftKey && e.key.toLowerCase() === "z" && prev) {
        e.preventDefault();
        undo();
      }
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [sel, prev, move, undo]);

  // Dragging by the handle. Pointer events, not HTML5 drag and drop (a Tauri
  // file drop would swallow element drags); the move/up listeners sit on the
  // WINDOW, because a row that changes place in the DOM loses pointer capture.
  const onHandleDown = (i: number, e: ReactPointerEvent<HTMLElement>) => {
    if (e.button !== 0 || dragRef.current) return;
    e.preventDefault();
    try {
      e.currentTarget.setPointerCapture(e.pointerId);
    } catch {
      /* the window listeners carry the drag anyway */
    }
    const list = listRef.current;
    const d = { pointerId: e.pointerId, from: i, to: i, startY: e.clientY, startScroll: list?.scrollTop ?? 0 };
    dragRef.current = d;
    setSel(i);
    setDrag({ pointerId: e.pointerId, from: i, to: i, dy: 0, line: null });

    const onMove = (ev: PointerEvent) => {
      const cur = dragRef.current;
      if (!cur || ev.pointerId !== cur.pointerId) return;
      const el = listRef.current;
      if (el) {
        const box = el.getBoundingClientRect();
        if (ev.clientY < box.top + EDGE_PX) el.scrollTop -= SCROLL_STEP_PX;
        else if (ev.clientY > box.bottom - EDGE_PX) el.scrollTop += SCROLL_STEP_PX;
      }
      const rows = rowsOf(el);
      const others = latest.current.items
        .filter((_, k) => k !== cur.from)
        .map((it) => rows.get(it.key)?.getBoundingClientRect())
        .filter((r): r is DOMRect => !!r);
      let to = 0;
      for (const r of others) if (r.top + r.height / 2 < ev.clientY) to++;
      cur.to = to;
      let line: number | null = null;
      if (el && others.length) {
        const box = el.getBoundingClientRect();
        const y = to === 0 ? others[0].top : others[to - 1].bottom;
        line = y - box.top + el.scrollTop;
      }
      const dy = ev.clientY - cur.startY + ((el?.scrollTop ?? 0) - cur.startScroll);
      setDrag({ pointerId: cur.pointerId, from: cur.from, to, dy, line });
    };
    const onEnd = (ev: PointerEvent) => {
      const cur = dragRef.current;
      if (!cur || ev.pointerId !== cur.pointerId) return;
      window.removeEventListener("pointermove", onMove);
      window.removeEventListener("pointerup", onEnd);
      window.removeEventListener("pointercancel", onEnd);
      dragRef.current = null;
      setDrag(null);
      if (ev.type === "pointerup" && cur.to !== cur.from) move(cur.from, cur.to);
    };
    window.addEventListener("pointermove", onMove);
    window.addEventListener("pointerup", onEnd);
    window.addEventListener("pointercancel", onEnd);
  };

  const shown = items.map((it) => ({ ...it, step: renderStep(it.step, text) }));
  const reorderable = items.length > 1;

  let status: ReactNode = null;
  if (error) {
    status = (
      <span className="text-red-400" role="alert" data-testid="automation-save-error">
        {t("auto.preview.save_failed", { error })}
      </span>
    );
  } else if (save === "pending" || save === "saving") {
    status = <span data-testid="automation-save-state">{t("auto.preview.saving")}</span>;
  } else if (save === "saved") {
    status = <span data-testid="automation-save-state">{t("auto.preview.saved")}</span>;
  }

  return (
    <div ref={rootRef} className="flex h-full flex-col gap-3 overflow-hidden p-4" data-testid="automation-command-preview">
      <div className="flex items-center gap-2 text-[11px] uppercase tracking-wide text-[var(--color-muted)]">
        <Workflow size={12} className="text-rose-500" />
        <span>{t("auto.preview.title")}</span>
        {automation.keyword && <span className="font-mono normal-case text-rose-500">{automation.keyword}</span>}
      </div>
      <div>
        <p className="text-[15px] font-medium">{automation.name}</p>
        <p className="text-[11px] text-[var(--color-muted)]">{automationSummary(automation)}</p>
      </div>
      <div className="rounded-md border border-[var(--color-border)] p-2">
        <div className="mb-1 text-[10px] uppercase tracking-wide text-[var(--color-muted)]">{t("auto.preview.text")}</div>
        {missing ? (
          <p className="text-[12px] text-amber-500" data-testid="automation-needs-text">
            {t("auto.preview.needs_text", { kw: automation.keyword ?? "" })}
          </p>
        ) : needsText ? (
          <p className="whitespace-pre-wrap break-words text-[13px]" data-testid="automation-text">{text}</p>
        ) : (
          <p className="text-[12px] text-[var(--color-muted)]">{t("auto.preview.fixed")}</p>
        )}
      </div>
      <ol
        ref={listRef}
        tabIndex={0}
        aria-label={t("auto.preview.steps")}
        className="relative min-h-0 flex-1 space-y-1 overflow-y-auto rounded text-[12px] outline-none focus-visible:ring-1 focus-visible:ring-[var(--color-accent)]"
        data-testid="automation-steps"
      >
        {shown.map((it, i) => {
          const Icon = STEP_ICON[it.step.type] ?? Zap;
          const dragging = drag?.from === i;
          return (
            <li
              key={it.key}
              data-key={it.key}
              data-testid={`automation-step-${i}`}
              data-selected={i === sel || undefined}
              onClick={() => setSel(i)}
              className={`relative flex items-center gap-2 rounded px-1 py-0.5 ${
                i === sel ? "bg-[var(--color-surface)]" : ""
              } ${dragging ? "z-10 opacity-90 shadow-lg" : ""}`}
              style={dragging ? { transform: `translateY(${drag?.dy ?? 0}px)` } : undefined}
            >
              {reorderable && (
                <button
                  type="button"
                  tabIndex={-1}
                  data-testid={`automation-step-handle-${i}`}
                  aria-label={t("auto.preview.drag")}
                  title={t("auto.preview.drag")}
                  onPointerDown={(e) => onHandleDown(i, e)}
                  className="shrink-0 cursor-grab touch-none text-[var(--color-muted)] hover:text-[var(--color-fg)] active:cursor-grabbing"
                >
                  <GripVertical size={12} />
                </button>
              )}
              <span className="w-4 shrink-0 text-right text-[10px] text-[var(--color-muted)]">{i + 1}</span>
              <Icon size={12} className="shrink-0 text-[var(--color-muted)]" />
              <span className="min-w-0 flex-1 truncate">{stepSummary(it.step)}</span>
            </li>
          );
        })}
        {drag && drag.line !== null && drag.to !== drag.from && (
          <div
            aria-hidden
            data-testid="automation-drop-line"
            className="pointer-events-none absolute inset-x-1 h-0.5 rounded bg-[var(--color-accent)]"
            style={{ top: drag.line - 1 }}
          />
        )}
      </ol>
      <div className="flex flex-wrap items-center gap-2 text-[11px] text-[var(--color-muted)]">
        <span className="min-w-0 flex-1">{reorderable ? t("auto.preview.reorder_hint") : t("auto.preview.enter")}</span>
        {status}
        {prev && (
          <button
            type="button"
            data-testid="automation-undo"
            onClick={undo}
            className="flex items-center gap-1 rounded px-1.5 py-0.5 hover:bg-[var(--color-surface)]"
          >
            <Undo2 size={11} /> {t("auto.preview.undo")}
          </button>
        )}
        {onOpenEditor && (
          <button
            type="button"
            data-testid="automation-open-editor"
            onClick={() => onOpenEditor({ ...automation, steps: items.map((i) => i.step) })}
            className="flex items-center gap-1 rounded px-1.5 py-0.5 hover:bg-[var(--color-surface)]"
          >
            <Pencil size={11} /> {t("auto.preview.edit")}
          </button>
        )}
      </div>
      {reorderable && <p className="-mt-2 text-[11px] text-[var(--color-muted)]">{t("auto.preview.enter")}</p>}
    </div>
  );
}
