/**
 * `adb` — Android in the preview column (v0.119.0, rebuilt v0.284.0).
 *
 * Five views behind numbered chips — Gerät · Steuern · Fernbedienung · Apps ·
 * Koppeln (⌘1…⌘5) — under one device line. A typed argument opens a view or
 * asks for an action (`adb spiegeln`, `adb installieren`); App bumps
 * `request.n` on every Enter so the same request can run twice. APK files
 * dropped anywhere on the panel are installed on the selected phone.
 *
 * The views live in components/adb/; the command forms in Rust (adb/*.rs).
 */
import { useCallback, useEffect, useRef, useState } from "react";
import { RefreshCw, Smartphone } from "lucide-react";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import { adbDashboard, setSuppressHide } from "../lib/ipc";
import {
  ADB_VIEWS,
  adbErrorText,
  adbInstall,
  installable,
  VIEW_LABEL,
  type AdbAction,
  type AdbDashboardFull,
  type AdbView,
} from "../lib/adb-tools";
import {
  adbOverview,
  adbSelect,
  offlineRemembered,
  phoneLabel,
  pickSerial,
  EVENT_DEVICES,
  type AdbOverview,
  type RememberedPhone,
} from "../lib/adb-pair";
import { isTyping, withMod } from "../lib/panel-keys";
import { t, useT } from "../lib/i18n";
import { SetupCard } from "./adb/ui";
import { AdbDeviceView } from "./adb/AdbDeviceView";
import { AdbControlView } from "./adb/AdbControlView";
import { AdbRemoteView } from "./adb/AdbRemoteView";
import { AdbAppsView } from "./adb/AdbAppsView";
import { AdbConnectView } from "./adb/AdbConnectView";

export type { AdbView } from "../lib/adb-tools";

const POLL_MS = 5000;

export interface AdbRequest {
  view: AdbView;
  action?: AdbAction;
  /** Changes on every Enter, so the same request runs again. */
  n: number;
}

