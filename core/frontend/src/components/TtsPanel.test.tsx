import { describe, it, expect, afterEach, beforeEach, vi } from "vitest";
import { render, cleanup, screen, fireEvent, act } from "@testing-library/react";
import type { TtsPlan } from "../lib/tts";

const calls: { cmd: string; args: Record<string, unknown> }[] = [];
let plan: TtsPlan;

vi.mock("@tauri-apps/api/core", () => ({
  invoke: (cmd: string, args: Record<string, unknown>) => {
    calls.push({ cmd, args });
    if (cmd === "tts_prepare") return Promise.resolve(plan);
    if (cmd === "tts_status") return Promise.resolve(false);
    if (cmd === "tts_play") return Promise.resolve({ engine: "local", note: "tts.err.cloud_status:401" });
    if (cmd === "tts_save") return Promise.resolve({ path: "/Users/x/Downloads/Hallo.m4a", engine: "local", note: null });
    return Promise.resolve(null);
  },
}));
vi.mock("@tauri-apps/api/event", () => ({ listen: () => Promise.resolve(() => undefined) }));

import { TtsPanel } from "./TtsPanel";

function basePlan(over: Partial<TtsPlan> = {}): TtsPlan {
  return {
    source: "text",
    preview: "Hallo Welt.",
    chars: 11,
    too_long: false,
    segments: [{ lang: "de", chars: 11 }],
    langs: ["de"],
    engine: "local",
    engine_note: null,
    voice_de: "Anna (German (Germany))",
    voice_en: null,
    est_secs: 1,
    cost_usd: null,
    mp3_available: false,
    missing_quality: ["de"],
    key_present: false,
    speed: 1,
    format: "m4a",
    forced: null,
    ...over,
  };
}

const flush = async () => {
  await act(async () => {
    vi.advanceTimersByTime(300);
  });
  await act(async () => {
    await Promise.resolve();
  });
};
const count = (cmd: string) => calls.filter((c) => c.cmd === cmd).length;

describe("TtsPanel", () => {
  beforeEach(() => {
    vi.useFakeTimers();
    calls.length = 0;
    plan = basePlan();
  });
  afterEach(() => {
    cleanup();
    vi.useRealTimers();
  });

  it("shows the plan while typed and never plays without Enter", async () => {
    render(<TtsPanel text="Hallo Welt" runSignal={0} />);
    await flush();
    expect(screen.getByTestId("tts-preview").textContent).toContain("Hallo Welt.");
    expect(screen.getByTestId("tts-langs").textContent).toBe("German");
    expect(count("tts_play")).toBe(0);
    // No OpenAI: no privacy note, no cost; MP3 needs ffmpeg here.
    expect(screen.queryByTestId("tts-privacy")).toBeNull();
    expect(screen.queryByTestId("tts-cost")).toBeNull();
    expect((screen.getByTestId("tts-save-mp3") as HTMLButtonElement).disabled).toBe(true);
    expect((screen.getByTestId("tts-save-m4a") as HTMLButtonElement).disabled).toBe(false);
  });

  it("Enter (runSignal) plays once and shows a fallback note", async () => {
    const { rerender } = render(<TtsPanel text="Hallo" runSignal={0} />);
    await flush();
    rerender(<TtsPanel text="Hallo" runSignal={101} />);
    await flush();
    expect(count("tts_play")).toBe(1);
    expect(calls.find((c) => c.cmd === "tts_play")?.args).toEqual({ text: "Hallo", lang: null });
    expect(screen.getByTestId("tts-note").textContent).toContain("401");
    // A rerender with the same signal does not play again.
    rerender(<TtsPanel text="Hallo" runSignal={101} />);
    await flush();
    expect(count("tts_play")).toBe(1);
    // The next Enter stops.
    rerender(<TtsPanel text="Hallo" runSignal={102} />);
    await flush();
    expect(count("tts_stop")).toBe(1);
    expect(count("tts_play")).toBe(1);
  });

  it("says when the text goes to OpenAI and what it costs", async () => {
    plan = basePlan({ engine: "cloud", cost_usd: 0.02, mp3_available: true, missing_quality: [], key_present: true });
    render(<TtsPanel text="Hallo" runSignal={0} />);
    await flush();
    expect(screen.getByTestId("tts-privacy").textContent).toContain("OpenAI");
    expect(screen.getByTestId("tts-cost").textContent).toContain("$0.02");
    expect((screen.getByTestId("tts-save-mp3") as HTMLButtonElement).disabled).toBe(false);
  });

  it("saves in the chosen format and shows the path", async () => {
    render(<TtsPanel text="Hallo" runSignal={0} />);
    await flush();
    fireEvent.click(screen.getByTestId("tts-save-m4a"));
    await flush();
    expect(calls.find((c) => c.cmd === "tts_save")?.args).toEqual({ text: "Hallo", format: "m4a", lang: null });
    expect(screen.getByTestId("tts-saved").textContent).toContain("Hallo.m4a");
  });

  it("passes a forced language to every call and labels it as forced", async () => {
    plan = basePlan({ forced: "en", langs: ["en"], segments: [{ lang: "en", chars: 11 }], voice_de: null, voice_en: "Samantha" });
    const { rerender } = render(<TtsPanel text="--en Hallo Welt" runSignal={0} />);
    await flush();
    expect(calls.find((c) => c.cmd === "tts_prepare")?.args).toEqual({ text: "Hallo Welt", lang: "en" });
    expect(screen.getByTestId("tts-langs").textContent).toBe("English (forced)");
    fireEvent.click(screen.getByTestId("tts-save-m4a"));
    await flush();
    expect(calls.find((c) => c.cmd === "tts_save")?.args).toEqual({ text: "Hallo Welt", format: "m4a", lang: "en" });
    rerender(<TtsPanel text="--en Hallo Welt" runSignal={201} />);
    await flush();
    expect(calls.find((c) => c.cmd === "tts_play")?.args).toEqual({ text: "Hallo Welt", lang: "en" });
    // German UI: "Englisch (erzwungen)".
    plan = basePlan({ forced: "de" });
    rerender(<TtsPanel text="Hallo --de" runSignal={201} />);
    await flush();
    expect([...calls].reverse().find((c) => c.cmd === "tts_prepare")?.args).toEqual({ text: "Hallo", lang: "de" });
    expect(screen.getByTestId("tts-langs").textContent).toBe("German (forced)");
  });

  it("a flag alone reads the clipboard in that language", async () => {
    render(<TtsPanel text="--deutsch" runSignal={0} />);
    await flush();
    expect(calls.find((c) => c.cmd === "tts_prepare")?.args).toEqual({ text: "", lang: "de" });
  });

  it("explains an empty source instead of offering buttons", async () => {
    plan = basePlan({ source: "none", preview: "", chars: 0, langs: [], segments: [] });
    render(<TtsPanel text="" runSignal={0} />);
    await flush();
    expect(screen.getByTestId("tts-nothing")).toBeTruthy();
    expect(screen.queryByTestId("tts-play")).toBeNull();
  });
});
