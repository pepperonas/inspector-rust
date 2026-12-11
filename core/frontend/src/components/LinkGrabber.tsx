import { useEffect, useMemo, useRef, useState } from "react";
import { Check, Download, ListPlus, Loader2, Music, Trash2, X } from "lucide-react";
import { extractSocialLinks, allAudioCapable, downloadMode, isAudioOnly, platformLabel, type SocialTarget } from "../lib/social";
import { runSequential } from "../lib/social-batch";
import { revealPath, setSuppressHide, socialDownload } from "../lib/ipc";
import { MetaRow, ensureMeta, requestMeta } from "./SocialMeta";
import { t, tn, useT } from "../lib/i18n";

type ItemState = "pending" | "running" | "done" | "failed";

interface QueueItem {
  url: string;
  target: SocialTarget;
  state: ItemState;
  note?: string;
}

/**
 * Paste arbitrarily many links, download all of them.
 *
 * Sits under the single-link download + status section. The extraction is
 * deliberately forgiving (`extractSocialLinks` — pure and unit-tested): paste
 * a list, a chat log, an e-mail, and every social link in it is picked out,
 * deduplicated, in order.
 *
 * Three things a batch needs that a single download does not:
 *
 *  * **Sequential, not parallel.** yt-dlp saturates a link on its own, and the
 *    cookies-from-browser retry would have several processes racing for the
 *    same keychain prompt.
 *  * **A failure must not stop the queue.** One dead link in twelve is normal;
 *    it is recorded on its row and the run continues.
 *  * **The popup must stay open.** It hides on focus loss, which would unmount
 *    this component and abandon the run — so the batch pins it
 *    (`setSuppressHide`) and downloads with `reveal: false`, revealing once at
 *    the end instead of raising Finder after every file.
 */
