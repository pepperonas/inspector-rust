/**
 * The "Android-Werkbank" window (v0.286.0): tasks that need room or run for
 * a while. Sidebar with tabs (logcat, files, shell, settings, network & ports;
 * performance and Bluetooth follow), a device line on top. Opened from the `adb` popup
 * or with `adb logcat` / `adb werkbank`.
 */
import { useCallback, useEffect, useState } from "react";
import { FolderOpen, Network, ScrollText, SlidersHorizontal, Smartphone, SquareTerminal } from "lucide-react";
import { listen } from "@tauri-apps/api/event";
import { adbOverview, phoneLabel, pickSerial, type AdbOverview } from "../lib/adb-pair";
import { EVENT_TAB } from "../lib/adb-logcat";
import { t, useT, type MessageKey } from "../lib/i18n";
import { FilesTab } from "./android/FilesTab";
import { LogcatTab } from "./android/LogcatTab";
import { PortsTab } from "./android/PortsTab";
import { SettingsTab } from "./android/SettingsTab";
import { ShellTab } from "./android/ShellTab";

const TABS: Array<{ id: string; label: MessageKey; icon: typeof ScrollText }> = [
  { id: "logcat", label: "adb.wb.tab.logcat", icon: ScrollText },
  { id: "files", label: "adb.wb.tab.files", icon: FolderOpen },
  { id: "shell", label: "adb.wb.tab.shell", icon: SquareTerminal },
  { id: "settings", label: "adb.wb.tab.settings", icon: SlidersHorizontal },
  { id: "ports", label: "adb.wb.tab.ports", icon: Network },
];

function tabFromHash(): string {
  const h = window.location.hash.replace(/^#/, "");
  return TABS.some((x) => x.id === h) ? h : TABS[0].id;
}

export function AndroidWorkbench() {
  useT();
  const [tab, setTab] = useState(tabFromHash);
  const [status, setStatus] = useState<AdbOverview | null>(null);
  const [serial, setSerial] = useState<string | null>(null);

  const refresh = useCallback(() => {
    adbOverview()
      .then((s) => {
        setStatus(s);
        setSerial((cur) => pickSerial(s.devices, cur, s.selected));
      })
      .catch(() => undefined);
  }, []);

  useEffect(() => {
    refresh();
    const id = window.setInterval(refresh, 5000);
    let off: (() => void) | undefined;
    let alive = true;
    void listen<string>(EVENT_TAB, (e) => setTab(TABS.some((x) => x.id === e.payload) ? e.payload : TABS[0].id)).then((u) =>
      alive ? (off = u) : u(),
    );
    return () => {
      alive = false;
      window.clearInterval(id);
      off?.();
    };
  }, [refresh]);

  const device = status?.devices.find((d) => d.serial === serial && d.state === "device") ?? null;

  return (
    <div className="flex h-screen bg-[var(--color-bg)] text-[var(--color-fg)]" data-testid="android-workbench">
      <nav className="flex w-40 shrink-0 flex-col gap-1 border-r border-[var(--color-border)] p-2" aria-label={t("adb.wb.window_title")}>
        {TABS.map((x) => {
          const Icon = x.icon;
          return (
            <button
              key={x.id}
              type="button"
              aria-current={tab === x.id ? "page" : undefined}
              onClick={() => setTab(x.id)}
              className={
                "flex items-center gap-2 rounded-md px-2 py-1.5 text-left text-[12px] " +
                (tab === x.id ? "bg-[var(--color-accent)] text-[var(--color-accent-fg)]" : "hover:bg-[var(--color-surface)]")
              }
            >
              <Icon size={14} /> {t(x.label)}
            </button>
          );
        })}
        <p className="mt-auto px-2 text-[10px] leading-snug text-[var(--color-muted)]">{t("adb.wb.more_soon")}</p>
      </nav>
      <main className="flex min-w-0 flex-1 flex-col">
        <header className="flex items-center gap-2 border-b border-[var(--color-border)] px-3 py-2 text-[12px]">
          <Smartphone size={14} className="text-[var(--color-accent)]" />
          {status && status.devices.length > 1 ? (
            <select
              value={serial ?? ""}
              onChange={(e) => setSerial(e.target.value)}
              aria-label={t("adb.choose_device")}
              className="rounded border border-[var(--color-border)] bg-[var(--color-bg)] px-1.5 py-0.5 text-[12px]"
            >
              {status.devices.map((d) => (
                <option key={d.serial} value={d.serial}>
                  {phoneLabel(d, status.remembered)}
                </option>
              ))}
            </select>
          ) : (
            <span className="font-medium">{device ? phoneLabel(device, status?.remembered ?? []) : t("adb.no_device_connected")}</span>
          )}
          {device && <span className="text-[var(--color-muted)]">{device.wifi ? "WLAN" : "USB"}</span>}
        </header>
        <div className="min-h-0 flex-1">
          {tab === "logcat" && <LogcatTab serial={device ? device.serial : null} />}
          {tab === "files" && <FilesTab serial={device ? device.serial : null} />}
          {tab === "shell" && <ShellTab serial={device ? device.serial : null} />}
          {tab === "settings" && <SettingsTab serial={device ? device.serial : null} />}
          {tab === "ports" && <PortsTab serial={device ? device.serial : null} />}
        </div>
      </main>
    </div>
  );
}
