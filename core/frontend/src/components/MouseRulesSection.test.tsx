import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import type { MouseRulesView } from "../lib/ipc";
import { NO_MODS, type MouseRule } from "../lib/mouse-rules";

const middle: MouseRule = { id: "m1", trigger: { type: "button", button: 2 }, mods: NO_MODS, action: { type: "mute_toggle" }, app: null, app_name: null, enabled: true };
const thumb: MouseRule = {
  id: "m2",
  trigger: { type: "wheel", dir: "left" },
  mods: NO_MODS,
  action: { type: "prev_tab" },
  app: "com.apple.Safari",
  app_name: "Safari",
  enabled: true,
};

let view: MouseRulesView;
const set = vi.fn(async (rules: MouseRule[]) => {
  view = { ...view, rules: rules.map((r, i) => ({ ...r, id: r.id || `n${i}` })) };
  return view;
});

vi.mock("../lib/ipc", () => ({
  mouseRulesGet: async () => view,
  mouseRulesSet: (r: MouseRule[]) => set(r),
  listActionHotkeys: async () => [],
  aiTasksState: async () => ({ tasks: [], running: [], paused: false }),
  listApps: async () => [],
  appBundleId: async () => null,
  actionsApprove: async () => undefined,
}));

import { MouseRulesSection } from "./MouseRulesSection";

describe("MouseRulesSection", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    view = { rules: [middle, thumb], unapproved: [], supported: true, tap_ok: true, accessibility: true };
  });
  afterEach(cleanup);

  it("lists each rule as trigger → action with where it applies", async () => {
    render(<MouseRulesSection />);
    const rows = (await screen.findByTestId("mouse-rules")).querySelectorAll("li");
    expect(rows).toHaveLength(2);
    expect(rows[0].textContent).toContain("Middle button");
    expect(rows[0].textContent).toContain("everywhere");
    expect(rows[1].textContent).toContain("Wheel left");
    expect(rows[1].textContent).toContain("only Safari");
  });

  it("switches a rule off through a save of the whole list", async () => {
    render(<MouseRulesSection />);
    fireEvent.click((await screen.findAllByRole("checkbox"))[0]);
    await waitFor(() => expect(set).toHaveBeenCalled());
    expect(set.mock.calls[0][0][0].enabled).toBe(false);
    expect(set.mock.calls[0][0][1]).toEqual(thumb);
  });

  it("a left click cannot be saved without Ctrl, Alt or Cmd", async () => {
    render(<MouseRulesSection />);
    fireEvent.click(await screen.findByText("New rule"));
    const editor = screen.getByTestId("mouse-rule-editor");
    fireEvent.change(editor.querySelector("select")!, { target: { value: "button:0" } });
    const save = screen.getByText("Save").closest("button")!;
    expect(save.disabled).toBe(true);
    // Shift alone is not enough …
    fireEvent.click(screen.getByLabelText("Shift"));
    expect(save.disabled).toBe(true);
    // … Alt is.
    fireEvent.click(screen.getByLabelText("Alt (Option)"));
    expect(save.disabled).toBe(false);
    fireEvent.click(save);
    await waitFor(() => expect(set).toHaveBeenCalled());
    const saved = set.mock.calls[0][0][2];
    expect(saved.trigger).toEqual({ type: "button", button: 0 });
    expect(saved.mods).toEqual({ ctrl: false, shift: true, alt: true, meta: false });
  });

  it("deleting asks twice", async () => {
    render(<MouseRulesSection />);
    const del = (await screen.findAllByLabelText("Delete"))[0];
    fireEvent.click(del);
    expect(set).not.toHaveBeenCalled();
    fireEvent.click(screen.getByLabelText("Really delete?"));
    await waitFor(() => expect(set).toHaveBeenCalled());
    expect(set.mock.calls[0][0]).toEqual([thumb]);
  });

  it("says so when the permission is missing or the system has no mouse rules", async () => {
    view = { ...view, accessibility: false };
    render(<MouseRulesSection />);
    expect((await screen.findByTestId("mouse-rules")).textContent).toContain("Accessibility");
    cleanup();
    view = { ...view, supported: false };
    render(<MouseRulesSection />);
    expect(await screen.findByText(/only available on macOS/)).toBeTruthy();
  });
});
