import { describe, it, expect, beforeEach, afterEach, vi } from "vitest";
import { render, cleanup, screen, fireEvent, act } from "@testing-library/react";
import type { MusicStatus } from "../lib/music";

const calls: string[] = [];
let status: MusicStatus;

vi.mock("@tauri-apps/api/core", () => ({
  invoke: (cmd: string) => {
    calls.push(cmd);
    if (cmd === "music_status") return Promise.resolve(status);
    return Promise.resolve(null);
  },
}));
vi.mock("@tauri-apps/api/event", () => ({ listen: () => Promise.resolve(() => undefined) }));

import { MusicPanel, resetMusicRunForTests } from "./MusicPanel";

function missing(over: Partial<MusicStatus> = {}): MusicStatus {
  return {
    supported: true,
    setup: {
      state: "missing",
      plan: [{ step: "uv" }, { step: "packages" }, { step: "weights", files: ["a"], download_bytes: 6_000_000_000 }, { step: "probe" }],
      need_bytes: 7_500_000_000,
      download_bytes: 6_500_000_000,
    },
    free_bytes: 20_000_000_000,
    pressure: 1,
    reserve_bytes: 4_500_000_000,
    env_bytes: 0,
    weights_bytes: 0,
    ...over,
  };
}

const flush = async () => {
  await act(async () => {
    await Promise.resolve();
    await Promise.resolve();
  });
};
const count = (cmd: string) => calls.filter((c) => c === cmd).length;

describe("MusicPanel", () => {
  beforeEach(() => {
    calls.length = 0;
    status = missing();
    resetMusicRunForTests();
  });
  afterEach(cleanup);

  it("typing only reads the status — nothing starts", async () => {
    const { rerender } = render(<MusicPanel arg="" runSignal={0} />);
    await flush();
    rerender(<MusicPanel arg="deep" runSignal={0} />);
    rerender(<MusicPanel arg="deep house 122 bpm" runSignal={0} />);
    await flush();
    expect(calls.every((c) => c === "music_status")).toBe(true);
    expect(screen.getByTestId("music-setup")).toBeTruthy();
    expect(screen.getByTestId("music-download").textContent).toContain("6");
  });

  it("Enter on a not-set-up panel starts the setup exactly once per signal", async () => {
    const { rerender } = render(<MusicPanel arg="" runSignal={0} />);
    await flush();
    rerender(<MusicPanel arg="" runSignal={1} />);
    await flush();
    expect(count("music_setup_start")).toBe(1);
    // A remount with the same signal does not start again.
    cleanup();
    render(<MusicPanel arg="" runSignal={1} />);
    await flush();
    expect(count("music_setup_start")).toBe(1);
  });

  it("an Enter that arrives before the status loaded waits for it", async () => {
    render(<MusicPanel arg="" runSignal={1} />);
    expect(count("music_setup_start")).toBe(0);
    await flush();
    expect(count("music_setup_start")).toBe(1);
  });

  it("Enter does nothing when the engine is ready", async () => {
    status = { ...missing(), setup: { state: "ready" } };
    render(<MusicPanel arg="" runSignal={1} />);
    await flush();
    expect(count("music_setup_start")).toBe(0);
    expect(screen.getByTestId("music-ready")).toBeTruthy();
  });

  it("refuses to start when the disk is too full and says why", async () => {
    status = missing({ free_bytes: 5_000_000_000 });
    render(<MusicPanel arg="" runSignal={1} />);
    await flush();
    expect(count("music_setup_start")).toBe(0);
    expect(screen.getByTestId("music-disk-low")).toBeTruthy();
    expect((screen.getByTestId("music-setup-start") as HTMLButtonElement).disabled).toBe(true);
  });

  it("cancel calls music_setup_cancel", async () => {
    status = {
      ...missing(),
      setup: { state: "running", progress: { step: "packages", index: 1, steps: 4, done: 0, total: 0, state: "running", error: null } },
    };
    render(<MusicPanel arg="" runSignal={0} />);
    await flush();
    expect(screen.getByTestId("music-step").textContent).toContain("2");
    fireEvent.click(screen.getByTestId("music-setup-cancel"));
    await flush();
    expect(count("music_setup_cancel")).toBe(1);
  });

  it("unsupported Macs get a note and no setup", async () => {
    status = { ...missing(), supported: false, setup: null };
    render(<MusicPanel arg="" runSignal={1} />);
    await flush();
    expect(screen.getByTestId("music-unsupported")).toBeTruthy();
    expect(count("music_setup_start")).toBe(0);
  });

  it("a failed setup shows the reason and offers a retry", async () => {
    status = {
      ...missing(),
      setup: { state: "failed", error: "music.download_failed", message: "A download failed.", plan: [{ step: "probe" }], need_bytes: 0, download_bytes: 0 },
    };
    render(<MusicPanel arg="" runSignal={0} />);
    await flush();
    expect(screen.getByTestId("music-failed").textContent).toContain("A download failed.");
    fireEvent.click(screen.getByTestId("music-setup-start"));
    await flush();
    expect(count("music_setup_start")).toBe(1);
  });
});
