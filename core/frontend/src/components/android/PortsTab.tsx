/** Network & ports tab of the Android-Werkbank (v0.288.0). */
import { useCallback, useEffect, useState } from "react";
import { ArrowLeft, ArrowRight, Copy, ExternalLink, Globe, RefreshCw, X } from "lucide-react";
import { openUrl } from "@tauri-apps/plugin-opener";
import { portsAdd, portsInfo, portsRemove, tcpSpec, type NetInfo, type Rule } from "../../lib/adb-work";
import { t, useT } from "../../lib/i18n";

function errText(e: unknown): string {
  return String(e) === "adb.ports.bad_spec" ? t("adb.pt.err.bad_spec") : String(e);
}

export function PortsTab({ serial }: { serial: string | null }) {
  useT();
  const [info, setInfo] = useState<NetInfo | null>(null);
  const [loading, setLoading] = useState(false);
  const [note, setNote] = useState<string | null>(null);
  const [fwd, setFwd] = useState({ mac: "", phone: "" });
  const [rev, setRev] = useState({ phone: "", mac: "" });
  const [devtoolsPort, setDevtoolsPort] = useState<string | null>(null);

  const load = useCallback(() => {
    if (!serial) return;
    setLoading(true);
    portsInfo(serial)
      .then(setInfo)
      .catch((e) => setNote(errText(e)))
      .finally(() => setLoading(false));
  }, [serial]);
  useEffect(load, [load]);

  const add = (reverse: boolean, local: string | null, remote: string | null) => {
    if (!serial) return Promise.resolve(null);
    if (!local || !remote) {
      setNote(t("adb.pt.err.bad_spec"));
      return Promise.resolve(null);
    }
    setNote(null);
    return portsAdd(serial, reverse, local, remote)
      .then((l) => {
        load();
        return l;
      })
      .catch((e) => {
        setNote(errText(e));
        return null;
      });
  };
  const remove = (reverse: boolean, r: Rule) => {
    if (!serial) return;
    portsRemove(serial, reverse, r.local)
      .then(load)
      .catch((e) => setNote(errText(e)));
  };

  const inspect = (socket: string) =>
    void add(false, "tcp:0", `localabstract:${socket}`).then((l) => {
      if (l) setDevtoolsPort(l.replace("tcp:", ""));
    });

  if (!serial) return <p className="p-3 text-[12px] text-[var(--color-muted)]">{t("adb.no_device_connected")}</p>;

  const phoneSpec = (s: string) => (s.trim().startsWith("localabstract:") ? s.trim() : tcpSpec(s));

  return (
    <div className="flex h-full flex-col overflow-auto text-[12px]">
      <div className="flex items-center gap-2 border-b border-[var(--color-border)] px-3 py-2">
        <Globe size={13} className="text-[var(--color-accent)]" />
        <span className="font-medium">{t("adb.pt.title")}</span>
        <button type="button" aria-label={t("adb.fs.refresh")} title={t("adb.fs.refresh")} onClick={load} className="ml-auto rounded p-1 hover:bg-[var(--color-surface)]">
          <RefreshCw size={13} className={loading ? "animate-spin" : ""} />
        </button>
      </div>
      {note && <p className="px-3 pt-1 text-[11px] text-amber-500">{note}</p>}

      <Section title={t("adb.pt.addresses")}>
        {info?.addresses.length ? (
          info.addresses.map((a) => (
            <div key={`${a.iface}${a.addr}`} className="flex items-center gap-2 font-[var(--font-mono)] text-[11px]">
              <span className="w-16 text-[var(--color-muted)]">{a.iface}</span>
              <span className="w-10 text-[var(--color-muted)]">{a.family === "inet" ? "IPv4" : "IPv6"}</span>
              <span>{a.addr}</span>
              <span className="text-[var(--color-muted)]">{a.scope}</span>
              <button type="button" aria-label={t("adb.sh.copy")} onClick={() => void navigator.clipboard.writeText(a.addr.split("/")[0])} className="rounded p-0.5 hover:text-[var(--color-accent)]">
                <Copy size={11} />
              </button>
            </div>
          ))
        ) : (
          <Muted>{t("adb.pt.none")}</Muted>
        )}
      </Section>

      <Section title={t("adb.pt.forwards")} hint={t("adb.pt.forwards_hint")}>
        <Rules rules={info?.forwards ?? []} arrow={<ArrowRight size={11} />} onRemove={(r) => remove(false, r)} />
        <div className="mt-1 flex items-center gap-1.5">
          <PortInput value={fwd.mac} onChange={(mac) => setFwd({ ...fwd, mac })} label={t("adb.pt.mac_port")} />
          <ArrowRight size={11} />
          <PortInput value={fwd.phone} onChange={(phone) => setFwd({ ...fwd, phone })} label={t("adb.pt.phone_port_or_socket")} wide />
          <AddBtn onClick={() => void add(false, tcpSpec(fwd.mac, true), phoneSpec(fwd.phone)).then((l) => l && setFwd({ mac: "", phone: "" }))} />
        </div>
      </Section>

      <Section title={t("adb.pt.reverses")} hint={t("adb.pt.reverses_hint")}>
        <Rules rules={info?.reverses ?? []} arrow={<ArrowLeft size={11} />} onRemove={(r) => remove(true, r)} />
        <div className="mt-1 flex items-center gap-1.5">
          <PortInput value={rev.phone} onChange={(phone) => setRev({ ...rev, phone })} label={t("adb.pt.phone_port")} />
          <ArrowLeft size={11} />
          <PortInput value={rev.mac} onChange={(mac) => setRev({ ...rev, mac })} label={t("adb.pt.mac_port")} />
          <AddBtn onClick={() => void add(true, tcpSpec(rev.phone), tcpSpec(rev.mac)).then((l) => l && setRev({ phone: "", mac: "" }))} />
        </div>
      </Section>

      <Section title={t("adb.pt.devtools")} hint={t("adb.pt.devtools_hint")}>
        {info?.devtools.length ? (
          info.devtools.map((s) => (
            <div key={s} className="flex items-center gap-2 font-[var(--font-mono)] text-[11px]">
              <span className="flex-1 truncate">{s}</span>
              <button
                type="button"
                onClick={() => inspect(s)}
                className="rounded-md border border-[var(--color-border)] px-2 py-0.5 font-sans text-[11px] hover:text-[var(--color-accent)]"
              >
                {t("adb.pt.forward_devtools")}
              </button>
            </div>
          ))
        ) : (
          <Muted>{t("adb.pt.no_devtools")}</Muted>
        )}
        {devtoolsPort && (
          <div className="mt-1.5 rounded-md bg-[var(--color-surface)] px-2 py-1.5 text-[11px]" data-testid="pt-devtools-ready">
            {t("adb.pt.devtools_ready", { port: devtoolsPort })}
            <div className="mt-1 flex gap-1.5">
              <button
                type="button"
                onClick={() => void navigator.clipboard.writeText(`localhost:${devtoolsPort}`)}
                className="flex items-center gap-1 rounded border border-[var(--color-border)] px-1.5 hover:text-[var(--color-accent)]"
              >
                <Copy size={11} /> localhost:{devtoolsPort}
              </button>
              <button
                type="button"
                onClick={() => void openUrl(`http://localhost:${devtoolsPort}/json/list`)}
                className="flex items-center gap-1 rounded border border-[var(--color-border)] px-1.5 hover:text-[var(--color-accent)]"
              >
                <ExternalLink size={11} /> {t("adb.pt.open_targets")}
              </button>
            </div>
          </div>
        )}
      </Section>
    </div>
  );
}

