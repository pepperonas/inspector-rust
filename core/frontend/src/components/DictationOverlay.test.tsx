import { act, fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { LiveJob } from "../lib/ipc";

const calls: string[] = [];
let status: LiveJob | null = null;
let push: ((e: { payload: LiveJob }) => void) | null = null;

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(async (cmd: string) => {
    calls.push(cmd);
    return cmd === "transcribe_live_status" ? status : null;
  }),
}));
vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn(async (_: string, cb: (e: { payload: LiveJob }) => void) => {
    push = cb;
    return () => undefined;
  }),
}));

import { DictationOverlay } from "./DictationOverlay";

const job = (state: LiveJob["state"]): LiveJob =>
  ({ id: 1, state, started_ms: Date.now(), elapsed_ms: 0, level: 0.5 }) as LiveJob;

const flush = () => act(async () => { await Promise.resolve(); await Promise.resolve(); });

describe("DictationOverlay", () => {
  beforeEach(() => {
    calls.length = 0;
    push = null;
  });

  it("stops the dictation from the button while recording", async () => {
    status = job("recording");
    render(<DictationOverlay />);
    await flush();
    const btn = screen.getByTestId("dictation-stop") as HTMLButtonElement;
    expect(btn.disabled).toBe(false);
    fireEvent.click(btn);
    expect(calls).toContain("transcribe_live_stop");
  });

  it("follows the live events and shows recognition without a stop button", async () => {
    status = job("recording");
    render(<DictationOverlay />);
    await flush();
    act(() => push?.({ payload: job("finalizing") }));
    expect(screen.queryByTestId("dictation-stop")).toBeNull();
    expect(screen.getByTestId("dictation-phase").textContent).toMatch(/recognis/i);
  });

  it("the button is disabled until recording starts", async () => {
    status = job("starting");
    render(<DictationOverlay />);
    await flush();
    expect((screen.getByTestId("dictation-stop") as HTMLButtonElement).disabled).toBe(true);
  });
});
