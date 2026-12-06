import { useCallback, useEffect, useRef, useState } from "react";
import {
  Smartphone,
  Camera,
  Video,
  RefreshCw,
  Wifi,
  Bluetooth,
  Plane,
  BellOff,
  Sun,
  Volume2,
  Lock,
  Moon,
  Play,
  Square,
  Trash2,
  XCircle,
} from "lucide-react";
import {
  adbDashboard,
  adbSet,
  adbKey,
  adbText,
  adbTap,
  adbSwipe,
  adbScreenshot,
  adbRecordStart,
  adbRecordStop,
  adbPackages,
  adbAppAction,
  adbWifiTcpip,
  adbWifiConnect,
  adbWifiDisconnect,
  type AdbStatus,
  type AdbDashboard,
} from "../lib/ipc";
import {
  NAV_KEYS,
  DPAD_KEYS,
  filterPackages,
  kbHuman,
  uptimeHuman,
  deviceLabel,
  validTap,
  validSwipe,
  textSendable,
} from "../lib/adb";
import { confirmDialog } from "../lib/confirm";
import { listen } from "@tauri-apps/api/event";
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
import { AdbPairView } from "./AdbPairView";
import { t, useT } from "../lib/i18n";

/**
 * `adb` — Android device control in the preview column (v0.119.0). The
 * popup-sized companion to ADBOSS: five views (Info · Steuern · Remote ·
 * Apps · WLAN) behind a chip row, preselectable via the command arg
 * (`adb remote` / `adb apps` / `adb wifi`). Enter-activated; the dashboard
 * polls every 5 s while visible (the ADBOSS default cadence).
 */
export type AdbView = "pair" | "info" | "control" | "remote" | "apps" | "wifi";

const POLL_MS = 5000;

