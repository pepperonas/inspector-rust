import { describe, it, expect, beforeEach, afterEach, vi } from "vitest";
import { render, cleanup, screen, fireEvent, act } from "@testing-library/react";
import type { JobsView, MusicJob, MusicStatus, Similarity, TemplateView } from "../lib/music";

const calls: string[] = [];
const args: Record<string, unknown[]> = {};
let status: MusicStatus;
let jobs: JobsView;
const handlers: Record<string, (e: { payload: unknown }) => void> = {};
let template: TemplateView;
let finder: { path: string; name: string; size_bytes: number | null; is_image: boolean }[] = [];
let dropHandler: ((e: { payload: unknown }) => void) | null = null;

vi.mock("@tauri-apps/api/core", () => ({
  invoke: (cmd: string, a?: unknown) => {
    calls.push(cmd);
    (args[cmd] ??= []).push(a);
    if (cmd === "music_status") return Promise.resolve(status);
    if (cmd === "music_jobs") return Promise.resolve(jobs);
    if (cmd === "music_generate") return Promise.resolve("m1");
    if (cmd === "music_analyze") return Promise.resolve(template);
    if (cmd === "get_finder_selection") return Promise.resolve(finder);
    return Promise.resolve(null);
  },
  convertFileSrc: (p: string) => `asset://${p}`,
}));
vi.mock("@tauri-apps/api/event", () => ({
  listen: (name: string, h: (e: { payload: unknown }) => void) => {
    handlers[name] = h;
    return Promise.resolve(() => undefined);
  },
}));

vi.mock("@tauri-apps/api/webviewWindow", () => ({
  getCurrentWebviewWindow: () => ({
    onDragDropEvent: (h: (e: { payload: unknown }) => void) => {
      dropHandler = h;
      return Promise.resolve(() => undefined);
    },
  }),
}));

import { MusicPanel, resetMusicRunForTests } from "./MusicPanel";

function missing(over: Partial<MusicStatus> = {}): MusicStatus {
  return {
    supported: true,
    setup: {
      state: "missing",
      plan: [{ step: "uv" }, { step: "packages" }, { step: "weights", files: ["a"], download_bytes: 6_000_000_000 }, { step: "probe" }],
      need_bytes: 7_500_000_000,
      download_bytes: 6_500_000_000,
    },
    free_bytes: 20_000_000_000,
    pressure: 1,
    reserve_bytes: 4_500_000_000,
    env_bytes: 0,
    weights_bytes: 0,
    library_bytes: 0,
    last_slope: null,
    last_load_s: null,
    variant_overhead_s: 25,
    ...over,
  };
}

const flush = async () => {
  await act(async () => {
    await Promise.resolve();
    await Promise.resolve();
  });
};
const count = (cmd: string) => calls.filter((c) => c === cmd).length;

