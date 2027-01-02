import { useVirtualizer } from "@tanstack/react-virtual";
import { Suspense, lazy, memo, useEffect, useLayoutEffect, useMemo, useRef, useState, type CSSProperties } from "react";
import { listen } from "@tauri-apps/api/event";
import { Palette, Pin, Trash2 } from "lucide-react";
import { HistoryItem } from "./HistoryItem";
import { computeLineage, railGutterPx } from "../lib/lineage";
import { isCustomCommandEntry, type ListEntry } from "../lib/types";
import { tn, useT } from "../lib/i18n";

// Loaded on first open — it was 7.5 KB of the start-up bundle for a dialog
// most sessions never show (see scripts/check-bundle.mjs).
const ColorPickerModal = lazy(() =>
  import("./ColorPickerModal").then((m) => ({ default: m.ColorPickerModal })),
);

interface Props {
  entries: ListEntry[];
  selectedIndex: number;
  onSelect: (i: number) => void;
  onActivate: (i: number) => void;
  /** Save-as-note handler: invoked on the bookmark icon for a clipboard entry. */
  onSaveAsNote?: (i: number) => void;
  /** Delete handler: invoked on the trash icon for a clipboard entry. */
  onDeleteClip?: (i: number) => void;
  /** Pin/unpin handler: invoked on the pin icon for a clipboard entry. */
  onTogglePin?: (i: number, pinned: boolean) => void;
  /** Clear-all-history handler: invoked from the toolbar button at the top. */
  onClearAll?: () => void;
  /** Draw the lineage rails connecting a derived copy to its source
   *  (v0.93.1). Off = the list renders exactly as before. */
  lineageHighlight?: boolean;
  /** Pinned-only filter (v0.94.0): when true the list shows only pinned clips;
   *  the toolbar toggle reflects/flips it. */
  pinnedOnly?: boolean;
  /** Total number of pinned clips (query-independent) — drives the toggle badge. */
  pinnedCount?: number;
  /** Flip the pinned-only filter. */
  onTogglePinnedOnly?: () => void;
  /** Key-repeat guard (animation layer, Etappe 2): true while an arrow key
   *  is auto-repeating — the selection indicator snaps instead of gliding,
   *  otherwise it lags visibly behind fast navigation. */
  navInstant?: boolean;
}

const ROW_HEIGHT = 36;

interface RowHandlers {
  click: () => void;
  doubleClick: () => void;
  saveAsNote: () => void;
  togglePin: (pinned: boolean) => void;
  del: () => void;
}