export function AdbPanel({
  initialView,
  focused,
  onExit,
}: {
  initialView: AdbView;
  focused: boolean;
  onExit: () => void;
}) {
  useT();
  const [status, setStatus] = useState<AdbOverview | null>(null);
  const [serial, setSerial] = useState<string | null>(null);
  const [view, setView] = useState<AdbView>(initialView);
  const [dash, setDash] = useState<AdbDashboard | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const [note, setNote] = useState<string | null>(null);
  const aliveRef = useRef(true);
  const scrollRef = useRef<HTMLDivElement>(null);
  const autoPairedRef = useRef(false);

  // Device discovery — on mount + every poll (a plugged/unplugged phone must
  // surface without reopening the panel).
  const refreshStatus = useCallback(() => {
    adbOverview()
      .then((s) => {
        if (!aliveRef.current) return;
        setStatus(s);
        setErr(null);
        setSerial((cur) => pickSerial(s.devices, cur, s.selected));
        // Nothing connected and nothing asked for: start with pairing.
        if (s.found && s.devices.length === 0 && !autoPairedRef.current) {
          autoPairedRef.current = true;
          setView((v) => (v === "info" ? "pair" : v));
        }
      })
      .catch((e) => {
        if (aliveRef.current) setErr(String(e));
      });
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
    void adbSelect(s).catch(() => undefined);
  }, []);

  // Dashboard poll — only in the Info view, only with an authorized device.
  const device = status?.devices.find((d) => d.serial === serial) ?? null;
  const deviceReady = device?.state === "device";
  useEffect(() => {
    if (view !== "info" || !serial || !deviceReady) return;
    let stale = false;
    const tick = () => {
      adbDashboard(serial)
        .then((d) => {
          if (!stale && aliveRef.current) setDash(d);
        })
        .catch(() => undefined); // transient — keep the last reading
    };
    tick();
    const id = window.setInterval(tick, POLL_MS);
    return () => {
      stale = true;
      window.clearInterval(id);
    };
  }, [view, serial, deviceReady]);

  useEffect(() => {
    if (!focused) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        e.stopPropagation();
        onExit();
      }
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [focused, onExit]);

  const flash = (msg: string) => {
    setNote(msg);
    window.setTimeout(() => setNote((n) => (n === msg ? null : n)), 2500);
  };

  return (
    <div
      ref={scrollRef}
      className="flex h-full flex-col gap-3 overflow-y-auto p-4 text-[var(--color-fg)] [contain:paint]"
    >
      <div className="flex items-center justify-between gap-2">
        <div className="flex items-center gap-2 text-[13px] font-medium">
          <Smartphone size={15} className="text-[var(--color-accent)]" /> Android
        </div>
        <button
          type="button"
          onClick={refreshStatus}
          title={t("adb.search_for_devices_again")}
          className="rounded-md p-1 text-[var(--color-muted)] hover:text-[var(--color-fg)]"
        >
          <RefreshCw size={13} />
        </button>
      </div>

      {status === null ? (
        <p className="text-[12px] text-[var(--color-muted)]">{t("adb.searching_for_devices")}</p>
      ) : !status.found ? (
        <SetupCard
          title={t("adb.adb_is_not_installed")}
          body={t("adb.brew_install_android_platform_tools")}
        />
      ) : (
        <>
          <DevicePicker
            status={status}
            serial={serial}
            onPick={pick}
          />
          {device?.state === "unauthorized" && (
            <SetupCard
              title={t("adb.device_not_authorized")}
              body={t("adb.on_the_phone_confirm_allow")}
            />
          )}
          {status.devices.length === 0 && view !== "pair" && (
            <SetupCard
              title={t("adb.no_device_connected")}
              body={t("adb.connect_the_phone_by_usb")}
            />
          )}
          <ViewChips view={view} onPick={setView} />
          {err && <p className="text-[11px] text-amber-500">{err}</p>}
          {note && <p className="text-[11px] text-emerald-500">{note}</p>}

          {view === "pair" && (
            <AdbPairView
              onPaired={(s) => {
                pick(s);
                refreshStatus();
                setView("info");
              }}
            />
          )}
          {view === "info" && deviceReady && serial && (
            <InfoView dash={dash} recording={status.recording} serial={serial} onFlash={flash} onStatus={refreshStatus} />
          )}
          {view === "control" && deviceReady && serial && (
            <ControlView serial={serial} dash={dash} onFlash={flash} />
          )}
          {view === "remote" && deviceReady && serial && (
            <RemoteView serial={serial} onFlash={flash} />
          )}
          {view === "apps" && deviceReady && serial && (
            <AppsView serial={serial} onFlash={flash} />
          )}
          {view === "wifi" && <WifiView status={status} onFlash={flash} onChanged={refreshStatus} />}
        </>
      )}
      {focused && (
        <p className="mt-auto pt-1 text-[11px] text-[var(--color-muted)]">{t("adb.esc_closes")}</p>
      )}
    </div>
  );
}

function SetupCard({ title, body }: { title: string; body: string }) {
  return (
    <div className="rounded-xl border border-[var(--color-border)] p-3">
      <p className="text-[12px] font-medium">{title}</p>
      <p className="mt-1 text-[11px] leading-snug text-[var(--color-muted)]">{body}</p>
    </div>
  );
}

