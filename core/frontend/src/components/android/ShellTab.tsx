/** Shell tab of the Android-Werkbank (v0.288.0). */
import { useEffect, useRef, useState } from "react";
import { Copy, Eraser, Play, RotateCcw, Square } from "lucide-react";
import { listen } from "@tauri-apps/api/event";
import { filesRoot } from "../../lib/adb-files";
import {
  appendOutput,
  EVENT_SHELL,
  EVENT_SHELL_END,
  historyStep,
  loadHistory,
  pushHistory,
  QUICK_COMMANDS,
  saveHistory,
  shellSend,
  shellStart,
  shellStatus,
  shellStop,
  type ShellChunk,
} from "../../lib/adb-work";
import { t, useT } from "../../lib/i18n";

export function ShellTab({ serial }: { serial: string | null }) {
  useT();
  const [output, setOutput] = useState("");
  const [running, setRunning] = useState(false);
  const [root, setRoot] = useState(false);
  const [line, setLine] = useState("");
  const [history, setHistory] = useState<string[]>([]);
  const [pos, setPos] = useState(0);
  const [note, setNote] = useState<string | null>(null);
  const [rootAvail, setRootAvail] = useState(false);
  const gen = useRef(0);
  const pane = useRef<HTMLPreElement>(null);
  const input = useRef<HTMLInputElement>(null);

  useEffect(() => {
    const h = serial ? loadHistory(serial) : [];
    setHistory(h);
    setPos(h.length);
    setRootAvail(false);
    if (serial) filesRoot(serial).then(setRootAvail).catch(() => undefined);
  }, [serial]);

  useEffect(() => {
    shellStatus()
      .then((s) => {
        gen.current = s.gen;
        setRunning(s.running);
        setRoot(s.root);
      })
      .catch(() => undefined);
    let alive = true;
    const offs: Array<() => void> = [];
    void listen<ShellChunk>(EVENT_SHELL, (e) => {
      if (e.payload.gen === gen.current) setOutput((o) => appendOutput(o, e.payload.text));
    }).then((u) => (alive ? offs.push(u) : u()));
    void listen<number>(EVENT_SHELL_END, (e) => {
      if (e.payload === gen.current) {
        setRunning(false);
        setOutput((o) => appendOutput(o, `\n${t("adb.sh.ended")}\n`));
      }
    }).then((u) => (alive ? offs.push(u) : u()));
    return () => {
      alive = false;
      offs.forEach((o) => o());
    };
  }, []);

  useEffect(() => {
    const p = pane.current;
    if (p) p.scrollTop = p.scrollHeight;
  }, [output]);

  const start = (asRoot = root) => {
    if (!serial) return;
    setNote(null);
    shellStart(serial, asRoot)
      .then((g) => {
        gen.current = g;
        setRunning(true);
        setRoot(asRoot);
        setOutput((o) => appendOutput(o, `${t(asRoot ? "adb.sh.started_root" : "adb.sh.started")}\n`));
        input.current?.focus();
      })
      .catch((e) => setNote(String(e)));
  };

  const send = (cmd: string) => {
    const l = cmd.trim();
    if (!l) return;
    const go = () =>
      shellSend(l)
        .then(() => {
          setOutput((o) => appendOutput(o, `${root ? "#" : "$"} ${l}\n`));
          const h = pushHistory(history, l);
          setHistory(h);
          setPos(h.length);
          if (serial) saveHistory(serial, h);
          setLine("");
        })
        .catch((e) => setNote(String(e) === "adb.shell.not_running" ? t("adb.sh.not_running") : String(e)));
    if (!running) {
      // A first command starts the session.
      if (!serial) return;
      shellStart(serial, root)
        .then((g) => {
          gen.current = g;
          setRunning(true);
          return go();
        })
        .catch((e) => setNote(String(e)));
    } else void go();
  };

  if (!serial) return <p className="p-3 text-[12px] text-[var(--color-muted)]">{t("adb.no_device_connected")}</p>;

  return (
    <div className="flex h-full flex-col text-[12px]">
      <div className="flex flex-wrap items-center gap-1.5 border-b border-[var(--color-border)] px-3 py-2">
        {running ? (
          <>
            <Tool icon={<Square size={12} />} label={t("adb.sh.stop")} onClick={() => void shellStop().then(() => setRunning(false))} />
            <Tool icon={<RotateCcw size={12} />} label={t("adb.sh.restart")} title={t("adb.sh.restart_hint")} onClick={() => start()} />
          </>
        ) : (
          <Tool icon={<Play size={12} />} label={t("adb.sh.start")} onClick={() => start()} primary />
        )}
        {rootAvail && (
          <label className="flex items-center gap-1 text-[11px]" title={t("adb.sh.root_hint")}>
            <input type="checkbox" checked={root} onChange={(e) => start(e.target.checked)} className="accent-[var(--color-accent)]" />
            root
          </label>
        )}
        <Tool icon={<Eraser size={12} />} label={t("adb.sh.clear")} onClick={() => setOutput("")} />
        <Tool icon={<Copy size={12} />} label={t("adb.sh.copy")} onClick={() => void navigator.clipboard.writeText(output)} />
        <span className="mx-1 h-4 w-px bg-[var(--color-border)]" />
        {QUICK_COMMANDS.map((c) => (
          <button
            key={c}
            type="button"
            onClick={() => send(c)}
            className="rounded-full border border-[var(--color-border)] px-2 py-0.5 font-[var(--font-mono)] text-[10px] hover:text-[var(--color-accent)]"
          >
            {c.split(" | ")[0]}
          </button>
        ))}
      </div>
      {note && <p className="px-3 pt-1 text-[11px] text-amber-500">{note}</p>}
      <pre
        ref={pane}
        data-testid="sh-output"
        className="min-h-0 flex-1 overflow-auto whitespace-pre-wrap break-words bg-[var(--color-surface)] px-3 py-2 font-[var(--font-mono)] text-[11px] leading-[1.45]"
        onClick={() => input.current?.focus()}
      >
        {output || t("adb.sh.empty")}
      </pre>
      <div className="flex items-center gap-2 border-t border-[var(--color-border)] px-3 py-2">
        <span className="font-[var(--font-mono)] text-[var(--color-accent)]">{root ? "#" : "$"}</span>
        <input
          ref={input}
          value={line}
          onChange={(e) => setLine(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter") {
              e.preventDefault();
              send(line);
            } else if (e.key === "ArrowUp" || e.key === "ArrowDown") {
              e.preventDefault();
              const n = historyStep(history, pos, e.key === "ArrowUp" ? -1 : 1);
              setPos(n);
              setLine(history[n] ?? "");
            }
          }}
          placeholder={t("adb.sh.placeholder")}
          aria-label={t("adb.sh.placeholder")}
          spellCheck={false}
          autoCapitalize="off"
          className="flex-1 bg-transparent font-[var(--font-mono)] outline-none"
        />
      </div>
      <p className="border-t border-[var(--color-border)] px-3 py-1 text-[10px] text-[var(--color-muted)]">{t("adb.sh.keys")}</p>
    </div>
  );
}

function Tool({ icon, label, onClick, primary, title }: { icon: React.ReactNode; label: string; onClick: () => void; primary?: boolean; title?: string }) {
  return (
    <button
      type="button"
      onClick={onClick}
      title={title}
      className={
        "flex items-center gap-1 rounded-md px-2 py-0.5 text-[11px] " +
        (primary ? "bg-[var(--color-accent)] font-medium text-[var(--color-accent-fg)]" : "border border-[var(--color-border)] hover:text-[var(--color-accent)]")
      }
    >
      {icon} {label}
    </button>
  );
}