describe("MusicPanel", () => {
  beforeEach(() => {
    calls.length = 0;
    for (const k of Object.keys(args)) delete args[k];
    status = missing();
    jobs = { running: null, waiting: [], recent: [] };
    resetMusicRunForTests();
  });
  afterEach(cleanup);

  it("typing only reads the status — nothing starts", async () => {
    const { rerender } = render(<MusicPanel arg="" runSignal={0} />);
    await flush();
    rerender(<MusicPanel arg="deep" runSignal={0} />);
    rerender(<MusicPanel arg="deep house 122 bpm" runSignal={0} />);
    await flush();
    expect(calls.every((c) => c === "music_status")).toBe(true);
    expect(screen.getByTestId("music-setup")).toBeTruthy();
    expect(screen.getByTestId("music-download").textContent).toContain("6");
  });

  it("Enter on a not-set-up panel starts the setup exactly once per signal", async () => {
    const { rerender } = render(<MusicPanel arg="" runSignal={0} />);
    await flush();
    rerender(<MusicPanel arg="" runSignal={1} />);
    await flush();
    expect(count("music_setup_start")).toBe(1);
    // A remount with the same signal does not start again.
    cleanup();
    render(<MusicPanel arg="" runSignal={1} />);
    await flush();
    expect(count("music_setup_start")).toBe(1);
  });

  it("an Enter that arrives before the status loaded waits for it", async () => {
    render(<MusicPanel arg="" runSignal={1} />);
    expect(count("music_setup_start")).toBe(0);
    await flush();
    expect(count("music_setup_start")).toBe(1);
  });

  it("Enter does nothing when the engine is ready", async () => {
    status = { ...missing(), setup: { state: "ready" } };
    render(<MusicPanel arg="" runSignal={1} />);
    await flush();
    expect(count("music_setup_start")).toBe(0);
    expect(screen.getByTestId("music-ready")).toBeTruthy();
  });

  it("refuses to start when the disk is too full and says why", async () => {
    status = missing({ free_bytes: 5_000_000_000 });
    render(<MusicPanel arg="" runSignal={1} />);
    await flush();
    expect(count("music_setup_start")).toBe(0);
    expect(screen.getByTestId("music-disk-low")).toBeTruthy();
    expect((screen.getByTestId("music-setup-start") as HTMLButtonElement).disabled).toBe(true);
  });

  it("cancel calls music_setup_cancel", async () => {
    status = {
      ...missing(),
      setup: { state: "running", progress: { step: "packages", index: 1, steps: 4, done: 0, total: 0, state: "running", error: null } },
    };
    render(<MusicPanel arg="" runSignal={0} />);
    await flush();
    expect(screen.getByTestId("music-step").textContent).toContain("2");
    fireEvent.click(screen.getByTestId("music-setup-cancel"));
    await flush();
    expect(count("music_setup_cancel")).toBe(1);
  });

  it("unsupported Macs get a note and no setup", async () => {
    status = { ...missing(), supported: false, setup: null };
    render(<MusicPanel arg="" runSignal={1} />);
    await flush();
    expect(screen.getByTestId("music-unsupported")).toBeTruthy();
    expect(count("music_setup_start")).toBe(0);
  });

  it("a failed setup shows the reason and offers a retry", async () => {
    status = {
      ...missing(),
      setup: { state: "failed", error: "music.download_failed", message: "A download failed.", plan: [{ step: "probe" }], need_bytes: 0, download_bytes: 0 },
    };
    render(<MusicPanel arg="" runSignal={0} />);
    await flush();
    expect(screen.getByTestId("music-failed").textContent).toContain("A download failed.");
    fireEvent.click(screen.getByTestId("music-setup-start"));
    await flush();
    expect(count("music_setup_start")).toBe(1);
  });
});

function job(over: Partial<MusicJob> = {}, n = 2): MusicJob {
  return {
    id: "m1",
    job: { job_id: "m1", caption: "deep house warm", bpm: 122, key: "a_minor", time_signature: 4, duration_s: 10, seeds: [11, 12, 13, 14].slice(0, n), steps: 8 },
    mode: "text",
    state: "running",
    phase: "generate",
    progress: 0.25,
    variants: Array.from({ length: n }, (_, i) => ({
      index: i, seed: 11 + i, state: i === 0 ? "running" : "pending", file: null, path: null, duration_s: 0, gen_ms: 0, peaks: [],
    })),
    error: null,
    message: null,
    created_ms: 1,
    started_ms: 2,
    finished_ms: null,
    load_ms: null,
    ...over,
  } as MusicJob;
}

function doneJob(n: number): MusicJob {
  const j = job({ state: "done", phase: null, progress: 1 }, n);
  j.variants = j.variants.map((v) => ({
    ...v, state: "done", file: `v${v.index}.wav`, path: `/lib/m1/v${v.index}.wav`, duration_s: 10, gen_ms: 8500, peaks: [[-0.5, 0.5], [-0.2, 0.3]],
  }));
  return j;
}

