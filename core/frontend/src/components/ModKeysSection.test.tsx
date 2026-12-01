import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import type { ModKeysView } from "../lib/ipc";
import type { ModKeysConfig } from "../lib/modkeys";
import { NO_MODS } from "../lib/mouse-rules";

const base: ModKeysConfig = {
  hyper: false,
  hyper_escape: true,
  drag: true,
  drag_mods: { ...NO_MODS, ctrl: true, meta: true },
  resize_mods: { ...NO_MODS, ctrl: true, alt: true },
  taps: [{ id: "d1", key: "meta", action: { type: "mute_toggle" }, app: null, app_name: null, enabled: true }],
};

let view: ModKeysView;
const set = vi.fn(async (config: ModKeysConfig) => {
  view = { ...view, config: { ...config, taps: config.taps.map((r, i) => ({ ...r, id: r.id || `n${i}` })) } };
  return view;
});

vi.mock("../lib/ipc", () => ({
  modkeysGet: async () => view,
  modkeysSet: (c: ModKeysConfig) => set(c),
  listActionHotkeys: async () => [],
  aiTasksState: async () => ({ tasks: [], running: [], paused: false }),
  listApps: async () => [],
  appBundleId: async () => null,
  actionsApprove: async () => undefined,
}));

import { ModKeysSection } from "./ModKeysSection";

describe("ModKeysSection", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    view = { config: structuredClone(base), unapproved: [], supported: true, tap_ok: true, accessibility: true };
  });
  afterEach(cleanup);

  it("lists double-tap rules and switches the hyper key on", async () => {
    render(<ModKeysSection />);
    const box = await screen.findByTestId("modkeys");
    expect(box.querySelector("li")!.textContent).toContain("everywhere");
    fireEvent.click(screen.getByLabelText("Caps Lock as hyper key"));
    await waitFor(() => expect(set).toHaveBeenCalled());
    expect(set.mock.calls[0][0].hyper).toBe(true);
    expect(set.mock.calls[0][0].taps).toEqual(base.taps);
  });

  it("does not save two equal drag combinations", async () => {
    render(<ModKeysSection />);
    await screen.findByTestId("modkeys");
    // Resize: add Cmd, remove Alt → equals the move combination.
    fireEvent.click(screen.getByLabelText("Resize: Cmd"));
    expect(set).toHaveBeenCalledTimes(1);
    fireEvent.click(screen.getByLabelText("Resize: Alt (Option)"));
    await waitFor(() => expect(screen.getByText(/must differ/)).toBeTruthy());
    expect(set).toHaveBeenCalledTimes(1);
  });

  it("adds a double-tap rule through the editor", async () => {
    render(<ModKeysSection />);
    fireEvent.click(await screen.findByText("New rule"));
    const editor = screen.getByTestId("modtap-editor");
    fireEvent.change(editor.querySelector("select")!, { target: { value: "alt" } });
    fireEvent.click(screen.getByText("Save").closest("button")!);
    await waitFor(() => expect(set).toHaveBeenCalled());
    expect(set.mock.calls[0][0].taps[1].key).toBe("alt");
  });
});
