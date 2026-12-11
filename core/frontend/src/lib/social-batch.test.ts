import { describe, it, expect } from "vitest";
import { runSequential, setCounts, trackSlug, isSet, fileName, cleanError } from "./social-batch";

describe("runSequential", () => {
  it("keeps going after a failure and reports every index", async () => {
    const log: string[] = [];
    const res = await runSequential(
      ["a", "bad", "c", "bad2", "e"],
      async (x) => {
        log.push(x);
        if (x.startsWith("bad")) throw new Error(`no ${x}`);
        return `/d/Set/${x}.m4a`;
      },
      () => undefined,
    );
    // Every track was attempted, in order — a failure does not end the set.
    expect(log).toEqual(["a", "bad", "c", "bad2", "e"]);
    expect(res.done).toBe(3);
    expect(res.failed).toEqual([1, 3]);
    expect(res.lastOk).toBe("/d/Set/e.m4a");
    expect(res.stopped).toBe(false);
  });

  it("runs one at a time, never in parallel", async () => {
    let running = 0;
    let peak = 0;
    await runSequential(
      [1, 2, 3],
      async () => {
        running += 1;
        peak = Math.max(peak, running);
        await new Promise((r) => setTimeout(r, 5));
        running -= 1;
        return "/x";
      },
      () => undefined,
    );
    expect(peak).toBe(1);
  });

  it("reports running → done/failed per item with the file name or the error", async () => {
    const states: string[] = [];
    await runSequential(
      ["ok", "no"],
      async (x) => {
        if (x === "no") throw new Error("download failed: gone");
        return "/d/S/ok.m4a";
      },
      (i, s, note) => states.push(`${i}:${s}${note ? `:${note}` : ""}`),
    );
    expect(states).toEqual(["0:running", "0:done:ok.m4a", "1:running", "1:failed:download failed: gone"]);
  });

  it("stops only between items when asked", async () => {
    let stop = false;
    const seen: number[] = [];
    const res = await runSequential(
      [0, 1, 2],
      async (x) => {
        seen.push(x);
        stop = true;
        return "/x";
      },
      () => undefined,
      () => stop,
    );
    expect(seen).toEqual([0]);
    expect(res.stopped).toBe(true);
  });
});

describe("set helpers", () => {
  it("counts listed vs. total tracks and flags a bounded listing", () => {
    expect(setCounts({ track_count: 8, entries: ["a", "b"] })).toEqual({ total: 8, listed: 2, truncated: true });
    expect(setCounts({ track_count: null, entries: ["a"] })).toEqual({ total: 1, listed: 1, truncated: false });
    expect(setCounts({ track_count: 1, entries: ["a", "b"] }).total).toBe(2);
  });
  it("names a track from its URL until it is downloaded", () => {
    expect(trackSlug("https://soundcloud.com/dbh-music/ablk005-fletcher-blurred-lines")).toBe(
      "ablk005 fletcher blurred lines",
    );
    expect(trackSlug("nope")).toBe("nope");
  });
  it("knows a set from a single track", () => {
    expect(isSet({ entries: ["a"] })).toBe(true);
    expect(isSet({ entries: [] })).toBe(false);
    expect(isSet(null)).toBe(false);
  });
  it("tidies paths and errors", () => {
    expect(fileName("/a/b/x.m4a")).toBe("x.m4a");
    expect(cleanError("Error: download failed: x")).toBe("download failed: x");
  });
});
