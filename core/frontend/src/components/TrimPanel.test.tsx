import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { TrimPreview } from "../lib/ipc";

const SAMPLE_PREVIEW: TrimPreview = {
  path: "/Users/test/Desktop/demo.mp4",
  preview_path: "/Users/test/Library/Caches/InspectorRust/trim-preview/abc.mp4",
  duration: 60,
  is_video: true,
  peaks: Array.from({ length: 16 }, (_, i) => (i + 1) / 16),
};

const getFinderSelection = vi.fn(async () => [
  { path: SAMPLE_PREVIEW.path, name: "demo.mp4", is_image: false, size: 1024 },
]);
const trimPreparePreview = vi.fn(async (_path: string): Promise<TrimPreview> => SAMPLE_PREVIEW);
const trimApply = vi.fn(
  async (
    _input: string,
    _start: number,
    _end: number,
    _lossless: boolean,
    audioOnly = false,
  ) =>
    audioOnly
      ? "/Users/test/Desktop/demo-audio.m4a"
      : "/Users/test/Desktop/demo-trim.mp4",
);

vi.mock("@tauri-apps/api/core", () => ({
  convertFileSrc: (p: string) => `asset://localhost${p}`,
}));

vi.mock("@tauri-apps/plugin-dialog", () => ({
  open: vi.fn(async () => null),
}));

vi.mock("../lib/ipc", () => ({
  getFinderSelection: () => getFinderSelection(),
  trimPreparePreview: (path: string) => trimPreparePreview(path),
  trimApply: (
    input: string,
    start: number,
    end: number,
    lossless: boolean,
    audioOnly?: boolean,
  ) => trimApply(input, start, end, lossless, audioOnly),
}));

import { isTrimMediaPath, TrimPanel } from "./TrimPanel";

async function openPanel(props?: { focused?: boolean; initialPath?: string; finderPaths?: string[] }) {
  const view = render(
    <TrimPanel
      focused={props?.focused ?? true}
      initialPath={props?.initialPath}
      finderPaths={props?.finderPaths}
      onExit={() => {}}
    />,
  );
  await act(async () => {
    await Promise.resolve();
    await Promise.resolve();
  });
  return view;
}

beforeEach(() => {
  getFinderSelection.mockReset().mockResolvedValue([
    { path: SAMPLE_PREVIEW.path, name: "demo.mp4", is_image: false, size: 1024 },
  ]);
  trimPreparePreview.mockReset().mockResolvedValue(SAMPLE_PREVIEW);
  trimApply.mockReset().mockImplementation(
    async (_input: string, _start: number, _end: number, _lossless: boolean, audioOnly = false) =>
      audioOnly ? "/Users/test/Desktop/demo-audio.m4a" : "/Users/test/Desktop/demo-trim.mp4",
  );
});

afterEach(() => {
  cleanup();
});

describe("TrimPanel", () => {
  it("detects supported audio/video extensions", () => {
    expect(isTrimMediaPath("/a/clip.mp4")).toBe(true);
    expect(isTrimMediaPath("/a/song.MP3")).toBe(true);
    expect(isTrimMediaPath("/a/track.flac")).toBe(true);
    expect(isTrimMediaPath("/a/pic.png")).toBe(false);
  });

  it("auto-loads the Finder-selected media file and saves trimmed output", async () => {
    await openPanel();
    expect(trimPreparePreview).toHaveBeenCalledWith(SAMPLE_PREVIEW.path);
    expect(screen.getByText("demo.mp4")).toBeTruthy();

    // Update Start input to 0:10 and End input to 0:45.
    const startInput = screen.getByRole("textbox", { name: /^start$/i });
    const endInput = screen.getByRole("textbox", { name: /^end$/i });
    fireEvent.change(startInput, { target: { value: "0:10" } });
    fireEvent.blur(startInput);
    fireEvent.change(endInput, { target: { value: "0:45" } });
    fireEvent.blur(endInput);

    // Switch to frame-accurate mode and save.
    fireEvent.click(screen.getByText(/frame-accurate/i));
    const saveBtn = screen.getByRole("button", { name: /trim & save/i });
    await act(async () => {
      fireEvent.click(saveBtn);
      await Promise.resolve();
    });

    expect(trimApply).toHaveBeenCalledWith(SAMPLE_PREVIEW.path, 10, 45, false, false);
    expect(screen.getByText(/demo-trim\.mp4/)).toBeTruthy();
  });

  it("extracts only the audio track for the selected range from a video", async () => {
    await openPanel();
    const startInput = screen.getByRole("textbox", { name: /^start$/i });
    const endInput = screen.getByRole("textbox", { name: /^end$/i });
    fireEvent.change(startInput, { target: { value: "0:05" } });
    fireEvent.blur(startInput);
    fireEvent.change(endInput, { target: { value: "0:20" } });
    fireEvent.blur(endInput);

    const audioBtn = screen.getByRole("button", { name: /audio only/i });
    await act(async () => {
      fireEvent.click(audioBtn);
      await Promise.resolve();
    });

    expect(trimApply).toHaveBeenCalledWith(SAMPLE_PREVIEW.path, 5, 20, false, true);
    expect(screen.getByText(/demo-audio\.m4a/)).toBeTruthy();
  });

  it("hides the Audio only button when trimming an audio-only file", async () => {
    trimPreparePreview.mockResolvedValueOnce({
      ...SAMPLE_PREVIEW,
      path: "/Users/test/Desktop/song.mp3",
      is_video: false,
    });
    await openPanel();
    expect(screen.queryByRole("button", { name: /audio only/i })).toBeNull();
  });

  it("shows an empty picker prompt when no audio/video file is selected in Finder", async () => {
    getFinderSelection.mockResolvedValueOnce([]);
    await openPanel();
    expect(trimPreparePreview).not.toHaveBeenCalled();
    expect(screen.getByText(/select a video or audio file/i)).toBeTruthy();
  });
});
