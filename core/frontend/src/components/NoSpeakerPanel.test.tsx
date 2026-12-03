import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { NoSpeakerStatus } from "../lib/ipc";

const IDLE: NoSpeakerStatus = {
  available: true,
  playing: false,
  preset: null,
  label: null,
  hz: 0,
  progress: 0,
  error: null,
};

const PLAYING_MELODY: NoSpeakerStatus = {
  available: true,
  playing: true,
  preset: "melody",
  label: "Retro Chime",
  hz: 880,
  progress: 0.4,
  error: null,
};

const nospeakerStatus = vi.fn(async (): Promise<NoSpeakerStatus> => IDLE);
const nospeakerPlay = vi.fn(
  async (preset: string, text?: string): Promise<NoSpeakerStatus> => ({
    ...PLAYING_MELODY,
    preset,
    label: text ? `Say: ${text}` : preset,
  }),
);
const nospeakerStop = vi.fn(async (): Promise<NoSpeakerStatus> => IDLE);

vi.mock("../lib/ipc", () => ({
  nospeakerStatus: () => nospeakerStatus(),
  nospeakerPlay: (preset: string, text?: string) => nospeakerPlay(preset, text),
  nospeakerStop: () => nospeakerStop(),
}));

import { NoSpeakerPanel } from "./NoSpeakerPanel";

async function open(focused = true, initialText = "") {
  const view = render(
    <NoSpeakerPanel focused={focused} initialText={initialText} onExit={() => {}} />,
  );
  await act(async () => {
    await Promise.resolve();
    await Promise.resolve();
  });
  return view;
}

beforeEach(() => {
  nospeakerStatus.mockReset().mockResolvedValue(IDLE);
  nospeakerPlay.mockClear();
  nospeakerStop.mockClear();
});

afterEach(() => {
  cleanup();
});

describe("NoSpeakerPanel", () => {
  it("starts and stops playback from the top Start/Stop button", async () => {
    await open();
    const startBtn = screen.getByRole("button", { name: /^start$/i });
    await act(async () => {
      fireEvent.click(startBtn);
      await Promise.resolve();
    });
    expect(nospeakerPlay).toHaveBeenCalledWith("vivaldi", undefined);

    // Header button now shows Stop — clicking it stops playback.
    const stopButtons = screen.getAllByRole("button", { name: /^stop$/i });
    await act(async () => {
      fireEvent.click(stopButtons[0]);
      await Promise.resolve();
    });
    expect(nospeakerStop).toHaveBeenCalledTimes(1);
  });

  it("starts a specific preset when clicking its play button", async () => {
    await open();
    const sweepBtn = screen.getByRole("button", { name: /sweep/i });
    await act(async () => {
      fireEvent.click(sweepBtn);
      await Promise.resolve();
    });
    expect(nospeakerPlay).toHaveBeenCalledWith("sweep", undefined);
  });

  it("speaks custom text from the speech input", async () => {
    await open(true, "hello trackpad");
    const speakBtn = screen.getByRole("button", { name: /speak/i });
    await act(async () => {
      fireEvent.click(speakBtn);
      await Promise.resolve();
    });
    expect(nospeakerPlay).toHaveBeenCalledWith("say", "hello trackpad");
  });

  it("shows an unavailable message when no Force Touch trackpad is present", async () => {
    nospeakerStatus.mockResolvedValue({ ...IDLE, available: false });
    await open();
    expect(screen.getByText(/force touch/i)).toBeTruthy();
  });
});
