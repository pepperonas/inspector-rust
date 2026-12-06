import { describe, expect, it } from "vitest";
import { parseGesturesArg } from "./gestures-arg";

describe("parseGesturesArg", () => {
  it.each([
    ["", "panel"],
    ["   ", "panel"],
    ["on", "on"],
    ["an", "on"],
    ["1", "on"],
    ["ON", "on"],
    ["off", "off"],
    ["aus", "off"],
    ["0", "off"],
    [" Off ", "off"],
    ["calibrate", "calibrate"],
    ["kalibrieren", "calibrate"],
    ["record", "record"],
    ["aufnehmen", "record"],
    ["aufnahme", "record"],
  ])("%j → %s", (arg, want) => {
    expect(parseGesturesArg(arg)).toBe(want);
  });

  it.each(["of", "offf", "toggle", "2", "on off"])("a typo like %j never toggles", (arg) => {
    expect(parseGesturesArg(arg)).toBe("unknown");
  });
});
