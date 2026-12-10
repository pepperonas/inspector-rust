import { describe, it, expect, afterEach, beforeEach, vi } from "vitest";
import { render, cleanup, act, fireEvent, screen } from "@testing-library/react";

const calls: { cmd: string; args: unknown }[] = [];
const stored: { list: unknown[] } = { list: [] };

vi.mock("@tauri-apps/api/core", () => ({
  invoke: (cmd: string, args: unknown) => {
    calls.push({ cmd, args });
    const view = { list: stored.list, status: { running: false, progress: null }, unapproved: [] };
    return Promise.resolve(view);
  },
  convertFileSrc: (p: string) => p,
}));
vi.mock("@tauri-apps/api/event", () => ({ listen: () => Promise.resolve(() => {}) }));
vi.mock("../lib/ipc", () => ({
  listActionHotkeys: () => Promise.resolve([]),
  aiTasksState: () => Promise.resolve({ tasks: [] }),
  listApps: () => Promise.resolve([]),
}));

import { AutomationPanel } from "./AutomationPanel";
import { emptyAutomation, type Automation } from "../lib/automation";

function draft(): Automation {
  const a = emptyAutomation();
  a.name = "WhatsApp senden";
  a.steps = [{ type: "paste", text: "Hallo " }, { type: "key", keys: "Enter" }];
  return a;
}

async function open(d: Automation) {
  render(
    <AutomationPanel arg="" focused runSignal={0} draft={d} onDraftConsumed={() => {}} onExit={() => {}} />,
  );
  await act(async () => {});
}

beforeEach(() => {
  calls.length = 0;
  stored.list = [];
});
afterEach(cleanup);

describe("AutomationPanel keyword", () => {
  it("refuses a built-in keyword and disables Save", async () => {
    await open(draft());
    fireEvent.change(screen.getByTestId("auto-keyword"), { target: { value: "auto" } });
    expect(screen.getByTestId("auto-keyword-note").textContent).toMatch(/auto/);
    expect(screen.getByTestId("auto-keyword").getAttribute("aria-invalid")).toBe("true");
    expect((screen.getByText("Save") as HTMLButtonElement).disabled).toBe(true);
  });

  it("refuses a keyword another automation already has", async () => {
    stored.list = [{ ...draft(), id: "a7", name: "Other", keyword: "wa" }];
    await open(draft());
    fireEvent.change(screen.getByTestId("auto-keyword"), { target: { value: "wa" } });
    expect(screen.getByTestId("auto-keyword-note").textContent).toContain("Other");
  });

  it("inserts {text} and saves the keyword lower-cased with the built-in list", async () => {
    await open(draft());
    fireEvent.change(screen.getByTestId("auto-keyword"), { target: { value: "WA" } });
    expect((screen.getByTestId("auto-keyword") as HTMLInputElement).value).toBe("wa");
    fireEvent.click(screen.getByText("Insert {text}"));
    expect((screen.getByLabelText("Paste text") as HTMLTextAreaElement).value).toBe("Hallo {text}");
    await act(async () => {
      fireEvent.click(screen.getByText("Save"));
    });
    const save = calls.find((c) => c.cmd === "automation_save");
    expect(save).toBeTruthy();
    const args = save!.args as { automation: Automation; builtins: string[] };
    expect(args.automation.keyword).toBe("wa");
    expect(args.automation.steps[0]).toEqual({ type: "paste", text: "Hallo {text}" });
    expect(args.builtins).toContain("auto");
    expect(args.builtins).toContain("kill");
  });
});
