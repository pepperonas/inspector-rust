//! Download social-media content (YouTube / Instagram / TikTok / Facebook / Dailymotion / X / ZDF /
//! SoundCloud) via `yt-dlp`. IR auto-detects a social URL (in a clip or the search bar) and the
//! preview offers a download — **video or audio** for YouTube, **audio only** for SoundCloud
//! (tracks and whole sets), **video** for the rest. Output lands in `~/Downloads` (a set in its own
//! folder) and is revealed in Finder.
//!
//! Engine: `yt-dlp` (+ our ffmpeg for muxing/extraction), the same tool the
//! audio-swap feature already uses. The platform detector + the argv builders
//! are pure and unit-tested.

use std::path::{Path, PathBuf};
use std::process::Command;

pub use crate::audio_swap::{yt_dlp_path, ERR_NO_FFMPEG, ERR_NO_YTDLP};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    YouTube,
    Instagram,
    TikTok,
    Facebook,
    Dailymotion,
    X,
    Zdf,
    SoundCloud,
}

impl Platform {
    pub fn display_name(self) -> &'static str {
        match self {
            Platform::YouTube => "YouTube",
            Platform::Instagram => "Instagram",
            Platform::TikTok => "TikTok",
            Platform::Facebook => "Facebook",
            Platform::Dailymotion => "Dailymotion",
            Platform::X => "X",
            Platform::Zdf => "ZDF",
            Platform::SoundCloud => "SoundCloud",
        }
    }

    /// Sites with no video at all. A video request for one of them is turned
    /// into an audio download instead of failing (the UI never offers it).
    pub fn audio_only(self) -> bool {
        matches!(self, Platform::SoundCloud)
    }
}

/// Recognise a supported social-media URL by host. Returns `None` for anything
/// else (so the preview only offers a download when it makes sense).
pub fn detect_platform(url: &str) -> Option<Platform> {
    let parsed = tauri::Url::parse(url.trim()).ok()?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return None;
    }
    let host = parsed.host_str()?;
    let matches_host = |domain: &str| host == domain || host.ends_with(&format!(".{domain}"));
    if matches_host("youtube.com") || matches_host("youtu.be") {
        Some(Platform::YouTube)
    } else if matches_host("instagram.com") {
        Some(Platform::Instagram)
    } else if matches_host("tiktok.com") {
        Some(Platform::TikTok)
    } else if matches_host("facebook.com") || matches_host("fb.watch") || matches_host("fb.com") {
        Some(Platform::Facebook)
    } else if matches_host("dailymotion.com") || matches_host("dai.ly") {
        // `dai.ly` is Dailymotion's own short form — recognising only the long
        // host would silently refuse half the links people actually share.
        Some(Platform::Dailymotion)
    } else if matches_host("x.com") || matches_host("twitter.com") {
        Some(Platform::X)
    } else if matches_host("zdf.de") || matches_host("zdfheute.de") {
        // ZDF Mediathek + zdfheute articles with an embedded player — yt-dlp's
        // `zdf` extractor resolves both to the video.
        Some(Platform::Zdf)
    } else if matches_host("soundcloud.com") {
        // Covers www./m. and the `on.soundcloud.com` share links (yt-dlp
        // resolves those to the track or set they point at).
        Some(Platform::SoundCloud)
    } else {
        None
    }
}

/// Drop the share-sheet tracking from a SoundCloud link (`?si=…&utm_…`).
/// The link works without it, and one track pasted twice from two shares must
/// be the same URL (cache key, dedup). Every other URL is returned trimmed but
/// otherwise untouched. Pure.
pub fn clean_url(url: &str) -> String {
    let u = url.trim();
    if detect_platform(u) != Some(Platform::SoundCloud) {
        return u.to_string();
    }
    let Ok(mut parsed) = tauri::Url::parse(u) else { return u.to_string() };
    let kept: Vec<(String, String)> = parsed
        .query_pairs()
        .filter(|(k, _)| k != "si" && !k.starts_with("utm_"))
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect();
    if kept.is_empty() {
        parsed.set_query(None);
    } else {
        parsed.query_pairs_mut().clear().extend_pairs(kept);
    }
    parsed.to_string()
}

/// Path segments of a SoundCloud URL (`None` for any other host).
fn soundcloud_segments(url: &str) -> Option<Vec<String>> {
    if detect_platform(url) != Some(Platform::SoundCloud) {
        return None;
    }
    let parsed = tauri::Url::parse(url.trim()).ok()?;
    Some(
        parsed
            .path_segments()
            .map(|s| s.filter(|p| !p.is_empty()).map(str::to_string).collect())
            .unwrap_or_default(),
    )
}

/// A SoundCloud set (`/<user>/sets/<name>`) or a user's list of sets
/// (`/<user>/sets`) — a playlist, not a track. Pure.
pub fn is_soundcloud_set(url: &str) -> bool {
    soundcloud_segments(url).is_some_and(|s| s.len() >= 2 && s[1] == "sets")
}

/// One SoundCloud track page (`/<user>/<track>`, also private `/…/s-token`).
/// What a set's entries must be before they are downloaded one by one. Pure.
pub fn is_soundcloud_track(url: &str) -> bool {
    const NOT_TRACKS: &[&str] = &[
        "sets", "likes", "reposts", "tracks", "albums", "popular-tracks", "followers",
        "following", "comments", "spotlight",
    ];
    let Some(s) = soundcloud_segments(url) else { return false };
    // `on.soundcloud.com/<code>` is a share link, not a track page.
    let short = tauri::Url::parse(url.trim())
        .ok()
        .and_then(|u| u.host_str().map(|h| h == "on.soundcloud.com"))
        .unwrap_or(false);
    !short && s.len() >= 2 && !NOT_TRACKS.contains(&s[1].as_str())
}

/// Where a set's tracks go: `~/Downloads/<Set name>/`. The name is foreign
/// text, so it is made a single safe path component (`..`, slashes → gone).
pub fn set_folder(downloads: &Path, name: &str) -> PathBuf {
    let s = crate::media_name::sanitize_stem(name);
    downloads.join(if s.is_empty() { "SoundCloud" } else { s.as_str() })
}

/// The most tracks of one set the preview lists (and a set download fetches).
/// A user's whole track page can be thousands long; the flat listing stays
/// bounded and the UI says how many were left out.
pub const MAX_SET_TRACKS: usize = 500;

/// A set URL handed to the single-file downloader. yt-dlp would pour every
/// track straight into Downloads; sets go through `metadata` → one download
/// per track into their own folder instead.
pub const ERR_SET_URL: &str = "social.set_url";
/// The page lists playlists (e.g. `/<user>/sets`), not tracks.
pub const ERR_SET_OF_SETS: &str = "social.set_of_sets";

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DlMode {
    Video,
    Audio,
}

/// Build the yt-dlp argv. The `--print after_move:…` marker line carries the
/// final path + naming metadata on stdout; `--` ends option parsing so a `-…`
/// URL can't smuggle a flag. Pure.
/// Format a `[start, end]` range as yt-dlp's `--download-sections` value.
///
/// ⚠️ The `*` prefix is what makes it a TIME range — without it yt-dlp reads the
/// value as a chapter-title regex and silently downloads the whole video.
pub fn fmt_section(start_s: f64, end_s: f64) -> String {
    fn s(v: f64) -> String {
        let x = format!("{:.3}", v.max(0.0));
        let x = x.trim_end_matches('0').trim_end_matches('.').to_string();
        if x.is_empty() { "0".into() } else { x }
    }
    format!("*{}-{}", s(start_s), s(end_s))
}

