import { describe, it, expect, beforeEach, afterEach, vi } from "vitest";
import { render, cleanup, screen, fireEvent, act } from "@testing-library/react";
import type { ExportInfo, JobsView, LibraryRow, LoopGrid, MusicJob, MusicStatus, Similarity, TemplateView } from "../lib/music";
import { resetExportInfoForTests } from "../lib/music";

const calls: string[] = [];
const args: Record<string, unknown[]> = {};
let status: MusicStatus;
let jobs: JobsView;
const handlers: Record<string, (e: { payload: unknown }) => void> = {};
let template: TemplateView;
let finder: { path: string; name: string; size_bytes: number | null; is_image: boolean }[] = [];
let dropHandler: ((e: { payload: unknown }) => void) | null = null;
let exportInfo: ExportInfo = { ffmpeg: true, mp3: false, loop_bars: [4, 8, 16, 32], xfade_ms: 30, target_lufs: -14, ceiling_dbtp: -1 };
const grid: LoopGrid = { bpm: 122, bars_s: [0, 2, 4, 6, 8, 10], duration_s: 30, xfade_ms: 30, starts: [[4, 4], [8, 3], [16, 0], [32, 0]] };
let libraryRows: LibraryRow[] = [];

vi.mock("@tauri-apps/api/core", () => ({
  invoke: (cmd: string, a?: unknown) => {
    calls.push(cmd);
    (args[cmd] ??= []).push(a);
    if (cmd === "music_status") return Promise.resolve(status);
    if (cmd === "music_jobs") return Promise.resolve(jobs);
    if (cmd === "music_generate") return Promise.resolve("m1");
    if (cmd === "music_analyze") return Promise.resolve(template);
    if (cmd === "get_finder_selection") return Promise.resolve(finder);
    if (cmd === "music_export_info") return Promise.resolve(exportInfo);
    if (cmd === "music_loop_grid") return Promise.resolve(grid);
    if (cmd === "music_library") return Promise.resolve(libraryRows);
    if (cmd === "music_again") return Promise.resolve("m9");
    if (cmd === "music_export")
      return Promise.resolve({
        file: "deep-house-warm-11.wav", path: "/dl/deep-house-warm-11.wav", receipt: "/dl/deep-house-warm-11.license.json",
        report: null, report_error: null, achieved_lufs: -14.02, true_peak_dbtp: -1.4,
      });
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

  it("a cleared file-mode variant shows ✓ and can be exported; a too-close one next to it cannot", async () => {
    const j = doneJob(2);
    j.mode = "like";
    j.template = { file_name: "ref.wav", sha256: "ab" };
    j.variants[0].similarity = { ...sim("clear", 0.62), calibrated: true };
    j.variants[1].similarity = { ...sim("too_close", 1.12), calibrated: true };
    jobs = { running: null, waiting: [], recent: [j] };
    render(<MusicPanel arg="" runSignal={0} />);
    await flush();
    const badges = screen.getAllByTestId("music-sim");
    expect(badges[0].getAttribute("data-kind")).toBe("clear");
    expect(badges[0].textContent).toContain("0.62");
    const exports = screen.getAllByTestId("music-export") as HTMLButtonElement[];
    expect(exports[0].disabled).toBe(false);
    expect(exports[1].disabled).toBe(true);
    expect(screen.getAllByTestId("music-export-reason")).toHaveLength(1);
    expect(screen.queryByTestId("music-uncalibrated")).toBeNull();
  });

  it("text-mode variants carry no badge and no block reason", async () => {
    jobs = { running: null, waiting: [], recent: [doneJob(2)] };
    render(<MusicPanel arg="" runSignal={0} />);
    await flush();
    expect(screen.queryByTestId("music-sim")).toBeNull();
    expect(screen.queryByTestId("music-export-reason")).toBeNull();
  });
});

function libRow(job: string, variant: number, over: Partial<LibraryRow> = {}): LibraryRow {
  return {
    id: variant, job_id: job, created_ms: 1_765_000_000_000, mode: "text", caption: "lofi piano", bpm: 84, key: "c_minor",
    duration_s: 45, seed: 100 + variant, steps: 8, variant, file: `v${variant}.wav`, gen_ms: 30_000, starred: false,
    path: `/lib/${job}/v${variant}.wav`, template_name: null, template_sha256: null, similarity: null, ...over,
  };
}

describe("MusicPanel — export and library", () => {
  beforeEach(() => {
    calls.length = 0;
    for (const k of Object.keys(args)) delete args[k];
    status = { ...missing(), setup: { state: "ready" } };
    jobs = { running: null, waiting: [], recent: [doneJob(2)] };
    exportInfo = { ffmpeg: true, mp3: false, loop_bars: [4, 8, 16, 32], xfade_ms: 30, target_lufs: -14, ceiling_dbtp: -1 };
    libraryRows = [];
    resetExportInfoForTests();
    resetMusicRunForTests();
  });
  afterEach(cleanup);

  it("a text variant exports on the button only; MP3 without libmp3lame is disabled with the reason", async () => {
    render(<MusicPanel arg="" runSignal={0} />);
    await flush();
    expect(count("music_export")).toBe(0);
    fireEvent.click(screen.getAllByTestId("music-export")[0]);
    await flush();
    expect(count("music_export_info")).toBe(1);
    expect((screen.getByTestId("music-export-format-mp3") as HTMLButtonElement).disabled).toBe(true);
    expect((screen.getByTestId("music-export-format-m4a") as HTMLButtonElement).disabled).toBe(false);
    expect(screen.getByTestId("music-export-mp3-note").textContent).toMatch(/libmp3lame/);
    fireEvent.click(screen.getByTestId("music-export-format-m4a"));
    fireEvent.change(screen.getByTestId("music-export-report"), { target: { value: "html" } });
    fireEvent.click(screen.getByTestId("music-export-run"));
    await flush();
    expect(args.music_export[0]).toEqual({ req: { job_id: "m1", variant: 0, format: "m4a", loop: null, report: "html", limiter: true } });
    expect(screen.getByTestId("music-export-result").textContent).toContain("deep-house-warm-11.wav");
  });

  it("a loop measures the grid on request, forces WAV and steps the start bar within the grid", async () => {
    render(<MusicPanel arg="" runSignal={0} />);
    await flush();
    fireEvent.click(screen.getAllByTestId("music-export")[0]);
    await flush();
    fireEvent.click(screen.getByTestId("music-loop-toggle"));
    expect(count("music_loop_grid")).toBe(0);
    expect((screen.getByTestId("music-export-format-m4a") as HTMLButtonElement).disabled).toBe(true);
    expect((screen.getByTestId("music-export-run") as HTMLButtonElement).disabled).toBe(true);
    fireEvent.click(screen.getByTestId("music-loop-measure"));
    await flush();
    expect(args.music_loop_grid[0]).toEqual({ jobId: "m1", variant: 0 });
    // 8 bars (default): three starts fit.
    expect(screen.getByTestId("music-loop-start").textContent).toContain("1");
    for (let i = 0; i < 5; i++) fireEvent.click(screen.getByTestId("music-loop-later"));
    expect((screen.getByTestId("music-loop-later") as HTMLButtonElement).disabled).toBe(true);
    fireEvent.click(screen.getByTestId("music-loop-bars-16"));
    expect(screen.getByTestId("music-loop-none")).toBeTruthy();
    fireEvent.click(screen.getByTestId("music-loop-bars-8"));
    // The limiter is on by default; switched off, the request says so.
    expect((screen.getByTestId("music-export-limiter") as HTMLInputElement).checked).toBe(true);
    fireEvent.click(screen.getByTestId("music-export-limiter"));
    fireEvent.click(screen.getByTestId("music-export-run"));
    await flush();
    expect(args.music_export[0]).toEqual({
      req: { job_id: "m1", variant: 0, format: "wav", loop: { bars: 8, start_bar: 2 }, report: "none", limiter: false },
    });
  });

  it("the library lists jobs; Enter generates nothing; star, two-stage delete and same seed again", async () => {
    libraryRows = [libRow("j2", 1), libRow("j2", 0), libRow("j1", 0, { caption: "game loop", starred: true })];
    const { rerender } = render(<MusicPanel arg="library" runSignal={0} />);
    await flush();
    expect(count("music_library")).toBe(1);
    const cards = screen.getAllByTestId("music-library-job");
    expect(cards).toHaveLength(2);
    expect(screen.getAllByTestId("music-library-variant")).toHaveLength(3);
    expect((screen.getAllByTestId("music-library-audio")[0] as HTMLAudioElement).autoplay).toBe(false);
    rerender(<MusicPanel arg="library" runSignal={1} />);
    await flush();
    expect(count("music_generate")).toBe(0);
    fireEvent.click(screen.getAllByTestId("music-library-star")[0]);
    await flush();
    expect(args.music_library_star[0]).toEqual({ jobId: "j2", on: true });
    const trash = Array.from(cards[0].querySelectorAll("button")).find((b) => b.getAttribute("title") === "Delete this job")!;
    fireEvent.click(trash);
    await flush();
    expect(count("music_library_delete")).toBe(0);
    fireEvent.click(trash);
    await flush();
    expect(args.music_library_delete[0]).toEqual({ jobId: "j2" });
    expect(screen.getAllByTestId("music-library-job")).toHaveLength(1);
    fireEvent.click(screen.getByTestId("music-library-again"));
    await flush();
    expect(args.music_again[0]).toEqual({ jobId: "j1" });
    // Switching back to the form does not replay the library's Enter.
    rerender(<MusicPanel arg="lofi" runSignal={1} />);
    await flush();
    expect(count("music_generate")).toBe(0);
  });

  it("a blocked library variant offers no export", async () => {
    libraryRows = [libRow("j3", 0, { mode: "like", template_name: "ref.wav", similarity: sim("unverified", 0.4) })];
    render(<MusicPanel arg="bibliothek" runSignal={0} />);
    await flush();
    expect((screen.getByTestId("music-export") as HTMLButtonElement).disabled).toBe(true);
    expect(screen.getByTestId("music-export-reason")).toBeTruthy();
  });
});