export function LinkGrabber({ seedUrl }: { seedUrl?: string }) {
  useT();
  const [text, setText] = useState("");
  const [queue, setQueue] = useState<QueueItem[] | null>(null);
  const [mode, setMode] = useState<"video" | "audio">("video");
  const [running, setRunning] = useState(false);
  const stopRef = useRef(false);

  const found = useMemo(() => extractSocialLinks(text), [text]);
  // The audio switch only when EVERY link can be audio (YouTube, SoundCloud) —
  // the same promise the single-link bar above makes. A SoundCloud link in a
  // mixed list still downloads as audio (`downloadMode`): it has nothing else.
  const audioOffered = allAudioCapable(found);
  useEffect(() => {
    if (!audioOffered && mode === "audio") setMode("video");
  }, [audioOffered, mode]);

  // ⚠️ Debounced, never per keystroke: each link costs ~4 s of yt-dlp. The
  // loader caches and caps concurrency, but queueing mid-paste would still
  // fetch links the user is still in the middle of typing.
  const foundKey = found.map((f) => f.url).join("\n");
  useEffect(() => {
    if (!foundKey) return;
    const id = setTimeout(() => requestMeta(foundKey.split("\n")), 600);
    return () => clearTimeout(id);
  }, [foundKey]);

  // Releasing the pin on unmount matters more than it looks: without it an
  // interrupted run would leave the popup unable to close.
  useEffect(() => () => void setSuppressHide(false).catch(() => undefined), []);

  const run = async (targets: SocialTarget[]) => {
    if (running || targets.length === 0) return;
    stopRef.current = false;
    setRunning(true);
    void setSuppressHide(true).catch(() => undefined);
    const items: QueueItem[] = targets.map((t) => ({ url: t.url, target: t, state: "pending" }));
    setQueue(items);
    let lastOk: string | null = null;

    for (let i = 0; i < items.length; i++) {
      if (stopRef.current) break;
      setQueue((q) => q && q.map((it, j) => (j === i ? { ...it, state: "running" } : it)));
      try {
        const target = items[i].target;
        // A SoundCloud SET is many tracks: each one into the set's own folder
        // (same rules as the preview's set download). "Track or set?" is only
        // known from the metadata, so wait for it.
        const known = isAudioOnly(target.platform) ? await ensureMeta(items[i].url) : null;
        if (known?.state === "ok" && known.meta.entries.length > 0) {
          const set = known.meta;
          const res = await runSequential(
            set.entries,
            (u) => socialDownload(u, "audio", false, undefined, undefined, set.title),
            (k, st) => {
              if (st !== "running") return;
              const note = t("lg.set_running", { title: set.title, i: k + 1, n: set.entries.length });
              setQueue((q) => q && q.map((it, j) => (j === i ? { ...it, note } : it)));
            },
            () => stopRef.current,
          );
          if (res.lastOk) lastOk = res.lastOk;
          const note = t("lg.set_note", { title: set.title, ok: res.done, n: set.entries.length });
          const state: ItemState = res.done > 0 ? "done" : "failed";
          setQueue((q) => q && q.map((it, j) => (j === i ? { ...it, state, note } : it)));
          continue;
        }
        const out = await socialDownload(items[i].url, downloadMode(target.platform, mode), false);
        lastOk = out;
        const name = out.split(/[/\\]/).pop() || out;
        setQueue((q) => q && q.map((it, j) => (j === i ? { ...it, state: "done", note: name } : it)));
      } catch (e) {
        const msg = String(e);
        const note = msg.includes("no_ytdlp")
          ? t("lg.no_ytdlp")
          : msg.replace(/^Error:\s*/, "");
        setQueue((q) => q && q.map((it, j) => (j === i ? { ...it, state: "failed", note } : it)));
      }
    }

    setRunning(false);
    void setSuppressHide(false).catch(() => undefined);
    if (lastOk) void revealPath(lastOk).catch(() => undefined);
  };

  // Before a run the detected links are shown as the same list — that IS the
  // preview: you see what will be downloaded, with title and thumbnail.
  const rows: QueueItem[] =
    queue ?? found.map((t) => ({ url: t.url, target: t, state: "pending" as const }));
  const failed = queue?.filter((i) => i.state === "failed") ?? [];
  const doneCount = queue?.filter((i) => i.state === "done").length ?? 0;

  return (
    <div className="mt-4 flex flex-col gap-2 border-t border-[var(--color-border)] pt-3">
      <div className="flex items-center gap-2 text-[11px] uppercase tracking-wide text-[var(--color-muted)]">
        <ListPlus size={12} />
        <span>{t("lg.title")}</span>
        {seedUrl && <span className="normal-case tracking-normal">{t("lg.subtitle")}</span>}
      </div>

      <textarea
        value={text}
        onChange={(e) => setText(e.target.value)}
        disabled={running}
        rows={4}
        spellCheck={false}
        placeholder={t("lg.placeholder")}
        className="w-full resize-y rounded-lg border border-[var(--color-border)] bg-[var(--color-surface)] p-2 font-[var(--font-mono)] text-[11px] leading-5 outline-none placeholder:text-[var(--color-muted)] focus:border-[var(--color-accent)] disabled:opacity-50"
      />

      <div className="flex flex-wrap items-center gap-2 text-[11px]">
        <span className="text-[var(--color-muted)]">
          {found.length === 0
            ? t("lg.no_links")
            : tn("lg.links_found", found.length)}
        </span>
        {audioOffered && (
          <div className="flex items-center gap-1">
            {(["video", "audio"] as const).map((m) => (
              <button
                key={m}
                type="button"
                disabled={running}
                onClick={() => setMode(m)}
                className={
                  "rounded-full border px-2 py-0.5 uppercase tracking-wide disabled:opacity-40 " +
                  (mode === m
                    ? "border-[var(--color-accent)] text-[var(--color-accent)]"
                    : "border-[var(--color-border)] text-[var(--color-muted)]")
                }
              >
                {m === "audio" ? <Music size={10} className="inline" /> : <Download size={10} className="inline" />} {m}
              </button>
            ))}
          </div>
        )}
        <div className="ml-auto flex items-center gap-1.5">
          {text && !running && (
            <button
              type="button"
              onClick={() => {
                setText("");
                setQueue(null);
              }}
              title={t("lg.clear")}
              className="rounded-md p-1 text-[var(--color-muted)] hover:text-[var(--color-fg)]"
            >
              <Trash2 size={12} />
            </button>
          )}
          {running ? (
            <button
              type="button"
              onClick={() => {
                stopRef.current = true;
              }}
              className="md3-press rounded border border-[var(--color-border)] px-3 py-1 text-[11px] hover:border-rose-400 hover:text-rose-400"
            >
              <X size={11} className="inline" /> {t("lg.stop_after")}
            </button>
          ) : (
            <button
              type="button"
              disabled={found.length === 0}
              onClick={() => void run(found)}
              className="md3-press rounded bg-[var(--color-accent)] px-3 py-1 text-[11px] font-medium text-[var(--color-accent-fg)] disabled:opacity-40"
            >
              <Download size={11} className="inline" /> {tn("lg.download_n", found.length || 0)}
            </button>
          )}
        </div>
      </div>

      {rows.length > 0 && (
        <>
          {queue && (
            <div className="text-[11px] text-[var(--color-muted)]">
              {t("lg.progress", { done: doneCount, total: queue.length })}{failed.length > 0 && ` · ${t("lg.n_failed", { n: failed.length })}`}
            </div>
          )}
          <ul className="flex max-h-64 flex-col gap-0.5 overflow-y-auto">
            {rows.map((it, i) => (
              <li key={`${it.url}-${i}`} className="flex items-center gap-2 rounded px-1 py-1 text-[11px]">
                {queue ? <StateIcon state={it.state} /> : <span className="w-[12px] shrink-0" />}
                {/* Keep naming the platform: a thumbnail does not reliably tell
                    Instagram from TikTok, and a row that failed has none. */}
                <span className="w-[62px] shrink-0 text-[10px] uppercase tracking-wide text-[var(--color-muted)]">
                  {platformLabel(it.target.platform)}
                </span>
                {/* The finished filename is more use than the title once it is
                    downloaded; before that, the title is what tells them apart. */}
                {it.note ? (
                  <>
                    <span className="w-[40px] shrink-0" />
                    <span className="min-w-0 flex-1 truncate text-[var(--color-muted)]" title={it.url}>
                      {it.note}
                    </span>
                  </>
                ) : (
                  <MetaRow url={it.url} />
                )}
              </li>
            ))}
          </ul>
          {failed.length > 0 && !running && (
            <button
              type="button"
              onClick={() => void run(failed.map((f) => f.target))}
              className="md3-press self-start rounded border border-[var(--color-border)] px-3 py-1 text-[11px] hover:border-[var(--color-accent)]"
            >
              {t("lg.retry", { n: failed.length })}
            </button>
          )}
        </>
      )}
    </div>
  );
}

function StateIcon({ state }: { state: ItemState }) {
  if (state === "done") return <Check size={12} className="shrink-0 text-emerald-400" />;
  if (state === "failed") return <X size={12} className="shrink-0 text-rose-400" />;
  if (state === "running") return <Loader2 size={12} className="shrink-0 animate-spin text-[var(--color-accent)]" />;
  return <span className="h-[12px] w-[12px] shrink-0 rounded-full border border-[var(--color-border)]" />;
}