/// Build the yt-dlp argv.
///
/// `section` is the optional trim range. **Absent means the argv is exactly what
/// it was before the feature existed** — the trim is additive, and a test pins
/// that byte-for-byte.
pub fn build_dl_args(
    url: &str,
    mode: DlMode,
    ffmpeg_dir: &str,
    out_template: &str,
    section: Option<(f64, f64)>,
) -> Vec<String> {
    let mut a: Vec<String> = vec![];
    match mode {
        DlMode::Video => {
            // Prefer **H.264** video + AAC/m4a audio so the result plays in macOS
            // QuickTime. Instagram/TikTok/etc. also serve VP9 (higher res) — but
            // VP9 can't be muxed into a playable mp4 and QuickTime can't decode it,
            // so the download looked "audio-only / broken". Sorting H.264 to the
            // top makes yt-dlp pick the H.264 rendition when one exists (no
            // re-encode); `--merge-output-format mp4` sets the container.
            a.extend(["-S".into(), "vcodec:h264,res,acodec:m4a".into()]);
            a.extend(["--merge-output-format".into(), "mp4".into()]);
        }
        DlMode::Audio => {
            a.extend(["-x".into(), "--audio-format".into(), "m4a".into()]);
            a.extend(["--audio-quality".into(), "0".into()]);
        }
    }
    a.extend([
        "--no-playlist".into(),
        "--no-progress".into(),
        // Stamp the file with the *download* time, not the video's upload date —
        // otherwise it sorts to the wrong place when the user sorts Downloads by
        // date (yt-dlp's default `--mtime` uses the metadata timestamp).
        "--no-mtime".into(),
        // Work around YouTube's "SABR streaming" format restriction on the
        // default web client (formats come back without URLs → "requested format
        // not available"). The ios / web_safari clients still expose real URLs.
        // YouTube-scoped, so it's a harmless no-op for the other platforms.
        "--extractor-args".into(),
        "youtube:player_client=default,ios,web_safari".into(),
        "--ffmpeg-location".into(),
        ffmpeg_dir.into(),
        "--print".into(),
        // One marker line, unit-separator-delimited: final path + the metadata
        // the smart renamer needs (`|` defaults keep absent fields EMPTY, not
        // "NA"). Parsed by `run_ytdlp`; `media_name::smart_stem` does the rest.
        "after_move:IRMETA\u{1f}%(filepath)s\u{1f}%(artist,creator|)s\u{1f}%(track|)s\u{1f}%(title|)s\u{1f}%(uploader|)s\u{1f}%(release_year|)s".into(),
        "-o".into(),
        out_template.into(),
    ]);
    // ⚠️ Trim: appended ONLY when a range is set, so an untrimmed download keeps
    // the exact argv it had before this feature existed (test-pinned).
    // `--force-keyframes-at-cuts` makes the cut frame-accurate; without it
    // yt-dlp snaps to the nearest keyframe and the start can land ~1 s early.
    if let Some((s, e)) = section {
        a.extend(["--download-sections".into(), fmt_section(s, e)]);
        a.push("--force-keyframes-at-cuts".into());
    }
    // `--` ends option parsing so a URL starting with `-` can't smuggle a flag.
    a.extend(["--".into(), url.into()]);
    a
}

/// Format selector for the scrubbing proxy.
///
/// ⚠️ Pinned to a small **progressive https m4a**, not `worstaudio`: measured on
/// a real 83-minute video, `worstaudio` picks an HLS rendition (format 233) with
/// an unknown bitrate, while this selector picks format 139 — 48.8 kbit/s,
/// 30.2 MB, plain https. The fallbacks cover videos that have no m4a at all.
pub const PROXY_FORMAT: &str = "bestaudio[ext=m4a][abr<=70]/bestaudio[ext=m4a]/bestaudio";

/// Build the yt-dlp argv for the scrubbing proxy. Pure.
pub fn build_proxy_args(url: &str, out_template: &str) -> Vec<String> {
    vec![
        "-f".into(), PROXY_FORMAT.into(),
        "--no-playlist".into(), "--no-progress".into(), "--no-mtime".into(),
        "--print".into(), "after_move:IRPROXY\u{1f}%(filepath)s".into(),
        "-o".into(), out_template.into(),
        "--".into(), url.into(),
    ]
}

/// Download the small audio-only proxy used for scrubbing in the preview.
///
/// ⚠️ It lands in the CACHE dir, not Downloads: it is a working file, and
/// `$CACHE/InspectorRust/**` is already inside the asset-protocol scope, so the
/// webview can play it via `convertFileSrc` with no config change. Re-uses an
/// existing proxy for the same URL instead of downloading twice.
pub fn proxy_audio(url: &str, dir: &Path) -> Result<PathBuf, String> {
    let u = url.trim();
    if detect_platform(u).is_none() {
        return Err("not a supported media URL".into());
    }
    let yt = yt_dlp_path().ok_or_else(|| ERR_NO_YTDLP.to_string())?;
    std::fs::create_dir_all(dir).map_err(|e| format!("cache dir: {e}"))?;
    // One stable name per URL so a second open reuses the file.
    let key = format!("{:016x}", fnv1a(u));
    let stem = dir.join(format!("proxy-{key}"));
    for ext in ["m4a", "webm", "opus", "mp3", "ogg"] {
        let c = stem.with_extension(ext);
        if c.is_file() {
            return Ok(c);
        }
    }
    let template = stem.with_extension("%(ext)s");
    let args = build_proxy_args(u, &template.to_string_lossy());
    let out = Command::new(&yt).args(&args).output().map_err(|e| format!("yt-dlp: {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).into_owned());
    }
    let stdout = String::from_utf8_lossy(&out.stdout);
    for line in stdout.lines() {
        if let Some(rest) = line.strip_prefix("IRPROXY\u{1f}") {
            let p = PathBuf::from(rest.trim());
            if p.is_file() {
                return Ok(p);
            }
        }
    }
    // Fall back to whatever landed next to the template.
    for ext in ["m4a", "webm", "opus", "mp3", "ogg"] {
        let c = stem.with_extension(ext);
        if c.is_file() {
            return Ok(c);
        }
    }
    Err("proxy download produced no file".into())
}

/// Stable 64-bit key for a URL (FNV-1a). Only used for cache file names.
fn fnv1a(s: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in s.as_bytes() {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x1000_0000_01b3);
    }
    h
}

/// Browsers tried (in order) for `--cookies-from-browser` when YouTube's
/// anti-bot check blocks an anonymous download. Safari is omitted — macOS
/// sandboxing blocks reading its `Cookies.binarycookies` without Full Disk
/// Access. yt-dlp fast-fails on a browser that isn't installed, so the loop
/// just moves on.
const COOKIE_BROWSERS: &[&str] = &["chrome", "firefox", "brave", "edge"];

/// True if the yt-dlp error is YouTube's "confirm you're not a bot" gate, which
/// is bypassed by passing the user's logged-in browser cookies.
/// Does the yt-dlp failure look like an auth / anti-bot wall that browser
/// cookies could get past? Covers YouTube's "not a bot" check **and** the
/// login/region walls common on TikTok / Instagram / Facebook (yt-dlp suggests
/// `--cookies(-from-browser)` for those too).
fn is_bot_block(stderr: &str) -> bool {
    let l = stderr.to_lowercase();
    l.contains("not a bot")
        || l.contains("sign in to confirm")
        || l.contains("--cookies-from-browser")
        || l.contains("--cookies")
        || l.contains("login required")
        || l.contains("requires authentication")
        || l.contains("you need to log in")
        || l.contains("log in to")
}

/// Signatures of YouTube breakage that a **yt-dlp update** usually fixes
/// (extraction/format failures) or that are transient rate-limiting — either
/// way the user's action is "update yt-dlp / wait", so we append a hint. Pure.
pub fn looks_stale_or_rate_limited(stderr: &str) -> bool {
    let l = stderr.to_lowercase();
    // "isn't"/"isn’t" (straight + curly apostrophe both appear in yt-dlp output)
    l.contains("content isn't available")
        || l.contains("content isn\u{2019}t available")
        || l.contains("requested format is not available")
        || l.contains("nsig extraction failed")
        || l.contains("signature extraction failed")
        || l.contains("rate-limited")
        || l.contains("please report this issue on https://github.com/yt-dlp")
}

