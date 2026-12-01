import { useCallback, useEffect, useMemo, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { Download, FileDown, Upload } from "lucide-react";
import {
  aiTasksState,
  bindingsExport,
  bindingsImport,
  cheatsheetExport,
  gestureBindingsGet,
  keysGet,
  listActionHotkeys,
  logiView,
  modkeysGet,
  mouseRulesGet,
  setSuppressHide,
} from "../lib/ipc";
import { buildRows, filterRows, groupRows, type CheatSources } from "../lib/cheatsheet";
import type { ActionContext } from "../lib/gesture-bindings";
import { t, useT } from "../lib/i18n";

/** One template for every row (inline: a one-off arbitrary class would
 *  grow the shared stylesheet). */
const ROW = { gridTemplateColumns: "minmax(0,2fr) minmax(0,3fr) minmax(0,1.4fr)" };

type Status = { kind: "ok" | "err"; text: string } | null;

/**
 * `cheatsheet` / `spickzettel`: every binding on one page, searchable by the
 * command's argument, printable as a PDF and portable as a file.
 */
export function CheatsheetPanel({ filter, focused, onExit }: { filter: string; focused: boolean; onExit: () => void }) {
  useT();
  const [src, setSrc] = useState<CheatSources | null>(null);
  const [ctx, setCtx] = useState<ActionContext>({});
  const [status, setStatus] = useState<Status>(null);
  const [busy, setBusy] = useState(false);

  const load = useCallback(async () => {
    const [g, k, m, mk, lg, hk, tk] = await Promise.allSettled([
      gestureBindingsGet(),
      keysGet(),
      mouseRulesGet(),
      modkeysGet(),
      logiView(),
      listActionHotkeys(),
      aiTasksState(),
    ]);
    const val = <T,>(r: PromiseSettledResult<T>): T | undefined => (r.status === "fulfilled" ? r.value : undefined);
    setSrc({
      gestures: val(g)?.bindings,
      keys: val(k)?.rules,
      mouse: val(m)?.supported ? val(m)?.rules : undefined,
      modkeys: val(mk)?.supported ? val(mk)?.config : undefined,
      logi: val(lg)?.config,
    });
    setCtx({
      hotkeys: Object.fromEntries((val(hk) ?? []).map((x) => [x.id, x.label])),
      tasks: Object.fromEntries((val(tk)?.tasks ?? []).map((x) => [x.id, x.name])),
    });
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  useEffect(() => {
    if (!focused) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        onExit();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [focused, onExit]);

  const rows = useMemo(() => (src ? buildRows(src, ctx) : []), [src, ctx]);
  const shown = useMemo(() => filterRows(rows, filter), [rows, filter]);
  const groups = useMemo(() => groupRows(shown), [shown]);

  const run = async (what: () => Promise<string>) => {
    setBusy(true);
    setStatus(null);
    try {
      setStatus({ kind: "ok", text: await what() });
    } catch (e) {
      setStatus({ kind: "err", text: String(e) });
    } finally {
      setBusy(false);
    }
  };

  const exportPdf = () =>
    run(async () => {
      const path = await cheatsheetExport(shown, t("cheat.title"), filter ? t("cheat.filtered", { q: filter }) : t("cheat.subject"));
      return t("cheat.saved", { path });
    });
  const exportFile = () => run(async () => t("cheat.saved", { path: await bindingsExport() }));
  const importFile = () =>
    run(async () => {
      await setSuppressHide(true).catch(() => {});
      try {
        const picked = await open({ multiple: false, directory: false, filters: [{ name: "JSON", extensions: ["json"] }], title: t("cheat.import_title") });
        if (!picked) return t("cheat.import_cancelled");
        const s = await bindingsImport(picked);
        await load();
        const total = s.gestures + s.keys + s.mouse + s.modkey_taps;
        const done = s.unapproved ? t("cheat.imported_unapproved", { n: total }) : t("cheat.imported", { n: total });
        return s.switched_off ? `${done} ${t("cheat.imported_switched_off", { n: s.switched_off })}` : done;
      } finally {
        await setSuppressHide(false).catch(() => {});
      }
    });

  const button = "md3-press flex items-center gap-1 rounded-md border border-[var(--color-border)] px-2 py-1 text-[11px] disabled:opacity-40";
  return (
    <div className="flex h-full flex-col gap-2 overflow-hidden p-3 text-[12px]" data-testid="cheatsheet">
      <div className="flex flex-wrap items-center gap-2">
        <span className="font-medium">{t("cheat.title")}</span>
        <span className="text-[var(--color-muted)]">{t("cheat.count", { n: shown.length, total: rows.length })}</span>
        <span className="flex-1" />
        <button type="button" className={button} disabled={busy || !shown.length} onClick={() => void exportPdf()}>
          <FileDown size={12} /> PDF
        </button>
        <button type="button" className={button} disabled={busy} onClick={() => void exportFile()}>
          <Download size={12} /> {t("cheat.export")}
        </button>
        <button type="button" className={button} disabled={busy} onClick={() => void importFile()}>
          <Upload size={12} /> {t("cheat.import")}
        </button>
      </div>
      {status && <p className={`text-[11px] ${status.kind === "err" ? "text-red-500" : "text-[var(--color-muted)]"}`}>{status.text}</p>}
      <div className="min-h-0 flex-1 overflow-y-auto">
        {!src && <p className="text-[var(--color-muted)]">{t("common.loading")}</p>}
        {src && !rows.length && <p className="text-[var(--color-muted)]">{t("cheat.empty")}</p>}
        {src && rows.length > 0 && !shown.length && <p className="text-[var(--color-muted)]">{t("cheat.no_match")}</p>}
        {groups.map((g) => (
          <section key={g.group} className="mb-3">
            <h3 className="mb-1 text-[10px] font-semibold uppercase tracking-wide text-[var(--color-muted)]">{g.group}</h3>
            <ul className="flex flex-col gap-0.5">
              {g.rows.map((r, i) => (
                <li key={i} style={ROW} className={`grid gap-2 rounded px-1.5 py-0.5 ${r.enabled ? "" : "opacity-50"}`}>
                  <span className="truncate font-medium" title={r.trigger}>{r.trigger}</span>
                  <span className="truncate" title={r.action}>{r.action}</span>
                  <span className="truncate text-[var(--color-muted)]" title={r.where}>{r.where}</span>
                </li>
              ))}
            </ul>
          </section>
        ))}
      </div>
    </div>
  );
}
