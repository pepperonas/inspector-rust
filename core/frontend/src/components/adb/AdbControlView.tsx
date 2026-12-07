/** `adb` → Steuern: every switch shows what the phone reports after a change. */
import { useEffect, useRef, useState } from "react";
import { Bluetooth, BellOff, Lock, Moon, Plane, Radio, RotateCcw, Sun, Volume2, Wifi } from "lucide-react";
import {
  adbControls,
  adbControlSet,
  adbErrorText,
  ANIMATION_SCALES,
  FONT_SCALES,
  ROTATIONS,
  rotationLabel,
  simulationActive,
  TIMEOUTS_MS,
  timeoutLabel,
  type ControlState,
} from "../../lib/adb-tools";
import { t, useT } from "../../lib/i18n";
import { Btn, Card, Chips, Group, Switch } from "./ui";

export function AdbControlView({ serial, onFlash }: { serial: string; onFlash: (m: string) => void }) {
  useT();
  const [s, setS] = useState<ControlState | null>(null);
  const [busy, setBusy] = useState<string | null>(null);
  const [demo, setDemo] = useState(false);
  const alive = useRef(true);

  useEffect(() => {
    alive.current = true;
    adbControls(serial)
      .then((st) => alive.current && setS(st))
      .catch((e) => onFlash(adbErrorText(e)));
    return () => {
      alive.current = false;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [serial]);

  const set = (what: string, value: number) => {
    setBusy(what);
    adbControlSet(serial, what, value)
      .then((st) => alive.current && setS(st))
      .catch((e) => onFlash(adbErrorText(e)))
      .finally(() => alive.current && setBusy(null));
  };

  // Sliders send after a short pause, not per pixel.
  const timer = useRef<number | undefined>(undefined);
  const slide = (what: string, key: keyof ControlState) => (v: number) => {
    setS((cur) => (cur ? { ...cur, [key]: v } : cur));
    window.clearTimeout(timer.current);
    timer.current = window.setTimeout(() => set(what, v), 250);
  };

  if (!s) return <p className="text-[12px] text-[var(--color-muted)]">{t("adb.reading_device")}</p>;
  const simulating = simulationActive(s, demo);

  return (
    <>
      {simulating && (
        <Card className="flex items-center justify-between gap-2 border-amber-500/60">
          <span className="text-[11px] text-amber-500">{t("adb.ctl.simulation_active")}</span>
          <Btn
            icon={<RotateCcw size={11} />}
            label={t("adb.ctl.reset_all")}
            onClick={() => {
              setDemo(false);
              set("simulation_reset", 0);
            }}
          />
        </Card>
      )}

      <Group id="radio" title={t("adb.ctl.connections")} defaultOpen>
        <div className="grid grid-cols-2 gap-1.5">
          <Switch icon={<Wifi size={12} />} label="WLAN" value={s.wifi} busy={busy === "wifi"} onChange={(v) => set("wifi", v ? 1 : 0)} />
          <Switch icon={<Bluetooth size={12} />} label={t("adb.bluetooth")} value={s.bluetooth} busy={busy === "bluetooth"} onChange={(v) => set("bluetooth", v ? 1 : 0)} />
          <Switch icon={<Radio size={12} />} label={t("adb.ctl.mobile_data")} value={s.data} busy={busy === "data"} onChange={(v) => set("data", v ? 1 : 0)} />
          <Switch icon={<Plane size={12} />} label={t("adb.airplane_mode")} value={s.airplane} busy={busy === "airplane"} onChange={(v) => set("airplane", v ? 1 : 0)} />
          <Switch icon={<BellOff size={12} />} label={t("adb.do_not_disturb")} value={s.dnd} busy={busy === "dnd"} onChange={(v) => set("dnd", v ? 1 : 0)} />
        </div>
      </Group>

      <Group id="screen" title={t("adb.ctl.screen")} defaultOpen>
        <div className="flex items-center gap-2 text-[11px]">
          <Sun size={12} className="shrink-0 text-[var(--color-muted)]" />
          <input
            type="range"
            min={0}
            max={255}
            value={s.brightness ?? 0}
            onChange={(e) => slide("brightness", "brightness")(Number(e.target.value))}
            className="w-full accent-[var(--color-accent)]"
            aria-label={t("adb.brightness")}
          />
          <span className="w-8 text-right tabular-nums">{s.brightness ?? "—"}</span>
        </div>
        <div className="grid grid-cols-2 gap-1.5">
          <Switch label={t("adb.ctl.auto_brightness")} value={s.auto_brightness} onChange={(v) => set("auto_brightness", v ? 1 : 0)} />
          <Switch icon={<Moon size={12} />} label={t("adb.ctl.dark")} value={s.dark} onChange={(v) => set("dark", v ? 1 : 0)} />
          <Switch label={t("adb.ctl.stay_awake")} hint={t("adb.ctl.stay_awake_hint")} value={s.stay_awake} onChange={(v) => set("stay_awake", v ? 1 : 0)} />
        </div>
        <Chips label={t("adb.ctl.timeout")} options={TIMEOUTS_MS} value={s.timeout_ms} onPick={(v) => set("timeout", v)} render={timeoutLabel} />
        <Chips label={t("adb.ctl.rotation")} options={ROTATIONS} value={s.rotation} onPick={(v) => set("rotation", v)} render={rotationLabel} />
        <Chips label={t("adb.ctl.font")} options={FONT_SCALES} value={s.font_scale} onPick={(v) => set("font_scale", v)} render={(v) => `${v} %`} />
        <div className="flex flex-wrap gap-1.5">
          <Btn icon={<Sun size={12} />} label={t("adb.wake")} onClick={() => set("screen_wake", 0)} />
          <Btn icon={<Moon size={12} />} label={t("adb.screen_off")} onClick={() => set("screen_sleep", 0)} />
          <Btn icon={<Lock size={12} />} label={t("adb.lock")} onClick={() => set("screen_lock", 0)} />
        </div>
      </Group>

      <Group id="sound" title={t("adb.ctl.sound")}>
        {(
          [
            ["volume_media", "volume_media", "adb.ctl.vol_media"],
            ["volume_ring", "volume_ring", "adb.ctl.vol_ring"],
            ["volume_alarm", "volume_alarm", "adb.ctl.vol_alarm"],
          ] as const
        ).map(([what, key, label]) => (
          <div key={what} className="flex items-center gap-2 text-[11px]">
            <Volume2 size={12} className="shrink-0 text-[var(--color-muted)]" />
            <span className="w-16 shrink-0 text-[var(--color-muted)]">{t(label)}</span>
            <input
              type="range"
              min={0}
              max={15}
              value={s[key] ?? 0}
              onChange={(e) => slide(what, key)(Number(e.target.value))}
              className="w-full accent-[var(--color-accent)]"
              aria-label={t(label)}
            />
            <span className="w-6 text-right tabular-nums">{s[key] ?? "—"}</span>
          </div>
        ))}
      </Group>

      <Group id="dev" title={t("adb.ctl.developer")}>
        <div className="grid grid-cols-2 gap-1.5">
          <Switch label={t("adb.ctl.layout_bounds")} value={s.layout_bounds} onChange={(v) => set("layout_bounds", v ? 1 : 0)} />
          <Switch label={t("adb.ctl.overdraw")} value={s.overdraw} onChange={(v) => set("overdraw", v ? 1 : 0)} />
          <Switch label={t("adb.ctl.show_touches")} value={s.show_touches} onChange={(v) => set("show_touches", v ? 1 : 0)} />
          <Switch label={t("adb.ctl.pointer_location")} value={s.pointer_location} onChange={(v) => set("pointer_location", v ? 1 : 0)} />
          <Switch
            label={t("adb.ctl.demo")}
            hint={t("adb.ctl.demo_hint")}
            value={demo}
            onChange={(v) => {
              setDemo(v);
              set("demo", v ? 1 : 0);
            }}
          />
        </div>
        <Chips
          label={t("adb.ctl.animations")}
          options={ANIMATION_SCALES}
          value={s.animations}
          onPick={(v) => set("animations", v)}
          render={(v) => (v === 0 ? t("adb.off") : `${v / 100}×`)}
        />
      </Group>

      <Group id="sim" title={t("adb.ctl.simulation")}>
        <p className="text-[10px] leading-snug text-[var(--color-muted)]">{t("adb.ctl.simulation_explain")}</p>
        <Chips
          label={t("adb.ctl.battery_level")}
          options={[5, 15, 50, 100]}
          value={null}
          onPick={(v) => set("battery_level", v)}
          render={(v) => `${v} %`}
        />
        <div className="flex flex-wrap gap-1.5">
          <Btn label={t("adb.ctl.unplug")} onClick={() => set("battery_unplug", 0)} />
          <Btn label={t("adb.ctl.charging")} onClick={() => set("battery_charging", 1)} />
          <Btn label={t("adb.ctl.doze")} onClick={() => set("doze", s.idle_state === "IDLE" ? 0 : 1)} />
          <Btn icon={<RotateCcw size={11} />} label={t("adb.ctl.reset_all")} onClick={() => set("simulation_reset", 0)} />
        </div>
        {s.idle_state && <p className="text-[10px] text-[var(--color-muted)]">{t("adb.ctl.doze_state", { state: s.idle_state })}</p>}
      </Group>
    </>
  );
}
