import { act, fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

const handlers: Record<string, (e: { payload: unknown }) => void> = {};
vi.mock("@tauri-apps/api/event", () => ({
  listen: (name: string, h: (e: { payload: unknown }) => void) => {
    handlers[name] = h;
    return Promise.resolve(() => undefined);
  },
}));
vi.mock("@tauri-apps/plugin-opener", () => ({ openUrl: vi.fn() }));
vi.mock("../../lib/adb-files", () => ({ filesRoot: () => Promise.resolve(false) }));

const sent: string[] = [];
const put = vi.fn((_s: string, _ns: string, _k: string, v: string | null) => Promise.resolve(v));
const add = vi.fn((_s: string, _r: boolean, l: string, _rem: string) => Promise.resolve(l === "tcp:0" ? "tcp:51234" : l));
vi.mock("../../lib/adb-work", async (orig) => ({
  ...(await orig<typeof import("../../lib/adb-work")>()),
  shellStatus: () => Promise.resolve({ running: false, gen: 0, root: false, serial: null }),
  shellStart: () => Promise.resolve(1),
  shellSend: (l: string) => {
    sent.push(l);
    return Promise.resolve();
  },
  shellStop: () => Promise.resolve(),
  settingsList: () => Promise.resolve([{ key: "font_scale", value: "1.0" }, { key: "airplane_mode_on", value: "0" }]),
  settingsPut: (s: string, ns: string, k: string, v: string | null) => put(s, ns, k, v),
  portsInfo: () =>
    Promise.resolve({
      addresses: [{ iface: "wlan0", family: "inet", addr: "192.168.178.28/24", scope: "global" }],
      forwards: [],
      reverses: [],
      devtools: ["chrome_devtools_remote"],
    }),
  portsAdd: (s: string, r: boolean, l: string, rem: string) => add(s, r, l, rem),
  portsRemove: () => Promise.resolve(),
}));

import { ShellTab } from "./ShellTab";
import { SettingsTab } from "./SettingsTab";
import { PortsTab } from "./PortsTab";

async function flush() {
  await act(async () => {
    for (let i = 0; i < 6; i++) await Promise.resolve();
  });
}

beforeEach(() => {
  localStorage.clear();
  sent.length = 0;
  put.mockClear();
  add.mockClear();
});

describe("ShellTab", () => {
  it("the first command starts the session, output of this session shows, history is kept per phone", async () => {
    render(<ShellTab serial="R5CX" />);
    await flush();
    const box = screen.getByLabelText("Command (Enter)");
    fireEvent.change(box, { target: { value: "id" } });
    fireEvent.keyDown(box, { key: "Enter" });
    await flush();
    expect(sent).toEqual(["id"]);
    act(() => handlers["adb-shell"]({ payload: { gen: 1, text: "uid=2000(shell)\n", err: false } }));
    act(() => handlers["adb-shell"]({ payload: { gen: 0, text: "stale\n", err: false } }));
    const out = screen.getByTestId("sh-output").textContent ?? "";
    expect(out).toContain("uid=2000(shell)");
    expect(out).not.toContain("stale");
    expect(JSON.parse(localStorage.getItem("ir.adb.shell.history.R5CX")!)).toEqual(["id"]);
    fireEvent.keyDown(box, { key: "ArrowUp" });
    expect((box as HTMLInputElement).value).toBe("id");
  });
});

describe("SettingsTab", () => {
  it("edits read back and land in the change list; undo writes the old value", async () => {
    render(<SettingsTab serial="R5CX" />);
    await flush();
    fireEvent.click(screen.getByText("1.0"));
    const box = screen.getByLabelText("Value (Enter)");
    fireEvent.change(box, { target: { value: "1.15" } });
    fireEvent.keyDown(box, { key: "Enter" });
    await flush();
    expect(put).toHaveBeenCalledWith("R5CX", "global", "font_scale", "1.15");
    expect(screen.getByTestId("st-changes").textContent).toContain("1.0 → 1.15");
    fireEvent.click(screen.getByText("Undo"));
    await flush();
    expect(put).toHaveBeenLastCalledWith("R5CX", "global", "font_scale", "1.0");
    expect(screen.queryByTestId("st-changes")).toBeNull();
  });
});

describe("PortsTab", () => {
  it("forwarding a DevTools socket takes any free Mac port and says where", async () => {
    render(<PortsTab serial="R5CX" />);
    await flush();
    expect(screen.getByText("192.168.178.28/24")).toBeTruthy();
    fireEvent.click(screen.getByText("Forward"));
    await flush();
    expect(add).toHaveBeenCalledWith("R5CX", false, "tcp:0", "localabstract:chrome_devtools_remote");
    expect(screen.getByTestId("pt-devtools-ready").textContent).toContain("localhost:51234");
  });
  it("a bad port is refused before anything is sent", async () => {
    render(<PortsTab serial="R5CX" />);
    await flush();
    fireEvent.change(screen.getAllByLabelText("Mac port")[0], { target: { value: "99999" } });
    fireEvent.change(screen.getByLabelText("Phone port or localabstract:name"), { target: { value: "8080" } });
    fireEvent.click(screen.getAllByText("Add")[0]);
    await flush();
    expect(add).not.toHaveBeenCalled();
    expect(screen.getByText(/Ports are 1–65535/)).toBeTruthy();
  });
});
