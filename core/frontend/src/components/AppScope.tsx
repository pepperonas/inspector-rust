import { useEffect, useMemo, useState } from "react";
import { appBundleId, listApps, type AppEntry } from "../lib/ipc";
import { t } from "../lib/i18n";

const input =
  "rounded border border-[var(--color-border)] bg-[var(--color-bg)] px-2 py-1 text-[12px] text-[var(--color-fg)]";

/** A search field over the installed apps; picking one reports its bundle id. */
export function AppSearch({ onPick, autoFocus }: { onPick: (app: string, name: string) => void; autoFocus?: boolean }) {
  const [apps, setApps] = useState<AppEntry[] | null>(null);
  const [query, setQuery] = useState("");
  const [err, setErr] = useState<string | null>(null);

  useEffect(() => {
    if (apps === null) listApps().then(setApps).catch(() => setApps([]));
  }, [apps]);

  const pick = async (entry: AppEntry) => {
    setErr(null);
    const id = await appBundleId(entry.path).catch(() => null);
    if (!id) {
      setErr(t("gesture.app_id_unreadable", { name: entry.name }));
      return;
    }
    onPick(id, entry.name);
    setQuery("");
  };

  const matches = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!apps || !q) return [];
    return apps.filter((a) => a.name_lower.includes(q)).slice(0, 6);
  }, [apps, query]);

  return (
    <div>
      <input
        aria-label={t("gesture.scope.search")}
        value={query}
        autoFocus={autoFocus}
        placeholder={t("gesture.scope.search_placeholder")}
        onChange={(e) => setQuery(e.target.value)}
        className={`${input} mt-1 block w-full`}
      />
      {matches.length > 0 && (
        <ul className="mt-1 rounded border border-[var(--color-border)]">
          {matches.map((m) => (
            <li key={m.path}>
              <button
                type="button"
                onClick={() => void pick(m)}
                className="w-full px-2 py-1 text-left hover:bg-[var(--color-surface)]"
              >
                {m.name}
              </button>
            </li>
          ))}
        </ul>
      )}
      {err && <p className="mt-1 text-[11px] text-red-500">{err}</p>}
    </div>
  );
}

/** Everywhere, or only while one app is in front. */
export function AppScope({
  app,
  appName,
  onChange,
}: {
  app: string | null;
  appName: string | null;
  onChange: (app: string | null, name: string | null) => void;
}) {
  const scoped = app !== null;

  return (
    <div>
      <div className="flex items-center gap-3">
        <label className="flex cursor-pointer items-center gap-1.5">
          <input type="radio" checked={!scoped} onChange={() => onChange(null, null)} className="accent-[var(--color-accent)]" />
          {t("gesture.scope.everywhere")}
        </label>
        <label className="flex cursor-pointer items-center gap-1.5">
          <input
            type="radio"
            checked={scoped}
            onChange={() => onChange(app ?? "", appName)}
            className="accent-[var(--color-accent)]"
          />
          {t("gesture.scope.one_app")}
        </label>
      </div>
      {scoped && (
        <div className="mt-1.5">
          {app ? (
            <span className="text-[var(--color-muted)]">
              {appName ?? app} <span className="font-mono text-[10px]">({app})</span>
            </span>
          ) : (
            <span className="text-[11px] text-[var(--color-muted)]">{t("gesture.scope.search_hint")}</span>
          )}
          <AppSearch onPick={(id, name) => onChange(id, name)} />
        </div>
      )}
    </div>
  );
}
