# Local audio/video transcription

Enter `transcribe` in the Inspector search bar to transcribe the audio or video
files selected in Finder. Like `md2pdf`, an explicit path takes precedence:

```text
transcribe
transcribe --language de
transcribe "~/Videos/Mein Interview.mp4" --language de
transcribe -l en ~/Downloads/meeting.m4a
transcribe ~/Downloads/meeting.mp4 --language=auto
transcribe ~/Videos/talk.mp4 --format srt
transcribe --format txt,vtt,md --copy
transcribe https://www.youtube.com/watch?v=… --format srt
```

The engine is the same as `meeting`: whisper.cpp with **large-v3-turbo** on the
Mac's GPU (Metal), in the `ir-transcribe` helper process. It runs on **Apple
Silicon Macs only** and transcribes **German and English**. `--language` / `-l`
takes `de`, `en` or `auto` (also `german`, `deutsch`, `english`). Without it
the language is **German**; `auto` detects German or English per segment. Place the option before or after the path. Quote paths containing
spaces; unquoted spaces are also preserved. Use `--` before a relative filename
that starts with a dash.

The speech model is downloaded once, from the `meeting` panel or Settings →
Live transcription (large-v3-turbo q5, ~574 MB). The model chosen there is used
here too.

Supported extensions: MP4, MP3, M4A, WAV, AAC, FLAC, OGG, OPUS, WebM, MOV, MKV,
AVI (case insensitive). Only supported files in a mixed Finder selection are
processed. Core Audio reads WAV, M4A, MP3, AAC, FLAC and the audio of MP4
directly; MOV, MKV, WebM, OGG, OPUS and AVI need **ffmpeg** (`brew install
ffmpeg`) — without it that file fails with a hint and the rest of the batch
still runs.

## Live dictation

```text
transcribe --start
transcribe --start --language de
transcribe --stop
```

`--start` records the microphone and shows the text in the preview while you
speak. As soon as the recording runs, the search bar reads `transcribe --stop`,
so the next Enter ends it — Enter stops a running dictation whatever the line
says. The **Stop recording** button does the same; the bin icon discards the
recording without copying anything.

How it works:

- The helper runs a session in `Mode::Dictation`: the microphone only, the same
  voice detection (Silero), segmentation and decoding as `meeting`. The open
  segment is shown greyed (the part two passes agree on stays, the rest may
  still change); a finished segment is kept.
- When you stop, what is still open is decoded, the kept text is copied to the
  clipboard and saved in the clipboard history. There is no second "accurate"
  pass any more — large-v3-turbo is already the accurate model.
- Esc or closing the popup does not stop the recording. A red **Dict** light
  in the footer shows it is still listening; type `transcribe` to see it or
  stop it. A dictation ends automatically after 60 minutes.
- Nothing leaves the machine and nothing is kept: the session writes into a
  private cache folder that is deleted at the end. (Song modes send a short
  audio fingerprint to Shazam — see below.)

While a dictation runs, the DE / EN / Auto chips in its panel switch the
language from the next segment on, without stopping. Opening the popup while
a dictation or a file job runs loads `transcribe --stop` / `transcribe` again,
so its panel is right there.

A dictation, a song session, a file transcription and a `meeting` cannot run at
the same time — the second one reports "busy".

### Lyrics from a song: `transcribe --song`

`transcribe --song` (also `--lyrics`, `--system`) writes down what this Mac
plays instead of what the microphone hears. The helper takes the system audio
directly (the Core Audio process tap, ScreenCaptureKit on older systems) — no
speaker, room or microphone in between, and the music stays at full volume.
Panel: "Transcribe song" next to "Start recording".

Why a separate source: through the microphone, a song at full volume came back
as nothing at all (field log 2026-10-21). Taken digitally, Whisper reads sung
lyrics. Song sessions use 20-s segments (`Mode::Song`), because a sung line
needs more context than a spoken one.

### A song from another device: `transcribe --room`

`transcribe --room` (also `--raum`, or `--song --mic`) listens through the
microphone to a song playing elsewhere — a stereo, a phone, the radio. Panel:
"Song from another device". Two things run side by side:

- **Whisper writes along** (`Mode::Room`, pieces of up to 20 s). The piece
  being sung is previewed every 2 s over everything it holds so far, decoded
  like a final (`DecodeOpts::careful`): the fast preview settings run into
  repeat loops on music and nearly every preview was thrown away, so text only
  appeared once per 20-s piece. Measured: a preview about 1.1 s after its
  audio, text for 21 of 23 previews (before: 9 of 40).
