import { beforeAll, describe, expect, it } from "vitest";
import { crumbs, FILE_ERRORS, filterEntries, joinPath, linkTarget, parentPath, sizeText, transferShare, type FileEntry } from "./adb-files";
import { adbTarget } from "./adb-target";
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

const E = (name: string, kind = "file"): FileEntry => ({ name, kind, size: 1, modified: "2026-01-01 10:00", perms: "-rw-rw----", target: null });

describe("paths", () => {
  it("join, parent and crumbs", () => {
    expect(joinPath("/", "sdcard")).toBe("/sdcard");
    expect(joinPath("/sdcard", "DCIM")).toBe("/sdcard/DCIM");
    expect(parentPath("/sdcard/DCIM")).toBe("/sdcard");
    expect(parentPath("/sdcard")).toBe("/");
    expect(parentPath("/")).toBe("/");
    expect(crumbs("/sdcard/DCIM").map((c) => c.path)).toEqual(["/", "/sdcard", "/sdcard/DCIM"]);
  });
  it("relative link targets resolve against the folder", () => {
    expect(linkTarget("/", "/system/bin")).toBe("/system/bin");
    expect(linkTarget("/storage/self", "../emulated/0")).toBe("/storage/emulated/0");
  });
});

describe("display", () => {
  it("hidden files only on request, filter by name", () => {
    const list = [E(".nomedia"), E("Camera", "dir"), E("photo.jpg")];
    expect(filterEntries(list, "", false).map((e) => e.name)).toEqual(["Camera", "photo.jpg"]);
    expect(filterEntries(list, "", true)).toHaveLength(3);
    expect(filterEntries(list, "PHO", false).map((e) => e.name)).toEqual(["photo.jpg"]);
  });
  it("sizes and progress", () => {
    expect(sizeText(512)).toBe("512 B");
    expect(sizeText(1536)).toMatch(/^1[.,]5 KB$/);
    expect(sizeText(5 * 1024 ** 3)).toMatch(/^5[.,]0 GB$/);
    const base = { job: 1, kind: "download" as const, phase: "running" as const, item: "x", index: 0, count: 1, error: null, paths: [] };
    expect(transferShare({ ...base, done: 50, total: 200 })).toBe(0.25);
    expect(transferShare({ ...base, done: 50, total: 0 })).toBeNull();
    expect(transferShare({ ...base, done: 300, total: 200 })).toBe(1);
  });
});

describe("contracts", () => {
  it("every Rust file error has a sentence in both languages", () => {
    const rs = read("../rust-lib/src/adb/files.rs");
    const sentinels = [...rs.matchAll(/pub const ERR_\w+: &str = "(adb\.files\.\w+)";/g)].map((m) => m[1]);
    expect(sentinels.length).toBeGreaterThan(5);
    for (const s of sentinels) {
      const key = FILE_ERRORS[s];
      expect(key, s).toBeTruthy();
      expect((en as Record<string, string>)[key], key).toBeTruthy();
      expect((de as Record<string, string>)[key], key).toBeTruthy();
    }
  });
  it("the window knows every tab Rust opens", () => {
    const rs = read("../rust-lib/src/adb/workbench.rs");
    const tabs = /pub const TABS: \[&str; \d+\] = \[([^\]]+)\]/.exec(rs)![1].match(/"(\w+)"/g)!.map((x) => x.slice(1, -1));
    const ts = read("src/components/AndroidWorkbench.tsx");
    for (const tab of tabs) expect(ts, tab).toContain(`id: "${tab}"`);
  });
  it("`adb dateien` opens the files tab", () => {
    expect(adbTarget("dateien").action).toBe("files");
    expect(adbTarget("files").action).toBe("files");
    expect(adbTarget("fern").view).toBe("remote");
  });
});
