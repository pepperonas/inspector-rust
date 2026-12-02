import { useCallback, useEffect, useMemo, useRef, useState, type PointerEvent } from "react";
import {
  ChevronDown,
  ChevronUp,
  GripVertical,
  Lightbulb,
  Loader2,
  Power,
  RefreshCw,
  Wifi,
} from "lucide-react";
import { HueBeatSync } from "./HueBeatSync";
import {
  applyLampOrder,
  loadLampOrder,
  moveLamp,
  saveLampOrder,
} from "../lib/hue-order";
import {
  HUE_LINK_BUTTON,
  hueDiscover,
  hueForget,
  hueListLights,
  huePair,
  hueSetAll,
  hueSetBridgeIp,
  hueSetLight,
  hueStatus,
  type HueLight,
  type HueStatus,
} from "../lib/ipc";
import { t, useT } from "../lib/i18n";

/**
 * In-popup Philips Hue control, rendered in the **right preview column** (same
 * pattern as `brightness` / `sound`). Entered by pressing Enter on the `hue`
 * command row.
 *
 * Two states:
 *   1. **Not connected** → a connect card: discover the bridge (local SSDP) or
 *      type its IP, press the bridge's link button, Connect (pair).
 *   2. **Connected** → an "All lamps" master row (on/off · brightness · colour)
 *      followed by a row per lamp; colour-capable bulbs show 8 preset swatches.
 *
 * Keyboard model (when `focused` and connected):
 *   ↑ / ↓   select a row (row 0 = All lamps)
 *   ← / →   adjust the selected row's brightness (±5, debounced)
 *   Space   toggle the selected row on/off
 *   1 … 8   apply the matching colour preset (colour rows only)
 *   Enter   hand the arrow keys back to the left list (`onUnfocus`)
 *   Esc     leave hue mode (`onExit`)
 * Everything is also clickable (toggle pill, swatches, row select).
 */

const STEP = 10;

/** 8 colour presets shown as round swatches (the Rust side converts the hex to
 *  the bulb's xy colour space). First is a warm white for the "back to normal". */
const PRESETS: { readonly name: string; hex: string }[] = [
  { get name() { return t("hue.color.warm_white"); }, hex: "#FFCB8E" },
  { get name() { return t("hue.color.red"); }, hex: "#FF2D2D" },
  { get name() { return t("hue.color.orange"); }, hex: "#FF8A00" },
  { get name() { return t("hue.color.yellow"); }, hex: "#FFE000" },
  { get name() { return t("hue.color.green"); }, hex: "#3DDC5F" },
  { get name() { return t("hue.color.cyan"); }, hex: "#1FD0E0" },
  { get name() { return t("hue.color.blue"); }, hex: "#2E6BFF" },
  { get name() { return t("hue.color.magenta"); }, hex: "#FF2D9B" },
];

interface Row {
  /** Stable key: "all" or a lamp id. */
  key: string;
  name: string;
  on: boolean;
  brightness: number;
  dimmable: boolean;
  supports_color: boolean;
  reachable: boolean;
}