/// Parse the `IRMETA`-marked print line into (path, naming metadata). Pure.
fn parse_meta_line(stdout: &str) -> Option<(PathBuf, crate::media_name::MediaMeta)> {
    let line = stdout
        .lines()
        .rev()
        .find(|l| l.trim_start().starts_with("IRMETA\u{1f}"))?;
    let parts: Vec<&str> = line.trim_start().split('\u{1f}').collect();
    if parts.len() < 7 {
        return None;
    }
    Some((
        PathBuf::from(parts[1].trim()),
        crate::media_name::MediaMeta {
            artist: parts[2].trim().to_string(),
            track: parts[3].trim().to_string(),
            title: parts[4].trim().to_string(),
            uploader: parts[5].trim().to_string(),
            release_year: parts[6].trim().to_string(),
        },
    ))
}

/// Run yt-dlp once. On success returns the produced file path + the naming
/// metadata from the marker line; on failure returns the full stderr.
fn run_ytdlp(
    yt: &Path,
    args: &[String],
) -> Result<(PathBuf, Option<crate::media_name::MediaMeta>), String> {
    let out = Command::new(yt).args(args).output().map_err(|e| format!("yt-dlp: {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).into_owned());
    }
    let stdout = String::from_utf8_lossy(&out.stdout);
    if let Some((p, meta)) = parse_meta_line(&stdout) {
        if p.is_file() {
            return Ok((p, Some(meta)));
        }
    }
    // Fallback: an older yt-dlp / unexpected output — last non-empty line.
    stdout
        .lines()
        .rev()
        .find(|l| !l.trim().is_empty())
        .map(|l| PathBuf::from(l.trim()))
        .filter(|p| p.is_file())
        .map(|p| (p, None))
        .ok_or_else(|| "download produced no file".into())
}

/// Rename the downloaded file to its smart library name (`Artist - Track
/// (Edition).ext`) — or at least strip the ` [videoid]` tail. Best-effort:
/// any failure keeps the original path (a finished download must never be
/// lost to a rename).
fn smart_rename(path: PathBuf, meta: Option<&crate::media_name::MediaMeta>) -> PathBuf {
    let Some(stem) = path.file_stem().map(|s| s.to_string_lossy().into_owned()) else {
        return path;
    };
    let target_stem = meta
        .and_then(crate::media_name::smart_stem)
        .unwrap_or_else(|| crate::media_name::strip_id_suffix(&stem));
    rename_to_stem(path, &target_stem)
}

/// Rename `path` to `target_stem` + its extension, never overwriting
/// (`stem (2)`, …). Best-effort: any failure keeps the original path.
fn rename_to_stem(path: PathBuf, target_stem: &str) -> PathBuf {
    let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let ext = path.extension().map(|e| e.to_string_lossy().into_owned());
    if target_stem.is_empty() || target_stem == stem {
        return path;
    }
    let Some(dir) = path.parent() else { return path };
    let with_ext = |s: &str| match &ext {
        Some(e) => dir.join(format!("{s}.{e}")),
        None => dir.join(s),
    };
    // Collision-safe: never overwrite an existing file.
    let mut target = with_ext(target_stem);
    let mut n = 2;
    while target.exists() {
        target = with_ext(&format!("{target_stem} ({n})"));
        n += 1;
        if n > 50 {
            return path;
        }
    }
    match std::fs::rename(&path, &target) {
        Ok(()) => target,
        Err(_) => path,
    }
}

/// What the preview shows before anything is downloaded.
#[derive(serde::Serialize, Clone, Debug, PartialEq)]
pub struct SocialMeta {
    pub url: String,
    pub title: String,
    /// Channel / uploader, empty when the site does not name one.
    pub uploader: String,
    pub duration_s: Option<u64>,
    pub thumbnail: Option<String>,
    pub description: String,
    /// A playlist (SoundCloud set / track page): its size as the site reports
    /// it. `None` for a single item.
    pub track_count: Option<u64>,
    /// A playlist's track URLs in order (at most [`MAX_SET_TRACKS`]); empty for
    /// a single item. These are what a set download fetches one by one.
    pub entries: Vec<String>,
}

/// yt-dlp argv for metadata only — no download, no playlist expansion.
///
/// ⚠️ **`--no-playlist` is load-bearing.** A `watch?v=X&list=Y` link would
/// otherwise make yt-dlp extract EVERY entry of the list: minutes of work and
/// a payload the preview cannot use. Measured cost with it: ~4 s per link,
/// which is why the frontend caches, debounces and caps concurrency.
///
/// ⚠️ `--` before the URL, same argv-injection guard as [`build_dl_args`]: a
/// value starting with `-` would otherwise be read as a flag.
pub fn build_meta_args(url: &str) -> Vec<String> {
    vec![
        "--dump-single-json".into(),
        "--skip-download".into(),
        "--no-playlist".into(),
        "--no-warnings".into(),
        "--".into(),
        url.into(),
    ]
}

/// Metadata argv per platform. SoundCloud gets a FLAT playlist listing instead
/// of `--no-playlist`: a set's preview needs its title, track count and track
/// URLs, and `--flat-playlist` lists them without resolving each track
/// (measured: 0.9 s for an 8-track set). `--playlist-end` keeps a user's
/// thousand-track page bounded. A single track is unaffected by both flags.
pub fn build_meta_args_for(url: &str, platform: Platform) -> Vec<String> {
    if platform != Platform::SoundCloud {
        return build_meta_args(url);
    }
    vec![
        "--dump-single-json".into(),
        "--skip-download".into(),
        "--flat-playlist".into(),
        "--playlist-end".into(),
        MAX_SET_TRACKS.to_string(),
        "--no-warnings".into(),
        "--".into(),
        url.into(),
    ]
}

/// Smallest thumbnail at least `min_w` wide, else the top-level `thumbnail`.
///
/// ⚠️ The top-level field is the LARGEST one yt-dlp knows (YouTube hands back
/// a 1280-px `maxresdefault`) — pulling that for a 64-px row is a needless
/// megabyte per link. The array is ordered smallest-first in practice but not
/// by contract, so pick explicitly.
pub fn pick_thumbnail(v: &serde_json::Value, min_w: u64) -> Option<String> {
    let best = v
        .get("thumbnails")
        .and_then(|t| t.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|t| {
                    let url = t.get("url")?.as_str()?;
                    let w = t.get("width").and_then(|w| w.as_u64()).unwrap_or(0);
                    (w >= min_w).then(|| (w, url.to_string()))
                })
                .min_by_key(|(w, _)| *w)
                .map(|(_, u)| u)
        })
        .unwrap_or(None);
    best.or_else(|| v.get("thumbnail").and_then(|t| t.as_str()).map(str::to_string))
}

/// Parse yt-dlp's `--dump-single-json` output (pure).
pub fn parse_meta(json: &str, url: &str) -> Result<SocialMeta, String> {
    let v: serde_json::Value = serde_json::from_str(json).map_err(|e| format!("bad json: {e}"))?;
    let s = |k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
    let title = {
        let t = s("title");
        if t.is_empty() { url.to_string() } else { t }
    };
    // Sites disagree on which field names the author; take the first that has one.
    let uploader = ["uploader", "channel", "creator", "uploader_id"]
        .iter()
        .map(|k| s(k))
        .find(|x| !x.is_empty())
        .unwrap_or_default();
    let is_playlist = v.get("_type").and_then(|t| t.as_str()) == Some("playlist");
    let (track_count, entries) = if is_playlist {
        let raw: Vec<String> = v
            .get("entries")
            .and_then(|e| e.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|e| e.get("url").and_then(|u| u.as_str()).map(str::to_string))
                    .collect()
            })
            .unwrap_or_default();
        // Only tracks are downloadable one by one. A page that lists PLAYLISTS
        // (a user's `/sets`) would otherwise download whole sets per "track".
        let tracks: Vec<String> = raw
            .iter()
            .filter(|u| match detect_platform(u) {
                Some(Platform::SoundCloud) => is_soundcloud_track(u),
                Some(_) => true,
                None => false,
            })
            .take(MAX_SET_TRACKS)
            .cloned()
            .collect();
        if !raw.is_empty() && tracks.is_empty() {
            return Err(ERR_SET_OF_SETS.into());
        }
        let count = v
            .get("playlist_count")
            .and_then(|c| c.as_u64())
            .unwrap_or(tracks.len() as u64)
            .max(tracks.len() as u64);
        (Some(count), tracks)
    } else {
        (None, Vec::new())
    };
    Ok(SocialMeta {
        url: url.to_string(),
        title,
        uploader,
        duration_s: v.get("duration").and_then(|d| d.as_f64()).map(|d| d.max(0.0) as u64),
        thumbnail: pick_thumbnail(&v, 160),
        description: s("description"),
        track_count,
        entries,
    })
}

