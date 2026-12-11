import { useCallback, useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { Music } from "lucide-react";
import { Row, Section } from "./SettingsSection";
import { useT } from "../lib/i18n";
import {
  MUSIC_SETUP_EVENT,
  bytes,
  canStartSetup,
  musicEnvRemove,
  musicErrorText,
  musicSetupStart,
  musicStatus,
  type MusicStatus,
} from "../lib/music";

/** How long the remove button stays armed. */
const ARM_MS = 4000;

/**
 * Settings → Music generation: state, used space, set up / repair and
 * removing the environment (two clicks; the weights stay). Weight removal
 * and the library cap arrive with later stages.
 */
export function MusicSettingsSection() {
  const t = useT();
  const [status, setStatus] = useState<MusicStatus | null>(null);
  const [error, setError] = useState("");
  const [note, setNote] = useState("");
  const [armed, setArmed] = useState(false);
  const armTimer = useRef<number | null>(null);

  const refresh = useCallback(() => {
    musicStatus(true)
      .then(setStatus)
      .catch((e) => setError(musicErrorText(String(e))));
  }, []);

  useEffect(() => {
    refresh();
    const un = listen(MUSIC_SETUP_EVENT, (e) => {
      const state = (e.payload as { state?: string }).state;
      if (state && state !== "running") refresh();
    });
    return () => {
      void un.then((f) => f());
      if (armTimer.current) window.clearTimeout(armTimer.current);
    };
  }, [refresh]);

  if (!status) return error ? <div className="text-[12px] text-red-500">{error}</div> : null;
  if (!status.supported) return null;

  const state = status.setup?.state ?? "missing";
  const stateText = {
    ready: t("music.settings.state_ready"),
    missing: t("music.settings.state_missing"),
    running: t("music.settings.state_running"),
    failed: t("music.settings.state_failed"),
  }[state];

  const setUp = () => {
    setError("");
    setNote("");
    musicSetupStart()
      .then(refresh)
      .catch((e) => setError(musicErrorText(String(e))));
  };

  const remove = () => {
    if (!armed) {
      setArmed(true);
      armTimer.current = window.setTimeout(() => setArmed(false), ARM_MS);
      return;
    }
    setArmed(false);
    musicEnvRemove()
      .then(() => {
        setNote(t("music.settings.removed"));
        refresh();
      })
      .catch((e) => setError(musicErrorText(String(e))));
  };

  return (
    <Section id="music-gen" icon={<Music size={16} className="text-[var(--color-accent)]" />} title={t("music.title")} subtitle={t("music.settings.intro")}>
      <Row label={t("music.settings.state")}>
        <div className="flex flex-wrap items-center gap-3 text-[12px]" data-testid="music-settings-state">
          <span>{stateText}</span>
          <span className="text-[var(--color-muted)]">
            {t("music.settings.env_used")}: {bytes(status.env_bytes)} · {t("music.settings.weights_used")}: {bytes(status.weights_bytes)} · {t("music.settings.library_used")}: {bytes(status.library_bytes)}
          </span>
        </div>
      </Row>
      <div className="flex flex-wrap items-center gap-2 text-[12px]">
        {state !== "ready" && state !== "running" && (
          <button
            type="button"
            className="rounded-md bg-[var(--color-accent)] px-3 py-1 text-[var(--color-accent-fg)] disabled:opacity-50"
            disabled={!canStartSetup(status)}
            onClick={setUp}
          >
            {t("music.settings.repair")}
          </button>
        )}
        {status.env_bytes > 0 && state !== "running" && (
          <button
            type="button"
            className={`rounded-md border px-3 py-1 ${armed ? "border-red-500 text-red-500" : "border-[var(--color-border)]"}`}
            onClick={remove}
            data-testid="music-remove-env"
          >
            {armed ? t("music.settings.remove_env_confirm") : t("music.settings.remove_env")}
          </button>
        )}
      </div>
      {error && <div className="mt-2 text-[12px] text-red-500">{error}</div>}
      {note && <div className="mt-2 text-[12px] text-[var(--color-muted)]">{note}</div>}
    </Section>
  );
}
