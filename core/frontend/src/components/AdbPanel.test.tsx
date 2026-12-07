import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

const device = { serial: "R5CX", state: "device", model: "SM S928B", wifi: false };
const overview = { found: true, devices: [device], remembered: [], selected: "R5CX", recording: false, pairing: false };
const state = {
  wifi: true, bluetooth: false, data: null, airplane: false, dnd: false, brightness: 100, auto_brightness: false,
  timeout_ms: 60000, rotation: 0, dark: false, font_scale: 100, stay_awake: false, layout_bounds: false,
  overdraw: false, show_touches: false, pointer_location: false, animations: 100, volume_media: 5,
  volume_ring: 5, volume_alarm: 5, battery_simulated: false, idle_state: "ACTIVE",
};

const controlSet = vi.fn((_s: string, what: string, v: number) => Promise.resolve({ ...state, [what]: v === 1 }));
const reboot = vi.fn((_s: string, _m: string) => Promise.resolve());
const install = vi.fn((_s: string, _p: string[]) => Promise.resolve());
let dropHandler: ((e: { payload: { type: string; paths: string[] } }) => void) | null = null;

vi.mock("@tauri-apps/api/event", () => ({ listen: () => Promise.resolve(() => undefined) }));
vi.mock("@tauri-apps/api/webviewWindow", () => ({
  getCurrentWebviewWindow: () => ({
    onDragDropEvent: (h: typeof dropHandler) => {
      dropHandler = h;
      return Promise.resolve(() => undefined);
    },
  }),
}));
vi.mock("../lib/ipc", () => ({
  adbDashboard: () => Promise.resolve({ battery_level: 80, serial: "R5CX", model: "SM S928B", manufacturer: "samsung", android_version: "16", sdk: "36", build_id: "B", uptime_secs: 100, battery_status: "charging", battery_health: "good", battery_temp_c: 30, battery_voltage_mv: 4000, mem_total_kb: 100, mem_used_kb: 50, storage_total_kb: 100, storage_used_kb: 50, wifi_ssid: "", ip: "", rssi_dbm: null, resolution: "", dpi: "", brightness: 1, volume_media: 1, battery_tech: "Li-ion", cpu_pct: 12 }),
  setSuppressHide: () => Promise.resolve(),
  adbScreenshot: () => Promise.resolve(),
  adbRecordStart: () => Promise.resolve(),
  adbRecordStop: () => Promise.resolve(""),
  adbPackages: () => Promise.resolve([]),
  adbAppAction: () => Promise.resolve(""),
  adbKey: () => Promise.resolve(),
  adbText: () => Promise.resolve(),
  adbTap: () => Promise.resolve(),
  adbSwipe: () => Promise.resolve(),
  adbSet: () => Promise.resolve(),
  adbWifiTcpip: () => Promise.resolve(""),
  adbWifiConnect: () => Promise.resolve(""),
  adbWifiDisconnect: () => Promise.resolve(),
}));
vi.mock("../lib/adb-pair", async (orig) => ({
  ...(await orig<typeof import("../lib/adb-pair")>()),
  adbOverview: () => Promise.resolve(overview),
  adbSelect: () => Promise.resolve(),
}));
vi.mock("../lib/adb-tools", async (orig) => ({
  ...(await orig<typeof import("../lib/adb-tools")>()),
  adbControls: () => Promise.resolve(state),
  adbControlSet: (s: string, w: string, v: number) => controlSet(s, w, v),
  adbReboot: (s: string, m: string) => reboot(s, m),
  adbInstall: (s: string, p: string[]) => install(s, p),
  adbMirrorInfo: () => Promise.resolve({ installed: false, version: null, running: false, options: null }),
  adbAppDetails: () => Promise.resolve({ details: {}, disabled: [] }),
}));

import { AdbPanel } from "./AdbPanel";

async function flush() {
  await act(async () => {
    for (let i = 0; i < 6; i++) await Promise.resolve();
  });
}

afterEach(() => {
  controlSet.mockClear();
  reboot.mockClear();
  install.mockClear();
});

describe("AdbPanel", () => {
  it("⌘2 opens the controls and a switch shows the phone's answer", async () => {
    render(<AdbPanel request={{ view: "device", n: 0 }} focused onExit={() => undefined} />);
    await flush();
    fireEvent.keyDown(window, { key: "2", metaKey: true });
    await flush();
    const bt = screen.getByRole("switch", { name: /Bluetooth/ });
    expect(bt.getAttribute("aria-checked")).toBe("false");
    fireEvent.click(bt);
    await flush();
    expect(controlSet).toHaveBeenCalledWith("R5CX", "bluetooth", 1);
    expect(screen.getByRole("switch", { name: /Bluetooth/ }).getAttribute("aria-checked")).toBe("true");
  });

  it("a restart needs two clicks", async () => {
    render(<AdbPanel request={{ view: "device", action: "reboot", n: 1 }} focused onExit={() => undefined} />);
    await flush();
    const btn = screen.getByTestId("adb-reboot-system");
    fireEvent.click(btn);
    expect(reboot).not.toHaveBeenCalled();
    expect(btn.getAttribute("data-armed")).toBe("true");
    fireEvent.click(btn);
    await flush();
    expect(reboot).toHaveBeenCalledWith("R5CX", "system");
  });

  it("dropping an APK installs it; other files are refused with a reason", async () => {
    render(<AdbPanel request={{ view: "apps", n: 0 }} focused onExit={() => undefined} />);
    await flush();
    act(() => dropHandler!({ payload: { type: "drop", paths: ["/tmp/notes.txt"] } }));
    expect(install).not.toHaveBeenCalled();
    expect(screen.getByRole("status").textContent).toMatch(/\.apk/);
    act(() => dropHandler!({ payload: { type: "drop", paths: ["/tmp/app.apk"] } }));
    await flush();
    expect(install).toHaveBeenCalledWith("R5CX", ["/tmp/app.apk"]);
  });

  it("`adb spiegeln` without scrcpy shows how to install it", async () => {
    render(<AdbPanel request={{ view: "device", action: "mirror", n: 1 }} focused onExit={() => undefined} />);
    await flush();
    expect(screen.getByText("brew install scrcpy")).toBeTruthy();
  });

  it("Esc leaves the panel", async () => {
    const onExit = vi.fn();
    render(<AdbPanel request={{ view: "device", n: 0 }} focused onExit={onExit} />);
    await flush();
    fireEvent.keyDown(window, { key: "Escape" });
    expect(onExit).toHaveBeenCalled();
  });
});
