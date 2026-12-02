import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { HueLight, HueStatus } from "../lib/ipc";
import { HUE_ORDER_STORAGE_KEY } from "../lib/hue-order";

const LIGHTS: HueLight[] = [
  { id: "1", name: "Küche Decke Color", on: false, brightness: 100, dimmable: true, supports_color: true, reachable: true },
  { id: "2", name: "Schlaf Decke Color", on: true, brightness: 10, dimmable: true, supports_color: true, reachable: true },
  { id: "3", name: "Schlaf Tisch L", on: false, brightness: 100, dimmable: true, supports_color: false, reachable: false },
];

const STATUS: HueStatus = { paired: true, bridge_ip: "192.168.1.10", connected: true };

const hueStatus = vi.fn(async () => STATUS);
const hueListLights = vi.fn(async () => LIGHTS);

vi.mock("../lib/ipc", () => ({
  HUE_LINK_BUTTON: "link button",
  hueStatus: () => hueStatus(),
  hueListLights: () => hueListLights(),
  hueDiscover: vi.fn(async () => null),
  huePair: vi.fn(async () => {}),
  hueForget: vi.fn(async () => {}),
  hueSetBridgeIp: vi.fn(async () => {}),
  hueSetAll: vi.fn(async () => {}),
  hueSetLight: vi.fn(async () => {}),
}));

vi.mock("./HueBeatSync", () => ({
  HueBeatSync: () => null,
}));

import { HuePanel } from "./HuePanel";

function renderedLampIds(container: HTMLElement): string[] {
  return Array.from(container.querySelectorAll<HTMLElement>("[data-lamp-id]")).map(
    (el) => el.dataset.lampId ?? "",
  );
}

async function open(focused = true) {
  const view = render(<HuePanel focused={focused} onExit={() => {}} />);
  await act(async () => {
    await Promise.resolve();
    await Promise.resolve();
  });
  return view;
}

beforeEach(() => {
  window.localStorage.clear();
  hueStatus.mockClear();
  hueListLights.mockClear();
});

afterEach(() => {
  cleanup();
});

