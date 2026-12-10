import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import type { TranscribeFile, TranscribeJob } from "../lib/ipc";

const ipc = vi.hoisted(() => ({
  cancelled: 0,
  revealed: [] as string[],
  copied: [] as number[],
  pinned: [] as boolean[],
  drop: null as null | ((e: { payload: { type: string; paths?: string[] } }) => void),
}));
vi.mock("@tauri-apps/api/webviewWindow", () => ({
  getCurrentWebviewWindow: () => ({
    onDragDropEvent: (h: (e: { payload: { type: string; paths?: string[] } }) => void) => {
      ipc.drop = h;
      return Promise.resolve(() => {
        ipc.drop = null;
      });
    },
  }),
}));
vi.mock("../lib/ipc", () => ({
  setSuppressHide: vi.fn(async (on: boolean) => {
    ipc.pinned.push(on);
  }),
  transcribeCopyText: vi.fn(async (i: number) => {
    ipc.copied.push(i);
    return true;
  }),
  transcribeCancel: vi.fn(async () => {
    ipc.cancelled++;
    return true;
  }),
  revealPath: vi.fn(async (p: string) => {
    ipc.revealed.push(p);
  }),
}));

import { TranscribePanel } from "./TranscribePanel";
import de from "../locales/de.json";
import en from "../locales/en.json";
import { setCatalog } from "../lib/i18n";

// These pins were written against the German wording; run them in German.
beforeEach(() => setCatalog("de", de));
afterEach(() => setCatalog("en", en));

function file(name: string, over: Partial<TranscribeFile> = {}): TranscribeFile {
  return {
    path: `/a/${name}`,
    name,
    state: "queued",
    progress: 0,
    output: null,
    language: null,
    error: null,
    started_ms: null,
    finished_ms: null,
    ...over,
  };
}

function job(files: TranscribeFile[], phase: TranscribeJob["phase"] = "running", id = 1): TranscribeJob {
  return { id, phase, language: null, files, error: null, started_ms: 0, finished_ms: null };
}

afterEach(() => {
  cleanup();
  ipc.cancelled = 0;
  ipc.revealed = [];
  ipc.copied = [];
  ipc.pinned = [];
});

