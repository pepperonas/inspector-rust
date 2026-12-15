import { beforeAll, describe, it, expect } from "vitest";
import {
  canStartSetup,
  diskShort,
  musicErrorText,
  musicView,
  stepFraction,
  MUSIC_STEPS,
  type MusicStatus,
  MAX_BPM,
  MAX_CAPTION_CHARS,
  MAX_DURATION_S,
  MAX_VARIANTS,
  MIN_BPM,
  MIN_DURATION_S,
  MIN_VARIANTS,
  MUSIC_KEYS,
  applyJobEvent,
  durationOf,
  estimateSeconds,
  generateBlock,
  keyLabel,
  parseMusicArg,
  waveformPath,
  exportBlock,
  formFromTemplate,
  isAudioPath,
  sectionSpans,
  similarityBadge,
  type MusicJob,
  type Similarity,
  type TemplateView,
  DEFAULT_LOOP_BARS,
  exportRequest,
  formatBlock,
  groupLibrary,
  loopSpan,
  loopStarts,
  type ExportInfo,
  type LibraryRow,
  type LoopGrid,
} from "./music";
import en from "../locales/en.json";
import de from "../locales/de.json";

function st(over: Partial<MusicStatus> = {}): MusicStatus {
  return {
    supported: true,
    setup: { state: "missing", plan: [{ step: "probe" }], need_bytes: 1_000, download_bytes: 0 },
    free_bytes: 10_000_000_000,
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

describe("music view", () => {
  it("maps the status to what the panel shows", () => {
    expect(musicView(null)).toBe("loading");
    expect(musicView(st({ supported: false }))).toBe("unsupported");
    expect(musicView(st())).toBe("setup");
    expect(musicView(st({ setup: { state: "ready" } }))).toBe("ready");
    expect(
      musicView(st({ setup: { state: "running", progress: { step: "uv", index: 0, steps: 2, done: 0, total: 0, state: "running", error: null } } })),
    ).toBe("running");
  });

  it("the start needs need + reserve free; unknown free space never blocks", () => {
    expect(canStartSetup(st())).toBe(true);
    expect(diskShort(st({ free_bytes: 4_500_000_999 }))).toBe(true);
    expect(diskShort(st({ free_bytes: 4_500_001_000 }))).toBe(false);
    expect(diskShort(st({ free_bytes: null }))).toBe(false);
    expect(canStartSetup(st({ free_bytes: 1 }))).toBe(false);
    expect(canStartSetup(st({ setup: { state: "ready" } }))).toBe(false);
  });

  it("step fraction is clamped and 0 without a total", () => {
    const p = { step: "weights" as const, index: 0, steps: 1, done: 5, total: 10, state: "running", error: null };
    expect(stepFraction(p)).toBe(0.5);
    expect(stepFraction({ ...p, total: 0 })).toBe(0);
    expect(stepFraction({ ...p, done: 20 })).toBe(1);
  });

  it("errors become sentences; the detail after ':' does not pick the key", () => {
    expect(musicErrorText("music.internal:KeyError")).toBe(en["music.err.internal"]);
    expect(musicErrorText("weird")).toBe(en["music.err.unknown"]);
  });

  it("every step has a label in both languages", () => {
    for (const s of MUSIC_STEPS) {
      expect((en as Record<string, string>)[`music.step.${s}`]).toBeTruthy();
      expect((de as Record<string, string>)[`music.step.${s}`]).toBeTruthy();
    }
  });
});

let PROTOCOL = "";
beforeAll(async () => {
  const { readFileSync } = (await import("node:" + "fs")) as unknown as {
    readFileSync(path: string, encoding: "utf8"): string;
  };
  const cwd = (globalThis as unknown as { process: { cwd(): string } }).process.cwd();
  PROTOCOL = readFileSync(`${cwd}/../../music-protocol/src/lib.rs`, "utf8");
  EXPORT_RS = readFileSync(`${cwd}/../rust-lib/src/music/export.rs`, "utf8");
  LOOPS_RS = readFileSync(`${cwd}/../rust-lib/src/music/loops.rs`, "utf8");
});
let LOOPS_RS = "";
let EXPORT_RS = "";

describe("limits follow the Rust protocol", () => {
  const rust = (name: string) => {
    const m = new RegExp(`pub const ${name}: [a-z0-9]+ = ([0-9.]+);`).exec(PROTOCOL);
    if (!m) throw new Error(`no ${name} in music-protocol`);
    return Number(m[1]);
  };
  it("every limit equals its Rust constant", () => {
    expect(MIN_DURATION_S).toBe(rust("MIN_DURATION_S"));
    expect(MAX_DURATION_S).toBe(rust("MAX_DURATION_S"));
    expect(MIN_VARIANTS).toBe(rust("MIN_VARIANTS"));
    expect(MAX_VARIANTS).toBe(rust("MAX_VARIANTS"));
    expect(MIN_BPM).toBe(rust("MIN_BPM"));
    expect(MAX_BPM).toBe(rust("MAX_BPM"));
    expect(MAX_CAPTION_CHARS).toBe(rust("MAX_CAPTION_CHARS"));
  });
  it("the 24 keys are the Rust enum in order (serde snake_case)", () => {
    const body = PROTOCOL.slice(PROTOCOL.indexOf("pub enum Key {"), PROTOCOL.indexOf("}", PROTOCOL.indexOf("pub enum Key {")));
    const names = [...body.matchAll(/^\s+([A-Z][A-Za-z]+),/gm)].map((m) =>
      m[1].replace(/(?<!^)([A-Z])/g, "_$1").toLowerCase(),
    );
    expect(names).toEqual([...MUSIC_KEYS]);
    expect(keyLabel("f_sharp_minor")).toBe("F# minor");
    expect(keyLabel("c_major")).toBe("C major");
  });
});

describe("parseMusicArg", () => {
  it("reads style, tempo, key, length and variants; unknown words stay style", () => {
    const a = parseMusicArg("deep house 122 bpm warm a minor 2:30 x3 chillig");
    expect(a).toMatchObject({ style: "deep house warm chillig", bpm: 122, key: "a_minor", durationS: 150, variants: 3, mode: "text" });
    expect(parseMusicArg("lofi 90bpm").bpm).toBe(90);
  });
  it("knows German and short key names", () => {
    expect(parseMusicArg("x a-moll").key).toBe("a_minor");
    expect(parseMusicArg("x es-dur").key).toBe("d_sharp_major");
    expect(parseMusicArg("x fis-moll").key).toBe("f_sharp_minor");
    expect(parseMusicArg("x h-dur").key).toBe("b_major");
    expect(parseMusicArg("x b-dur").key).toBe("a_sharp_major");
    expect(parseMusicArg("x am").key).toBe("a_minor");
    expect(parseMusicArg("x c#m").key).toBe("c_sharp_minor");
    expect(parseMusicArg("x f# major").key).toBe("f_sharp_major");
    expect(parseMusicArg("x eb minor").key).toBe("d_sharp_minor");
  });
  it("lengths in several spellings, clamped to 10–150 s", () => {
    expect(durationOf("90s")).toBe(90);
    expect(durationOf("2min")).toBe(120);
    expect(durationOf("1,5min")).toBe(90);
    expect(durationOf("2:30")).toBe(150);
    const a = parseMusicArg("ambient 5min");
    expect(a.durationS).toBe(150);
    expect(a.clamped).toContain("length");
  });
  it("variants outside 2–4 are clamped and flagged", () => {
    const a = parseMusicArg("techno x5");
    expect(a.variants).toBe(4);
    expect(a.clamped).toContain("variants");
    expect(parseMusicArg("techno x1").variants).toBe(2);
    expect(parseMusicArg("x 300 bpm").bpm).toBe(220);
  });
  it("detects file modes and the library", () => {
    expect(parseMusicArg("--like ~/Desktop/ref song.wav")).toMatchObject({ mode: "like", path: "~/Desktop/ref song.wav" });
    expect(parseMusicArg("warm --meta /tmp/a.mp3")).toMatchObject({ mode: "meta", path: "/tmp/a.mp3", style: "warm" });
    expect(parseMusicArg("~/a.wav dark")).toMatchObject({ mode: "like", path: "~/a.wav", style: "dark" });
    expect(parseMusicArg("library").library).toBe(true);
    expect(parseMusicArg("Bibliothek").library).toBe(true);
    // A word that only looks like a note stays style.
    expect(parseMusicArg("a song about the sea").style).toBe("a song about the sea");
  });
});

describe("estimate, waveform, job events", () => {
  it("load + variants × (fixed cost + length × slope), measured values win", () => {
    // Spike: 150-s variants took ~124 s each after a ~20-s load.
    expect(estimateSeconds(2, 150, null)).toBe(Math.round(20 + 2 * (25 + 150 * 0.66)));
    expect(estimateSeconds(3, 60, { last_slope: 0.5, last_load_s: 30, variant_overhead_s: 25 })).toBe(30 + 3 * (25 + 30));
    expect(estimateSeconds(2, 10, { last_slope: null, last_load_s: 0, variant_overhead_s: 25 })).toBe(Math.round(20 + 2 * (25 + 6.6)));
  });
  it("draws one vertical line per peak pair inside the box", () => {
    const d = waveformPath([[-1, 1], [0, 0]], 100, 40);
    expect(d).toBe("M25.00 0.00V40.00M75.00 20.00V20.50");
    expect(waveformPath([], 100, 40)).toBe("");
  });
  it("progress makes a job running, done moves it to recent", () => {
    const j = { id: "a", state: "running" } as MusicJob;
    let v = applyJobEvent(null, j, false);
    expect(v.running?.id).toBe("a");
    v = applyJobEvent(v, { ...j, state: "done" }, true);
    expect(v.running).toBeNull();
    expect(v.recent[0].state).toBe("done");
  });
  it("generate is blocked without a style, under critical pressure, on a full disk", () => {
    const ready = { ...st(), setup: { state: "ready" } } as MusicStatus;
    expect(generateBlock(ready, "lofi")).toBeNull();
    expect(generateBlock(ready, "  ")).toBe("music.form.empty_style");
    expect(generateBlock({ ...ready, pressure: 4 }, "lofi")).toBe("music.err.memory_critical");
    expect(generateBlock({ ...ready, free_bytes: 1 }, "lofi")).toBe("music.err.disk_low");
    expect(generateBlock(st(), "lofi")).toBe("music.form.not_ready");
  });
});

function simOf(verdict: Similarity["verdict"]): Similarity {
  return { score: 0.8, threshold: 1, melody: 0.3, harmony: 0.4, window_beat: 0, verdict, calibrated: false };
}

describe("file modes", () => {
  it("explains the export gate like export::export_allowed", () => {
    expect(exportBlock("text", null)).toBeNull();
    expect(exportBlock("like", null)).toBe("music.err.not_checked");
    expect(exportBlock("meta", undefined)).toBe("music.err.not_checked");
    expect(exportBlock("like", simOf("too_close"))).toBe("music.err.too_close");
    expect(exportBlock("like", simOf("unverified"))).toBe("music.err.not_checked");
    expect(exportBlock("like", simOf("clear"))).toBeNull();
    expect(exportBlock("whatever", null)).toBe("music.err.not_checked");
    // The sentinels are the Rust gate's own.
    for (const s of ["music.too_close", "music.not_checked"]) expect(EXPORT_RS).toContain(`"${s}"`);
  });

  it("badges name the verdict with its score", () => {
    expect(similarityBadge(null).kind).toBe("none");
    expect(similarityBadge(simOf("too_close"))).toEqual({ kind: "too_close", text: "too close · 0.80" });
    expect(similarityBadge(simOf("unverified")).kind).toBe("unverified");
    expect(similarityBadge(simOf("clear")).text).toContain("0.80");
  });

  it("an analysis fills prompt, tempo and key", () => {
    const tv = {
      token: "t", file_name: "a.wav", duration_s: 60, bpm: 121.6, bpm_confidence: 1, key: "a_minor", key_confidence: 1,
      lufs: -9, energy: -11, brightness_hz: 2000, sections: [], caption_like: "L", caption_meta: "M", checkable: true,
    } as TemplateView;
    expect(formFromTemplate(tv, "like")).toEqual({ style: "L", bpm: "122", key: "a_minor" });
    expect(formFromTemplate(tv, "meta").style).toBe("M");
    expect(formFromTemplate({ ...tv, bpm: 300, key: null }, "like")).toEqual({ style: "L", bpm: "", key: "" });
  });

  it("section widths add up to the template's length", () => {
    const spans = sectionSpans(
      [
        { start_s: 0, end_s: 30, label: "intro", bars: 16 },
        { start_s: 30, end_s: 90, label: "drop", bars: 32 },
        { start_s: 90, end_s: 120, label: "outro", bars: 16 },
      ],
      120,
    );
    expect(spans.map((s) => s.pct)).toEqual([25, 50, 25]);
    expect(sectionSpans([], 0)).toEqual([]);
  });

  it("recognises audio paths by extension", () => {
    for (const p of ["/a/b.wav", "x.FLAC", "~/s.m4a", "t.aiff"]) expect(isAudioPath(p)).toBe(true);
    for (const p of ["/a/b.txt", "x.wav.zip", ""]) expect(isAudioPath(p)).toBe(false);
  });
});

describe("export helpers (stage 4)", () => {
  const info = (over: Partial<ExportInfo> = {}): ExportInfo => ({
    ffmpeg: true, mp3: true, loop_bars: [4, 8, 16, 32], xfade_ms: 30, target_lufs: -14, ceiling_dbtp: -1, ...over,
  });

  it("the default loop lengths are Rust's", () => {
    const m = /pub const LOOP_BARS: \[u32; 4\] = \[([0-9, ]+)\];/.exec(LOOPS_RS);
    expect(m).toBeTruthy();
    expect(m![1].split(",").map((x) => Number(x.trim()))).toEqual([...DEFAULT_LOOP_BARS]);
  });

  it("formats need their tools; a loop is WAV only", () => {
    expect(formatBlock("wav", null, true)).toBeNull();
    expect(formatBlock("m4a", info(), true)).toBe("music.export.loop_wav_only");
    expect(formatBlock("m4a", info({ ffmpeg: false, mp3: false }), false)).toBe("music.err.no_ffmpeg");
    expect(formatBlock("mp3", info({ mp3: false }), false)).toBe("music.err.no_lame");
    expect(formatBlock("m4a", info({ mp3: false }), false)).toBeNull();
    expect(formatBlock("mp3", info(), false)).toBeNull();
  });

  it("the request forces WAV for a loop and sends Rust's field names", () => {
    expect(exportRequest("m1", 2, "mp3", { bars: 8, startBar: 3 }, "pdf")).toEqual({
      job_id: "m1", variant: 2, format: "wav", loop: { bars: 8, start_bar: 3 }, report: "pdf", limiter: true,
    });
    expect(exportRequest("m1", 0, "m4a", null, "none")).toEqual({ job_id: "m1", variant: 0, format: "m4a", loop: null, report: "none", limiter: true });
    expect(exportRequest("m1", 0, "wav", null, "none", false).limiter).toBe(false);
  });

  it("start bars and the loop strip come from the Rust grid", () => {
    const g: LoopGrid = { bpm: 120, bars_s: [0, 2, 4, 6, 8], duration_s: 20, xfade_ms: 30, starts: [[4, 3], [8, 1], [16, 0], [32, 0]] };
    expect(loopStarts(g, 4)).toBe(3);
    expect(loopStarts(g, 16)).toBe(0);
    expect(loopStarts(null, 4)).toBe(0);
    expect(loopSpan(g, 4, 1)).toEqual({ left: 10, width: 40 });
    expect(loopSpan(g, 4, 9)).toBeNull();
  });

  it("library rows group into jobs in order, variants sorted, a star on any row marks the job", () => {
    const row = (job: string, variant: number, starred = false): LibraryRow => ({
      id: variant, job_id: job, created_ms: 1, mode: "text", caption: job, bpm: 120, key: null, duration_s: 30, seed: variant,
      steps: 8, variant, file: `v${variant}.wav`, gen_ms: 1, starred, path: null, template_name: null, template_sha256: null, similarity: null,
    });
    const g = groupLibrary([row("b", 1), row("b", 0, true), row("a", 0)]);
    expect(g.map((j) => j.job_id)).toEqual(["b", "a"]);
    expect(g[0].variants.map((v) => v.variant)).toEqual([0, 1]);
    expect(g[0].starred).toBe(true);
    expect(g[1].starred).toBe(false);
  });

  it("every new key exists in both languages", () => {
    for (const k of [
      "music.export.loop_wav_only", "music.err.no_lame", "music.err.no_ffmpeg", "music.export.report_none",
      "music.export.report_html", "music.export.report_pdf", "music.library.again", "music.receipt.title",
    ]) {
      expect((en as Record<string, string>)[k], k).toBeTruthy();
      expect((de as Record<string, string>)[k], k).toBeTruthy();
    }
  });
});
