/** `adb` → Gerät: what the phone is, how it's doing, and the quick actions. */
import { useEffect, useState } from "react";
import { Camera, Copy, MonitorSmartphone, PanelsTopLeft, Power, Square, Video } from "lucide-react";
import { adbOpenWorkbench } from "../../lib/adb-logcat";
import { adbRecordStart, adbRecordStop, adbScreenshot } from "../../lib/ipc";
import { kbHuman, uptimeHuman } from "../../lib/adb";
import {
  adbErrorText,
  adbReboot,
  batteryHealthText,
  batteryStatusText,
  loadColor,
  type AdbAction,
  type AdbDashboardFull,
} from "../../lib/adb-tools";
import { t, useT } from "../../lib/i18n";
import { Btn, Card, MiniBar, TwoStep } from "./ui";
import { MirrorCard } from "./AdbMirror";

const REBOOT_LABEL = {
  system: "adb.reboot.system",
  recovery: "adb.reboot.recovery",
  bootloader: "adb.reboot.bootloader",
} as const;

function copy(text: string) {
  void navigator.clipboard.writeText(text).catch(() => undefined);
}

export function AdbDeviceView({ dash, serial, recording, request, onFlash, onStatus }: {
  dash: AdbDashboardFull | null;
  serial: string;
  recording: boolean;
  /** An action asked for by the typed argument (`adb spiegeln`); `n` changes per Enter. */
  request: { action?: AdbAction; n: number };
  onFlash: (m: string) => void;
  onStatus: () => void;
}) {
  useT();
  const [busy, setBusy] = useState(false);
  const [mirrorOpen, setMirrorOpen] = useState(false);
  const [rebootOpen, setRebootOpen] = useState(false);

  const screenshot = () => {
    setBusy(true);
    adbScreenshot(serial)
      .then(() => onFlash(t("adb.screenshot_in_the_mac_clipboard")))
      .catch((e) => onFlash(adbErrorText(e)))
      .finally(() => setBusy(false));
  };
  const toggleRecord = () => {
    const p = recording
      ? adbRecordStop().then((path) => onFlash(t("adb.rec_saved", { file: path.split("/").pop() ?? path })))
      : adbRecordStart(serial).then(() => onFlash(t("adb.recording_device_display")));
    p.catch((e) => onFlash(adbErrorText(e))).finally(onStatus);
  };

  // An argument-requested action runs once per Enter.
  useEffect(() => {
    if (request.n === 0 || !request.action) return;
    if (request.action === "screenshot") screenshot();
    else if (request.action === "record") toggleRecord();
    else if (request.action === "mirror") setMirrorOpen(true);
    else if (request.action === "reboot") setRebootOpen(true);
    else if (request.action === "files" || request.action === "shell" || request.action === "settings" || request.action === "ports")
      void adbOpenWorkbench(request.action, true);
    else if (request.action === "logcat" || request.action === "workbench") void adbOpenWorkbench("logcat", true);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [request.n]);

  return (
    <>
      <div className="flex flex-wrap items-center gap-1.5" data-testid="adb-actions">
        <Btn icon={<Camera size={12} />} label={t("adb.act.screenshot")} disabled={busy} onClick={screenshot} />
        {recording ? (
          <Btn icon={<Square size={12} />} label={t("adb.stop_recording")} danger onClick={toggleRecord} />
        ) : (
          <Btn icon={<Video size={12} />} label={t("adb.record")} onClick={toggleRecord} />
        )}
        <Btn icon={<MonitorSmartphone size={12} />} label={t("adb.act.mirror")} onClick={() => setMirrorOpen((o) => !o)} />
        <Btn icon={<PanelsTopLeft size={12} />} label={t("adb.act.workbench")} title={t("adb.act.workbench_hint")} onClick={() => void adbOpenWorkbench("logcat", true)} />
        <Btn icon={<Power size={12} />} label={t("adb.act.reboot")} onClick={() => setRebootOpen((o) => !o)} />
      </div>

      {mirrorOpen && <MirrorCard serial={serial} onFlash={onFlash} onClose={() => setMirrorOpen(false)} />}

      {rebootOpen && (
        <Card>
          <p className="mb-2 text-[11px] text-[var(--color-muted)]">{t("adb.reboot.explain")}</p>
          <div className="flex flex-wrap gap-1.5">
            {(["system", "recovery", "bootloader"] as const).map((m) => (
              <TwoStep
                key={m}
                testId={`adb-reboot-${m}`}
                label={t(REBOOT_LABEL[m])}
                armed={t("adb.reboot.armed")}
                onConfirm={() => {
                  setRebootOpen(false);
                  adbReboot(serial, m)
                    .then(() => onFlash(t("adb.reboot.sent")))
                    .catch((e) => onFlash(adbErrorText(e)));
                }}
              />
            ))}
          </div>
        </Card>
      )}

      {!dash ? (
        <p className="text-[12px] text-[var(--color-muted)]">{t("adb.reading_device")}</p>
      ) : (
        <DeviceCards dash={dash} />
      )}
    </>
  );
}

function DeviceCards({ dash }: { dash: AdbDashboardFull }) {
  const memPct = dash.mem_total_kb > 0 ? (dash.mem_used_kb / dash.mem_total_kb) * 100 : 0;
  const stPct = dash.storage_total_kb > 0 ? (dash.storage_used_kb / dash.storage_total_kb) * 100 : 0;
  const bat = dash.battery_level;
  return (
    <>
      <Card>
        <div className="flex items-center justify-between text-[12px]">
          <span className="font-medium">{dash.manufacturer} {dash.model}</span>
          <span className="text-[var(--color-muted)]">Android {dash.android_version}</span>
        </div>
        <div className="mt-1 grid grid-cols-2 gap-x-3 gap-y-0.5 text-[11px] text-[var(--color-muted)]">
          <span>SDK {dash.sdk}</span>
          <span className="text-right">{t("adb.uptime")} {uptimeHuman(dash.uptime_secs)}</span>
          <span>{dash.resolution || "—"} · {dash.dpi || "—"} dpi</span>
          <CopyText value={dash.serial} label={t("adb.serial")} />
          <span className="col-span-2 flex justify-end">
            <CopyText value={dash.build_id} label={t("adb.build")} />
          </span>
        </div>
      </Card>

      {bat != null && (
        <Card>
          <div className="mb-1 flex items-center justify-between text-[11px]">
            <span>
              {t("adb.battery")} <span className="font-medium">{bat}%</span>{" "}
              <span className="text-[var(--color-muted)]">
                · {batteryStatusText(dash.battery_status)}
                {dash.battery_health ? ` · ${batteryHealthText(dash.battery_health)}` : ""}
              </span>
            </span>
            <span className="text-[var(--color-muted)] tabular-nums">
              {dash.battery_temp_c != null ? `${dash.battery_temp_c.toFixed(1)} °C` : ""}
              {dash.battery_voltage_mv != null ? ` · ${(dash.battery_voltage_mv / 1000).toFixed(2)} V` : ""}
              {dash.battery_tech ? ` · ${dash.battery_tech}` : ""}
            </span>
          </div>
          <MiniBar pct={bat} color={loadColor(100 - bat)} />
        </Card>
      )}

      <Card>
        {dash.cpu_pct != null && <Meter label="CPU" right={`${Math.round(dash.cpu_pct)} %`} pct={dash.cpu_pct} />}
        <Meter label="RAM" right={`${kbHuman(dash.mem_used_kb)} / ${kbHuman(dash.mem_total_kb)}`} pct={memPct} />
        <Meter label={t("adb.storage")} right={`${kbHuman(dash.storage_used_kb)} / ${kbHuman(dash.storage_total_kb)}`} pct={stPct} />
        <div className="mt-2 text-[11px] text-[var(--color-muted)]">
          {dash.wifi_ssid ? t("adb.wifi_ssid", { ssid: dash.wifi_ssid }) : "WLAN —"}
          {dash.ip ? ` · ${dash.ip}` : ""}
          {dash.rssi_dbm != null ? ` · ${dash.rssi_dbm} dBm` : ""}
        </div>
      </Card>
    </>
  );
}

function Meter({ label, right, pct }: { label: string; right: string; pct: number }) {
  return (
    <div className="mb-2">
      <div className="mb-1 flex items-center justify-between text-[11px]">
        <span>{label}</span>
        <span className="text-[var(--color-muted)] tabular-nums">{right}</span>
      </div>
      <MiniBar pct={pct} color={loadColor(pct)} />
    </div>
  );
}

function CopyText({ value, label }: { value: string; label: string }) {
  const [done, setDone] = useState(false);
  if (!value) return <span />;
  return (
    <button
      type="button"
      title={t("adb.copy_value", { what: label })}
      onClick={() => {
        copy(value);
        setDone(true);
        window.setTimeout(() => setDone(false), 1200);
      }}
      className="flex min-w-0 items-center justify-end gap-1 truncate text-right hover:text-[var(--color-fg)]"
    >
      <span className="truncate">{label} {value}</span>
      <Copy size={10} className={"shrink-0 " + (done ? "text-emerald-500" : "")} />
    </button>
  );
}
