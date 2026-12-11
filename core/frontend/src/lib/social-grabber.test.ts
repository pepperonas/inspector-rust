import { describe, it, expect } from "vitest";
import { extractSocialLinks, allAudioCapable } from "./social";

describe("extractSocialLinks", () => {
  it("includes X and legacy Twitter videos in a mixed batch, once each", () => {
    const url = "https://x.com/elonmusk/status/2110923689797808453";
    const legacy = "https://twitter.com/user/status/123";
    const targets = extractSocialLinks(`(${url}), https://youtu.be/aaa ${legacy}. ${url}`);
    expect(targets).toEqual([
      { platform: "x", url },
      { platform: "youtube", url: "https://youtu.be/aaa" },
      { platform: "x", url: legacy },
    ]);
    expect(allAudioCapable(targets)).toBe(false);
  });
  it("picks SoundCloud links out of a paste, tracking stripped, deduplicated", () => {
    const text =
      "neu: https://soundcloud.com/a/b?si=1&utm_source=clipboard, nochmal https://soundcloud.com/a/b?si=2. " +
      "Set: https://soundcloud.com/a/sets/c und https://on.soundcloud.com/XyZ";
    expect(extractSocialLinks(text)).toEqual([
      { platform: "soundcloud", url: "https://soundcloud.com/a/b" },
      { platform: "soundcloud", url: "https://soundcloud.com/a/sets/c" },
      { platform: "soundcloud", url: "https://on.soundcloud.com/XyZ" },
    ]);
  });
  it("finds several links across mixed separators", () => {
    const text = `
      https://youtu.be/aaa
      https://www.tiktok.com/@x/video/1, https://vimeo.com/999
      schau mal: https://www.youtube.com/watch?v=bbb und tschüss
    `;
    expect(extractSocialLinks(text).map((t) => t.url)).toEqual([
      "https://youtu.be/aaa",
      "https://www.tiktok.com/@x/video/1",
      "https://www.youtube.com/watch?v=bbb",
    ]);
  });

  it("drops non-social links", () => {
    expect(extractSocialLinks("https://example.com/a https://vimeo.com/1")).toEqual([]);
  });

  it("deduplicates, keeping the first occurrence order", () => {
    const t = extractSocialLinks("https://youtu.be/a https://youtu.be/b https://youtu.be/a");
    expect(t.map((x) => x.url)).toEqual(["https://youtu.be/a", "https://youtu.be/b"]);
  });

  it("strips sentence punctuation a paste dragged in", () => {
    for (const [raw, want] of [
      ["Guck: https://youtu.be/a.", "https://youtu.be/a"],
      ["https://youtu.be/a, https://youtu.be/b;", "https://youtu.be/a"],
      ["(https://youtu.be/a)", "https://youtu.be/a"],
      ["<https://youtu.be/a>", "https://youtu.be/a"],
      ["https://youtu.be/a?!", "https://youtu.be/a"],
    ] as const) {
      expect(extractSocialLinks(raw)[0]?.url, raw).toBe(want);
    }
  });

  it("keeps a balanced bracket that belongs to the url", () => {
    // Wikipedia-style parentheses appear in real query strings; only an
    // UNBALANCED closer is punctuation.
    const u = "https://www.youtube.com/watch?v=a(b)";
    expect(extractSocialLinks(u)[0]?.url).toBe(u);
  });

  it("classifies each link on its own", () => {
    const t = extractSocialLinks("https://youtu.be/a https://www.instagram.com/p/x/");
    expect(t.map((x) => x.platform)).toEqual(["youtube", "instagram"]);
  });

  it("returns nothing for text without links", () => {
    expect(extractSocialLinks("kein link weit und breit")).toEqual([]);
  });
});

describe("allAudioCapable", () => {
  it("is false for an empty list — nothing to offer audio for", () => {
    expect(allAudioCapable([])).toBe(false);
  });
  it("is true for SoundCloud — audio is all it has", () => {
    expect(
      allAudioCapable(extractSocialLinks("https://youtu.be/a https://soundcloud.com/x/y")),
    ).toBe(true);
  });
  it("is false as soon as one link is video-only", () => {
    expect(allAudioCapable(extractSocialLinks("https://youtu.be/a https://vm.tiktok.com/x"))).toBe(false);
  });
  it("is true when every link is YouTube", () => {
    expect(allAudioCapable(extractSocialLinks("https://youtu.be/a https://youtube.com/watch?v=b"))).toBe(true);
  });
});
