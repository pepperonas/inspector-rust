/**
 * `music` — licence-safe local music generation (setup + text mode).
 * Types mirror `core/rust-lib/src/music/ipc.rs`; the IPC wrappers live here
 * (like lib/tts.ts) so the panel and the settings section share them.
 */
import { invoke } from "@tauri-apps/api/core";
import { t, type MessageKey } from "./i18n";
import { formatBytesDecimal } from "./free-space";

export const MUSIC_SETUP_EVENT = "music-setup";

/** Step ids in setup order (Rust `setup::Step::id`). */
export const MUSIC_STEPS = ["uv", "python", "venv", "packages", "acestep", "helper", "weights", "probe"] as const;
export type MusicStepId = (typeof MUSIC_STEPS)[number];

export type MusicStep =
  | { step: Exclude<MusicStepId, "weights"> }
  | { step: "weights"; files: string[]; download_bytes: number };

export interface SetupProgress {
  step: MusicStepId;
  index: number;
  steps: number;
  done: number;
  total: number;
  /** running | done | failed | cancelled */
  state: string;
  error: string | null;
}

export type SetupStatus =
  | { state: "ready" }
  | { state: "missing"; plan: MusicStep[]; need_bytes: number; download_bytes: number }
  | { state: "running"; progress: SetupProgress }
  | { state: "failed"; error: string; message: string; plan: MusicStep[]; need_bytes: number; download_bytes: number };

export interface MusicStatus {
  supported: boolean;
  setup: SetupStatus | null;
  free_bytes: number | null;
  pressure: number | null;
  reserve_bytes: number;
  env_bytes: number;
  weights_bytes: number;
  library_bytes: number;
  /** Last job's speed beyond the fixed cost per variant, and its load time. */
  last_slope: number | null;
  last_load_s: number | null;
  /** Fixed cost of one variant (Rust `job::VARIANT_OVERHEAD_S`). */
  variant_overhead_s: number;
}

export const musicStatus = (withSizes = false) => invoke<MusicStatus>("music_status", { withSizes });
export const musicSetupStart = () => invoke<void>("music_setup_start");
export const musicSetupCancel = () => invoke<void>("music_setup_cancel");
export const musicEnvRemove = () => invoke<void>("music_env_remove");

/** Human sentence for a `music.*` sentinel the IPC rejected with. */
export function musicErrorText(error: string): string {
  const e = String(error).trim();
  if (e.startsWith("music.")) {
    const key = `music.err.${e.slice(6).split(":")[0]}` as MessageKey;
    const s = t(key);
    if (s !== key) return s;
  }
  return t("music.err.unknown");
}

export function stepLabel(id: MusicStepId): string {
  return t(`music.step.${id}` as MessageKey);
}

export const bytes = (n: number) => formatBytesDecimal(n);

/** What the panel shows for a status. */
export type MusicView = "loading" | "unsupported" | "setup" | "running" | "ready";

export function musicView(s: MusicStatus | null): MusicView {
  if (!s) return "loading";
  if (!s.supported) return "unsupported";
  switch (s.setup?.state) {
    case "ready":
      return "ready";
    case "running":
      return "running";
    case "missing":
    case "failed":
      return "setup";
    default:
      return "loading";
  }
}

/** Whether Enter / the button may start a setup now. */
export function canStartSetup(s: MusicStatus | null): boolean {
  return musicView(s) === "setup" && !diskShort(s);
}

/** True when the plan does not fit (need + reserve > free). Unknown free
 *  space never blocks — the backend checks again. */
export function diskShort(s: MusicStatus | null): boolean {
  const setup = s?.setup;
  if (!s || !setup || (setup.state !== "missing" && setup.state !== "failed")) return false;
  if (s.free_bytes == null) return false;
  return s.free_bytes < setup.need_bytes + s.reserve_bytes;
}

/** 0..1 progress of a running step (process steps report 0/0). */
export function stepFraction(p: SetupProgress): number {
  if (p.total <= 0) return 0;
  return Math.max(0, Math.min(1, p.done / p.total));
}

// ---------------------------------------------------------------------------
// Generation (stage 2: text mode)
// ---------------------------------------------------------------------------

export const MUSIC_PROGRESS_EVENT = "music-progress";
export const MUSIC_DONE_EVENT = "music-done";

