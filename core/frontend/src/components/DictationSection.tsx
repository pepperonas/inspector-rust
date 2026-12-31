import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Mic } from "lucide-react";
import { Section } from "./SettingsSection";
import { InlineMd } from "./InlineMd";
import { useT } from "../lib/i18n";

interface DictationConfig {
  vocabulary: string;
  lang: "de" | "en" | "auto";
}

/**
 * Settings → Dictation: the language of the hotkey dictation and the user's
 * own names and terms. The vocabulary saves when the field is left.
 */
export function DictationSection() {
  const t = useT();
  const [cfg, setCfg] = useState<DictationConfig | null>(null);
  const [vocab, setVocab] = useState("");
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    invoke<DictationConfig>("dictation_config")
      .then((c) => {
        setCfg(c);
        setVocab(c.vocabulary);
      })
      .catch((e) => setError(String(e)));
  }, []);

  const save = async (next: DictationConfig) => {
    if (cfg && next.lang === cfg.lang && next.vocabulary.trim() === cfg.vocabulary) return;
    setError(null);
    try {
      setCfg(await invoke<DictationConfig>("set_dictation_config", { cfg: next }));
    } catch (e) {
      setError(String(e));
    }
  };

  return (
    <Section
      icon={<Mic size={16} className="text-[var(--color-accent)]" />}
      id="dictation"
      title={t("settings.section.dictation")}
      subtitle={t("set.dict.subtitle")}
    >
      {cfg && (
        <>
          <label className="flex items-center gap-2 text-[12px]">
            {t("set.dict.lang")}
            <select
              value={cfg.lang}
              onChange={(e) => void save({ vocabulary: vocab, lang: e.target.value as DictationConfig["lang"] })}
              className="rounded-lg border border-[var(--color-border)] bg-[var(--color-surface)] px-2 py-1 text-[12px]"
              data-testid="dictation-lang"
            >
              <option value="de">{t("set.dict.lang_de")}</option>
              <option value="en">{t("set.dict.lang_en")}</option>
              <option value="auto">{t("set.dict.lang_auto")}</option>
            </select>
          </label>
          <label className="mb-1 mt-3 block text-[11px] text-[var(--color-muted)]" htmlFor="dictation-vocab">
            {t("set.dict.vocab")}
          </label>
          <textarea
            id="dictation-vocab"
            rows={3}
            value={vocab}
            placeholder={t("set.dict.vocab_ph")}
            onChange={(e) => setVocab(e.target.value)}
            onBlur={() => void save({ vocabulary: vocab, lang: cfg.lang })}
            className="w-full resize-y rounded-lg border border-[var(--color-border)] bg-[var(--color-surface)] px-3 py-1.5 text-[12px] outline-none focus:border-[var(--color-accent)]"
            data-testid="dictation-vocab"
          />
          <p className="mt-1 text-[11px] leading-5 text-[var(--color-muted)]">{t("set.dict.vocab_hint")}</p>
          <p className="mt-1 text-[11px] leading-5 text-[var(--color-muted)]">
            <InlineMd text={t("set.dict.fix_hint")} />
          </p>
        </>
      )}
      {error && <p className="mt-1 text-[11px] text-rose-400">{error}</p>}
    </Section>
  );
}
