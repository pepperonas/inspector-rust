import { useEffect, useState } from "react";
import { servicesList, servicesRefresh, type ServiceView } from "../lib/ipc";
import { t, useT } from "../lib/i18n";

const button =
  "md3-press rounded-md border border-[var(--color-border)] px-2.5 py-1 text-[11px] disabled:opacity-40";

/** Settings → macOS services: what the Finder's Services menu offers. */
export function ServicesSection() {
  useT();
  const [list, setList] = useState<ServiceView[] | null>(null);
  const [busy, setBusy] = useState(false);
  const [note, setNote] = useState<string | null>(null);

  useEffect(() => {
    servicesList()
      .then(setList)
      .catch(() => setList([]));
  }, []);

  const refresh = async (open: boolean) => {
    setBusy(true);
    setNote(null);
    try {
      await servicesRefresh(open);
      if (!open) setNote(t("set.services.refreshed"));
    } catch (e) {
      setNote(String(e));
    } finally {
      setBusy(false);
    }
  };

  if (!list) return <p className="text-[12px] text-[var(--color-muted)]">{t("common.loading")}</p>;

  return (
    <div data-testid="services-section">
      <p className="mb-2 text-[11px] text-[var(--color-muted)]">{t("set.services.help")}</p>
      <ul className="flex flex-col gap-1.5">
        {list.map((s) => (
          <li key={s.id} className="rounded-md border border-[var(--color-border)] px-2.5 py-1.5 text-[12px]">
            <div className="font-medium">{s.title}</div>
            <div className="text-[11px] text-[var(--color-muted)]">{s.description}</div>
          </li>
        ))}
      </ul>
      <div className="mt-3 flex flex-wrap items-center gap-2">
        <button type="button" disabled={busy} onClick={() => void refresh(true)} className={button}>
          {t("set.services.open")}
        </button>
        <button type="button" disabled={busy} onClick={() => void refresh(false)} className={button}>
          {t("set.services.refresh")}
        </button>
        {note && <span className="text-[11px] text-[var(--color-muted)]">{note}</span>}
      </div>
    </div>
  );
}