/** Limits of `music-protocol/src/lib.rs` (a test reads the Rust source). */
export const MIN_DURATION_S = 10;
export const MAX_DURATION_S = 150;
export const MIN_VARIANTS = 2;
export const MAX_VARIANTS = 4;
export const MIN_BPM = 40;
export const MAX_BPM = 220;
export const MAX_CAPTION_CHARS = 500;
/** Seconds per second of music beyond the fixed cost per variant, before
 *  anything was measured (spike: 150-s variants in ~124 s → 0.66). */
export const DEFAULT_SLOPE = 0.66;
/** Model load per job (spike: ~20 s). */
export const LOAD_SECONDS = 20;
/** Fixed cost of one variant when the status does not say. */
export const DEFAULT_VARIANT_OVERHEAD_S = 25;
export const DEFAULT_DURATION_S = 60;

/** Serde names of `music_protocol::Key`, majors first from C. */
export const MUSIC_KEYS = [
  "c_major", "c_sharp_major", "d_major", "d_sharp_major", "e_major", "f_major",
  "f_sharp_major", "g_major", "g_sharp_major", "a_major", "a_sharp_major", "b_major",
  "c_minor", "c_sharp_minor", "d_minor", "d_sharp_minor", "e_minor", "f_minor",
  "f_sharp_minor", "g_minor", "g_sharp_minor", "a_minor", "a_sharp_minor", "b_minor",
] as const;
export type MusicKey = (typeof MUSIC_KEYS)[number];

const NOTE_NAMES = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];

/** `a_minor` → "A minor" (ACE-Step's spelling, also what the UI shows). */
export function keyLabel(k: MusicKey): string {
  const i = MUSIC_KEYS.indexOf(k);
  return `${NOTE_NAMES[i % 12]} ${i >= 12 ? "minor" : "major"}`;
}

function keyOf(pc: number, minor: boolean): MusicKey {
  return MUSIC_KEYS[(((pc % 12) + 12) % 12) + (minor ? 12 : 0)];
}

const EN_NOTES: Record<string, number> = { c: 0, d: 2, e: 4, f: 5, g: 7, a: 9, b: 11 };
/** German names (with -dur/-moll): b = B♭, h = B. */
const DE_NOTES: Record<string, number> = {
  c: 0, cis: 1, des: 1, d: 2, dis: 3, es: 3, e: 4, eis: 5, fes: 4, f: 5, fis: 6, ges: 6, g: 7,
  gis: 8, as: 8, a: 9, ais: 10, b: 10, h: 11, his: 0, ces: 11,
};