export function AdbPanel({ request, focused, onExit }: {
  request: AdbRequest;
  focused: boolean;
  onExit: () => void;
}) {
  useT();
  const [status, setStatus] = useState<AdbOverview | null>(null);
  const [serial, setSerial] = useState<string | null>(null);
  const [view, setView] = useState<AdbView>(request.view);
  const [dash, setDash] = useState<AdbDashboardFull | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const [note, setNote] = useState<string | null>(null);
  const [dragOver, setDragOver] = useState(false);
  const [installing, setInstalling] = useState(false);
  const aliveRef = useRef(true);
  const autoPairedRef = useRef(false);
  const serialRef = useRef<string | null>(null);
  useEffect(() => {
    serialRef.current = serial;
  }, [serial]);

  // A new request (Enter on `adb <word>`) switches the view.
  useEffect(() => {
    setView(request.view);
  }, [request.view, request.n]);

  const flash = useCallback((msg: string) => {
    setNote(msg);
    window.setTimeout(() => setNote((n) => (n === msg ? null : n)), 3000);
  }, []);

  const refreshStatus = useCallback(() => {
    adbOverview()
      .then((s) => {
        if (!aliveRef.current) return;
        setStatus(s);
        setErr(null);
        setSerial((cur) => pickSerial(s.devices, cur, s.selected));
        if (s.found && s.devices.length === 0 && !autoPairedRef.current) {
          autoPairedRef.current = true;
          setView((v) => (v === "device" ? "connect" : v));
        }
      })
      .catch((e) => aliveRef.current && setErr(String(e)));
  }, []);

  useEffect(() => {
    aliveRef.current = true;
    refreshStatus();
    const id = window.setInterval(refreshStatus, POLL_MS);
    let off: (() => void) | undefined;
    void listen(EVENT_DEVICES, () => refreshStatus()).then((u) => {
      if (aliveRef.current) off = u;
      else u();
    });
    return () => {
      aliveRef.current = false;
      window.clearInterval(id);
      off?.();
    };
  }, [refreshStatus]);

  const pick = useCallback((s: string) => {
    setSerial(s);
    setDash(null);
    void adbSelect(s).catch(() => undefined);
  }, []);

  const device = status?.devices.find((d) => d.serial === serial) ?? null;
  const ready = device?.state === "device" && !!serial;

  // Dashboard: on the device view, and once for the header line elsewhere.
  useEffect(() => {
    if (!ready || !serial) return;
    let stale = false;
    const tick = () =>
      adbDashboard(serial)
        .then((d) => !stale && aliveRef.current && setDash(d as AdbDashboardFull))
        .catch(() => undefined);
    void tick();
    if (view !== "device") return () => void (stale = true);
    const id = window.setInterval(tick, POLL_MS);
    return () => {
      stale = true;
      window.clearInterval(id);
    };
  }, [view, serial, ready]);

  const install = useCallback(
    (paths: string[]) => {
      const s = serialRef.current;
      if (!s) return flash(t("adb.no_device_connected"));
      if (!installable(paths)) return flash(t("adb.inst.no_apk"));
      setInstalling(true);
      flash(t("adb.apps.installing"));
      adbInstall(s, paths)
        .then(() => flash(t("adb.apps.installed_ok")))
        .catch((e) => flash(adbErrorText(e)))
        .finally(() => aliveRef.current && setInstalling(false));
    },
    [flash],
  );

  const pickAndInstall = useCallback(async () => {
    const { open } = await import("@tauri-apps/plugin-dialog");
    await setSuppressHide(true).catch(() => undefined);
    try {
      const picked = await open({
        multiple: true,
        filters: [{ name: "Android", extensions: ["apk", "apks", "apkm", "xapk"] }],
      });
      const paths = Array.isArray(picked) ? picked : picked ? [picked] : [];
      if (paths.length > 0) install(paths);
    } finally {
      await setSuppressHide(false).catch(() => undefined);
    }
  }, [install]);

  // `adb installieren` opens the picker once per Enter.
  useEffect(() => {
    if (request.n > 0 && request.action === "install") void pickAndInstall();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [request.n]);

  // Drop APKs anywhere on the popup. Dragging from Finder steals focus, so the
  // popup is pinned for the drag (the snippets/2FA pattern).
  useEffect(() => {
    let cancelled = false;
    let unlisten: (() => void) | undefined;
    void getCurrentWebviewWindow()
      .onDragDropEvent((event) => {
        const p = event.payload;
        if (p.type === "enter" || p.type === "over") {
          void setSuppressHide(true).catch(() => undefined);
          setDragOver(true);
        } else if (p.type === "leave") {
          setDragOver(false);
          void setSuppressHide(false).catch(() => undefined);
        } else if (p.type === "drop") {
          setDragOver(false);
          void setSuppressHide(false).catch(() => undefined);
          install(p.paths);
        }
      })
      .then((u) => (cancelled ? u() : (unlisten = u)));
    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, [install]);

  // Keys: Esc leaves, ⌘1…⌘5 switch views (bare digits too, when not typing).
  useEffect(() => {
    if (!focused) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        e.stopPropagation();
        onExit();
        return;
      }
      if (isTyping(e) && !withMod(e)) return;
      const i = Number(e.key) - 1;
      if (Number.isInteger(i) && i >= 0 && i < ADB_VIEWS.length) {
        e.preventDefault();
        setView(ADB_VIEWS[i]);
      }
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [focused, onExit]);

  return (
    <div className="relative flex h-full flex-col gap-3 overflow-y-auto p-4 text-[var(--color-fg)] [contain:paint]" data-testid="adb-panel">
      {dragOver && (
        <div className="pointer-events-none absolute inset-2 z-10 flex items-center justify-center rounded-xl border-2 border-dashed border-[var(--color-accent)] bg-[var(--color-bg)]/80 text-[12px] font-medium">
          {t("adb.apps.drop_here")}
        </div>
      )}
      <div className="flex items-center justify-between gap-2">
        <div className="flex min-w-0 items-center gap-2 text-[13px] font-medium">
          <Smartphone size={15} className="shrink-0 text-[var(--color-accent)]" />
          <span className="truncate">
            {device ? phoneLabel(device, status?.remembered ?? []) : "Android"}
          </span>
          {device && (
            <span className="shrink-0 text-[11px] font-normal text-[var(--color-muted)]">
              {device.wifi ? "WLAN" : "USB"}
              {dash?.battery_level != null ? ` · ${dash.battery_level} %` : ""}
            </span>
          )}
        </div>
        <button
          type="button"
          onClick={refreshStatus}
          title={t("adb.search_for_devices_again")}
          aria-label={t("adb.search_for_devices_again")}
          className="rounded-md p-1 text-[var(--color-muted)] hover:text-[var(--color-fg)]"
        >
          <RefreshCw size={13} />
        </button>
      </div>

      {status === null ? (
        <p className="text-[12px] text-[var(--color-muted)]">{t("adb.searching_for_devices")}</p>
      ) : !status.found ? (
        <SetupCard title={t("adb.adb_is_not_installed")} body={t("adb.brew_install_android_platform_tools")} />
      ) : (
        <>
          <DevicePicker status={status} serial={serial} onPick={pick} />
          <ViewChips view={view} onPick={setView} />
          {device?.state === "unauthorized" && (
            <SetupCard title={t("adb.device_not_authorized")} body={t("adb.on_the_phone_confirm_allow")} />
          )}
          {status.devices.length === 0 && view !== "connect" && (
            <SetupCard title={t("adb.no_device_connected")} body={t("adb.connect_the_phone_by_usb")} />
          )}
          {err && <p className="text-[11px] text-amber-500">{err}</p>}
          {note && (
            <p className="text-[11px] text-emerald-500" role="status">
              {note}
            </p>
          )}

          {view === "connect" && (
            <AdbConnectView
              status={status}
              onFlash={flash}
              onChanged={refreshStatus}
              onPaired={(s) => {
                pick(s);
                refreshStatus();
                setView("device");
              }}
            />
          )}
          {ready && serial && view === "device" && (
            <AdbDeviceView
              dash={dash}
              serial={serial}
              recording={status.recording}
              request={request.view === "device" ? request : { n: 0 }}
              onFlash={flash}
              onStatus={refreshStatus}
            />
          )}
          {ready && serial && view === "control" && <AdbControlView serial={serial} onFlash={flash} />}
          {ready && serial && view === "remote" && <AdbRemoteView serial={serial} onFlash={flash} />}
          {ready && serial && view === "apps" && (
            <AdbAppsView serial={serial} onFlash={flash} onInstall={() => void pickAndInstall()} installing={installing} />
          )}
        </>
      )}
      {focused && <p className="mt-auto pt-1 text-[11px] text-[var(--color-muted)]">{t("adb.keys_hint")}</p>}
    </div>
  );
}

function DevicePicker({ status, serial, onPick }: { status: AdbOverview; serial: string | null; onPick: (s: string) => void }) {
  const offline = offlineRemembered(status.remembered, status.devices);
  const label = (d: AdbOverview["devices"][number]) =>
    `${phoneLabel(d, status.remembered)}${d.wifi ? " · WLAN" : " · USB"}${d.state !== "device" ? ` (${d.state})` : ""}`;
  if (status.devices.length <= 1 && offline.length === 0) return null;
  return (
    <div className="flex flex-col gap-1">
      {status.devices.length > 1 && (
        <select
          value={serial ?? ""}
          onChange={(e) => onPick(e.target.value)}
          className="rounded-md border border-[var(--color-border)] bg-[var(--color-bg)] px-1.5 py-1 text-[11px] outline-none"
          aria-label={t("adb.choose_device")}
        >
          {status.devices.map((d) => (
            <option key={d.serial} value={d.serial}>
              {label(d)}
            </option>
          ))}
        </select>
      )}
      {offline.length > 0 && (
        <p className="text-[10px] text-[var(--color-muted)]" data-testid="adb-offline">
          {t("adbpair.offline_list", { names: offline.map(rememberedName).join(", ") })}
        </p>
      )}
    </div>
  );
}

function rememberedName(r: RememberedPhone): string {
  return r.name || r.model;
}

function ViewChips({ view, onPick }: { view: AdbView; onPick: (v: AdbView) => void }) {
  return (
    <div className="flex flex-wrap items-center gap-1" role="tablist">
      {ADB_VIEWS.map((v, i) => (
        <button
          key={v}
          type="button"
          role="tab"
          aria-selected={view === v}
          onClick={() => onPick(v)}
          title={`⌘${i + 1}`}
          className={
            "rounded-full px-2.5 py-0.5 text-[11px] transition-colors " +
            (view === v
              ? "bg-[var(--color-accent)] font-medium text-[var(--color-accent-fg)]"
              : "border border-[var(--color-border)] text-[var(--color-muted)] hover:text-[var(--color-fg)]")
          }
        >
          {t(VIEW_LABEL[v])}
        </button>
      ))}
    </div>
  );
}
