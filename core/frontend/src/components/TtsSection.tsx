import { useEffect, useState } from "react";
import { Volume2 } from "lucide-react";
import { Row, Section } from "./SettingsSection";
import { useT } from "../lib/i18n";
import {
  TTS_SPEEDS,
  getTtsConfig,
  setTtsConfig,
  ttsOpenVoiceSettings,
  ttsVoices,
  type TtsConfig,
  type TtsVoiceList,
} from "../lib/tts";

const SELECT =
  "rounded-md border border-[var(--color-border)] bg-[var(--color-surface)] px-2 py-1 text-[12px]";

/**
 * Settings → Read aloud (`vorlesen`): engine (automatic / local only /
 * OpenAI), the voice per language and engine, speed and the save format.
 * Every change saves at once; Rust normalises the values.
 */
export function TtsSection() {
  const t = useT();
  const [cfg, setCfg] = useState<TtsConfig | null>(null);
  const [voices, setVoices] = useState<TtsVoiceList | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    getTtsConfig()
      .then(setCfg)
      .catch((e) => setError(String(e)));
    ttsVoices()
      .then(setVoices)
      .catch(() => {});
  }, []);

  if (!cfg) return error ? <div className="text-[12px] text-red-500">{error}</div> : null;

  const update = (patch: Partial<TtsConfig>) => {
    const next = { ...cfg, ...patch };
    setCfg(next);
    setError(null);
    setTtsConfig(next)
      .then(setCfg)
      .catch((e) => setError(String(e)));
  };

  const localSelect = (lang: "de" | "en") => {
    const list = voices?.[lang] ?? [];
    const key = lang === "de" ? "local_voice_de" : "local_voice_en";
    return (
      <select
        className={SELECT}
        value={cfg[key]}
        data-testid={`tts-local-${lang}`}
        onChange={(e) => update({ [key]: e.target.value } as Partial<TtsConfig>)}
      >
        <option value="">{t("tts.set.best_voice")}</option>
        {list.map((v) => (
          <option key={v.name} value={v.name}>
            {v.name}
            {v.quality >= 3 ? " · Premium" : v.quality === 2 ? " · Enhanced" : ""}
          </option>
        ))}
      </select>
    );
  };

  const cloudSelect = (lang: "de" | "en") => {
    const key = lang === "de" ? "cloud_voice_de" : "cloud_voice_en";
    return (
      <select
        className={SELECT}
        value={cfg[key]}
        data-testid={`tts-cloud-${lang}`}
        onChange={(e) => update({ [key]: e.target.value } as Partial<TtsConfig>)}
      >
        {(voices?.cloud ?? [cfg[key]]).map((v) => (
          <option key={v} value={v}>
            {v}
          </option>
        ))}
      </select>
    );
  };

  const hasQuality = (lang: "de" | "en") => (voices?.[lang] ?? []).some((v) => v.quality >= 2);

  return (
    <Section
      id="tts"
      icon={<Volume2 size={16} className="text-[var(--color-accent)]" />}
      title={t("tts.set.title")}
      subtitle={t("tts.set.subtitle")}
    >
      <Row label={t("tts.set.engine")} help={voices && !voices.key_present ? t("tts.set.engine_no_key") : t("tts.set.engine_help")}>
        <select
          className={SELECT}
          value={cfg.engine}
          data-testid="tts-engine"
          onChange={(e) => update({ engine: e.target.value as TtsConfig["engine"] })}
        >
          <option value="auto">{t("tts.set.engine_auto")}</option>
          <option value="local">{t("tts.set.engine_local")}</option>
          <option value="cloud">{t("tts.set.engine_cloud")}</option>
        </select>
      </Row>
      <Row label={t("tts.set.local_voices")} help={!hasQuality("de") || !hasQuality("en") ? t("tts.set.local_hint") : undefined}>
        <div className="flex flex-wrap items-center gap-2 text-[12px]">
          <span>{t("tts.lang.de")}</span>
          {localSelect("de")}
          <span>{t("tts.lang.en")}</span>
          {localSelect("en")}
          <button
            type="button"
            className="md3-press rounded-md border border-[var(--color-border)] px-2 py-1 hover:bg-[var(--color-surface)]"
            onClick={() => void ttsOpenVoiceSettings()}
          >
            {t("tts.voices_button")}
          </button>
        </div>
      </Row>
      <Row label={t("tts.set.cloud_voices")} help={t("tts.set.cloud_help")}>
        <div className="flex flex-wrap items-center gap-2 text-[12px]">
          <span>{t("tts.lang.de")}</span>
          {cloudSelect("de")}
          <span>{t("tts.lang.en")}</span>
          {cloudSelect("en")}
        </div>
      </Row>
      <Row label={t("tts.set.speed")}>
        <select
          className={SELECT}
          value={String(cfg.speed)}
          data-testid="tts-speed"
          onChange={(e) => update({ speed: Number(e.target.value) })}
        >
          {TTS_SPEEDS.map((s) => (
            <option key={s} value={String(s)}>
              {s}×
            </option>
          ))}
        </select>
      </Row>
      <Row label={t("tts.set.format")} help={voices && !voices.ffmpeg ? t("tts.mp3_needs_ffmpeg") : undefined}>
        <select
          className={SELECT}
          value={cfg.format}
          data-testid="tts-format"
          onChange={(e) => update({ format: e.target.value as TtsConfig["format"] })}
        >
          <option value="m4a">M4A (AAC)</option>
          <option value="mp3">MP3</option>
        </select>
      </Row>
      {error && <div className="text-[12px] text-red-500">{error}</div>}
    </Section>
  );
}