function DevicePicker({
  status,
  serial,
  onPick,
}: {
  status: AdbOverview;
  serial: string | null;
  onPick: (s: string) => void;
}) {
  const offline = offlineRemembered(status.remembered, status.devices);
  const label = (d: AdbStatus["devices"][number]) =>
    `${phoneLabel(d, status.remembered)}${d.wifi ? " · WLAN" : " · USB"}${d.state !== "device" ? ` (${d.state})` : ""}`;
  return (
    <div className="flex flex-col gap-1">
      {status.devices.length === 1 && (
        <p className="text-[11px] text-[var(--color-muted)]" title={status.devices[0].serial}>
          {label(status.devices[0])}
        </p>
      )}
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

const VIEWS: Array<{ id: AdbView; label: string }> = [
  { id: "pair", get label() { return t("adb.view.pair"); } },
  { id: "info", get label() { return t("adb.view.info"); } },
  { id: "control", get label() { return t("adb.view.control"); } },
  { id: "remote", get label() { return t("adb.view.remote"); } },
  { id: "apps", get label() { return t("adb.view.apps"); } },
  { id: "wifi", get label() { return t("adb.view.wifi"); } },
];

function ViewChips({ view, onPick }: { view: AdbView; onPick: (v: AdbView) => void }) {
  return (
    <div className="flex flex-wrap items-center gap-1">
      {VIEWS.map((v) => (
        <button
          key={v.id}
          type="button"
          onClick={() => onPick(v.id)}
          className={
            "rounded-full px-2.5 py-0.5 text-[11px] transition-colors " +
            (view === v.id
              ? "bg-[var(--color-accent)] font-medium text-[var(--color-accent-fg)]"
              : "border border-[var(--color-border)] text-[var(--color-muted)] hover:text-[var(--color-fg)]")
          }
        >
          {v.label}
        </button>
      ))}
    </div>
  );
}

// ── Info (dashboard + capture) ──────────────────────────────────────────────

function MiniBar({ pct, color }: { pct: number; color?: string }) {
  const p = Math.max(0, Math.min(100, pct));
  return (
    <div className="h-1.5 w-full overflow-hidden rounded-full bg-[var(--color-border)]">
      <div
        className="h-full rounded-full"
        style={{ width: `${p}%`, backgroundColor: color ?? "var(--color-accent)" }}
      />
    </div>
  );
}

function InfoView({
  dash,
  serial,
  recording,
  onFlash,
  onStatus,
}: {
  dash: AdbDashboard | null;
  serial: string;
  recording: boolean;
  onFlash: (m: string) => void;
  onStatus: () => void;
}) {
  const [busy, setBusy] = useState(false);
  if (!dash) return <p className="text-[12px] text-[var(--color-muted)]">{t("adb.reading_device")}</p>;
  const memPct = dash.mem_total_kb > 0 ? (dash.mem_used_kb / dash.mem_total_kb) * 100 : 0;
  const stPct =
    dash.storage_total_kb > 0 ? (dash.storage_used_kb / dash.storage_total_kb) * 100 : 0;
  const batColor =
    (dash.battery_level ?? 100) <= 20
      ? "#ef4444"
      : (dash.battery_level ?? 100) <= 50
        ? "#f59e0b"
        : "#22c55e";
  return (
    <>
      <div className="rounded-xl border border-[var(--color-border)] p-3 [contain:content]">
        <div className="flex items-center justify-between text-[12px]">
          <span className="font-medium">
            {dash.manufacturer} {dash.model}
          </span>
          <span className="text-[var(--color-muted)]">Android {dash.android_version}</span>
        </div>
        <div className="mt-1 grid grid-cols-2 gap-x-3 gap-y-0.5 text-[11px] text-[var(--color-muted)]">
          <span>SDK {dash.sdk}</span>
          <span className="truncate text-right" title={dash.build_id}>
            {dash.build_id}
          </span>
          <span>{dash.resolution || "—"} · {dash.dpi || "—"} dpi</span>
          <span className="text-right">{t("adb.uptime")} {uptimeHuman(dash.uptime_secs)}</span>
        </div>
      </div>

      {dash.battery_level != null && (
        <div className="rounded-xl border border-[var(--color-border)] p-3 [contain:content]">
          <div className="mb-1 flex items-center justify-between text-[11px]">
            <span>
              {t("adb.battery")} <span className="font-medium">{dash.battery_level}%</span>{" "}
              <span className="text-[var(--color-muted)]">· {dash.battery_status}</span>
            </span>
            <span className="text-[var(--color-muted)] tabular-nums">
              {dash.battery_temp_c != null ? `${dash.battery_temp_c.toFixed(1)} °C` : ""}
              {dash.battery_voltage_mv != null ? ` · ${(dash.battery_voltage_mv / 1000).toFixed(2)} V` : ""}
            </span>
          </div>
          <MiniBar pct={dash.battery_level} color={batColor} />
        </div>
      )}

      <div className="rounded-xl border border-[var(--color-border)] p-3 [contain:content]">
        <div className="mb-1 flex items-center justify-between text-[11px]">
          <span>RAM</span>
          <span className="text-[var(--color-muted)] tabular-nums">
            {kbHuman(dash.mem_used_kb)} / {kbHuman(dash.mem_total_kb)}
          </span>
        </div>
        <MiniBar pct={memPct} />
        <div className="mb-1 mt-2 flex items-center justify-between text-[11px]">
          <span>{t("adb.storage")}</span>
          <span className="text-[var(--color-muted)] tabular-nums">
            {kbHuman(dash.storage_used_kb)} / {kbHuman(dash.storage_total_kb)}
          </span>
        </div>
        <MiniBar pct={stPct} />
        <div className="mt-2 text-[11px] text-[var(--color-muted)]">
          {dash.wifi_ssid ? t("adb.wifi_ssid", { ssid: dash.wifi_ssid }) : "WLAN —"}
          {dash.ip ? ` · ${dash.ip}` : ""}
          {dash.rssi_dbm != null ? ` · ${dash.rssi_dbm} dBm` : ""}
        </div>
      </div>

      <div className="flex items-center gap-2">
        <button
          type="button"
          disabled={busy}
          onClick={() => {
            setBusy(true);
            adbScreenshot(serial)
              .then(() => onFlash(t("adb.screenshot_in_the_mac_clipboard")))
              .catch((e) => onFlash(String(e)))
              .finally(() => setBusy(false));
          }}
          className="flex items-center gap-1.5 rounded-md border border-[var(--color-border)] px-2.5 py-1 text-[11px] hover:text-[var(--color-accent)] disabled:opacity-40"
        >
          <Camera size={12} /> Screenshot
        </button>
        {recording ? (
          <button
            type="button"
            onClick={() => {
              adbRecordStop()
                .then((p) => {
                  onFlash(t("adb.rec_saved", { file: p.split("/").pop() ?? p }));
                  onStatus();
                })
                .catch((e) => onFlash(String(e)));
            }}
            className="flex items-center gap-1.5 rounded-md border border-red-500 px-2.5 py-1 text-[11px] text-red-500"
          >
            <Square size={12} /> {t("adb.stop_recording")}
          </button>
        ) : (
          <button
            type="button"
            onClick={() => {
              adbRecordStart(serial)
                .then(() => {
                  onFlash(t("adb.recording_device_display"));
                  onStatus();
                })
                .catch((e) => onFlash(String(e)));
            }}
            className="flex items-center gap-1.5 rounded-md border border-[var(--color-border)] px-2.5 py-1 text-[11px] hover:text-[var(--color-accent)]"
          >
            <Video size={12} /> {t("adb.record")}
          </button>
        )}
      </div>
    </>
  );
}

// ── Steuern (quick controls) ────────────────────────────────────────────────

function ControlView({
  serial,
  dash,
  onFlash,
}: {
  serial: string;
  dash: AdbDashboard | null;
  onFlash: (m: string) => void;
}) {
  const set = (what: string, value: number, label: string) => {
    adbSet(serial, what, value)
      .then(() => onFlash(`${label} ✓`))
      .catch((e) => onFlash(String(e)));
  };
  const [brightness, setBrightness] = useState<number>(dash?.brightness ?? 128);
  const [volMedia, setVolMedia] = useState<number>(dash?.volume_media ?? 7);
  const debRef = useRef<number | undefined>(undefined);
  const debounced = (fn: () => void) => {
    window.clearTimeout(debRef.current);
    debRef.current = window.setTimeout(fn, 250);
  };
  return (
    <>
      <div className="rounded-xl border border-[var(--color-border)] p-3">
        <p className="mb-2 text-[11px] font-medium">{t("adb.radios_modes")}</p>
        <div className="grid grid-cols-2 gap-1.5">
          <TogglePair icon={<Wifi size={12} />} label="WLAN" onOn={() => set("wifi", 1, "WLAN an")} onOff={() => set("wifi", 0, "WLAN aus")} />
          <TogglePair icon={<Bluetooth size={12} />} label={t("adb.bluetooth")} onOn={() => set("bluetooth", 1, "BT an")} onOff={() => set("bluetooth", 0, "BT aus")} />
          <TogglePair icon={<Plane size={12} />} label={t("adb.airplane_mode")} onOn={() => set("airplane", 1, "Flugmodus an")} onOff={() => set("airplane", 0, "Flugmodus aus")} />
          <TogglePair icon={<BellOff size={12} />} label={t("adb.do_not_disturb")} onOn={() => set("dnd", 1, "DND an")} onOff={() => set("dnd", 0, "DND aus")} />
        </div>
      </div>
      <div className="rounded-xl border border-[var(--color-border)] p-3">
        <div className="flex items-center gap-2 text-[11px]">
          <Sun size={12} className="shrink-0 text-[var(--color-muted)]" />
          <input
            type="range"
            min={0}
            max={255}
            value={brightness}
            onChange={(e) => {
              const v = Number(e.target.value);
              setBrightness(v);
              debounced(() => set("brightness", v, `Helligkeit ${v}`));
            }}
            className="w-full accent-[var(--color-accent)]"
            aria-label={t("adb.brightness")}
          />
          <span className="w-8 text-right tabular-nums">{brightness}</span>
        </div>
        <div className="mt-2 flex items-center gap-2 text-[11px]">
          <Volume2 size={12} className="shrink-0 text-[var(--color-muted)]" />
          <input
            type="range"
            min={0}
            max={15}
            value={volMedia}
            onChange={(e) => {
              const v = Number(e.target.value);
              setVolMedia(v);
              debounced(() => set("volume_media", v, `Medien-Lautstärke ${v}`));
            }}
            className="w-full accent-[var(--color-accent)]"
            aria-label={t("adb.media_volume")}
          />
          <span className="w-8 text-right tabular-nums">{volMedia}</span>
        </div>
      </div>
      <div className="flex items-center gap-1.5">
        <ActionBtn icon={<Sun size={12} />} label={t("adb.wake")} onClick={() => set("screen_wake", 0, "Display an")} />
        <ActionBtn icon={<Moon size={12} />} label={t("adb.screen_off")} onClick={() => set("screen_sleep", 0, "Display aus")} />
        <ActionBtn icon={<Lock size={12} />} label={t("adb.lock")} onClick={() => set("screen_lock", 0, "Gesperrt")} />
      </div>
    </>
  );
}

function TogglePair({
  icon,
  label,
  onOn,
  onOff,
}: {
  icon: React.ReactNode;
  label: string;
  onOn: () => void;
  onOff: () => void;
}) {
  return (
    <div className="flex items-center justify-between gap-1 rounded-md border border-[var(--color-border)] px-2 py-1 text-[11px]">
      <span className="flex items-center gap-1 text-[var(--color-muted)]">
        {icon} {label}
      </span>
      <span className="flex gap-1">
        <button type="button" onClick={onOn} className="rounded px-1.5 py-0.5 hover:bg-[var(--color-border)]">{t("adb.on")}</button>
        <button type="button" onClick={onOff} className="rounded px-1.5 py-0.5 text-[var(--color-muted)] hover:bg-[var(--color-border)]">{t("adb.off")}</button>
      </span>
    </div>
  );
}

function ActionBtn({
  icon,
  label,
  onClick,
  danger,
}: {
  icon?: React.ReactNode;
  label: string;
  onClick: () => void;
  danger?: boolean;
}) {
  return (
    <button
      type="button"
      onClick={onClick}
      className={
        "flex items-center gap-1.5 rounded-md border px-2.5 py-1 text-[11px] " +
        (danger
          ? "border-red-500 text-red-500 hover:bg-red-500/10"
          : "border-[var(--color-border)] hover:text-[var(--color-accent)]")
      }
    >
      {icon} {label}
    </button>
  );
}

// ── Remote (input) ──────────────────────────────────────────────────────────

function RemoteView({ serial, onFlash }: { serial: string; onFlash: (m: string) => void }) {
  const key = (code: string) => {
    adbKey(serial, code).catch((e) => onFlash(String(e)));
  };
  const [text, setText] = useState("");
  const [tapXY, setTapXY] = useState({ x: 540, y: 1200 });
  const [sw, setSw] = useState({ x1: 540, y1: 1600, x2: 540, y2: 600, dur: 300 });
  return (
    <>
      <div className="rounded-xl border border-[var(--color-border)] p-3">
        <div className="grid grid-cols-4 gap-1.5">
          {NAV_KEYS.map((k) => (
            <button
              key={k.code}
              type="button"
              onClick={() => key(k.code)}
              className="rounded-md border border-[var(--color-border)] px-1 py-1.5 text-[11px] hover:text-[var(--color-accent)]"
            >
              {k.label}
            </button>
          ))}
        </div>
        <div className="mx-auto mt-3 grid w-36 grid-cols-3 gap-1.5">
          <span />
          <DpadBtn k={DPAD_KEYS.up} onKey={key} />
          <span />
          <DpadBtn k={DPAD_KEYS.left} onKey={key} />
          <DpadBtn k={DPAD_KEYS.center} onKey={key} accent />
          <DpadBtn k={DPAD_KEYS.right} onKey={key} />
          <span />
          <DpadBtn k={DPAD_KEYS.down} onKey={key} />
          <DpadBtn k={DPAD_KEYS.enter} onKey={key} />
        </div>
      </div>

      <div className="rounded-xl border border-[var(--color-border)] p-3">
        <p className="mb-1.5 text-[11px] font-medium">{t("adb.send_text")}</p>
        <div className="flex gap-1.5">
          <input
            value={text}
            onChange={(e) => setText(e.target.value)}
            onKeyDown={(e) => e.stopPropagation()}
            placeholder={t("adb.text_ascii_only")}
            className="w-full rounded border border-[var(--color-border)] bg-[var(--color-bg)] px-2 py-1 text-[12px]"
          />
          <button
            type="button"
            disabled={!textSendable(text)}
            onClick={() => {
              adbText(serial, text)
                .then(() => {
                  onFlash(t("adb.text_sent"));
                  setText("");
                })
                .catch((e) => onFlash(String(e)));
            }}
            className="rounded-md bg-[var(--color-accent)] px-2.5 py-1 text-[11px] font-medium text-[var(--color-accent-fg)] disabled:opacity-40"
          >
            {t("adb.send")}
          </button>
        </div>
        {text.length > 0 && !textSendable(text) && (
          <p className="mt-1 text-[10px] text-amber-500">
            `input text` kann nur ASCII zustellen — Umlaute/Emoji gehen nicht.
          </p>
        )}
      </div>

      <div className="rounded-xl border border-[var(--color-border)] p-3">
        <p className="mb-1.5 text-[11px] font-medium">Tap / Swipe</p>
        <div className="flex items-center gap-1.5 text-[11px]">
          <NumIn v={tapXY.x} set={(x) => setTapXY((t) => ({ ...t, x }))} label="X" />
          <NumIn v={tapXY.y} set={(y) => setTapXY((t) => ({ ...t, y }))} label="Y" />
          <button
            type="button"
            disabled={!validTap(tapXY.x, tapXY.y)}
            onClick={() => adbTap(serial, tapXY.x, tapXY.y).catch((e) => onFlash(String(e)))}
            className="ml-auto rounded-md border border-[var(--color-border)] px-2.5 py-1 hover:text-[var(--color-accent)] disabled:opacity-40"
          >
            Tap
          </button>
        </div>
        <div className="mt-1.5 flex flex-wrap items-center gap-1.5 text-[11px]">
          <NumIn v={sw.x1} set={(x1) => setSw((s) => ({ ...s, x1 }))} label="X₁" />
          <NumIn v={sw.y1} set={(y1) => setSw((s) => ({ ...s, y1 }))} label="Y₁" />
          <NumIn v={sw.x2} set={(x2) => setSw((s) => ({ ...s, x2 }))} label="X₂" />
          <NumIn v={sw.y2} set={(y2) => setSw((s) => ({ ...s, y2 }))} label="Y₂" />
          <NumIn v={sw.dur} set={(dur) => setSw((s) => ({ ...s, dur }))} label="ms" wide />
          <button
            type="button"
            disabled={!validSwipe(sw.x1, sw.y1, sw.x2, sw.y2, sw.dur)}
            onClick={() =>
              adbSwipe(serial, sw.x1, sw.y1, sw.x2, sw.y2, sw.dur).catch((e) => onFlash(String(e)))
            }
            className="ml-auto rounded-md border border-[var(--color-border)] px-2.5 py-1 hover:text-[var(--color-accent)] disabled:opacity-40"
          >
            Swipe
          </button>
        </div>
      </div>
    </>
  );
}

function DpadBtn({ k, onKey, accent }: { k: { label: string; code: string }; onKey: (c: string) => void; accent?: boolean }) {
  return (
    <button
      type="button"
      onClick={() => onKey(k.code)}
      className={
        "rounded-md border px-1 py-1.5 text-[11px] " +
        (accent
          ? "border-[var(--color-accent)] font-medium text-[var(--color-accent)]"
          : "border-[var(--color-border)] hover:text-[var(--color-accent)]")
      }
    >
      {k.label}
    </button>
  );
}

function NumIn({ v, set, label, wide }: { v: number; set: (n: number) => void; label: string; wide?: boolean }) {
  return (
    <label className="flex items-center gap-1 text-[var(--color-muted)]">
      {label}
      <input
        type="number"
        value={v}
        onChange={(e) => set(Number(e.target.value))}
        onKeyDown={(e) => e.stopPropagation()}
        className={
          (wide ? "w-16" : "w-14") +
          " rounded border border-[var(--color-border)] bg-[var(--color-bg)] px-1 py-0.5 text-[11px] text-[var(--color-fg)] tabular-nums"
        }
      />
    </label>
  );
}

// ── Apps (light manager) ────────────────────────────────────────────────────

function AppsView({ serial, onFlash }: { serial: string; onFlash: (m: string) => void }) {
  const [pkgs, setPkgs] = useState<string[] | null>(null);
  const [query, setQuery] = useState("");
  const [system, setSystem] = useState(false);
  const [sel, setSel] = useState<string | null>(null);

  useEffect(() => {
    setPkgs(null);
    adbPackages(serial, system)
      .then(setPkgs)
      .catch((e) => onFlash(String(e)));
    // onFlash is a stable-enough toast fn; the list depends on device+filter.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [serial, system]);

  const act = async (action: string, confirmMsg?: string) => {
    if (!sel) return;
    if (confirmMsg && !(await confirmDialog(confirmMsg, "Android"))) return;
    adbAppAction(serial, action, sel)
      .then((out) => onFlash(out ? out.split("\n")[0] : `${action} ✓`))
      .catch((e) => onFlash(String(e)));
  };

  const shown = pkgs ? filterPackages(pkgs, query).slice(0, 120) : [];
  return (
    <>
      <div className="flex items-center gap-1.5">
        <input
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          onKeyDown={(e) => e.stopPropagation()}
          placeholder={t("adb.search_packages")}
          className="w-full rounded border border-[var(--color-border)] bg-[var(--color-bg)] px-2 py-1 text-[12px]"
        />
        <label className="flex shrink-0 items-center gap-1 text-[10px] text-[var(--color-muted)]">
          <input
            type="checkbox"
            checked={system}
            onChange={(e) => setSystem(e.target.checked)}
            className="accent-[var(--color-accent)]"
          />
          {t("adb.system")}
        </label>
      </div>
      {pkgs === null ? (
        <p className="text-[12px] text-[var(--color-muted)]">{t("adb.loading_packages")}</p>
      ) : (
        <div className="max-h-56 overflow-y-auto rounded-xl border border-[var(--color-border)] [contain:content]">
          {shown.map((p) => (
            <button
              key={p}
              type="button"
              onClick={() => setSel(p === sel ? null : p)}
              className={
                "block w-full truncate px-2 py-1 text-left font-[var(--font-mono)] text-[11px] " +
                (p === sel
                  ? "bg-[var(--color-accent)] text-[var(--color-accent-fg)]"
                  : "hover:bg-[var(--color-border)]")
              }
            >
              {p}
            </button>
          ))}
          {shown.length === 0 && (
            <p className="p-2 text-[11px] text-[var(--color-muted)]">{t("adb.no_matches")}</p>
          )}
        </div>
      )}
      {sel && (
        <div className="flex flex-wrap items-center gap-1.5">
          <ActionBtn icon={<Play size={11} />} label={t("adb.launch")} onClick={() => void act("launch")} />
          <ActionBtn icon={<XCircle size={11} />} label={t("adb.stop")} onClick={() => void act("stop")} />
          <ActionBtn
            label={t("adb.clear_data")}
            danger
            onClick={() => void act("clear", t("adb.clear_confirm", { pkg: sel }))}
          />
          <ActionBtn
            icon={<Trash2 size={11} />}
            label={t("adb.uninstall")}
            danger
            onClick={() => void act("uninstall", t("adb.uninstall_confirm", { pkg: sel }))}
          />
        </div>
      )}
      {pkgs !== null && filterPackages(pkgs, query).length > 120 && (
        <p className="text-[10px] text-[var(--color-muted)]">
          {t("adb.too_many", { n: filterPackages(pkgs, query).length })}
        </p>
      )}
    </>
  );
}

// ── WLAN-ADB ────────────────────────────────────────────────────────────────

function WifiView({
  status,
  onFlash,
  onChanged,
}: {
  status: AdbStatus;
  onFlash: (m: string) => void;
  onChanged: () => void;
}) {
  const [ip, setIp] = useState("");
  const usb = status.devices.filter((d) => !d.wifi && d.state === "device");
  const wifi = status.devices.filter((d) => d.wifi);
  return (
    <>
      {usb.map((d) => (
        <div key={d.serial} className="rounded-xl border border-[var(--color-border)] p-3">
          <p className="text-[11px] font-medium">{deviceLabel(d)} (USB)</p>
          <p className="mt-0.5 text-[10px] leading-snug text-[var(--color-muted)]">
            {t("adb.wifi_explain")}
          </p>
          <button
            type="button"
            onClick={() => {
              adbWifiTcpip(d.serial, 5555)
                .then(async (deviceIp) => {
                  if (!deviceIp) {
                    onFlash(t("adb.tcp_ip_on_ip_not"));
                    return;
                  }
                  // adbd restarts; give it a beat before connecting.
                  await new Promise((r) => window.setTimeout(r, 1500));
                  return adbWifiConnect(`${deviceIp}:5555`).then((msg) => {
                    onFlash(msg);
                    onChanged();
                  });
                })
                .catch((e) => onFlash(String(e)));
            }}
            className="mt-1.5 rounded-md bg-[var(--color-accent)] px-2.5 py-1 text-[11px] font-medium text-[var(--color-accent-fg)]"
          >
            {t("adb.enable_wi_fi_adb")}
          </button>
        </div>
      ))}
      <div className="rounded-xl border border-[var(--color-border)] p-3">
        <p className="mb-1.5 text-[11px] font-medium">{t("adb.connect_by_ip")}</p>
        <div className="flex gap-1.5">
          <input
            value={ip}
            onChange={(e) => setIp(e.target.value)}
            onKeyDown={(e) => e.stopPropagation()}
            placeholder="192.168.178.42:5555"
            className="w-full rounded border border-[var(--color-border)] bg-[var(--color-bg)] px-2 py-1 font-[var(--font-mono)] text-[12px]"
          />
          <button
            type="button"
            disabled={ip.trim().length === 0}
            onClick={() => {
              adbWifiConnect(ip.trim())
                .then((msg) => {
                  onFlash(msg);
                  onChanged();
                })
                .catch((e) => onFlash(String(e)));
            }}
            className="rounded-md border border-[var(--color-border)] px-2.5 py-1 text-[11px] hover:text-[var(--color-accent)] disabled:opacity-40"
          >
            {t("adb.connect")}
          </button>
        </div>
      </div>
      {wifi.map((d) => (
        <div
          key={d.serial}
          className="flex items-center justify-between rounded-xl border border-[var(--color-border)] p-3 text-[11px]"
        >
          <span>
            {deviceLabel(d)} <span className="text-[var(--color-muted)]">· {d.serial}</span>
          </span>
          <button
            type="button"
            onClick={() => {
              adbWifiDisconnect(d.serial)
                .then(() => {
                  onFlash(t("adb.disconnected"));
                  onChanged();
                })
                .catch((e) => onFlash(String(e)));
            }}
            className="rounded-md border border-[var(--color-border)] px-2 py-0.5 text-[var(--color-muted)] hover:text-red-500"
          >
            {t("adb.disconnect")}
          </button>
        </div>
      ))}
      {usb.length === 0 && wifi.length === 0 && (
        <SetupCard
          title={t("adb.no_device_for_wi_fi")}
          body={t("adb.connect_by_usb_once_and")}
        />
      )}
    </>
  );
}