export const HistoryList = memo(function HistoryList({
  entries,
  selectedIndex,
  onSelect,
  onActivate,
  onSaveAsNote,
  onDeleteClip,
  onTogglePin,
  onClearAll,
  lineageHighlight = true,
  pinnedOnly = false,
  pinnedCount = 0,
  onTogglePinnedOnly,
  navInstant = false,
}: Props) {
  const t = useT();
  const parentRef = useRef<HTMLDivElement>(null);

  // Selection indicator (animation layer, Etappe 2): ONE absolutely
  // positioned element behind the rows glides to the selected index — the
  // rows themselves carry no transition (virtualised, recycled per
  // keystroke; a per-row transition would ghost between unrelated entries
  // and recalc styles across every visible row). React only writes the
  // custom properties; CSS animates the translate.
  //
  // The glide is suppressed (duration 0) in two cases:
  //  – key-repeat (`navInstant`) — a held arrow would leave it lagging;
  //  – the LIST itself changed this render (typing re-ranks + resets the
  //    selection to 0): re-sorting the list is explicitly not animated, so
  //    the indicator must not glide over reshuffled rows either. Detected
  //    by entries identity; the ref is only READ during render and updated
  //    in an effect (react-hooks/refs).
  // Stable per-row handlers + style (2026-09-26). `HistoryItem` is `memo`,
  // but every render handed each row FRESH closures and a fresh `style`
  // object, so the memo never skipped: each arrow press re-rendered all
  // ~20–30 visible rows. Handlers now read the LATEST parent callbacks via a
  // ref (updated in a layout effect, before any user event can fire) and are
  // cached per index; the style object is cached per (offset, size). An arrow
  // press re-renders just the two rows whose `selected` flipped.
  const latest = useRef({ onSelect, onActivate, onSaveAsNote, onDeleteClip, onTogglePin });
  useLayoutEffect(() => {
    latest.current = { onSelect, onActivate, onSaveAsNote, onDeleteClip, onTogglePin };
  });
  const rowHandlers = useMemo(() => new Map<number, RowHandlers>(), []);
  const rowStyles = useMemo(() => new Map<string, CSSProperties>(), []);
  const handlersFor = (i: number): RowHandlers => {
    let h = rowHandlers.get(i);
    if (!h) {
      h = {
        click: () => latest.current.onSelect(i),
        doubleClick: () => latest.current.onActivate(i),
        saveAsNote: () => latest.current.onSaveAsNote?.(i),
        togglePin: (pinned: boolean) => latest.current.onTogglePin?.(i, pinned),
        del: () => latest.current.onDeleteClip?.(i),
      };
      rowHandlers.set(i, h);
    }
    return h;
  };
  const styleFor = (start: number, size: number): CSSProperties => {
    const k = `${start}|${size}`;
    let st = rowStyles.get(k);
    if (!st) {
      if (rowStyles.size > 4000) rowStyles.clear();
      st = {
        position: "absolute",
        top: 0,
        left: 0,
        width: "100%",
        height: size,
        transform: `translateY(${start}px)`,
      };
      rowStyles.set(k, st);
    }
    return st;
  };

  const prevEntriesRef = useRef(entries);
  const listChanged = prevEntriesRef.current !== entries;
  useEffect(() => {
    prevEntriesRef.current = entries;
  });
  const indicatorInstant = navInstant || listChanged;
  const selectedEntry =
    selectedIndex >= 0 && selectedIndex < entries.length ? entries[selectedIndex] : null;
  const [pickerOpen, setPickerOpen] = useState(false);
  // Mount the (lazy) dialog on first open and keep it mounted afterwards, so
  // it behaves exactly as before (it resets itself on close).
  const [pickerEverOpened, setPickerEverOpened] = useState(false);
  if (pickerOpen && !pickerEverOpened) setPickerEverOpened(true);
  const [confirmClear, setConfirmClear] = useState(false);

  // Lineage rails, computed over the WHOLE list (not just the visible window)
  // so a lane's span is right no matter where the user has scrolled. Non-clip
  // rows go in as `null` to keep positions aligned with the rendered rows.
  const freshRails = useMemo(() => {
    if (!lineageHighlight) return null;
    return computeLineage(entries.map((e) => (e.kind === "clip" ? e.data : null)));
  }, [entries, lineageHighlight]);
  // `entries` is a new array on every keystroke, so the rails are recomputed
  // each time — but usually to the same result. Keep the previous map (and
  // with it each row's rail array) while structurally equal, avoiding
  // `JSON.stringify` allocations on every keystroke.
  const stableRailsRef = useRef<typeof freshRails>(null);
  const rails = useMemo(() => {
    const prev = stableRailsRef.current;
    if (prev === freshRails) return prev;
    if (prev && freshRails && prev.size === freshRails.size) {
      let equal = true;
      for (const [k, v] of freshRails) {
        const pv = prev.get(k);
        if (!pv || pv.length !== v.length) {
          equal = false;
          break;
        }
        for (let i = 0; i < v.length; i++) {
          const a = pv[i];
          const b = v[i];
          if (a.lane !== b.lane || a.color !== b.color || a.node !== b.node) {
            equal = false;
            break;
          }
        }
        if (!equal) break;
      }
      if (equal) return prev;
    }
    stableRailsRef.current = freshRails;
    return freshRails;
  }, [freshRails]);

  // One uniform gutter for the whole list so rows never jitter as lanes come
  // and go while scrolling. Capped so a pathological number of concurrent
  // lineages can't eat the row.
  const railGutter = useMemo(() => railGutterPx(rails), [rails]);

  const virtualizer = useVirtualizer({
    count: entries.length,
    getScrollElement: () => parentRef.current,
    estimateSize: () => ROW_HEIGHT,
    overscan: 8,
  });

  useEffect(() => {
    if (selectedIndex >= 0 && selectedIndex < entries.length) {
      virtualizer.scrollToIndex(selectedIndex, { align: "auto" });
    }
  }, [selectedIndex, virtualizer, entries.length]);

  // When the popup is dismissed (focus loss → hide_popup, or any other
  // path that closes the popup window), tear the modal down so re-opening
  // the popup shows the default History view, not whatever modal happened
  // to be up at hide-time. Note: the screen eyedropper hides the popup
  // via `w.hide()` *directly* — not through `hide_popup` — so it does
  // NOT emit `popup-hidden`, and the modal correctly stays open across
  // a sample.
  useEffect(() => {
    let cancelled = false;
    let unlisten: (() => void) | null = null;
    void listen("popup-hidden", () => setPickerOpen(false)).then((u) => {
      if (cancelled) u();
      else unlisten = u;
    });
    return () => {
      cancelled = true;
      if (unlisten) unlisten();
    };
  }, []);

  // Number of clipboard entries (the toolbar's "Clear all" only refers to
  // those — snippets and calc rows are virtual and aren't deleted by it).
  const clipCount = useMemo(
    () => entries.reduce((n, e) => (e.kind === "clip" ? n + 1 : n), 0),
    [entries],
  );

  return (
    <div className="flex h-full flex-col">
      {/* Toolbar always rendered — the color picker is always available;
          the Clear All / count controls are conditional within. */}
      <div className="flex shrink-0 items-center justify-between border-b border-[var(--color-border)] whitespace-nowrap px-3 py-1 text-[11px] text-[var(--color-muted)]">
          <div className="flex items-center gap-1">
            {onTogglePinnedOnly && (
              <button
                onClick={onTogglePinnedOnly}
                aria-pressed={pinnedOnly}
                className={
                  "flex items-center gap-1 rounded px-2 py-0.5 " +
                  (pinnedOnly
                    ? "bg-[var(--color-accent)]/15 text-[var(--color-accent)]"
                    : "hover:bg-[var(--color-surface)] hover:text-[var(--color-accent)]")
                }
                title={
                  pinnedOnly
                    ? t("history.show_all")
                    : t("history.show_pinned")
                }
              >
                <Pin size={11} className={pinnedOnly ? "fill-current" : ""} />
                {pinnedOnly
                  ? t("history.n_pinned", { n: clipCount })
                  : pinnedCount > 0
                    ? t("history.pinned_count", { n: pinnedCount })
                    : t("history.pinned")}
              </button>
            )}
            {!pinnedOnly && (
              <span className="pl-1">
                {tn("history.clips", clipCount)}
              </span>
            )}
          </div>
          <div className="flex items-center gap-1">
            <button
              onClick={() => setPickerOpen(true)}
              className="flex items-center gap-1 rounded px-2 py-0.5 hover:bg-[var(--color-surface)] hover:text-[var(--color-accent)]"
              title={t("history.color_picker_title")}
            >
              <Palette size={11} />
              {t("history.color_picker")}
            </button>
            {onClearAll && clipCount > 0 && (
              confirmClear ? (
                <div className="flex items-center gap-1">
                  <span className="text-[11px] text-red-400">{tn("history.delete_confirm", clipCount)}</span>
                  <button
                    onClick={() => { onClearAll(); setConfirmClear(false); }}
                    className="rounded px-2 py-0.5 text-[11px] text-red-400 hover:bg-red-400/10"
                  >
                    {t("common.yes")}
                  </button>
                  <button
                    onClick={() => setConfirmClear(false)}
                    className="rounded px-2 py-0.5 text-[11px] text-[var(--color-muted)] hover:bg-[var(--color-surface)]"
                  >
                    {t("common.cancel")}
                  </button>
                </div>
              ) : (
                <button
                  onClick={() => setConfirmClear(true)}
                  className="flex items-center gap-1 rounded px-2 py-0.5 hover:bg-[var(--color-surface)] hover:text-red-400"
                  title={t("history.clear_all_title")}
                >
                  <Trash2 size={11} />
                  {t("history.clear_all")}
                </button>
              )
            )}
          </div>
        </div>

      {entries.length === 0 ? (
        <div className="flex flex-1 items-center justify-center text-[13px] text-[var(--color-muted)]">
          <span className="md3-empty-float">
            {pinnedOnly ? t("history.no_pinned") : t("history.no_matches")}
          </span>
        </div>
      ) : (
        <div ref={parentRef} className="relative flex-1 overflow-auto">
          {selectedEntry && (
            <div
              aria-hidden
              data-testid="selection-indicator"
              // Sibling BEFORE [data-vlist], not a child: the open cascade's
              // nth-child stagger indexes [data-vlist] children, and the
              // rows (positioned, later in the DOM) must paint above the
              // fill. As an absolute child of the scroll container it
              // scrolls with the content.
              className={
                "pointer-events-none absolute inset-x-0 top-0 h-(--row-h) translate-y-(--indicator-y) " +
                (isCustomCommandEntry(selectedEntry)
                  ? "bg-[var(--color-command)] "
                  : "bg-[var(--color-accent)] ") +
                "transition-transform ease-sharp motion-reduce:duration-0 " +
                (indicatorInstant ? "duration-0" : "duration-(--duration-fast)")
              }
              style={
                {
                  "--row-h": `${ROW_HEIGHT}px`,
                  "--indicator-y": `${selectedIndex * ROW_HEIGHT}px`,
                } as CSSProperties
              }
            />
          )}
          <div
            id="ir-history-listbox"
            role="listbox"
            data-vlist
            style={{
              height: virtualizer.getTotalSize(),
              width: "100%",
              position: "relative",
            }}
          >
            {virtualizer.getVirtualItems().map((virtualRow) => {
              const entry = entries[virtualRow.index];
              const key =
                entry.kind === "snippet"
                  ? `s-${entry.data.id}`
                  : entry.kind === "calc"
                    ? // Stable across keystrokes (no expression in the key): the row
                      // updates in place as you type, so its command-style entrance
                      // + icon-pop fire once when the result appears, not per key.
                      `calc`
                    : entry.kind === "color"
                      ? `color-${entry.data.hex}`
                      : entry.kind === "command"
                        ? // Stable across keystrokes (no `rawInput`): typing an
                          // argument updates the row in place instead of
                          // remounting it, so its entrance/icon-pop animations
                          // fire once when the command appears, not per key.
                          `cmd-${entry.data.commandKind}`
                        : entry.kind === "command-suggestion"
                          ? `sug-${entry.data.keyword}`
                          : entry.kind === "arg-suggestion"
                          ? `arg-${entry.data.completion}`
                          : entry.kind === "kill-target"
                            ? `kill-${entry.data.pid}`
                            : entry.kind === "opener"
                              ? `opener-${entry.data.text.slice(0, 24)}`
                              : entry.kind === "finder-file"
                                ? `finder-${entry.data.path}`
                                : entry.kind === "bruno"
                                  ? `bruno-${entry.data.yearlyGross}-${entry.data.period}`
                                  : entry.kind === "app"
                                    ? `app-${entry.data.path}`
                                    : entry.kind === "typed-text"
                                    ? `typed-text`
                                    : entry.kind === "pwgen"
                                      ? `pwgen-${entry.data.length}-${entry.data.mode}`
                                      : entry.kind === "bpm"
                                        ? `bpm-trigger`
                                        : entry.kind === "equalizer"
                                        ? `equalizer-trigger`
                                        : entry.kind === "totp-manage"
                                          ? `totp-manage`
                                          : entry.kind === "totp"
                                            ? `totp-${entry.data.id}`
                                            : entry.kind === "meme"
                                              ? `meme-${entry.data.path}`
                                              : entry.kind === "social"
                                                ? `social`
                                                : entry.kind === "figlet-font"
                                                  ? `fig-${entry.data.name}`
                                                  : entry.kind === "help"
                                                    ? `help-${entry.data.command}`
                                                    : entry.kind === "settings-section"
                                                      ? `set-${entry.data.id}`
                                                      : entry.kind === "clown"
                                                        ? `clown-${entry.data.key}`
                                                      : entry.kind === "xhype"
                                                        ? "xhype"
                                                      : entry.kind === "repo-url"
                                                        ? `repo-${entry.data.owner}/${entry.data.repo}`
                                                      : entry.kind === "automation-run"
                                                        ? `autorun-${entry.data.automation.id}`
                                                        : `c-${entry.data.id}`;
              return (
                <HistoryItem
                  rails={
                    entry.kind === "clip" ? rails?.get(entry.data.id) : undefined
                  }
                  railGutter={railGutter}
                  key={key}
                  entry={entry}
                  selected={virtualRow.index === selectedIndex}
                  onClick={handlersFor(virtualRow.index).click}
                  onDoubleClick={handlersFor(virtualRow.index).doubleClick}
                  onSaveAsNote={
                    onSaveAsNote ? handlersFor(virtualRow.index).saveAsNote : undefined
                  }
                  onTogglePin={
                    onTogglePin ? handlersFor(virtualRow.index).togglePin : undefined
                  }
                  onDelete={onDeleteClip ? handlersFor(virtualRow.index).del : undefined}
                  style={styleFor(virtualRow.start, virtualRow.size)}
                />
              );
            })}
          </div>
        </div>
      )}

      {pickerEverOpened && (
        <Suspense fallback={null}>
          <ColorPickerModal open={pickerOpen} onClose={() => setPickerOpen(false)} />
        </Suspense>
      )}
    </div>
  );
});
