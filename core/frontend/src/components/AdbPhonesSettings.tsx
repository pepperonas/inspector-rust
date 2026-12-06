import { useEffect, useState } from "react";
import {
  adbForget,
  adbOverview,
  adbRename,
  getAdbAutoReconnect,
  setAdbAutoReconnect,
  type RememberedPhone,
} from "../lib/adb-pair";
import { ConfirmButton } from "./ConfirmButton";
import { useT } from "../lib/i18n";

/** Settings → Android: phones paired without a cable, and the reconnect switch. */
export function AdbPhonesSettings() {
  const t = useT();
  const [phones, setPhones] = useState<RememberedPhone[] | null>(null);
  const [auto, setAuto] = useState(false);
  const [err, setErr] = useState<string | null>(null);

  useEffect(() => {
    let alive = true;
    adbOverview()
      .then((o) => alive && setPhones(o.remembered))
      .catch(() => alive && setPhones([]));
    getAdbAutoReconnect()
      .then((v) => alive && setAuto(v))
      .catch(() => undefined);
    return () => {
      alive = false;
    };
  }, []);

  const run = (p: Promise<RememberedPhone[]>) =>
    p.then((l) => {
      setPhones(l);
      setErr(null);
    }).catch((e) => setErr(String(e)));

  return (
    <div className="mt-3 flex flex-col gap-2 text-[12px]" data-testid="adb-phones">
      <p className="font-medium">{t("set.adb.remembered")}</p>
      <p className="text-[11px] text-[var(--color-muted)]">{t("set.adb.remembered_hint")}</p>
      {phones !== null && phones.length === 0 && (
        <p className="text-[11px] text-[var(--color-muted)]">{t("set.adb.none")}</p>
      )}
      {phones?.map((p) => (
        <div key={p.guid} className="flex items-center gap-2">
          <input
            defaultValue={p.name}
            placeholder={p.model}
            aria-label={t("set.adb.rename")}
            onBlur={(e) => {
              if (e.target.value.trim() !== p.name) void run(adbRename(p.guid, e.target.value));
            }}
            onKeyDown={(e) => {
              if (e.key === "Enter") (e.target as HTMLInputElement).blur();
            }}
            style={{ width: 160 }}
            className="rounded border border-[var(--color-border)] bg-[var(--color-bg)] px-2 py-0.5 text-[12px]"
          />
          <span className="flex-1 truncate font-[var(--font-mono)] text-[10px] text-[var(--color-muted)]" title={p.guid}>
            {p.model} · {p.guid}
          </span>
          <ConfirmButton
            onConfirm={() => void run(adbForget(p.guid))}
            title={t("set.adb.forget")}
            className="rounded border border-[var(--color-border)] px-2 py-0.5 text-[11px] text-[var(--color-muted)] hover:text-red-500"
            armedClassName="rounded p-0.5 text-red-400 bg-red-400/10 opacity-100"
            armedLabel={t("set.adb.forget")}
          >
            {t("set.adb.forget")}
          </ConfirmButton>
        </div>
      ))}
      <label className="flex items-center gap-2">
        <input
          type="checkbox"
          checked={auto}
          onChange={(e) => {
            const v = e.target.checked;
            setAuto(v);
            void setAdbAutoReconnect(v).catch((er) => setErr(String(er)));
          }}
        />
        {t("set.adb.auto_reconnect")}
      </label>
      <p className="text-[11px] text-[var(--color-muted)]">{t("set.adb.auto_reconnect_hint")}</p>
      {err && <p className="text-[11px] text-red-500">{err}</p>}
    </div>
  );
}