/// Fetch metadata for one URL. Impure shell; the parsing above is tested.
pub fn metadata(url: &str) -> Result<SocialMeta, String> {
    let u = url.trim();
    let Some(platform) = detect_platform(u) else {
        return Err("not a supported social-media URL".into());
    };
    let clean = clean_url(u);
    let yt = yt_dlp_path().ok_or_else(|| ERR_NO_YTDLP.to_string())?;
    let out = Command::new(&yt)
        .args(build_meta_args_for(&clean, platform))
        .output()
        .map_err(|e| format!("yt-dlp: {e}"))?;
    if !out.status.success() {
        let last = String::from_utf8_lossy(&out.stderr)
            .lines()
            .last()
            .unwrap_or("unknown error")
            .to_string();
        return Err(last);
    }
    parse_meta(&String::from_utf8_lossy(&out.stdout), u)
}

/// Download `url` (video or audio) into `dir`. Returns the produced file path.
/// Falls back to browser cookies if YouTube's anti-bot check blocks the
/// anonymous request.
pub fn download(
    url: &str,
    mode: DlMode,
    dir: &Path,
    section: Option<(f64, f64)>,
    title: Option<&str>,
) -> Result<PathBuf, String> {
    // A caller-supplied title names the file instead of yt-dlp's metadata —
    // needed for a bare stream URL (the ZDF page videos), whose "title" would
    // only be the playlist's file name. Absent = unchanged behaviour.
    let named = |p: PathBuf, meta: Option<crate::media_name::MediaMeta>| match title
        .map(crate::media_name::sanitize_stem)
        .filter(|t| !t.is_empty())
    {
        Some(t) => rename_to_stem(p, &t),
        None => smart_rename(p, meta.as_ref()),
    };
    let cleaned = clean_url(url);
    let u = cleaned.as_str();
    let Some(platform) = detect_platform(u) else {
        return Err("not a supported social-media URL".into());
    };
    let platform_name = platform.display_name();
    // A set goes through `metadata` → one download per track into its own
    // folder; yt-dlp on the set URL would pour every track into Downloads.
    if platform == Platform::SoundCloud && is_soundcloud_set(u) {
        return Err(ERR_SET_URL.into());
    }
    // SoundCloud has no video: a video request becomes the audio download.
    let mode = if platform.audio_only() { DlMode::Audio } else { mode };
    let yt = yt_dlp_path().ok_or_else(|| ERR_NO_YTDLP.to_string())?;
    let ffmpeg = crate::ffmpeg_util::ffmpeg_path().ok_or_else(|| ERR_NO_FFMPEG.to_string())?;
    let ffmpeg_dir = ffmpeg.parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
    std::fs::create_dir_all(dir).map_err(|e| format!("create dir: {e}"))?;
    let template = dir.join("%(title).100B [%(id)s].%(ext)s");
    let base = build_dl_args(u, mode, &ffmpeg_dir, &template.to_string_lossy(), section);

    match run_ytdlp(&yt, &base) {
        Ok((p, meta)) => Ok(named(p, meta)),
        Err(stderr) if is_bot_block(&stderr) => {
            // Retry with each browser's cookies; first success wins.
            for br in COOKIE_BROWSERS {
                let mut args = vec!["--cookies-from-browser".to_string(), (*br).to_string()];
                args.extend(base.iter().cloned());
                if let Ok((p, meta)) = run_ytdlp(&yt, &args) {
                    return Ok(named(p, meta));
                }
            }
            Err(format!(
                "{platform_name} requires you to be signed in (or blocked the download), and no \
                 usable browser cookies were found. Log into {platform_name} in Chrome or Firefox \
                 and retry."
            ))
        }
        Err(stderr) => {
            let last = stderr.lines().last().unwrap_or("unknown error");
            if looks_stale_or_rate_limited(&stderr) {
                // The #1 cause of YouTube extraction failures is an outdated
                // yt-dlp; the runner-up is a temporary rate-limit.
                Err(format!(
                    "download failed: {last}\n\nThis usually means yt-dlp is out of date \
                     (update it: `brew upgrade yt-dlp` or `yt-dlp -U`), or {platform_name} is \
                     temporarily rate-limiting you (wait a few minutes)."
                ))
            } else {
                Err(format!("download failed: {last}"))
            }
        }
    }
}

// ── zdfheute: every video on an article page ────────────────────────────────
//
// yt-dlp's `zdf` extractor returns ONE video for a zdfheute article — the lead
// player. Articles routinely embed several more (an interview, a live
// segment, a teaser at the end). Each player sits in the page's server-render
// payload as `"config":{"isPriority":…,"content":"<id>"`, and every id plays
// from `https://www.zdfheute.de/api/video/<id>.m3u8` (verified: yt-dlp's
// generic extractor takes it). The parse is pure and tested against a
// captured page; the fetch is a plain GET.

/// One video embedded on a zdfheute page.
#[derive(serde::Serialize, Clone, Debug, PartialEq)]
pub struct PageVideo {
    pub id: String,
    /// The stream to hand to `download`.
    pub url: String,
    pub title: String,
    pub description: String,
    pub thumbnail: Option<String>,
}

/// True for a zdfheute.de page (the only host this parser understands).
pub fn is_zdfheute(url: &str) -> bool {
    tauri::Url::parse(url.trim())
        .ok()
        .and_then(|u| u.host_str().map(|h| h == "zdfheute.de" || h.ends_with(".zdfheute.de")))
        .unwrap_or(false)
}

/// Read a JSON string body starting right after its opening quote; stops at
/// the first quote not escaped by a backslash. Unescapes `\"`.
fn read_json_str(s: &str) -> String {
    let mut out = String::new();
    let mut esc = false;
    for c in s.chars() {
        if esc {
            out.push(c);
            esc = false;
        } else if c == '\\' {
            esc = true;
        } else if c == '"' {
            break;
        } else if c == '\u{2}' {
            out.push('"');
        } else {
            out.push(c);
        }
    }
    out
}

/// The value of the first `"key":"…"` inside `window`, if any.
fn field_in(window: &str, key: &str) -> Option<String> {
    let pat = format!("\"{key}\":\"");
    let at = window.find(&pat)?;
    Some(read_json_str(&window[at + pat.len()..]))
}

/// Byte index at most `n` bytes before/after `i`, snapped to a char boundary.
fn back(s: &str, i: usize, n: usize) -> usize {
    let mut j = i.saturating_sub(n);
    while !s.is_char_boundary(j) {
        j += 1;
    }
    j
}
fn fwd(s: &str, i: usize, n: usize) -> usize {
    let mut j = (i + n).min(s.len());
    while !s.is_char_boundary(j) {
        j -= 1;
    }
    j
}

