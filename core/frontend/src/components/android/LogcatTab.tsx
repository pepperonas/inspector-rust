/** Logcat tab of the Android-Werkbank. */
import { useEffect, useMemo, useRef, useState } from "react";
import { ChevronDown, ChevronUp, Download, Eraser, Pause, Play, Square } from "lucide-react";
import { listen } from "@tauri-apps/api/event";
import { useVirtualizer } from "@tanstack/react-virtual";
import {
  adbLogcatClear,
  adbLogcatPids,
  adbLogcatSave,
  adbLogcatStart,
  adbLogcatStatus,
  adbLogcatStop,
  appendCapped,
  applyFilter,
  BUFFERS,
  DEFAULT_FILTER,
  EVENT_LOGCAT,
  EVENT_LOGCAT_END,
  LEVEL_COLOR,
  LEVELS,
  nextHit,
  searchHits,
  textMatcher,
  type Level,
  type LogFilter,
  type LogLine,
} from "../../lib/adb-logcat";
import { adbPackages } from "../../lib/ipc";
import { t, useT } from "../../lib/i18n";

const ROW_H = 18;
const PID_EVERY_MS = 5000;

export function LogcatTab({ serial }: { serial: string | null }) {
  useT();
  const [lines, setLines] = useState<LogLine[]>([]);
  const [running, setRunning] = useState(false);
  const [paused, setPaused] = useState(false);
  const [filter, setFilter] = useState<LogFilter>(DEFAULT_FILTER);
  const [buffers, setBuffers] = useState<string[]>(["main", "system", "crash"]);
  const [app, setApp] = useState("");
  const [pkgs, setPkgs] = useState<string[]>([]);
  const [search, setSearch] = useState("");
  const [hit, setHit] = useState(-1);
  const [follow, setFollow] = useState(true);
  const [note, setNote] = useState<string | null>(null);
  const gen = useRef(0);
  const pausedRef = useRef(false);
  const held = useRef<LogLine[]>([]);
  const [heldCount, setHeldCount] = useState(0);
  const scroller = useRef<HTMLDivElement>(null);

  useEffect(() => {
    pausedRef.current = paused;
    if (!paused && held.current.length) {
      const add = held.current;
      held.current = [];
      setHeldCount(0);
      setLines((cur) => appendCapped(cur, add));
    }
  }, [paused]);

  // What the backend already has (a window opened after the stream started).
  useEffect(() => {
    adbLogcatStatus()
      .then((s) => {
        gen.current = s.gen;
        setRunning(s.running);
        setLines(s.lines);
      })
      .catch(() => undefined);
    let alive = true;
    const offs: Array<() => void> = [];
    void listen<{ gen: number; lines: LogLine[] }>(EVENT_LOGCAT, (e) => {
      if (e.payload.gen !== gen.current) return;
      if (pausedRef.current) {
        held.current = held.current.concat(e.payload.lines);
        setHeldCount(held.current.length);
      } else setLines((cur) => appendCapped(cur, e.payload.lines));
    }).then((u) => (alive ? offs.push(u) : u()));
    void listen<number>(EVENT_LOGCAT_END, (e) => {
      if (e.payload === gen.current) setRunning(false);
    }).then((u) => (alive ? offs.push(u) : u()));
    return () => {
      alive = false;
      offs.forEach((o) => o());
    };
  }, []);

  useEffect(() => {
    if (!serial) return;
    adbPackages(serial, false).then(setPkgs).catch(() => undefined);
  }, [serial]);

  // App filter: follow its process ids (an app restarts with a new pid).
  useEffect(() => {
    if (!serial || !app) {
      setFilter((f) => ({ ...f, pids: null }));
      return;
    }
    let off = false;
    const tick = () =>
      adbLogcatPids(serial, app)
        .then((p) => !off && setFilter((f) => ({ ...f, pids: p })))
        .catch(() => undefined);
    void tick();
    const id = window.setInterval(tick, PID_EVERY_MS);
    return () => {
      off = true;
      window.clearInterval(id);
    };
  }, [serial, app]);

  const shown = useMemo(() => applyFilter(lines, filter), [lines, filter]);
  const hits = useMemo(() => searchHits(shown, search), [shown, search]);
  const badText = textMatcher(filter.text) === null;

  const v = useVirtualizer({
    count: shown.length,
    getScrollElement: () => scroller.current,
    estimateSize: () => ROW_H,
    overscan: 30,
  });

  useEffect(() => {
    if (follow && shown.length > 0) v.scrollToIndex(shown.length - 1, { align: "end" });
  }, [shown.length, follow, v]);

  const start = () => {
    if (!serial) return;
    setLines([]);
    held.current = [];
    setHeldCount(0);
    adbLogcatStart(serial, buffers)
      .then((g) => {
        gen.current = g;
        setRunning(true);
        setPaused(false);
        setFollow(true);
      })
      .catch((e) => setNote(String(e)));
  };
  const stop = () => void adbLogcatStop().then(() => setRunning(false));
  const jump = (dir: 1 | -1) => {
    const i = nextHit(hits, hit, dir);
    if (i < 0) return;
    setHit(i);
    setFollow(false);
    v.scrollToIndex(i, { align: "center" });
  };

  return (
    <div className="relative flex h-full flex-col">
      <div className="flex flex-wrap items-center gap-2 border-b border-[var(--color-border)] px-3 py-2 text-[11px]">
        {running ? (
          <>
            <Tool icon={<Square size={12} />} label={t("adb.lc.stop")} onClick={stop} />
            <Tool icon={paused ? <Play size={12} /> : <Pause size={12} />} label={paused ? t("adb.lc.resume") : t("adb.lc.pause")} onClick={() => setPaused((p) => !p)} />
          </>
        ) : (
          <Tool icon={<Play size={12} />} label={t("adb.lc.start")} onClick={start} disabled={!serial} primary />
        )}
        <Tool
          icon={<Eraser size={12} />}
          label={t("adb.lc.clear")}
          title={t("adb.lc.clear_hint")}
          disabled={!serial}
          onClick={() => {
            setLines([]);
            if (serial) void adbLogcatClear(serial).catch((e) => setNote(String(e)));
          }}
        />
        <Tool
          icon={<Download size={12} />}
          label={t("adb.lc.save")}
          title={t("adb.lc.save_hint")}
          disabled={shown.length === 0}
          onClick={() =>
            void adbLogcatSave(shown)
              .then((r) => setNote(t("adb.lc.saved", { file: r.path.split("/").pop() ?? r.path })))
              .catch((e) => setNote(String(e)))
          }
        />
        <span className="mx-1 h-4 w-px bg-[var(--color-border)]" />
        <span className="text-[var(--color-muted)]">{t("adb.lc.buffers")}</span>
        {BUFFERS.map((b) => (
          <label key={b} className="flex items-center gap-1">
            <input
              type="checkbox"
              checked={buffers.includes(b)}
              disabled={running}
              onChange={(e) => setBuffers((cur) => (e.target.checked ? [...cur, b] : cur.filter((x) => x !== b)))}
              className="accent-[var(--color-accent)]"
            />
            {b}
          </label>
        ))}
        <span className="ml-auto tabular-nums text-[var(--color-muted)]" data-testid="lc-count">
          {t("adb.lc.count", { shown: shown.length, total: lines.length })}
          {paused && heldCount > 0 ? ` · +${heldCount}` : ""}
        </span>
      </div>

      <div className="flex flex-wrap items-center gap-2 border-b border-[var(--color-border)] px-3 py-2 text-[11px]">
        <select
          value={filter.minLevel}
          onChange={(e) => setFilter((f) => ({ ...f, minLevel: e.target.value as Level }))}
          aria-label={t("adb.lc.level")}
          className="rounded border border-[var(--color-border)] bg-[var(--color-bg)] px-1 py-0.5"
        >
          {LEVELS.map((l) => (
            <option key={l} value={l}>
              {t("adb.lc.level_min", { level: l })}
            </option>
          ))}
        </select>
        <input
          value={app}
          onChange={(e) => setApp(e.target.value.trim())}
          list="lc-apps"
          placeholder={t("adb.lc.app")}
          aria-label={t("adb.lc.app")}
          className="w-44 rounded border border-[var(--color-border)] bg-[var(--color-bg)] px-1.5 py-0.5 font-[var(--font-mono)]"
        />
        <datalist id="lc-apps">
          {pkgs.map((p) => (
            <option key={p} value={p} />
          ))}
        </datalist>
        <input
          value={filter.tag}
          onChange={(e) => setFilter((f) => ({ ...f, tag: e.target.value }))}
          placeholder={t("adb.lc.tag")}
          aria-label={t("adb.lc.tag")}
          className="w-28 rounded border border-[var(--color-border)] bg-[var(--color-bg)] px-1.5 py-0.5"
        />
        <input
          value={filter.text}
          onChange={(e) => setFilter((f) => ({ ...f, text: e.target.value }))}
          placeholder={t("adb.lc.text")}
          aria-label={t("adb.lc.text")}
          aria-invalid={badText}
          className={"w-44 rounded border bg-[var(--color-bg)] px-1.5 py-0.5 " + (badText ? "border-amber-500" : "border-[var(--color-border)]")}
        />
        <label className="flex items-center gap-1">
          <input
            type="checkbox"
            checked={filter.crashesOnly}
            onChange={(e) => setFilter((f) => ({ ...f, crashesOnly: e.target.checked }))}
            className="accent-[var(--color-accent)]"
          />
          {t("adb.lc.crashes")}
        </label>
        <span className="mx-1 h-4 w-px bg-[var(--color-border)]" />
        <input
          value={search}
          onChange={(e) => {
            setSearch(e.target.value);
            setHit(-1);
          }}
          onKeyDown={(e) => {
            if (e.key === "Enter") jump(e.shiftKey ? -1 : 1);
          }}
          placeholder={t("adb.lc.search")}
          aria-label={t("adb.lc.search")}
          className="w-36 rounded border border-[var(--color-border)] bg-[var(--color-bg)] px-1.5 py-0.5"
        />
        <button type="button" aria-label={t("adb.lc.prev")} onClick={() => jump(-1)} className="rounded p-0.5 hover:bg-[var(--color-surface)]">
          <ChevronUp size={12} />
        </button>
        <button type="button" aria-label={t("adb.lc.next")} onClick={() => jump(1)} className="rounded p-0.5 hover:bg-[var(--color-surface)]">
          <ChevronDown size={12} />
        </button>
        {search && <span className="tabular-nums text-[var(--color-muted)]">{hits.length}</span>}
      </div>

      {note && <p className="px-3 pt-1 text-[11px] text-[var(--color-muted)]">{note}</p>}
      {!serial && <p className="px-3 py-2 text-[12px] text-[var(--color-muted)]">{t("adb.no_device_connected")}</p>}

      <div
        ref={scroller}
        onScroll={(e) => {
          const el = e.currentTarget;
          setFollow(el.scrollHeight - el.scrollTop - el.clientHeight < 8);
        }}
        className="min-h-0 flex-1 overflow-auto font-[var(--font-mono)] text-[11px]"
        data-testid="lc-list"
      >
        <div style={{ height: v.getTotalSize(), position: "relative" }}>
          {v.getVirtualItems().map((r) => {
            const l = shown[r.index];
            const isHit = r.index === hit;
            return (
              <div
                key={l.seq}
                className={"absolute left-0 flex w-full gap-2 whitespace-pre px-3 " + (isHit ? "bg-[var(--color-accent)]/25" : "")}
                style={{ top: r.start, height: ROW_H, lineHeight: `${ROW_H}px` }}
              >
                {l.level === "-" ? (
                  <span style={{ color: LEVEL_COLOR["-"] }}>{l.msg}</span>
                ) : (
                  <>
                    <span className="shrink-0 text-[#666]">{l.time.slice(6)}</span>
                    <span className="w-10 shrink-0 text-right text-[#666]">{l.pid}</span>
                    <span className="shrink-0 font-bold" style={{ color: LEVEL_COLOR[l.level] }}>{l.level}</span>
                    <span className="w-40 shrink-0 truncate font-semibold text-[#00BCD4]" title={l.tag}>{l.tag}</span>
                    <span style={{ color: LEVEL_COLOR[l.level] }}>{l.msg}</span>
                  </>
                )}
              </div>
            );
          })}
        </div>
      </div>
      {!follow && shown.length > 0 && (
        <button
          type="button"
          onClick={() => {
            setFollow(true);
            v.scrollToIndex(shown.length - 1, { align: "end" });
          }}
          className="absolute bottom-4 right-6 rounded-full bg-[var(--color-accent)] px-3 py-1 text-[11px] text-[var(--color-accent-fg)] shadow"
        >
          {t("adb.lc.follow")}
        </button>
      )}
    </div>
  );
}

function Tool({ icon, label, onClick, disabled, primary, title }: {
  icon: React.ReactNode;
  label: string;
  onClick: () => void;
  disabled?: boolean;
  primary?: boolean;
  title?: string;
}) {
  return (
    <button
      type="button"
      onClick={onClick}
      disabled={disabled}
      title={title}
      className={
        "flex items-center gap-1 rounded-md px-2 py-0.5 disabled:opacity-40 " +
        (primary ? "bg-[var(--color-accent)] font-medium text-[var(--color-accent-fg)]" : "border border-[var(--color-border)] hover:text-[var(--color-accent)]")
      }
    >
      {icon} {label}
    </button>
  );
}
