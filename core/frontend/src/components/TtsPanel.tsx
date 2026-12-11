import { useCallback, useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { AlertTriangle, Cloud, Download, Laptop, Loader2, Play, Square, Volume2 } from "lucide-react";
import { t, useT } from "../lib/i18n";
import {
  TTS_STATE_EVENT,
  formatCost,
  formatSpoken,
  langLabels,
  parseTtsArg,
  planLangText,
  ttsErrorText,
  ttsOpenVoiceSettings,
  ttsPlay,
  ttsPrepare,
  ttsSave,
  ttsStatus,
  ttsStop,
  voiceShort,
  type TtsFormat,
  type TtsPlan,
  type TtsStateEvent,
} from "../lib/tts";

/** Enter's run counter, handled once per value even across a remount. */
let lastHandledRun = 0;

/** What the panel shows while the backend reads. */
export type PlayState = "idle" | "rendering" | "playing";

/** The note after a cloud fallback (or a setting that couldn't be used). */
export function noteText(note: string | null): string {
  if (!note) return "";
  if (note === "tts.err.no_key") return t("tts.note.no_key");
  return t("tts.note.fallback", { reason: ttsErrorText(note) });
}

/**
 * `vorlesen` — shows what would be read (language, voice, length, cost)
 * while typed; sound only on Enter (`runSignal`) or the play button.
 */
export function TtsPanel({ text: arg, runSignal }: { text: string; runSignal: number }) {
  useT();
  // `--de` / `--en` at the start or end force one language for the whole text.
  const { lang, text } = parseTtsArg(arg);
  const [plan, setPlan] = useState<TtsPlan | null>(null);
  const [planError, setPlanError] = useState("");
  const [state, setState] = useState<PlayState>("idle");
  const [note, setNote] = useState<string | null>(null);
  const [error, setError] = useState("");
  const [saving, setSaving] = useState<TtsFormat | null>(null);
  const [saved, setSaved] = useState("");
  const textRef = useRef(text);
  const langRef = useRef(lang);
  const stateRef = useRef(state);
  useEffect(() => {
    textRef.current = text;
    langRef.current = lang;
  }, [text, lang]);
  useEffect(() => {
    stateRef.current = state;
  }, [state]);

  useEffect(() => {
    let alive = true;
    const id = window.setTimeout(() => {
      ttsPrepare(text, lang)
        .then((p) => {
          if (!alive) return;
          setPlan(p);
          setPlanError("");
        })
        .catch((e) => alive && setPlanError(ttsErrorText(String(e))));
    }, 250);
    return () => {
      alive = false;
      window.clearTimeout(id);
    };
  }, [text, lang]);

  useEffect(() => {
    void ttsStatus()
      .then((p) => p && setState("playing"))
      .catch(() => {});
    const un = listen<TtsStateEvent>(TTS_STATE_EVENT, (e) => {
      setState(e.payload.state);
      if (e.payload.state === "playing") setNote(e.payload.note);
      if (e.payload.error) setError(ttsErrorText(e.payload.error));
    });
    return () => {
      void un.then((f) => f());
    };
  }, []);

  const toggle = useCallback(() => {
    setError("");
    setSaved("");
    if (stateRef.current !== "idle") {
      void ttsStop();
      setState("idle");
      return;
    }
    setState("rendering");
    ttsPlay(textRef.current, langRef.current)
      .then((o) => {
        setNote(o.note);
        setState("playing");
      })
      .catch((e) => {
        setState("idle");
        setError(ttsErrorText(String(e)));
      });
  }, []);

  useEffect(() => {
    if (runSignal <= lastHandledRun) return;
    lastHandledRun = runSignal;
    toggle();
  }, [runSignal, toggle]);

  const save = (format: TtsFormat) => {
    setError("");
    setSaved("");
    setSaving(format);
    ttsSave(textRef.current, format, langRef.current)
      .then((r) => {
        setSaved(r.path);
        setNote(r.note);
      })
      .catch((e) => setError(ttsErrorText(String(e))))
      .finally(() => setSaving(null));
  };

  const nothing = plan?.source === "none";
  const disabled = !plan || nothing || plan.too_long;
  const cloud = plan?.engine === "cloud";

  return (
    <div className="flex h-full flex-col gap-3 overflow-y-auto p-4 text-[12px]" data-testid="tts-panel">
      <div className="flex items-center gap-2 text-[13px] font-semibold">
        <Volume2 size={15} className="text-[var(--color-accent)]" />
        {t("tts.title")}
        {plan && !nothing && (
          <span className="ml-auto flex items-center gap-1 text-[11px] font-normal text-[var(--color-muted)]">
            {cloud ? <Cloud size={12} /> : <Laptop size={12} />}
            {cloud ? t("tts.engine.cloud") : t("tts.engine.local")}
          </span>
        )}
      </div>

      {planError && <div className="text-red-500">{planError}</div>}

      {plan && nothing && (
        <div className="rounded-lg border border-[var(--color-border)] p-3 text-[var(--color-muted)]" data-testid="tts-nothing">
          {t("tts.nothing")}
        </div>
      )}

      {plan && !nothing && (
        <>
          <div className="text-[11px] text-[var(--color-muted)]">
            {plan.source === "clipboard" ? t("tts.source.clipboard") : t("tts.source.text")}
          </div>
          <div className="max-h-28 overflow-hidden rounded-lg border border-[var(--color-border)] bg-[var(--color-surface)] p-2 leading-5 whitespace-pre-wrap" data-testid="tts-preview">
            {plan.preview}
            {plan.chars > plan.preview.length ? "…" : ""}
          </div>
          <dl className="grid grid-cols-[auto_1fr] gap-x-3 gap-y-1">
            <dt className="text-[var(--color-muted)]">{t("tts.field.lang")}</dt>
            <dd data-testid="tts-langs">{planLangText(plan)}</dd>
            <dt className="text-[var(--color-muted)]">{t("tts.field.voice")}</dt>
            <dd>
              {[plan.voice_de && `${t("tts.lang.de")}: ${voiceShort(plan.voice_de)}`, plan.voice_en && `${t("tts.lang.en")}: ${voiceShort(plan.voice_en)}`]
                .filter(Boolean)
                .join(" · ")}
            </dd>
            <dt className="text-[var(--color-muted)]">{t("tts.field.length")}</dt>
            <dd>
              {t("tts.length", { chars: plan.chars.toLocaleString(), spoken: formatSpoken(plan.est_secs) })}
            </dd>
            {plan.cost_usd != null && (
              <>
                <dt className="text-[var(--color-muted)]">{t("tts.field.cost")}</dt>
                <dd data-testid="tts-cost">{t("tts.cost", { cost: formatCost(plan.cost_usd) })}</dd>
              </>
            )}
          </dl>

          {plan.too_long && <div className="text-red-500">{t("tts.err.too_long")}</div>}

          {cloud && (
            <div className="rounded-md bg-[color-mix(in_srgb,var(--color-accent)_10%,transparent)] px-2 py-1.5 text-[11px]" data-testid="tts-privacy">
              {t("tts.privacy")}
            </div>
          )}

          {plan.missing_quality.length > 0 && (
            <div className="flex items-start gap-2 rounded-md border border-[var(--color-border)] px-2 py-1.5 text-[11px]">
              <span className="flex-1">{t("tts.voices_hint", { langs: langLabels(plan.missing_quality) })}</span>
              <button
                type="button"
                className="md3-press shrink-0 rounded border border-[var(--color-border)] px-2 py-0.5 hover:bg-[var(--color-surface)]"
                onClick={() => void ttsOpenVoiceSettings()}
              >
                {t("tts.voices_button")}
              </button>
            </div>
          )}

          <div className="flex flex-wrap gap-2">
            <button
              type="button"
              data-testid="tts-play"
              disabled={disabled}
              className="md3-press flex items-center gap-1.5 rounded-md bg-[var(--color-accent)] px-3 py-1.5 text-[var(--color-accent-fg)] disabled:opacity-50"
              onClick={toggle}
            >
              {state === "rendering" ? (
                <Loader2 size={13} className="animate-spin" />
              ) : state === "playing" ? (
                <Square size={13} />
              ) : (
                <Play size={13} />
              )}
              {state === "rendering" ? t("tts.rendering") : state === "playing" ? t("tts.stop") : t("tts.play")}
            </button>
            {(plan.format === "mp3" ? (["mp3", "m4a"] as const) : (["m4a", "mp3"] as const)).map((f) => {
              const off = disabled || (f === "mp3" && !plan.mp3_available);
              return (
                <button
                  key={f}
                  type="button"
                  data-testid={`tts-save-${f}`}
                  disabled={off || saving !== null}
                  title={f === "mp3" && !plan.mp3_available ? t("tts.mp3_needs_ffmpeg") : undefined}
                  className="md3-press flex items-center gap-1.5 rounded-md border border-[var(--color-border)] px-3 py-1.5 hover:bg-[var(--color-surface)] disabled:opacity-50"
                  onClick={() => save(f)}
                >
                  {saving === f ? <Loader2 size={13} className="animate-spin" /> : <Download size={13} />}
                  {f === "m4a" ? t("tts.save_m4a") : t("tts.save_mp3")}
                </button>
              );
            })}
          </div>
          {!plan.mp3_available && <div className="text-[11px] text-[var(--color-muted)]">{t("tts.mp3_needs_ffmpeg")}</div>}
          <div className="text-[11px] text-[var(--color-muted)]">{t("tts.enter_hint")}</div>
        </>
      )}

      {note && (
        <div className="flex items-start gap-1.5 text-[11px] text-amber-500" data-testid="tts-note">
          <AlertTriangle size={12} className="mt-0.5 shrink-0" />
          {noteText(note)}
        </div>
      )}
      {error && (
        <div className="text-red-500" data-testid="tts-error">
          {error}
        </div>
      )}
      {saved && (
        <div className="break-all text-[11px] text-[var(--color-muted)]" data-testid="tts-saved">
          {t("tts.saved", { path: saved })}
        </div>
      )}
    </div>
  );
}
