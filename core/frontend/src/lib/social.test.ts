import { describe, it, expect } from "vitest";
import {
  cleanSoundcloudUrl,
  detectSocial,
  downloadMode,
  isAudioOnly,
  isZdfheute,
  offersAudio,
  platformLabel,
  type SocialPlatform,
} from "./social";

/** The user's link, exactly as SoundCloud's share sheet copies it. */
const SC =
  "https://soundcloud.com/dbh-music/rawax-s016-1-saktu-carretera-de-las-aguas-ep?si=b2fc7fda264a49cd88e4deef49f1af17&utm_source=clipboard&utm_medium=text&utm_campaign=social_sharing";

describe("SoundCloud", () => {
  it("detects the user's link and drops the share tracking", () => {
    expect(detectSocial(SC)).toEqual({
      platform: "soundcloud",
      url: "https://soundcloud.com/dbh-music/rawax-s016-1-saktu-carretera-de-las-aguas-ep",
    });
  });
  it("detects every host SoundCloud links come from", () => {
    for (const u of [
      "https://www.soundcloud.com/a/b",
      "https://m.soundcloud.com/a/b",
      "https://on.soundcloud.com/AbC123",
      "https://soundcloud.com/a/sets/c",
    ]) {
      expect(detectSocial(u)?.platform, u).toBe("soundcloud");
    }
  });
  it("never matches a lookalike host or a mention in path / query", () => {
    for (const u of [
      "https://soundcloud.com.evil.com/a/b",
      "https://notsoundcloud.com/a/b",
      "https://evil-soundcloud.com/a",
      "https://example.org/soundcloud.com/a/b",
      "https://example.org/?u=https://soundcloud.com/a/b",
      "https://soundcloud.com@example.org/a",
    ]) {
      expect(detectSocial(u), u).toBeNull();
    }
  });
  it("keeps real parameters, drops only tracking", () => {
    expect(cleanSoundcloudUrl("https://soundcloud.com/a/b?in=a/sets/c&si=x&utm_medium=y")).toBe(
      "https://soundcloud.com/a/b?in=a%2Fsets%2Fc",
    );
    expect(cleanSoundcloudUrl("not a url")).toBe("not a url");
  });
  it("is audio-only: never offered as video", () => {
    expect(isAudioOnly("soundcloud")).toBe(true);
    expect(offersAudio("soundcloud")).toBe(true);
    expect(downloadMode("soundcloud", "video")).toBe("audio");
    expect(downloadMode("youtube", "video")).toBe("video");
    expect(downloadMode("youtube", "audio")).toBe("audio");
    // Only YouTube and SoundCloud offer audio; nothing else is audio-only.
    const all: SocialPlatform[] = ["youtube", "instagram", "tiktok", "facebook", "dailymotion", "x", "zdf", "soundcloud"];
    expect(all.filter(offersAudio)).toEqual(["youtube", "soundcloud"]);
    expect(all.filter(isAudioOnly)).toEqual(["soundcloud"]);
  });
  it("is labelled from the registry", () => {
    expect(platformLabel("soundcloud")).toBe("SoundCloud");
  });
});


