import { describe, expect, it } from "vitest";
import { discoRunning, setDiscoRunning } from "./disco-state";

describe("disco-state", () => {
  it("starts stopped", () => {
    expect(discoRunning()).toBe(false);
  });
  it("reports what the engine last set", () => {
    setDiscoRunning(true);
    expect(discoRunning()).toBe(true);
    setDiscoRunning(false);
    expect(discoRunning()).toBe(false);
  });
});
