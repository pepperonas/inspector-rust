/** `adb` → Koppeln: wireless pairing (QR/code) + the older tcpip way + disconnect. */
import { useState } from "react";
import { adbWifiConnect, adbWifiDisconnect, adbWifiTcpip } from "../../lib/ipc";
import { deviceLabel } from "../../lib/adb";
import { adbErrorText } from "../../lib/adb-tools";
import type { AdbOverview } from "../../lib/adb-pair";
import { t, useT } from "../../lib/i18n";
import { AdbPairView } from "../AdbPairView";
import { Btn, Card, inputCls } from "./ui";

export function AdbConnectView({ status, onPaired, onFlash, onChanged }: {
  status: AdbOverview;
  onPaired: (serial: string) => void;
  onFlash: (m: string) => void;
  onChanged: () => void;
}) {
  useT();
  const [ip, setIp] = useState("");
  const [more, setMore] = useState(false);
  const usb = status.devices.filter((d) => !d.wifi && d.state === "device");
  const wifi = status.devices.filter((d) => d.wifi);

  return (
    <>
      <AdbPairView onPaired={onPaired} />

      {wifi.map((d) => (
        <Card key={d.serial} className="flex items-center justify-between text-[11px]">
          <span className="min-w-0 truncate">
            {deviceLabel(d)} <span className="text-[var(--color-muted)]">· {d.serial}</span>
          </span>
          <Btn
            label={t("adb.disconnect")}
            onClick={() =>
              adbWifiDisconnect(d.serial)
                .then(() => {
                  onFlash(t("adb.disconnected"));
                  onChanged();
                })
                .catch((e) => onFlash(adbErrorText(e)))
            }
          />
        </Card>
      ))}

      <button
        type="button"
        aria-expanded={more}
        onClick={() => setMore((m) => !m)}
        className="self-start text-[11px] text-[var(--color-muted)] hover:text-[var(--color-fg)]"
      >
        {more ? "▾" : "▸"} {t("adb.connect.other_ways")}
      </button>

      {more && (
        <>
          {usb.map((d) => (
            <Card key={d.serial}>
              <p className="text-[11px] font-medium">{deviceLabel(d)} (USB)</p>
              <p className="mt-0.5 text-[10px] leading-snug text-[var(--color-muted)]">{t("adb.wifi_explain")}</p>
              <div className="mt-1.5">
                <Btn
                  primary
                  label={t("adb.enable_wi_fi_adb")}
                  onClick={() =>
                    adbWifiTcpip(d.serial, 5555)
                      .then(async (deviceIp) => {
                        if (!deviceIp) return onFlash(t("adb.tcp_ip_on_ip_not"));
                        // adbd restarts; give it a beat before connecting.
                        await new Promise((r) => window.setTimeout(r, 1500));
                        const msg = await adbWifiConnect(`${deviceIp}:5555`);
                        onFlash(msg);
                        onChanged();
                      })
                      .catch((e) => onFlash(adbErrorText(e)))
                  }
                />
              </div>
            </Card>
          ))}
          <Card>
            <p className="mb-1.5 text-[11px] font-medium">{t("adb.connect_by_ip")}</p>
            <div className="flex gap-1.5">
              <input
                value={ip}
                onChange={(e) => setIp(e.target.value)}
                onKeyDown={(e) => e.stopPropagation()}
                placeholder="192.168.178.42:5555"
                className={inputCls + " font-[var(--font-mono)]"}
              />
              <Btn
                label={t("adb.connect")}
                disabled={ip.trim().length === 0}
                onClick={() =>
                  adbWifiConnect(ip.trim())
                    .then((msg) => {
                      onFlash(msg);
                      onChanged();
                    })
                    .catch((e) => onFlash(adbErrorText(e)))
                }
              />
            </div>
          </Card>
        </>
      )}
    </>
  );
}