- **Shazam recognises the song.** From 5 s on, every 5 s, the app asks the
  helper for the last up to 10 s of audio (`Command::Window`) and sends a
  fingerprint (not the audio itself) until a match, at most 24 tries. The song
  shows as soon as it matches; its lyrics from the catalogue (lrclib) follow.
  The match also lands in the Shazam history. `--song` (this Mac) does the same.
- **Stopping copies what was heard.** The catalogue lyrics never replace the
  transcript: the song row has a **Copy lyrics** button ("Title – Artist", a
  blank line, the lyrics), available while recording and afterwards.

Vocal separation (Demucs) before Whisper was tried in 0.225 and made it worse,
so it is not used. Through the microphone the system audio (`--song`) stays
more exact; use `--room` only when the song is not on this Mac.

**How a song is cut (v0.250.1).** In `Mode::Room` and `Mode::Song` every frame
louder than `vad::MUSIC_RMS` (about −44 dBFS) counts as content
(`vad::music_probs`), on top of the speech detector's own verdict. Silero hears
singing over instruments as "no speech" most of the time: a song used to come
out as 1–2-s scraps with long holes. These decodes also get no prompt
(`pipeline::prompt_for`) — on a stretch it cannot make out, Whisper answers
with the prompt itself, and the repeat then fed the next prompt.
`IR_TRANSCRIBE_TIMING=1` makes the helper print one stderr line per decode
(audio length, decode time, wait, rejections).

### Turning the music down while dictating (opt-in)

With the setting `transcribe.duck_audio = true`, a dictation from the
microphone lowers the system output to 10 % and restores it afterwards (not if
you changed the volume meanwhile). Off by default: the music is never touched
unless you ask for it, and never in song mode.

## Dictation by hotkey (⌃⇧T, v0.305.0)

Press **⌃⇧T** in any app and talk; press it again (or click the stop button) to
end. Rebind it in Settings → Global shortcuts → "Start / stop dictation". The
popup stays closed.

**With a text field in focus** each finished sentence is typed at the cursor as
soon as it is recognised (about a second after a pause of 0.8 s, at the latest
after 15 s of talking). The words still being spoken show in a pill at the
bottom of the screen — they change with every pass, so they are never typed.
After the stop the AI corrects the whole text in context and the changed part
is replaced in place. This needs a provider chosen under **Settings → AI** (an
API key, or the installed Claude Code); without one the text stays as heard. The clipboard stays yours; the text is in the history.

**Without a text field** (or in a password field, or without the Accessibility
permission) the same window becomes a card that collects the text. After the
stop it is an editor: **⌘↩** copies the text, **Esc** closes it. ⌃⇧T while it is
open copies the text and starts the next dictation.

| Situation | What happens |
|---|---|
| You switch to another app while talking | The text waits and goes in when you are back; if you don't come back, the editor opens |
| You type or click before the correction arrives | The text stays as typed, the corrected version is copied and the pill says so |
| The field changed the text itself (autocorrect) | the same |
| Nothing was understood | The pill says so, nothing is typed |

**Why the correction is careful.** Replacing text means deleting characters in
another app's window. `dictation::Insertion::revise` only does it when no key or
click came since the text went in (`InputWatch`), the same app is in front, and
— where the app shows its text — exactly our text stands before the cursor.
Typed text is always one line (`one_line`): a line break would run a command
in a terminal or send a chat message. The app in front is checked again before
every key event. Terminals show the screen, not the input, so there only the first two count and
the change is made with the backspace key (at most 800 characters).

**How the field is found.** `text_field::macos::focus` asks the system, then the
app in front. Electron apps keep their accessibility tree off until asked
(`AXManualAccessibility`); the dictation asks and looks again for 0.6 s.
`cargo test -p inspector-rust-core --lib dictation_focus_live -- --ignored --nocapture`
prints what the app in front reports; `dictation_types_live` (with
`--test-threads=1`) types into a TextEdit document and corrects it there.

**Settings → Dictation:** the language (German by default, English, automatic)
and **your vocabulary** — names and terms, separated by commas. They go to
Whisper as context (the first 400 characters) and to the AI correction.

### Which model

Measured 2026-12-31 with the engine's own decode on 70 recorded German
sentences (FLEURS, 870 s of speech), word error rate:

| Model | Errors |
|---|---|
| large-v3-turbo q5 (used) | 5.1 % |
| large-v3-turbo-german q5 | 5.2 % |
| large-v3 q5 (twice the size) | 5.6 % |

