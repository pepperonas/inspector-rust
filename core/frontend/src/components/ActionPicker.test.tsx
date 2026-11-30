import { describe, it, expect, vi } from "vitest";
import { render, screen, fireEvent } from "@testing-library/react";
import { useState } from "react";

vi.mock("./HotkeyCapture", () => ({ HotkeyCapture: () => <span data-testid="capture" /> }));

import { ActionPicker } from "./ActionPicker";
import type { BindingAction } from "../lib/gesture-bindings";

const choices = { hotkeys: [], tasks: [] };

function Host({ start, onValue }: { start: BindingAction | null; onValue?: (a: BindingAction | null) => void }) {
  const [value, setValue] = useState<BindingAction | null>(start);
  return (
    <ActionPicker
      value={value}
      noneLabel="Nothing"
      label="Action"
      choices={choices}
      onChange={(a) => {
        setValue(a);
        onValue?.(a);
      }}
    />
  );
}

describe("ActionPicker", () => {
  it("groups the actions and offers 'nothing' unless one is required", () => {
    const { unmount } = render(<Host start={null} />);
    const select = screen.getByLabelText("Action") as HTMLSelectElement;
    expect(select.querySelectorAll("optgroup").length).toBe(7);
    expect(select.options[0].textContent).toBe("Nothing");
    expect([...select.options].some((o) => o.textContent === "Arrange window")).toBe(true);
    unmount();
    render(<ActionPicker required value={{ type: "mute_toggle" }} noneLabel="" label="Action" choices={choices} onChange={() => {}} />);
    expect([...(screen.getByLabelText("Action") as HTMLSelectElement).options].some((o) => o.value === "")).toBe(false);
  });

  it("asks for the layout of a window action", () => {
    const seen: (BindingAction | null)[] = [];
    render(<Host start={null} onValue={(a) => seen.push(a)} />);
    fireEvent.change(screen.getByLabelText("Action"), { target: { value: "window" } });
    expect(seen[seen.length - 1]).toEqual({ type: "window", layout: "maximize" });
    fireEvent.change(screen.getByLabelText("Layout"), { target: { value: "right_third" } });
    expect(seen[seen.length - 1]).toEqual({ type: "window", layout: "right_third" });
  });

  it("builds a sequence step by step and never nests one", () => {
    const seen: (BindingAction | null)[] = [];
    render(<Host start={{ type: "sequence", steps: [], pause_ms: 0 }} onValue={(a) => seen.push(a)} />);
    fireEvent.click(screen.getByText("Add step"));
    fireEvent.click(screen.getByText("Add step"));
    const step = screen.getByLabelText("Step 2") as HTMLSelectElement;
    expect([...step.options].some((o) => o.value === "sequence")).toBe(false);
    expect([...step.options].some((o) => o.value === "")).toBe(false);
    fireEvent.change(step, { target: { value: "mute_toggle" } });
    fireEvent.click(screen.getByLabelText("Remove step 1"));
    expect(seen[seen.length - 1]).toEqual({ type: "sequence", steps: [{ type: "mute_toggle" }], pause_ms: 0 });
    fireEvent.change(screen.getByLabelText("Pause between steps"), { target: { value: "99999" } });
    expect((seen[seen.length - 1] as { pause_ms: number }).pause_ms).toBe(5000);
  });

  it("says where a script runs", () => {
    render(<Host start={{ type: "shell", command: "ls" }} />);
    expect(screen.getByText(/only run on the Mac where they were saved/)).toBeTruthy();
    fireEvent.change(screen.getByLabelText("Shell command"), { target: { value: "open -a Safari" } });
    expect((screen.getByLabelText("Shell command") as HTMLTextAreaElement).value).toBe("open -a Safari");
  });
});
