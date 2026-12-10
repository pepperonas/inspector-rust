import { describe, it, expect, afterEach, beforeEach, vi } from "vitest";
import { render, cleanup, screen, fireEvent, act } from "@testing-library/react";

const calls: { cmd: string; args: Record<string, unknown> }[] = [];
let failSave: string | null = null;

vi.mock("@tauri-apps/api/core", () => ({
  invoke: (cmd: string, args: Record<string, unknown>) => {
    calls.push({ cmd, args });
    if (cmd === "automation_save" && failSave) return Promise.reject(failSave);
    return Promise.resolve({ list: [], status: { running: false, progress: null }, unapproved: [] });
  },
  convertFileSrc: (p: string) => p,
}));

import { AutomationCommandPreview, renderedSteps, SAVE_DELAY_MS } from "./AutomationCommandPreview";
import { automationRun, emptyAutomation, type Automation, type Step } from "../lib/automation";
import { MAIN_SEARCH_ATTR } from "../hooks/useKeyboardNav";

function wa(text = "Hi {text}!"): Automation {
  const a = emptyAutomation();
  a.id = "a1";
  a.name = "WhatsApp senden";
  a.keyword = "wa";
  a.steps = [{ type: "paste", text }, { type: "key", keys: "Enter" }];
  return a;
}

/** Three distinguishable steps: paste A, wait 100, key Enter. */
function three(): Automation {
  const a = wa("A");
  a.steps = [
    { type: "paste", text: "A" },
    { type: "wait", ms: 100 },
    { type: "key", keys: "Enter" },
  ];
  return a;
}

const saves = () => calls.filter((c) => c.cmd === "automation_save");
const savedOrder = (i = 0) =>
  ((saves()[i].args.automation as Automation).steps as Step[]).map((s) => s.type);

let search: HTMLInputElement;

beforeEach(() => {
  calls.length = 0;
  failSave = null;
  search = document.createElement("input");
  search.setAttribute(MAIN_SEARCH_ATTR, "");
  document.body.appendChild(search);
  search.focus();
});

afterEach(() => {
  cleanup();
  search.remove();
  vi.useRealTimers();
});

/** Give the rows a layout: 20 px each, from y = 0. */
function layoutRows() {
  for (const el of document.querySelectorAll<HTMLElement>("[data-key]")) {
    const key = Number(el.dataset.key);
    el.getBoundingClientRect = () => {
      // The row's place is its index among the siblings right now.
      const i = Array.from(el.parentElement!.querySelectorAll("[data-key]")).indexOf(el);
      void key;
      return { top: i * 20, bottom: i * 20 + 20, height: 20, left: 0, right: 100, width: 100, x: 0, y: i * 20, toJSON() {} } as DOMRect;
    };
  }
}

function pointer(type: string, clientY: number, pointerId = 1) {
  const e = new PointerEvent(type, { clientY, pointerId, bubbles: true });
  window.dispatchEvent(e);
}

async function flush() {
  await act(async () => {
    vi.advanceTimersByTime(SAVE_DELAY_MS + 10);
  });
  await act(async () => {});
}

describe("AutomationCommandPreview", () => {
  it("shows the typed text and the steps with it filled in", () => {
    render(<AutomationCommandPreview automation={wa()} text="hallo Welt" />);
    expect(screen.getByTestId("automation-text").textContent).toBe("hallo Welt");
    expect(screen.getByTestId("automation-steps").textContent).toContain("Hi hallo Welt!");
  });

  it("asks for a text when the automation needs one", () => {
    render(<AutomationCommandPreview automation={wa()} text="" />);
    expect(screen.getByTestId("automation-needs-text").textContent).toContain("wa");
  });

  it("says a fixed text stays fixed", () => {
    render(<AutomationCommandPreview automation={wa("Gruß")} text="ignored" />);
    expect(screen.queryByTestId("automation-text")).toBeNull();
    expect(screen.getByTestId("automation-steps").textContent).toContain("Gruß");
  });

  it("renders a copy and never touches the automation", () => {
    const a = wa();
    const before = JSON.stringify(a);
    const steps = renderedSteps(a, "x");
    expect(steps[0]).toEqual({ type: "paste", text: "Hi x!" });
    expect(JSON.stringify(a)).toBe(before);
  });
});

