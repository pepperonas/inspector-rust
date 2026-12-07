import { act, fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("@tauri-apps/api/event", () => ({ listen: () => Promise.resolve(() => undefined) }));
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: () => Promise.resolve(null) }));
vi.mock("@tauri-apps/api/webviewWindow", () => ({
  getCurrentWebviewWindow: () => ({ onDragDropEvent: () => Promise.resolve(() => undefined) }),
}));
vi.mock("@tanstack/react-virtual", () => ({
  useVirtualizer: ({ count }: { count: number }) => ({
    getTotalSize: () => count * 26,
    getVirtualItems: () => Array.from({ length: count }, (_, i) => ({ index: i, start: i * 26 })),
    scrollToIndex: () => undefined,
  }),
}));

const entry = (name: string, kind = "file", size = 10) => ({ name, kind, size, modified: "2026-01-01 10:00", perms: "-rw-rw----", target: null });
const tree: Record<string, ReturnType<typeof entry>[]> = {
  "/sdcard": [entry("DCIM", "dir"), entry(".nomedia"), entry("a.pdf", "file", 2048)],
  "/sdcard/DCIM": [entry("Camera", "dir")],
};
const list = vi.fn((_s: string, p: string, _r: boolean) =>
  tree[p] ? Promise.resolve({ path: p, entries: tree[p] }) : Promise.reject("adb.files.denied"),
);
const del = vi.fn((_s: string, _p: string[], _r: boolean) => Promise.resolve());
const dl = vi.fn((_s: string, _i: unknown[], _r: boolean, _o: boolean) => Promise.resolve(1));
vi.mock("../../lib/adb-files", async (orig) => ({
  ...(await orig<typeof import("../../lib/adb-files")>()),
  filesList: (s: string, p: string, r: boolean) => list(s, p, r),
  filesRoot: () => Promise.resolve(false),
  filesDelete: (s: string, p: string[], r: boolean) => del(s, p, r),
  filesDownload: (s: string, i: unknown[], r: boolean, o: boolean) => dl(s, i, r, o),
}));

import { FilesTab } from "./FilesTab";

async function flush() {
  await act(async () => {
    for (let i = 0; i < 6; i++) await Promise.resolve();
  });
}

beforeEach(() => {
  localStorage.clear();
  list.mockClear();
  del.mockClear();
  dl.mockClear();
});

describe("FilesTab", () => {
  it("starts in shared storage, hides dot files, Enter opens a folder and ⌫ goes back", async () => {
    render(<FilesTab serial="R5CX" />);
    await flush();
    expect(list).toHaveBeenCalledWith("R5CX", "/sdcard", false);
    expect(screen.queryByText(".nomedia")).toBeNull();
    const l = screen.getByTestId("fs-list");
    fireEvent.keyDown(l, { key: "Enter" });
    await flush();
    expect(screen.getByText("Camera")).toBeTruthy();
    expect(localStorage.getItem("ir.adb.files.path.R5CX")).toBe("/sdcard/DCIM");
    fireEvent.keyDown(l, { key: "Backspace" });
    await flush();
    expect(screen.getByText("a.pdf")).toBeTruthy();
  });

  it("a folder adb may not read says why", async () => {
    render(<FilesTab serial="R5CX" />);
    await flush();
    fireEvent.click(screen.getByText("App data"));
    await flush();
    expect(screen.getByText(/No access/)).toBeTruthy();
  });

  it("delete needs two clicks and only takes the marked item", async () => {
    render(<FilesTab serial="R5CX" />);
    await flush();
    const l = screen.getByTestId("fs-list");
    fireEvent.keyDown(l, { key: "ArrowDown" });
    fireEvent.keyDown(l, { key: " " });
    const btn = screen.getByText("Delete").closest("button")!;
    fireEvent.click(btn);
    expect(del).not.toHaveBeenCalled();
    fireEvent.click(screen.getByText(/Really delete 1/).closest("button")!);
    await flush();
    expect(del).toHaveBeenCalledWith("R5CX", ["/sdcard/a.pdf"], false);
  });

  it("Enter on a file opens it (downloads to the cache and opens)", async () => {
    render(<FilesTab serial="R5CX" />);
    await flush();
    const l = screen.getByTestId("fs-list");
    fireEvent.keyDown(l, { key: "ArrowDown" });
    fireEvent.keyDown(l, { key: "Enter" });
    expect(dl).toHaveBeenCalledWith("R5CX", [{ path: "/sdcard/a.pdf", kind: "file", size: 2048 }], false, true);
  });
});