function Section({ title, hint, children }: { title: string; hint?: string; children: React.ReactNode }) {
  return (
    <section className="border-b border-[var(--color-border)] px-3 py-2">
      <h3 className="text-[11px] font-semibold uppercase tracking-wide text-[var(--color-muted)]">{title}</h3>
      {hint && <p className="mb-1 text-[11px] text-[var(--color-muted)]">{hint}</p>}
      <div className="flex flex-col gap-1">{children}</div>
    </section>
  );
}

function Muted({ children }: { children: React.ReactNode }) {
  return <p className="text-[11px] text-[var(--color-muted)]">{children}</p>;
}

function Rules({ rules, arrow, onRemove }: { rules: Rule[]; arrow: React.ReactNode; onRemove: (r: Rule) => void }) {
  if (rules.length === 0) return <Muted>{t("adb.pt.none")}</Muted>;
  return (
    <>
      {rules.map((r) => (
        <div key={`${r.local}${r.remote}`} className="flex items-center gap-2 font-[var(--font-mono)] text-[11px]">
          <span>{r.local}</span>
          {arrow}
          <span className="flex-1 truncate">{r.remote}</span>
          <button type="button" aria-label={t("adb.pt.remove")} title={t("adb.pt.remove")} onClick={() => onRemove(r)} className="rounded p-0.5 hover:text-red-400">
            <X size={12} />
          </button>
        </div>
      ))}
    </>
  );
}

function PortInput({ value, onChange, label, wide }: { value: string; onChange: (v: string) => void; label: string; wide?: boolean }) {
  return (
    <input
      value={value}
      onChange={(e) => onChange(e.target.value)}
      placeholder={label}
      aria-label={label}
      className={(wide ? "w-56 " : "w-28 ") + "rounded border border-[var(--color-border)] bg-[var(--color-bg)] px-1.5 py-0.5 font-[var(--font-mono)] text-[11px]"}
    />
  );
}

function AddBtn({ onClick }: { onClick: () => void }) {
  return (
    <button type="button" onClick={onClick} className="rounded-md bg-[var(--color-accent)] px-2 py-0.5 text-[11px] text-[var(--color-accent-fg)]">
      {t("adb.pt.add")}
    </button>
  );
}