describe("reordering with the keyboard", () => {
  it("⌥↓ from the search field moves the selected step and saves the new order once", async () => {
    vi.useFakeTimers();
    render(<AutomationCommandPreview automation={three()} text="" />);
    const e = fireEvent.keyDown(search, { key: "ArrowDown", altKey: true });
    expect(e).toBe(false); // handled: the result list must not move too
    expect(screen.getByTestId("automation-step-1").textContent).toContain("A");
    expect(saves()).toHaveLength(0); // not per key press
    await flush();
    expect(saves()).toHaveLength(1);
    expect(savedOrder()).toEqual(["wait", "paste", "key"]);
    // The stored template is saved, never the rendered text.
    expect(saves()[0].args.builtins).toBeInstanceOf(Array);
  });

  it("several presses in a row save once, with the last order", async () => {
    vi.useFakeTimers();
    render(<AutomationCommandPreview automation={three()} text="" />);
    fireEvent.keyDown(search, { key: "ArrowDown", altKey: true });
    fireEvent.keyDown(search, { key: "ArrowDown", altKey: true });
    await flush();
    expect(saves()).toHaveLength(1);
    expect(savedOrder()).toEqual(["wait", "key", "paste"]);
  });

  it("⌥↑ on the first step does nothing", async () => {
    vi.useFakeTimers();
    render(<AutomationCommandPreview automation={three()} text="" />);
    fireEvent.keyDown(search, { key: "ArrowUp", altKey: true });
    await flush();
    expect(saves()).toHaveLength(0);
  });

  it("plain ↑/↓ from the search field stay with the result list", () => {
    render(<AutomationCommandPreview automation={three()} text="" />);
    const e = fireEvent.keyDown(search, { key: "ArrowDown" });
    expect(e).toBe(true); // not prevented
    expect(screen.getByTestId("automation-step-0").dataset.selected).toBe("true");
  });

  it("plain ↓ moves the selection when the preview has the focus", () => {
    render(<AutomationCommandPreview automation={three()} text="" />);
    const list = screen.getByTestId("automation-steps");
    list.focus();
    fireEvent.keyDown(list, { key: "ArrowDown" });
    expect(screen.getByTestId("automation-step-1").dataset.selected).toBe("true");
  });

  it("⌘Z undoes the last move and saves the old order", async () => {
    vi.useFakeTimers();
    render(<AutomationCommandPreview automation={three()} text="" />);
    fireEvent.keyDown(search, { key: "ArrowDown", altKey: true });
    await flush();
    fireEvent.keyDown(search, { key: "z", metaKey: true });
    expect(screen.getByTestId("automation-step-0").textContent).toContain("A");
    await flush();
    expect(saves()).toHaveLength(2);
    expect(savedOrder(1)).toEqual(["paste", "wait", "key"]);
    // One step of history: a second ⌘Z is the search field's again.
    const e = fireEvent.keyDown(search, { key: "z", metaKey: true });
    expect(e).toBe(true);
  });

  it("shows a failed save and the stored order again", async () => {
    vi.useFakeTimers();
    failSave = "disk full";
    render(<AutomationCommandPreview automation={three()} text="" />);
    fireEvent.keyDown(search, { key: "ArrowDown", altKey: true });
    await flush();
    expect(screen.getByTestId("automation-save-error").textContent).toContain("disk full");
    expect(screen.getByTestId("automation-step-0").textContent).toContain("A");
  });

  it("a run started right after a move runs the new order", async () => {
    render(<AutomationCommandPreview automation={three()} text="" />);
    fireEvent.keyDown(search, { key: "ArrowDown", altKey: true });
    await act(async () => {
      await automationRun("a1", null);
    });
    const cmds = calls.map((c) => c.cmd);
    expect(cmds).toEqual(["automation_save", "automation_run"]);
    expect(savedOrder()).toEqual(["wait", "paste", "key"]);
  });

  it("leaving the preview writes a pending move", async () => {
    vi.useFakeTimers();
    const { unmount } = render(<AutomationCommandPreview automation={three()} text="" />);
    fireEvent.keyDown(search, { key: "ArrowDown", altKey: true });
    unmount();
    expect(saves()).toHaveLength(1);
    expect(savedOrder()).toEqual(["wait", "paste", "key"]);
    await flush();
    expect(saves()).toHaveLength(1);
  });

  it("“Open in the editor” hands over the order on screen", () => {
    const open = vi.fn();
    render(<AutomationCommandPreview automation={three()} text="" onOpenEditor={open} />);
    fireEvent.keyDown(search, { key: "ArrowDown", altKey: true });
    fireEvent.click(screen.getByTestId("automation-open-editor"));
    expect((open.mock.calls[0][0] as Automation).steps.map((s) => s.type)).toEqual(["wait", "paste", "key"]);
  });
});

describe("reordering by dragging", () => {
  it("a drag saves exactly once, at the end, however far it moves", async () => {
    vi.useFakeTimers();
    render(<AutomationCommandPreview automation={three()} text="" />);
    layoutRows();
    fireEvent.pointerDown(screen.getByTestId("automation-step-handle-0"), { pointerId: 1, button: 0, clientY: 10 });
    for (let y = 12; y <= 58; y += 4) pointer("pointermove", y);
    await flush();
    expect(saves()).toHaveLength(0); // never while moving
    pointer("pointerup", 58);
    await flush();
    expect(saves()).toHaveLength(1);
    expect(savedOrder()).toEqual(["wait", "key", "paste"]);
  });

  it("finishes even when the row changed place in the DOM", async () => {
    vi.useFakeTimers();
    render(<AutomationCommandPreview automation={three()} text="" />);
    layoutRows();
    const handle = screen.getByTestId("automation-step-handle-0");
    fireEvent.pointerDown(handle, { pointerId: 1, button: 0, clientY: 10 });
    pointer("pointermove", 35);
    // Moving the row's node drops pointer capture in a real browser: the
    // up event no longer reaches the handle, only the window.
    const row = handle.closest("li")!;
    row.parentElement!.appendChild(row);
    pointer("pointerup", 35);
    await flush();
    expect(saves()).toHaveLength(1);
  });

  it("another pointer or a cancel never moves anything", async () => {
    vi.useFakeTimers();
    render(<AutomationCommandPreview automation={three()} text="" />);
    layoutRows();
    fireEvent.pointerDown(screen.getByTestId("automation-step-handle-0"), { pointerId: 1, button: 0, clientY: 10 });
    pointer("pointermove", 58);
    pointer("pointerup", 58, 2); // a second finger
    pointer("pointercancel", 58);
    await flush();
    expect(saves()).toHaveLength(0);
    expect(screen.getByTestId("automation-step-0").textContent).toContain("A");
  });

  it("shows a drop line while the target differs from the start", () => {
    render(<AutomationCommandPreview automation={three()} text="" />);
    layoutRows();
    fireEvent.pointerDown(screen.getByTestId("automation-step-handle-0"), { pointerId: 1, button: 0, clientY: 10 });
    act(() => pointer("pointermove", 45));
    expect(screen.getByTestId("automation-drop-line")).toBeTruthy();
    act(() => pointer("pointercancel", 45));
    expect(screen.queryByTestId("automation-drop-line")).toBeNull();
  });
});