So a bigger or German-only model brings nothing; many of the remaining errors
are foreign names, which is what the vocabulary is for. Repeat it with
`cargo run --release -p transcribe-core --example wer -- <model.bin> <clips.tsv>`.

A dictation started with `transcribe --start` keeps its behaviour: preview in
the popup, then clipboard. macOS on Apple Silicon only, like all transcription.

## AI correction (v0.285.0)

Whisper mishears names, technical terms and words that sound alike. With an
AI provider set up under **Settings → AI** (the same choice the AI tasks use; without
an API key pick the installed Claude Code there), every finished transcript goes
through the model once — from the `transcribe` command, from the Finder's **Services** menu and
from dictation (`transcribe --start`). The model fixes what was evidently
misheard, judged from the context, plus punctuation and capitalisation. It
doesn't summarise, reorder or add anything.

- **Files:** the corrected text is written to `<name>.txt`; the text as heard
  stays next to it as `<name>.raw.txt` (only when something changed). The row
  in the panel says "AI is correcting…" and afterwards what happened.
- **Dictation:** corrected before it is copied, or in place at the cursor (see
  *Dictation by hotkey*). Hesitation sounds and stumbles go too. Song and room mode
  (`--song`, `--room`) are not corrected — that text is lyrics.
- **Safety net:** long texts go in chunks of about 6000 characters, each with
  the end of the previous one as context. An answer that is much shorter or
  longer than the input, empty, starts with chatter, or shares too few words
  with it (an answer to a dictated question) keeps the original chunk. If the provider fails, the transcript stays as heard and the row says
  why. A missing provider is named too ("no AI provider set up").
- **Privacy:** the text goes to the chosen provider. Switch it off under
  Settings → AI → *Correct transcripts with AI*.

Measured with Claude Code: "Rast" → "Rust", "gemörscht" → "gemergt",
"Gelaxy S24 ultra" → "Galaxy S24 Ultra", rest unchanged. A short
text takes about 2 s since v0.305.0 (11 s before): Claude Code runs without
plugins and personal settings for it. Live check:
`cargo test -p inspector-rust-core --lib transcript_fix_live -- --ignored --nocapture`.

## Formats: `--format txt|srt|vtt|md` (v0.294.0)

`--format` chooses what a run writes; repeat it or list several
(`--format srt --format vtt`, `--format srt,vtt`). Without it the run writes a
TXT, as before.

| Format | File | Content |
|---|---|---|
| `txt` | `clip.txt` | The text, one line per segment (AI-corrected) |
| `srt` | `clip.srt` | SubRip subtitles: numbered cues, times `HH:MM:SS,mmm` |
| `vtt` | `clip.vtt` | WebVTT subtitles: `WEBVTT` header, times `HH:MM:SS.mmm` |
| `md` | `clip.md` | Markdown: title, a line with language and length, one paragraph per segment (AI-corrected) |

All formats of one run share **one free name**: when `clip.srt` exists but
`clip.txt` doesn't, the run writes `clip 2.txt` and `clip 2.srt` rather than a
mismatched pair. Nothing is ever overwritten. When TXT isn't requested the
helper's TXT is only an intermediate and is removed (with the AI's
`.raw.txt` backup).

**Which text, which timeline.** Every subtitle cue is one of Whisper's
segments (a few seconds up to 15 s, cut at pauses) with that segment's start
and end in the file. **TXT and MD carry the AI correction**; **SRT and VTT keep
the raw text on its timeline**: the correction works on chunks of ~6000
characters and may move a word across a segment border, and a cue whose text
no longer matches its time is worse than an uncorrected one. A blank line
inside a cue is closed up, `-->` in the text is defused, a cue without length
is stretched to 0.5 s, and cues never overlap.

## Links (v0.294.0)

A YouTube, Instagram, TikTok, X, Facebook, Dailymotion or ZDF link instead of a
path is fetched with **yt-dlp** (audio only, `-x --audio-format m4a`, the same
code as the social download) into a private folder in the cache, transcribed,
and the results land in **~/Downloads** under the video's title
(`jawed - Me at the zoo.txt`). The download folder is removed afterwards.
Without yt-dlp the run stops with "Links need yt-dlp — brew install yt-dlp".
The row says "Downloading the audio…" meanwhile; Cancel takes effect once the
download is done.

## Dropping files