/** `c#`, `eb`, `f♯` → pitch class; `null` when not a note. */
function englishNote(s: string): number | null {
  const m = /^([a-g])([#♯b♭]?)$/.exec(s);
  if (!m) return null;
  const acc = m[2] === "#" || m[2] === "♯" ? 1 : m[2] === "b" || m[2] === "♭" ? -1 : 0;
  return EN_NOTES[m[1]] + acc;
}

export type MusicMode = "text" | "like" | "meta";

export interface MusicArg {
  /** `library`/`bibliothek` as first word. */
  library: boolean;
  mode: MusicMode;
  /** Template path for like/meta (stage 3 uses it). */
  path: string | null;
  style: string;
  bpm: number | null;
  key: MusicKey | null;
  durationS: number | null;
  variants: number | null;
  /** A value was outside its range and got clamped. */
  clamped: string[];
}

const AUDIO_EXT = /\.(wav|aiff?|mp3|m4a|aac|flac|ogg|opus|caf)$/i;

function clamp(n: number, lo: number, hi: number) {
  return Math.min(hi, Math.max(lo, n));
}

/** Parses the `music` argument (spec "Argument-Grammatik"). Unknown words
 *  stay part of the style. */
export function parseMusicArg(raw: string): MusicArg {
  const out: MusicArg = {
    library: false, mode: "text", path: null, style: "", bpm: null, key: null,
    durationS: null, variants: null, clamped: [],
  };
  let rest = raw.trim();
  const lib = /^(library|bibliothek)\b/i.exec(rest);
  if (lib) {
    out.library = true;
    return out;
  }
  const flag = /(^|\s)--(like|meta)(?:\s+(.*))?$/i.exec(rest);
  if (flag) {
    out.mode = flag[2].toLowerCase() as MusicMode;
    out.path = flag[3]?.trim() || null;
    rest = rest.slice(0, flag.index).trim();
  }
  const words = rest.split(/\s+/).filter(Boolean);
  const style: string[] = [];
  for (let i = 0; i < words.length; i++) {
    const w = words[i];
    const lw = w.toLowerCase();
    const next = words[i + 1]?.toLowerCase();
    // A bare, existing-looking audio path → "like".
    if (out.mode === "text" && /^(~\/|\/)/.test(w) && AUDIO_EXT.test(w)) {
      out.mode = "like";
      out.path = w;
      continue;
    }
    let m: RegExpExecArray | null;
    const bpmWord = /^(\d{2,3})bpm$/.exec(lw);
    const bpmTwo = /^\d{2,3}$/.test(lw) && next === "bpm";
    if (bpmWord || bpmTwo) {
      const b = Number(bpmWord ? bpmWord[1] : lw);
      out.bpm = clamp(b, MIN_BPM, MAX_BPM);
      if (out.bpm !== b) out.clamped.push("bpm");
      if (bpmTwo) i++;
      continue;
    }
    if ((m = /^x([0-9]+)$/.exec(lw))) {
      const n = Number(m[1]);
      out.variants = clamp(n, MIN_VARIANTS, MAX_VARIANTS);
      if (out.variants !== n) out.clamped.push("variants");
      continue;
    }
    const len = durationOf(lw);
    if (len != null) {
      out.durationS = clamp(len, MIN_DURATION_S, MAX_DURATION_S);
      if (out.durationS !== len) out.clamped.push("length");
      continue;
    }
    // German: es-dur, a-moll, fis-moll.
    if ((m = /^([a-z]+)-(dur|moll)$/.exec(lw)) && Object.prototype.hasOwnProperty.call(DE_NOTES, m[1])) {
      out.key = keyOf(DE_NOTES[m[1]], m[2] === "moll");
      continue;
    }
    // English two words: "a minor", "f# major", "eb min".
    const pc = englishNote(lw);
    if (pc != null && next && /^(major|minor|maj|min|dur|moll)$/.test(next)) {
      out.key = keyOf(pc, next.startsWith("min") || next === "moll");
      i++;
      continue;
    }
    // Short: am, c#m, ebm.
    if ((m = /^([a-g][#♯b♭]?)m$/.exec(lw)) && englishNote(m[1]) != null) {
      out.key = keyOf(englishNote(m[1]) as number, true);
      continue;
    }
    style.push(w);
  }
  out.style = style.join(" ");
  return out;
}

/** `90s`, `90sec`, `2min`, `1.5min`, `2:30` → seconds. */
export function durationOf(w: string): number | null {
  let m: RegExpExecArray | null;
  if ((m = /^(\d+)(s|sec|sek)$/.exec(w))) return Number(m[1]);
  if ((m = /^(\d+(?:[.,]\d+)?)min$/.exec(w))) return Math.round(Number(m[1].replace(",", ".")) * 60);
  if ((m = /^(\d{1,2}):([0-5]\d)$/.exec(w))) return Number(m[1]) * 60 + Number(m[2]);
  return null;
}

const positive = (v: number | null | undefined, fallback: number) =>
  v != null && Number.isFinite(v) && v > 0 ? v : fallback;

/** Seconds a job will take: load + variants × (fixed cost + length × slope),
 *  with the last measured slope and load time when there are any. */
export function estimateSeconds(
  variants: number,
  durationS: number,
  s?: Pick<MusicStatus, "last_slope" | "last_load_s" | "variant_overhead_s"> | null,
): number {
  const slope = positive(s?.last_slope, DEFAULT_SLOPE);
  const load = positive(s?.last_load_s, LOAD_SECONDS);
  const overhead = positive(s?.variant_overhead_s, DEFAULT_VARIANT_OVERHEAD_S);
  return Math.round(load + variants * (overhead + durationS * slope));
}

export function formatDuration(sec: number): string {
  const s = Math.max(0, Math.round(sec));
  const m = Math.floor(s / 60);
  return m > 0 ? `${m}:${String(s % 60).padStart(2, "0")} min` : `${s} s`;
}

export type VariantState = "pending" | "running" | "done" | "failed" | "cancelled";
export type JobState = "queued" | "running" | "done" | "failed" | "cancelled";
export type MusicPhase = "load" | "generate" | "decode" | "write" | "analyze";

export interface GenerateJob {
  job_id: string;
  caption: string;
  bpm: number | null;
  key: MusicKey | null;
  time_signature: number;
  duration_s: number;
  seeds: number[];
  steps: number;
}

export type Verdict = "clear" | "too_close" | "unverified";

/** `similarity::Similarity` — `score` 1.0 = threshold. */
export interface Similarity {
  score: number;
  threshold: number;
  melody: number;
  harmony: number;
  window_beat: number;
  verdict: Verdict;
  calibrated: boolean;
}

export interface VariantRow {
  index: number;
  seed: number;
  state: VariantState;
  file: string | null;
  path: string | null;
  duration_s: number;
  gen_ms: number;
  peaks: [number, number][];
  /** File modes: the check against the template (`null` = not checked). */
  similarity?: Similarity | null;
}

export interface MusicJob {
  id: string;
  job: GenerateJob;
  mode: string;
  /** File modes: the template's name and hash (never its path). */
  template?: { file_name: string; sha256: string } | null;
  /** The similarity check of the finished variants runs. */
  checking?: boolean;
  state: JobState;
  phase: MusicPhase | null;
  progress: number;
  variants: VariantRow[];
  error: string | null;
  message: string | null;
  created_ms: number;
  started_ms: number | null;
  finished_ms: number | null;
  load_ms: number | null;
}

export interface JobsView {
  running: MusicJob | null;
  waiting: MusicJob[];
  recent: MusicJob[];
}

export interface GenerateRequest {
  caption: string;
  bpm: number | null;
  key: MusicKey | null;
  time_signature: number | null;
  duration_s: number;
  variants: number | null;
  seeds: number[] | null;
  /** `text` (default), `like`, `meta`. */
  mode?: MusicMode;
  /** The token of `musicAnalyze` (file modes). */
  template?: string | null;
}

export const musicGenerate = (req: GenerateRequest) => invoke<string>("music_generate", { req });
export const musicCancel = (jobId: string) => invoke<void>("music_cancel", { jobId });
export const musicJobs = () => invoke<JobsView>("music_jobs");

export type SectionLabel = "intro" | "build" | "drop" | "main" | "breakdown" | "outro";

export interface Section {
  start_s: number;
  end_s: number;
  label: SectionLabel;
  bars: number;
}

/** `template::TemplateView` — numbers only, no path, no features. */
export interface TemplateView {
  token: string;
  file_name: string;
  duration_s: number;
  bpm: number;
  bpm_confidence: number;
  key: MusicKey | null;
  key_confidence: number;
  lufs: number;
  energy: number;
  brightness_hz: number;
  sections: Section[];
  caption_like: string;
  caption_meta: string;
  checkable: boolean;
}

export const musicAnalyze = (path: string, style: string) =>
  invoke<TemplateView>("music_analyze", { path, style });
export const musicAnalyzeCancel = () => invoke<void>("music_analyze_cancel");

const AUDIO_PATH = /\.(wav|aiff?|mp3|m4a|aac|flac|ogg|opus|caf|mp4|alac)$/i;

/** Is this a path the analysis can read (by its extension)? */
export function isAudioPath(p: string): boolean {
  return AUDIO_PATH.test(p.trim());
}

/** The form after an analysis: the caption of the mode, tempo and key. */
export function formFromTemplate(t: TemplateView, mode: MusicMode): { style: string; bpm: string; key: MusicKey | "" } {
  const b = Math.round(t.bpm);
  return {
    style: mode === "meta" ? t.caption_meta : t.caption_like,
    bpm: Number.isFinite(b) && b >= MIN_BPM && b <= MAX_BPM ? String(b) : "",
    key: t.key ?? "",
  };
}

/** Why a variant cannot be exported. Mirrors `export::export_allowed` (the
 *  Rust gate decides; this only explains). `null` = allowed. */
export function exportBlock(mode: string, sim: Similarity | null | undefined): MessageKey | null {
  if (mode === "text") return null;
  if (!sim) return "music.err.not_checked";
  if (sim.verdict === "too_close") return "music.err.too_close";
  if (sim.verdict === "unverified") return "music.err.not_checked";
  return null;
}

/** The badge of a variant's check. */
export function similarityBadge(sim: Similarity | null | undefined): { kind: Verdict | "none"; text: string } {
  if (!sim) return { kind: "none", text: t("music.sim.none") };
  const score = sim.score.toFixed(2);
  if (sim.verdict === "too_close") return { kind: "too_close", text: t("music.sim.too_close", { score }) };
  if (sim.verdict === "clear") return { kind: "clear", text: t("music.sim.clear", { score }) };
  return { kind: "unverified", text: t("music.sim.unverified", { score }) };
}

/** Section widths in percent of the template's length. */
export function sectionSpans(sections: Section[], duration: number): { label: SectionLabel; bars: number; pct: number }[] {
  if (!(duration > 0)) return [];
  return sections.map((s) => ({
    label: s.label,
    bars: s.bars,
    pct: Math.max(0, Math.min(100, ((s.end_s - s.start_s) / duration) * 100)),
  }));
}

/** The request that repeats a job with the same seeds and parameters. */
export function sameSeedsRequest(j: MusicJob): GenerateRequest {
  return {
    caption: j.job.caption,
    bpm: j.job.bpm,
    key: j.job.key,
    time_signature: j.job.time_signature,
    duration_s: j.job.duration_s,
    variants: j.job.seeds.length,
    seeds: [...j.job.seeds],
    mode: (j.mode as MusicMode) ?? "text",
  };
}

/** Real-time factor of a finished variant. */
export function variantRtf(v: VariantRow): number | null {
  return v.state === "done" && v.duration_s > 0 ? v.gen_ms / 1000 / v.duration_s : null;
}

/** SVG path of min/max peak pairs in a `w`×`h` box (centre line at h/2). */
export function waveformPath(peaks: [number, number][], w: number, h: number): string {
  if (!peaks.length) return "";
  const mid = h / 2;
  const step = w / peaks.length;
  const parts: string[] = [];
  peaks.forEach(([lo, hi], i) => {
    const x = (i + 0.5) * step;
    const y1 = mid - clamp(hi, -1, 1) * mid;
    const y2 = mid - clamp(lo, -1, 1) * mid;
    parts.push(`M${x.toFixed(2)} ${y1.toFixed(2)}V${Math.max(y2, y1 + 0.5).toFixed(2)}`);
  });
  return parts.join("");
}

/** The job the panel shows below the form: the running one, else the newest
 *  finished one. */
export function shownJob(v: JobsView | null): MusicJob | null {
  if (!v) return null;
  return v.running ?? v.recent[0] ?? null;
}

/** Folds an event's job into the view (progress or done). */
export function applyJobEvent(v: JobsView | null, j: MusicJob, done: boolean): JobsView {
  const base: JobsView = v ?? { running: null, waiting: [], recent: [] };
  const waiting = base.waiting.filter((w) => w.id !== j.id);
  if (!done) return { running: j, waiting, recent: base.recent.filter((r) => r.id !== j.id) };
  return {
    running: base.running?.id === j.id ? null : base.running,
    waiting,
    recent: [j, ...base.recent.filter((r) => r.id !== j.id)].slice(0, 5),
  };
}

/** Why Generate is not possible right now (`null` = it is). */
export function generateBlock(s: MusicStatus | null, style: string): string | null {
  if (!s || s.setup?.state !== "ready") return "music.form.not_ready";
  if (!style.trim()) return "music.form.empty_style";
  if (style.trim().length > MAX_CAPTION_CHARS) return "music.err.bad_caption";
  if (s.pressure === 4) return "music.err.memory_critical";
  if (s.free_bytes != null && s.free_bytes < s.reserve_bytes) return "music.err.disk_low";
  return null;
}

// ---------------------------------------------------------------------------
// Export, loops, library (stage 4)
// ---------------------------------------------------------------------------

export type ExportFormat = "wav" | "m4a" | "mp3";
export const EXPORT_FORMATS: readonly ExportFormat[] = ["wav", "m4a", "mp3"];
export type ReportKind = "none" | "html" | "pdf";
/** Loop lengths before `music_export_info` answered (Rust `loops::LOOP_BARS`,
 *  pinned by a test that reads the Rust source). */
export const DEFAULT_LOOP_BARS = [4, 8, 16, 32] as const;
export const REPORT_KINDS: readonly ReportKind[] = ["none", "html", "pdf"];

/** `ipc::ExportInfo` — what this Mac can export. */
export interface ExportInfo {
  ffmpeg: boolean;
  mp3: boolean;
  loop_bars: number[];
  xfade_ms: number;
  target_lufs: number;
  ceiling_dbtp: number;
}

/** `export::LoopGrid` — bar starts of one variant and how many start bars
 *  fit each loop length (computed in Rust, never here). */
export interface LoopGrid {
  bpm: number;
  bars_s: number[];
  duration_s: number;
  xfade_ms: number;
  starts: [number, number][];
}

export interface ExportRequest {
  job_id: string;
  variant: number;
  format: ExportFormat;
  loop: { bars: number; start_bar: number } | null;
  report: ReportKind;
  /** Limiter on (default): full gain to −14 LUFS, peaks held at −1 dBTP. */
  limiter: boolean;
}

export interface ExportResult {
  file: string;
  path: string;
  receipt: string;
  report: string | null;
  report_error: string | null;
  achieved_lufs: number | null;
  true_peak_dbtp: number;
}

/** `library::LibraryRow`. */
export interface LibraryRow {
  id: number;
  job_id: string;
  created_ms: number;
  mode: string;
  caption: string;
  bpm: number | null;
  key: MusicKey | null;
  duration_s: number;
  seed: number;
  steps: number;
  variant: number;
  file: string;
  gen_ms: number;
  starred: boolean;
  path: string | null;
  template_name: string | null;
  template_sha256: string | null;
  similarity: Similarity | null;
}

let exportInfoPromise: Promise<ExportInfo> | null = null;
/** Asked once per run (ffmpeg does not appear or vanish while the app runs). */
export function musicExportInfo(): Promise<ExportInfo> {
  exportInfoPromise ??= invoke<ExportInfo>("music_export_info").catch((e) => {
    exportInfoPromise = null;
    throw e;
  });
  return exportInfoPromise;
}
/** Test hook. */
export function resetExportInfoForTests() {
  exportInfoPromise = null;
}
export const musicLoopGrid = (jobId: string, variant: number) =>
  invoke<LoopGrid>("music_loop_grid", { jobId, variant });
export const musicExport = (req: ExportRequest) => invoke<ExportResult>("music_export", { req });
export const musicLibrary = (limit = 200) => invoke<LibraryRow[]>("music_library", { limit });
export const musicLibraryDelete = (jobId: string) => invoke<void>("music_library_delete", { jobId });
export const musicLibraryStar = (jobId: string, on: boolean) => invoke<void>("music_library_star", { jobId, on });
export const musicAgain = (jobId: string) => invoke<string>("music_again", { jobId });

/** Why a format cannot be chosen (`null` = it can). A loop is WAV only. */
export function formatBlock(f: ExportFormat, info: ExportInfo | null, loop: boolean): MessageKey | null {
  if (f === "wav") return null;
  if (loop) return "music.export.loop_wav_only";
  if (!info) return null;
  if (!info.ffmpeg) return "music.err.no_ffmpeg";
  if (f === "mp3" && !info.mp3) return "music.err.no_lame";
  return null;
}

/** How many start bars fit a loop of `bars` (from the Rust grid). */
export function loopStarts(grid: LoopGrid | null, bars: number): number {
  return grid?.starts.find(([b]) => b === bars)?.[1] ?? 0;
}

/** The request the export menu sends. A loop forces WAV. */
export function exportRequest(
  jobId: string,
  variant: number,
  format: ExportFormat,
  loop: { bars: number; startBar: number } | null,
  report: ReportKind,
  limiter = true,
): ExportRequest {
  return {
    job_id: jobId,
    variant,
    format: loop ? "wav" : format,
    loop: loop ? { bars: loop.bars, start_bar: loop.startBar } : null,
    report,
    limiter,
  };
}

/** The loop region in percent of the variant (for the strip over it). */
export function loopSpan(grid: LoopGrid, bars: number, startBar: number): { left: number; width: number } | null {
  const start = grid.bars_s[startBar];
  if (start == null || !(grid.duration_s > 0)) return null;
  const len = (bars * 4 * 60) / grid.bpm;
  return {
    left: Math.max(0, Math.min(100, (start / grid.duration_s) * 100)),
    width: Math.max(0, Math.min(100, (len / grid.duration_s) * 100)),
  };
}

/** One library job with its variants, in the order the rows came. */
export interface LibraryJob {
  job_id: string;
  created_ms: number;
  mode: string;
  caption: string;
  bpm: number | null;
  key: MusicKey | null;
  duration_s: number;
  starred: boolean;
  template_name: string | null;
  variants: LibraryRow[];
}

export function groupLibrary(rows: LibraryRow[]): LibraryJob[] {
  const out: LibraryJob[] = [];
  const byId = new Map<string, LibraryJob>();
  for (const r of rows) {
    let j = byId.get(r.job_id);
    if (!j) {
      j = {
        job_id: r.job_id,
        created_ms: r.created_ms,
        mode: r.mode,
        caption: r.caption,
        bpm: r.bpm,
        key: r.key,
        duration_s: r.duration_s,
        starred: r.starred,
        template_name: r.template_name,
        variants: [],
      };
      byId.set(r.job_id, j);
      out.push(j);
    }
    j.starred ||= r.starred;
    j.variants.push(r);
  }
  for (const j of out) j.variants.sort((a, b) => a.variant - b.variant);
  return out;
}
