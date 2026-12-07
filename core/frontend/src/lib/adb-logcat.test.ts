import { describe, expect, it } from "vitest";
import {
  appendCapped,
  applyFilter,
  DEFAULT_FILTER,
  nextHit,
  searchHits,
  textMatcher,
  type LogLine,
} from "./adb-logcat";

let seq = 0;
const L = (level: string, tag: string, msg: string, pid = 100): LogLine => ({
  seq: seq++, time: "12-07 10:00:00.000", pid, tid: pid, level, tag, msg,
});

const lines = [
  L("D", "Wifi", "scan done"),
  L("I", "ActivityManager", "Start proc com.x", 200),
  L("E", "AndroidRuntime", "FATAL EXCEPTION: main", 300),
  L("-", "", "\tat com.x.Main.onCreate(Main.java:12)"),
  L("W", "Wifi", "rssi low"),
  L("-", "", "orphan continuation"),
];

describe("applyFilter", () => {
  it("everything by default", () => {
    expect(applyFilter(lines, DEFAULT_FILTER)).toHaveLength(6);
  });
  it("minimum level hides lower ones and their continuations", () => {
    const out = applyFilter(lines, { ...DEFAULT_FILTER, minLevel: "E" });
    expect(out.map((l) => l.msg)).toEqual(["FATAL EXCEPTION: main", "\tat com.x.Main.onCreate(Main.java:12)"]);
  });
  it("a stack trace stays with its exception (crashes only)", () => {
    const out = applyFilter(lines, { ...DEFAULT_FILTER, crashesOnly: true });
    expect(out).toHaveLength(2);
    expect(out[1].level).toBe("-");
  });
  it("tag, pid and text", () => {
    expect(applyFilter(lines, { ...DEFAULT_FILTER, tag: "wifi" }).map((l) => l.msg)).toEqual(["scan done", "rssi low", "orphan continuation"]);
    expect(applyFilter(lines, { ...DEFAULT_FILTER, pids: [200] }).map((l) => l.tag)).toEqual(["ActivityManager"]);
    expect(applyFilter(lines, { ...DEFAULT_FILTER, text: "/rssi|scan/" })).toHaveLength(3);
  });
});

describe("text and search", () => {
  it("plain text is case-insensitive, /…/ is a regex, a broken regex is null", () => {
    expect(textMatcher("FATAL")!("fatal exception")).toBe(true);
    expect(textMatcher("/^scan/")!("scan done")).toBe(true);
    expect(textMatcher("/^scan/")!("a scan")).toBe(false);
    expect(textMatcher("/(/")).toBeNull();
  });
  it("hits and wrapping next/previous", () => {
    const hits = searchHits(lines, "wifi");
    expect(hits).toEqual([0, 4]);
    expect(nextHit(hits, 0, 1)).toBe(4);
    expect(nextHit(hits, 4, 1)).toBe(0);
    expect(nextHit(hits, 0, -1)).toBe(4);
    expect(nextHit([], 0, 1)).toBe(-1);
  });
});

describe("appendCapped", () => {
  it("keeps the newest lines", () => {
    const out = appendCapped(lines.slice(0, 4), lines.slice(4), 5);
    expect(out).toHaveLength(5);
    expect(out[4].msg).toBe("orphan continuation");
    expect(out[0].msg).toBe("Start proc com.x");
  });
});