describe("detectSocial", () => {
  it("classifies each platform", () => {
    expect(detectSocial("https://www.youtube.com/watch?v=x")?.platform).toBe("youtube");
    expect(detectSocial("https://youtu.be/x")?.platform).toBe("youtube");
    expect(detectSocial("https://www.instagram.com/reel/x/")?.platform).toBe("instagram");
    expect(detectSocial("https://www.tiktok.com/@u/video/1")?.platform).toBe("tiktok");
    expect(detectSocial("https://fb.watch/abc/")?.platform).toBe("facebook");
  });
  it("keeps query params (playlist/index) in the URL", () => {
    const t = detectSocial("https://www.youtube.com/watch?v=lA_gqFach1I&list=RDlA_gqFach1I&index=1");
    expect(t?.platform).toBe("youtube");
    expect(t?.url).toBe("https://www.youtube.com/watch?v=lA_gqFach1I&list=RDlA_gqFach1I&index=1");
  });
  it("extracts the URL out of surrounding text", () => {
    const t = detectSocial("watch this https://youtu.be/abc it's great");
    expect(t?.url).toBe("https://youtu.be/abc");
  });
  it("returns null for non-social / non-URL text", () => {
    expect(detectSocial("https://example.com/x")).toBeNull();
    expect(detectSocial("just some text")).toBeNull();
    expect(detectSocial("youtube.com/x")).toBeNull(); // no scheme
  });
  it("classifies real-world URL shapes", () => {
    expect(detectSocial("https://www.youtube.com/shorts/abc")?.platform).toBe("youtube");
    expect(detectSocial("https://m.youtube.com/watch?v=x")?.platform).toBe("youtube");
    expect(detectSocial("https://www.instagram.com/tv/x/")?.platform).toBe("instagram");
    expect(detectSocial("https://vm.tiktok.com/ZMabc/")?.platform).toBe("tiktok");
    expect(detectSocial("https://www.facebook.com/reel/1")?.platform).toBe("facebook");
  });
  it("labels every platform", () => {
    expect(platformLabel("youtube")).toBe("YouTube");
    expect(platformLabel("instagram")).toBe("Instagram");
    expect(platformLabel("tiktok")).toBe("TikTok");
    expect(platformLabel("facebook")).toBe("Facebook");
  });

  it("classifies the FIRST URL in the text (documented contract)", () => {
    // A non-social URL first means no download suggestion, even if a social
    // link follows — the detector inspects only the first match.
    expect(detectSocial("see https://example.com and https://youtu.be/x")).toBeNull();
    const t = detectSocial("https://youtu.be/a then https://www.tiktok.com/@u/video/1");
    expect(t?.platform).toBe("youtube");
    expect(t?.url).toBe("https://youtu.be/a");
  });

  it("terminates the URL at whitespace, quotes and angle brackets", () => {
    expect(detectSocial('<https://youtu.be/abc>')?.url).toBe("https://youtu.be/abc");
    expect(detectSocial('link: "https://youtu.be/abc" ok')?.url).toBe("https://youtu.be/abc");
    expect(detectSocial("'https://www.tiktok.com/@u/video/1'")?.url).toBe(
      "https://www.tiktok.com/@u/video/1",
    );
    expect(detectSocial("https://youtu.be/abc\nnext line")?.url).toBe("https://youtu.be/abc");
  });

  it("is case-insensitive on scheme + host but preserves the original URL", () => {
    const t = detectSocial("HTTPS://WWW.YOUTUBE.COM/watch?v=AbC");
    expect(t?.platform).toBe("youtube");
    expect(t?.url).toBe("HTTPS://WWW.YOUTUBE.COM/watch?v=AbC");
  });

  it("accepts plain http and the fb.com / facebook.com hosts", () => {
    expect(detectSocial("http://youtube.com/watch?v=x")?.platform).toBe("youtube");
    expect(detectSocial("https://fb.com/watch/123")?.platform).toBe("facebook");
    expect(detectSocial("https://www.facebook.com/watch?v=1")?.platform).toBe("facebook");
  });

  it("returns null for empty / scheme-less input", () => {
    expect(detectSocial("")).toBeNull();
    expect(detectSocial("ftp://youtube.com/x")).toBeNull();
    expect(detectSocial("www.youtube.com/watch?v=x")).toBeNull();
  });

  it("finds the URL amid Umlaut text", () => {
    const t = detectSocial("Schau das an: https://youtu.be/xyz — großartig!");
    expect(t?.platform).toBe("youtube");
    expect(t?.url).toBe("https://youtu.be/xyz");
  });
});

describe("dailymotion", () => {
  it("detects the long host, the dai.ly short form and the embed host", () => {
    for (const url of [
      "https://www.dailymotion.com/video/x7xd3st",
      "https://dai.ly/x7xd3st",
      "https://geo.dailymotion.com/player.html?video=x7xd3st",
    ]) {
      expect(detectSocial(url), url).toEqual({ platform: "dailymotion", url });
    }
    expect(platformLabel("dailymotion")).toBe("Dailymotion");
  });

  it("every platform has a label — a new one must not fall through", () => {
    // The list row used to hard-code its label chain, so an unlisted platform
    // was silently announced as "Facebook".
    for (const p of ["youtube", "instagram", "tiktok", "facebook", "dailymotion", "x", "zdf"] as const) {
      expect(platformLabel(p).length, p).toBeGreaterThan(0);
    }
  });
});

describe("X / Twitter", () => {
  it.each([
    "https://x.com/elonmusk/status/2110923689797808453",
    "https://www.x.com/elonmusk/status/2110923689797808453?s=20",
    "https://twitter.com/elonmusk/status/2110923689797808453",
    "https://mobile.twitter.com/elonmusk/status/2110923689797808453",
    "https://x.com/i/status/2110923689797808453",
    "HTTPS://X.COM/elonmusk/status/2110923689797808453",
  ])("offers video for %s without changing the URL", (url) => {
    expect(detectSocial(url)).toEqual({ platform: "x", url });
    expect(platformLabel("x")).toBe("X");
  });

  it.each([
    "https://notx.com/elonmusk/status/1",
    "https://x.com.example.org/elonmusk/status/1",
    "https://example.org/?next=https://x.com/elonmusk/status/1",
    "https://x.com@example.org/elonmusk/status/1",
    "https://example.org/youtube.com/watch?v=1",
    "https://notyoutube.com/watch?v=1",
  ])("does not classify domain text outside a supported hostname: %s", (url) => {
    expect(detectSocial(url)).toBeNull();
  });
});

describe("zdf", () => {
  it("detects the Mediathek and zdfheute articles, not lookalikes", () => {
    for (const url of [
      "https://www.zdfheute.de/wirtschaft/investitionsgipfel-berlin-merz-nvidia-ki-100.html",
      "https://www.zdf.de/nachrichten/heute-journal/x-100.html",
    ]) {
      expect(detectSocial(url), url).toEqual({ platform: "zdf", url });
    }
    expect(platformLabel("zdf")).toBe("ZDF");
    expect(detectSocial("https://notzdf.de/x")).toBeNull();
    expect(detectSocial("https://zdf.de.example.org/x")).toBeNull();
  });
});

describe("isZdfheute", () => {
  it("only zdfheute articles get the page scan", () => {
    expect(isZdfheute("https://www.zdfheute.de/wirtschaft/x-100.html")).toBe(true);
    expect(isZdfheute("https://www.zdf.de/x")).toBe(false);
    expect(isZdfheute("https://zdfheute.de.example.org/x")).toBe(false);
    expect(isZdfheute("not a url")).toBe(false);
  });
});
