import { act, fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { LiveJob } from "../lib/ipc";
import type { OverlayView } from "../lib/dictation-overlay";

const calls: [string, unknown][] = [];
let status: LiveJob | null = null;
let view: OverlayView;
const push: Record<string, (e: { payload: unknown }) => void> = {};

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(async (cmd: string, args?: unknown) => {
    calls.push([cmd, args]);
    if (cmd === "transcribe_live_status") return status;
    return cmd === "dictation_overlay_view" ? view : null;
  }),
}));
vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn(async (name: string, cb: (e: { payload: unknown }) => void) => {
    push[name] = cb;
    return () => undefined;
  }),
}));

import { DictationOverlay } from "./DictationOverlay";

const job = (state: LiveJob["state"], more: Partial<LiveJob> = {}): LiveJob =>
  ({ id: 1, state, started_ms: Date.now(), elapsed_ms: 0, level: 0.5, committed: "", partial: "", ...more }) as LiveJob;
const called = (cmd: string) => calls.filter(([c]) => c === cmd).map(([, a]) => a);
const flush = () => act(async () => { await Promise.resolve(); await Promise.resolve(); });
const open = async () => {
  render(<DictationOverlay />);
  await flush();
};

describe("DictationOverlay", () => {
  beforeEach(() => {
    calls.length = 0;
    status = job("recording");
    view = { mode: "pill", text: "", note: null, ok: true };
  });

  it("stops the dictation from the button while recording", async () => {
    await open();
    fireEvent.click(screen.getByTestId("dictation-stop"));
    expect(called("transcribe_live_stop")).toHaveLength(1);
  });

  it("shows the words as they are spoken", async () => {
    await open();
    act(() => push["transcribe-live"]({ payload: job("recording", { committed: "Erster Satz.", partial: "und jetzt" }) }));
    expect(screen.getByTestId("dictation-heard").textContent).toBe("Erster Satz. und jetzt");
  });

  it("shows recognition and correction without a stop button", async () => {
    await open();
    act(() => push["transcribe-live"]({ payload: job("finalizing") }));
    expect(screen.queryByTestId("dictation-stop")).toBeNull();
    expect(screen.getByTestId("dictation-phase").textContent).toMatch(/recognis/i);
    act(() => push["transcribe-live"]({ payload: job("finalizing", { correcting: true }) }));
    expect(screen.getByTestId("dictation-phase").textContent).toMatch(/correcting/i);
  });

  it("the button is disabled until recording starts", async () => {
    status = job("starting");
    await open();
    expect((screen.getByTestId("dictation-stop") as HTMLButtonElement).disabled).toBe(true);
  });

  it("only the card can discard a running dictation", async () => {
    await open();
    expect(screen.queryByTestId("dictation-discard")).toBeNull();
    act(() => push["dictation-overlay"]({ payload: { ...view, mode: "card" } }));
    fireEvent.click(screen.getByTestId("dictation-discard"));
    expect(called("dictation_overlay_discard")).toHaveLength(1);
  });

  it("edits the finished text and copies the edited version", async () => {
    await open();
    act(() => push["dictation-overlay"]({ payload: { mode: "edit", text: "Halo Welt", note: null, ok: true } }));
    const area = screen.getByTestId("dictation-text") as HTMLTextAreaElement;
    expect(area.value).toBe("Halo Welt");
    expect(document.activeElement).toBe(area);
    fireEvent.change(area, { target: { value: "Hallo Welt" } });
    expect(called("dictation_overlay_draft")).toEqual([{ text: "Hallo Welt" }]);
    fireEvent.keyDown(area, { key: "Enter" });
    expect(called("dictation_overlay_accept")).toEqual([]);
    fireEvent.keyDown(area, { key: "Enter", metaKey: true });
    expect(called("dictation_overlay_accept")).toEqual([{ text: "Hallo Welt" }]);
    fireEvent.keyDown(area, { key: "Escape" });
    expect(called("dictation_overlay_discard")).toHaveLength(1);
  });

  it("a view that arrives as an event wins over the one asked for at the start", async () => {
    render(<DictationOverlay />);
    act(() => push["dictation-overlay"]({ payload: { mode: "note", text: "", note: "Eingefügt", ok: true } }));
    await flush();
    expect(screen.getByTestId("dictation-note").textContent).toBe("Eingefügt");
  });
});
