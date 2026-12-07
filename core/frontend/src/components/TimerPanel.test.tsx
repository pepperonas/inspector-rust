import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

const timers = [{ id: 7, label: "Tee (25 minutes)", remaining_secs: 90, fires_at_ms: Date.now() + 90_000 }];
const cancelTimer = vi.fn((_id: number) => Promise.resolve(true));
vi.mock("../lib/ipc", () => ({
  listTimers: () => Promise.resolve(timers),
  cancelTimer: (id: number) => cancelTimer(id),
}));
vi.mock("@tauri-apps/api/event", () => ({ listen: () => Promise.resolve(() => undefined) }));

import { TimerPanel } from "./TimerPanel";

afterEach(() => cancelTimer.mockClear());

async function flush() {
  await act(async () => {
    await Promise.resolve();
    await Promise.resolve();
  });
}

describe("TimerPanel", () => {
  it("shows the running timers with a cancel button", async () => {
    render(<TimerPanel kind="timer" arg="" />);
    await flush();
    expect(screen.getByText("Tee (25 minutes)")).toBeTruthy();
    fireEvent.click(screen.getByLabelText("Cancel Tee (25 minutes)"));
    expect(cancelTimer).toHaveBeenCalledWith(7);
  });

  it("previews a typed alarm with its name", async () => {
    render(<TimerPanel kind="alarm" arg="morgen 7:30 Zahnarzt" />);
    await flush();
    const p = screen.getByTestId("timer-preview");
    expect(p.textContent).toContain("07:30");
    expect(p.textContent).toContain("Zahnarzt");
  });

  it("names why an alarm can't be set", async () => {
    render(<TimerPanel kind="alarm" arg="30.2. 9" />);
    await flush();
    expect(screen.getByRole("status").textContent).toContain("date doesn't exist");
  });

  it("previews a timer duration", async () => {
    render(<TimerPanel kind="timer" arg="10:00 Eier" />);
    await flush();
    expect(screen.getByTestId("timer-preview").textContent).toContain("10:00");
  });
});
