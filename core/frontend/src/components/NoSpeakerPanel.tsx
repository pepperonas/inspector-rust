import { useCallback, useEffect, useState } from "react";
import { Loader2, MessageSquare, Play, Square, Waves } from "lucide-react";
import {
  nospeakerPlay,
  nospeakerStatus,
  nospeakerStop,
  type NoSpeakerStatus,
} from "../lib/ipc";
import { t, useT } from "../lib/i18n";

type I18nKey = Parameters<typeof t>[0];

interface PresetDef {
  id: "melody" | "vivaldi" | "italia" | "sweep" | "scale" | "beat";
  titleKey: I18nKey;
  descKey: I18nKey;
  duration: string;
}

const PRESETS: readonly PresetDef[] = [
  {
    id: "vivaldi",
    titleKey: "nospeaker.preset.vivaldi",
    descKey: "nospeaker.preset.vivaldi_desc",
    duration: "5.2 s",
  },
  {
    id: "italia",
    titleKey: "nospeaker.preset.italia",
    descKey: "nospeaker.preset.italia_desc",
    duration: "5.5 s",
  },
  {
    id: "melody",
    titleKey: "nospeaker.preset.melody",
    descKey: "nospeaker.preset.melody_desc",
    duration: "3.2 s",
  },
  {
    id: "sweep",
    titleKey: "nospeaker.preset.sweep",
    descKey: "nospeaker.preset.sweep_desc",
    duration: "3.5 s",
  },
  {
    id: "scale",
    titleKey: "nospeaker.preset.scale",
    descKey: "nospeaker.preset.scale_desc",
    duration: "2.8 s",
  },
  {
    id: "beat",
    titleKey: "nospeaker.preset.beat",
    descKey: "nospeaker.preset.beat_desc",
    duration: "4.0 s",
  },
];

