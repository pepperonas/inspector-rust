import { describe, expect, it } from "vitest";
import { deviceLabel, filterPackages, kbHuman, textSendable, uptimeHuman, validSwipe, validTap } from "./adb";

describe("adb helpers — edge cases", () => {
  it("kbHuman shows one decimal under 10 and whole numbers above", () => {
    expect(kbHuman(1536)).toBe("1.5 MB");
    expect(kbHuman(20480)).toBe("20 MB");
  });
  it("kbHuman says 0 B for nothing, negatives and NaN", () => {
    expect(kbHuman(0)).toBe("0 B");
    expect(kbHuman(-5)).toBe("0 B");
    expect(kbHuman(Number.NaN)).toBe("0 B");
  });
  it("kbHuman stops at TB", () => {
    expect(kbHuman(1024 ** 4)).toBe("1024 TB");
  });
  it("uptimeHuman shows a dash for nothing and minutes below an hour", () => {
    expect(uptimeHuman(0)).toBe("—");
    expect(uptimeHuman(59)).toBe("0m");
    expect(uptimeHuman(3599)).toBe("59m");
  });
  it("uptimeHuman switches to days at 24 h", () => {
    expect(uptimeHuman(86399)).toBe("23h 59m");
    expect(uptimeHuman(86400)).toBe("1d 0h");
  });
  it("deviceLabel falls back to the serial for an unknown model", () => {
    expect(deviceLabel({ serial: "R5CT", model: "unknown", state: "device", wifi: false })).toBe("R5CT");
  });
  it("tap coordinates must be whole numbers inside 0–9999", () => {
    expect(validTap(0, 9999)).toBe(true);
    expect(validTap(1.5, 3)).toBe(false);
    expect(validTap(-1, 3)).toBe(false);
    expect(validTap(10000, 3)).toBe(false);
  });
  it("swipe duration must be 50–5000 ms", () => {
    expect(validSwipe(0, 0, 10, 10, 50)).toBe(true);
    expect(validSwipe(0, 0, 10, 10, 49)).toBe(false);
    expect(validSwipe(0, 0, 10, 10, 5001)).toBe(false);
  });
  it("textSendable refuses umlauts, emoji and line breaks", () => {
    expect(textSendable("hello world!")).toBe(true);
    expect(textSendable("Grüße")).toBe(false);
    expect(textSendable("a\nb")).toBe(false);
    expect(textSendable("")).toBe(false);
  });
  it("filterPackages ignores case and extra spaces", () => {
    expect(filterPackages(["com.Spotify.music", "org.x"], "  SPOTIFY  ")).toEqual(["com.Spotify.music"]);
  });
});