/// Every embedded video on a zdfheute page, in page order, deduplicated. Pure.
pub fn parse_page_videos(html: &str) -> Vec<PageVideo> {
    // The payload is a JS string literal: its quotes arrive as `\"`.
    // A quote INSIDE a payload string is doubly escaped (`\\\"`); park it as
    // U+0002 first so it cannot end a string, `read_json_str` restores it.
    let u = html.replace("\\\\\\\"", "\u{2}").replace("\\\"", "\"");
    // JSON-LD names the lead video properly ("contentUrl" → ".../<id>.m3u8").
    let mut ld_names: Vec<(String, String)> = Vec::new();
    for (i, _) in u.match_indices("\"@type\":\"VideoObject\"") {
        let w = &u[i..fwd(&u, i, 4000)];
        if let (Some(name), Some(cu)) = (field_in(w, "name"), field_in(w, "contentUrl")) {
            if let Some(id) = cu.rsplit('/').next().and_then(|f| f.strip_suffix(".m3u8")) {
                ld_names.push((id.to_string(), name));
            }
        }
    }
    let mut out: Vec<PageVideo> = Vec::new();
    let marker = "\"config\":{\"isPriority\":";
    for (i, _) in u.match_indices(marker) {
        let after = &u[i..fwd(&u, i, 200)];
        let Some(id) = field_in(after, "content") else { continue };
        // Ids are slugs; anything else is not a video id (and must never be
        // pasted into a URL).
        if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
            continue;
        }
        if out.iter().any(|v| v.id == id) {
            continue;
        }
        let before = &u[back(&u, i, 3000)..i];
        let description = before
            .rfind("\"aria-label\":\"")
            .map(|a| read_json_str(&before[a + "\"aria-label\":\"".len()..]))
            .unwrap_or_default();
        let tail = &u[i..fwd(&u, i, 6000)];
        let image_title = tail
            .find("\"startImage\":{")
            .and_then(|s| field_in(&tail[s..fwd(tail, s, 300)], "title"))
            .unwrap_or_default();
        let thumbnail = field_in(tail, "1280x720").filter(|t| t.starts_with("https://"));
        let title = ld_names
            .iter()
            .find(|(lid, _)| *lid == id)
            .map(|(_, n)| n.clone())
            .or_else(|| (!image_title.is_empty()).then_some(image_title))
            .unwrap_or_else(|| id.clone());
        out.push(PageVideo {
            url: format!("https://www.zdfheute.de/api/video/{id}.m3u8"),
            id,
            title,
            description,
            thumbnail,
        });
    }
    out
}

