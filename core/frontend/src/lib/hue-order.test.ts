import { beforeEach, describe, expect, it, vi } from "vitest";
import {
  applyLampOrder,
  HUE_ORDER_STORAGE_KEY,
  loadLampOrder,
  moveLamp,
  parseLampOrder,
  saveLampOrder,
} from "./hue-order";

describe("hue-order", () => {
  beforeEach(() => {
    window.localStorage.clear();
  });

  describe("parseLampOrder", () => {
    it("returns empty array for null, invalid JSON, or non-arrays", () => {
      expect(parseLampOrder(null)).toEqual([]);
      expect(parseLampOrder("")).toEqual([]);
      expect(parseLampOrder("{not json")).toEqual([]);
      expect(parseLampOrder('{"a":1}')).toEqual([]);
    });

    it("filters non-strings, empty strings, and duplicates", () => {
      expect(parseLampOrder(JSON.stringify(["2", "", 3, null, "1", "2"]))).toEqual(["2", "1"]);
    });
  });

  describe("loadLampOrder / saveLampOrder", () => {
    it("round-trips through localStorage", () => {
      saveLampOrder(["3", "1", "2"]);
      expect(window.localStorage.getItem(HUE_ORDER_STORAGE_KEY)).toBe('["3","1","2"]');
      expect(loadLampOrder()).toEqual(["3", "1", "2"]);
    });

    it("degrades gracefully when localStorage throws", () => {
      const broken = {
        getItem: () => {
          throw new Error("denied");
        },
        setItem: () => {
          throw new Error("denied");
        },
      };
      vi.stubGlobal("localStorage", broken);
      try {
        expect(loadLampOrder()).toEqual([]);
        expect(() => saveLampOrder(["1"])).not.toThrow();
      } finally {
        vi.unstubAllGlobals();
      }
    });
  });

  describe("applyLampOrder", () => {
    const lamps = [
      { id: "1", name: "Küche" },
      { id: "2", name: "Schlaf Decke" },
      { id: "3", name: "Schlaf Tisch L" },
      { id: "4", name: "Schlaf Tisch R" },
    ];

    it("preserves original order when saved order is empty", () => {
      expect(applyLampOrder(lamps, []).map((l) => l.id)).toEqual(["1", "2", "3", "4"]);
    });

    it("orders lamps by saved IDs, appends new lamps, ignores stale IDs", () => {
      const result = applyLampOrder(lamps, ["99", "4", "2"]);
      expect(result.map((l) => l.id)).toEqual(["4", "2", "1", "3"]);
    });

    it("does not mutate the input array", () => {
      const copy = [...lamps];
      applyLampOrder(lamps, ["4", "3", "2", "1"]);
      expect(lamps).toEqual(copy);
    });

    it("deduplicates repeated IDs in saved order using first occurrence", () => {
      const result = applyLampOrder(lamps, ["3", "1", "3", "2"]);
      expect(result.map((l) => l.id)).toEqual(["3", "1", "2", "4"]);
    });
  });

  describe("moveLamp", () => {
    it("moves an item up and down", () => {
      expect(moveLamp(["a", "b", "c", "d"], 2, 0)).toEqual(["c", "a", "b", "d"]);
      expect(moveLamp(["a", "b", "c", "d"], 0, 2)).toEqual(["b", "c", "a", "d"]);
    });

    it("clamps target index to valid bounds", () => {
      expect(moveLamp(["a", "b", "c"], 1, -5)).toEqual(["b", "a", "c"]);
      expect(moveLamp(["a", "b", "c"], 1, 99)).toEqual(["a", "c", "b"]);
    });

    it("is a no-op when fromIndex is out of range or equal to target", () => {
      expect(moveLamp(["a", "b"], 1, 1)).toEqual(["a", "b"]);
      expect(moveLamp(["a", "b"], -1, 0)).toEqual(["a", "b"]);
      expect(moveLamp(["a", "b"], 5, 0)).toEqual(["a", "b"]);
    });

    it("handles empty and single-element arrays without mutating", () => {
      const empty: string[] = [];
      const single = ["only"];
      expect(moveLamp(empty, 0, 0)).toEqual([]);
      expect(moveLamp(single, 0, 1)).toEqual(["only"]);
      expect(moveLamp(single, 0, 1)).not.toBe(single);
    });
  });
});
