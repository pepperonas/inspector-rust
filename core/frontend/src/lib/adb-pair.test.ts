import { beforeAll, describe, expect, it } from "vitest";
import {
  codeValid,
  guidOfSerial,
  normaliseCode,
  offlineRemembered,
  pairErrorText,
  phoneLabel,
  pickSerial,
  targetValid,
  PAIR_ERRORS,
  PHASE_KEYS,
  type RememberedPhone,
} from "./adb-pair";
import type { AdbDevice } from "./ipc";
import en from "../locales/en.json";
import de from "../locales/de.json";

let PAIR_RS = "";
beforeAll(async () => {
  const { readFileSync } = (await import("node:" + "fs")) as unknown as {
    readFileSync(path: string, encoding: "utf8"): string;
  };
  const cwd = (globalThis as unknown as { process: { cwd(): string } }).process.cwd();
  PAIR_RS = readFileSync(`${cwd}/../rust-lib/src/adb/pair.rs`, "utf8");
});

const S24: AdbDevice = {
  serial: "adb-RFCX10L7PVN-plyKTn._adb-tls-connect._tcp",
  state: "device",
  model: "SM S928B",
  wifi: true,
};
const EMU: AdbDevice = { serial: "emulator-5554", state: "device", model: "sdk gphone64 arm64", wifi: false };
const OFF: AdbDevice = { serial: "R5CT000", state: "unauthorized", model: "unknown", wifi: false };
const phone = (guid: string, name = ""): RememberedPhone => ({ guid, model: "SM S928B", name, last_seen_ms: 0 });

describe("pairing input", () => {
  it("accepts six digits, spaces allowed", () => {
    expect(codeValid("250909")).toBe(true);
    expect(codeValid("250 909")).toBe(true);
    expect(normaliseCode(" 250 909 ")).toBe("250909");
    for (const bad of ["25090", "2509099", "25a909", ""]) expect(codeValid(bad)).toBe(false);
  });

  it("target is empty, a port or ip:port", () => {
    for (const ok of ["", "37495", ":37495", "192.168.178.28:37495"]) expect(targetValid(ok)).toBe(true);
    for (const bad of ["0", "70000", "192.168.178.28", "300.1.1.1:5", "a;b", "host:12"]) {
      expect(targetValid(bad)).toBe(false);
    }
  });
});

describe("devices", () => {
  it("finds the mDNS name inside a serial", () => {
    expect(guidOfSerial(S24.serial)).toBe("adb-RFCX10L7PVN-plyKTn");
    expect(guidOfSerial("192.168.1.2:5555")).toBeNull();
  });

  it("names a phone by the user's name, else the model, else the serial", () => {
    expect(phoneLabel(S24, [phone("adb-RFCX10L7PVN-plyKTn", "Martins S24")])).toBe("Martins S24");
    expect(phoneLabel(S24, [])).toBe("SM S928B");
    expect(phoneLabel(OFF, [])).toBe("R5CT000");
  });

  it("lists remembered phones that are not up", () => {
    const list = [phone("adb-RFCX10L7PVN-plyKTn"), phone("adb-OTHER-x")];
    expect(offlineRemembered(list, [S24, EMU]).map((p) => p.guid)).toEqual(["adb-OTHER-x"]);
    expect(offlineRemembered(list, [{ ...S24, state: "offline" }]).length).toBe(2);
  });

  it("keeps the current choice, then the stored one, then the first online device", () => {
    expect(pickSerial([EMU, S24], S24.serial, null)).toBe(S24.serial);
    expect(pickSerial([EMU, S24], "gone", S24.serial)).toBe(S24.serial);
    expect(pickSerial([OFF, EMU], null, null)).toBe(EMU.serial);
    expect(pickSerial([OFF], null, null)).toBe(OFF.serial);
    expect(pickSerial([], "x", "y")).toBeNull();
  });
});

describe("errors and phases", () => {
  it("every Rust sentinel has a text in both languages", () => {
    const sentinels = [...PAIR_RS.matchAll(/pub const ERR_\w+: &str = "([^"]+)"/g)].map((m) => m[1]);
    expect(sentinels.length).toBeGreaterThan(6);
    for (const s of sentinels) {
      const key = PAIR_ERRORS[s];
      expect(key, s).toBeDefined();
      expect((en as Record<string, string>)[key]).toBeTruthy();
      expect((de as Record<string, string>)[key]).toBeTruthy();
    }
    // parse_code_target's error is a sentinel too
    expect(PAIR_RS).toContain('"adb.pair.bad_target"');
    expect(PAIR_ERRORS["adb.pair.bad_target"]).toBeDefined();
  });

  it("every Rust phase has a text", () => {
    const enumBody = PAIR_RS.slice(PAIR_RS.indexOf("pub enum Phase {"));
    const phases = [...enumBody.slice(0, enumBody.indexOf("}")).matchAll(/^\s+(\w+),/gm)].map((m) =>
      m[1].toLowerCase(),
    );
    expect(phases).toEqual(Object.keys(PHASE_KEYS));
  });

  it("passes adb's own text through and maps known ones", () => {
    expect(pairErrorText("adb.pair.wrong_code")).toBe(en["adbpair.err.wrong_code"]);
    expect(pairErrorText("error: protocol fault")).toBe("error: protocol fault");
    expect(pairErrorText(null)).toBe("");
  });
});
