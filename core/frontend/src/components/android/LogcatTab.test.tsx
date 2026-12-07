import { act, fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

const handlers: Record<string, (e: { payload: unknown }) => void> = {};
vi.mock("@tauri-apps/api/event", () => ({
  listen: (name: string, h: (e: { payload: unknown }) => void) => {
    handlers[name] = h;
    return Promise.resolve(() => undefined);
  },
}));
vi.mock("@tanstack/react-virtual", () => ({
  // Render every row (no layout in the test DOM).
  useVirtualizer: ({ count }: { count: number }) => ({
    getTotalSize: () => count * 18,
    getVirtualItems: () => Array.from({ length: count }, (_, i) => ({ index: i, start: i * 18 })),
    scrollToIndex: () => undefined,
  }),
}));
const start = vi.fn((_s: string, _b: string[]) => Promise.resolve(2));
vi.mock("../../lib/ipc", () => ({ adbPackages: () => Promise.resolve(["com.x"]) }));
vi.mock("../../lib/adb-logcat", async (orig) => ({
  ...(await orig<typeof import("../../lib/adb-logcat")>()),
  adbLogcatStatus: () => Promise.resolve({ running: false, serial: null, gen: 1, lines: [] }),
  adbLogcatStart: (s: string, b: string[]) => start(s, b),
  adbLogcatStop: () => Promise.resolve(),
  adbLogcatPids: () => Promise.resolve([]),
}));

import { LogcatTab } from "./LogcatTab";

const line = (seq: number, level: string, tag: string, msg: string) => ({ seq, time: "12-07 10:00:00.000", pid: 1, tid: 1, level, tag, msg });

async function flush() {
  await act(async () => {
    for (let i = 0; i < 5; i++) await Promise.resolve();
  });
}

describe("LogcatTab", () => {
  it("starts on the selected phone, shows batches of the current stream only, filters the past", async () => {
    render(<LogcatTab serial="R5CX" />);
    await flush();
    fireEvent.click(screen.getByText("Start"));
    await flush();
    expect(start).toHaveBeenCalledWith("R5CX", ["main", "system", "crash"]);
    act(() => handlers["adb-logcat"]({ payload: { gen: 1, lines: [line(0, "E", "Old", "stale")] } }));
    act(() => handlers["adb-logcat"]({ payload: { gen: 2, lines: [line(1, "D", "Wifi", "scan"), line(2, "E", "Crash", "boom")] } }));
    expect(screen.queryByText("stale")).toBeNull();
    expect(screen.getByTestId("lc-count").textContent).toContain("2 of 2");
    fireEvent.change(screen.getByLabelText("Minimum level"), { target: { value: "E" } });
    expect(screen.queryByText("scan")).toBeNull();
    expect(screen.getByText("boom")).toBeTruthy();
    expect(screen.getByTestId("lc-count").textContent).toContain("1 of 2");
  });

  it("a broken regex is marked, not applied", async () => {
    render(<LogcatTab serial="R5CX" />);
    await flush();
    const box = screen.getByLabelText("Text or /regex/");
    fireEvent.change(box, { target: { value: "/(/" } });
    expect(box.getAttribute("aria-invalid")).toBe("true");
  });

  it("without a phone, Start is off", async () => {
    render(<LogcatTab serial={null} />);
    await flush();
    expect((screen.getByText("Start").closest("button") as HTMLButtonElement).disabled).toBe(true);
  });
});