export function NoSpeakerPanel({
  focused,
  initialText = "",
  onExit,
}: {
  focused: boolean;
  initialText?: string;
  onExit: () => void;
}) {
  useT();
  const [status, setStatus] = useState<NoSpeakerStatus | null>(null);
  const [sel, setSel] = useState(0);
  const [sayText, setSayText] = useState(initialText);
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState<string | null>(null);

  // Sync incoming search-bar argument (`nospeaker hello`) into the speech field.
  useEffect(() => {
    if (initialText) setSayText(initialText);
  }, [initialText]);

  const refresh = useCallback(async () => {
    const st = await nospeakerStatus().catch(() => null);
    if (st) setStatus(st);
  }, []);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  // Poll live frequency & progress only while actively playing.
  useEffect(() => {
    if (!status?.playing) return;
    const id = window.setInterval(() => {
      void refresh();
    }, 120);
    return () => window.clearInterval(id);
  }, [status?.playing, refresh]);

  const startPreset = useCallback(async (preset: string, text?: string) => {
    setBusy(true);
    setErr(null);
    try {
      const st = await nospeakerPlay(preset, text);
      setStatus(st);
    } catch (e) {
      setErr(String(e));
    } finally {
      setBusy(false);
    }
  }, []);

  const stopNow = useCallback(async () => {
    setErr(null);
    try {
      const st = await nospeakerStop();
      setStatus(st);
    } catch (e) {
      setErr(String(e));
    }
  }, []);

  const togglePrimary = useCallback(() => {
    if (status?.playing) {
      void stopNow();
    } else if (sayText.trim() && status?.preset === "say") {
      void startPreset("say", sayText.trim());
    } else {
      void startPreset(PRESETS[sel].id);
    }
  }, [status?.playing, status?.preset, sayText, sel, startPreset, stopNow]);

  // Keyboard navigation when focused in the right overlay.
  useEffect(() => {
    if (!focused) return;
    const onKey = (e: KeyboardEvent) => {
      const tag = (e.target as HTMLElement | null)?.tagName;
      const inInput = tag === "INPUT" || tag === "TEXTAREA";
      if (e.key === "Escape") {
        e.preventDefault();
        e.stopPropagation();
        if (status?.playing) void stopNow();
        onExit();
        return;
      }
      if (inInput) return;
      switch (e.key) {
        case "ArrowUp":
          e.preventDefault();
          e.stopPropagation();
          setSel((s) => (s - 1 + PRESETS.length) % PRESETS.length);
          break;
        case "ArrowDown":
          e.preventDefault();
          e.stopPropagation();
          setSel((s) => (s + 1) % PRESETS.length);
          break;
        case "Enter":
        case " ":
          e.preventDefault();
          e.stopPropagation();
          togglePrimary();
          break;
      }
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [focused, status?.playing, togglePrimary, stopNow, onExit]);

  const playing = !!status?.playing;
  const unavailable = status !== null && !status.available;

  return (
    <div className="flex h-full flex-col gap-3 overflow-y-auto p-4 text-[var(--color-fg)]">
      <div className="flex items-center justify-between gap-2">
        <div className="flex items-center gap-2 text-[13px] font-medium">
          <Waves size={15} className="text-[var(--color-accent)]" />
          <span>NoSpeaker</span>
          <span className="rounded bg-[var(--color-surface)] px-1.5 py-0.5 text-[10px] font-normal text-[var(--color-muted)]">
            Trackpad
          </span>
        </div>
        <button
          type="button"
          disabled={unavailable || busy}
          onClick={togglePrimary}
          className={
            "md3-press flex items-center gap-1.5 rounded-full px-3 py-1 text-[11px] font-medium disabled:opacity-50 " +
            (playing
              ? "bg-red-500/90 text-white hover:bg-red-500"
              : "bg-[var(--color-accent)] text-[var(--color-accent-fg)]")
          }
        >
          {busy ? (
            <Loader2 size={12} className="animate-spin" />
          ) : playing ? (
            <Square size={11} />
          ) : (
            <Play size={11} />
          )}
          {playing ? t("nospeaker.stop") : t("nospeaker.start")}
        </button>
      </div>

      {unavailable ? (
        <div className="rounded-lg border border-[var(--color-border)] bg-[var(--color-surface)] p-3 text-[12px] text-[var(--color-muted)]">
          {t("nospeaker.unavailable")}
        </div>
      ) : (
        <>
          {/* Live playback bar */}
          <div className="rounded-lg border border-[var(--color-border)] bg-[var(--color-surface)] px-3 py-2">
            <div className="flex items-center justify-between text-[11px]">
              <span className="truncate font-medium">
                {playing
                  ? status?.label ?? t("nospeaker.playing")
                  : t("nospeaker.ready")}
              </span>
              <span className="tabular-nums text-[var(--color-muted)]">
                {playing && status && status.hz > 0
                  ? `${Math.round(status.hz)} Hz`
                  : "100–4000 Hz"}
              </span>
            </div>
            <div className="mt-1.5 h-1.5 w-full overflow-hidden rounded-full bg-[var(--color-border)]">
              <div
                className="h-full rounded-full bg-[var(--color-accent)] transition-[width] duration-100"
                style={{
                  width: `${Math.round((playing ? status?.progress ?? 0 : 0) * 100)}%`,
                }}
              />
            </div>
          </div>

          {/* Preset clips */}
          <div className="flex flex-col gap-1.5">
            {PRESETS.map((p, i) => {
              const isSelected = sel === i;
              const isThisPlaying = playing && status?.preset === p.id;
              return (
                <div
                  key={p.id}
                  onClick={() => setSel(i)}
                  className={
                    "flex items-center justify-between gap-2 rounded-lg border px-3 py-2 transition-colors " +
                    (isThisPlaying || (focused && isSelected)
                      ? "border-[var(--color-accent)] bg-[var(--color-accent)]/10"
                      : "border-[var(--color-border)] hover:bg-[var(--color-surface)]")
                  }
                >
                  <div className="min-w-0">
                    <div className="flex items-center gap-2 text-[12px] font-medium">
                      <span className="truncate">{t(p.titleKey)}</span>
                      <span className="shrink-0 text-[10px] font-normal text-[var(--color-muted)]">
                        {p.duration}
                      </span>
                    </div>
                    <p className="truncate text-[11px] text-[var(--color-muted)]">
                      {t(p.descKey)}
                    </p>
                  </div>
                  <button
                    type="button"
                    disabled={busy}
                    aria-label={isThisPlaying ? t("nospeaker.stop") : t(p.titleKey)}
                    onClick={(e) => {
                      e.stopPropagation();
                      setSel(i);
                      if (isThisPlaying) {
                        void stopNow();
                      } else {
                        void startPreset(p.id);
                      }
                    }}
                    className={
                      "md3-press flex shrink-0 items-center gap-1 rounded-full px-2.5 py-1 text-[11px] font-medium " +
                      (isThisPlaying
                        ? "bg-red-500/90 text-white"
                        : "border border-[var(--color-border)] text-[var(--color-fg)] hover:border-[var(--color-accent)]")
                    }
                  >
                    {isThisPlaying ? <Square size={10} /> : <Play size={10} />}
                    {isThisPlaying ? t("nospeaker.stop") : t("nospeaker.play")}
                  </button>
                </div>
              );
            })}
          </div>

          {/* Trackpad speech input */}
          <form
            onSubmit={(e) => {
              e.preventDefault();
              if (playing && status?.preset === "say") {
                void stopNow();
              } else {
                void startPreset("say", sayText.trim() || undefined);
              }
            }}
            className="rounded-lg border border-[var(--color-border)] bg-[var(--color-surface)] p-2.5"
          >
            <div className="mb-1.5 flex items-center gap-1.5 text-[11px] font-medium">
              <MessageSquare size={12} className="text-[var(--color-accent)]" />
              {t("nospeaker.say_title")}
            </div>
            <div className="flex gap-1.5">
              <input
                value={sayText}
                onChange={(e) => setSayText(e.target.value)}
                placeholder={t("nospeaker.say_placeholder")}
                className="min-w-0 flex-1 rounded border border-[var(--color-border)] bg-[var(--color-bg)] px-2 py-1 text-[12px] outline-none focus:border-[var(--color-accent)]"
              />
              <button
                type="submit"
                disabled={busy}
                className={
                  "md3-press flex shrink-0 items-center gap-1 rounded px-2.5 py-1 text-[11px] font-medium disabled:opacity-50 " +
                  (playing && status?.preset === "say"
                    ? "bg-red-500/90 text-white"
                    : "bg-[var(--color-accent)] text-[var(--color-accent-fg)]")
                }
              >
                {playing && status?.preset === "say" ? (
                  <>
                    <Square size={10} /> {t("nospeaker.stop")}
                  </>
                ) : (
                  <>
                    <Play size={10} /> {t("nospeaker.say_btn")}
                  </>
                )}
              </button>
            </div>
          </form>

          {(err || status?.error) && (
            <p className="text-[11px] text-red-400">{err ?? status?.error}</p>
          )}

          <p className="text-[11px] text-[var(--color-muted)]">{t("nospeaker.tip")}</p>
        </>
      )}
    </div>
  );
}
