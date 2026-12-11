import { beforeAll, describe, expect, it } from "vitest";
import {
  TTS_ERRORS,
  TTS_LANG_FLAGS,
  TTS_SPEEDS,
  formatCost,
  formatSpoken,
  langLabels,
  parseTtsArg,
  planLangText,
  ttsErrorText,
  voiceShort,
} from "./tts";
import { setCatalog } from "./i18n";
import en from "../locales/en.json";
import de from "../locales/de.json";

let read: (rel: string) => string;
beforeAll(async () => {
  const { readFileSync } = (await import("node:" + "fs")) as unknown as {
    readFileSync(path: string, encoding: "utf8"): string;
  };
  const cwd = (globalThis as unknown as { process: { cwd(): string } }).process.cwd();
  read = (rel) => readFileSync(`${cwd}/${rel}`, "utf8");
});

describe("vorlesen language flags", () => {
  it("reads a flag at the start or the end, any case", () => {
    expect(parseTtsArg("--de Hello world")).toEqual({ lang: "de", text: "Hello world" });
    expect(parseTtsArg("Hallo Welt --en")).toEqual({ lang: "en", text: "Hallo Welt" });
    expect(parseTtsArg("--EN Hallo")).toEqual({ lang: "en", text: "Hallo" });
    expect(parseTtsArg("--Deutsch Hi")).toEqual({ lang: "de", text: "Hi" });
    expect(parseTtsArg("--german Hi")).toEqual({ lang: "de", text: "Hi" });
    expect(parseTtsArg("Hi --englisch")).toEqual({ lang: "en", text: "Hi" });
    expect(parseTtsArg("Hi --english")).toEqual({ lang: "en", text: "Hi" });
  });

  it("without a flag nothing changes", () => {
    expect(parseTtsArg("Hallo Welt")).toEqual({ lang: null, text: "Hallo Welt" });
    expect(parseTtsArg("")).toEqual({ lang: null, text: "" });
  });

  it("keeps unknown flags, flags in the middle and look-alikes as text", () => {
    expect(parseTtsArg("--fr Bonjour")).toEqual({ lang: null, text: "--fr Bonjour" });
    expect(parseTtsArg("Bonjour --fr")).toEqual({ lang: null, text: "Bonjour --fr" });
    expect(parseTtsArg("Use --de here")).toEqual({ lang: null, text: "Use --de here" });
    expect(parseTtsArg("--deutschland ist schön")).toEqual({ lang: null, text: "--deutschland ist schön" });
    expect(parseTtsArg("x--de")).toEqual({ lang: null, text: "x--de" });
    expect(parseTtsArg("-d Hallo")).toEqual({ lang: null, text: "-d Hallo" });
  });

  it("keeps the text itself untouched, line breaks included", () => {
    expect(parseTtsArg("--en # Title\n\nBody  text")).toEqual({ lang: "en", text: "# Title\n\nBody  text" });
  });

  it("a flag alone means: read the clipboard in that language", () => {
    expect(parseTtsArg("--de")).toEqual({ lang: "de", text: "" });
    expect(parseTtsArg("  --en  ")).toEqual({ lang: "en", text: "" });
  });

  it("with several flags the last one read wins", () => {
    expect(parseTtsArg("--de Hallo --en")).toEqual({ lang: "en", text: "Hallo" });
    expect(parseTtsArg("--en --de Hallo")).toEqual({ lang: "de", text: "Hallo" });
  });

  it("every flag maps to a language Rust accepts", () => {
    for (const l of Object.values(TTS_LANG_FLAGS)) expect(["de", "en"]).toContain(l);
    expect(read("../rust-lib/src/tts/lang.rs")).toMatch(/pub fn from_code/);
  });

  it("labels a forced language as forced, in both languages", () => {
    setCatalog("en", en);
    expect(planLangText({ langs: ["de", "en"], forced: null })).toBe("German · English");
    expect(planLangText({ langs: ["en"], forced: "en" })).toBe("English (forced)");
    setCatalog("de", de);
    expect(planLangText({ langs: ["de"], forced: "de" })).toBe("Deutsch (erzwungen)");
    setCatalog("en", en);
  });
});

describe("tts helpers", () => {
  it("formats the spoken length", () => {
    expect(formatSpoken(0)).toBe("0 s");
    expect(formatSpoken(42.4)).toBe("42 s");
    expect(formatSpoken(65)).toBe("1:05 min");
    expect(formatSpoken(-3)).toBe("0 s");
  });

  it("formats the cost", () => {
    expect(formatCost(0.004)).toBe("< $0.01");
    expect(formatCost(0.0312)).toBe("$0.03");
  });

  it("shortens voice names", () => {
    expect(voiceShort("Anna (German (Germany))")).toBe("Anna");
    expect(voiceShort("nova")).toBe("nova");
    expect(voiceShort(null)).toBe("");
  });

  it("turns error sentinels into sentences in both languages", () => {
    setCatalog("en", en);
    expect(ttsErrorText("tts.err.cloud_status:401")).toBe("OpenAI answered with error 401");
    expect(ttsErrorText("tts.err.no_ffmpeg")).toContain("ffmpeg");
    expect(ttsErrorText("something else")).toBe("something else");
    expect(langLabels(["de", "en"])).toBe("German · English");
    setCatalog("de", de);
    expect(ttsErrorText("tts.err.cloud_net")).toBe("OpenAI nicht erreichbar");
    expect(langLabels(["en"])).toBe("Englisch");
    setCatalog("en", en);
  });

  it("knows every error sentinel the Rust side can send, and has text for each", () => {
    const rs = ["mod.rs", "engine.rs", "audio.rs", "ipc.rs"].map((f) => read(`../rust-lib/src/tts/${f}`)).join("\n");
    const sent = new Set([...rs.matchAll(/"(tts\.err\.[a-z_]+)/g)].map((m) => m[1]));
    expect(sent.size).toBeGreaterThan(5);
    for (const k of sent) expect(TTS_ERRORS as readonly string[]).toContain(k);
    for (const k of TTS_ERRORS) {
      expect((en as Record<string, string>)[k], k).toBeTruthy();
      expect((de as Record<string, string>)[k], k).toBeTruthy();
    }
  });

  it("offers only speeds Rust accepts (0.5–2.0)", () => {
    const rs = read("../rust-lib/src/tts/mod.rs");
    expect(rs).toContain("self.speed.clamp(0.5, 2.0)");
    for (const s of TTS_SPEEDS) expect(s >= 0.5 && s <= 2).toBe(true);
  });
});
