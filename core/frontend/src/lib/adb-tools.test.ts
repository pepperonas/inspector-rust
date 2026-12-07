import { describe, expect, it, beforeAll, beforeEach, afterEach } from "vitest";
import {
  adbErrorText,
  adbTarget,
  ADB_SUB_ROWS,
  ADB_VIEWS,
  batteryStatusText,
  clipboardLink,
  installable,
  mirrorSupports,
  rotationLabel,
  simulationActive,
  timeoutLabel,
  validUrl,
  type ControlState,
} from "./adb-tools";
import { setCatalog } from "./i18n";
import en from "../locales/en.json";
import de from "../locales/de.json";

let read: (rel: string) => string;
beforeAll(async () => {
  const { readFileSync } = (await import("node:" + "fs")) as unknown as {
    readFileSync(path: string, encoding: "utf8"): string;
  };
  const cwd = (globalThis as unknown as { process: { cwd(): string } }).process.cwd();
  read = (rel) => readFileSync(`${cwd}/${rel}`, "utf8");
});

describe("adbTarget", () => {
  it("opens views by German and English words and prefixes", () => {
    expect(adbTarget("").view).toBe("device");
    expect(adbTarget("steu").view).toBe("control");
    expect(adbTarget("remote").view).toBe("remote");
    expect(adbTarget("fern").view).toBe("remote");
    expect(adbTarget("apps").view).toBe("apps");
    expect(adbTarget("pair").view).toBe("connect");
    expect(adbTarget("wlan").view).toBe("connect");
    expect(adbTarget("koppeln").view).toBe("connect");
  });
  it("asks for actions only as a request, never runs them itself", () => {
    expect(adbTarget("spiegeln")).toMatchObject({ view: "device", action: "mirror" });
    expect(adbTarget("mirror")).toMatchObject({ action: "mirror" });
    expect(adbTarget("install")).toMatchObject({ view: "apps", action: "install" });
    expect(adbTarget("neustart")).toMatchObject({ action: "reboot" });
  });
  it("a single letter or an unknown word stays on the device view", () => {
    expect(adbTarget("s")).toEqual({ view: "device" });
    expect(adbTarget("xyz")).toEqual({ view: "device" });
  });
  it("every sub-row word resolves to something", () => {
    for (const r of ADB_SUB_ROWS) {
      const tg = adbTarget(r.word);
      expect(tg.word, r.word).toBe(r.word);
    }
  });
  it("five views, in chip order", () => {
    expect(ADB_VIEWS).toEqual(["device", "control", "remote", "apps", "connect"]);
  });
});

describe("links", () => {
  it("validUrl mirrors the Rust check", () => {
    expect(validUrl("https://example.com/a?b=1")).toBe(true);
    expect(validUrl("market://details?id=x")).toBe(true);
    for (const bad of ["", "nope", "https://a b", ":x", "https:"]) expect(validUrl(bad), bad).toBe(false);
  });
  it("only http(s) links from the clipboard are offered", () => {
    expect(clipboardLink(" https://x.test/a ")).toBe("https://x.test/a");
    expect(clipboardLink("ftp://x")).toBeNull();
    expect(clipboardLink("just text")).toBeNull();
    expect(clipboardLink(null)).toBeNull();
  });
});

describe("install", () => {
  it("accepts APKs, bundles, folders and several APKs", () => {
    expect(installable(["/a/x.apk"])).toBe(true);
    expect(installable(["/a/x.APKM"])).toBe(true);
    expect(installable(["/a/folder"])).toBe(true);
    expect(installable(["/a/base.apk", "/a/split.apk"])).toBe(true);
    expect(installable(["/a/x.zip"])).toBe(false);
    expect(installable(["/a/x.apk", "/a/notes.txt"])).toBe(false);
    expect(installable([])).toBe(false);
  });
});

describe("texts", () => {
  beforeEach(() => setCatalog("de", de));
  afterEach(() => setCatalog("en", en));
  it("translates install codes and sentinels, keeps unknown codes visible", () => {
    expect(adbErrorText("adb.install.failed:INSTALL_FAILED_VERSION_DOWNGRADE")).toContain("neuere Version");
    expect(adbErrorText("adb.install.failed:INSTALL_FAILED_WEIRD")).toContain("INSTALL_FAILED_WEIRD");
    expect(adbErrorText("adb.mirror.not_installed")).toContain("scrcpy");
    expect(adbErrorText("plain error")).toBe("plain error");
  });
  it("battery codes, rotation and timeouts", () => {
    expect(batteryStatusText("charging")).toBe("lädt");
    expect(batteryStatusText("9")).toBe("9");
    expect(rotationLabel(0)).toBe("auto");
    expect(rotationLabel(2)).toBe("90°");
    expect(timeoutLabel(30_000)).toBe("30 s");
    expect(timeoutLabel(600_000)).toBe("10 min");
  });
});

describe("mirror", () => {
  it("gates options by scrcpy version like the Rust side", () => {
    expect(mirrorSupports("3.3", "app")).toBe(true);
    expect(mirrorSupports("2.7", "app")).toBe(false);
    expect(mirrorSupports("2.4", "hid")).toBe(true);
    expect(mirrorSupports("2.1", "camera")).toBe(false);
    expect(mirrorSupports(null, "app")).toBe(false);
  });
});

describe("simulation banner", () => {
  const base = { battery_simulated: false, idle_state: "ACTIVE" } as ControlState;
  it("shows for battery, doze or demo", () => {
    expect(simulationActive(base, false)).toBe(false);
    expect(simulationActive({ ...base, battery_simulated: true }, false)).toBe(true);
    expect(simulationActive({ ...base, idle_state: "IDLE" }, false)).toBe(true);
    expect(simulationActive(base, true)).toBe(true);
    expect(simulationActive(null, false)).toBe(false);
  });
});

describe("contract with Rust", () => {
  it("every control the views send exists in control.rs", () => {
    const rust = read("../rust-lib/src/adb/control.rs");
    const views = ["AdbControlView.tsx", "AdbRemoteView.tsx"].map((f) => read(`src/components/adb/${f}`));
    const names = new Set<string>();
    for (const v of views) {
      for (const m of v.matchAll(/(?:set|adbSet\(serial,)\s*\(?\s*"([a-z_]+)"/g)) names.add(m[1]);
      for (const m of v.matchAll(/\["(volume_[a-z]+)", "volume_/g)) names.add(m[1]);
    }
    expect(names.size).toBeGreaterThan(20);
    for (const n of names) expect(rust, n).toContain(`"${n}" =>`);
  });
  it("app actions the views send exist in apps.rs / adb.rs", () => {
    const apps = read("../rust-lib/src/adb/apps.rs");
    for (const a of ["info", "restrict_bg", "allow_bg", "uninstall_keep"]) expect(apps).toContain(`"${a}" =>`);
  });
});
