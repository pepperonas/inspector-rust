import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import type { KeysView } from "../lib/ipc";
import type { KeyRule } from "../lib/key-rules";

const mute: KeyRule = { id: "k1", keys: "Ctrl+Alt+KeyM", action: { type: "mute_toggle" }, app: null, app_name: null, enabled: true };
const term: KeyRule = {
  id: "k2",
  keys: "Ctrl+KeyJ",
  action: { type: "shell", command: "say hi" },
  app: "com.googlecode.iterm2",
  app_name: "iTerm",
  enabled: true,
};

let view: KeysView;
const set = vi.fn(async (rules: KeyRule[]) => {
  view = { ...view, rules: rules.map((r, i) => ({ ...r, id: r.id || `n${i}` })) };
  return view;
});

vi.mock("../lib/ipc", () => ({
  keysGet: async () => view,
  keysSet: (r: KeyRule[]) => set(r),
  listActionHotkeys: async () => [],
  aiTasksState: async () => ({ tasks: [], running: [], paused: false }),
  listApps: async () => [],
  appBundleId: async () => null,
  actionsApprove: async () => undefined,
}));

import { KeyRulesSection } from "./KeyRulesSection";

const press = (init: KeyboardEventInit) => window.dispatchEvent(new KeyboardEvent("keydown", { bubbles: true, cancelable: true, ...init }));

describe("KeyRulesSection", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    view = { rules: [mute, term], unapproved: [], failed: [], per_app: true, tap_ok: true };
  });
  afterEach(cleanup);

  it("lists each rule as shortcut → action with where it applies", async () => {
    render(<KeyRulesSection />);
    const list = await screen.findByTestId("key-rules");
    const rows = list.querySelectorAll("li");
    expect(rows).toHaveLength(2);
    expect(rows[0].textContent).toContain("everywhere");
    expect(rows[1].textContent).toContain("only iTerm");
  });

  it("switches a rule off through a save of the whole list", async () => {
    render(<KeyRulesSection />);
    const boxes = await screen.findAllByRole("checkbox");
    fireEvent.click(boxes[0]);
    await waitFor(() => expect(set).toHaveBeenCalled());
    expect(set.mock.calls[0][0][0].enabled).toBe(false);
    expect(set.mock.calls[0][0][1]).toEqual(term);
  });

  it("records a shortcut for a new rule and saves it", async () => {
    render(<KeyRulesSection />);
    fireEvent.click(await screen.findByText("New rule"));
    const save = screen.getByText("Save").closest("button")!;
    expect(save.disabled).toBe(true);
    expect(screen.getByText("Record a shortcut")).toBeTruthy();
    // Click the capture field, press the keys.
    fireEvent.click(screen.getByTestId("key-rule-editor").querySelector("button")!);
    press({ code: "KeyK", key: "k", ctrlKey: true, altKey: true });
    await waitFor(() => expect(save.disabled).toBe(false));
    fireEvent.click(save);
    await waitFor(() => expect(set).toHaveBeenCalled());
    const sent = set.mock.calls[0][0];
    expect(sent).toHaveLength(3);
    expect(sent[2]).toMatchObject({ keys: "Ctrl+Alt+KeyK", action: { type: "mute_toggle" }, app: null, enabled: true });
    // The editor closes after a save that went through.
    await waitFor(() => expect(screen.queryByTestId("key-rule-editor")).toBeNull());
  });

  it("keeps the editor open and shows why when the save is refused", async () => {
    set.mockRejectedValueOnce("Ctrl+Space is already used by the popup hotkey.");
    render(<KeyRulesSection />);
    fireEvent.click(await screen.findByText("New rule"));
    fireEvent.click(screen.getByTestId("key-rule-editor").querySelector("button")!);
    press({ code: "Space", key: " ", ctrlKey: true });
    const save = screen.getByText("Save").closest("button")!;
    await waitFor(() => expect(save.disabled).toBe(false));
    fireEvent.click(save);
    expect(await screen.findByText(/already used by the popup hotkey/)).toBeTruthy();
    expect(screen.getByTestId("key-rule-editor")).toBeTruthy();
  });

  it("deletes only after a second click", async () => {
    render(<KeyRulesSection />);
    const del = (await screen.findAllByLabelText("Delete"))[0];
    fireEvent.click(del);
    expect(set).not.toHaveBeenCalled();
    fireEvent.click(screen.getByLabelText("Really delete?"));
    await waitFor(() => expect(set).toHaveBeenCalled());
    expect(set.mock.calls[0][0]).toEqual([term]);
  });

  it("says when a shortcut was refused by the system, a script waits for approval or the tap is missing", async () => {
    view = { rules: [mute, term], unapproved: ["k2"], failed: ["k1"], per_app: true, tap_ok: false };
    render(<KeyRulesSection />);
    expect(await screen.findByText(/not registered/)).toBeTruthy();
    expect(screen.getByText("Approve…")).toBeTruthy();
    expect(screen.getByText(/Accessibility permission/)).toBeTruthy();
  });

  it("offers no app choice where rules for one app are not possible", async () => {
    view = { ...view, per_app: false };
    render(<KeyRulesSection />);
    fireEvent.click(await screen.findByText("New rule"));
    expect(screen.queryByText("Where")).toBeNull();
  });
});
