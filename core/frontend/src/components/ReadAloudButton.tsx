import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { Loader2, Square, Volume2 } from "lucide-react";
import { t, useT } from "../lib/i18n";
import { TTS_STATE_EVENT, ttsErrorText, ttsPlay, ttsStop, type TtsStateEvent } from "../lib/tts";

/** "Read aloud" under a text clip — same engine as `vorlesen`; a second
 *  click stops. Loaded lazily: the preview is part of the start-up bundle. */
export function ReadAloudButton({ text }: { text: string }) {
  useT();
  const [state, setState] = useState<"idle" | "rendering" | "playing">("idle");
  const [error, setError] = useState("");

  useEffect(() => {
    const un = listen<TtsStateEvent>(TTS_STATE_EVENT, (e) => setState(e.payload.state));
    return () => {
      void un.then((f) => f());
    };
  }, []);

  if (!text.trim()) return null;

  const click = () => {
    setError("");
    if (state !== "idle") {
      void ttsStop();
      setState("idle");
      return;
    }
    setState("rendering");
    ttsPlay(text)
      .then(() => setState("playing"))
      .catch((e) => {
        setState("idle");
        setError(ttsErrorText(String(e)));
      });
  };

  return (
    <div className="mt-2 flex items-center gap-2">
      <button
        type="button"
        data-testid="read-aloud"
        className="md3-press flex items-center gap-1 rounded-md border border-[var(--color-border)] px-2.5 py-1 text-[11px] hover:bg-[var(--color-surface)]"
        title={t("tts.read_aloud_title")}
        onClick={click}
      >
        {state === "rendering" ? (
          <Loader2 size={11} className="animate-spin" />
        ) : state === "playing" ? (
          <Square size={11} />
        ) : (
          <Volume2 size={11} />
        )}
        {state === "playing" ? t("tts.stop") : t("tts.read_aloud")}
      </button>
      {error && <span className="text-[11px] text-red-500">{error}</span>}
    </div>
  );
}
