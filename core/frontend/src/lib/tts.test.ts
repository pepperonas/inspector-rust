import { beforeAll, describe, expect, it } from "vitest";
import { TTS_ERRORS, TTS_SPEEDS, formatCost, formatSpoken, langLabels, ttsErrorText, voiceShort } from "./tts";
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
