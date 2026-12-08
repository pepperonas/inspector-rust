/** Settings browser of the Android-Werkbank (v0.288.0). */
import { useCallback, useEffect, useMemo, useState } from "react";
import { Plus, RefreshCw, Trash2, Undo2 } from "lucide-react";
import {
  filterSettings,
  NAMESPACES,
  settingsList,
  settingsPut,
  undoOf,
  type Change,
  type Namespace,
  type Setting,
} from "../../lib/adb-work";
import { t, useT } from "../../lib/i18n";
import { ConfirmButton } from "../ConfirmButton";

function errText(e: unknown): string {
  const s = String(e);
  if (s === "adb.settings.bad_key") return t("adb.st.err.bad_key");
  if (s === "adb.settings.bad_value") return t("adb.st.err.bad_value");
  if (s.startsWith("adb.settings.not_stored")) return t("adb.st.err.not_stored", { detail: s.split(":").slice(1).join(":") });
  return s;
}

export function SettingsTab({ serial }: { serial: string | null }) {
  useT();
  const [ns, setNs] = useState<Namespace>("global");
  const [list, setList] = useState<Setting[]>([]);
  const [loading, setLoading] = useState(false);
  const [query, setQuery] = useState("");
  const [editing, setEditing] = useState<{ key: string; draft: string } | null>(null);
  const [adding, setAdding] = useState<{ key: string; value: string } | null>(null);
  const [changes, setChanges] = useState<Change[]>([]);
  const [note, setNote] = useState<string | null>(null);

  const load = useCallback(() => {
    if (!serial) return;
    setLoading(true);
    settingsList(serial, ns)
      .then(setList)
      .catch((e) => setNote(errText(e)))
      .finally(() => setLoading(false));
  }, [serial, ns]);

  useEffect(() => {
    setEditing(null);
    load();
  }, [load]);

  const shown = useMemo(() => filterSettings(list, query), [list, query]);

  /** Write (null = delete), read back, log the change, update the row. */
  const write = (space: Namespace, key: string, value: string | null, log = true) => {
    if (!serial) return Promise.resolve();
    const before = space === ns ? (list.find((s) => s.key === key)?.value ?? null) : null;
    return settingsPut(serial, space, key, value)
      .then((after) => {
        if (log) setChanges((c) => [{ ns: space, key, before, after }, ...c].slice(0, 50));
        if (value !== null && after !== value) setNote(t("adb.st.differs", { key, value: after ?? "—" }));
        else setNote(null);
        if (space === ns) {
          setList((cur) => {
            const rest = cur.filter((s) => s.key !== key);
            return after === null ? rest : [...rest, { key, value: after }].sort((a, b) => a.key.toLowerCase().localeCompare(b.key.toLowerCase()));
          });
        }
      })
      .catch((e) => setNote(errText(e)));
  };

  if (!serial) return <p className="p-3 text-[12px] text-[var(--color-muted)]">{t("adb.no_device_connected")}</p>;

  return (
    <div className="flex h-full flex-col text-[12px]">
      <div className="flex flex-wrap items-center gap-1.5 border-b border-[var(--color-border)] px-3 py-2">
        {NAMESPACES.map((n) => (
          <button
            key={n}
            type="button"
            aria-pressed={ns === n}
            onClick={() => setNs(n)}
            className={
              "rounded-full border px-2.5 py-0.5 text-[11px] " +
              (ns === n ? "border-[var(--color-accent)] bg-[var(--color-accent)] text-[var(--color-accent-fg)]" : "border-[var(--color-border)] hover:text-[var(--color-accent)]")
            }
          >
            {n}
          </button>
        ))}
        <input
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          placeholder={t("adb.st.search")}
          aria-label={t("adb.st.search")}
          className="w-56 rounded border border-[var(--color-border)] bg-[var(--color-bg)] px-1.5 py-0.5"
        />
        <button type="button" aria-label={t("adb.fs.refresh")} title={t("adb.fs.refresh")} onClick={load} className="rounded p-1 hover:bg-[var(--color-surface)]">
          <RefreshCw size={13} className={loading ? "animate-spin" : ""} />
        </button>
        <button
          type="button"
          onClick={() => setAdding({ key: "", value: "" })}
          className="flex items-center gap-1 rounded-md border border-[var(--color-border)] px-2 py-0.5 text-[11px] hover:text-[var(--color-accent)]"
        >
          <Plus size={12} /> {t("adb.st.add")}
        </button>
        <span className="ml-auto tabular-nums text-[11px] text-[var(--color-muted)]">{t("adb.st.count", { shown: shown.length, total: list.length })}</span>
      </div>
      <p className="border-b border-[var(--color-border)] bg-amber-500/10 px-3 py-1 text-[11px] text-amber-600 dark:text-amber-400">{t("adb.st.warning")}</p>
      {adding && (
        <div className="flex items-center gap-2 border-b border-[var(--color-border)] px-3 py-1.5">
          <input
            autoFocus
            value={adding.key}
            onChange={(e) => setAdding({ ...adding, key: e.target.value.trim() })}
            placeholder={t("adb.st.key")}
            aria-label={t("adb.st.key")}
            className="w-56 rounded border border-[var(--color-border)] bg-[var(--color-bg)] px-1.5 py-0.5 font-[var(--font-mono)]"
          />
          <input
            value={adding.value}
            onChange={(e) => setAdding({ ...adding, value: e.target.value })}
            onKeyDown={(e) => {
              if (e.key === "Enter" && adding.key) void write(ns, adding.key, adding.value).then(() => setAdding(null));
              if (e.key === "Escape") setAdding(null);
            }}
            placeholder={t("adb.st.value")}
            aria-label={t("adb.st.value")}
            className="flex-1 rounded border border-[var(--color-border)] bg-[var(--color-bg)] px-1.5 py-0.5 font-[var(--font-mono)]"
          />
        </div>
      )}
      {note && <p className="px-3 pt-1 text-[11px] text-amber-500">{note}</p>}
      <div className="min-h-0 flex-1 overflow-auto" data-testid="st-list">
        {shown.map((s) => (
          <div key={s.key} className="group flex items-start gap-2 border-b border-[var(--color-border)]/50 px-3 py-1 font-[var(--font-mono)] text-[11px]">
            <span className="w-72 shrink-0 break-all text-[var(--color-accent)]">{s.key}</span>
            {editing?.key === s.key ? (
              <input
                autoFocus
                value={editing.draft}
                onChange={(e) => setEditing({ key: s.key, draft: e.target.value })}
                onKeyDown={(e) => {
                  if (e.key === "Enter") void write(ns, s.key, editing.draft).then(() => setEditing(null));
                  if (e.key === "Escape") setEditing(null);
                }}
                onBlur={() => setEditing(null)}
                aria-label={t("adb.st.value")}
                className="flex-1 rounded border border-[var(--color-accent)] bg-[var(--color-bg)] px-1"
              />
            ) : (
              <button
                type="button"
                title={t("adb.st.edit_hint")}
                onClick={() => setEditing({ key: s.key, draft: s.value })}
                className="min-w-0 flex-1 cursor-text whitespace-pre-wrap break-all text-left hover:text-[var(--color-accent)]"
              >
                {s.value === "" ? <span className="text-[var(--color-muted)]">{t("adb.st.empty_value")}</span> : s.value}
              </button>
            )}
            <span className="opacity-0 group-hover:opacity-100 focus-within:opacity-100">
              <ConfirmButton
                onConfirm={() => void write(ns, s.key, null)}
                title={t("adb.st.delete_hint", { key: s.key })}
                className="rounded p-0.5 text-[var(--color-muted)] hover:text-red-400"
              >
                <Trash2 size={12} />
              </ConfirmButton>
            </span>
          </div>
        ))}
      </div>
      {changes.length > 0 && (
        <div className="max-h-36 overflow-auto border-t border-[var(--color-border)] px-3 py-1.5" data-testid="st-changes">
          <p className="mb-1 text-[10px] font-semibold uppercase tracking-wide text-[var(--color-muted)]">{t("adb.st.changes")}</p>
          {changes.map((c, i) => (
            <div key={`${c.ns}.${c.key}.${i}`} className="flex items-center gap-2 font-[var(--font-mono)] text-[11px]">
              <span className="text-[var(--color-muted)]">{c.ns}</span>
              <span className="truncate">{c.key}</span>
              <span className="truncate text-[var(--color-muted)]">
                {c.before ?? "—"} → {c.after ?? "—"}
              </span>
              <button
                type="button"
                onClick={() => {
                  const u = undoOf(c);
                  void write(u.ns, u.key, u.value, false).then(() => setChanges((cs) => cs.filter((_, j) => j !== i)));
                }}
                className="ml-auto flex items-center gap-1 rounded border border-[var(--color-border)] px-1.5 text-[10px] hover:text-[var(--color-accent)]"
              >
                <Undo2 size={11} /> {t("adb.st.undo")}
              </button>
            </div>
          ))}
        </div>
      )}
    </div>
  );
}
