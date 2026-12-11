# vorlesen — read aloud, save as M4A / MP3

`vorlesen [text]` (aliases `speak`, `tts`) reads the typed text — or the
clipboard when nothing is typed — in German and English, and saves it as an
audio file. macOS only. Added in 0.293.0.

## Using it

- Type `vorlesen` (or `vorlesen <text>`). The preview shows what will be
  read: the cleaned text, the language per paragraph, the voice, the length
  and — for OpenAI — a cost estimate. **No sound while typing.**
- **Enter** starts reading; Enter again (or the Stop button) stops. Reading
  keeps going when the popup closes.
- **Save as M4A** / **Save as MP3** writes to `~/Downloads/<first words>-<time>.m4a|mp3`
  (never over an existing file — `name 2.m4a` …) and shows it in Finder.
- Text clips in the history get a **Read aloud** button in the preview.
- **Force a language** (0.295.0): `vorlesen --de <text>` or `vorlesen <text> --en`
  reads the WHOLE text in that language — no detection. Accepted: `--de`,
  `--deutsch`, `--german`, `--en`, `--englisch`, `--english` (any case), at the
  very start or end only; several in a row are fine, the last one read wins.
  Anything else (`--fr`, a flag in the middle, `--deutschland`) stays part of
  the text. A flag alone reads the clipboard in that language. The panel's
  language line says "German (forced)" / "Deutsch (erzwungen)". The Read aloud
  button under clips always detects.

## Text preparation (`tts/text.rs`, pure)

1. Markdown goes: headings, emphasis, inline code markers, HTML tags,
   blockquote markers. Links keep their text (`[Doku](url)` → "Doku"),
   images their alt text, bare URLs are read as "Link"/"link".
2. Fenced code blocks are left out entirely. Horizontal rules say nothing.
3. List items and table rows become sentences (a final full stop is added).
4. Each paragraph gets a language (below); abbreviations are written out per
   language (`z. B.` → "zum Beispiel", `usw.`, `bzw.`, `d. h.`, `ca.` …;
   `e.g.` → "for example", `i.e.`, `etc.`, `vs.` …). Numbers stay — both
   engines read them.
5. Consecutive paragraphs of one language form a run; runs are cut into
   pieces of at most 4000 characters at sentence ends (a sentence longer
   than that at spaces, a word longer than that hard).

## Language detection (`tts/lang.rs`, pure)

Per paragraph: function words (stop words that are NOT shared between the
languages), German letters (ä ö ü ß, +1.5 per word) and frequent trigrams
(+0.25 each). A difference under 0.75 is a tie and takes the app language —
headings, names and code-like lines land there. A mixed text switches voice
paragraph by paragraph.

A forced language (`--de` / `--en`) skips this step: the frontend
(`lib/tts.ts::parseTtsArg`) strips the flag and passes `lang` to
`tts_prepare` / `tts_play` / `tts_save`; Rust (`TtsLang::from_code`, anything
but "de"/"en" = detect) hands it to `text::plan_with`, which gives every
paragraph that language. Voice choice already goes by each piece's language,
so both engines follow without further code — the local `say` voice and the
OpenAI voice + `instructions`. The forced language is part of the cache key
(each piece's language is hashed). `TtsPlan.forced` tells the panel.

## Engines (`tts/engine.rs`)

| | OpenAI | macOS |
|---|---|---|
| Model / tool | `gpt-4o-mini-tts`, `POST /v1/audio/speech` | `/usr/bin/say` |
| Voice | per language, settings (default German `nova`, English `alloy`) | best installed per language, or the one picked in settings |
| Tempo | as an instruction (the model ignores `speed`) | `say -r` (185 wpm × speed) |
| Output | MP3 pieces, 3 requests at a time, joined frame by frame (only the first piece keeps its ID3 tag) | WAV pieces (22.05 kHz, 16 bit), joined with 350 ms silence |
| Paragraph pause | from the text | `[[slnc 450]]` |

- **Key**: the OpenAI key from Settings → AI providers (keychain account
  `ai-key-openai-v1`), sent only in the `Authorization` header — never in the
  URL, the body or a log.
- **Engine setting**: *Automatic* (OpenAI when a key is stored, else macOS),
  *macOS voices only*, *OpenAI only*. Any OpenAI failure (no key, HTTP
  error, network) falls back to the macOS voice; the panel names the reason.
- **Voice ranking (macOS)**: natural voices before novelty/Eloquence voices,
  then Premium > Enhanced > standard, then a curated list (Anna, Petra,
  Markus … / Ava, Zoe, Evan, Samantha …), then the locale (de_DE, en_US >
  en_GB). `say -v ?` is parsed; on macOS 27 the list carries no quality
  marks for the stock voices. Without a Premium/Enhanced voice the panel
  shows **Download voices** (opens System Settings → Accessibility → Spoken
  Content).
- **Cost estimate**: characters ÷ 14 per second ÷ speed = spoken seconds,
  × $0.015 per minute (OpenAI's published estimate for `gpt-4o-mini-tts`,
  checked 2026-12; the constant `PRICE_USD_PER_MINUTE`). It is an estimate.

## Files

- Rendered audio is cached in `~/Library/Caches/InspectorRust/tts/` (key =
  text, engine, voices, speed; the newest 8 files are kept), so play and
  save don't render twice.
- **M4A**: `afconvert -f m4af -d aac@44100 -b 128000` (plain `aac` at 22.05
  kHz refuses 128 kbit/s).
- **MP3**: OpenAI's MP3 is copied; the macOS voice needs `ffmpeg`
  (`brew install ffmpeg`, `libmp3lame -q:a 3`) — without it the button is
  disabled with that hint.
- Playback: `afplay` on the cached file, one at a time; quitting the app
  stops it.

## Settings → Read aloud

Keys `tts.engine`, `tts.cloud_voice_de|en`, `tts.local_voice_de|en`,
`tts.speed` (0.5–2.0), `tts.format` (`m4a`|`mp3`, the button offered first).

## Privacy

With OpenAI the text leaves the Mac; the panel says so whenever OpenAI will
read. Choose *macOS voices only* for private texts.

## Tests

Rust `tts::` (language detection with 30+ cases, text cleanup, chunking,
`say -v ?` parser against the real macOS 27 output in
`src/tts/fixtures/say-voices.txt`, voice ranking, MP3/WAV joining, request
building with the key only in the header, fallback with a fake transport,
file names). Live, ignored:
`IR_TTS_OUT=<dir> cargo test -p inspector-rust-core --lib tts_live -- --ignored --nocapture`
(local German + English into `<dir>`; the cloud test runs only with a stored
key). Frontend `lib/tts.test.ts`, `components/TtsPanel.test.tsx`.
