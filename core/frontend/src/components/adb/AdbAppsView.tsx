/** `adb` → Apps: list with version/date, actions, permissions, backup, install. */
import { useEffect, useMemo, useState } from "react";
import { Archive, Download, Info, Play, Shield, Trash2, XCircle } from "lucide-react";
import { adbAppAction, adbPackages } from "../../lib/ipc";
import { filterPackages } from "../../lib/adb";
import {
  adbApkBackup,
  adbAppDetails,
  adbAppExtra,
  adbBgRestricted,
  adbErrorText,
  adbPermissions,
  adbPermissionSet,
  permissionShort,
  type AppDetails,
  type Permission,
} from "../../lib/adb-tools";
import { t, useT } from "../../lib/i18n";
import { Btn, Card, Switch, TwoStep, inputCls } from "./ui";

const LIST_MAX = 150;

export function AdbAppsView({ serial, onFlash, onInstall, installing }: {
  serial: string;
  onFlash: (m: string) => void;
  /** Opens the file picker and installs (the panel owns install + drop). */
  onInstall: () => void;
  installing: boolean;
}) {
  useT();
  const [pkgs, setPkgs] = useState<string[] | null>(null);
  const [details, setDetails] = useState<AppDetails | null>(null);
  const [query, setQuery] = useState("");
  const [system, setSystem] = useState(false);
  const [sel, setSel] = useState<string | null>(null);
  const [reload, setReload] = useState(0);

  useEffect(() => {
    let off = false;
    setPkgs(null);
    adbPackages(serial, system)
      .then((p) => !off && setPkgs(p))
      .catch((e) => onFlash(adbErrorText(e)));
    // Versions and dates take a few seconds; the list shows first.
    adbAppDetails(serial)
      .then((d) => !off && setDetails(d))
      .catch(() => undefined);
    return () => {
      off = true;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [serial, system, reload]);

  const matches = useMemo(() => (pkgs ? filterPackages(pkgs, query) : []), [pkgs, query]);
  const shown = matches.slice(0, LIST_MAX);
  const disabled = useMemo(() => new Set(details?.disabled ?? []), [details]);

  return (
    <>
      <div className="flex items-center gap-1.5">
        <input
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          onKeyDown={(e) => e.stopPropagation()}
          placeholder={t("adb.search_packages")}
          className={inputCls}
        />
        <label className="flex shrink-0 items-center gap-1 text-[10px] text-[var(--color-muted)]">
          <input type="checkbox" checked={system} onChange={(e) => setSystem(e.target.checked)} className="accent-[var(--color-accent)]" />
          {t("adb.system")}
        </label>
        <Btn icon={<Download size={12} />} label={installing ? t("adb.apps.installing") : t("adb.apps.install")} disabled={installing} onClick={onInstall} />
      </div>
      <p className="-mt-1 text-[10px] text-[var(--color-muted)]">{t("adb.apps.drop_hint")}</p>

      {pkgs === null ? (
        <p className="text-[12px] text-[var(--color-muted)]">{t("adb.loading_packages")}</p>
      ) : (
        <div className="max-h-56 overflow-y-auto rounded-xl border border-[var(--color-border)] [contain:content]">
          {shown.map((p) => {
            const d = details?.details[p];
            return (
              <button
                key={p}
                type="button"
                onClick={() => setSel(p === sel ? null : p)}
                className={
                  "flex w-full items-baseline gap-2 px-2 py-1 text-left text-[11px] " +
                  (p === sel ? "bg-[var(--color-accent)] text-[var(--color-accent-fg)]" : "hover:bg-[var(--color-border)]")
                }
              >
                <span className={"min-w-0 flex-1 truncate font-[var(--font-mono)] " + (disabled.has(p) ? "line-through opacity-60" : "")}>{p}</span>
                {d?.version && <span className="shrink-0 text-[10px] opacity-70 tabular-nums">{d.version}</span>}
              </button>
            );
          })}
          {shown.length === 0 && <p className="p-2 text-[11px] text-[var(--color-muted)]">{t("adb.no_matches")}</p>}
        </div>
      )}
      {matches.length > LIST_MAX && <p className="text-[10px] text-[var(--color-muted)]">{t("adb.too_many", { n: matches.length })}</p>}

      {sel && (
        <AppCard
          key={sel}
          serial={serial}
          pkg={sel}
          detail={details?.details[sel]}
          disabled={disabled.has(sel)}
          onFlash={onFlash}
          onChanged={() => setReload((n) => n + 1)}
          onGone={() => {
            setSel(null);
            setReload((n) => n + 1);
          }}
        />
      )}
    </>
  );
}

function AppCard({ serial, pkg, detail, disabled, onFlash, onChanged, onGone }: {
  serial: string;
  pkg: string;
  detail?: { version: string; installed: string; updated: string };
  disabled: boolean;
  onFlash: (m: string) => void;
  onChanged: () => void;
  onGone: () => void;
}) {
  const [bg, setBg] = useState<boolean | null>(null);
  const [perms, setPerms] = useState<Permission[] | null>(null);
  const [permsOpen, setPermsOpen] = useState(false);
  const [backing, setBacking] = useState(false);
  const err = (e: unknown) => onFlash(adbErrorText(e));

  useEffect(() => {
    adbBgRestricted(serial, pkg).then(setBg).catch(() => setBg(null));
  }, [serial, pkg]);
  useEffect(() => {
    if (permsOpen && perms === null) adbPermissions(serial, pkg).then(setPerms).catch(err);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [permsOpen]);

  const run = (action: string, done?: () => void) =>
    adbAppAction(serial, action, pkg)
      .then(() => {
        onFlash(t("adb.apps.done", { pkg }));
        done?.();
      })
      .catch(err);
  const extra = (action: string, done?: () => void) =>
    adbAppExtra(serial, action, pkg)
      .then(() => done?.())
      .catch(err);

  return (
    <Card>
      <p className="truncate font-[var(--font-mono)] text-[11px] font-medium" title={pkg}>{pkg}</p>
      {detail && (detail.version || detail.installed) && (
        <p className="mt-0.5 text-[10px] text-[var(--color-muted)]">
          {detail.version && `${t("adb.apps.version")} ${detail.version}`}
          {detail.installed && ` · ${t("adb.apps.installed")} ${detail.installed.slice(0, 10)}`}
          {detail.updated && detail.updated !== detail.installed && ` · ${t("adb.apps.updated")} ${detail.updated.slice(0, 10)}`}
        </p>
      )}
      <div className="mt-2 flex flex-wrap gap-1.5">
        <Btn icon={<Play size={11} />} label={t("adb.launch")} onClick={() => void run("launch")} />
        <Btn icon={<XCircle size={11} />} label={t("adb.stop")} onClick={() => void run("stop")} />
        <Btn icon={<Info size={11} />} label={t("adb.apps.info")} title={t("adb.apps.info_hint")} onClick={() => void extra("info")} />
        <Btn
          icon={<Archive size={11} />}
          label={backing ? t("adb.apps.backing_up") : t("adb.apps.backup")}
          disabled={backing}
          onClick={() => {
            setBacking(true);
            adbApkBackup(serial, pkg)
              .then((p) => onFlash(t("adb.apps.backed_up", { file: p.split("/").pop() ?? p })))
              .catch(err)
              .finally(() => setBacking(false));
          }}
        />
      </div>
      <div className="mt-2 grid grid-cols-2 gap-1.5">
        <Switch
          label={t("adb.apps.enabled")}
          value={!disabled}
          onChange={(on) => void run(on ? "enable" : "disable", onChanged)}
        />
        <Switch
          label={t("adb.apps.background")}
          hint={t("adb.apps.background_hint")}
          value={bg === null ? null : !bg}
          onChange={(allow) =>
            void extra(allow ? "allow_bg" : "restrict_bg", () => adbBgRestricted(serial, pkg).then(setBg).catch(() => undefined))
          }
        />
      </div>

      <button
        type="button"
        onClick={() => setPermsOpen((o) => !o)}
        aria-expanded={permsOpen}
        className="mt-2 flex items-center gap-1.5 text-[11px] text-[var(--color-muted)] hover:text-[var(--color-fg)]"
      >
        <Shield size={11} /> {t("adb.apps.permissions")}
      </button>
      {permsOpen && (
        <div className="mt-1.5 flex flex-col gap-1" data-testid="adb-perms">
          {perms === null && <p className="text-[10px] text-[var(--color-muted)]">{t("adb.reading_device")}</p>}
          {perms?.length === 0 && <p className="text-[10px] text-[var(--color-muted)]">{t("adb.apps.no_permissions")}</p>}
          {perms?.map((p) =>
            p.runtime ? (
              <Switch
                key={p.name}
                label={permissionShort(p.name)}
                hint={p.name}
                value={p.granted}
                onChange={(g) => adbPermissionSet(serial, pkg, p.name, g).then(setPerms).catch(err)}
              />
            ) : (
              <p key={p.name} className="flex justify-between px-2 text-[10px] text-[var(--color-muted)]" title={t("adb.apps.install_permission")}>
                <span className="truncate">{permissionShort(p.name)}</span>
                <span>{p.granted ? "✓" : "—"}</span>
              </p>
            ),
          )}
        </div>
      )}

      <div className="mt-2 flex flex-wrap gap-1.5 border-t border-[var(--color-border)] pt-2">
        <TwoStep label={t("adb.clear_data")} armed={t("adb.apps.armed_clear")} onConfirm={() => void run("clear")} />
        <TwoStep
          icon={<Trash2 size={11} />}
          label={t("adb.uninstall")}
          armed={t("adb.apps.armed_uninstall")}
          testId="adb-uninstall"
          onConfirm={() => void run("uninstall", onGone)}
        />
        <TwoStep
          label={t("adb.apps.uninstall_keep")}
          armed={t("adb.apps.armed_uninstall")}
          onConfirm={() => void extra("uninstall_keep", onGone)}
        />
      </div>
    </Card>
  );
}