Drop audio or video files onto the transcription panel to transcribe them; the
popup stays open during the drag. Files that aren't audio/video are left out.
The flags in the search bar (`--format`, `--copy`, `--language`) apply to the
dropped files; a path typed there does not. While a run is going, a drop is
ignored.

## Speed, time left, copying

While a file runs, its line shows the progress, the **real-time factor**
(seconds of audio per second of wall clock — 3.0× means an hour of audio takes
20 minutes) and the **time left** (the audio still to do at that speed). A
finished file shows its factor over the whole run. Files whose length is
unknown (read through ffmpeg) fall back to the estimate from the progress
share.

A finished file has a **Copy text** button (the final, AI-corrected text →
clipboard and history). `--copy` does that right away for every finished file;
the button then reads "Copied". When a run writes more than one format, every
file is listed under the row — click one to show it in Finder.

## Results

The command checks the input and starts a background job. The overlay stays
open and the preview shows every file with its own progress bar, the percentage,
an estimate of the remaining time and, when done, the detected language and the
duration. Click a finished file to show its transcript in Finder.

Press Esc to close the view (or the whole overlay): the batch keeps running.
Type `transcribe` again while it runs to see the progress again — Enter does
not start a second run then. "Abbrechen" (click twice) stops the batch;
transcripts already written stay. When the batch ends while the view is closed,
a status message reports the result; macOS also shows a system notification.
A failed file does not stop the remaining batch.

The files are transcribed one after another, streamed: the audio is decoded,
resampled to 16 kHz mono, cut at pauses and each segment is decoded as it
comes — a long file never sits in memory. Progress moves after every segment.

Each transcript is UTF-8 plain text in the input folder, one line per segment:
`clip.mp4` becomes `clip.txt`. Existing files are never overwritten: subsequent
runs create `clip 2.txt`, `clip 3.txt`, etc. (gaps are reused). Output creation
is exclusive, including when runs finish at the same time; a failed write
removes its partial output. Repetition loops on silent or instrumental
passages are dropped (≥ 3 identical lines in a row), and the same filter as in
`meeting` removes Whisper's known silence phrases. Timestamps only in SRT/VTT
(per segment, not per word); no speaker labels, no translation.

Measured on an M1 Pro (large-v3-turbo q5): a 15-s segment decodes in ~1 s; the
German test sentence (5 s) as WAV and as M4A came back word for word.

## Troubleshooting

- **No media selected:** select the file(s) in Finder before opening
  Inspector, or specify a path.
- **"The speech model is not downloaded yet":** open `meeting` and download it.
- **"This format needs ffmpeg":** install it (`brew install ffmpeg`); Homebrew's
  locations are found when Inspector is launched from Finder.
- **Other languages:** only German and English are supported; use `--language
  de`, `en` or `auto`.
- **Video without audio:** that file fails; other files in the selection still
  run.
- **"Live transcription needs a Mac with Apple Silicon":** Intel Macs, Windows
  and Linux have no transcription.

## Implementation

`core/rust-lib/src/transcribe.rs` (arguments, Finder selection, the per-file
job), `live_transcribe.rs` (dictation and song sessions), `transcribe_client.rs`
(the helper process), `transcribe_out.rs` (the formats: one free name, moving,
removing the intermediate TXT). In the helper: `transcribe-core/src/file.rs`
(decoding via `ExtAudioFile`, ffmpeg fallback, segmentation, TXT naming; the
kept lines keep their segment times) and `pipeline.rs` (the live session).
Commands and events are JSON lines between app and helper
(`transcribe-protocol`); paths never go through a shell. `FileDone` carries
the segments since v0.294.0 (`segments`, optional — an older helper's answer
without them still reads, and then no subtitle is written). The renderers
(`render_srt`, `render_vtt`, `render_md`) and the never-overwriting writer are
in `transcribe-protocol/src/subtitles.rs`, so the helper's live test uses the
same code as the app.

Tests: `cargo test -p transcribe-core --lib file::` (segmentation, progress,
naming, Core Audio reading the fixture) and, with the model installed,
`cargo test --release -p transcribe-helper --test helper_protocol file_mode --
--ignored --nocapture` (WAV and an `afconvert`-made M4A end to end, each also
written as SRT and VTT with plausible times). `cargo test -p
inspector-rust-core --lib link_audio_download_live -- --ignored --nocapture`
downloads a 19-s video's audio (skipped without yt-dlp).

The Python worker (`openai-whisper`, `scripts/setup-transcribe.py`) used until
0.232 is gone; its virtual environment under
`~/Library/Application Support/InspectorRust/transcribe/venv` can be deleted.
