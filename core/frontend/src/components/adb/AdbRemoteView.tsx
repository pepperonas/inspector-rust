/** `adb` → Fernbedienung: keys, text, link, tap/swipe. */
import { useEffect, useState } from "react";
import { ExternalLink, PanelTopOpen, Settings2 } from "lucide-react";
import { adbKey, adbSet, adbSwipe, adbTap, adbText } from "../../lib/ipc";
import { DPAD_KEYS, NAV_KEYS, textSendable, validSwipe, validTap } from "../../lib/adb";
import { adbErrorText, adbOpenUrl, clipboardLink, MEDIA_KEYS, validUrl } from "../../lib/adb-tools";
import { t, useT } from "../../lib/i18n";
import { Btn, Card, NumIn, inputCls } from "./ui";

export function AdbRemoteView({ serial, onFlash }: { serial: string; onFlash: (m: string) => void }) {
  useT();
  const key = (code: string) => {
    adbKey(serial, code).catch((e) => onFlash(adbErrorText(e)));
  };
  const [text, setText] = useState("");
  const [url, setUrl] = useState("");
  const [clipUrl, setClipUrl] = useState<string | null>(null);
  const [tapXY, setTapXY] = useState({ x: 540, y: 1200 });
  const [sw, setSw] = useState({ x1: 540, y1: 1600, x2: 540, y2: 600, dur: 300 });

  // A link on the Mac clipboard is offered with one click.
  useEffect(() => {
    let off = false;
    import("@tauri-apps/plugin-clipboard-manager")
      .then(({ readText }) => readText())
      .then((c) => !off && setClipUrl(clipboardLink(c)))
      .catch(() => undefined);
    return () => {
      off = true;
    };
  }, []);

  const openUrl = (u: string) =>
    adbOpenUrl(serial, u)
      .then(() => onFlash(t("adb.remote.link_opened")))
      .catch((e) => onFlash(adbErrorText(e)));

  return (
    <>
      <Card>
        <div className="grid grid-cols-4 gap-1.5">
          {NAV_KEYS.map((k) => (
            <KeyBtn key={k.code} label={k.label} onClick={() => key(k.code)} />
          ))}
        </div>
        <div className="mt-3 flex items-start justify-between gap-3">
          <div className="grid w-36 grid-cols-3 gap-1.5">
            <span />
            <KeyBtn label={DPAD_KEYS.up.label} onClick={() => key(DPAD_KEYS.up.code)} />
            <span />
            <KeyBtn label={DPAD_KEYS.left.label} onClick={() => key(DPAD_KEYS.left.code)} />
            <KeyBtn label={DPAD_KEYS.center.label} onClick={() => key(DPAD_KEYS.center.code)} accent />
            <KeyBtn label={DPAD_KEYS.right.label} onClick={() => key(DPAD_KEYS.right.code)} />
            <span />
            <KeyBtn label={DPAD_KEYS.down.label} onClick={() => key(DPAD_KEYS.down.code)} />
            <KeyBtn label={DPAD_KEYS.enter.label} onClick={() => key(DPAD_KEYS.enter.code)} />
          </div>
          <div className="flex flex-col gap-1.5">
            <div className="flex gap-1">
              {MEDIA_KEYS.map((k) => (
                <KeyBtn key={k.code} label={k.label} title={t(k.title)} onClick={() => key(k.code)} />
              ))}
            </div>
            <Btn
              icon={<PanelTopOpen size={12} />}
              label={t("adb.remote.notifications")}
              onClick={() => adbSet(serial, "notifications", 1).catch((e) => onFlash(adbErrorText(e)))}
            />
            <Btn
              icon={<Settings2 size={12} />}
              label={t("adb.remote.quick_settings")}
              onClick={() => adbSet(serial, "quick_settings", 1).catch((e) => onFlash(adbErrorText(e)))}
            />
          </div>
        </div>
      </Card>

      <Card>
        <p className="mb-1.5 text-[11px] font-medium">{t("adb.send_text")}</p>
        <div className="flex gap-1.5">
          <input
            value={text}
            onChange={(e) => setText(e.target.value)}
            onKeyDown={(e) => {
              e.stopPropagation();
              if (e.key === "Enter" && textSendable(text)) {
                adbText(serial, text).then(() => setText("")).catch((er) => onFlash(adbErrorText(er)));
              }
            }}
            placeholder={t("adb.text_ascii_only")}
            className={inputCls}
          />
          <Btn
            primary
            label={t("adb.send")}
            disabled={!textSendable(text)}
            onClick={() =>
              adbText(serial, text)
                .then(() => {
                  onFlash(t("adb.text_sent"));
                  setText("");
                })
                .catch((e) => onFlash(adbErrorText(e)))
            }
          />
        </div>
        {text.length > 0 && !textSendable(text) && (
          <p className="mt-1 text-[10px] text-amber-500">{t("adb.text_not_ascii")}</p>
        )}
      </Card>

      <Card>
        <p className="mb-1.5 text-[11px] font-medium">{t("adb.remote.open_link")}</p>
        <div className="flex gap-1.5">
          <input
            value={url}
            onChange={(e) => setUrl(e.target.value)}
            onKeyDown={(e) => {
              e.stopPropagation();
              if (e.key === "Enter" && validUrl(url)) void openUrl(url.trim());
            }}
            placeholder="https://…"
            className={inputCls + " font-[var(--font-mono)]"}
          />
          <Btn icon={<ExternalLink size={12} />} label={t("adb.remote.open")} disabled={!validUrl(url)} onClick={() => void openUrl(url.trim())} />
        </div>
        {clipUrl && clipUrl !== url && (
          <button
            type="button"
            onClick={() => void openUrl(clipUrl)}
            className="mt-1.5 block w-full truncate text-left text-[10px] text-[var(--color-accent)] hover:underline"
            title={clipUrl}
          >
            {t("adb.remote.open_clipboard", { url: clipUrl })}
          </button>
        )}
      </Card>

      <Card>
        <p className="mb-1.5 text-[11px] font-medium">{t("adb.remote.tap_swipe")}</p>
        <div className="flex items-center gap-1.5 text-[11px]">
          <NumIn v={tapXY.x} set={(x) => setTapXY((p) => ({ ...p, x }))} label="X" />
          <NumIn v={tapXY.y} set={(y) => setTapXY((p) => ({ ...p, y }))} label="Y" />
          <span className="ml-auto">
            <Btn
              label="Tap"
              disabled={!validTap(tapXY.x, tapXY.y)}
              onClick={() => adbTap(serial, tapXY.x, tapXY.y).catch((e) => onFlash(adbErrorText(e)))}
            />
          </span>
        </div>
        <div className="mt-1.5 flex flex-wrap items-center gap-1.5 text-[11px]">
          <NumIn v={sw.x1} set={(x1) => setSw((p) => ({ ...p, x1 }))} label="X₁" />
          <NumIn v={sw.y1} set={(y1) => setSw((p) => ({ ...p, y1 }))} label="Y₁" />
          <NumIn v={sw.x2} set={(x2) => setSw((p) => ({ ...p, x2 }))} label="X₂" />
          <NumIn v={sw.y2} set={(y2) => setSw((p) => ({ ...p, y2 }))} label="Y₂" />
          <NumIn v={sw.dur} set={(dur) => setSw((p) => ({ ...p, dur }))} label="ms" wide />
          <span className="ml-auto">
            <Btn
              label="Swipe"
              disabled={!validSwipe(sw.x1, sw.y1, sw.x2, sw.y2, sw.dur)}
              onClick={() => adbSwipe(serial, sw.x1, sw.y1, sw.x2, sw.y2, sw.dur).catch((e) => onFlash(adbErrorText(e)))}
            />
          </span>
        </div>
      </Card>
    </>
  );
}

function KeyBtn({ label, onClick, accent, title }: { label: string; onClick: () => void; accent?: boolean; title?: string }) {
  return (
    <button
      type="button"
      onClick={onClick}
      title={title}
      aria-label={title ?? label}
      className={
        "rounded-md border px-1.5 py-1.5 text-[11px] " +
        (accent
          ? "border-[var(--color-accent)] font-medium text-[var(--color-accent)]"
          : "border-[var(--color-border)] hover:text-[var(--color-accent)]")
      }
    >
      {label}
    </button>
  );
}
