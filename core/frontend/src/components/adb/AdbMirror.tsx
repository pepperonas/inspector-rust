/** Mirroring card (scrcpy): options, start/stop, install hint. */
import { useEffect, useState } from "react";
import { Copy, Play, Square, X } from "lucide-react";
import {
  adbErrorText,
  adbMirrorInfo,
  adbMirrorStart,
  adbMirrorStop,
  mirrorSupports,
  MIRROR_DEFAULTS,
  type MirrorInfo,
  type MirrorOptions,
} from "../../lib/adb-tools";
import { adbPackages } from "../../lib/ipc";
import { filterPackages } from "../../lib/adb";
import { t, useT } from "../../lib/i18n";
import { Btn, Card, Chips, Switch, inputCls } from "./ui";

const SIZES = [0, 1024, 1600, 1920];
const SOURCES: Array<"screen" | "camera"> = ["screen", "camera"];

export function MirrorCard({ serial, onFlash, onClose }: { serial: string; onFlash: (m: string) => void; onClose: () => void }) {
  useT();
  const [info, setInfo] = useState<MirrorInfo | null>(null);
  const [opt, setOpt] = useState<MirrorOptions>(MIRROR_DEFAULTS);
  const [oneApp, setOneApp] = useState(false);
  const [appQuery, setAppQuery] = useState("");
  const [pkgs, setPkgs] = useState<string[]>([]);

  const reload = () =>
    adbMirrorInfo()
      .then((i) => {
        setInfo(i);
        if (i.options) {
          setOpt(i.options);
          setOneApp(!!i.options.app);
          setAppQuery(i.options.app ?? "");
        }
      })
      .catch((e) => onFlash(adbErrorText(e)));

  useEffect(() => {
    void reload();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  useEffect(() => {
    if (!oneApp || pkgs.length > 0) return;
    adbPackages(serial, false).then(setPkgs).catch(() => undefined);
  }, [oneApp, serial, pkgs.length]);

  if (!info) return null;

  if (!info.installed) {
    return (
      <Card>
        <Header onClose={onClose} />
        <p className="text-[11px] leading-snug text-[var(--color-muted)]">{t("adb.mirror.not_installed")}</p>
        <button
          type="button"
          onClick={() => void navigator.clipboard.writeText("brew install scrcpy")}
          className="mt-2 flex items-center gap-1.5 rounded-md border border-[var(--color-border)] px-2 py-1 font-[var(--font-mono)] text-[11px] hover:text-[var(--color-accent)]"
          title={t("adb.mirror.copy_cmd")}
        >
          brew install scrcpy <Copy size={11} />
        </button>
        <div className="mt-2">
          <Btn label={t("adb.mirror.check_again")} onClick={() => void reload()} />
        </div>
      </Card>
    );
  }

  const v = info.version;
  const set = (p: Partial<MirrorOptions>) => setOpt((o) => ({ ...o, ...p }));
  const matches = oneApp ? filterPackages(pkgs, appQuery).slice(0, 6) : [];
  const appValid = !oneApp || /^[A-Za-z0-9._]+$/.test(appQuery);
  const start = () => {
    const options: MirrorOptions = { ...opt, app: oneApp && opt.source === "screen" ? appQuery : null };
    adbMirrorStart(serial, options)
      .then((rec) => {
        onFlash(rec ? t("adb.mirror.started_rec", { file: rec.split("/").pop() ?? rec }) : t("adb.mirror.started"));
        void reload();
      })
      .catch((e) => onFlash(adbErrorText(e)));
  };

  return (
    <Card>
      <Header onClose={onClose} version={v} />
      <Chips
        label={t("adb.mirror.source")}
        options={SOURCES}
        value={opt.source}
        onPick={(s) => set({ source: s })}
        render={(s) => (s === "screen" ? t("adb.mirror.screen") : t("adb.mirror.camera"))}
      />
      <div className="mt-2 grid grid-cols-2 gap-1.5">
        <Switch label={t("adb.mirror.audio")} value={opt.audio} onChange={(b) => set({ audio: b })} />
        <Switch label={t("adb.mirror.record")} value={opt.record} onChange={(b) => set({ record: b })} />
        {opt.source === "screen" && (
          <>
            <Switch label={t("adb.mirror.screen_off")} value={opt.screen_off} onChange={(b) => set({ screen_off: b })} />
            <Switch label={t("adb.mirror.stay_awake")} value={opt.stay_awake} onChange={(b) => set({ stay_awake: b })} />
            {mirrorSupports(v, "hid") && (
              <Switch label={t("adb.mirror.hid")} hint={t("adb.mirror.hid_hint")} value={opt.hid} onChange={(b) => set({ hid: b })} />
            )}
            {mirrorSupports(v, "app") && (
              <Switch label={t("adb.mirror.one_app")} hint={t("adb.mirror.one_app_hint")} value={oneApp} onChange={setOneApp} />
            )}
          </>
        )}
      </div>
      {oneApp && opt.source === "screen" && (
        <div className="mt-2">
          <input
            value={appQuery}
            onChange={(e) => setAppQuery(e.target.value)}
            onKeyDown={(e) => e.stopPropagation()}
            placeholder={t("adb.mirror.app_placeholder")}
            className={inputCls + " font-[var(--font-mono)]"}
            aria-label={t("adb.mirror.one_app")}
          />
          {matches.length > 0 && !pkgs.includes(appQuery) && (
            <div className="mt-1 flex flex-wrap gap-1">
              {matches.map((p) => (
                <button key={p} type="button" onClick={() => setAppQuery(p)} className="rounded border border-[var(--color-border)] px-1.5 py-0.5 font-[var(--font-mono)] text-[10px] hover:text-[var(--color-accent)]">
                  {p}
                </button>
              ))}
            </div>
          )}
        </div>
      )}
      <div className="mt-2">
        <Chips
          label={t("adb.mirror.size")}
          options={SIZES}
          value={opt.max_size}
          onPick={(s) => set({ max_size: s })}
          render={(s) => (s === 0 ? t("adb.mirror.native") : `${s} px`)}
        />
      </div>
      <div className="mt-3 flex gap-1.5">
        {info.running ? (
          <Btn
            icon={<Square size={12} />}
            label={t("adb.mirror.stop")}
            danger
            onClick={() => void adbMirrorStop().then(reload)}
          />
        ) : (
          <Btn icon={<Play size={12} />} label={t("adb.mirror.start")} primary disabled={!appValid || (oneApp && !appQuery)} onClick={start} />
        )}
      </div>
    </Card>
  );
}

function Header({ onClose, version }: { onClose: () => void; version?: string | null }) {
  return (
    <div className="mb-2 flex items-center justify-between text-[11px] font-medium">
      <span>
        {t("adb.act.mirror")}
        {version ? <span className="ml-1 font-normal text-[var(--color-muted)]">scrcpy {version}</span> : null}
      </span>
      <button type="button" onClick={onClose} aria-label={t("adb.close")} className="text-[var(--color-muted)] hover:text-[var(--color-fg)]">
        <X size={12} />
      </button>
    </div>
  );
}