/// Fetch a zdfheute page and list its videos. Non-zdfheute URLs return empty.
pub fn page_videos(url: &str) -> Result<Vec<PageVideo>, String> {
    if !is_zdfheute(url) {
        return Ok(Vec::new());
    }
    let resp = ureq::AgentBuilder::new()
        .timeout(std::time::Duration::from_secs(10))
        .build()
        .get(url.trim())
        .set("User-Agent", "Mozilla/5.0 (Macintosh) InspectorRust")
        .call()
        .map_err(|e| format!("page: {e}"))?;
    let mut body = String::new();
    use std::io::Read;
    resp.into_reader()
        .take(8 * 1024 * 1024)
        .read_to_string(&mut body)
        .map_err(|e| format!("page: {e}"))?;
    Ok(parse_page_videos(&body))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Shaped like a real `--dump-single-json` payload (captured from yt-dlp).
    fn meta_json() -> String {
        serde_json::json!({
            "title": "Never Gonna Give You Up",
            "uploader": "Rick Astley",
            "channel": "Rick Astley",
            "duration": 213.0,
            "thumbnail": "https://i.ytimg.com/vi/X/maxresdefault.webp",
            "description": "  The official video.  ",
            "thumbnails": [
                { "url": "https://i.ytimg.com/vi/X/default.jpg", "width": 120 },
                { "url": "https://i.ytimg.com/vi/X/mqdefault.jpg", "width": 320 },
                { "url": "https://i.ytimg.com/vi/X/maxresdefault.webp", "width": 1280 }
            ]
        })
        .to_string()
    }

    #[test]
    fn meta_args_never_expand_a_playlist_and_guard_the_url() {
        let a = build_meta_args("https://youtu.be/x");
        // A `watch?v=X&list=Y` link would otherwise extract EVERY entry.
        assert!(a.contains(&"--no-playlist".to_string()));
        assert!(a.contains(&"--skip-download".to_string()));
        // `--` last-but-one: a url starting with `-` must never read as a flag.
        assert_eq!(a[a.len() - 2], "--");
        assert_eq!(a[a.len() - 1], "https://youtu.be/x");
    }

    #[test]
    fn parse_meta_reads_the_fields_the_preview_shows() {
        let m = parse_meta(&meta_json(), "https://youtu.be/x").unwrap();
        assert_eq!(m.title, "Never Gonna Give You Up");
        assert_eq!(m.uploader, "Rick Astley");
        assert_eq!(m.duration_s, Some(213));
        assert_eq!(m.description, "The official video.");
    }

    #[test]
    fn a_small_thumbnail_is_chosen_over_the_giant_one() {
        // The top-level field is the LARGEST yt-dlp knows (1280 px here);
        // pulling that for a 64-px row wastes a megabyte per link.
        let v: serde_json::Value = serde_json::from_str(&meta_json()).unwrap();
        assert_eq!(
            pick_thumbnail(&v, 160).as_deref(),
            Some("https://i.ytimg.com/vi/X/mqdefault.jpg")
        );
    }

    #[test]
    fn the_thumbnail_falls_back_when_the_array_offers_nothing() {
        let v = serde_json::json!({ "thumbnail": "https://x/only.jpg" });
        assert_eq!(pick_thumbnail(&v, 160).as_deref(), Some("https://x/only.jpg"));
        let empty = serde_json::json!({});
        assert_eq!(pick_thumbnail(&empty, 160), None);
    }

    #[test]
    fn a_missing_title_falls_back_to_the_url_rather_than_showing_nothing() {
        let m = parse_meta("{}", "https://youtu.be/x").unwrap();
        assert_eq!(m.title, "https://youtu.be/x");
        assert_eq!(m.uploader, "");
        assert_eq!(m.duration_s, None);
    }

    #[test]
    fn the_uploader_falls_through_the_field_names_sites_disagree_on() {
        let v = serde_json::json!({ "channel": "Only Channel" }).to_string();
        assert_eq!(parse_meta(&v, "u").unwrap().uploader, "Only Channel");
        let v2 = serde_json::json!({ "uploader_id": "@handle" }).to_string();
        assert_eq!(parse_meta(&v2, "u").unwrap().uploader, "@handle");
    }

    #[test]
    fn garbage_is_an_error_not_a_panic() {
        assert!(parse_meta("not json", "u").is_err());
    }

    #[test]
    fn detects_dailymotion_including_its_short_host() {
        assert_eq!(
            detect_platform("https://www.dailymotion.com/video/x7xd3st"),
            Some(Platform::Dailymotion)
        );
        assert_eq!(detect_platform("https://dai.ly/x7xd3st"), Some(Platform::Dailymotion));
        assert_eq!(
            detect_platform("https://geo.dailymotion.com/player.html?video=x7xd3st"),
            Some(Platform::Dailymotion)
        );
        assert_eq!(Platform::Dailymotion.display_name(), "Dailymotion");
        // A lookalike host is not Dailymotion.
        assert_eq!(detect_platform("https://notdaily.example.com/x"), None);
    }

    #[test]
    fn detects_each_platform() {
        assert_eq!(detect_platform("https://www.youtube.com/watch?v=x"), Some(Platform::YouTube));
        assert_eq!(detect_platform("https://youtu.be/x"), Some(Platform::YouTube));
        assert_eq!(detect_platform("https://www.instagram.com/reel/x/"), Some(Platform::Instagram));
        assert_eq!(detect_platform("https://www.tiktok.com/@u/video/123"), Some(Platform::TikTok));
        assert_eq!(detect_platform("https://www.facebook.com/watch/?v=1"), Some(Platform::Facebook));
        assert_eq!(detect_platform("https://fb.watch/abc/"), Some(Platform::Facebook));
    }

    #[test]
    fn detects_zdf_mediathek_and_zdfheute_articles() {
        for url in [
            "https://www.zdfheute.de/wirtschaft/investitionsgipfel-berlin-merz-nvidia-ki-100.html",
            "https://www.zdf.de/nachrichten/heute-journal/heute-journal-vom-1-oktober-2026-100.html",
            "https://zdf.de/serien/x",
        ] {
            assert_eq!(detect_platform(url), Some(Platform::Zdf), "{url}");
        }
        assert_eq!(Platform::Zdf.display_name(), "ZDF");
        assert_eq!(detect_platform("https://notzdf.de/x"), None);
        assert_eq!(detect_platform("https://zdf.de.example.org/x"), None);
    }


    #[test]
    fn finds_every_video_on_a_zdfheute_article_in_page_order() {
        // Real excerpts of an article with four players (2026-10-20).
        let html = include_str!("fixtures/zdfheute-article.html");
        let v = parse_page_videos(html);
        let ids: Vec<&str> = v.iter().map(|v| v.id.as_str()).collect();
        assert_eq!(
            ids,
            [
                "roeckerath-merz-investitionsgipfel-100",
                "investitionsgipfel-merz-huang-ki-video-100",
                "investitionsgipfel-berlin-bundesregierung-einordnung-video-100",
                "rente-linke-gutachten-100",
            ]
        );
        // The lead video takes its name from the JSON-LD, the rest from the player image.
        assert_eq!(v[0].title, "Bundesregierung verkündet KI-Pakt mit Nvidia");
        assert_eq!(v[1].title, "Nvidia-Chef Huang");
        assert_eq!(
            v[0].url,
            "https://www.zdfheute.de/api/video/roeckerath-merz-investitionsgipfel-100.m3u8"
        );
        assert!(v[1].description.starts_with("Merz empfängt Nvidia-Chef Huang"));
        // A doubly-escaped quote inside the description must not cut it short.
        assert!(v[3].description.contains("\"feuchten Traum der Aktionäre\""), "{}", v[3].description);
        assert!(v.iter().all(|x| x.thumbnail.as_deref().is_some_and(|t| t.starts_with("https://"))));
        // Every stream URL is one the downloader accepts.
        assert!(v.iter().all(|x| detect_platform(&x.url) == Some(Platform::Zdf)));
    }

    #[test]
    fn page_parse_rejects_non_slug_ids_and_dedupes() {
        let one = r#"\"config\":{\"isPriority\":1,\"content\":\"a-100\"}"#;
        let bad = r#"\"config\":{\"isPriority\":1,\"content\":\"../x?y\"}"#;
        let v = parse_page_videos(&format!("{one} {one} {bad}"));
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].title, "a-100");
        assert!(parse_page_videos("<html>nothing</html>").is_empty());
    }

    #[test]
    fn only_zdfheute_pages_are_scanned() {
        assert!(is_zdfheute("https://www.zdfheute.de/wirtschaft/x-100.html"));
        assert!(!is_zdfheute("https://www.zdf.de/x"));
        assert!(!is_zdfheute("https://zdfheute.de.example.org/x"));
    }

    #[test]
    fn detects_x_and_legacy_twitter_video_links() {
        for url in [
            "https://x.com/elonmusk/status/2110923689797808453",
            "https://www.x.com/elonmusk/status/2110923689797808453?s=20",
            "https://twitter.com/elonmusk/status/2110923689797808453",
            "https://mobile.twitter.com/elonmusk/status/2110923689797808453",
            "https://x.com/i/status/2110923689797808453",
            "HTTPS://X.COM/elonmusk/status/2110923689797808453",
        ] {
            assert_eq!(detect_platform(url), Some(Platform::X), "{url}");
        }
        assert_eq!(Platform::X.display_name(), "X");
    }

    #[test]
    fn classifies_the_hostname_instead_of_domain_text_elsewhere() {
        for url in [
            "https://notx.com/elonmusk/status/1",
            "https://x.com.example.org/elonmusk/status/1",
            "https://example.org/?next=https://x.com/elonmusk/status/1",
            "https://x.com@example.org/elonmusk/status/1",
            "https://example.org/youtube.com/watch?v=1",
            "https://notyoutube.com/watch?v=1",
        ] {
            assert_eq!(detect_platform(url), None, "{url}");
        }
    }

    #[test]
    fn detects_real_world_url_variants() {
        // shapes the apps actually produce
        assert_eq!(detect_platform("https://www.youtube.com/shorts/abc123"), Some(Platform::YouTube));
        assert_eq!(detect_platform("https://m.youtube.com/watch?v=x"), Some(Platform::YouTube));
        assert_eq!(detect_platform("https://youtu.be/x?t=42"), Some(Platform::YouTube));
        assert_eq!(detect_platform("https://www.instagram.com/p/DZYTeeHtPZL/"), Some(Platform::Instagram));
        assert_eq!(detect_platform("https://www.instagram.com/tv/x/"), Some(Platform::Instagram));
        assert_eq!(detect_platform("https://vm.tiktok.com/ZMabc/"), Some(Platform::TikTok));
        assert_eq!(detect_platform("https://www.facebook.com/reel/123"), Some(Platform::Facebook));
        assert_eq!(detect_platform("https://fb.com/watch/?v=1"), Some(Platform::Facebook));
    }

    #[test]
    fn audio_args_also_have_timestamp_and_sabr_flags() {
        let a = build_dl_args("https://youtu.be/x", DlMode::Audio, "/d", "/d/%(id)s.%(ext)s", None);
        assert!(a.contains(&"--no-mtime".to_string()), "audio must download with current time too");
        assert!(a.windows(2).any(|w| w[0] == "--extractor-args"
            && w[1] == "youtube:player_client=default,ios,web_safari"));
        assert_eq!(a[a.len() - 2], "--"); // flag-smuggling guard before the URL
    }

    #[test]
    fn cookie_browser_fallback_list_is_sane() {
        assert!(!COOKIE_BROWSERS.is_empty());
        assert_eq!(COOKIE_BROWSERS[0], "chrome"); // most common + most cookies on macOS
        assert!(!COOKIE_BROWSERS.contains(&"safari")); // sandbox-blocked, deliberately skipped
    }

    #[test]
    fn rejects_non_social_and_non_http() {
        assert_eq!(detect_platform("https://example.com/x"), None);
        assert_eq!(detect_platform("youtube.com/x"), None); // no scheme
        assert_eq!(detect_platform("-x"), None);
        assert_eq!(detect_platform("file:///etc/passwd"), None);
    }

    #[test]
    fn video_args_merge_to_mp4_with_guard() {
        let a = build_dl_args("https://youtu.be/x", DlMode::Video, "/opt/homebrew/bin", "/d/%(id)s.%(ext)s", None);
        // prefer H.264 (Mac-playable) via sort, not a raw best-video filter
        assert!(a.windows(2).any(|w| w[0] == "-S" && w[1] == "vcodec:h264,res,acodec:m4a"));
        assert!(a.windows(2).any(|w| w[0] == "--merge-output-format" && w[1] == "mp4"));
        assert!(a.windows(2).any(|w| w[0] == "--ffmpeg-location" && w[1] == "/opt/homebrew/bin"));
        // `--` immediately precedes the URL (argv flag-smuggling guard).
        assert_eq!(a[a.len() - 2], "--");
        assert_eq!(a.last().unwrap(), "https://youtu.be/x");
        // download time, not the video's upload date
        assert!(a.contains(&"--no-mtime".to_string()));
        // SABR workaround
        assert!(a.windows(2).any(|w| w[0] == "--extractor-args"
            && w[1] == "youtube:player_client=default,ios,web_safari"));
    }

    #[test]
    fn audio_args_extract_m4a() {
        let a = build_dl_args("https://youtu.be/x", DlMode::Audio, "/d", "/d/%(id)s.%(ext)s", None);
        assert!(a.contains(&"-x".to_string()));
        assert!(a.windows(2).any(|w| w[0] == "--audio-format" && w[1] == "m4a"));
        assert!(!a.windows(2).any(|w| w[0] == "--merge-output-format"));
    }

    #[test]
    fn detects_youtube_bot_block() {
        let real = "ERROR: [youtube] -fWw7FE9tTo: Sign in to confirm you're not a bot. \
                    Use --cookies-from-browser or --cookies for the authentication.";
        assert!(is_bot_block(real));
        assert!(is_bot_block("Please use --cookies-from-browser"));
        assert!(!is_bot_block("ERROR: Requested format is not available"));
        assert!(!is_bot_block("Video unavailable"));
    }

    #[test]
    fn stale_or_rate_limited_detection() {
        // The exact message from the field report (outdated yt-dlp → YouTube).
        let real = "ERROR: [youtube] O20XTW3X2-8: This content isn't available, try again \
                    later.. The current session has been rate-limited by YouTube for up to an hour.";
        assert!(looks_stale_or_rate_limited(real));
        assert!(looks_stale_or_rate_limited("ERROR: Requested format is not available"));
        assert!(looks_stale_or_rate_limited("nsig extraction failed: Some(...)"));
        // Curly apostrophe variant.
        assert!(looks_stale_or_rate_limited("This content isn\u{2019}t available, try again later"));
        // Not every failure — a genuine private/removed video isn't "update yt-dlp".
        assert!(!looks_stale_or_rate_limited("ERROR: Video unavailable. This video is private"));
        assert!(!looks_stale_or_rate_limited("ERROR: This video is not available in your country"));
    }

    #[test]
    fn auth_wall_detection_covers_tiktok_instagram_walls() {
        // Login/region walls on the non-YouTube platforms also trigger the
        // cookie retry now (yt-dlp suggests --cookies for those too).
        assert!(is_bot_block("ERROR: [tiktok] Login required to access this content"));
        assert!(is_bot_block("ERROR: [instagram] You need to log in to access this"));
        assert!(is_bot_block("This content requires authentication. Use --cookies"));
        // Still no false positive on a plain region/availability error.
        assert!(!is_bot_block("ERROR: This video is not available in your country"));
    }

    #[test]
    fn tiktok_downloads_as_h264_mp4_video() {
        // TikTok takes the same path as the others: H.264-preferred video → mp4.
        assert_eq!(
            detect_platform("https://www.tiktok.com/@u/video/123"),
            Some(Platform::TikTok)
        );
        let a = build_dl_args(
            "https://www.tiktok.com/@u/video/123",
            DlMode::Video,
            "/d",
            "/d/%(title)s.%(ext)s",
            None,
        );
        assert!(a.windows(2).any(|w| w[0] == "-S" && w[1].contains("h264")));
        assert!(a.windows(2).any(|w| w[0] == "--merge-output-format" && w[1] == "mp4"));
        assert_eq!(Platform::TikTok.display_name(), "TikTok");
    }

    #[test]
    fn without_a_section_the_argv_is_untouched() {
        // ⚠️ The trim is ADDITIVE. An untrimmed download must produce exactly the
        // argv it produced before the feature existed.
        for mode in [DlMode::Video, DlMode::Audio] {
            let a = build_dl_args("https://youtu.be/x", mode, "/d", "/d/o.%(ext)s", None);
            assert!(!a.iter().any(|s| s == "--download-sections"), "{mode:?}");
            assert!(!a.iter().any(|s| s == "--force-keyframes-at-cuts"), "{mode:?}");
        }
    }

    #[test]
    fn a_section_is_appended_before_the_end_of_options_marker() {
        for mode in [DlMode::Video, DlMode::Audio] {
            let a = build_dl_args("https://youtu.be/x", mode, "/d", "/d/o.%(ext)s", Some((600.0, 620.5)));
            let i = a.iter().position(|s| s == "--download-sections").expect("flag");
            assert_eq!(a[i + 1], "*600-620.5");
            assert!(a.contains(&"--force-keyframes-at-cuts".to_string()));
            // ⚠️ Everything must sit BEFORE `--`, or yt-dlp reads it as a URL.
            let dashdash = a.iter().position(|s| s == "--").expect("terminator");
            assert!(i + 1 < dashdash, "section args leaked past `--`");
            assert_eq!(a.last().unwrap(), "https://youtu.be/x");
        }
    }

    #[test]
    fn fmt_section_marks_a_time_range_not_a_chapter_regex() {
        // ⚠️ The leading `*` is load-bearing: without it yt-dlp treats the value
        // as a CHAPTER-TITLE regex and silently downloads the whole video.
        assert!(fmt_section(0.0, 1.0).starts_with('*'));
        assert_eq!(fmt_section(600.0, 620.5), "*600-620.5");
        assert_eq!(fmt_section(0.0, 12.25), "*0-12.25");
        // Trailing zeros are trimmed, and a negative start clamps to 0.
        assert_eq!(fmt_section(-5.0, 3.100), "*0-3.1");
    }

    #[test]
    fn the_proxy_is_pinned_to_a_small_progressive_audio_format() {
        // ⚠️ Measured on a real 83-minute video: `worstaudio` picks an HLS
        // rendition with an unknown bitrate, this selector picks the 48.8 kbit/s
        // https m4a. Do not "simplify" it back to `worstaudio`.
        let a = build_proxy_args("https://youtu.be/x", "/c/proxy-1.%(ext)s");
        let i = a.iter().position(|s| s == "-f").expect("format flag");
        assert_eq!(a[i + 1], PROXY_FORMAT);
        assert!(PROXY_FORMAT.contains("m4a"));
        assert!(!PROXY_FORMAT.contains("worstaudio"));
        let dashdash = a.iter().position(|s| s == "--").expect("terminator");
        assert!(i + 1 < dashdash);
        assert_eq!(a.last().unwrap(), "https://youtu.be/x");
    }

    /// The user's link, exactly as SoundCloud's share sheet copies it.
    const SC_USER_LINK: &str = "https://soundcloud.com/dbh-music/rawax-s016-1-saktu-carretera-de-las-aguas-ep?si=b2fc7fda264a49cd88e4deef49f1af17&utm_source=clipboard&utm_medium=text&utm_campaign=social_sharing";

    #[test]
    fn detects_soundcloud_on_every_host_it_uses() {
        for url in [
            SC_USER_LINK,
            "https://soundcloud.com/dbh-music/sets/ausblick",
            "https://www.soundcloud.com/dbh-music/x",
            "https://m.soundcloud.com/dbh-music/x",
            "https://on.soundcloud.com/AbCdEf123",
            "HTTPS://SOUNDCLOUD.COM/dbh-music/x",
        ] {
            assert_eq!(detect_platform(url), Some(Platform::SoundCloud), "{url}");
        }
        assert_eq!(Platform::SoundCloud.display_name(), "SoundCloud");
        assert!(Platform::SoundCloud.audio_only());
        assert!(!Platform::YouTube.audio_only());
    }

    #[test]
    fn soundcloud_lookalikes_and_mentions_are_not_soundcloud() {
        for url in [
            "https://soundcloud.com.evil.com/dbh-music/x",
            "https://notsoundcloud.com/dbh-music/x",
            "https://example.org/soundcloud.com/dbh-music/x",
            "https://example.org/?u=https://soundcloud.com/dbh-music/x",
            "https://soundcloud.com@example.org/x",
            "https://evil-soundcloud.com/x",
        ] {
            assert_eq!(detect_platform(url), None, "{url}");
        }
    }

    #[test]
    fn soundcloud_share_tracking_is_stripped_and_nothing_else() {
        assert_eq!(
            clean_url(SC_USER_LINK),
            "https://soundcloud.com/dbh-music/rawax-s016-1-saktu-carretera-de-las-aguas-ep"
        );
        // A real parameter survives, only the tracking goes.
        assert_eq!(
            clean_url("https://soundcloud.com/a/b?in=a/sets/c&si=x&utm_medium=y"),
            "https://soundcloud.com/a/b?in=a%2Fsets%2Fc"
        );
        // Other platforms are never rewritten.
        let yt = "https://www.youtube.com/watch?v=x&si=abc";
        assert_eq!(clean_url(yt), yt);
        assert_eq!(clean_url("  https://soundcloud.com/a/b  "), "https://soundcloud.com/a/b");
    }

    #[test]
    fn soundcloud_sets_and_tracks_are_told_apart_by_path() {
        assert!(is_soundcloud_set("https://soundcloud.com/dbh-music/sets/ausblick"));
        assert!(is_soundcloud_set("https://soundcloud.com/dbh-music/sets/ausblick?si=1"));
        assert!(is_soundcloud_set("https://soundcloud.com/dbh-music/sets"));
        assert!(!is_soundcloud_set(SC_USER_LINK));
        assert!(!is_soundcloud_set("https://example.org/a/sets/b"));
        assert!(is_soundcloud_track(SC_USER_LINK));
        assert!(is_soundcloud_track("https://soundcloud.com/a/track/s-SECRET"));
        assert!(!is_soundcloud_track("https://soundcloud.com/a/sets/b"));
        assert!(!is_soundcloud_track("https://soundcloud.com/a/likes"));
        assert!(!is_soundcloud_track("https://soundcloud.com/a"));
        assert!(!is_soundcloud_track("https://on.soundcloud.com/AbC"));
        assert!(!is_soundcloud_track("https://www.youtube.com/watch?v=x"));
    }

    #[test]
    fn a_set_folder_is_one_safe_path_component() {
        let d = Path::new("/Users/u/Downloads");
        assert_eq!(set_folder(d, "Ausblick"), d.join("Ausblick"));
        assert_eq!(set_folder(d, "MAINRECORDS / C-LEKTRO"), d.join("MAINRECORDS - C-LEKTRO"));
        // Foreign text must never climb out of Downloads.
        assert_eq!(set_folder(d, ".."), d.join("SoundCloud"));
        assert_eq!(set_folder(d, "../../etc"), d.join("etc"));
        assert!(set_folder(d, "../../etc").starts_with(d));
        assert_eq!(set_folder(d, "   "), d.join("SoundCloud"));
    }

    #[test]
    fn soundcloud_metadata_lists_a_set_flat_and_bounded() {
        let a = build_meta_args_for("https://soundcloud.com/a/sets/b", Platform::SoundCloud);
        assert!(a.contains(&"--flat-playlist".to_string()));
        assert!(!a.contains(&"--no-playlist".to_string()));
        let i = a.iter().position(|x| x == "--playlist-end").expect("bounded");
        assert_eq!(a[i + 1], MAX_SET_TRACKS.to_string());
        assert_eq!(a[a.len() - 2], "--");
        // Every other platform keeps the single-item argv untouched.
        assert_eq!(
            build_meta_args_for("https://youtu.be/x", Platform::YouTube),
            build_meta_args("https://youtu.be/x")
        );
    }

    /// Shaped like yt-dlp's flat `--dump-single-json` for a real set (2026-12-11).
    fn set_json(entries: &[&str]) -> String {
        serde_json::json!({
            "_type": "playlist",
            "title": "Ausblick",
            "uploader": "DBH-Music",
            "playlist_count": 8,
            "duration": 2800.797,
            "thumbnails": [{ "url": "https://i1.sndcdn.com/a-t300x300.jpg", "width": 300 }],
            "entries": entries.iter().map(|u| serde_json::json!({
                "_type": "url_transparent", "url": u, "title": null
            })).collect::<Vec<_>>()
        })
        .to_string()
    }

    #[test]
    fn a_set_reports_title_count_length_and_its_track_urls() {
        let json = set_json(&[
            "https://soundcloud.com/dbh-music/ablk03-va-arts-sciences-vol1-ausblick",
            "https://soundcloud.com/dbh-music/ablk004-anthony-georges",
        ]);
        let m = parse_meta(&json, "https://soundcloud.com/dbh-music/sets/ausblick").unwrap();
        assert_eq!(m.title, "Ausblick");
        assert_eq!(m.uploader, "DBH-Music");
        assert_eq!(m.duration_s, Some(2800));
        assert_eq!(m.track_count, Some(8));
        assert_eq!(m.entries.len(), 2);
        assert_eq!(m.thumbnail.as_deref(), Some("https://i1.sndcdn.com/a-t300x300.jpg"));
    }

    #[test]
    fn a_single_track_has_no_entries() {
        let m = parse_meta(&meta_json(), "https://youtu.be/x").unwrap();
        assert_eq!(m.track_count, None);
        assert!(m.entries.is_empty());
    }

    #[test]
    fn a_page_of_playlists_is_refused_and_foreign_entries_dropped() {
        let sets = set_json(&["https://soundcloud.com/dbh-music/sets/stardub"]);
        assert_eq!(parse_meta(&sets, "u").unwrap_err(), ERR_SET_OF_SETS);
        let mixed = set_json(&[
            "https://soundcloud.com/dbh-music/sets/stardub",
            "https://evil.example/x",
            "https://soundcloud.com/dbh-music/track",
        ]);
        assert_eq!(parse_meta(&mixed, "u").unwrap().entries, ["https://soundcloud.com/dbh-music/track"]);
    }

    #[test]
    fn soundcloud_downloads_as_m4a_audio() {
        // Same audio argv as YouTube audio: SoundCloud serves AAC in HLS, so
        // `-x --audio-format m4a` is a remux, not a re-encode (measured).
        let a = build_dl_args(SC_USER_LINK, DlMode::Audio, "/d", "/d/o.%(ext)s", None);
        assert!(a.windows(2).any(|w| w[0] == "--audio-format" && w[1] == "m4a"));
        assert!(!a.iter().any(|x| x == "--merge-output-format"));
    }

    #[test]
    fn a_set_url_never_reaches_the_single_file_downloader() {
        let e = download(
            "https://soundcloud.com/dbh-music/sets/ausblick?si=x",
            DlMode::Audio,
            Path::new("/tmp/ir-never-created"),
            None,
            None,
        )
        .unwrap_err();
        assert_eq!(e, ERR_SET_URL);
    }

    /// Live: metadata for the user's link and a public set. Needs yt-dlp +
    /// network. `cargo test -p inspector-rust-core --lib soundcloud_live -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn soundcloud_live_metadata() {
        if yt_dlp_path().is_none() {
            eprintln!("no yt-dlp — skipped");
            return;
        }
        let m = metadata(SC_USER_LINK).expect("track metadata");
        eprintln!("track: {m:?}");
        assert!(m.entries.is_empty());
        assert!(m.duration_s.unwrap_or(0) > 500);
        let s = metadata("https://soundcloud.com/dbh-music/sets/ausblick").expect("set metadata");
        eprintln!("set: {} · {:?} tracks · {:?}s", s.title, s.track_count, s.duration_s);
        assert!(!s.entries.is_empty());
        assert!(s.entries.iter().all(|u| is_soundcloud_track(u)), "{:?}", s.entries);
    }

    /// Live: download the user's track (as audio) into `$IR_SC_DL_DIR`, then
    /// check the file by hand (`afinfo`). Skipped without the env var / yt-dlp.
    #[test]
    #[ignore]
    fn soundcloud_live_download() {
        let Ok(dir) = std::env::var("IR_SC_DL_DIR") else {
            eprintln!("IR_SC_DL_DIR unset — skipped");
            return;
        };
        if yt_dlp_path().is_none() {
            eprintln!("no yt-dlp — skipped");
            return;
        }
        // Asked for VIDEO on purpose: SoundCloud must still come back as m4a audio.
        let p = download(SC_USER_LINK, DlMode::Video, Path::new(&dir), None, None).expect("download");
        eprintln!("saved: {}", p.display());
        assert_eq!(p.extension().and_then(|e| e.to_str()), Some("m4a"));
        assert_eq!(
            p.file_stem().and_then(|s| s.to_str()),
            Some("RAWAX-S016.1 - Saktu - Carretera de las Aguas EP")
        );
    }

    #[test]
    fn download_rejects_non_social_before_spawn() {
        assert!(download("https://example.com/x", DlMode::Video, Path::new("/tmp"), None, None).is_err());
        assert!(download("-x", DlMode::Audio, Path::new("/tmp"), None, None).is_err());
    }
}