describe("MusicPanel — generation", () => {
  beforeEach(() => {
    calls.length = 0;
    for (const k of Object.keys(args)) delete args[k];
    status = { ...missing(), setup: { state: "ready" } };
    jobs = { running: null, waiting: [], recent: [] };
    resetMusicRunForTests();
  });
  afterEach(cleanup);

  it("typing fills the form and never generates", async () => {
    const { rerender } = render(<MusicPanel arg="deep" runSignal={0} />);
    await flush();
    rerender(<MusicPanel arg="deep house 122 bpm a-moll 90s x3" runSignal={0} />);
    await flush();
    expect(count("music_generate")).toBe(0);
    expect((screen.getByTestId("music-style") as HTMLInputElement).value).toBe("deep house");
    expect((screen.getByTestId("music-bpm") as HTMLInputElement).value).toBe("122");
    expect((screen.getByTestId("music-key") as HTMLSelectElement).value).toBe("a_minor");
    expect((screen.getByTestId("music-length") as HTMLInputElement).value).toBe("90");
    expect(screen.getByTestId("music-text-risk")).toBeTruthy();
  });

  it("one Enter = one music_generate with the form's request; a remount does not repeat it", async () => {
    const { rerender } = render(<MusicPanel arg="deep house 122 bpm am 30s x3" runSignal={0} />);
    await flush();
    rerender(<MusicPanel arg="deep house 122 bpm am 30s x3" runSignal={1} />);
    await flush();
    expect(count("music_generate")).toBe(1);
    expect(args.music_generate[0]).toEqual({
      req: { caption: "deep house", bpm: 122, key: "a_minor", time_signature: 4, duration_s: 30, variants: 3, seeds: null },
    });
    cleanup();
    render(<MusicPanel arg="deep house 122 bpm am 30s x3" runSignal={1} />);
    await flush();
    expect(count("music_generate")).toBe(1);
  });

  it("an empty style generates nothing and says why", async () => {
    const { rerender } = render(<MusicPanel arg="" runSignal={0} />);
    await flush();
    rerender(<MusicPanel arg="" runSignal={1} />);
    await flush();
    expect(count("music_generate")).toBe(0);
    expect((screen.getByTestId("music-generate") as HTMLButtonElement).disabled).toBe(true);
  });

  it("critical memory pressure blocks the button", async () => {
    status = { ...status, pressure: 4 };
    render(<MusicPanel arg="lofi" runSignal={0} />);
    await flush();
    expect((screen.getByTestId("music-generate") as HTMLButtonElement).disabled).toBe(true);
  });

  it("reconnects to a running job and cancels it", async () => {
    jobs = { running: job(), waiting: [], recent: [] };
    render(<MusicPanel arg="" runSignal={0} />);
    await flush();
    expect(screen.getByTestId("music-job")).toBeTruthy();
    fireEvent.click(screen.getByTestId("music-cancel"));
    await flush();
    expect(args.music_cancel?.[0]).toEqual({ jobId: "m1" });
  });

  it("finished variants sit side by side, 2 to 4 columns, with playback", async () => {
    for (const n of [2, 3, 4]) {
      jobs = { running: null, waiting: [], recent: [doneJob(n)] };
      render(<MusicPanel arg="" runSignal={0} />);
      await flush();
      const grid = screen.getByTestId("music-variants");
      expect(grid.style.gridTemplateColumns).toBe(`repeat(${n}, minmax(0, 1fr))`);
      expect(screen.getAllByTestId("music-variant")).toHaveLength(n);
      const audio = screen.getAllByTestId("music-audio")[0] as HTMLAudioElement;
      expect(audio.getAttribute("src")).toBe("asset:///lib/m1/v0.wav");
      expect(audio.autoplay).toBe(false);
      cleanup();
    }
  });

  it("progress events update the card and same seeds repeats the job", async () => {
    render(<MusicPanel arg="" runSignal={0} />);
    await flush();
    await act(async () => handlers["music-progress"]({ payload: job({ progress: 0.5 }) }));
    expect(screen.getByTestId("music-job-progress").style.transform).toBe("scaleX(0.5)");
    await act(async () => handlers["music-done"]({ payload: doneJob(2) }));
    fireEvent.click(screen.getByTestId("music-again"));
    await flush();
    expect(args.music_generate?.[0]).toEqual({
      req: { caption: "deep house warm", bpm: 122, key: "a_minor", time_signature: 4, duration_s: 10, variants: 2, seeds: [11, 12], mode: "text" },
    });
  });
});

function tview(): TemplateView {
  return {
    token: "tok1",
    file_name: "ref.wav",
    duration_s: 120,
    bpm: 121.6,
    bpm_confidence: 0.8,
    key: "a_minor",
    key_confidence: 0.6,
    lufs: -9.2,
    energy: -11.5,
    brightness_hz: 2100,
    sections: [
      { start_s: 0, end_s: 32, label: "intro", bars: 16 },
      { start_s: 32, end_s: 112, label: "drop", bars: 40 },
      { start_s: 112, end_s: 120, label: "outro", bars: 4 },
    ],
    caption_like: "deep house, instrumental, 122 bpm, A minor, high energy, driving, warm, structure: intro 16 bars, drop 40 bars, outro 4 bars",
    caption_meta: "deep house, instrumental, 122 bpm, A minor, high energy, driving, warm",
    checkable: true,
  };
}

function sim(verdict: Similarity["verdict"], score: number): Similarity {
  return { score, threshold: 1, melody: 0.5, harmony: 0.4, window_beat: 8, verdict, calibrated: false };
}