describe("HuePanel — lamp reordering", () => {
  it("respects a previously persisted lamp order from localStorage", async () => {
    window.localStorage.setItem(HUE_ORDER_STORAGE_KEY, JSON.stringify(["3", "1", "2"]));
    const { container } = await open();
    expect(renderedLampIds(container)).toEqual(["3", "1", "2"]);
  });

  it("reorders lamps via Move up / Move down buttons and persists to localStorage", async () => {
    const { container } = await open();
    expect(renderedLampIds(container)).toEqual(["1", "2", "3"]);

    const downButtons = screen.getAllByRole("button", { name: /move down/i });
    fireEvent.click(downButtons[0]);
    expect(renderedLampIds(container)).toEqual(["2", "1", "3"]);
    expect(JSON.parse(window.localStorage.getItem(HUE_ORDER_STORAGE_KEY) ?? "[]")).toEqual([
      "2",
      "1",
      "3",
    ]);

    const upButtons = screen.getAllByRole("button", { name: /move up/i });
    fireEvent.click(upButtons[2]);
    expect(renderedLampIds(container)).toEqual(["2", "3", "1"]);
    expect(JSON.parse(window.localStorage.getItem(HUE_ORDER_STORAGE_KEY) ?? "[]")).toEqual([
      "2",
      "3",
      "1",
    ]);
  });

  it("reorders the selected lamp with Alt+ArrowDown and Alt+ArrowUp", async () => {
    const { container } = await open(true);
    // Row 0 is "All lamps", press ArrowDown to select lamp "1" (row 1).
    fireEvent.keyDown(window, { key: "ArrowDown" });
    fireEvent.keyDown(window, { key: "ArrowDown", altKey: true });
    expect(renderedLampIds(container)).toEqual(["2", "1", "3"]);

    // Selection followed lamp "1" to row 2, so another Alt+ArrowDown moves it to the end.
    fireEvent.keyDown(window, { key: "ArrowDown", altKey: true });
    expect(renderedLampIds(container)).toEqual(["2", "3", "1"]);

    // Alt+ArrowUp moves lamp "1" back up.
    fireEvent.keyDown(window, { key: "ArrowUp", altKey: true });
    expect(renderedLampIds(container)).toEqual(["2", "1", "3"]);
  });

  it("reorders lamps by dragging the grip handle across another lamp card", async () => {
    const { container } = await open();
    const cards = Array.from(container.querySelectorAll<HTMLElement>("[data-lamp-id]"));
    // Mock vertical geometry for the 3 lamp cards (height 100 each: 0..100, 100..200, 200..300).
    cards.forEach((card, idx) => {
      vi.spyOn(card, "getBoundingClientRect").mockReturnValue({
        top: idx * 100,
        bottom: (idx + 1) * 100,
        left: 0,
        right: 300,
        width: 300,
        height: 100,
        x: 0,
        y: idx * 100,
        toJSON: () => ({}),
      });
    });

    const handles = screen.getAllByRole("button", { name: /drag to reorder/i });
    // Drag lamp "1" (index 0) down past the midpoint of lamp "3" (y = 250).
    fireEvent.pointerDown(handles[0], { pointerId: 1, clientY: 50 });
    fireEvent.pointerMove(handles[0], { pointerId: 1, clientY: 260 });
    fireEvent.pointerUp(handles[0], { pointerId: 1, clientY: 260 });

    expect(renderedLampIds(container)).toEqual(["2", "3", "1"]);
    expect(JSON.parse(window.localStorage.getItem(HUE_ORDER_STORAGE_KEY) ?? "[]")).toEqual([
      "2",
      "3",
      "1",
    ]);
  });

  it("drags a lamp upward from bottom to top", async () => {
    const { container } = await open();
    const cards = Array.from(container.querySelectorAll<HTMLElement>("[data-lamp-id]"));
    cards.forEach((card, idx) => {
      vi.spyOn(card, "getBoundingClientRect").mockReturnValue({
        top: idx * 100,
        bottom: (idx + 1) * 100,
        left: 0,
        right: 300,
        width: 300,
        height: 100,
        x: 0,
        y: idx * 100,
        toJSON: () => ({}),
      });
    });

    const handles = screen.getAllByRole("button", { name: /drag to reorder/i });
    // Drag lamp "3" (index 2) up past the midpoint of lamp "1" (y = 50).
    fireEvent.pointerDown(handles[2], { pointerId: 2, clientY: 250 });
    fireEvent.pointerMove(handles[2], { pointerId: 2, clientY: 20 });
    fireEvent.pointerUp(handles[2], { pointerId: 2, clientY: 20 });

    expect(renderedLampIds(container)).toEqual(["3", "1", "2"]);
  });

  it("disables Move up on the first lamp and Move down on the last lamp", async () => {
    await open();
    const upButtons = screen.getAllByRole("button", { name: /move up/i }) as HTMLButtonElement[];
    const downButtons = screen.getAllByRole("button", { name: /move down/i }) as HTMLButtonElement[];
    expect(upButtons[0].disabled).toBe(true);
    expect(upButtons[1].disabled).toBe(false);
    expect(downButtons[downButtons.length - 1].disabled).toBe(true);
    expect(downButtons[0].disabled).toBe(false);
  });

  it("keeps All lamps pinned when pressing Alt+ArrowDown on row 0 or Alt+ArrowUp on row 1", async () => {
    const { container } = await open(true);
    // Row 0 is "All lamps" — Alt+ArrowDown must not move it or reorder lamps.
    fireEvent.keyDown(window, { key: "ArrowDown", altKey: true });
    expect(renderedLampIds(container)).toEqual(["1", "2", "3"]);

    // Select row 1 (first lamp) — Alt+ArrowUp must not cross above "All lamps".
    fireEvent.keyDown(window, { key: "ArrowDown" });
    fireEvent.keyDown(window, { key: "ArrowUp", altKey: true });
    expect(renderedLampIds(container)).toEqual(["1", "2", "3"]);
  });

  it("hides reorder handles and buttons when only one lamp exists", async () => {
    hueListLights.mockResolvedValueOnce([LIGHTS[0]]);
    await open();
    expect(screen.queryByRole("button", { name: /drag to reorder/i })).toBeNull();
    expect(screen.queryByRole("button", { name: /move up/i })).toBeNull();
    expect(screen.queryByRole("button", { name: /move down/i })).toBeNull();
  });

  it("preserves custom order across refresh and appends newly discovered lamps", async () => {
    window.localStorage.setItem(HUE_ORDER_STORAGE_KEY, JSON.stringify(["3", "1", "2"]));
    const { container } = await open();
    expect(renderedLampIds(container)).toEqual(["3", "1", "2"]);

    const extra: HueLight = {
      id: "4",
      name: "Flur",
      on: false,
      brightness: 50,
      dimmable: true,
      supports_color: false,
      reachable: true,
    };
    hueListLights.mockResolvedValueOnce([...LIGHTS, extra]);
    fireEvent.click(screen.getByTitle(/refresh/i));
    await act(async () => {
      await Promise.resolve();
      await Promise.resolve();
    });

    expect(renderedLampIds(container)).toEqual(["3", "1", "2", "4"]);
  });
});