export function HuePanel({
  focused,
  onExit,
}: {
  focused: boolean;
  onExit: () => void;
}) {
  useT();
  const [status, setStatus] = useState<HueStatus | null>(null);
  const [lights, setLights] = useState<HueLight[] | null>(null);
  const [lampOrder, setLampOrder] = useState<string[]>(() => loadLampOrder());
  const [dragId, setDragId] = useState<string | null>(null);
  const dragIdRef = useRef<string | null>(null);
  const [sel, setSel] = useState(0);
  // Row DOM refs so Tab/↑↓ can keep the selected lamp centred in the scroll view.
  const rowRefs = useRef<(HTMLDivElement | null)[]>([]);
  useEffect(() => {
    if (dragIdRef.current !== null) return;
    rowRefs.current[sel]?.scrollIntoView({ block: "center", behavior: "smooth" });
  }, [sel]);

  // Local optimistic overrides so the UI reacts instantly. Keyed by row key.
  const [onMap, setOnMap] = useState<Record<string, boolean>>({});
  const [briMap, setBriMap] = useState<Record<string, number>>({});
  const briTimers = useRef<Record<string, number>>({});

  // Connect-flow state.
  const [ip, setIp] = useState("");
  const [busy, setBusy] = useState<null | "discover" | "pair" | "refresh">(null);
  const [connectMsg, setConnectMsg] = useState<string | null>(null);

  const loadLights = useCallback(async () => {
    const ls = await hueListLights();
    setLights(ls);
    setOnMap(Object.fromEntries(ls.map((l) => [l.id, l.on])));
    setBriMap(Object.fromEntries(ls.map((l) => [l.id, l.brightness])));
  }, []);

  const refreshStatus = useCallback(async () => {
    const st = await hueStatus().catch(() => null);
    setStatus(st);
    if (st?.bridge_ip) setIp((cur) => cur || st.bridge_ip!);
    if (st?.connected) {
      await loadLights().catch(() => setLights([]));
    }
    return st;
  }, [loadLights]);

  useEffect(() => {
    void refreshStatus();
  }, [refreshStatus]);

  // Clear pending brightness debounces on unmount.
  useEffect(() => {
    const pending = briTimers.current;
    return () => {
      for (const t of Object.values(pending)) window.clearTimeout(t);
    };
  }, []);

  // ── Ordered lamps & rows (All + each lamp) ────────────────────────────────
  const orderedLights = useMemo(
    () => (lights ? applyLampOrder(lights, lampOrder) : null),
    [lights, lampOrder],
  );
  const orderedLightsRef = useRef<HueLight[] | null>(null);
  useEffect(() => {
    orderedLightsRef.current = orderedLights;
  }, [orderedLights]);

  const reorderLamp = useCallback((fromIndex: number, toIndex: number) => {
    const current = orderedLightsRef.current;
    if (!current || fromIndex < 0 || fromIndex >= current.length) return;
    const clamped = Math.max(0, Math.min(current.length - 1, toIndex));
    if (clamped === fromIndex) return;
    const nextIds = moveLamp(
      current.map((l) => l.id),
      fromIndex,
      clamped,
    );
    setLampOrder(nextIds);
    saveLampOrder(nextIds);
    setSel(clamped + 1);
  }, []);

  const handleDragPointerMove = useCallback(
    (e: PointerEvent<HTMLButtonElement>, key: string) => {
      if (dragIdRef.current !== key) return;
      const current = orderedLightsRef.current;
      if (!current || current.length <= 1) return;
      const curIdx = current.findIndex((l) => l.id === key);
      if (curIdx < 0) return;

      let target = curIdx;
      for (let j = 0; j < current.length; j++) {
        const el = rowRefs.current[j + 1];
        if (!el) continue;
        const rect = el.getBoundingClientRect();
        const mid = rect.top + rect.height / 2;
        if (j < curIdx && e.clientY < mid) {
          target = j;
          break;
        }
        if (j > curIdx && e.clientY > mid) {
          target = j;
        }
      }
      if (target !== curIdx) {
        reorderLamp(curIdx, target);
      }
    },
    [reorderLamp],
  );

  const endDrag = useCallback((key: string) => {
    if (dragIdRef.current === key) {
      dragIdRef.current = null;
      setDragId(null);
    }
  }, []);

  const rows: Row[] = useMemo(() => {
    if (!orderedLights) return [];
    const anyOn = orderedLights.some((l) => onMap[l.id] ?? l.on);
    const dimmables = orderedLights.filter((l) => l.dimmable);
    const avgBri =
      dimmables.length > 0
        ? Math.round(
            dimmables.reduce((s, l) => s + (briMap[l.id] ?? l.brightness), 0) /
              dimmables.length,
          )
        : 100;
    const all: Row = {
      key: "all",
      name: t("hue.all_lamps"),
      on: onMap["all"] ?? anyOn,
      brightness: briMap["all"] ?? avgBri,
      dimmable: dimmables.length > 0,
      supports_color: orderedLights.some((l) => l.supports_color),
      reachable: true,
    };
    const lampRows: Row[] = orderedLights.map((l) => ({
      key: l.id,
      name: l.name,
      on: onMap[l.id] ?? l.on,
      brightness: briMap[l.id] ?? l.brightness,
      dimmable: l.dimmable,
      supports_color: l.supports_color,
      reachable: l.reachable,
    }));
    return [all, ...lampRows];
  }, [orderedLights, onMap, briMap]);

  // ── Mutators (optimistic + IPC) ───────────────────────────────────────────
  const applyOn = useCallback(
    (key: string, on: boolean) => {
      setOnMap((m) => ({ ...m, [key]: on }));
      const call = key === "all" ? hueSetAll(on, null, null) : hueSetLight(key, on, null, null);
      void call.catch(() => undefined);
      // "All" also flips every per-lamp local state so the child rows track it.
      if (key === "all" && lights) {
        setOnMap((m) => {
          const next: Record<string, boolean> = { ...m, all: on };
          for (const l of lights) next[l.id] = on;
          return next;
        });
      }
    },
    [lights],
  );

  const applyBrightness = useCallback((key: string, pct: number) => {
    const clamped = Math.max(0, Math.min(100, pct));
    setBriMap((m) => ({ ...m, [key]: clamped }));
    setOnMap((m) => ({ ...m, [key]: true }));
    if (briTimers.current[key]) window.clearTimeout(briTimers.current[key]);
    briTimers.current[key] = window.setTimeout(() => {
      const call =
        key === "all"
          ? hueSetAll(true, clamped, null)
          : hueSetLight(key, true, clamped, null);
      void call.catch(() => undefined);
    }, 120);
  }, []);

  // Map a pointer x-position on a slider track to a 0–100 % and apply it
  // (drives the mouse click / drag on the brightness bars).
  const setBrightnessFromPointer = useCallback(
    (e: PointerEvent<HTMLDivElement>, key: string) => {
      const rect = e.currentTarget.getBoundingClientRect();
      const frac = rect.width > 0 ? (e.clientX - rect.left) / rect.width : 0;
      applyBrightness(key, Math.round(Math.max(0, Math.min(1, frac)) * 100));
    },
    [applyBrightness],
  );

  const applyColor = useCallback((key: string, hex: string) => {
    setOnMap((m) => ({ ...m, [key]: true }));
    const bri = briMap[key];
    const call =
      key === "all"
        ? hueSetAll(true, bri ?? null, hex)
        : hueSetLight(key, true, bri ?? null, hex);
    void call.catch(() => undefined);
  }, [briMap]);

  // ── Keyboard (control view only) ──────────────────────────────────────────
  useEffect(() => {
    if (!focused || !status?.connected || rows.length === 0) return;
    const onKey = (e: KeyboardEvent) => {
      const n = rows.length;
      const row = rows[Math.min(sel, n - 1)];
      switch (e.key) {
        // Tab → next lamp, Shift+Tab → previous; both wrap around the ends
        // (the "All lamps" master is the top row).
        case "Tab":
          e.preventDefault();
          e.stopPropagation();
          setSel((s) => (e.shiftKey ? (s - 1 + n) % n : (s + 1) % n));
          break;
        // ↑ / ↓ move the selection; Alt+↑ / Alt+↓ reorder the selected lamp.
        case "ArrowUp":
          e.preventDefault();
          e.stopPropagation();
          if (e.altKey) {
            if (sel > 1) reorderLamp(sel - 1, sel - 2);
          } else {
            setSel((s) => Math.max(0, s - 1));
          }
          break;
        case "ArrowDown":
          e.preventDefault();
          e.stopPropagation();
          if (e.altKey) {
            if (sel >= 1 && sel < n - 1) reorderLamp(sel - 1, sel);
          } else {
            setSel((s) => Math.min(n - 1, s + 1));
          }
          break;
        // ← / → → 10% dimmer / brighter on the selected lamp.
        case "ArrowLeft":
          if (!row?.dimmable) return;
          e.preventDefault();
          e.stopPropagation();
          applyBrightness(row.key, row.brightness - STEP);
          break;
        case "ArrowRight":
          if (!row?.dimmable) return;
          e.preventDefault();
          e.stopPropagation();
          applyBrightness(row.key, row.brightness + STEP);
          break;
        // Enter (and Space) → toggle the current selection on/off.
        case "Enter":
        case " ":
          e.preventDefault();
          e.stopPropagation();
          if (row) applyOn(row.key, !row.on);
          break;
        case "Escape":
          e.preventDefault();
          e.stopPropagation();
          onExit();
          break;
        default:
          // 1–8 → colour preset for a colour-capable row.
          if (/^[1-8]$/.test(e.key) && row?.supports_color) {
            e.preventDefault();
            e.stopPropagation();
            applyColor(row.key, PRESETS[Number(e.key) - 1].hex);
          }
      }
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [focused, status, rows, sel, applyOn, applyBrightness, applyColor, reorderLamp, onExit]);

  // ── Connect actions ───────────────────────────────────────────────────────
  const discover = async () => {
    setBusy("discover");
    setConnectMsg(null);
    try {
      const found = await hueDiscover();
      if (found) {
        setIp(found);
        await hueSetBridgeIp(found);
        setConnectMsg(t("hue.bridge_found_press_its_round"));
      } else {
        setConnectMsg(t("hue.no_bridge_found_on_the"));
      }
    } catch {
      setConnectMsg(t("hue.discovery_failed_enter_the_bridge"));
    } finally {
      setBusy(null);
    }
  };

  const connect = async () => {
    const target = ip.trim();
    if (!target) {
      setConnectMsg(t("hue.enter_the_bridge_ip_first"));
      return;
    }
    setBusy("pair");
    setConnectMsg(null);
    try {
      await huePair(target);
      await refreshStatus();
    } catch (e) {
      const msg = String(e);
      setConnectMsg(
        msg.includes(HUE_LINK_BUTTON)
          ? t("hue.press_the_round_link_button")
          : t("hue.connect_failed", { msg }),
      );
    } finally {
      setBusy(null);
    }
  };

  const header = (
    <div className="flex items-center gap-2 text-[13px] font-medium">
      <Lightbulb size={15} className="text-[var(--color-accent)]" /> Philips Hue
    </div>
  );

  // ── Render: loading ───────────────────────────────────────────────────────
  if (status === null) {
    return (
      <div className="flex h-full flex-col gap-3 p-4 text-[var(--color-fg)]">
        {header}
        <p className="flex items-center gap-2 text-[12px] text-[var(--color-muted)]">
          <Loader2 size={13} className="animate-spin" /> {t("hue.checking_bridge")}
        </p>
      </div>
    );
  }

  // ── Render: connect flow ──────────────────────────────────────────────────
  if (!status.connected) {
    return (
      <div className="flex h-full flex-col gap-4 overflow-y-auto p-4 text-[var(--color-fg)]">
        {header}
        <div className="rounded-lg border border-[var(--color-border)] bg-[var(--color-surface)] p-4 text-[12px]">
          <p className="mb-3 text-[var(--color-muted)]">
            {status.paired
              ? t("hue.saved_no_answer", { ip: status.bridge_ip ?? "" })
              : t("hue.connect_your_hue_bridge_once")}
          </p>

          <div className="mb-2 flex gap-2">
            <button
              type="button"
              onClick={() => void discover()}
              disabled={!!busy}
              className="md3-press flex items-center gap-1.5 rounded border border-[var(--color-border)] px-2.5 py-1.5 hover:border-[var(--color-accent)] disabled:opacity-50"
            >
              {busy === "discover" ? (
                <Loader2 size={13} className="animate-spin" />
              ) : (
                <Wifi size={13} />
              )}
              {t("hue.discover")}
            </button>
            <input
              value={ip}
              onChange={(e) => setIp(e.target.value)}
              placeholder="192.168.x.x"
              className="flex-1 rounded border border-[var(--color-border)] bg-[var(--color-bg)] px-2 py-1.5 font-[var(--font-mono)] text-[12px] outline-none focus:border-[var(--color-accent)]"
            />
          </div>

          <button
            type="button"
            onClick={() => void connect()}
            disabled={!!busy}
            className="md3-press flex w-full items-center justify-center gap-1.5 rounded bg-[var(--color-accent)] px-3 py-2 font-medium text-[var(--color-accent-fg)] disabled:opacity-50"
          >
            {busy === "pair" ? <Loader2 size={13} className="animate-spin" /> : <Power size={13} />}
            {t("hue.connect_press_the_bridge_button")}
          </button>

          {connectMsg && (
            <p className="md3-banner-in mt-3 text-[11px] text-[var(--color-accent)]">{connectMsg}</p>
          )}
          {status.paired && (
            <button
              type="button"
              onClick={() => void hueForget().then(refreshStatus)}
              className="mt-3 text-[11px] text-[var(--color-muted)] underline hover:text-[var(--color-fg)]"
            >
              {t("hue.forget_saved_bridge")}
            </button>
          )}
        </div>
        <p className="text-[10px] text-[var(--color-muted)]">
          {t("hue.local_only_talks_to_the")}
        </p>
      </div>
    );
  }

  // ── Render: control view ──────────────────────────────────────────────────
  return (
    <div className="flex h-full flex-col gap-3 overflow-y-auto p-4 text-[var(--color-fg)]">
      <div className="flex items-center justify-between">
        {header}
        <button
          type="button"
          title={t("hue.refresh")}
          onClick={() => {
            setBusy("refresh");
            void loadLights().finally(() => setBusy(null));
          }}
          className="md3-press rounded p-1 text-[var(--color-muted)] hover:text-[var(--color-fg)]"
        >
          <RefreshCw size={13} className={busy === "refresh" ? "animate-spin" : ""} />
        </button>
      </div>

      {lights && lights.length === 0 ? (
        <p className="text-[12px] text-[var(--color-muted)]">{t("hue.no_lamps_found_on_this")}</p>
      ) : (
        <div className="flex flex-col gap-2.5">
          {rows.map((row, i) => {
            const active = focused && i === sel;
            const master = row.key === "all";
            const lampIdx = i - 1;
            const lampCount = orderedLights?.length ?? 0;
            const canReorder = !master && lampCount > 1;
            const isDragging = dragId === row.key;
            return (
              <div
                key={row.key}
                data-lamp-id={master ? undefined : row.key}
                ref={(el) => {
                  rowRefs.current[i] = el;
                }}
                onClick={() => setSel(i)}
                className={
                  "group/row rounded-lg border px-3 py-2 transition-colors " +
                  (isDragging
                    ? "border-[var(--color-accent)] bg-[var(--color-accent)]/15 shadow-md ring-1 ring-[var(--color-accent)]/40"
                    : active
                      ? "border-[var(--color-accent)] bg-[var(--color-accent)]/10"
                      : "border-[var(--color-border)] hover:bg-[var(--color-surface)]") +
                  (master ? " bg-[var(--color-surface)]" : "")
                }
              >
                <div className="flex items-center justify-between gap-2">
                  <span
                    className={
                      "flex min-w-0 items-center gap-1.5 truncate text-[12px] " +
                      (master ? "font-semibold" : "")
                    }
                  >
                    {canReorder && (
                      <button
                        type="button"
                        aria-label={t("hue.drag_to_reorder")}
                        title={t("hue.drag_to_reorder")}
                        onClick={(e) => e.stopPropagation()}
                        onPointerDown={(e) => {
                          e.preventDefault();
                          e.stopPropagation();
                          e.currentTarget.setPointerCapture?.(e.pointerId);
                          dragIdRef.current = row.key;
                          setDragId(row.key);
                          setSel(i);
                        }}
                        onPointerMove={(e) => handleDragPointerMove(e, row.key)}
                        onPointerUp={() => endDrag(row.key)}
                        onPointerCancel={() => endDrag(row.key)}
                        className={
                          "touch-none -ml-1 shrink-0 rounded p-0.5 text-[var(--color-muted)] hover:text-[var(--color-fg)] " +
                          (isDragging ? "cursor-grabbing text-[var(--color-accent)]" : "cursor-grab")
                        }
                      >
                        <GripVertical size={13} />
                      </button>
                    )}
                    {master && <Lightbulb size={12} className="shrink-0 text-[var(--color-accent)]" />}
                    <span className="truncate">{row.name}</span>
                    {!row.reachable && !master && (
                      <span className="shrink-0 text-[10px] text-[var(--color-muted)]">{t("hue.off_network")}</span>
                    )}
                  </span>
                  <div className="flex shrink-0 items-center gap-1">
                    {canReorder && (
                      <div
                        className={
                          "flex items-center gap-0.5 transition-opacity " +
                          (active || isDragging
                            ? "opacity-100"
                            : "opacity-0 group-hover/row:opacity-100 group-focus-within/row:opacity-100")
                        }
                      >
                        <button
                          type="button"
                          disabled={lampIdx === 0}
                          aria-label={t("hue.move_up")}
                          title={t("hue.move_up")}
                          onClick={(e) => {
                            e.stopPropagation();
                            reorderLamp(lampIdx, lampIdx - 1);
                          }}
                          className="rounded p-0.5 text-[var(--color-muted)] hover:bg-[var(--color-border)]/40 hover:text-[var(--color-fg)] disabled:pointer-events-none disabled:opacity-25"
                        >
                          <ChevronUp size={13} />
                        </button>
                        <button
                          type="button"
                          disabled={lampIdx === lampCount - 1}
                          aria-label={t("hue.move_down")}
                          title={t("hue.move_down")}
                          onClick={(e) => {
                            e.stopPropagation();
                            reorderLamp(lampIdx, lampIdx + 1);
                          }}
                          className="rounded p-0.5 text-[var(--color-muted)] hover:bg-[var(--color-border)]/40 hover:text-[var(--color-fg)] disabled:pointer-events-none disabled:opacity-25"
                        >
                          <ChevronDown size={13} />
                        </button>
                      </div>
                    )}
                    <button
                      type="button"
                      onClick={(e) => {
                        e.stopPropagation();
                        applyOn(row.key, !row.on);
                      }}
                      className={
                        "md3-press flex items-center gap-1 rounded-full px-2 py-0.5 text-[11px] font-medium " +
                        (row.on
                          ? "bg-[var(--color-accent)] text-[var(--color-accent-fg)]"
                          : "border border-[var(--color-border)] text-[var(--color-muted)]")
                      }
                    >
                      <Power size={11} /> {row.on ? "On" : t("common.off")}
                    </button>
                  </div>
                </div>

                {row.dimmable && (
                  <div className="mt-1.5 flex items-center gap-2">
                    {/* Click / drag anywhere on the track to set brightness. The
                        outer div is the hit area (taller than the visual bar so
                        it's easy to grab); pointer capture keeps the drag alive
                        outside the bar. */}
                    <div
                      role="slider"
                      aria-label={t("hue.brightness_of", { name: row.name })}
                      aria-valuenow={row.brightness}
                      aria-valuemin={0}
                      aria-valuemax={100}
                      className="group flex h-5 flex-1 cursor-pointer items-center"
                      onPointerDown={(e) => {
                        e.stopPropagation();
                        setSel(i);
                        e.currentTarget.setPointerCapture(e.pointerId);
                        setBrightnessFromPointer(e, row.key);
                      }}
                      onPointerMove={(e) => {
                        if (e.buttons === 1) setBrightnessFromPointer(e, row.key);
                      }}
                    >
                      <span className="h-2 w-full overflow-hidden rounded-full bg-[var(--color-border)] transition-[height] group-hover:h-2.5">
                        <span
                          className="block h-full rounded-full bg-[var(--color-accent)] transition-[width]"
                          style={{ width: `${row.on ? row.brightness : 0}%` }}
                        />
                      </span>
                    </div>
                    <span className="w-9 text-right text-[11px] tabular-nums text-[var(--color-muted)]">
                      {row.brightness}%
                    </span>
                  </div>
                )}

                {row.supports_color && (
                  <div className="mt-2 flex flex-wrap gap-1.5">
                    {PRESETS.map((p) => (
                      <button
                        key={p.hex}
                        type="button"
                        title={p.name}
                        aria-label={p.name}
                        onClick={(e) => {
                          e.stopPropagation();
                          applyColor(row.key, p.hex);
                        }}
                        className="h-5 w-5 rounded-full border border-black/20 shadow-sm transition-transform hover:scale-110"
                        style={{ background: p.hex }}
                      />
                    ))}
                  </div>
                )}
              </div>
            );
          })}

          <p className="mt-1 text-[11px] text-[var(--color-muted)]">
            {focused ? (
              <>{t("hue.tab_next_lamp_10_enter")}</>
            ) : (
              <>{t("hue.press_enter_on_the_hue")}</>
            )}
          </p>

          {lights && lights.length > 0 && <HueBeatSync />}
        </div>
      )}
    </div>
  );
}
