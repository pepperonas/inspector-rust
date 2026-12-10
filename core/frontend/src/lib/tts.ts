/**
 * `vorlesen` — read a text aloud and save it as M4A/MP3. The work happens in
 * Rust (`core/rust-lib/src/tts`); this file holds the typed IPC wrappers and
 * the small pure helpers the panel and the preview button share.
 *
 * Invokes directly (not via lib/ipc) so the lazy panel stays out of the
 * start-up chunk.
 */
import { invoke } from "@tauri-apps/api/core";
import { t, type MessageKey } from "./i18n";

export type TtsLang = "de" | "en";
export type TtsEngine = "cloud" | "local";
export type TtsFormat = "m4a" | "mp3";

export interface TtsPlan {
  source: "text" | "clipboard" | "none";
  preview: string;
  chars: number;
  too_long: boolean;
  segments: { lang: TtsLang; chars: number }[];
  langs: TtsLang[];
  engine: TtsEngine;
  engine_note: string | null;
  voice_de: string | null;
  voice_en: string | null;
  est_secs: number;
  cost_usd: number | null;
  mp3_available: boolean;
  missing_quality: TtsLang[];
  key_present: boolean;
  speed: number;
  format: TtsFormat;
}

export interface TtsConfig {
  engine: "auto" | "local" | "cloud";
  cloud_voice_de: string;
  cloud_voice_en: string;
  local_voice_de: string;
  local_voice_en: string;
  speed: number;
  format: TtsFormat;
}

export interface TtsVoice {
  name: string;
  base: string;
  locale: string;
  quality: number;
}

export interface TtsVoiceList {
  de: TtsVoice[];
  en: TtsVoice[];
  cloud: string[];
  key_present: boolean;
  ffmpeg: boolean;
}

export interface TtsStateEvent {
  state: "rendering" | "playing" | "idle";
  engine: TtsEngine | null;
  note: string | null;
  error: string | null;
}

export const TTS_STATE_EVENT = "tts-state";

/** Speeds offered in the settings — mirror `TtsConfig::normalized` (0.5–2.0). */
export const TTS_SPEEDS = [0.75, 0.9, 1, 1.1, 1.25, 1.5] as const;

export const ttsPrepare = (text: string) => invoke<TtsPlan>("tts_prepare", { text });
export const ttsPlay = (text: string) =>
  invoke<{ engine: TtsEngine; note: string | null }>("tts_play", { text });
export const ttsStop = () => invoke<void>("tts_stop");
export const ttsStatus = () => invoke<boolean>("tts_status");
export const ttsSave = (text: string, format: TtsFormat) =>
  invoke<{ path: string; engine: TtsEngine; note: string | null }>("tts_save", { text, format });
export const getTtsConfig = () => invoke<TtsConfig>("get_tts_config");
export const setTtsConfig = (config: TtsConfig) => invoke<TtsConfig>("set_tts_config", { config });
export const ttsVoices = () => invoke<TtsVoiceList>("tts_voices");
export const ttsOpenVoiceSettings = () => invoke<void>("tts_open_voice_settings");

/** Rust error sentinels (`tts.err.*`, optionally `:detail`) → a sentence. */
export const TTS_ERRORS = [
  "tts.err.empty",
  "tts.err.too_long",
  "tts.err.no_key",
  "tts.err.cloud_status",
  "tts.err.cloud_net",
  "tts.err.cloud_empty",
  "tts.err.local",
  "tts.err.local_unsupported",
  "tts.err.audio",
  "tts.err.write",
  "tts.err.no_ffmpeg",
  "tts.err.convert",
  "tts.err.format",
  "tts.err.play",
] as const;

export function ttsErrorText(raw: string): string {
  const s = String(raw);
  const [key, detail] = s.split(":");
  if ((TTS_ERRORS as readonly string[]).includes(key)) {
    // t() returns the key itself when it doesn't exist; every key above does.
    return t(key as MessageKey, { detail: detail ?? "" });
  }
  return s;
}

/** "1:05" / "12 s" — spoken length. */
export function formatSpoken(secs: number): string {
  const s = Math.max(0, Math.round(secs));
  if (s < 60) return `${s} s`;
  const m = Math.floor(s / 60);
  const rest = s % 60;
  return `${m}:${String(rest).padStart(2, "0")} min`;
}

/** "< $0.01" / "$0.03". */
export function formatCost(usd: number): string {
  if (usd < 0.01) return "< $0.01";
  return `$${usd.toFixed(2)}`;
}

/** The languages of a plan as labels, in reading order. */
export function langLabels(langs: TtsLang[]): string {
  return langs.map((l) => t(`tts.lang.${l}` as MessageKey)).join(" · ");
}

/** Short voice name for display (`Anna (German (Germany))` → `Anna`). */
export function voiceShort(name: string | null): string {
  if (!name) return "";
  return name.split(" (")[0];
}
