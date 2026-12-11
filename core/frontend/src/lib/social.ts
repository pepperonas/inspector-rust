/**
 * Detect a downloadable social-media URL (YouTube / Instagram / TikTok /
 * Facebook / Dailymotion / X / ZDF / SoundCloud) in a string — a clip's text or the search query. Pure; mirrors the
 * Rust `social_dl::detect_platform`. Used to surface a download suggestion in
 * the preview.
 */

export type SocialPlatform =
  | "youtube"
  | "instagram"
  | "tiktok"
  | "facebook"
  | "dailymotion"
  | "x"
  | "zdf"
  | "soundcloud";

export interface SocialTarget {
  platform: SocialPlatform;
  url: string;
}

const LABELS: Record<SocialPlatform, string> = {
  youtube: "YouTube",
  instagram: "Instagram",
  tiktok: "TikTok",
  facebook: "Facebook",
  dailymotion: "Dailymotion",
  x: "X",
  zdf: "ZDF",
  soundcloud: "SoundCloud",
};

export function platformLabel(p: SocialPlatform): string {
  return LABELS[p];
}

/** Find the first http(s) URL in `text` and classify it; null if not social. */
export function detectSocial(text: string): SocialTarget | null {
  const m = text.match(/https?:\/\/[^\s<>"']+/i);
  if (!m) return null;
  const url = m[0];
  let host: string;
  try {
    host = new URL(url).hostname;
  } catch {
    return null;
  }
  const matchesHost = (domain: string) => host === domain || host.endsWith(`.${domain}`);
  if (matchesHost("youtube.com") || matchesHost("youtu.be")) return { platform: "youtube", url };
  if (matchesHost("instagram.com")) return { platform: "instagram", url };
  if (matchesHost("tiktok.com")) return { platform: "tiktok", url };
  if (matchesHost("facebook.com") || matchesHost("fb.watch") || matchesHost("fb.com"))
    return { platform: "facebook", url };
  // `dai.ly` is Dailymotion's own short form.
  if (matchesHost("dailymotion.com") || matchesHost("dai.ly"))
    return { platform: "dailymotion", url };
  if (matchesHost("x.com") || matchesHost("twitter.com")) return { platform: "x", url };
  // ZDF Mediathek + zdfheute articles with an embedded player.
  if (matchesHost("zdf.de") || matchesHost("zdfheute.de")) return { platform: "zdf", url };
  // www./m. and the `on.soundcloud.com` share links. The share sheet appends
  // `?si=…&utm_…`; it is dropped so the same track is the same URL (cache key).
  if (matchesHost("soundcloud.com")) return { platform: "soundcloud", url: cleanSoundcloudUrl(url) };
  return null;
}

/**
 * Drop SoundCloud's share tracking (`si`, `utm_*`), keep every other
 * parameter. Mirrors Rust `social_dl::clean_url` (which cleans again anyway).
 */
export function cleanSoundcloudUrl(url: string): string {
  let u: URL;
  try {
    u = new URL(url);
  } catch {
    return url;
  }
  const keys = [...u.searchParams.keys()];
  for (const k of keys) if (k === "si" || k.startsWith("utm_")) u.searchParams.delete(k);
  if ([...u.searchParams.keys()].length === 0) u.search = "";
  return u.toString();
}

/** Sites with no video at all — only "Download audio" is offered. */
export function isAudioOnly(p: SocialPlatform): boolean {
  return p === "soundcloud";
}

/** Platforms the UI offers an audio download for. */
export function offersAudio(p: SocialPlatform): boolean {
  return p === "youtube" || isAudioOnly(p);
}

/** What a platform is actually downloaded as, given the chosen mode: an
 *  audio-only site is always audio, everything else follows the choice. */
export function downloadMode(p: SocialPlatform, chosen: "video" | "audio"): "video" | "audio" {
  return isAudioOnly(p) ? "audio" : chosen;
}

/**
 * Every social URL in arbitrary pasted text, in order, deduplicated.
 *
 * The point of the link grabber is that you paste whatever you have — a list,
 * a chat log, an e-mail, half a web page — so this is deliberately forgiving
 * about what surrounds a link, and deliberately strict about where one ends.
 *
 * ⚠️ **Trailing punctuation is the whole difficulty.** Prose puts a period
 * after a link, brackets around it, and a comma between two of them; a URL
 * that keeps them is a 404. Closing brackets are only stripped when they are
 * *unbalanced* — a link may legitimately contain `(` … `)` — which is the
 * same rule linkifiers use, for the same reason.
 */
export function extractSocialLinks(text: string): SocialTarget[] {
  const out: SocialTarget[] = [];
  const seen = new Set<string>();
  for (const m of text.matchAll(/https?:\/\/[^\s<>"'`]+/gi)) {
    const url = trimUrlTail(m[0]);
    if (!url) continue;
    const hit = detectSocial(url);
    // `detectSocial` scans for the FIRST url in its input; here the input is
    // already exactly one, so a hit classifies this link and nothing else.
    // ⚠️ Deduplicate on the CLASSIFIED url: a SoundCloud link shared twice
    // carries two different `?si=` tokens and is still one track.
    if (!hit || seen.has(hit.url)) continue;
    seen.add(hit.url);
    out.push(hit);
  }
  return out;
}

/** Strip sentence punctuation a paste dragged in, leaving balanced brackets. */
function trimUrlTail(raw: string): string {
  let s = raw;
  for (;;) {
    // `s.at(-1)` would need lib ES2022; the tsconfig targets ES2020.
    const last: string | undefined = s[s.length - 1];
    if (!last) return s;
    if (".,;:!?".includes(last)) {
      s = s.slice(0, -1);
      continue;
    }
    const pairs: Record<string, string | undefined> = { ")": "(", "]": "[", "}": "{" };
    const open = pairs[last];
    if (open) {
      const opens = s.split(open).length - 1;
      const closes = s.split(last).length - 1;
      if (closes > opens) {
        s = s.slice(0, -1);
        continue;
      }
    }
    return s;
  }
}

/**
 * True when the audio switch makes sense for a whole batch: every link can be
 * downloaded as audio (YouTube, SoundCloud). A mixed list with a video-only
 * site gets no switch — its SoundCloud links still come back as audio
 * (`downloadMode`), because SoundCloud has nothing else.
 */
export function allAudioCapable(targets: readonly SocialTarget[]): boolean {
  return targets.length > 0 && targets.every((t) => offersAudio(t.platform));
}

/**
 * A zdfheute.de article — the one host whose pages can hold several videos
 * that yt-dlp alone does not list (Rust `social_dl::is_zdfheute`).
 */
export function isZdfheute(url: string): boolean {
  try {
    const h = new URL(url).hostname;
    return h === "zdfheute.de" || h.endsWith(".zdfheute.de");
  } catch {
    return false;
  }
}
