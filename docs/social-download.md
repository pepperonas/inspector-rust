# Social video downloads

Paste a supported link into the search bar or select a clipboard entry
containing one. Inspector offers a download row and a video download button
in the preview. Downloads use the installed `yt-dlp`, with ffmpeg for muxing
or extraction, and go to Downloads. X/Twitter support was added in v0.215.2,
SoundCloud (tracks and whole sets, audio only) in v0.296.0.

## Supported platforms and links

| Platform | Hosts | Modes offered |
|---|---|---|
| YouTube | `youtube.com`, `youtu.be`, including subdomains | Video and audio |
| Instagram | `instagram.com`, including subdomains | Video |
| TikTok | `tiktok.com`, including short-link subdomains | Video |
| Facebook | `facebook.com`, `fb.com`, `fb.watch` and subdomains | Video |
| Dailymotion | `dailymotion.com`, `dai.ly` and subdomains | Video |
| ZDF | `zdf.de` (Mediathek), `zdfheute.de` (articles with an embedded player) and subdomains | Video — a zdfheute article with several players lists all of them (one download each, or all at once) |
| X / Twitter | `x.com`, `twitter.com`, including `www` and mobile subdomains | Video |
| SoundCloud | `soundcloud.com`, including `www.`, `m.` and the `on.soundcloud.com` share links | Audio only (M4A) — a set downloads track by track into its own folder |

Links need an HTTP or HTTPS scheme. The original link, including status ID
and query parameters, is passed to the downloader. Legacy Twitter links do
not need to be rewritten to X links first. Recognition uses the actual
hostname: `x.com.example.org`, `notx.com` or a different site's
`?next=https://x.com/…` parameter is not an X download.

For example, all of these are recognised:

```text
https://x.com/elonmusk/status/2110923689797808453
https://www.x.com/elonmusk/status/2110923689797808453?s=20
https://twitter.com/elonmusk/status/2110923689797808453
https://mobile.twitter.com/elonmusk/status/2110923689797808453
https://x.com/i/status/2110923689797808453
```

## Search bar, clipboard and QR actions

For a pasted X/Twitter link, the social download row is labelled **X** and
appears before the existing QR action. Select it to see **Download video**;
Enter runs the selected video download. QR generation remains separately
available for the same URL. A clipboard text entry containing an X link
offers the same download controls in its preview.

The detector inspects the first HTTP(S) URL in ordinary text. If a different,
unsupported link precedes the video link, paste the video URL by itself or
use the link grabber, which scans all links.

The separate audio button remains limited to YouTube. X videos use the
existing video path, which prefers H.264 and an MP4 container when the
available formats allow it. Video files retain their soundtrack.

## SoundCloud

SoundCloud has no video, so its rows and previews offer only **Download
audio**; Enter downloads the audio (there is no Tab toggle). The share sheet
appends `?si=…&utm_…`; those tracking parameters are removed before anything
else happens (other parameters stay), so the same track shared twice is one
link. SoundCloud streams AAC already, so the M4A is a remux, not a
re-encode — checked on the user's example track
(`soundcloud.com/dbh-music/rawax-s016-1-saktu-carretera-de-las-aguas-ep`):
607.7 s, AAC 44.1 kHz, saved as `RAWAX-S016.1 - Saktu - Carretera de las Aguas EP.m4a`.

**File name.** yt-dlp reports SoundCloud's uploader as `artist` and the title
as `track`, which is no real music metadata — taking it would name a label's
upload `Label - Artist - Track`. When `artist` equals the uploader and `track`
equals the title, the name comes from the title (`Artist - Track` split) or,
without a separator, from `Uploader - Title`.

**Sets.** For a SoundCloud link the metadata is read with
`--flat-playlist --playlist-end 500` instead of `--no-playlist`: one fast call
(0.9 s for an 8-track set) gives the set's title, track count, total length,
cover and the track URLs. The preview then shows "N tracks · length" and
**Download set (N tracks)**: every track as M4A, one after another, into
`~/Downloads/<Set name>/` (the name is made one safe path component).
"Track 3 of 12" shows progress, a failed track does not stop the rest, Retry
re-runs only the failed ones, the popup stays pinned while the set runs and
Finder opens once at the end. A user's track page (`soundcloud.com/<user>`)
is a playlist too and works the same way. A page that lists *playlists*
(`soundcloud.com/<user>/sets`) is refused with a hint to open one set. A set
URL handed to the single-file downloader is refused (`social.set_url`) — it
would pour every track straight into Downloads. ⚠️ An `on.soundcloud.com`
short link is only known to be a set after its metadata arrives, so a
download waits for that answer first.

**Trim.** The optional Ausschnitt works for a single SoundCloud track
(`--download-sections` on the HLS stream; checked: a 15-s cut came out as
15.0 s). It is not offered for a set.

## Mixed batch downloads

Use the link grabber below the download bar to paste a list, chat log or
other text. It extracts supported links, removes duplicate URLs, strips
surrounding sentence punctuation and downloads sequentially. X, legacy
Twitter and other supported platforms can be mixed in one queue. A failed
link does not stop later entries; Retry runs failed entries again. The audio
switch is offered only when every queued link can be audio (YouTube,
SoundCloud). SoundCloud links always download as audio, also in a video batch
with other sites. A SoundCloud set in the list is expanded into its tracks
(same rules as above, into the set's folder); its row shows "Set: 7 of 8
tracks". A set with at least one saved track counts as done, so Retry does
not fetch the saved tracks a second time.

Deduplication compares the classified URL strings (SoundCloud tracking
removed first), so an X URL and a legacy Twitter URL for
the same post remain distinct entries. Metadata and thumbnails share the
existing cache and request limits. See [CLAUDE.md](../CLAUDE.md) for the
provider/queue architecture and [features.txt](../features.txt) for the
feature catalogue.

## Troubleshooting and verification

If only QR generation appears for a supported X URL, check that the running
app is v0.215.2 or later. Older versions omitted X from both platform
detectors, even though yt-dlp could already extract the video.

Recognition classifies the host; it does not establish that every post has
downloadable media. Posts without video, deleted/private content, login
requirements or service errors are reported by yt-dlp in the download
preview. If yt-dlp is missing, Inspector shows its install hint. No new
account connection or app permission is introduced by this fix.

The reported Elon Musk post was checked with the locally installed yt-dlp:
metadata identified a 48.53-second video and 11 formats. A real download of the same URL produced an MP4 with H.264 video and AAC audio; ffprobe reported 48.576 seconds and 11,332,902 bytes. The smoke-test file was written to a temporary directory, not the user's Downloads folder. Frontend and Rust
regression tests include the exact URL, legacy/mobile variants and negative
hostname cases. UI tests verify the X video button and original URL/mode
sent to IPC; queue tests verify mixed X/Twitter/YouTube batches. The network
probe is a manual check, not part of the deterministic unit tests.