describe("MusicPanel — file modes", () => {
  beforeEach(() => {
    calls.length = 0;
    for (const k of Object.keys(args)) delete args[k];
    status = { ...missing(), setup: { state: "ready" } };
    jobs = { running: null, waiting: [], recent: [] };
    template = tview();
    finder = [];
    dropHandler = null;
    resetMusicRunForTests();
  });
  afterEach(cleanup);

  it("Enter analyses the template first, then generates with its token — never its path", async () => {
    const { rerender } = render(<MusicPanel arg="deep house --like ~/ref.wav" runSignal={0} />);
    await flush();
    expect(count("music_analyze")).toBe(0);
    rerender(<MusicPanel arg="deep house --like ~/ref.wav" runSignal={1} />);
    await flush();
    expect(count("music_analyze")).toBe(1);
    expect(count("music_generate")).toBe(0);
    expect(args.music_analyze[0]).toEqual({ path: "~/ref.wav", style: "deep house" });
    expect(screen.getByTestId("music-analysis-bpm").textContent).toContain("122");
    expect(screen.getByTestId("music-sections").children).toHaveLength(3);
    expect((screen.getByTestId("music-style") as HTMLInputElement).value).toContain("structure: intro 16 bars");
    rerender(<MusicPanel arg="deep house --like ~/ref.wav" runSignal={2} />);
    await flush();
    expect(count("music_generate")).toBe(1);
    const req = (args.music_generate[0] as { req: Record<string, unknown> }).req;
    expect(req.mode).toBe("like");
    expect(req.template).toBe("tok1");
    expect(req.bpm).toBe(122);
    expect(JSON.stringify(req)).not.toContain("ref.wav");
  });

  it("meta mode fills the fields without a structure line", async () => {
    const { rerender } = render(<MusicPanel arg="lofi --meta ~/ref.wav" runSignal={0} />);
    await flush();
    rerender(<MusicPanel arg="lofi --meta ~/ref.wav" runSignal={1} />);
    await flush();
    expect((screen.getByTestId("music-style") as HTMLInputElement).value).not.toContain("structure");
    expect((screen.getByTestId("music-bpm") as HTMLInputElement).value).toBe("122");
    expect(screen.queryByTestId("music-sections")).toBeNull();
  });

  it("a dropped audio file and the Finder selection become the template", async () => {
    render(<MusicPanel arg="techno" runSignal={0} />);
    await flush();
    await act(async () => dropHandler?.({ payload: { type: "drop", paths: ["/x/notes.txt", "/x/track.flac"] } }));
    expect(screen.getByTestId("music-mode-like").getAttribute("aria-checked")).toBe("true");
    expect(screen.getByTestId("music-file-path").textContent).toBe("track.flac");
    finder = [{ path: "/y/other.m4a", name: "other.m4a", size_bytes: 1, is_image: false }];
    fireEvent.click(screen.getByTestId("music-file-finder"));
    await flush();
    expect(screen.getByTestId("music-file-path").textContent).toBe("other.m4a");
  });

  it("text mode shows the residual-risk notice; file modes show only the copyright notice", async () => {
    render(<MusicPanel arg="lofi" runSignal={0} />);
    await flush();
    expect(screen.getByTestId("music-text-risk")).toBeTruthy();
    expect(screen.getByTestId("music-copyright")).toBeTruthy();
    fireEvent.click(screen.getByTestId("music-mode-like"));
    await flush();
    expect(screen.queryByTestId("music-text-risk")).toBeNull();
    expect(screen.getByTestId("music-copyright")).toBeTruthy();
  });

  it("a too-close variant says so and its export is disabled; an unchecked one too", async () => {
    const j = doneJob(2);
    j.mode = "like";
    j.template = { file_name: "ref.wav", sha256: "ab" };
    j.variants[0].similarity = sim("too_close", 1.31);
    j.variants[1].similarity = null;
    jobs = { running: null, waiting: [], recent: [j] };
    render(<MusicPanel arg="" runSignal={0} />);
    await flush();
    const badges = screen.getAllByTestId("music-sim");
    expect(badges[0].getAttribute("data-kind")).toBe("too_close");
    expect(badges[0].textContent).toContain("1.31");
    expect(badges[1].getAttribute("data-kind")).toBe("none");
    const exports = screen.getAllByTestId("music-export") as HTMLButtonElement[];
    expect(exports.every((b) => b.disabled)).toBe(true);
    const reasons = screen.getAllByTestId("music-export-reason");
    expect(reasons[0].textContent).toMatch(/too close/i);
    expect(reasons[1].textContent).toMatch(/not cleared|blocked/i);
  });

  it("text-mode variants carry no badge and no block reason", async () => {
    jobs = { running: null, waiting: [], recent: [doneJob(2)] };
    render(<MusicPanel arg="" runSignal={0} />);
    await flush();
    expect(screen.queryByTestId("music-sim")).toBeNull();
    expect(screen.queryByTestId("music-export-reason")).toBeNull();
  });
});