describe("TranscribePanel", () => {
  it("shows one row with its own progress per file", () => {
    render(
      <TranscribePanel
        job={job([
          file("eins.mp4", { state: "done", progress: 1, output: "/a/eins.txt" }),
          file("zwei.mp3", { state: "running", progress: 0.4, started_ms: Date.now() }),
          file("drei.wav"),
        ])}
        focused
        onExit={() => {}}
        onRestart={() => {}}
      />,
    );
    const rows = screen.getAllByTestId("transcribe-file");
    expect(rows.map((r) => r.dataset.state)).toEqual(["done", "running", "queued"]);
    expect(rows[1].textContent).toContain("40 %");
    expect(rows[2].textContent).toContain("Wartet");
    expect(screen.getByTestId("transcribe-phase").textContent).toBe("Transkribiere 2 von 3");
  });

  it("Esc only closes the view — the job is not cancelled", () => {
    const onExit = vi.fn();
    render(<TranscribePanel job={job([file("a.mp4", { state: "running" })])} focused onExit={onExit} onRestart={() => {}} />);
    fireEvent.keyDown(window, { key: "Escape" });
    expect(onExit).toHaveBeenCalledTimes(1);
    expect(ipc.cancelled).toBe(0);
  });

  it("cancelling takes two clicks, and Esc disarms instead of closing", () => {
    const onExit = vi.fn();
    render(<TranscribePanel job={job([file("a.mp4", { state: "running" })])} focused onExit={onExit} onRestart={() => {}} />);
    fireEvent.click(screen.getByText("Abbrechen"));
    expect(ipc.cancelled).toBe(0);
    fireEvent.keyDown(window, { key: "Escape" });
    expect(onExit).not.toHaveBeenCalled();
    fireEvent.click(screen.getByText("Abbrechen"));
    fireEvent.click(screen.getByText("Wirklich abbrechen?"));
    expect(ipc.cancelled).toBe(1);
  });

  it("a finished job offers no cancel; Enter restarts and a done row reveals its transcript", () => {
    const onRestart = vi.fn();
    render(
      <TranscribePanel
        job={job([file("a.mp4", { state: "done", progress: 1, output: "/a/a.txt" })], "finished")}
        focused
        onExit={() => {}}
        onRestart={onRestart}
      />,
    );
    expect(screen.queryByText("Abbrechen")).toBeNull();
    fireEvent.keyDown(window, { key: "Enter" });
    expect(onRestart).toHaveBeenCalledTimes(1);
    fireEvent.click(screen.getByTestId("transcribe-file"));
    expect(ipc.revealed).toEqual(["/a/a.txt"]);
  });

  it("Enter never restarts while a job runs", () => {
    const onRestart = vi.fn();
    render(<TranscribePanel job={job([file("a.mp4", { state: "running" })])} focused onExit={() => {}} onRestart={onRestart} />);
    fireEvent.keyDown(window, { key: "Enter" });
    expect(onRestart).not.toHaveBeenCalled();
  });

  it("shows why a job failed before it started", () => {
    render(
      <TranscribePanel
        job={{ ...job([], "failed"), error: "Keine Audio-/Videodatei im Finder ausgewählt" }}
        focused
        onExit={() => {}}
        onRestart={() => {}}
      />,
    );
    expect(screen.getByText("Keine Audio-/Videodatei im Finder ausgewählt")).toBeTruthy();
    expect(screen.getByTestId("transcribe-phase").textContent).toBe("Fehlgeschlagen");
  });

  it("shows the AI correction while it runs and what it did afterwards", () => {
    const { rerender } = render(
      <TranscribePanel
        job={job([file("eins.mp4", { state: "running", progress: 1, fixing: true })])}
        focused
        onExit={() => {}}
        onRestart={() => {}}
      />,
    );
    expect(screen.getByTestId("transcribe-fix").textContent).toContain("KI korrigiert");
    rerender(
      <TranscribePanel
        job={job([file("eins.mp4", { state: "done", progress: 1, output: "/a/eins.txt", fix_note: "Von der KI korrigiert" })], "finished")}
        focused
        onExit={() => {}}
        onRestart={() => {}}
      />,
    );
    expect(screen.getByTestId("transcribe-fix").textContent).toBe("Von der KI korrigiert");
  });

  it("no correction, no extra line", () => {
    render(<TranscribePanel job={job([file("eins.mp4", { state: "done", progress: 1 })], "finished")} focused onExit={() => {}} onRestart={() => {}} />);
    expect(screen.queryByTestId("transcribe-fix")).toBeNull();
  });

  it("a finished file offers its text, and every written format", async () => {
    render(
      <TranscribePanel
        job={job(
          [
            file("eins.mp4", { state: "done", progress: 1, output: "/a/eins.txt", outputs: ["/a/eins.txt", "/a/eins.srt"] }),
            file("zwei.mp3", { state: "running", progress: 0.5, started_ms: Date.now() }),
          ],
          "running",
        )}
        focused
        onExit={() => {}}
        onRestart={() => {}}
      />,
    );
    const copy = screen.getAllByTestId("transcribe-copy");
    expect(copy).toHaveLength(1);
    fireEvent.click(copy[0]);
    await waitFor(() => expect(copy[0].textContent).toBe("Kopiert"));
    expect(ipc.copied).toEqual([0]);
    expect(ipc.revealed).toEqual([]); // the copy button does not reveal the row's file
    const chips = screen.getByTestId("transcribe-outputs");
    expect(chips.textContent).toBe("eins.txteins.srt");
    fireEvent.click(screen.getByText("eins.srt"));
    expect(ipc.revealed).toEqual(["/a/eins.srt"]);
  });

  it("--copy shows the text as already copied", () => {
    render(
      <TranscribePanel job={job([file("a.mp4", { state: "done", progress: 1, copied: true })], "finished")} focused onExit={() => {}} onRestart={() => {}} />,
    );
    expect(screen.getByTestId("transcribe-copy").textContent).toBe("Kopiert");
  });

  it("dropping files hands over the media ones and keeps the popup open meanwhile", async () => {
    const onDrop = vi.fn();
    render(
      <TranscribePanel job={job([file("a.mp4", { state: "done", progress: 1 })], "finished")} focused onExit={() => {}} onRestart={() => {}} onDropFiles={onDrop} />,
    );
    await waitFor(() => expect(ipc.drop).not.toBeNull());
    act(() => ipc.drop!({ payload: { type: "enter", paths: [] } }));
    expect(screen.getByTestId("transcribe-drop")).toBeTruthy();
    expect(ipc.pinned).toEqual([true]);
    act(() => ipc.drop!({ payload: { type: "drop", paths: ["/x/a.pdf", "/x/b.M4A", "/x/c.mov"] } }));
    expect(onDrop).toHaveBeenCalledWith(["/x/b.M4A", "/x/c.mov"]);
    expect(ipc.pinned).toEqual([true, false]);
    expect(screen.queryByTestId("transcribe-drop")).toBeNull();
    // Nothing usable still goes to the backend, which says why.
    act(() => ipc.drop!({ payload: { type: "drop", paths: ["/x/a.pdf"] } }));
    expect(onDrop).toHaveBeenLastCalledWith(["/x/a.pdf"]);
  });
});
