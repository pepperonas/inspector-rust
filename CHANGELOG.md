# Changelog

All notable changes to Inspector Rust are documented here.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [1.2.0] — 2027-01-02

### Added
- **Custom highlight colours** (`Settings → Appearance`): pick any primary highlight colour (selection bar, active tabs, buttons, caret) and any command highlight colour (search-bar commands, badges, calculator mode) from 8 curated presets or the native colour picker, with automatic WCAG luminance foreground contrast (`#ffffff` / `#111111`) and one-click reset to the active theme default. Synced across all windows and overlays.
- **Draggable collapsed overlay nub**: grab and drag the minimised popup pill (≥ 4 px movement) to move it anywhere on screen; a regular click expands the overlay as before.

### Changed
- **Apple Dark theme polish**: switched to opaque macOS dark charcoal (`#1c1c1e` / `#2c2c2e`) without unblurred bleed-through, removed harsh focus chrome on the search header, and aligned corner radius with the native macOS window shadow.

### Fixed
- Scoped global `:focus-visible` outlines to interactive controls so borderless search inputs and textareas never show a hard rectangular focus box.
- Mapped Tailwind's `dark:` variant to Inspector Rust's `data-theme` (`dark`, `apple-dark`, and OS-following `system`), moved popup `color-scheme` onto `.app-shell` (eliminating dark margin bleed on transparent WKWebView windows), synced theme & highlight colours to auxiliary overlay windows (`StatusToast`, `AlarmOverlay`, `BrightnessOverlay`, `WindowPalette`, `Record*`, `Dictation*`), and made the HTML preview iframe's `color-scheme` follow the active theme.

## [1.1.0] — 2027-01-02

### Added
- **Apple Dark theme** (`Settings → Appearance → Theme → Apple Dark`): seamless macOS dark appearance derived from the Apple design language, featuring translucent frosted-glass popup chrome (`backdrop-filter: saturate(180%) blur(30px)`), neutral charcoal/graphite surfaces (`#1d1d1f` / `#272729`), Apple System Blue accent (`#0071e3` / `#2997ff`), native `SF Pro` and `SF Mono` typography, subtle macOS focus rings and slim overlay scrollbars.

## [1.0.0] — 2027-01-02

First major release (1.0.0, moving past the Windows MSI 255 minor-version limit).

### Added
- `trim` audio-only export: video files in the inline media trimmer can now be saved directly as M4A audio (`<stem>-audio.m4a`) alongside lossless or re-encoded video trimming.
- Multi-word AND search across clipboard history and notes, with structured filter tokens (`type:image`, `type:text`, `type:file`, `type:html`, `type:rtf`, `has:note`, `is:pinned`) and full-database search fallback beyond the loaded window.
- Semantic and bilingual description fallback in search-bar command suggestions when no command keyword matches directly.
- Dedicated search bars inside Settings, Snippets and Notes panels, plus clickable rows in the Features overview that insert or open the matching command.
- macOS Pasteboard permission banner and Settings → Permissions status row when macOS returns "Always Deny" for clipboard access.
- React error boundary, delayed loading fallback, global `:focus-visible` keyboard ring and ARIA listbox/tablist semantics across the popup.

### Changed
- **Storage & Encryption:** Image clips are now stored with binary `v2:` AES-256-GCM BLOB encryption (~44% smaller than legacy double-base64 `v1:` payloads, fully backward compatible), RTF payloads are omitted from slim list queries, and text notes no longer duplicate their body into `content_data`.
- **SQLite & Backup Performance:** Enabled `busy_timeout`, 32 MB page cache, 256 MB memory-mapped I/O and in-memory temp store; dropped redundant indexes and added missing timesheet indexes with an indexed `UNION ALL` range query. Backup imports pre-encrypt outside the database lock in a single transaction, TOTP export avoids N+1 queries, and backup/sync hashing streams via SHA-256 instead of building multi-hundred-MB JSON DOMs.
- **Background & Startup Efficiency:** Moved the macOS `CGEventTap` for text expansion onto its own `CFRunLoop` thread off the main UI run loop; moved heavy IPC commands (`search_history`, snippet/TOTP import-export, notes, timesheet, disk space) to `spawn_blocking`; parked idle scheduler/sync/ADB/backup threads; unloaded the idle U2Netp ONNX session after 5 minutes; deferred startup cleanup off the main thread.
- **Frontend Responsiveness & Bundle:** Split lazy component stylesheets out of the core CSS bundle (117 KB → 105 KB), decoupled the 172 KB command documentation catalogue from startup via dynamic import, skipped i18n initialization on zero-text overlays, replaced per-keystroke snippet IPC queries with in-memory filtering, and halted hidden-window timers and idle `requestAnimationFrame` loops.
- **Usability:** Pressing `Esc` in the History tab now follows a predictable two-step flow (clear search filter first, then close the popup); `ScreenshotEditor` asks before discarding unsaved annotations on `Esc`; `TasksPanel` supports keyboard arrow navigation; `SnippetsPanel` drops the redundant double confirmation on delete; `TimesheetPanel` reports cleanup results inline.
- **Product Website:** Complete redesign of `inspector-rust.celox.io` following the celox corporate design with self-hosted fonts, light/dark theme toggle, interactive category-filtered gallery and collapsible feature catalogue.

### Fixed
- Fixed preview panel lockout when navigating to non-command rows while a command trigger stayed active, and marked strict no-argument commands (`ip`, `db`, `clean`, `clock`, `lock`, `mute`, `uptime`, `reboot`, `shutdown`) so trailing arguments are rejected cleanly.
- Fixed invisible pin and bookmark icons on selected history rows, missing image dimension checks before full decode, `paste_snippet` lookup by ID, and remaining untranslated strings in `BenchPanel` and `App`.

## [0.305.0] — 2026-12-31

### Added
- `ts` is a short name for `transcribe`.
- Dictation by hotkey types at the cursor while you speak: every finished sentence goes in as soon as it is recognised, the words still being spoken show in the overlay. After the stop the AI corrects the whole text in context and the correction replaces what was typed. The clipboard is no longer touched; the text is in the history.
- Without a text field in focus (or in a password field) the text collects in a small window instead. After the stop it can be edited; ⌘↩ copies it, Esc closes it. Text also ends up there when you switch to another app and don't come back.
- Settings → Dictation: the spoken language (German by default) and your own vocabulary — names and terms that the recognition and the AI correction then spell right.
- Optional macOS [Finder Quick Action](./docs/macos-services.md#extract-audio-in-finder) to extract the first audio track from one or more videos as M4A. Requires FFmpeg and separate installation.

### Changed
- Dictation by hotkey is now ⌃⇧T (was ⌃⇧⌥D). The Timesheet moved to ⌃⇧⌥H. Bindings you set yourself stay.
- Dictation always listens for German unless set otherwise, instead of guessing between German and English, and waits a little longer at a pause before it closes a sentence.
- With Claude Code as the AI provider, a correction takes about 2 s instead of 11 s for a short text: it runs without plugins and personal settings.
- The correction refuses an answer to the text (a dictated question or instruction) and keeps the original.

### Fixed
- The first words of a dictation were lost while the speech model loaded (up to 10 s after a start). Recording now begins at once.
- The focused text field is found in apps where macOS refuses the system-wide question; the text expander profits too.

## [0.304.0] — 2026-12-15

### Changed
- `music` export: quiet tracks now reach −14 LUFS. A soft look-ahead limiter holds the true peak at −1 dBTP and takes away at most 6 dB; a very peaky track stays a little quieter instead of sounding squashed. On by default, switchable in the export section (off = the previous single gain). Loops are limited across their seam, so the loop point stays click-free. The receipt states the limiter's largest gain reduction.

## [0.303.0] — 2026-12-15

### Added
- Dictation by hotkey: ⌃⇧⌥D (Settings → Global shortcuts) starts a microphone dictation from any app without opening the popup. A small pill at the bottom of the screen shows the level, the time and a stop button; it never takes the focus and only catches clicks while the pointer is over it. The button or the same keys again stop the recording, and the recognised text is inserted at the cursor (it is also on the clipboard).

## [0.302.0] — 2026-12-15

### Fixed
- BPM detector, equalizer and disco now measure the tempo on the native audio stream with sample-count time instead of reading an analyser once per animation frame. The tempo no longer depends on the frame rate, and a busy screen no longer delays the lock. The tempo is now the mean of the intervals near the median: 174 BPM reads 174 instead of 175.8.

## [0.301.0] — 2026-12-13

### Added
- `music` file modes can now export: the similarity check is calibrated. A variant under both thresholds is cleared (✓) and exports like a text-mode variant; a variant that is too close stays blocked.

### Changed
- The melody of the similarity check comes from a contour tracker that follows the top line of the mix through held notes (93 % of the notes right on the calibration tracks, the old per-beat rule 81 %). Melodies are compared as note lines in any key and octave, not as pitch classes; a held note counts as a note, not as a matching step.
- Calibration uses four synthetic sets: one sets the thresholds, three check them, one of which was made only after the method was fixed. Every copy and every foreign track keeps a margin of at least 0.05 from its threshold.

### Fixed
- A Python docstring ending at the end of a text line hid the code after it from the source checks that keep the analysis process free of PyTorch.

### Known limitations
- Variants checked by an earlier version stay blocked. A job repeated from the library keeps its old template measurement and is never cleared — start a new job from the template file.
- The calibration tracks are synthetic; on real music a quiet or heavily syncopated melody, or a copy in a different rhythm, can be missed. The receipt states the check as a residual risk.

## [0.300.0] — 2026-12-11

### Added
- `music` export (stage 4 of the music feature): every finished text-mode variant can be exported as WAV (48 kHz, 24-bit, stereo), M4A (AAC 256 kbit/s) or MP3 (320 kbit/s, when the installed ffmpeg has libmp3lame) into Downloads — never overwriting an existing file. The audio is normalised to −14 LUFS (ITU-R BS.1770-4) with the true peak at most −1 dBTP; when the peak would go higher the gain is lowered instead of limiting, and the loudness actually reached is recorded.
- Seamless loops: the export can cut 4, 8, 16 or 32 bars on the variant's own bar lines (its beats are measured once on request) with a 30 ms equal-power crossfade into the material after the loop's end, so it repeats without a click. Loops are WAV only, because AAC and MP3 leave a gap at the seam.
- Licence receipt: every export writes `<name>.license.json` next to the audio — model and licences, prompt, seed, tempo, key, loudness, loop, the template's file name and hash for file modes (never its path or audio), and the copyright notice in English and German. Optionally also as an HTML or PDF page.
- `music library` lists earlier jobs with prompt, date, seed and playback; each variant can be exported from there, a star keeps a job from the automatic clean-up, delete asks twice, and "Same seed again" queues the job again with exactly the same parameters.

### Known limitations
- File-mode variants stay blocked from export: the melody part of the similarity check is still not calibrated (see 0.299.0).
- Generated tracks often end quieter than −14 LUFS (a test render: −19.3 LUFS): the model's output already peaks near −1 dBTP and the export lowers the gain rather than limiting. The receipt states the loudness reached.

## [0.299.0] — 2026-12-11

### Added
- `music` file modes (stage 3 of the music feature): `--like <file>`, `--meta <file>`, a file dropped on the popup or "Use Finder selection". The first Enter analyses the template on this Mac in a separate process — tempo, key, loudness, energy, brightness and, for `--like`, its sections (intro, build, drop, breakdown, main, outro) shown as a timeline — and builds an editable prompt from those numbers; the second Enter generates. The template's audio, path and name never reach the generator. M4A, AAC, MP4 and CAF files are converted to a temporary copy for the analysis, which is removed afterwards.
- Similarity check: every variant of a file-mode job is compared with the template — melody and harmony over all transpositions, in 32-beat windows that tolerate a missed beat — and gets a badge. A variant that is too close is marked with its score. Export (next version) is allowed only for variants the check clears; the reason shows under each blocked variant.

### Changed
- The residual-risk notice ("no copy check with a style text") now shows in text mode only.

### Known limitations
- The melody part of the similarity check did not reach the required safety margin on the held-out calibration set, so it is not marked as calibrated: no file-mode variant is cleared yet and their export stays blocked. Copies are still flagged as too close.

## [0.298.0] — 2026-12-11

### Added
- `music` generates tracks from a style text (macOS on Apple Silicon, stage 2 of the music feature). Typing fills the form — style, tempo (`122 bpm`), key (`a minor`, `am`, `a-moll`, `es-dur`), length (`90s`, `2:30`, `2min`, 10–150 s), variants (`x3`, 2–4) and a random or fixed seed — and the fields stay editable. Enter or Generate starts a job; nothing runs while typing. The model loads once per job, the variants are generated one after another on the Apple GPU and appear side by side with a waveform, a player (no autoplay), the seed, the generation time and the real-time factor. "Same seeds again" repeats a job with identical parameters. Jobs keep running when the popup closes (a toast says when they are done), can be cancelled, and up to three wait in a queue. An estimate uses the last measured speed.
- Guards for the music engine: a job starts only with 4.5 GB free disk, without critical memory pressure and while no transcription or setup runs; a running job stops when free disk drops under 3 GB or the helper uses more than 14 GB of memory. Generated variants stay in a library folder capped at 1.5 GB (the oldest unstarred jobs are removed first).

### Security
- The music engine setup no longer runs unpinned code: the Python build backends (hatchling, setuptools) are now part of the hash-locked environment, and the ACE-Step source and the helper are installed without build isolation and without an index, so nothing is downloaded without a pinned hash.

## [0.297.0] — 2026-12-11

### Added
- `music` (alias `musik`, macOS on Apple Silicon) — first stage of licence-safe local music generation with ACE-Step 1.5. Typing the command shows whether the engine is set up; Enter or "Set up" installs it on first use: a private Python 3.12 environment from a hash-pinned lock, the pinned ACE-Step source, the helper and the model weights (6.3 GB, checked against a sha256 manifest). Weights that are already on the Mac are hashed and reused instead of downloaded again. Every step shows progress, Cancel stops the running step, and a cancelled or failed setup continues where it stopped (downloads resume). A final check confirms that PyTorch sees the Apple GPU. Nothing runs while typing. Generating tracks arrives in the next version.
- Settings → Music generation: state, space used by the environment and the weights, set up / repair, and removing the environment (two clicks; the weights stay).
- A licence audit of every package in the music environment ships in the repository (`music-helper/licenses.json`); tests keep it in step with the lock and refuse non-commercial or GPL licences and the MusicGen/Essentia packages.

## [0.296.0] — 2026-12-11

### Added
- SoundCloud downloads: a `soundcloud.com` link (also `www.`, `m.` and `on.soundcloud.com` share links) gets the download row and preview like the other platforms. SoundCloud has no video, so only "Download audio" is offered and Enter downloads the audio as M4A (SoundCloud streams AAC, so it is a remux, not a re-encode). The share tracking (`?si=…&utm_…`) is removed from the link; other parameters stay. The optional trim works for a single track.
- SoundCloud sets: the preview shows the set's title, track count and total length and offers "Download set (N tracks)" — every track as M4A, one after another, into `~/Downloads/<Set name>/`, with "Track 3 of 12" progress. A failed track does not stop the rest, "Retry failed" re-runs only those, the popup stays open while the set runs and Finder opens once at the end. A user's track page works the same way; a page that lists playlists asks you to open one set.
- The link grabber picks up SoundCloud links and expands sets into their tracks. The audio switch is offered when every link can be audio (YouTube, SoundCloud); SoundCloud always comes back as audio, also in a video batch.

### Fixed
- A SoundCloud upload was named `Uploader - Artist - Track`: yt-dlp reports the uploader as artist and the title as track there. When those fields only mirror the upload, the name now comes from the title.
- The link grabber deduplicated links before cleaning them, so one SoundCloud track shared twice (two different `?si=` tokens) was listed twice.

## [0.295.0] — 2026-12-11

### Added
- `vorlesen --de` / `vorlesen --en` (also `--deutsch`, `--german`, `--englisch`, `--english`, any case) force one language for the whole text: no per-paragraph detection, that language's voice reads everything — on both engines (the macOS voice, and the OpenAI voice with its instructions) — and abbreviations and the word for links follow it. The flag counts at the very start or the very end of the text; an unknown flag or one in the middle stays part of the text. A flag alone reads the clipboard in that language. The preview says "German (forced)" / "English (forced)" instead of the detected languages, and Tab offers the two flags. Without a flag nothing changes; the Read aloud button under text clips stays automatic.

## [0.294.2] — 2026-12-11

### Fixed
- AI tasks: two scripts starting at the same moment could be written to the same temporary file, so one task ran the other's script and its cleanup deleted the other's file. Each script now gets a file of its own (sequence number in the name, never overwrites an existing file). This was also the cause of two runner tests failing now and then in the full test run.

## [0.294.1] — 2026-12-11

### Changed
- The footer sleep button explains itself. It shows the current state in words — "Normal", "Mac stays awake" or "Screen stays on" — with a small arrow, and a click opens a menu instead of silently switching to the next mode. The menu lists the three modes with one line each on what they do; the tick marks the mode this app is set to. When another program (for example a `caffeinate` started by Claude Code) or the power settings keep the Mac awake, the menu names them under "Also kept awake by" and says that the options do not switch these off. Arrow keys, Enter and Esc work in the menu; Esc closes only the menu.

## [0.294.0] — 2026-12-11

### Added
- `transcribe --format txt|srt|vtt|md` (repeat it, or list several: `--format srt,vtt`). SRT and WebVTT subtitles carry the time of every transcribed line; the Markdown transcript has a title, a line with language and length, and one paragraph per line. All formats of one run share one free name next to the source and nothing is ever overwritten. TXT and Markdown carry the AI correction; the subtitles keep the raw text on its timeline, so no cue's text drifts away from its time.
- `transcribe <link>`: a YouTube, Instagram, TikTok, X, Facebook, Dailymotion or ZDF link is fetched with yt-dlp (audio only) and transcribed; the results go to Downloads under the video's title. Without yt-dlp the panel says how to install it.
- Drop audio or video files onto the transcription panel to transcribe them; the popup stays open during the drag, and the flags typed in the search bar apply.
- The panel shows each file's speed as a real-time factor and the time left, computed from the audio already done.
- A finished file has a "Copy text" button; `--copy` copies the text right away. When a run writes several formats, each file is listed and opens in Finder on click.

### Changed
- The transcription helper's answer for a finished file now carries the timed lines (an addition to the protocol; an older answer without them still reads).

### Fixed
- Restored `automation_save` in the committed source: its signature and doc comment had been split apart in an earlier commit, so a clean checkout did not compile; the working tree was correct.

## [0.293.0] — 2026-12-10

### Added
- New command `vorlesen` (aliases `speak`, `tts`, macOS): reads the typed text, or the clipboard, aloud. While you type, the preview shows the cleaned text (Markdown, code blocks and links removed; a URL is read as "link"), the language per paragraph (German or English, detected automatically; a mixed text switches voice per paragraph), the voice, the length and, for OpenAI, a cost estimate. Sound starts only on Enter or the play button; Enter again stops, and reading continues when the popup closes.
- Two engines: OpenAI's `gpt-4o-mini-tts` (uses the OpenAI key from Settings → AI providers, sent only in the request header; the panel says that the text goes to OpenAI) and the macOS voices (the best installed voice per language: Premium before Enhanced before standard; a "Download voices" button opens the system's voice settings when none of the better voices is installed). "Automatic" uses OpenAI when a key is stored, else macOS; any OpenAI failure falls back to the macOS voice and says why.
- Save as M4A or MP3: the file goes to Downloads (never over an existing one) and is shown in Finder. MP3 with the macOS voice needs ffmpeg; the button says so when it is missing.
- Text clips get a "Read aloud" button in the preview.
- Settings → Read aloud: engine, voices per language and engine, speed, the format offered first.

## [0.292.0] — 2026-12-10

### Added
- The preview of an automation (its keyword, for example `wa hello`, or `auto <name>`) now reorders the steps: drag a row by its handle, or press ⌥↑/⌥↓ for the selected step — this works while the search field keeps the focus. The new order is saved once per move, about 300 ms after the last one; a failed save is shown and the stored order comes back. ⌘Z undoes the last move, "Open in the editor" opens the automation in the editor, and Enter right after a move runs the new order (a pending save is written first). Moved rows glide into place.
- `auto <name>` naming a stored automation shows that preview instead of the list; Enter runs it.

## [0.291.0] — 2026-12-10

### Added
- Automations can carry their own keyword (editor field "Keyword": 1–16 lower-case letters or digits). Typing it in the search bar, for example `wa hello world`, shows a red command row above app hits and a preview of the steps; Enter runs the automation. The text after the keyword replaces `{text}` in its Paste steps (button "Insert {text}" in the editor) — only for that run, the stored automation never changes. A paste text without `{text}` stays fixed, `{{` and `}}` give literal braces, and an automation with `{text}` does not start without a text. Keywords that are built-in commands, aliases, hidden triggers or already used by another automation are refused. Partly typed keywords are suggested like other commands.
## [0.290.1] — 2026-12-10

### Fixed
- The screenshot editor, recording editor, Android workbench, audio swap and trim windows no longer show white edges in dark mode: they now have a page background and colour scheme, follow the app's theme setting (not only the system's), and their title bar uses the same theme.

## [0.290.0] — 2026-12-09

### Added
- Automations: a point picked inside another app's window is pinned to that window. The run finds the app's front window again and measures from the corner nearest to where the point was picked, so moving or resizing the window (a chat window, a browser) no longer breaks the step. Untick "Pin to the … window" for a fixed screen point. A closed or too small window ends the run instead of clicking beside it.
- Automations: new step "Bring app to front" — launches or activates an app and waits (up to 8 s) until it is in front. The editor offers it as soon as the points live in one app.
- Automations: the app guard ("only while this app is in front") can now be set in the editor. When the steps bring the same app to the front themselves, the guard protects only the steps after that, so other apps can be used between runs.

## [0.289.0] — 2026-12-08

### Added
- Automations (`auto`, alias `automation`, macOS): small step lists — click at a point, move the pointer, paste a text, press a key, wait, or run any action of the library — repeated a given number of times or until stopped, with a pause between runs (at least 200 ms). Points are picked with the loupe and stored with their display; a point on a display that is not connected stops the run instead of clicking elsewhere. Esc always ends a run and is swallowed, so it never reaches the app being typed into; moving the mouse yourself ends it too (can be switched off), a time limit is optional. A toast shows the progress and why the run ended. `auto <name>` + Enter starts one directly.
- "Automate…" under a text clip or typed text opens the editor prepared with: click into the field, paste the text, press Enter.
- The eyedropper loupe has a point mode that shows screen coordinates and returns the clicked position.

## [0.288.0] — 2026-12-08

### Added
- Shell in the Android workbench (`adb shell`): one session on the phone that keeps its state (`cd`), Enter runs a line, ↑↓ walks a history remembered per phone, quick commands, root when the phone has `su`. A running command cannot be interrupted, because adb runs without a terminal here; Restart ends the session.
- Settings browser (`adb einstellungen`): Android's system, secure and global settings, searchable by key and value. Click a value to change it; the phone's stored value is read back, so a refused change is visible. New settings and delete (two clicks). Every change of the session is listed and can be undone.
- Network & ports (`adb ports`): the phone's addresses; port forwarding Mac → phone (to a port or an abstract socket) and phone → Mac, added and removed in place; Chrome and WebView DevTools sockets with one-click forwarding to a free Mac port and the steps for chrome://inspect.

## [0.287.1] — 2026-12-07

### Security
- Opening a file from the phone no longer launches apps, scripts, installers or link files: those are only shown in Finder, and every opened file is marked as downloaded (quarantine), so Gatekeeper checks it like a browser download.
- Root downloads are staged in a private, randomly named folder owned by the adb user instead of a world-readable copy, and the folder is removed on every path, including a failed copy.

## [0.287.0] — 2026-12-07

### Added
- Files in the Android workbench (`adb dateien`, or the Files tab): browse the phone with breadcrumbs, quick jumps and the keyboard; download to Downloads, open a file with its Mac app, upload by button or by dropping files from Finder, new folder, rename, delete. Transfers show progress and can be cancelled; a cancelled transfer leaves no half copy behind.
- Nothing on the phone is overwritten: an upload whose name is taken becomes `name 2.ext`, a new folder or rename onto an existing name is refused. Storage roots and the top level can never be deleted or renamed.
- With root (`su` on the phone) file actions also work outside shared storage; downloads are copied to `/data/local/tmp` first, because adb cannot read root-only files.

## [0.286.0] — 2026-12-07

### Added
- The Android workbench: a separate window for longer work, opened with `adb logcat`, `adb werkbank` or the Workbench button in the `adb` popup. It survives the popup closing.
- Logcat in the workbench: the phone's logs live, with buffers (main, system, crash, events, radio), a minimum level, an app filter that follows the app's process ids, tag, text or `/regex/`, "crashes only" with stack traces kept under their exception, search with next/previous, pause, clear and save to Downloads. Filters also apply to lines already received; the last 50,000 lines are kept.

## [0.285.0] — 2026-12-07

### Added
- Transcripts are corrected by AI: words the speech recognition misheard (names, technical terms, words that sound alike) are fixed from the context, along with punctuation. It works for `transcribe`, the Finder's Services menu and dictation, with the AI provider set up under Settings → AI. Nothing is summarised or reworded; long texts go in chunks, and an answer that doesn't look like a correction is ignored.
- Transcribed files keep the text as heard next to the corrected one as `<name>.raw.txt`.
- The transcription panels show "AI is correcting…" and afterwards what the correction did, or why it was skipped.
- Settings → AI → "Correct transcripts with AI" (on by default; it names the provider the text goes to).

## [0.284.0] — 2026-12-07

### Added
- `adb` (second name `android`) is rebuilt around five views on numbered chips (⌘1–⌘5): Device, Controls, Remote, Apps, Connect.
- Controls show what the phone reports after every change. New: mobile data, auto brightness, dark mode, screen timeout, rotation, font size, stay awake on the charger, ring and alarm volume, developer options (layout bounds, GPU overdraw, show touches, pointer location, animation speed), demo mode for clean screenshots, and a battery and doze simulation with one reset button.
- Mirroring through scrcpy: screen or camera, sound, recording to Downloads, phone screen off, a single app on its own virtual display, and keyboard and mouse as real devices. Without scrcpy the panel shows how to install it.
- Restart menu (normal, recovery, bootloader), each needing two clicks.
- Remote: media keys, notifications and quick settings, and opening a link on the phone (a link on the Mac clipboard is offered).
- Apps: version and dates, enable or disable, background restriction, permissions changed one at a time, saving the APK with all its split files, and uninstalling while keeping the data.
- Installing apps: drop .apk, .apks or .apkm files, several split APKs or a folder anywhere on the panel, or pick them. Install errors are explained in a sentence.
- The device view adds CPU load, battery health and technology, and copyable serial and build.
- Typed words open a view or run an action on Enter: `adb steuern`, `adb spiegeln`, `adb installieren`, `adb neustart`, in German or English.

### Changed
- The Wi-Fi view is now part of Connect, under "Other ways".

## [0.283.0] — 2026-12-06

### Added
- `alarm` takes a day: `alarm morgen 7:30`, `alarm fr 9`, `alarm 24.12. 18:00`, `alarm 2026-12-24 18:00`, `alarm in 2h`. A date without a year that has passed means next year; impossible dates (30.2.) and moments already past are refused and named.
- Timers and alarms take a name after the time: `timer 25min Tee`, `alarm 7:30 Zahnarzt`.
- `timer` reads `1h30m` and `10:00` (minutes:seconds).
- While you type `timer` or `alarm`, the preview shows the moment it understood, how far away it is, and every running timer and alarm with a live countdown and a cancel button.
- `wecker` is a second name for `alarm`.

## [0.282.0] — 2026-12-06

### Fixed
- An alarm rang late after the Mac had slept: the waiting time was counted on a clock that stops during sleep. One scheduler now checks the real time at least every five seconds, so an overdue alarm rings within seconds of waking.

### Added
- Timers and alarms survive a restart of the app. One that came due while the app was closed rings at the next start and says when it should have rung.

## [0.281.3] — 2026-12-06

### Fixed
- The captions pane recognises its named looks again: the font name was compared in lower case on one side only, so no look (Classic, Bold, Minimal, Light) ever showed as active.

### Tests
- 108 new unit tests (8014 in total): caption contrast, plates, looks and clamps; copy feedback; the `gestures` argument; adb parsers, validators, command forms, pairing and remembered phones.

## [0.281.2] — 2026-12-06

### Security
- Inspector Rust's own reconnect of remembered Android phones is now off by default and explains why: the serial-number check catches mix-ups but not a device that deliberately repeats the serial from the advertised name. adb's built-in reconnect is unaffected.
- The reconnect checks the serial against the name that led to the connection, and skips an address advertised under more than one name.

## [0.281.1] — 2026-12-06

### Security
- Reconnecting a remembered Android phone now checks that the device reports the hardware serial in its mDNS name (`ro.serialno`) and disconnects it otherwise — mDNS names are unauthenticated, so another device in the Wi-Fi could have claimed a remembered phone's name.

## [0.281.0] — 2026-12-06

### Added
- **Pair an Android phone by QR code** (`adb pair`): the panel shows a QR code; scan it on the phone under Developer options → Wireless debugging → *Pair device with QR code* and Inspector Rust finds the phone over mDNS, pairs and connects by itself. The six-digit pairing code works as a fallback, and a rejected code is explained.
- **Remembered phones**: paired phones are kept by their mDNS name and reconnected when they show up in the Wi-Fi, even though their port changes. Rename, forget and switch reconnecting off under Settings → Android (adb).

### Changed
- A phone that adb lists twice (by address and by mDNS name) shows once in the device picker; with nothing connected, `adb` opens on pairing.

## [0.280.0] — 2026-12-03

### Added
- **Inline media trimmer in the preview** (`trim [path]`): automatically loads the video or audio file selected in Finder right inside the popup's preview column with live `<video>`/`<audio>` playback, a 96-bar audio waveform timeline, draggable Start/End handles with live frame scrubbing, `I`/`O` cut-point shortcuts, 2-second start/end preview, and lossless or frame-accurate non-destructive export.
- **NoSpeaker classical & anthem presets**: added Vivaldi's *Four Seasons — Spring* Allegro theme and the *Italian National Anthem* (*Fratelli d'Italia* marching chorus) to the trackpad player.

## [0.279.0] — 2026-12-03

### Added
- **NoSpeaker** (`nospeaker [text]`, macOS): plays tones, melodies, beats, and formant-synthesised speech directly through the MacBook Force Touch trackpad actuator via `MultitouchSupport` (even when muted), with an inline Start/Stop player and live frequency/progress display in the right preview overlay.

### Improved
- **Faster macOS OCR**: skips redundant warm-up round-trips when the `ir-ocr` helper is already warm, yields warm-up retries immediately when a real OCR arrives, downscales oversized images above 2400 px, and preserves the signed `ir-ocr` binary across app rebuilds so Vision's compiled model cache stays warm.

## [0.278.0] — 2026-12-03

### Added
- **Convert WebP & SVG to PNG** (`2png` command and macOS service **IR: Convert to PNG**): converts WebP, SVG, JPEG, GIF and BMP files into sibling PNGs (`<name>.png`, or `<name> 2.png` if the name is taken). SVGs are rasterised locally with system fonts via `resvg` — no external tools required. Works on the Finder/Explorer selection or an explicit file path.
- **Philips Hue lamp reordering**: drag lamps by their grip handle, click the up/down buttons on hover, or press `Alt+↑` / `Alt+↓` while focused to sort lamps in the Hue panel; the custom order persists across sessions while "All lamps" stays pinned at the top.

## [0.277.1] — 2026-12-01

### Security
- A bindings file from elsewhere can no longer bring an "open" action with a local file or program that runs without a look: such rules are imported switched off, and the import says how many.

## [0.277.0] — 2026-12-01

### Added
- **Cheat sheet** (`cheatsheet` / `spickzettel`): every gesture, keyboard rule, mouse rule, modifier key and Logitech button on one page, filtered by the words after the keyword. **PDF** prints the shown rows; **Export** saves all bindings as one file, **Import** reads such a file on another Mac — everything is checked first, and scripts in it stay unapproved until read on that Mac.

## [0.276.0] — 2026-12-01

### Added
- **Modifier keys** (Settings → Modifier keys, macOS): tap ⌘, ⌥, ⌃ or ⇧ twice to run an action (everywhere or in one app); Caps Lock as a hyper key (⌃⌥⇧⌘ while held, alone = Esc if wanted); move or resize the window under the pointer by holding a modifier combination and moving the mouse.

## [0.275.0] — 2026-12-01

### Added
- **Pinch and rotate** as gesture triggers: pinch in, pinch out, rotate left, rotate right, each with 2–5 fingers, once per touch. Only active while a binding uses them.

## [0.274.0] — 2026-12-01

### Added
- **New trackpad triggers** for gesture bindings: a one-finger tap in each of the four corners, a double tap with 3–5 fingers, and (macOS) a physical click with 3–5 fingers. They only act while a binding uses them; existing gestures are unchanged.

## [0.273.0] — 2026-12-01

### Added
- **Mouse rules** (Settings → Mouse rules, macOS): a mouse button or a wheel step — alone or with Ctrl, Alt, Shift, Cmd — runs an action from the shared list, everywhere or only in one app. Works with any mouse; wheel left / right covers a thumb wheel. Trackpad scrolling never runs a rule.

## [0.272.0] — 2026-12-01

### Added
- **macOS services for folders**: IR: Count Lines of Code, IR: Disk Usage, IR: Repository Statistics (each opens the popup on that folder) and IR: Terminal Here.
- **macOS services for selected text**, in the Services menu of every app: IR: Translate, IR: QR Code, IR: Save as Snippet (opens the snippet editor with the text), IR: Save as Note.

## [0.271.0] — 2026-12-01

### Added
- **More macOS services** in the Finder's Services menu. For audio and video: IR: Transcribe, IR: Identify Song, IR: Replace Audio (video), IR: Trim. For pictures: IR: Optimise Image, IR: Halve Image, IR: Cut Out Subject, IR: Recognise Text, IR: Open in Editor.
- The trim window opens directly on the file a service hands over.

## [0.270.0] — 2026-12-01

### Added
- **macOS services.** The Finder's context menu (Services) now has "IR: Create PDF" for text, Markdown, HTML, Word and spreadsheet files and "IR: Get Lyrics" for audio files. macOS shows each entry only for files it fits; entries can be switched off or given a shortcut in System Settings → Keyboard → Keyboard Shortcuts → Services. Settings → macOS services lists them.
- **Lyrics for an audio file**: taken from the file if it carries them, else from the catalogue by the file's title and artist, else by recognising the song from the file. The result is a text file next to the audio file and on the clipboard.

### Changed
- `2pdf --smart`: a table may now be cut between rows (the head repeats) even when it would fit on one page, if that fills a page that would otherwise stay largely empty. A table-heavy 20-page document came out at 18 pages; the README at 75 instead of 102.
- `2pdf --smart`: the room left under the last table row that fits no longer counts as empty space, so the page before such a table is filled instead of ending early.

### Fixed
- `2pdf`: a document whose headings contain umlauts or other non-ASCII letters gets its PDF outline (bookmarks) again.
- `2pdf`: a narrow table column no longer breaks its words letter by letter. Table cells break at word boundaries; links and code in cells still break anywhere.

## [0.269.0] — 2026-11-30

Second step of the BetterTouchTool programme: shortcuts of your own.

### Added
- **Keyboard rules** (Settings → Keyboard rules, or `settings key rules`): record a shortcut, pick an action, choose where it applies. The action list is the one gestures and mouse buttons use — window layouts, media keys, app functions, scripts, pasted text, sequences, or sending another shortcut (remapping).
- A rule can apply everywhere or only while one app is in front (macOS). A rule for one app leaves the keys alone in every other app.
- Saving refuses a shortcut the app already uses, two active rules on the same shortcut in the same place, and rules that would trigger each other. The other shortcut fields of the app refuse the shortcut of a rule in the same way.
- Rules travel with device sync; scripts, pasted text and menu clicks from another Mac need the one-time approval here before they run.

## [0.268.2] — 2026-11-30

### Security
- `2pdf` and HTML files: a closing tag that is not followed by a letter (`</ …>`) is read as a comment, as browsers do.

## [0.268.1] — 2026-11-30

### Security
- Rules from another Mac: pasted text and menu clicks now need the same one-time approval as scripts before they run here. The approval dialog approves a rule only if it is still exactly what the dialog showed.
- `2pdf` and HTML files: the filter now ends tags and comments the way a browser does (a quote only opens a value after `name=`; `--!>`, `<!-->` and `<!…>` end as in the HTML standard), so nothing can hide behind a tag the filter reads differently.

## [0.268.0] — 2026-11-30

First step of bringing BetterTouchTool's functions into the app: one library of actions for trackpad gestures and mouse buttons (keyboard shortcuts follow).

### Added
- **Many more actions for gestures and mouse buttons**, in one grouped list:
  - **Arrange window**: maximize, halves, quarters, thirds and two thirds, center, next display, previous size.
  - **System and media**: Mission Control, windows of this app, show desktop, Launchpad / Apps, lock screen, display off, play / pause, next and previous track, brightness up and down.
  - **Apps**: hide or quit the frontmost app, switch to the last app, click a menu item by its path (`File > Export > PDF…`).
  - **Keys, mouse, text**: middle click, right click, insert a text, insert a snippet.
  - **Automation**: shell command, AppleScript, and several actions in a row (up to eight steps with an optional pause).
- A shell command or AppleScript only runs on the Mac where it was saved in the editor. A rule that arrives through device sync or a backup has to be opened and saved once before its script runs.

### Changed
- **Footer: one sleep control with three clear states** instead of the `dark` button plus a badge with five wordings. It shows **normal** (the display goes dark and the Mac sleeps), **Mac awake** (the Mac stays awake, the display may go dark) or **display on** (display and Mac stay on) — each with its own icon and colour. The stronger state wins whoever causes it; a display held on by another program (a video player, a call) or by the power settings is now recognised. The tooltip names the cause, a countdown shows when only a time limit holds the Mac, and a click steps Inspector Rust's own setting: normal → Mac awake → display on → normal.
- The action list of the gesture editor and of the Logitech buttons is the same list, sorted into groups.

### Security
- `2pdf` and HTML files: a `>` inside a quoted attribute no longer ends a tag for the filter, and a `<meta>` that names `http-equiv` more than once or looks like a redirect is removed.

## [0.267.1] — 2026-11-30

### Security
- `2pdf` and HTML files: a redirect can no longer be hidden from the filter by an unusual spelling (`<<meta …>`, `<meta/http-equiv=…>`). Every `http-equiv` entry except the charset declaration is removed, and the page's policy also forbids `<base>` and form targets.

## [0.267.0] — 2026-11-30

### Added
- **Screenshots of Inspector Rust itself.** The screenshot shortcut (and the tray entry) no longer closes an open popup: it stays on screen while you drag the region, so the app can be in the picture. Escape cancels the screenshot, not the popup. A screenshot started from inside the popup (`shot`, the footer button) still hides it first.
- **`figlet`: save the banner as a PNG.** Two buttons under the banner write it into Downloads — "Save PNG" in the colours shown, "Save transparent PNG" with only the characters. (Shift+Enter still copies the picture.)

### Fixed
- `2pdf`: pictures in Word documents are embedded in the PDF (they were left out).

### Security
- `2pdf` and HTML files: the rule that blocks scripts is placed at the very start of the document; redirects (`meta refresh`), `<base>`, frames and embedded objects are removed; a page can only pull in pictures and stylesheets from its own folder.
- `2pdf` and pandoc: the converter runs sandboxed, so a document cannot make it read other files. Spreadsheets over 25 MB are refused.

## [0.266.0] — 2026-11-30

### Added
- **`2pdf` converts any document to PDF**, not only Markdown. `2pdf [--smart] [--dark] [--sign] [path]` (the Finder selection without a path, `Ctrl+Shift+M` as before) now also takes Word documents (`.docx`, `.doc`, `.odt`, `.rtf`; with pandoc installed also `.epub`, `.rst`, `.org`, `.ipynb`), Excel and OpenDocument spreadsheets (`.xlsx`, `.xls`, `.ods` — one table per sheet, each sheet a bookmark), CSV and TSV files (delimiter detected, number columns right-aligned, the header repeated on every page), HTML pages (printed as they are; their scripts never run, nothing is loaded from the network, redirects and embedded frames are removed, and a page only reaches pictures and stylesheets in its own folder), JSON (re-indented), log files (errors red, warnings amber) and source code in about forty languages as a listing with line numbers and syntax colours. Images are put on a page, and a file with an unknown ending is listed when it is plain text. Everything lands on the same A4 pages with page numbers, and `--dark`, `--sign` and `--smart` work as they do for Markdown. `md2pdf` stays as a second name for the command.
- **Back and forward buttons of a Logitech mouse navigate.** In `logi` (Settings → Logitech mouse) the new switch "Back and forward buttons navigate" is on by default: the two side buttons go back and forward in Finder, Safari, Xcode and other apps, which ignore these buttons on macOS. Browsers and editors that read the buttons themselves (Chrome, Firefox, VS Code, JetBrains IDEs and others) keep getting the plain button press. A side button with an action of its own keeps that action.
- "Go back" and "Go forward" are also actions for any mouse button and any trackpad gesture.

### Changed
- Reading and converting the files of `2pdf` (pandoc, spreadsheets) happens off the main thread; only the printing runs there.
- The settings section "Markdown → PDF" is now called "2pdf · files → PDF"; the global shortcut is listed as "File → PDF".

## [0.265.0] — 2026-11-24

### Added
- `md2pdf --smart` plans every page break of the PDF (macOS). A heading never ends a page: it moves to the next page together with at least three lines of what follows. Code blocks, tables, pictures, diagrams, callouts and list items stay whole as long as they fit on a page; a paragraph is only cut with three lines on each side. A table longer than a page is cut between rows and every part gets the table head again. A new chapter or section starts a page when that leaves little of the page empty, and room is left at the end of a section instead of in the middle of one. A sentence ending in a colon stays with the list, table or code it introduces. After printing, the page count is compared with the plan; if it differs, the plan is redone with more reserve and, failing that, the document prints the way it did before.
- Settings → Markdown → PDF → "Plan page breaks" makes this the default for `md2pdf` and the shortcut; `md2pdf --plain` skips it for one run. Also `--schlau` and `--einfach`.
- A line containing only `<!-- pagebreak -->` starts a new page there, with or without `--smart` (also `<!-- newpage -->`, `<!-- Seitenumbruch -->`).

## [0.264.0] — 2026-11-23

### Added
- Settings → Sounds: the text recognition sound and the text expander sound can now be chosen, each from four sounds (text recognition: success arpeggio, two-note chime, ping, pop; text expander: mechanical key, short key click, bubble, sci-fi) or switched off on its own. Picking a sound plays it once. The defaults are the sounds used so far, and the choice syncs between Macs like the other sound settings.

## [0.263.4] — 2026-11-22

### Changed
- The audio switch in the footer now says on hover whether boom is active and where the sound goes ("boom is active — sound runs through the boom EQ to …" or "boom is off — sound goes directly to …"), followed by what a click does. The text follows the app language; it was fixed German before.

## [0.263.3] — 2026-11-22

### Fixed
- The floating preview after a screenshot showed its buttons only after a click. They now appear as soon as the pointer is over the preview. The preview never takes the keyboard focus, and the web view only reports hover in a focused window, so the pointer position is now compared with the preview's frame instead.
- Window snapping reacted to every drag that came near a screen edge: dragging a tab in iTerm2 or Chrome, a file or a text selection showed the snap outline and then moved the whole window to the left or right half. A zone is now offered only while the window itself is being moved; a drag inside the window and a resize from the window edge never snap.

## [0.263.2] — 2026-11-14

### Fixed
- Touchpad gestures stopped being recognised after a while although the trackpad still delivered touches: three-finger swipes were read as two-finger swipes or not at all, and taps vanished. The trackpad reuses its contact numbers, and the recogniser kept the entry of a lifted finger and continued it when the number came back — with the old starting point and, worst, with an old "this is a palm" verdict. Once such an entry existed, every finger that got its number was ignored. A contact that returns after lifting now always starts as a new finger, lifted palms are forgotten, and a swipe whose fingers were judged palms just before lifting no longer swallows the next gesture.
- A touch capture that only stutters (a frame now and then) looked alive to the repair from 0.263.1. The app now compares how many touch frames it gets with how many touches the system reports and rebuilds the capture when it gets almost none.

### Changed
- When three or more fingers were on the trackpad and no gesture was recognised, the log now has one line with the frame, touch and contact counts.

## [0.263.1] — 2026-11-13

### Fixed
- Touchpad gestures came back only after a two-finger scroll when an external mouse was attached. If the touch capture stopped delivering (it does now and then, for example after a display change), a three-finger swipe or a tap gave the app no sign that the trackpad was in use, so nothing was repaired — gestures stayed dead for hours. Any touch on the trackpad now counts as that sign, and the capture is rebuilt within about 15 seconds.

## [0.263.0] — 2026-11-13

### Added
- **One project, several formats.** The recording editor's header shows the project's formats as chips; "+" adds one — for example 9:16 next to 16:9. Cuts, speed, zooms, annotations, effects and sound are shared; the camera's layout and size and the position and size of the captions belong to each format, so the vertical version can stack screen and camera while the wide one keeps picture-in-picture. A new portrait format of a project with a camera starts stacked. Switching is one undo step; the × removes the active format (asks once).
- **Export several formats in one go.** With more than one format, the export dialog has a "Formats" row: every ticked format becomes its own file, one after the other, with the format in the file name (`… – 9x16.mp4`). A format that fails does not stop the others; the Finder opens once at the end.
- `ir-record export --aspect 9:16` exports one of the project's formats without changing the project; `ir-record edit` knows `format.add`, `format.switch` and `format.remove`.

### Notes
- Layout changes on the timeline and the crop of a clip are shared by all formats.

## [0.262.0] — 2026-11-13

### Changed
- **No more keychain password dialogs.** The backup password, the device-sync passphrase, the GitHub tokens and the AI provider keys are now stored encrypted in the app's data folder (AES-256-GCM with the database key, like the 2FA secrets) instead of as macOS keychain items. macOS treated every update of the app as a new program and asked for the login password whenever such an item was read — with automatic backups on, at every start. An existing keychain entry is moved over on its first read (macOS asks one last time) and removed from the keychain. Trade-off: another program running under your user account could read these secrets without a prompt, as it already could the 2FA secrets. Details: docs/encryption.md.

## [0.261.1] — 2026-11-13

### Fixed
- **Logitech mouse "not found" although it was connected.** When macOS refused the app's first request to the mouse (seen right after an app start, and while Secure Input is on — a password field or a terminal's secure keyboard entry locks devices that present themselves as a keyboard, which this mouse does), the app gave up until the mouse reconnected and showed "No mouse connected". It now asks again every few seconds until the mouse answers, and the panel says that the mouse was found but macOS is blocking access, naming Secure Input or Input Monitoring when that is the reason.

## [0.261.0] — 2026-11-13

### Added
- **Noise suppression for the microphone.** The recording editor's Audio tab has "Noise suppression" (Off · Light · Medium · Strong): steady background noise such as a fan, hum or hiss is removed from the recorded microphone. The recording itself is never changed — the cleaned sound is a separate file in the project that the preview and the export use while the setting is on, so it can be switched off or changed at any time. It is made in the background within seconds and again before an export if it is missing.
- **Clean up: find pauses and filler words.** The Transcript tab has a "Clean up" section. "Search" lists the pauses in the microphone sound (longer than 0.5, 0.7, 1 or 2 seconds, measured against the recording's own noise floor) and the filler words in the transcript (German: äh, ähm, öh, öhm, hm …; English: um, uh, er, erm …). Every entry has a tick and a time you can jump to; "Remove" cuts the ticked ones as one undo step. Nothing is cut before you say so, a pause never cuts into a transcribed word, and a little of every pause stays so the cuts do not sound clipped.
- `ir-record edit`: `look.set` takes `micDenoise` (0, 50, 75 or 100).

### Notes
- Filler words are only found as far as the transcription wrote them down; it often leaves them out.
- Noise suppression applies to the recorded microphone, not to voiceover or music tracks.

## [0.260.0] — 2026-11-13

### Added
- **Record the camera alone.** The recording window has a fourth source, "Camera only": no screen is captured, the camera's picture is the take's video, with the chosen microphone. Such a take opens in the editor like any other — cut, speed, zoom, crop, captions and export (16:9 or 9:16) work unchanged. It needs the camera permission but not Screen Recording. If the camera stops delivering, the take ends there and is kept.
- `ir-record record --camera-only`; the MCP tool `record_start` takes `cameraOnly`.

## [0.259.0] — 2026-11-13

### Added
- **Choose the microphone for a recording.** The recording window lists every input device when the microphone is on; the choice is remembered (also in Settings → Recording). If the chosen microphone is not connected, the take uses the system default input and the control bar shows a hint.
- **Microphone level before recording.** A level bar with a peak marker under the microphone choice shows whether the right microphone hears you and whether it is too loud.
- **Live camera picture in the recording window**, mirrored like a mirror, for the chosen camera. It needs the camera permission already granted and frees the camera the moment the take starts — and by itself a few seconds after the window is gone.
- **Camera quality in the recording window** (1080p, 1440p, 4K), not only in Settings.
- Cameras and microphones plugged in while the window is open appear by themselves.
- `ir-record record --mic-device <id or name>` and `--camera-device <id or name>`; the MCP tool `record_start` takes a microphone id or name as `mic`. `sources` lists microphone ids.

### Fixed
- A caption file written by an export never replaces an existing file (it gets ` 2`, ` 3`, … like the video).

## [0.258.0] — 2026-11-13

### Added
- **Recording export for YouTube, Shorts, Reels and TikTok.** The editor's export dialog has a platform row: one click sets frame rate, quality and voice level for that platform, switches the project to its format (16:9 or 9:16; ⌘Z brings the old one back) and adds the platform to the file name (`… – shorts.mp4`). A line under the options shows what will come out — frame size, codec, bitrate and the estimated file size — and warns when the video is longer than the platform accepts or is enlarged over the recording.
- **Export quality.** Small, Standard, High, Max or an own bitrate from 2 to 80 Mbit/s; Auto keeps the previous behaviour. Standard is about 8 Mbit/s at 1080p30 and 12 Mbit/s at 1080p60.
- **1440p and 4K export**, next to 720p, 1080p and the recording's own size. A frame H.264 cannot encode is exported as HEVC, and the dialog says so.
- **Voice level −16 or −14 LUFS** for an export.
- **Caption file.** An export can write the spoken text as `.srt` or `.vtt` next to the video, timed to the finished cut (needs a transcript; burned-in captions may be off).
- **Cover image.** "Save cover image" in the export dialog saves the frame at the playhead as a JPEG in Downloads.
- **Safe zones for upright video.** With the 9:16 format, the Frame tab can shade where TikTok, Reels or Shorts cover the video with their own buttons and texts. Shown in the editor only, never exported.
- `ir-record export` and the MCP tool `record_export` take `--preset`, `--bitrate`, `--loudness`, `--captions` and the sizes `p1440` and `p2160`.

## [0.257.0] — 2026-11-13

### Added
- **`logi` — Logitech mouse settings** (aliases `mouse`, `maus`; macOS). Configures a Logitech mouse connected directly by Bluetooth, without Logi Options+: battery level, pointer speed (the DPI steps the mouse offers), scroll wheel (SmartShift with its flick threshold, always line by line, always free-spinning, reversed direction on the mouse itself) and button actions. Every assignable button takes a press action and four hold-and-move actions (up, down, left, right) from the same set the trackpad gestures use: volume, mute, tab switching, any shortcut, any Inspector Rust action, an address or file, an AI task. The mouse forgets these settings on disconnect, so they are written again each time it connects. The same panel is in Settings → Logitech mouse.

### Fixed
- A test of the transcription pipeline removed the folder of a running session in one attempt and failed on CI when a file was written during the removal.

## [0.256.2] — 2026-11-13

### Fixed
- **The touch capture is no longer rebuilt over and over when a mouse is connected.** Some mice — a Logitech MX Master over Bluetooth, for one — introduce themselves to macOS as a keyboard first and list the mouse only among their further functions. The app read just the first entry, saw no external mouse, took every mouse movement for trackpad use without touch data, and rebuilt the gesture capture 100 to 275 times a day. It now reads every function a device declares.
- **An external display that renegotiates its connection no longer restarts the gesture capture and the OCR warm-up.** macOS reports such a renegotiation as a display change every few minutes; when the set of displays and their sizes are the same as before, only the brightness is re-applied. A real wake or a changed display setup still re-arms everything.

## [0.256.1] — 2026-11-13

### Changed
- **Opening the popup and previewing an image no longer block the app.** Reading the history (up to 1000 decrypted entries) and loading a full image clip now run off the main thread.
- **Typing re-renders less.** A history row whose clip did not change keeps its place in memory across keystrokes, so the list no longer redraws every visible row per key — with or without lineage rails.
- **Stepping through image clips is lighter.** The bitmap is fetched 80 ms after the selection rests on a row, not for every row a held arrow key passes, and the last four images are kept so going back is instant.
- **A dictation with the popup closed no longer redraws the app ten times a second.** While the dictation panel is not shown, only a change of state, source or session is taken.
- The footer's audio, sleep and free-space checks no longer redraw the app when their reading is unchanged.

## [0.256.0] — 2026-11-13

### Changed
- **One key rule for every preview panel.** The search field keeps the focus while a panel is open, and until now most panels ignored every key that came from a text field — so the keys named in their footers did nothing unless you clicked into the panel first. Now arrows, Enter, Page keys and ⌘ chords reach the panel from the search field, while letters, digits, space and ⌫ stay text. Affected: `disk`, `loc`, `pagespeed`, `limits`, `tokens`, `speedtest`, `weather`, `bluetooth`, `8bit`, `convert`, `github`, `spotify`, `benchmark`, `repo`, `mailcheck`.
- **Letter shortcuts are ⌘ chords now**, because a bare letter is text: ⌘R refreshes / measures again / scans again (`disk`, `loc`, `pagespeed`, `limits`, `tokens`, `speedtest`, `weather`, `ip`, `mailcheck`, `shazam`), ⌘L opens the lyrics and ⌘C copies them in `shazam`, ⌘T jumps to today in `calendar`, ⌘1…5 pick the range in `pulse`. A bare letter still works after a click into the panel.
- **`disk`:** ⌘↑ goes one level up (the Finder's key), ⌘⏎ puts the selected row into the collector; ← stays with the caret while you edit the path. `loc`: ⌘↑ goes up. `bluetooth`: ⌘⌫ unpairs.
- **Deleting a snippet, a note, the Shazam history or the speed-test history needs a second click.** The button turns red and asks "Really delete?"; it disarms after four seconds or when the pointer leaves.

### Fixed
- **Typing no longer triggers panel actions.** With a result on screen, typing `shazam history` started a new recording at the "r"; `cal oktober` lost its "t" and jumped to today; `ip` reloaded on every "r"; `pulse` ate digits.
- `mailcheck` no longer takes the focus away from the search field, so the next address can be typed straight away.
- In `alias` and `task`, Esc from the search field leaves the panel on the first press.
- A snippet or note that could not be deleted now says so.

## [0.255.1] — 2026-11-12

### Fixed
- **macOS no longer asks for the login password over and over.** Since 0.254.0 secrets live in the real keychain, and macOS asks before a build it has not seen reads an item — on every read. The app now reads each stored secret at most once per run and remembers the answer, a refusal included. Starting the app needs no keychain access at all: the database key is taken from its key file, the keychain copy is only the fallback. What remains: after an update, the first use of a stored password (backup, device sync, GitHub, AI key) asks once — choose "Always Allow".
- **`ir-record`: an over-long request line gets its error on Linux too.** The control socket closed with unread bytes pending, which resets the connection there and drops the answer; the server now reads off the rest before closing.

## [0.255.0] — 2026-11-12

### Added
- **`stats`: an overview on top.** Four tiles — CPU, memory, network, power — each with the last minute as a small curve. A click jumps to the card.
- **`stats`: which apps use the machine.** The CPU and memory cards list the five apps using the most, helper processes counted towards their app. CPU is in percent of one core, as in Activity Monitor.
- **`stats`: CPU in detail.** User, system and idle share; every core with its number and load, performance and efficiency cores apart on Apple Silicon; the load average with a word for it (idle, normal, busy, more work than cores).
- **`stats`: memory in detail (macOS).** Memory pressure as Normal / Raised / Critical, a stacked bar of wired, in use, compressed, cache and free, and swap with direction and rate while the system moves memory out or reads it back.
- **`stats`: more per card.** Read and write rate of the internal disk, each network interface with its address and rates, temperatures summed by part of the machine (processor, graphics, battery, SSD, board) with the single sensors one click away.
- **`stats`: cards fold.** A click on a card's header folds it; the choice is remembered. After Enter, `⌘1`…`⌘9` (Ctrl elsewhere) jump to a card.

### Changed
- **Numbers follow the app language.** Sizes, rates, percentages and temperatures use a decimal comma in German and a point in English, with a fixed number of decimals and a space before the unit. This applies to every panel that shows sizes.
- **`stats` lists a volume once.** macOS reports one APFS container under several mount points; the storage card showed each of them.

### Fixed
- **`stats`: the arrow keys scroll.** After Enter the search field keeps the keyboard focus, and the panel ignored keys coming from a text field — `↑`/`↓`, Page Up/Down, Home and End did nothing.
- **`stats`: memory no longer reads "0 B free".** macOS reports no "available" figure; the card now shows the pressure and the memory classes instead.

## [0.254.1] — 2026-11-12

### Fixed
- **The Linux and Windows builds compile again.** Three places asked the screen-recording editor whether it is transcribing; that editor only exists on Apple Silicon Macs, so every other platform failed to build since 0.237.0.

## [0.254.0] — 2026-11-12

### Fixed
- **Passwords and tokens are really stored in the keychain.** On macOS and Windows the app never wrote to the system keychain: a saved secret lived in memory only and was gone at once, although saving reported success. Affected were the backup password (so encrypted automatic backups never ran), the device-sync password, the GitHub sign-in and access token, and the keys of the AI providers. They are now stored in the macOS Keychain / Windows Credential Manager, and saving only counts when the value can be read back. Secrets entered before this version have to be entered once more. The database key was not affected (it has always had its key file); it is now also kept in the keychain. On Linux secrets still last only until the app quits.

## [0.253.1] — 2026-11-11

### Fixed
- **`settings <section>` reaches sections that are still loading.** A deep link such as `settings auto-backup` looked for its target once, right when the Settings tab opened; sections that render only after their state has loaded were not there yet, so nothing happened. The jump now waits for the section to appear.
- **Backup and device-sync passwords show whether they are saved.** The password row gave no sign of success or failure. It now shows a green check with "Password saved" once a password is stored (read back from the keychain), an amber "No password saved yet" otherwise, and an error if saving failed. Enter saves, Save is disabled while the field is empty, and "Remove" deletes a stored password.

## [0.253.0] — 2026-11-11

### Added
- **`md2pdf --sign`.** Prints a footer line at the bottom left of every page; the page number then moves to the right. The line is set in Settings → Markdown → PDF (`settings md2pdf`), with `{year}` for the current year, `{user}` for your account name and `{title}` for the document's title, and a preview of what will be printed. Unset, it reads `© {year} {user}`. Combines with `--dark`; `--footer` works too.

## [0.252.0] — 2026-11-11

### Added
- **`md2pdf --dark`.** Writes the PDF in GitHub's dark theme: dark page including the margins, light text, dark code colours, callouts, tables and diagrams. The flag goes before or after the path (`md2pdf --dark ~/notes/README.md`), or alone for the Finder selection; `--dunkel` works too.
- **Bookmarks and properties in md2pdf files.** Every heading becomes an entry in the PDF's outline (the sidebar in Preview), nested by level, and the title and author from the frontmatter land in the file's properties.

### Fixed
- **Links in md2pdf files are clickable.** Since page numbers were added, the step that stamped them removed every link from the PDF. Page numbers are now drawn without touching the links, so web links, mail links and jumps inside the document work.
- **Jumps to a heading work.** Headings had no anchor, so a table of contents like `[Setup](#setup)` pointed nowhere. Every heading now gets GitHub's anchor (lower case, spaces as hyphens, a repeated heading gets `-1`, `-2` …).
- **Bare addresses are links.** `https://…`, `http://…` and `www.…` written as plain text are now linked, without the full stop or bracket that ends the sentence. Addresses inside code stay text.
- **Long lines no longer run off the page.** Long addresses and long code lines wrap; a footnote's number sits beside its text instead of above it.

## [0.251.0] — 2026-11-11

### Changed
- **Stopping a song recording copies what was heard.** `transcribe --room` and `--song` used to replace the transcript with the recognised song's lyrics from the catalogue when you stopped. The transcript now stays and is what gets copied; the recognised song has a **Copy lyrics** button for the catalogue text, while recording and afterwards.
- **Song recordings show text much sooner.** The live preview of the piece being sung now appears about every two seconds, roughly a second behind the music. Before, the preview came back empty most of the time on music and text only showed once per 20-second piece.
- **The song is recognised sooner.** The first attempt goes out after 5 seconds instead of 10, further ones every 5 seconds instead of 8, and the song shows as soon as it matches instead of after its lyrics were looked up. Stopping no longer waits for a recognition that is still running.

## [0.250.1] — 2026-11-11

### Fixed
- **`transcribe --room` and `--song` keep up with a song.** The speech detector hears singing over instruments as "no speech" most of the time, so a song was cut into scraps of one or two seconds with long holes in between, and the few scraps often came back as a repeat of the previous line. In these two modes everything audible now counts, the song is written along in pieces of up to 20 seconds, and a piece no longer gets the earlier text as a hint. Measured on a rock song through the speakers: 8 short fragments in 110 seconds before, the whole lyrics afterwards, two to four seconds behind the music.

## [0.250.0] — 2026-11-10

### Added
- **Resizing snaps too.** While you drag a handle in the screenshot editor, the edge you are pulling (or the end of a line or arrow) snaps to the edges and centres of other elements and of the screenshot, with the same pink guide line as when moving. Hold ⌘ to resize freely. Text size, an arrow's bend and the corners of a placed picture don't snap, because those handles don't move an edge.

### Fixed
- **A blur now hides what lies under it.** A blur over a placed picture, an arrow or text used to show the screenshot pixels behind them instead of blurring them. It now blurs everything that is drawn below it; elements drawn on top of a blur stay sharp.

## [0.249.0] — 2026-11-08

### Added
- **Alignment guides in the screenshot editor.** While you move elements, their edges and centre snap to the edges and centres of other elements and of the screenshot, and a dashed pink line shows what they lined up with. Hold ⌘ to place freely; with ⇧ the snapping only works along the axis you are moving on.

## [0.248.0] — 2026-11-08

### Added
- **Put a second picture on a screenshot.** In the editor, press ⌘V to paste a picture from the clipboard, drop a picture file onto the window, or use the new "Insert picture" button in the sidebar. The picture lands in the middle, at most half the size of the screenshot. You can move it and resize it; the corner handles keep its shape. Opacity and shadow work too, and it stays upright when you turn the screenshot.
- **Reopen a screenshot for editing.** Image clips in the history, image files and Finder-selected images now have an "Open in editor" button. When you open a picture the editor saved earlier, it comes back with its arrows, boxes, text, crop, rotation and background still editable. This works from the history clip and from the PNG in Downloads. The original capture and the elements are kept for the 40 most recent saves.

## [0.247.0] — 2026-11-08

### Added
- **Turn and flip a screenshot in the editor.** Four buttons in the sidebar rotate the screenshot left or right and flip it horizontally or vertically. Your annotations and the crop go along; text, step numbers and emoji stay upright. Each turn is one undo step, and "Redact sensitive" still finds the text after a turn.
- **Crop shapes.** With the crop tool, pick Free, 1:1, 4:3, 3:2, 16:9 or 9:16. Picking a shape reshapes the current crop around its centre (or makes the largest centred crop if there is none), and dragging a new crop keeps the shape.

## [0.246.0] — 2026-11-08

### Added
- **Redact sensitive text with one click (macOS).** "Redact sensitive" in the screenshot editor finds e-mail addresses, phone numbers, IBANs (checksum-verified), card numbers (Luhn-checked), API keys and passwords, IP addresses and links that carry a token, and covers each with a black box. The new boxes are selected, so an unwanted one is one Delete away; pressing it again adds nothing twice. The text is read when the editor opens, so it is ready by the time you click.
- **The highlighter snaps to the text.** A drag over words becomes boxes that fit those words exactly, one per line. Hold ⌥ while releasing to keep a free rectangle. A redaction you draw yourself stays exactly as large as you drew it.

### Changed
- **The text recognition helper got an update**, so the first recognition after installing this version takes about a minute once while macOS prepares its text model; the background warm-up at launch usually absorbs it.

## [0.245.0] — 2026-11-08

### Added
- **Four arrow styles in the screenshot editor.** Classic stays the default; Bold (broader, white rim and shadow), Curved (bend it with the round handle in the middle) and Marker (hand-drawn, open head) are one click away in the sidebar. A fresh arrow starts at width 6 instead of 4.
- **The editor remembers your settings.** Each tool keeps its own colour, width, style, opacity, shadow and text size; the last tool and pinned favourite colours come back on the next open, and device sync carries them to your other Macs.
- **Multi-select and layer order.** Shift-click adds or removes an element, dragging on empty canvas with the select tool draws a selection box, ⌘] / ⌘[ move forward or backward, ⌘⇧] / ⌘⇧[ to the front or back. ⌘D duplicates, ⌥⌘C / ⌥⌘V copy and paste elements (⌘C still copies the whole image), Shift while moving locks the axis, + and − change the size.
- **Fill and text styles.** Rectangles and ellipses can be outlined, filled or outlined with a light fill; text can be plain, outlined, on a pill or on a dark box.

### Fixed
- **Selection picks what you point at.** An outlined rectangle drawn around an arrow no longer swallows every click inside it: outlined shapes are picked by their edge, the closer or smaller element wins, and clicking the same spot again moves on to the element underneath.
- **Text, emoji and step numbers are drawn at their real size.** The canvas ignored the font and always used 10 px.
- **Typing goes into a new text field right away.** It never got the keyboard focus, so the letters triggered tool shortcuts until you clicked into the field.
- **With one element selected, the sidebar shows that element's style** instead of the tool's.

## [0.244.0] — 2026-11-08

### Fixed
- **The Spotify history records again on macOS 27.** macOS 27's Automation permission check (`AEDeterminePermissionToAutomateTarget`, seen on 27.2; nothing was saved since late October) can hang forever while Spotify is running, and it took the recorder thread with it, so no plays were saved. The check now runs on a helper thread with a 1.5 s limit and falls back to the last known permission.

### Added
- **Pasteboard access is logged at start.** Inspector writes the system's pasteboard access setting for it (`default`, `ask`, `always allow`, `always deny`) to the log, so a history that stops because the system blocks clipboard reads can be told apart from a bug. macOS 27.2 removed the developer switch for the new pasteboard privacy alert.
- **macOS 27 compatibility notes** (`docs/macos-27.md`): what was checked on 27.2, the fixes and the remaining risks. The parsers for `pmset` and `nettop` are now tested against real macOS 27.2 output.

## [0.243.0] — 2026-11-06

### Added
- **Device sync now carries the app settings too.** The newer change of a setting wins; each Mac keeps its own folder paths, audio and camera devices, display brightness and the sync setup itself. A Mac that joins for the first time takes over the settings already in the folder, so a fresh install's defaults never overwrite a configured Mac. Changed hotkeys, gestures, sounds, language, theme and the other live settings take effect right away.

### Changed
- **Text clips are stored once instead of twice.** A plain text clip kept the same text in two columns; existing clips are rewritten once in the background. Nothing changes for pasting, searching or backups.
- **Text clips larger than 4 MB are no longer recorded**, like images over 5 MB. They stay on the clipboard; only the history skips them.
- **Backups warn about the secrets they contain.** Unencrypted backups hold the 2FA secrets and the API keys and access tokens from the settings; the export and auto-backup settings now say so and recommend encryption.

### Fixed
- **Two Macs backing up into the same folder no longer delete each other's backups.** Each backup file now names the Mac that wrote it, and every Mac only prunes its own. Files from earlier versions stay restorable and are never deleted automatically. The restore list shows which Mac wrote each backup.
- **The restore list showed backup times shifted by the time-zone offset.**

## [0.242.0] — 2026-11-05

### Changed
- **The speech model is freed after 10 minutes without transcription.** It held 1–2 GB until the app quit. The next dictation, meeting or file loads it again in about a third of a second. Caption transcription no longer keeps the live model next to its own.
- **Less background work:** the meeting panel re-reads its session list only when a meeting ends and the model list only when a download finishes; `ir-record list` no longer loads thumbnails it doesn't send; window recordings check which window is on top at most every 150 ms for pointer moves (clicks are still checked every time); the cleaner resolves its folders once per run instead of once per file; the live ticker no longer rewrites its position when it stands still.

### Fixed
- **Model downloads no longer hang forever on a stalled connection** (20 s to connect, 60 s without data), and a second download request no longer interferes with one already running.
- **Two files transcribed straight after each other could be refused as busy** for a moment after the first finished.
- **Volume keys stopped changing boom's volume curve after the audio system restarted** (for example after installing the boom driver).

## [0.241.0] — 2026-11-05

### Fixed
- **Keys in other text fields no longer drive the list.** Enter in a clip note, the recolor hex field, the link box or a trim time field pasted the selected entry and closed the popup; the arrows moved the selection instead of the caret, and Esc closed the whole popup. The list now only reacts to keys from the search field. A held Enter and Enter that confirms IME input no longer activate a row.
- **`export` opened its panel and closed it straight away.** The search bar now gets the command's real keyword back.
- **"Reset permissions" and "Quit" in Settings could run without asking.** Both now use a real system confirmation dialog.
- **The history list could show an older state** when two clipboard changes arrived in quick succession and the first answer came last. A failed refresh now retries on the next open.
- **Device sync moved clips back down the list.** Every cycle reset a clip you had just used to the other Mac's older time. Imported clips now only ever move forward in recency, and duplicates no longer count as imported.
- **A restored backup made two Macs share one sync identity.** The device id and the sync and backup workers' bookkeeping are no longer exported or imported.
- **A failing automatic backup retried every 30 seconds.** It now waits 5 minutes (or one interval) before the next try, and the keychain is not read while automatic backups are off.
- **Auto-clear could blank a clipboard Inspector Rust had just pasted.** Any clipboard change now cancels a pending clear.
- **Meme scan, app refresh, volume and mute no longer run on the main thread**, so a slow Google Drive folder or an output without a volume control can't freeze the window.
- **A microphone that started too late kept recording.** After a start timeout the capture thread is now stopped.
- **A dictation that never started blocked all transcription until the app was restarted.** The helper now gets a stop.
- **One unreadable segment no longer loses a whole file transcription**; only a file where nothing could be decoded fails. A crashed transcription job no longer leaves the helper busy.
- **Exports started from `ir-record` or MCP can be cancelled while they render.** Before, the cancel was only checked when no progress arrived for 250 ms, which never happens during a render.
- **`ir-record list` showed the take being recorded as interrupted**, and `ir-record stop` during the countdown failed while the take then started anyway. Stopping during the countdown now cancels it.
- **A take still being recorded can't be opened in the editor or by an edit command**, which could later write a stale copy over its finished project file.
- The control socket no longer spins a CPU core if accepting a connection keeps failing.

### Security
- Updated rustls, rustls-webpki, the bundled root certificates and pulldown-cmark to versions without known vulnerabilities.

## [0.240.0] — 2026-11-04

### Added
- **Sound for scripted demos.** `ir-record edit` and the MCP edit tool take three new ops: `track.add` lays an audio file (MP3, M4A, AAC, WAV or FLAC) under the programme as voiceover or music, `track.set` changes its level, fades, loop, mute or label, and `track.remove` takes it out. The file is copied into the project; if the edit fails, the copy is removed again.
- **Switch the microphone, system sound and camera off from the command line.** `ir-record record` now has `--no-mic`, `--no-system-audio` and `--no-camera`. Before, a flag could only switch something on, and whatever was on in the app's settings was recorded anyway, the camera included.

### Fixed
- **Clicks on other windows no longer count in window recordings.** When another app's window covered part of the recorded window, clicks there were treated as clicks in the recording: auto-zoom zoomed in on them and the click effects played. A point now counts only when the recorded window is the one on top, and a click is judged on its own position instead of the smoothed pointer visibility.

## [0.239.2] — 2026-11-04

### Fixed
- **Countdown stuck on the screen.** If a recording was cancelled (or the countdown ended) while its countdown window was still being created, the window appeared afterwards and stayed over the whole screen showing "1" until the app was quit. A window cancelled while it is being built now closes itself.

## [0.239.1] — 2026-11-04

### Fixed
- **Ctrl+C during the countdown of `ir-record record`** now cancels the take before it starts; before, the recording began after the countdown and stopped at once, leaving an almost empty project.
- **Output names with a dot.** `ir-record export --out demo.v2` writes `demo.v2.mp4`; only another video format's extension (`.mov`, `.gif` …) is still refused.
- **MCP server:** a request with a `null` id, or a second call under an id that is still running, is refused with "Invalid Request" (they could not be answered or cancelled apart); a read error on stdin now ends with exit code 1.
## [0.239.0] — 2026-11-04

### Added
- **`ir-record` command line.** A small program inside the app bundle drives recording projects from a terminal: `list`, `info`, `doc`, `sources`, `record` (with `--duration`, or Ctrl+C to stop), `stop`, `pause`, `resume`, `status`, `export` (MP4/GIF with progress), `transcribe`, `auto-zoom`, `edit` (a list of edit operations as JSON), `rename` and `delete --yes`. `--json` prints one JSON event per line; exit codes are 0 (ok), 1 (failed) and 2 (usage). The app is started in the background when it isn't running.
- **MCP server.** `ir-record mcp` is a stdio MCP server with 17 `record_*` tools (projects, document, transcript, sources, frames as images, edits, auto-zoom, transcription, export with progress, rename, delete, start/stop/pause/resume/status). Settings → Recording shows the line to add it to Claude Code.
- Edits from the command line or MCP go through the app; a project open in the editor shows them right away and Undo takes them back.

## [0.238.0] — 2026-11-04

### Added
- **3D camera for zooms.** In the recording editor's Zoom tab, a zoom can turn the screen to the left or right, or orbit it with the pointer (Orbit is offered when the clip has pointer data or the zoom has a fixed focus). A Depth of field switch on the Frame tab softens the far side of a tilted screen.
- **3D cursor.** The Pointer tab has a 3D cursor switch: the pointer is drawn as a modelled object with a shadow. The Glass lens theme draws its pointer as a glass lens.
- **Effects.** A new Effects tab and timeline lane add one of six built-in image effects to a stretch of the video: Vignette, Film grain, Chromatic aberration, Click ripple, Spotlight (follows the pointer) and Scanlines, each with its own settings. One effect plays at a time; effects follow splits, cuts, copies and clip moves like zooms. Preview and export draw them the same way.

## [0.237.0] — 2026-11-03

### Added
- **Captions in the recording editor.** Transcribe a project on the device (Captions tab → Transcribe, German, English or automatic); every take is transcribed with word timings, from the microphone or, without one, from the system audio. Captions appear in the preview and the export, styled like OpenScreen (font, size, plate, position, words per line, four looks), and switch on by themselves after the first transcript.
- **Transcript editing.** The Transcript tab (key T) lists the words per clip: click a word to jump there, double-click to correct it (an empty word is hidden), select words and press Backspace or Delete to cut them out of the video. Cut words stay struck through and one click restores the cut.

### Changed
- Splitting a clip (S, or a transcript cut) now keeps a zoom or annotation that spans the cut in both halves instead of shortening it.

## [0.236.0] — 2026-11-03

### Added
- **Record a free area of the screen.** The `record` window has a third source, Area: drag a rectangle on the screen under the pointer, adjust it with eight handles or move it, confirm with Enter or Use area. Exactly that rectangle is recorded, pointer data included; a thin red frame shows the recorded area during the take and never appears in the video.
- **Move and resize the webcam in the editor.** In picture-in-picture, drag the camera in the preview to place it anywhere and drag a corner to resize it (15–60 %). Picking a corner anchor in the Camera tab snaps it back. Style presets don't carry the free position.

### Fixed
- **The recording window no longer covers the picker's Share window button.** It hides while the system's window picker is open and comes back afterwards.

## [0.235.0] — 2026-11-03

### Added
- **Turn the ticker back on from the `meeting` panel.** A row of chips (Off · Bar · Mini · Large) shows whether the ticker is shown and in which size; picking a size brings a closed ticker back. A dragged ticker can be docked to the screen edge from there too. The panel follows changes made on the ticker itself, in the tray or with the hotkey.

## [0.234.0] — 2026-11-03

### Added
- **Reopening the popup while a transcription runs shows it again.** A running `meeting`, dictation (`transcribe --start`, `--song`, `--room`) or file transcription loads its command as soon as the popup opens, so the preview offers stop and its settings right away.
- **Switch the language while recording.** German, English or automatic can be changed in the `meeting` panel and in a running dictation; it applies from the next sentence, the recording keeps going.

## [0.233.0] — 2026-11-03

### Added
- **Live transcription — `meeting` (alias `mitschrift`, Ctrl+Shift+Alt+L).** Transcribes the microphone (`MIC`, you) and the system audio (`SYS`, the other side) at the same time and separately, locally with Whisper large-v3-turbo on the GPU; German by default, English or automatic German/English detection per sentence in the settings. Every line is written and synced at once to `~/Documents/Transkripte/<date_time>/` (`transkript.txt`, `transkript.jsonl`, `session.json`, optionally the raw audio of each sentence), so a crash or a forced quit loses at most the sentence being spoken; the next start reports an interrupted session. A thin ticker at the top or bottom of a screen (Ctrl+Shift+Alt+K) shows the text as it is spoken, over full-screen apps and on every Space, and lets clicks through. Lines the microphone picks up from the speakers are dropped. While recording the menu-bar icon shows a red dot. The speech model is downloaded once and checked against its checksum. Apple Silicon only; system audio comes from a Core Audio process tap (ScreenCaptureKit as fallback).

- **Ticker controls.** Hover over the ticker to drag it anywhere (the place is remembered), shrink it to a pill, show five lines, dock it again or switch it off.

### Fixed (during review)
- A line from the speakers no longer shows up a second time as MIC when the other side talks in long passages: the echo filter waits while the system audio is still speaking and also recognises a microphone line that is part of a longer system line.
- The meeting panel's transcript box no longer runs over the folder link and the session list.
- A lost microphone or system audio source now keeps trying to come back for the whole session (quick retries, then every 30 s) instead of giving up after 30 attempts; a capture that stops delivering audio (after a Core Audio restart or wake from sleep) is restarted; both sources no longer race when the voice-detection model is set up on first use.
- The menu-bar tooltip and a toast say when a source is lost; repeating warnings are shown once per kind.
- Quitting the app during a meeting no longer cuts off the last sentences: the helper finishes the session on its own. A helper that crashes while starting no longer leaves the panel spinning.

### Changed
- **`transcribe` runs on the same engine as `meeting` — no Python any more.** File transcription, dictation (`--start`), `--song` and `--room` use Whisper large-v3-turbo on the GPU in the background helper instead of a Python environment with openai-whisper. Files are read directly by Core Audio (wav, m4a, mp3, aac, flac and the audio of mp4); mov, mkv, webm, ogg and opus still need ffmpeg. The transcript is written one line per segment, as before beside the source without overwriting. A dictation is copied when you stop, without a second pass. Transcription now speaks German and English; German is the default, `--language en` or `auto` (German or English per segment) change it and runs on Apple Silicon Macs only. The old environment under `InspectorRust/transcribe/venv` is no longer used and can be deleted.

## [0.232.0] — 2026-11-03

### Added
- **`record` — webcam.** A Camera switch in the recording HUD records the webcam into its own file, `camera.mp4` (30 fps, not mirrored), on the same clock as the screen and the audio, with pauses taken out like everywhere else. The camera permission is asked for once; if it is refused the HUD says so and offers the System Settings pane. Settings → Recording picks the camera and the quality (1080p, 1440p or 2160p). If the camera drops out during a take the recording keeps going and the bar shows a one-time hint.
- **`record` editor — camera layouts.** A Camera tab sets how the webcam sits in the picture: picture-in-picture (the default), dual frame, vertical, camera only or no camera; anchor (3×3 grid), size 15–60 %, square or rounded mask with its rounding, mirror, "shrink during a zoom", and framing by zoom and pan. A layout lane under the zoom track holds layout changes: **L** switches to another layout from the playhead, blocks move by dragging, **Delete** removes the selected one.
- **`record` editor — camera background.** The camera can be shown as it is, cut out onto transparent, blurred behind the person or placed on a background of your own. The cut-out uses a bundled MediaPipe selfie-segmentation model (Apache-2.0) that runs inside the render helper.
- **`record` editor — presets carry the camera look.** Style presets store the camera style (layout, size, mask, rounding, mirror, background) without anchor and framing, which belong to the recording.

### Changed
- The render helper grows from 4.2 MB to 27.7 MB because it now statically links the ONNX runtime for the segmentation.
- When the webcam ends before the screen (the camera was lost or switched off), the export holds the camera's last frame to the end instead of shortening the clip.
- The record editor document is now version 4; older projects open unchanged and keep the look they had.

## [0.231.0] — 2026-11-03

### Added
- **`record` editor — annotations.** An annotation lane above the zoom track and an Annotation tab: text (bundled fonts Inter, Lora, Oswald, Caveat and IBM Plex Mono; size 8–200, colour, background plate, bold, italic, underline, alignment, and the animations fade, rise, pop, slide-left, typewriter and pulse), images (PNG/JPEG copied into the project), arrows (eight directions, colour, line width) and blur (blur or mosaic; rectangle, oval or a free shape whose outline is masked exactly). Each annotation has a frame with eight handles in the preview; **A** adds a text at the playhead, **Tab** walks the annotations, **Delete** removes the selected one.
- **`record` editor — music and voiceover.** An audio lane under the clips with waveforms for the microphone, the system audio and every track. Add music (**M**; MP3, M4A, AAC, WAV or FLAC up to 200 MB; −18 dB with 1 s fades by default; a loop fills the programme) or record a voiceover from the playhead (**V**; native microphone, it follows the preview and stops at the programme end; the preview turns the other audio down while you record). Each track has its own level (−60 to +12 dB), fades (up to 5 s), loop, mute and name; the system audio has its own level (±12 dB). The preview plays the levels, fades and loops the export uses.
- **`record` editor — clip operations.** Drag clips to reorder them, duplicate a clip with everything on it (**⌘D**), and insert another finished recording as a clip (it is copied into the project, so a moved project stays complete). Regions snap to the timeline start and end and to every clip edge, with a guide line. **⌘C**, **⌘X** and **⌘V** copy, cut and paste zooms, annotations and tracks at the playhead.
- **`record` editor — configurable shortcuts.** Every editor action can be given another key (press **?**, or Settings → Recording). A key that belongs to another action can be swapped; undo/redo, the arrow keys, Tab and Esc stay fixed. Empty lanes name the key that fills them.
- **`record` editor — style presets.** Save the current background, pointer style and output shape as a preset file (in the recordings folder under `Presets/`, shareable), apply it as one undo step, rename or delete it, and mark one as the style for new projects.
- **`record` — reopening projects.** The `record` panel lists every project (it scrolls), most recently edited first, with a thumbnail from the editor's filmstrip. Text after `record` searches names and dates, **F2** renames a project in place (Enter saves, Esc cancels; the folder keeps its name), and Open project... opens any project folder, also one outside the recordings folder (a folder without a `project.json` is refused). In the editor, **⌘O** shows the same list and switches after saving.

### Changed
- **Writes into a project folder never follow a symbolic link.** Because projects can now be opened from any folder, saving the project, its thumbnail and waveform caches, imported files, a voiceover and an inserted recording all use new, uniquely named files and refuse a linked `assets` or `takes` folder, so a link placed in a foreign project cannot redirect a write elsewhere.
- **Export loudness follows the voice.** The export now levels the voice (microphone and voiceover) to −16 LUFS and leaves the system audio at its recorded level, adjusted only by the new system audio level. Recordings without a microphone are levelled as before. The limiter ceiling is −2 dBTP.

## [0.230.0] — 2026-11-02

### Added
- **`record` editor — backgrounds and frames.** A settings column beside the preview (it folds away) sets the scene around the recording: eight bundled wallpapers, 16 gradients, 16 colours or your own image (PNG/JPEG up to 25 MB, copied into the project), background motion and blur, padding, corner radius, shadow levels, motion blur, a window, laptop, phone or monitor frame in light or dark, and the output shape (Auto follows padding, frame and crop). Sliders preview live and become one undo step when released.
- **`record` editor — pointer style.** With pointer data, the recorded pointer can be shown or hidden (also automatically when idle), drawn in one of seven themes or as your own PNG with a hotspot, sized, smoothed, blurred in motion, given a bounce and an impact ring on clicks, and a click sound with its own volume. The click sound is mixed into the export and plays in the preview at the same level.
- **`record` editor — zooms.** A zoom track under the clips: drag a block to move it, drag its edges to shorten or lengthen it (it stays inside its clip), press **Z** for a new zoom at the playhead and **Delete** to remove the selected one. The Zoom tab sets the depth (1.25× to 5×) or an own scale, whether the focus follows the pointer or stays fixed (click into the preview to place it; a crosshair shows it), and whether the pointer hides while zoomed.
- **Auto-zoom.** "Auto-zoom" zooms in on every click of the recording, ported from OpenScreen's planner; zooms you made stay, and "Remove auto-zooms" takes only the planned ones away. Planned zooms are drawn dashed. The first time a new recording opens in the editor it is planned once (Settings → Recording → "Auto-zoom on first open"); a recording never gets zooms added again later, even after all of them were deleted.

### Changed
- **The QR encoder loads on first use.** The `qr` preview and the "Make QR" action load the encoder when they are needed, which keeps the start-up bundle smaller.

## [0.229.0] - 2026-11-01

### Added
- **`record` — editor and export (Apple Silicon).** A finished take now opens in an editor window (switchable in Settings → Recording; Enter or "Edit" on a project in the `record` panel opens it too): a live preview, play/pause, frame and second steps, a timeline with a filmstrip, split, delete and trim clips, speed regions from 0.25× to 16×, crop with free, 16:9, 9:16, 1:1, 4:3, 3:4 and 21:9 presets, a microphone level from −60 to +12 dB, and undo/redo. Edits are saved into the project. The editor window stays open when the popup closes; opening another recording loads it into the same window; opening a recording while an export runs is refused with a message instead of cancelling the export, and the recording open in the editor cannot be deleted. Export writes an MP4 (720p, 1080p or source size; 24, 30 or 60 fps; H.264 or HEVC) or a GIF (15–30 fps, 480–1080 px wide, optional loop) to `~/Downloads`, with progress and cancel; a cancelled export leaves no partial file. The microphone is mixed in at its own level and stretched with the speed, so it stays in sync.
- **Render helper.** Preview and export are rendered by the vendored OpenScreen compositor (MIT, Metal + VideoToolbox) in a separate helper process, `ir-record-render`, started the first time the editor opens. If it crashes, the editor shows the reason and offers a restart; the app keeps running.

### Changed
- **The macOS app bundles FFmpeg 8.1.2 as an LGPL build.** The helper links FFmpeg's shared libraries from `Contents/Frameworks/` (built from source without GPL or non-free components). The app binary itself does not link FFmpeg. The licence texts, the source location and the exact build flags are in `Contents/Resources/THIRD-PARTY/`, together with the OpenScreen and Recordly (MIT) notices. The Intel DMG ships without the helper (Intel Macs have no recorder, so there is no editor to open).

## [0.228.0] - 2026-11-01

### Added
- **`record` — screen recording into editable projects (macOS 14+, Apple Silicon).** Type `record` (or press ⌃⇧⌥S) to open the recording HUD: pick a display or a single window through ScreenCaptureKit, choose system audio and the microphone, start after a countdown, pause and resume from a floating control bar, and keep notes in a separate window while you record. If a take fails — at the start, mid-take or while saving — a notice names the reason. Every take becomes a project folder in `~/Movies/Inspector Rust/` with the screen video (system audio included), the microphone on its own track, a pointer-telemetry sidecar (position, clicks, pointer shape) and a project file, so later editing can rework the take instead of a flat video. Inspector Rust's own windows never appear in the recording. The `record` panel lists earlier projects to reveal or delete them; other folders in the recordings folder are left alone.

### Changed
- **`record` replaces the old ffmpeg region recorder.** The marquee-and-ffmpeg recorder (and its stop bar) is gone, and with it the dependency on ffmpeg and a loopback audio device for recording. ⌃⇧⌥S now opens the `record` HUD. On Windows, Linux and Intel Macs there is no recorder any more: Intel Macs show the reason in the HUD, and on Windows and Linux the shortcut is no longer registered, so the key combination stays free for other apps.

## [0.227.0] - 2026-10-30

### Fixed
- **The macOS download includes the OCR helper.** Both Apple Silicon and Intel DMGs now bundle `ir-ocr` before signing, so downloaded builds also keep Vision's prepared text model across app updates.

### Added
- **The changelog in Settings.** Settings → Info → Changelog lists every release with what changed in it, newest first: ten at a time with "Older releases", a search over versions, dates and text, and the installed version marked. The text loads only when the section scrolls into view, so opening Settings stays fast.

### Changed
- **The changelog is English throughout.** Entries from 0.143 to 0.161 that had been written in German, and German UI labels quoted in English entries, are now English. Three internal details were removed: a server address with a database name, a home-folder path with a user name, and a private network address in an example (now a documentation address). Tests keep it that way: they fail on keys, tokens, passwords, private or server addresses, e-mail addresses, home-folder paths and German text.

## [0.226.0] - 2026-10-29

### Fixed
- **OCR no longer takes over a minute after every update.** macOS prepares Vision's text model once per program file, and the app's file changes with each release — so the first OCR after an update waited 64–112 s. Recognition now runs in a small bundled helper (`ir-ocr`) that stays identical across releases, so its prepared model survives updates (fresh helper process: 0.7 s, then 0.3 s per full page).
- **OCR failing with "CRImageReaderError 1".** On this Mac the Neural Engine stopped loading freshly prepared models; recognition now runs on the CPU (same result, ~0.3 s per page). A failed helper is replaced by a fresh one, and the background warm-up retries up to three times.

## [0.225.0] - 2026-10-22

### Added
- **Lyrics of a song on another device:** `transcribe --room` (also `--raum`, `--song --mic`, or "Song from another device" in the panel) listens through the microphone to a song playing elsewhere — a stereo, a phone, the radio. Measured with a song from the speakers: 20-s pieces keep 60 % more text than the 12 s used for dictation, so the microphone song mode uses those.
- **Song recognition while writing along:** in both song modes (`--room` and `--song`) Shazam tries to recognise the song every 8 s. When the lyrics catalogue has it, its exact lyrics are copied at the stop instead of what was heard, and the slow final pass is skipped. The panel shows the song with its cover.

## [0.224.0] - 2026-10-21

### Added
- **Lyrics from a song as it plays:** `transcribe --song` (also `--lyrics`, `--system`, or "Transcribe song" in the panel) writes down what this Mac plays. It records the system audio directly instead of the microphone, so the music stays at full volume. Through the microphone a loud song came back as nothing; taken digitally Whisper reads the sung lyrics.

### Changed
- **Dictation no longer turns the music down.** 0.222.4 lowered the volume to 10 % while recording; that is now opt-in (`transcribe.duck_audio = true`) and never happens in song mode.

### Fixed
- **Invented repeated lines on music:** Whisper looped one line on instrumental passages and the filter let it through. Three or more identical lines in a row are now dropped (a line sung twice stays).
- **Wrong language on short music chunks:** an English song was detected as Shona. The first chunk with confident text now settles the language for the rest of the session and the final pass.

## [0.223.0] - 2026-10-21

### Added
- **Capture song lyrics:** `shazam lyrics` (or just `lyrics`) identifies the song playing from the microphone, fetches its lyrics from lrclib.net and puts them — headed by "Title – Artist" — into the clipboard and the clipboard history. The lyrics view opens with a confirmation. It runs in the background, so closing the popup doesn't stop it; a toast then says whether lyrics were copied. A song without a catalogue entry gets "No lyrics found" and the browser-search button.

## [0.222.4] - 2026-10-21

### Fixed
- **Dictation stayed empty while music played from this Mac:** with Spotify on the built-in speakers at 100 % the microphone heard the music louder than the voice and Whisper returned nothing usable. While recording, the system output is now turned down to 10 % and put back when the recording stops (not if you changed the volume meanwhile; also on app exit). The live view says so. Setting `transcribe.duck_audio = false` turns it off.

## [0.222.3] - 2026-10-20

### Fixed
- **OCR often took too long:** Apple's text model costs about 0.1–0.3 s once loaded, but **69–76 s** when macOS has to load it again (measured: the first run of a new build, and after the system drops it). The model is now loaded in the background 20 s after app start, after every wake / display change, and the moment OCR is triggered — while you are still dragging the region. The log now records the recognition time of every OCR.
- **`bpm` and `equalizer` showed negative dB:** they displayed raw dBFS (−40 …) while `db` shows the estimated level (dBFS + 90). All three now show the same positive value.

## [0.222.2] - 2026-10-20

### Fixed
- **Dictation suggestions:** `--start` now always comes before `--stop` while nothing records (and `--stop` first while a dictation runs). The order used to follow usage habit, and since every dictation is one start AND one stop, `--stop` could win while idle.

### Added
- **Dictation diagnostics in the log:** worker path, model events, a 5-second line with sample count, input peak and segment state, every decoded piece (length only, never the text) and the end of the session — a dictation that shows nothing can now be traced.

## [0.222.1] - 2026-10-20

### Fixed
- **Dictation with music playing:** an energy-based pause detector cannot tell a voice from music, and it discarded everything it did not count as speech — with music on, whole sentences were never transcribed. The recording is now cut into back-to-back pieces (only true silence is skipped) and Whisper decides what is speech; its low-confidence inventions on music are dropped. Measured with a song mixed under the dictation: complete text up to music as loud as the voice, two wrong words at twice that level (before: half the dictation missing).

## [0.222.0] - 2026-10-20

### Added
- **Live dictation — `transcribe --start [--language de]`:** records the microphone and shows the text in the preview while you speak (finished sentences kept, the one being spoken greyed). The command then reads `transcribe --stop`, so Enter ends the recording; so does the stop button. Afterwards the accurate model reworks the whole recording and the text goes to the clipboard and history. Keeps running when the popup closes (red light in the footer); the bin icon discards it. Fast `base` model live, `small` for the final text, all local.

### Fixed
- **`repo` on a German system:** git answers in German there, and the check for a missing `origin/HEAD` (and the clone progress phases) read only git's English messages — empty or renamed-branch repositories failed instead of being repaired. git now runs with `LC_ALL=C` for these calls.
- **Flaky snippet tests:** the snippet read cache did not know which database it came from, so parallel tests read each other's rows. It is now tied to the database.

## [0.221.0] - 2026-10-20

### Added
- **All videos on a zdfheute article:** yt-dlp only sees the lead video; the preview now lists every player on the page (title, description, length, thumbnail) — download one or all of them, each file named after its title.

## [0.220.0] - 2026-10-20

### Added
- **ZDF downloads:** links to the ZDF Mediathek (`zdf.de`) and to zdfheute articles with an embedded video (`zdfheute.de`) get the same download row as YouTube — video via yt-dlp, also in the link grabber.

## [0.219.1] - 2026-10-19

### Changed
- `github` charts open on the last year (1Y) instead of 30 days.

## [0.219.0] - 2026-10-19

### Added
- **`github`: history back to the start.** Star and fork curves now reach back to each repository's creation, rebuilt in the background from GitHub's stargazer and fork lists (dates only, no names; whole lists only, at most 60 requests per refresh, nothing below 500 requests left). A dashed line marks where real snapshots begin. Stars, forks and repositories get their 24h…1y changes right after the first refresh.
- **Account age and profile** on the dashboard: years and months since the account was created, bio, company, location, website, stars and repositories per year, follower/following ratio, gists.
- **Stars per month** (last 12 months) on the dashboard, the stars view and every repository.
- **`github insights`:** composition (own/forks, active/dormant/archived), how concentrated the stars are, forks and repositories over time, repositories created per year, fastest-growing repositories, topics, dormant repositories.
- **Repository detail:** age, size, topics, homepage, stars per month, fork ratio, last push, stars in 30 days and a year; watcher history; commits per week (52 weeks), releases with downloads and cadence, languages by code size, views and clones (with push access) — cached for a day.
- Chart ranges 5Y and 1-year changes.

### Changed
- History charts are steps, not diagonals, and a range carries the value in from before it — a quiet repository still has a line.
- The top-5 growth chart picks the repositories that grew most in 30 days, not the biggest.

### Fixed
- Watchers were never kept as history and went stale after the first look; the background refresh now checks them (5 per refresh, once a day each).
- Switching repositories briefly showed the previous one.
- A 30-day change of 0 was coloured green.
- A repository list cut at the page limit marked the rest as deleted.
- After a network error the next automatic refresh waited a whole interval; now 5 minutes.
- "Public repositories" included private ones.
- The JSON export lacked repository count, creation dates, licence and description, and listed history of deleted repositories.

## [0.218.0] - 2026-10-18

### Changed
- **Argument completion lives in the list only.** The floating hint under the search field and the zsh-style Tab cycling inside the field are gone — the options are rows in the list, ↓/↑ choose, the ghost follows the selected row.
- **Enter on an option that ends the command runs it in one keystroke** (`wakelock ` ↓ Enter, `settings ` ↓ Enter). Options with a further level still descend; **Tab** fills without running, so the line can still be edited.
- **Tab on a bare keyword opens the list** (`spotify` + Tab → `spotify ` with all options). On free-value commands (`iris`, `pwgen`, `timer`, …) Tab opens the presets as rows; Esc closes them.
- After a complete Spotify interval the list shows every interval, the current one first, so ↓ + Enter switches it (replaces Tab/Shift+Tab cycling).

## [0.217.0] - 2026-10-18

### Added
- **Click an existing object to edit it in any draw tool.** While the Arrow (or any other add-object) tool is active, clicking an existing annotation now selects it for editing — move, resize, restyle, delete — exactly like the Select tool, instead of only being able to draw new ones. Clicking empty space still starts a new object.

### Changed
- **Dynamic CleanShot-style arrows.** Arrows are now drawn as a single solid, filled shape with a tapered shaft and a bold triangular head, replacing the old thin stroked line + separate head — far more legible on a busy screenshot. Opacity and drop shadow still apply.
- **The default screenshot sound is now a classic camera shutter** (crisp and light), vendored from the `sound-effects` archive — a clearer "a photo was taken" cue than the previous finger-snap default. The old sounds remain selectable in Settings → Sounds (Camera / Snap / DSLR / Switch / Off); an explicit earlier choice is kept.

## [0.216.0] - 2026-10-18

### Added
- **The screenshot editor is now a full object-based annotation editor (CleanShot-X-class).** After drawing, any annotation can be selected, moved, resized, restyled and deleted with the new Select tool (V) — and move/resize/restyle/delete each undo and redo properly. New tools: freehand pen (P), emoji/sticker (M), spotlight that dims around a region (S), and non-destructive crop (C). New styling: a custom colour picker alongside the presets, opacity, a text size independent of stroke width, a drop-shadow toggle, and a "beautiful background" wrapper (solid or gradient backdrop with padding, rounded corners and a shadow). What you see in the editor is exactly what gets saved — the baked PNG never includes the selection handles or the crop dimming.

## [0.215.2] - 2026-10-17

### Fixed
- X/Twitter video links, including `x.com`, `twitter.com` and mobile/www variants, now offer Download video in the search bar and clipboard preview and work in mixed batch downloads. The download row appears before the existing QR action. Frontend and backend classify the actual hostname rather than matching domain names inside another URL.

## [0.215.1] - 2026-10-17

### Fixed
- Spotify commands and exports run with Enter repeatedly while the panel is focused; custom numeric values are preserved. `spotify stop` pauses playback. History interval completion replaces the previous interval, Tab cycles through intervals, and German/English interval names are offered in either app language.
- Translation commands (`tren`, `trde`, `tr` and all language pairs) preserve pasted line breaks, blank lines and indentation in the live preview and copied translation.

## [0.215.0] - 2026-10-13

### Fixed
- **Touchpad gestures now heal themselves after a display sleep even if you only use 3-finger gestures.** The gesture-capture watchdog could only rebuild a dead MultitouchSupport registration when it saw a two-finger *scroll* (a trackpad-only proof added to stop an external mouse causing needless rebuilds). But a 3-finger swipe or tap makes no scroll, so after the display slept and the registration went deaf, gestures stayed dead until you happened to two-finger-scroll. Now, when **no external pointing device is attached**, an ordinary pointer move counts as "the trackpad is in use" too — so a dead registration heals within ~15 s of you coming back to the machine, no scroll trick needed. When an external mouse *is* present the stricter scroll-only rule stays, so the old "~100 rebuilds/day" regression can't return.

## [0.214.0] - 2026-10-12

### Added
- **Argument suggestions for commands with parameters are now a selectable list.** Once you type a space after a command with enumerated options (`spotify history `, `wakelock `, `github repos `…), every option shows as a row at the top of the list and ↓/↑ walk through them instead of dropping into the clipboard history. Enter / Tab / → fill the chosen word (one with further options opens the next level); a second Enter runs the completed command. Bare keywords and free-value commands (`timer`, `iris`, `pwgen`, …) keep just the inline grey ghost as before.

## [0.213.0] - 2026-10-12

### Added
- **German translation, part 3: generated reports, notifications and catalogues.** The timesheet report + project export, the Spotify-history Markdown export, the Markdown→PDF title page, and every status/notification message (timer, transcription, Markdown→PDF) now follow the language setting. The Faker generator catalogue (every generator description + category) and the global-shortcut action labels + cleaner categories are translated too. New CI guards require a German description (`description_de`) on every command row and a German tagline (`tagline_de`) on every command doc.

### Changed
- The macOS permission prompts (Automation, Microphone, Bluetooth) are installed in the OS language.

### Fixed
- The `touch` command row had no German description (caught by the new guard).

## [0.212.0] - 2026-10-12

### Added
- **German translation, part 2: the main window.** Search bar, history list and its toolbar, the whole preview column (translation, colour, calculator, snippets, commands, Bruno, 2FA, password generator, social download, notes, image tools), the text transforms, every command row's label and hint, banners, toasts and confirmation dialogs, the tab bar, the footer, and all of Settings (incl. global shortcuts, gesture bindings, AI providers, Linux shortcuts, About) now follow the language setting. Numbers, money and dates use the language's format.

### Changed
- In German the history toolbar uses short labels ("Fixiert", "Farbe", "Leeren") so it fits the default window width.
- The mockup harness (`mockup.html`) accepts `?lang=de` and handles `set_language`, so screenshots can be taken in either language.

### Fixed
- The `brightness` row said "DDC monitor (external displays)"; it controls every display (built-in and external).
- The password generator's leetspeak hint showed `a→@`; it uses `a→4`.
- The `x!` preview said "15 seconds"; the piece runs 30.

## [0.211.0] - 2026-10-12

### Added
- **Language setting (English / Deutsch).** Settings → Language: follow the system language (default), English or Deutsch. Switching applies live in every window and in the tray menu. Frontend and Rust share one catalogue (`core/frontend/src/locales/en.json` + `de.json`); tests fail if a key is missing in either language, has an empty value, or uses different placeholders. This release lays the groundwork and translates the tray menu and the language setting itself; the rest of the app follows in the next releases.

### Fixed
- **README badges load reliably on GitHub.** The ~300 static badges are now SVG files in `.github/badges/` (`scripts/vendor-badges.mjs`) instead of shields.io links. GitHub's image proxy gave up after ~4 s on about 40 % of them when the page loaded, showing broken images. Only computed and live badges (lines of code, tests, CI, release, stars …) still come from shields.io; `scripts/check.sh` fails if a static badge is linked remotely again.
- **Two README badges showed stale numbers**: "search-bar commands" said 75 (77) and "global hotkeys" 12 (15 = 13 rebindable actions + the two popup hotkeys). Both are now computed by `scripts/update-badges.mjs` and pinned by tests.

## [0.210.2] - 2026-10-11

### Fixed
- **Paused tracks no longer show as playing in the Spotify history.** An open entry that is paused now reads "pausiert" with two still pause bars instead of the animated "running" bars.
- **Silent playback is not counted as listening.** Time only counts while it can be heard: a muted Mac, a system volume of 0 % or a Spotify volume of 0 no longer adds to the heard time. A track that played entirely in silence does not appear in the history; a partly silent one counts only the audible part.

## [0.210.1] - 2026-10-11

### Added
- **Sign in with GitHub works.** The build now carries the public client id of the Inspector Rust OAuth app, so "Connect GitHub" is enabled: Inspector shows a code, opens `github.com/login/device`, and you confirm there. No client secret is involved.

## [0.210.0] - 2026-10-11

### Added
- **GitHub charts that need no history.** The dashboard now draws a language donut (by repositories or by stars), a 12-month column chart of each repository's last push, and bar charts of stars and forks by repository. They come from the current numbers, so a fresh connection shows charts right away instead of only "History collecting…".
- **Spotify history status at a glance.** Each entry has its own icon and a coloured edge. Played to the end is a green ring with a bold arrow into an end stop; partly played is an orange tilde in a ring showing how much was heard (the tooltip gives the %); skipped is a rose double chevron; playing is animated green bars (still under reduced motion).

### Changed
- GitHub line charts got an area fill, an end dot, faint grid lines and labels for the real minimum and maximum.

## [0.209.0] - 2026-10-11

### Added
- **GitHub analytics — `github`.** Followers, total stars, repositories and forks with their 24h / 7d / 30d / 90d changes; a ranking of your repositories (stars, forks, watchers, open issues, language, updated; 🔒 private, archived marked; sort by stars, forks, recently updated, name, growth 7d / 30d); `github repo <name>` with star, fork and issue history; follower and star charts with 7D · 30D · 90D · 1Y · ALL; stars by repository and the top 5 over time; `github trending`. A missing history shows as `—` / "History collecting…", never as 0.
- **Local history** in `history.db`: one account snapshot per refresh interval (1 / 3 / 6 / 24 h) plus one when a number changes; repository snapshots only on change. Repositories are keyed by GitHub's stable id — a rename keeps its history, a deleted repository keeps its past.
- **Sign in with GitHub** (device flow, read-only, public data by default), or a personal access token, or the `gh` login. Tokens only in the keychain — never logged, exported or shown. Private repositories are opt-in.
- **Refresh that respects GitHub:** background check every 5 minutes, GitHub asked at most once per interval, `github refresh` at most once a minute, nothing sent while the rate limit is used up ("Next refresh available: 14:05"); offline the cached data stays ("Showing cached GitHub data · Last updated 4h ago").
- **Export:** `github export json|csv` to ~/Downloads; private repositories only with `private`.
- Settings → GitHub (connection, Disconnect, auto refresh, snapshot interval, private repositories, token under Advanced, rate limit). Tab completes subcommands, sort keys and your repository names. `docs/github.md`.

### Changed
- `settings github` now opens the GitHub section; the clone folder stays under Repositories (`settings clone`).

## [0.208.0] - 2026-10-11

### Added
- **Tab suggests values, not just words.** Typical values where a command takes a number — `spotify volume` 25/50/75/100, `timer` 5min/10min/25min/1h, `shot` 3/5/10 s, `pwgen` 16/24/32, `uuid`, `rnd`, `iris` thresholds — and the artists of your own Spotify history for `spotify history artist`, most played first (names with spaces complete as one value).
- **Habits first.** The argument words of the commands you run are remembered per position; next time the ones you use most come first, and old habits fade (half weight after 14 days). Nothing is hidden, only the order changes. Stored per device.
- **Typo correction.** When nothing matches by prefix, a word one slip away (`histroy`, `pasue`, `dakr`) is offered as `histroy → history`; Tab replaces it. Short words and numbers are never "corrected".
- **New README badges**, computed like the others and checked in CI: Settings sections, commands with Tab completion, rebindable hotkeys, hidden triggers, frontend modules, releases — plus feature badges for Spotify, transcription, Tab completion, pulse, speedtest, AI tasks and more.
- `docs/tab-completion.md`.

### Changed
- The grey suggestion also shows when the case differs (`artist kr` → `aftwerk`); Tab writes the proper spelling.
- `spotify history artist` without a name no longer searches for the word "artist".
- The completer loads with the first recognised command word instead of with every popup start.

## [0.207.0] - 2026-10-11

### Added
- **Tab completes command arguments.** While you type a command's argument — `spotify hi`, `wakelock o`, `settings spo`, `8bit` palettes, `transcribe --language` — the rest of the word appears in grey right in the search field, and a small hint underneath names the word, what it does and how many alternatives there are. Tab takes it, further Tabs cycle through the alternatives (Shift+Tab goes back), → at the end of the line takes the grey text. A space opens the next level (`spotify history ` → `heute`, `woche`, `export` …).

### Changed
- `spotify` no longer reports "Unknown" while you are still typing a known word.
- The weather city list now loads on the first `weather` instead of with every popup start (keeps the start-up bundle under its budget).

## [0.206.0] - 2026-10-11

### Added
- **Spotify integration (macOS).** Inspector keeps a local history of what the Spotify desktop app plays: one entry per track with start, end, the time actually heard and whether it was listened (half the track or 4 min), partially played or skipped (under 30 s). Pause and resume stay one entry; a long pause, a new track or quitting Spotify ends it; plays under 5 s are dropped. Recorded from Spotify's own playback notification — no Spotify account, no Web API, nothing leaves the Mac; stored in `history.db`.
- **`spotify history`** shows the log grouped by day (Heute, Gestern, …) with heard time and status; filter with `heute`, `gestern`, `woche`, `monat`, `artist <name>` or free text; loads 100 entries at a time.
- **Export** as JSON, CSV or Markdown (`spotify history export csv`, or the buttons in the panel) to `~/Downloads`, with ISO 8601 timestamps; never overwrites.
- **`spotify`** shows the current track with progress and controls; `spotify play | pause | toggle | next | previous | volume <0-100> | seek <s>` control the app (asks once for the macOS Automation permission). Settings → Spotify: recording on/off, covers (off by default — they load from Spotify's image server), clear history.

## [0.205.0] - 2026-10-11

### Added
- **`transcribe [path] [--language de]` — local audio/video transcription.** Like `md2pdf`, uses the Finder selection on macOS or an explicit path. Whisper detects the language per file unless specified (`--language` / `-l`), runs in the background and writes a sibling TXT without overwriting existing files. Includes a setup script for the local Whisper environment; requires ffmpeg. No media upload.
- **Transcription progress per file.** `transcribe` no longer closes the overlay: the preview shows each file of the batch with a progress bar, percentage, remaining time and the result. Esc closes the view while the batch keeps running; typing `transcribe` again shows it again. A batch can be cancelled (two clicks); transcripts already written stay.

## [0.204.0] - 2026-10-08

### Added
- **Audio switch in the footer.** The first item of the top row shows where the sound comes out right now — MacBook speakers, a Bluetooth device, headphones — and with boom active `boom → <device>`, because the system output is then boom's virtual device, which says nothing. Clicking opens a small menu upward: pick another output, or switch boom on and off. Picking a device while boom runs moves boom's bridge onto it.

## [0.203.0] - 2026-10-07

### Changed
- **The footer has two fixed rows.** Top: the status indicators and the OCR / Shot / Color shortcuts, with the free disk space on the right. Bottom: the Finder working folder and selection on the left (using the whole row), the version on the right.

### Removed
- **The `⏎ Paste` and `Esc Close` hints and the `1/1000` item counter.** Enter, Esc and the arrow keys work as before.

## [0.202.1] - 2026-10-07

### Security
- **A crafted file or folder name can no longer redirect where `touch`/`echo` write.** The Finder query separated paths with line breaks, but a macOS file name may itself contain a line break: a prepared name (for example from a downloaded archive) could split into a fake second path and point the working folder somewhere else, such as `~/Library/LaunchAgents`. Paths are now separated by the one character a path can never contain, and only paths that actually exist are used. The same fix applies to the Finder selection that `md2pdf`, `rz` and `optim` read.

### Fixed
- **Virtual Finder windows (Computer, Recents, a search) no longer make the file commands fail.** They have no real folder; the Desktop is used instead.

## [0.202.0] - 2026-10-07

### Added
- **The footer shows the Finder folder the file commands work in, and what is selected** — for example `…/website/docs · notiz.md`, or `3 ausgewählt`. The tooltip shows the full path and the selected names; a click shows the folder in Finder. It is read when the popup opens and after `touch`/`echo`/`mkdir` (one Finder query, never in the background).

### Changed
- **`touch`, `echo`, `mkdir`, `terminal` and `daisy` all work in the same folder — the one the footer shows.** A selected file means the folder it sits in, so with a Markdown file selected, `touch` creates the new file next to it; a selected folder is the working folder itself; with nothing selected, the front Finder window (or the Desktop). Before, `touch` used Finder's insertion point, which differs from the selected file's folder in list view with expanded subfolders and in search windows.

### Removed
- **The `↑↓ Navigate` hint in the footer.** The arrow keys work as before.

## [0.201.0] - 2026-10-07

### Added
- **`echo "text" > file` — write text into a file the Unix way.** The text comes first, the file after `>`, as in the shell; `>>` appends to the end. Everything between the quotes is written exactly as it is — spaces, indentation, tabs, and when you paste a multi-line text, its line breaks (the single-line search bar shows them as ↵). Quotes and `>` inside the text need no escaping, so Markdown quotes and HTML go through unchanged. Like the shell's echo, the file ends with a newline. The preview shows the file's content exactly as it will be written before you press Enter.
- **`touch "text" > file` works the same way.** The short `touch name > text` keeps working.

### Changed
- **`>` never overwrites an existing file.** Instead of a generic error, a message says the file already exists and suggests `>>`.

## [0.200.1] - 2026-10-07

### Security
- **The `pulse` notification no longer builds AppleScript from text.** The notification names the biggest memory consumer — a process or app name that any program can choose. The name was escaped, but it was still placed inside the script's source; it is now handed to the script as an argument, so no name can turn into code. A name built to break out of the string is shown as plain text (checked).

## [0.200.0] - 2026-10-07

### Added
- **`pulse` — memory pressure, swap and SSD writes, measured in the background (macOS).** A sampler starts with the app and reads the memory pressure, swap, the kernel's swap and compression counters and the internal SSD's write counter every 5 seconds, and every process's memory footprint and disk writes every 30 seconds — directly from the system, without running any commands. Type `pulse` to see it: the live view shows the pressure (green, yellow, red), how much swap is in use, how fast the Mac is swapping and writing to the SSD (with the estimated swap share), a 15-minute history and the five biggest memory consumers, grouped by app (Gradle and Kotlin daemons, Docker and browser helpers are folded together; processes started in a terminal are shown by their own name). The history covers 1 hour to 90 days: the pressure as a coloured band, SSD writes per hour or day with the swap share highlighted, day cards (written, of which swap, minutes in the red, main consumer) and an estimate of the SSD's remaining life against its rated endurance. Raw samples stay in memory for an hour; the app writes one summary row a minute to a separate database (minutes kept 7 days, quarter hours 90 days, days forever). Optional notification when the pressure stays red. Settings → Pulse. Measured cost: 0.09 % of one CPU core for the sampler, about 12 KB of database writes a minute. Details: [docs/pulse.md](./docs/pulse.md).

## [0.199.1] - 2026-10-06

### Fixed
- **`speedtest` latency now matches speedtest.net.** The ping included the time Cloudflare's server spends answering the request (17–25 ms), so it read 39 ms where speedtest.net said 14. The app now subtracts the server time Cloudflare reports with every answer, the same way Cloudflare's own test page does — the measured value is now 14 ms.

### Added
- **Ping under load.** While the download and the upload run, a second connection keeps pinging; the panel shows both values next to the idle ping, like speedtest.net. Because the app loads the line with a single connection, these values stay lower than tests that use many connections at once.
- **A more detailed speed-test history.** Median, minimum and maximum of download, upload, ping and ping under load across all stored runs; one small chart per metric with its own scale (so a 20-Mbit/s upload shows its movement next to a 400-Mbit/s download); and every run with date, time, download, upload, ping, jitter, ping under load and server. A missing value shows as a dash and as a gap in the chart, never as 0.

## [0.199.0] - 2026-10-06

### Added
- **`speedtest` — measure your internet connection in the preview.** Press Enter on `speedtest` and the preview measures latency, jitter, download and upload against Cloudflare's speed-test servers, with live progress. The result shows Mbit/s, a plain-language verdict (what the line is good for), the server location and the change against your earlier runs. Slow lines stop early instead of sitting through the biggest transfers, so a run takes about 10–20 seconds. Every result is kept locally (last 200), shown as a small history with bars. The run keeps going if you close the panel; reopening it shows the result. Details: [docs/speedtest.md](./docs/speedtest.md).

## [0.198.1] - 2026-10-06

### Fixed
- **Gestures and brightness survive the display going to sleep.** When only the screen slept (the Mac stayed awake), macOS reset the displays' colour tables — which is where the app's dimming lives — and the touchpad stopped sending touches; both stayed broken until the app was restarted. The app now listens for the screens waking, the system waking and display changes, and two seconds later re-applies the saved brightness and restarts the gesture capture.

## [0.198.0] - 2026-10-06

### Changed
- **The volume overlay stays twice as long after a touchpad gesture** — 2.2 s instead of 1.1 s after the last swipe or tap, so the level can actually be read.

### Added
- **The volume overlay doesn't close while the mouse is on it.** It stays as long as the pointer rests on the card and lingers 3 more seconds after the pointer leaves; moving onto it also stops a fade that already started.

## [0.197.1] - 2026-10-06

### Fixed
- **Trackpad gestures recover again when the touch capture goes deaf together with its scroll tap.** The self-healing watchdog only rebuilt the capture after it saw a trackpad scroll that produced no touch frames — but that proof comes from the app's own scroll tap. When the tap stopped receiving events at the same moment as the touch registration, the proof never arrived and gestures stayed dead for hours until a restart. The watchdog now also compares the tap against the system's own scroll clock: if the system saw a scroll that the tap missed while no touch frames arrive, it rebuilds the capture (same backoff as before). A wheel mouse can't trigger this, since a working tap sees its scrolls too.

## [0.197.0] - 2026-10-05

### Added
- **Control the volume with the mouse in the volume overlay.** Click the bar to jump to that level, or hold and drag to slide it. While you hold the mouse the overlay never fades; after any mouse contact (moving over it, clicking, letting go) it stays open for 3 seconds. The overlay only takes the mouse while the pointer is on its card — anywhere else it stays click-through as before, so it never swallows a click meant for the app underneath. After a drag, keyboard focus goes back to the app you were in.

## [0.196.1] - 2026-10-05

### Fixed
- **The overlay no longer moves after using the colour picker.** Picking from the colour modal's "pick from screen" button used to re-show the overlay somewhere else: before the pick it was moved to the screen under the cursor, a leftover from the old system sampler that the current loupe no longer needs.
### Changed
- **A picked colour now ends the job**, the same way as the eyedropper hotkey (Ctrl+Shift+C): the hex goes to the clipboard and history, and the overlay is hidden instead of coming back. Cancelling the pick (Esc) brings the overlay back where it was, with the modal still open.

## [0.196.0] - 2026-10-05

### Added
- **`limits`: pace and projection for every limit.** Each bar now answers "am I on plan?" and "when does it run out?": a thin tick marks the even line through the window, a hatched stretch shows where you'll be at the reset (with a red cap past 100 %), and a line underneath says "7 points of headroom · expected 78 % · resets Sun 01:00", "empty Thu ~14:20 (Wed 10 pm – Fri 9 am)" or, for the session, "empty in ~1:40 h". When the Token Tracker runs and delivers a forecast (≥ 0.8.0), its calibrated projection is used and weekly limits get a fold-out chart of the window — plan, actual, measured points, projection with band, the 100 % crossing, previous weeks and nights shaded; which charts are open is remembered. Without it, each limit gets a linear estimate from the current rate, marked "rough estimate". Codex limits get the same; Antigravity reports no percentages and stays without.

## [0.195.0] - 2026-10-05

### Added
- **Free disk space in the footer.** The popup footer now always shows how much space is left on the disk that holds your home folder (e.g. "8.3 GB free"), read live from the operating system. On macOS it is the same figure System Settings shows under Storage — it includes space macOS can free on demand, so it is larger than `df`'s free column — and the tooltip uses the same wording ("Macintosh HD — 8.3 GB available of 494.38 GB"). The number turns amber under 20 GB or 10 % of the disk, and red under 5 GB or 2 %. It refreshes every time the popup opens and every 30 seconds while it stays open; nothing is read while the popup is hidden.

## [0.194.0] - 2026-10-05

### Changed
- **Settings sorted into categories.** The 40 settings sections had grown in the order they were added, so related settings were scattered. They are now grouped into eight categories in a fixed order, basics first: Allgemein · Tastatur & Kurzbefehle · Zwischenablage & Aufnahme · Snippets & Textersetzung · Trackpad & Windows · Commands · Services & Access · Sync & Backup, with "About" at the end. Each category has a heading, and a bar of chips at the top of the Settings tab stays visible while you scroll, shows where you are and jumps to a category. Every section keeps its content; `settings <section>` deep links still work and now also find the clipboard-history hotkey, paste, capture, keyboard shortcuts, auto-expansion, direct snippet hotkeys and About.

### Fixed
- **`settings <section>` landed in the wrong place for sections further down.** The jump ran while the sections above were still loading their values; they grew afterwards and pushed the target away (`settings sync` stopped in the window palette). The target now stays pinned while the page settles, until you scroll yourself.

## [0.193.0] - 2026-10-04

### Added
- **Bind trackpad gestures yourself.** Settings → Touchpad gestures now has a table of gesture → action that you can add to, edit, switch off and delete any time. Gestures: swipe up, down, left or right and tap with 3, 4 or 5 fingers, plus tip-tap left/right. Actions: volume up/down, mute, next/previous tab, any key shortcut (recorded like the hotkey fields), an Inspector Rust action such as OCR or a screenshot, opening a URL or a file/app by absolute path, or running an approved AI task. Each binding can apply everywhere or only while one app is in front (that one wins over the global binding), and the typing guard can be switched per binding. "Perform the gesture" takes the gesture and finger count straight from the trackpad without firing it. Two active bindings on the same gesture are refused, changes take effect with the next gesture, and "Restore defaults" brings back the starting set. Existing setups keep working unchanged: until you save, the bindings are derived from the old volume/mute/tip-tap switches, which the table replaces. See docs/gestures.md.

### Changed
- **`usage` opens the usage limits.** `usage` now shows the Claude/Codex/Antigravity limits (the `limits` panel) and is offered by autocomplete while you type (`us`, `usa` …). It replaces the alias `quota`. The token tracker keeps its own command `tokens`; `usage` no longer opens it.

## [0.192.0] - 2026-10-04

### Fixed
- **`8bit` / `16bit` keep the computer usable.** The overlay replaced the whole screen — menu bar, Dock, menus, dialogs and the window you were working in — with a delayed, pixelated copy: text was unreadable, clicks missed, and menus appeared a frame late. Now the overlay sits below the menu bar, Dock, menus, dialogs and notifications (and keeps them out of the capture, so no stale copy shows through); the active window stays real by default — the overlay is transparent there, with a thin frame around it, and follows an app switch within a tenth of a second; and the whole overlay fades out the moment you type, scroll or drag, coming back softly after a short pause (Settings row "Hide while typing/scrolling"). The cursor lens in "Original" also shows the real screen instead of a copy. Because neither needs fine pixels any more, the capture runs at cell resolution instead of full Retina resolution in the default setups. Pixelating the active window finely is still an option. Saved settings from 0.190/0.191 switch to the real active window once on first load. On Windows the active window and the lens are real too; fading out while typing and freeing the taskbar are not there yet.

## [0.191.0] - 2026-10-04

### Added
- **`task` (alias `ki`) — AI tasks.** Describe in your own words what should happen automatically; Claude (with an API key or through the locally installed Claude Code and its login), Gemini or ChatGPT writes a script and picks the language that fits (zsh, Bash, Python or AppleScript on macOS; PowerShell or Python on Windows). You review it — deleting, `sudo`, piping a download into a shell and similar lines are flagged — ask for changes in a sentence, and approve it. The approval covers exactly that version: any later change to the script needs a new one, and an unapproved script never runs. Approved tasks run on an interval, at a time on chosen weekdays, when files appear in a folder, when the app starts or when the computer wakes; each run has a time limit (stopped together with everything it started), and every run is logged with exit code and output. One switch pauses all of them. Keys, models and a test button live in the new Settings → KI-Anbieter; keys are kept in the keychain. See docs/ai-tasks.md, which also lists ideas for further triggers.
- **Transform what you typed, even when it names an app.** Typing `BRIDGE` offered only "launch Code Bridge" — the text itself had no row, so it couldn't be turned into lowercase, Base64 and the rest. The list now shows the typed text directly below the app hit: launching stays the first entry, the text is one ↓ away, its preview opens the transform chips straight away (⌘1–9 work as on clips), and Enter pastes it as typed.

### Fixed
- **Hex-grid density fields (Settings → Window palette) no longer fight your typing.** Every keystroke was saved on its own, and the app corrected out-of-range values on the spot: typing 12 saved 1, which came back as 2, and the next digit landed behind it (22); the field also lost focus while a save ran. The fields now keep what you type and save on Enter, when you leave the field, or after a short pause once the number is complete; Esc throws the edit away, and an emptied field returns to the saved value. The fields accept 2–24 as the backend always did (they showed 16 as the maximum), and saving columns and rows in quick succession no longer lets one undo the other.

## [0.190.0] - 2026-10-04

### Added
- **`gestures` (alias `gesten`) — see what the gesture guard sees.** A panel draws your trackpad live: every contact as an ellipse, coloured as finger, thumb, palm or not yet decided; contacts that landed in an edge zone dashed; the zones shaded; a badge while a recent key press blocks volume and mute. Sliders for the guard's thresholds — edge zones per device (built-in or external trackpad), palm size, thumb ratio, typing windows, cooldown, swipe travel, tap length — take effect immediately without restarting the capture, with a reset to the defaults. Below, the last 20 decisions: what was recognised, whether it fired, and which level stopped it if not. `gestures on`/`off` switches the gestures. It only reads while the panel is open (0.6 µs per frame measured); the live trackpad needs per-contact data (macOS, Windows). See docs/gestures.md.
- **Gesture recording, misfire reports and calibration.** `gestures record` (or the button in the `gestures` panel) saves the next 30 seconds of raw trackpad frames as a JSON trace — touch data and the times of key presses, never which key; stays in the app data folder. Something fired by itself? Press ⌃⇧⌥G (rebindable under Global shortcuts): the last 3 seconds are saved as an "unintended" report that also names what fired; a toast confirms it. The panel lists every recording, replays one against your current settings (every recognised gesture as fired, blocked with the reason, or ignored) and deletes one or all. `gestures calibrate` walks you through about 20 seconds — palms resting as when typing, then only the thumb, then three-finger taps and swipes — and proposes palm and thumb thresholds for your trackpad; nothing is saved until you confirm, and where two classes overlap it keeps the value and says why. 15 fixed scenarios pin the gesture behaviour, including the known gaps. See docs/gestures.md.
- **`limits` (alias `quota`) — your Claude subscription limits in the preview.** Session, week across all models, per-model week, extra usage and the weekly split by surface, as claude.ai shows them; each with a bar, the percentage and when it resets (relative and in Berlin time). It reads Claude Code's login read-only — no refresh, nothing written back; an expired token says "start Claude Code once". Asks every 5 minutes while the panel is open (2–60 selectable), backs off on 429 and keeps the last values with their timestamp. Limit types it doesn't know yet are still shown under their raw name; internal codename budgets are left out. Below Claude: **Codex** (5-hour window and week, read from its local session files — as fresh as your last Codex turn, no network) and **Antigravity** (whether its quota is used up and when it frees again, read from its logs; it doesn't expose percentages). Uses an undocumented endpoint, so it may change.
- **`8bit` / `16bit` — live retro overlay.** Shows your whole screen live in retro style while you keep working: pixelation, a fixed palette in 8-bit (NES, C64, PICO-8, Game Boy, CGA, greyscale) or a reduced colour depth per channel in 16-bit (SNES, Mega Drive, Amiga), Bayer dithering, scanlines, CRT curvature, opacity. A focus mode draws the active window finer, a cursor lens shows the area under the mouse in detail, and stage 2 adds retro window frames with pixel-font titles and a sprite cursor. The panel has every setting, a live preview and presets (Show, Alltag, Retro-Arbeit, your own). Ctrl+Shift+Alt+8 starts and stops it from anywhere (rebindable), Ctrl+Shift+Alt+9 toggles the focus mode; the tray menu has "Retro-Overlay beenden"; `--retro` and `--retro-preset <name>` work from the command line. It stops on screen lock, sleep and user switch and rebuilds when monitors change. macOS uses ScreenCaptureKit and a Metal shader; Windows (10 2004+) uses Windows.Graphics.Capture and Direct3D 11 and is not yet tested on a real machine; Linux is not supported. Measured on an M1 Pro: about 7 % CPU while the screen changes ~56 times a second, nothing while it is idle.

### Changed
- **Gesture guard.** Inspector Rust's own trackpad gestures now pass a four-level filter before they fire (macOS; Windows and Linux get the typing and plausibility levels). Contacts are classified as finger, thumb or palm — a flat thumb low on the pad no longer turns a 2-finger tap into a mute. Contacts that land in an edge zone (3 % left/right, 5 % top/bottom) are ignored, so a sleeve or wrist brushing the top edge no longer changes the volume. A swipe that a fourth, still finger joins is rejected. The typing block is 250 ms after a single key and 600 ms inside a burst (previously 0.5 s for everything); key presses with ⌘ or ⌃ are shortcuts and don't count, and unmute and tab switching are still never blocked. On macOS the key times come from the app's keyboard monitor — only when, never which key — which now also runs when only the typing guard needs it (Accessibility grant required; without it every key press gets the 600 ms window). A 150 ms cooldown follows every gesture. Every rejected gesture is logged with its level and reason. All other gestures behave exactly as before — pinned by replaying the same scenarios. See docs/gestures.md.
- **`touch name > text` keeps line breaks.** The search bar is a single-line field and silently dropped every newline, so a pasted list ended up glued into one line in the file. A multi-line paste after `>` (or a pasted `touch x.txt > …` command) now shows its breaks as ↵ and writes them as real newlines, indentation included; multi-line files end with a newline. The command row says how many lines the file will have.
- **Text transforms say what they copied.** Changing an entry with a string manipulation (Remove vowels, UPPERCASE, Base64, … via the chips or ⌘1…9) now shows a short snackbar with the transform and a preview of the result — before, the clipboard write was silent, and with the chips hidden you could not tell whether a shortcut did anything. A failed write says so instead. The commands `rmvvls`, `slug`, `hash`, `uuid`, `json` and `jwt` confirm the copy with a toast.

- **Gesture guard on Windows and Linux.** Windows now reads every Precision Touchpad contact itself — position, contact id and the touchpad's confidence bit — and runs the same four filter levels as macOS: a contact the touchpad marks as "not a finger" counts as a palm until it lifts, edge zones apply, a joining finger rejects a swipe, and the typing block gets every key press from the text expander's keyboard hook (only when, and whether Ctrl or a Windows key was held — AltGr still counts as typing). The `gestures` panel shows the live trackpad, records and calibrates on Windows too. On Linux the app switches on libinput's disable-while-typing and disable-while-trackpointing for its own gesture events (the desktop's cursor is untouched), takes key times from libinput, and treats a swipe libinput cancels because the finger count changed as a rejected gesture. Windows and Linux are compiled and unit-tested but not yet tried on real machines. See docs/gestures.md.

### Removed
- **`mdn` web-search bang.** The other bangs (`g`, `ddg`, `gh`, `yt`, `npm`, `crates`, `so`, `wiki`) are unchanged.

## [0.189.0] - 2026-09-30

### Added
- **Intel Macs get a release again.** Every GitHub release now carries `InspectorRust_<ver>_x64.dmg` next to the Apple-Silicon DMG. It has every feature except the ML background cut-out: its ONNX Runtime has no Intel-macOS binary, so on Intel the cut-out answers with a clear "not available on Intel Macs" instead of a result.

## [0.188.0] - 2026-09-29

### Added
- **Product page: new hero and illustration, six more gallery views.** The hero now shows the illustrated feature overview; a new section further down carries the "many arms, one hotkey" illustration. The gallery gained units & currencies, calendar, gross-to-net, BPM detector, song recognition and lines of code — rendered from the real app UI with invented data.

### Changed
- **Window palette: only ours appears at the green button.** On by default while the palette is summoned by hovering the green button, Inspector Rust now hides macOS's own tiling menu there (the global AppKit default `NSZoomButtonShowMenu`), so the two popovers no longer stack and the palette sits right under the button again. It takes effect immediately in most running apps; the odd app that still shows the macOS menu picks it up after a restart. Switch it off in **Settings → Window palette**; that restores the macOS menu — but only if Inspector Rust was the one who hid it.

### Fixed
- **Cursor wrap-around with several screens.** Leaving the outermost left or right side now always lands on the far side of the first or last screen; the pointer jumps within one screen only when it is the only one. With vertically offset screens it used to wrap back onto its own screen on the inner side (where the neighbour exists, just not at that height) — that side no longer wraps at all. Vertical wraps stay in the pointer's column.
- **No more "sticky" edge.** The push's overshoot is carried across, the post-warp lockout dropped from 120 ms to 25 ms, and macOS's 0.25 s event suppression after a warp is switched off, so the pointer passes straight through.

## [0.187.0] - 2026-09-28

### Changed
- **`md2pdf` looks like mrxdown and prints real A4 pages.** mrxdown's default PDF template: page numbers, 20/15 mm margins, syntax-highlighted code, math (`$…$`, `$$…$$`), Mermaid diagrams, GitHub callouts (`> [!NOTE]` …), local images embedded, and a title page when the frontmatter has a `title`. Scripts inside the Markdown never run (content policy like mrxdown's CLI).
- **`md2pdf` never overwrites.** The PDF lands in the same folder under the same name; if that name is taken it becomes `name 2.pdf`, `name 3.pdf` … like the Finder's "keep both". A typed path wins over the Finder selection, and a missing/unsuitable file is named in a message instead of a generic error.

## [0.186.0] - 2026-09-28

### Added
- **`convert` / `cv` — units and currencies.** `cv 165 mph` shows every speed unit in the preview as you type; add `in kmh` (or `to`, `nach`, `->`, `=`) and Enter pastes that number. Fourteen categories (length, area, volume, mass, temperature, speed, time, data SI + binary, energy, power, pressure, fuel consumption, angle, currency). Unit autocomplete with a live sample while you type (`cv 165 mp` → mph · 265,5 km/h). The preview has category chips and its own value / unit / target controls that write back into the search bar. Currencies from the ECB reference rates (frankfurter) plus Bitcoin and Ether (CoinGecko), cached and shown with their date when offline. Only the rate URLs are fetched — never the amount.
- **Product page: [inspector-rust.celox.io](https://inspector-rust.celox.io)** (also reachable as `inspectorrust.celox.io` and `ir.celox.io`, which redirect there). Features, install steps, FAQ and a one-click download: `/download` picks the file for your system, `/download/<target>` names one (`macos`, `windows`, `windows-exe`, `linux-deb`, `linux-appimage`). A server timer follows new releases every 15 minutes, so the page never needs a redeploy for a version bump. Five languages; sources in `website/`, generated from `website/site.json`.
- **Every feature on the website:** [inspector-rust.celox.io/#all-features](https://inspector-rust.celox.io/#all-features) lists all 174 features in 13 areas (collapsible, filterable), mirrored from `features.txt` by the site's release timer — a new feature appears within 15 minutes of its `features.txt` line reaching `main`, without a deploy. `website-features.test.ts` keeps the file in a shape the website can read.
- **Lines of code and unit tests on the website:** an "In numbers" strip on [inspector-rust.celox.io](https://inspector-rust.celox.io) shows both, from `.github/repo-stats.json` — written by the same script as the README badges and picked up by the site within 15 minutes of a push.
- **Mockups on the website:** the hero, a gallery of twelve captioned screens ("A look inside") and the easter eggs now show the real app with invented data — rendered by `scripts/website-mockups.mjs` from `core/frontend/mockup.html`, which runs the UI against a dummy backend. A long press on "© 2026 Martin Pfeffer" in the footer opens the easter eggs.

- **Pasting a link offers a QR code:** a bare `http(s)://…` or `www.…` link in the search bar gets the same row as `qr <link>` — live preview, Enter copies the PNG, Save PNG / STL.
- **3D-printable QR codes have rounded corners** on the base plate.

### Fixed
- **No on-screen feedback for trackpad volume/mute gestures (and other status toasts after the first).** Only the first status toast of a session showed; after it was hidden, the reused toast window came back blank and stayed invisibly on screen. Each toast now gets a fresh window, and a watchdog removes one that never dismisses itself.
- **The app froze for seconds during everyday actions.** Loading app icons while typing, previewing images, optimising/scaling/cutting out images, creating files in the Finder, launching apps, installing the boom driver (while its password dialog was open) and more ran on the main thread and blocked hotkeys, the tray and every window. 18 more commands now run in the background; a test keeps them there.
- **Trackpad gestures dropped out intermittently.** The watchdog that heals a dead trackpad registration fired whenever the pointer moved without trackpad frames — which an external mouse does all day — and tore the gesture capture down and rebuilt it ~100 times a day. It now only acts on proof: a two-finger trackpad scroll that produced no touch frames. Rebuilds also unregister the old callback.
- **The hotkey re-opened the overlay instead of closing it** (regression from the previous fix): the overlay stays on top when you click elsewhere, so a visible but unfocused overlay is now closed again. Only an overlay on another screen than the pointer is fetched over.
- **An open overlay could stay invisible** (window shown but its content still in the hidden start state), swallowing clicks and making the next hotkey press do nothing. The overlay now reveals its content whenever its window becomes visible or focused, and restores it if closing fails.
- **`dezibel` / `db` shows a positive sound-level estimate (SPL convention dBFS + 90, the same as `iris`).** The previous readout showed the distance below full scale, so louder sound produced *smaller* numbers. Now a quiet room reads around 35–50 dB and speech around 60–75 dB. It is an estimate from the microphone signal, not a calibrated sound-level meter.
- **README download table:** Linux lists the released `.deb` and AppImage instead of "build from source", and macOS says 11+ (Apple silicon never ran 10.15).
- **The website's changelog** showed 494 of 539 releases as sub-headings (their headings use an em dash) and rendered all of them at once — ~11 000 elements, which stalled older machines. It now recognises every heading style, renders code blocks and tables, and loads 10 versions at a time ("Older versions" for the rest): opening takes ~50 ms instead of ~550 ms.
- **Website scrolling on older Macs:** the top bar no longer blurs what's behind it on every frame.
- **Flappy Bird resumed without its pipes** in development builds: React StrictMode ran the canvas effect twice and the second pass started a new game under the restored score.
- **The overlay sometimes didn't appear on the hotkey.** With "close on click outside" off, the overlay can stay open but unfocused — behind other windows or on another screen. The hotkey saw it as open and *closed* it, so the press seemed to do nothing. It now only closes a focused overlay; otherwise it brings it to the front on the screen under the cursor.
- **The version number in the footer now shows reliably, at the bottom right.** It was read through a Tauri plugin permission that could be refused silently, and then nothing was shown.
- **Screenshots and OCR no longer freeze the app while you pick a region.** `shot`, `shotfull`/`shotwin` (including the self-timer, up to 60 s), `shotlast` and OCR ran on the main thread, so tray, hotkeys and every window hung until the capture finished. The same applied to the Finder-selection read (used by `rz`), the Finder-automation check in Settings, the `kill` process list and the ffprobe calls of trim / audio swap. All of them now run in the background.
- **Live translation could show the translation of an older input.** A slow response for text you had already edited away could overwrite the current preview, so Enter copied the wrong translation.
- **Closing `shazam` right after opening it could still record for 10 s** in the background, with nothing on screen.
- **Bluetooth live capture could keep running after the panel was closed** if you closed it while the capture was starting.
- **`iris` could arm itself again after being disarmed** when the stop arrived while the start was still setting up (and two quick starts could replace each other). Start and stop now wait for each other.
- **A second timer with the same label cut its own banner short**, and a quick close→reopen of the popup could cut the list entrance short.
- **Event listeners leaked on tab switches** in Settings (autostart, auto-backup, cloud sync) and in the benchmark panel.
- **The green REC and violet Dark-Wake LEDs pulsed with a red glow** — the shared pulse animation carried a hard-coded red shadow that overrode each LED's own colour.
- **Buttons with a press effect snapped their hover colour** instead of fading it.

### Changed
- **Thinner base plate for 3D-printed QR codes:** 0.8 mm instead of 2 mm (the raised code stays 0.6 mm), so switch filament at 0.8 mm. Four layers at 0.2 mm.
- **Generated QR codes have a slimmer border:** two modules instead of four (preview, PNG and STL alike). Phone scanners read it fine; the codes no longer look undersized in their frame.
- **Faster popup and list:** the history list no longer decrypts and transfers every text clip twice (the preview fetches the full text only when the list row carries a shortened preview); moving the selection re-renders only the two affected rows instead of every visible one; each keystroke rebuilds the list once instead of twice; timestamps reuse one date formatter.
- **Every auxiliary window starts lighter:** the start-up bundle each window parses dropped from 332 KB to 216 KB (the `x!` window was the last one loaded eagerly and pulled in all command docs).
- **2FA codes are fetched when they change, not every second** (`otp …` rows and the `2fa` overlay); the "N s remaining" text ticks on its own.
- **Copies from excluded apps** (password managers) are dropped before the clipboard image is read and encoded, not after.
- **Time tracking wakes up far less often** (was ~7 times a second while tracking).
- **Subtle animations** where state changed abruptly: "Copied"/"Saved" confirmations, the clip-note popover, 2FA tab switches and toasts, the Snippets editor pane, phase changes in `weather`/`shazam`/`clean`, and footer indicators appearing or changing state. All use the existing timing tokens, animate only opacity/transform, and follow the Animations setting (Full/Reduced/Off).

## [0.185.0] - 2026-09-25

### Added
- **What happened in the last 24 hours and 7 days — at the top of the `repo` panel.** A new **Activity 24 h / 7 days** card shows commits, lines added / removed, files changed, active contributors and new tags, each with the change vs the equally long period before (↑ / ↓ / ±0, deliberately neutral colours — fewer isn't automatically worse). Windows are rolling from now and half-open, so a commit exactly 24 h old counts to the previous day, never twice; the time used is the **commit** time, so a commit rewritten today (rebase, cherry-pick) counts today.
- **GitHub numbers for GitHub repos:** pushes (Events API — since 2025 a push event no longer carries its commit count, so pushes are counted), pull requests opened / merged and issues opened / closed (pull requests filtered out of the issues list). Loaded separately after the analysis, with the saved token or `gh` login; rate limits, missing access and network errors show a hint while the git numbers stay. The Events API returns at most 300 events — when that cap is reached the count reads **≥ n**. Pull requests and issues are fetched newest-update-first; when any kind hits the 3-page limit inside the 14-day horizon, only the windows it no longer fully covers read **≥ n**, and a comparison is shown only when both periods are complete (— otherwise), so a truncated previous week can never produce a false ↑. GitHub also delivers events with a delay of up to several hours; the card says so.
- The HTML/PDF export leads with the same table (GitHub rows when they were loaded).
- **Six more computed README badges:** IPC commands, UI components, test suites, SQLite tables, events and Rust modules — all counted from the source by `scripts/update-badges.mjs` and pinned by `readme-badges.test.ts`.

### Fixed
- **Four README badges were hand-typed and stale:** IPC commands said 284 (real: 419), Rust modules 71 (97), SQLite tables 5 (16), events 33 (55). They are computed now, so they cannot drift again.

### Tests
- New unit tests for the repo feature's edge cases: bucket labels on junk input, month starts across year and leap boundaries, top-level-dir grouping, heatmap and churn SVG scaling (incl. a 100:1 skew), annotated vs lightweight tag dates on a real temp repo, GitHub timestamp parsing with offsets, open PRs/issues counted as opened only, contributor identity keys, clone-dir fallback, and frontend range titles / error hints / delta-from-zero / coverage boundaries. Every new test was mutation-checked.

## [0.184.0] - 2026-09-25

### Added
- **Code changes at a glance in the `repo` panel.** Right under the range chips a **Code changes** card shows lines added, removed and net for the selected range, with a bar chart per time step (added up in green, removed down in red, one common scale) and the cumulative net line. The HTML/PDF export leads with the same section.

### Fixed
- **The 30-day view no longer says "2 Monate".** The activity heading counted the calendar months a 30-day window touches. Every range now has its own gapless timeline — **days** for 30 T, **Monday-weeks** for 90/180 T, **months** for 1 J / Gesamt — and the heading names the range ("Activity · last 30 days"); the export's activity section follows the same buckets.

## [0.183.0] - 2026-09-25

### Added
- **Paste a GitHub repo URL into the search bar and get its statistics — and clone it with one key.** A bare repo URL (`https://github.com/o/r`, with `.git`, `/tree/…`, `/blob/…`, schemeless, or `git@github.com:o/r.git`) now gets its own red **Repo analysieren** row — no `repo` keyword needed; issue/PR/actions links, profiles and gists are deliberately not matched. A clip containing a repo URL shows the same action in its preview.
- **Time ranges in the `repo` panel:** 30 T · 90 T · 180 T · 1 J · Gesamt switch instantly, counted back from the newest commit (a dormant repo isn't empty for "30 days").
- **New cards:** weekday × hour heatmap, GitHub-style contribution calendar, hotspots (often changed, ≤ 2 authors), bus factor overall and per top-level folder, co-change pairs (commits with more than 30 files ignored).
- **Clone with ⌘K** into a fixed folder (Settings → **Repositories**; default `~/claude`, else Downloads). An occupied name becomes `name (2)`, `name (3)` … — nothing is overwritten, and a failed clone leaves no half folder.
- **Private repos** via the `gh` login (`gh auth token`) or a token in the keychain. The token only ever reaches git as an environment variable for github.com — never on a command line — and is redacted from error messages.

### Changed
- **GitHub analyses go through a clone cache** (max. 5 repos / 2 GB) instead of a throw-away bare clone: the next analysis is a `git fetch`, and cloning copies the cached repo instead of downloading it again.
- **Export writes the selected range** and uses the statistics already in the panel instead of re-cloning the repo; the HTML/PDF report gained the heatmap, calendar, hotspot, bus-factor and co-change sections.

### Fixed (review pass)
- A URL with non-ASCII characters (`github.com/o/éabc`) no longer panics the Rust parser — it is simply not a repo.
- Two analyses of the same repo at once (reopening the panel mid-clone, editing the argument) no longer destroy each other: every cache entry has a process-wide lock, eviction skips entries in use, and the panel re-analyses only after typing settles.
- An expired or revoked stored token no longer breaks **public** repos: an auth failure with a token is retried once without it.
- A filled cache whose `origin/HEAD` went missing (default branch renamed) is repaired instead of showing "no commits".
- The error card now has a real **Erneut versuchen** button (the hint used to promise an `R` shortcut that didn't exist).
- Aggregating all five ranges is about twice as fast on large histories (30 000 commits: 1.58 s → 0.87 s).

## [0.182.0] - 2026-09-22

### Added
- **New cursor wrap-around — "Infinity Monitor" (SopoNext) reimplemented inline; ON by default.** When the pointer is pushed past a **true outer edge** of your display arrangement it reappears on the opposite outer edge (Pac-Man wrap), so a trackpad user never has to swipe all the way back across a wide or multi-monitor desktop. **Multi-monitor-correct:** it wraps only where one point past the edge lands on no display — internal seams between adjacent monitors are never wrapped (macOS already flows the cursor across them), and the warp target is clamped into a real display so an offset/L-shaped arrangement never lands the pointer in a gap. A configurable **corner dead-zone** (default 8 px) keeps macOS Hot Corners reachable, and wrapping is **suppressed mid-drag** by default so it can't drop a window/selection drag. Fully configurable + toggleable in **Settings → Cursor wrap-around** (per-edge, dead-zone, drag). macOS only (listen-only `CGEventTap` + `CGWarpMouseCursorPosition` on a dedicated run-loop thread); needs Accessibility. The wrap geometry is a pure, exhaustively unit-tested core.

## [0.181.0] - 2026-09-20

### Added
- **New `mailcheck <email>` command — layered, honest e-mail deliverability checks.** In the preview it runs independent stages: syntax, domain, DNS resolution + MX records (a minimal DNS-over-UDP resolver in the Rust backend, listed by preference, with the A record as an implicit mail exchanger when there's no MX), and — where outbound port 25 is reachable — a **non-invasive SMTP probe** (EHLO, `MAIL FROM:<>`, `RCPT TO`, then QUIT; it never sends a mail, never authenticates, never probes aggressively). It flags known disposable domains and detects catch-all servers via one extra RCPT in the same session. The headline (DELIVERABLE / DELIVERABLE LIKELY / RISKY / UNDELIVERABLE / INVALID) is derived deterministically from the signals actually obtained — it **never claims a mailbox "exists"**, because most servers deliberately prevent recipient enumeration and port 25 is often blocked (so the mailbox stage is frequently, and honestly, "Inconclusive"). All network work is in Rust with tight timeouts (`spawn_blocking`, so the UI never blocks) and no credentials are involved. Aliases `emailcheck`/`mailverify`/`mxcheck`; cross-platform. The DNS response parser is defensive (fuzz-tested, never panics on malformed replies).

## [0.180.0] - 2026-09-20

### Added
- **`btsniff` gains a live BLE scan (macOS) — Stage 2.** Alongside importing a capture file, pressing *Capture starten* now runs a CoreBluetooth advertisement scanner: every nearby advertising Bluetooth LE device is logged live (identifier, name, RSSI, service UUIDs, manufacturer-data bytes) into the same virtualised timeline, with a LIVE clock + pulsing dot, **Pause** (freezes the view only — the backend keeps capturing and *Resume* flushes the buffered packets), **Stop**, **Leeren**, auto-scroll with a "↓ N neue Pakete" jump, an explicit state machine, a bounded buffer that sheds oldest-first with a visible dropped count (never a silent loss), setup detection, a first-run privacy note, and Space/⌘F/⌘S keyboard controls. The manufacturer-data payload feeds the hex dump + byte-diff, so you can watch a beacon's bytes change. ⚠️ Honest scope: this is a BLE **advertisement scanner**, not a wire sniffer of another app's session — macOS has no public promiscuous-HCI API, so to reverse a phone app ↔ device session, record an Android `btsnoop_hci.log` and import it. Live scan is macOS-only (CoreBluetooth, needs the Bluetooth permission); other platforms keep full file-import with a clean message. Export is JSON.

## [0.179.0] - 2026-09-20

### Added
- **New `btsniff` command — a Bluetooth capture analyzer.** Import a `.pklg` (macOS PacketLogger), `btsnoop_hci.log` (Android/BlueZ) or `.pcapng` (Wireshark) capture and it decodes the whole session — HCI commands/events, ACL, L2CAP, ATT and GATT operations — each with direction (→ TX / ← RX), connection and attribute handle, and UUID. A virtualised timeline scrolls a large capture smoothly; filters (HCI/ACL/L2CAP/ATT/GATT/TX/RX) and full-text search narrow it; picking a packet opens an inspector with the decoded fields, a hex dump, and a **byte-diff against the previous packet on the same attribute** — the payload byte an app keeps changing stands out, which is exactly what you want when reverse-engineering a device protocol. Export the analysis to JSON (timestamp-only filename, MAC addresses stripped from any custom name). It analyses **exported capture files**, not live traffic (macOS exposes no public promiscuous-HCI API), and the defensive parser never panics on a corrupt or truncated file. Aliases `btcap`/`btcapture`/`blecap`; it is separate from the existing `bt` device manager and works cross-platform (a CoreBluetooth live-GATT mode is planned, macOS-only).

## [0.178.0] - 2026-09-20

### Changed
- **`bruno`'s self-employed calculation now uses a leading keyword instead of the `f` suffix.** Type `bruno frei 80000` (Freiberufler, no Gewerbesteuer), `bruno gewerbe 80000` (Gewerbebetrieb, incl. Gewerbesteuer + §35 credit) or `bruno selbst 80000` (business type from Settings). The number is the yearly **profit** (Gewinn); `bruno frei 90000-15000` still computes income − expenses. Putting `frei`/`gewerbe` in the command pins the biggest accuracy lever — Gewerbesteuer — inline instead of hiding it in a Settings default, so the right result needs no prior setup. Tab still flips employee ↔ self-employed; the old `bruno 80000f` suffix keeps working.

## [0.177.0] - 2026-09-20

### Added
- **The popup overlay can be collapsed to a tiny nub and moved.** A chevron at the top-left folds the whole window down to a small handle (minimised in both width and height, ~1 % of its area) so it's out of the way while something runs in the background, and expands it again with another click; the chevron flip is animated. A slim strip along the top is a drag handle — grab it to move the overlay anywhere on screen. Collapsed, it stays put and visible until you expand or dismiss it; each fresh open starts expanded.

## [0.176.0] - 2026-09-20

### Added
- **The screen-recording control bar can be collapsed and moved.** A chevron top-left folds the floating bar to a tiny nub (and back) so it isn't in the way while the recording runs in the background; the top area drags it anywhere. Collapsing shrinks the actual window in both dimensions (~7 % of its size), so it truly frees the screen while staying one click from expanding again.

### Fixed
- **The `dezibel` / `db` meter works again.** It showed "Audio capture failed" (and before that, values far too low). The microphone level is now computed natively and delivered as an event, instead of through a fragile in-page audio graph that a background audio state could starve. Underlying cause: event listening (and window resizing) needed to be granted explicitly in the app's capabilities — the default grant wasn't taking effect at runtime, which had also quietly degraded other live-updating parts of the app.

## [0.175.0] - 2026-09-16

### Added
- **New `lumen` command for live ambient-light readings.** Supported devices show their measured illuminance in lux with a logarithmic dark-to-daylight meter and a softly animated sun. macOS reads `CurrentLux` directly through IOKit, Linux uses available IIO illuminance channels, and unsupported hardware gets a compact unavailable state.
- **A clear (×) button in the search bar.** It appears at the right end of the input as soon as there's text and wipes the whole query in one click; the input keeps focus so you can type again immediately.
- **`stats` now shows every available temperature and fan sensor in dedicated live sections.** Temperature readings get animated cool-to-hot meters; fan icons rotate at a speed derived from their RPM. Unsupported or unavailable sensor groups stay completely hidden, and reduced-motion mode keeps the fan icons still.

### Fixed
- **The search-bar clear (×) button no longer sits among the tabs.** The room reserved on the right for the tab strip was a stale hard-coded 260 px — too narrow for the six tabs — so the × landed on top of the tabs and was awkward to click. The reserve is now measured from the tab strip at runtime, so the × always keeps a clear gap to the left of the tabs (and the input/title never run under them, no matter how many tabs there are). Its hit target is a touch larger too.
- **`dezibel` / `db` no longer shows negative values in the preview.** The meter still measures dBFS internally, but the visible readout now shows the positive distance below digital full scale (for example, `20 dB` instead of `-20 dB`), while keeping the existing smoothing and gauge mapping.

## [0.174.0] - 2026-09-16

### Added
- **`disk` / `daisy` now offers to open Full Disk Access when a folder is unreadable.** A protected folder (e.g. `~/Library/Mail`) used to look deceptively "empty" — its scan walks to zero entries just like a truly empty one. Inspector Rust now detects a permission-denied scan root and shows a clear "Kein Zugriff" card with a one-click **"Open Full Disk Access"** button (jumps straight to the System Settings pane) plus a re-scan. On macOS that's the permission the scan actually needs.

### Changed
- **`disk` / `daisy` on `/home` now just opens your real home folder.** On macOS `/home` is an empty `autofs` mount, so scanning it was a dead-end — and the earlier "open home" button was still one click too many. Inspector Rust now detects the empty `/home` mount and **automatically** scans your home folder (`~`) instead (a brief transitional card, then the home sunburst with a note explaining why). Any other genuinely empty folder still shows a clear "Dieser Ordner ist leer" state.

## [0.173.2] - 2026-09-16

### Changed
- **The `disk` / `daisy` empty-folder state is now actionable, not a dead-end.** An empty `/home` (the macOS autofs mount) shows a one-click **"Open home folder"** button that jumps straight to your home folder, instead of a dangling "/Users/…" note you couldn't act on. The card was refreshed (open-folder icon in a soft disc, clearer copy) and the footer + scan hints are trimmed to what actually applies when there is nothing to collect, right-click or trash.

## [0.173.1] - 2026-09-16

### Fixed
- **`disk` / `daisy` on an empty folder no longer shows a lone "0 B" ring** that read as broken. A folder with no entries — e.g. macOS's `/home`, which is an empty `autofs` mount — now renders a clear "Ordner ist leer" state with its size; an empty `/home` additionally points you at `/Users`, where your home folder actually lives. The scan was already correct (`/home` really is 0 B); only the presentation was confusing.

## [0.173.0] - 2026-09-15

### Added
- **Right-click a ring segment in `disk` / `daisy`** for a context menu that names the exact folder or file (full path) and moves it to the Trash in one click — Finder's secondary-click, alongside the keyboard collector. The Trash is recoverable, so the right-click plus the menu click is the deliberate act (no extra confirm); Esc or a click outside closes it, and the view updates in place afterwards (local prune, no re-scan).

### Fixed
- **The `disk` / `daisy` sunburst no longer clips at the edges.** The SVG viewBox is now derived from the ring geometry (`2×(hubR + rings·ring)` plus padding) instead of a fixed 320 px the outer ring (radius 188) overran by 28 px on every side. It fills the preview width and scales down cleanly on narrower panels.

### Changed
- **Faster `disk` / `daisy` scans.** The parallel walk batches the live-progress counters per directory instead of one atomic per file (a contended cache line across worker threads), builds a file's full path only for the ~30 entries that make the largest-files list, and rejects non-contenders for that list in O(1). Sizes, counts and largest-files are byte-for-byte identical; a warm 108k-file scan went ~112 → ~101 ms (parallel).

## [0.172.0] - 2026-09-11

### Added
- **`ip` command:** shows the public IP, approximate city/country, coordinates, timezone, ISP and ASN, with an offline world map and OpenStreetMap link. Results are fetched on demand and never persisted.

## [0.171.0] - 2026-09-11

### Added
- **QR file exports:** `qr <URL or text>` now offers Save PNG and Save STL directly in the preview, writing to Downloads. STL exports a 2 mm base with 0.6 mm raised modules, a four-module quiet zone and print colour-change guidance.

### Fixed
- QR encoding now preserves UTF-8 text, including emoji and CJK. Oversized content shows an error instead of leaving a stale preview.

## [0.170.0] - 2026-09-09

### Added
- **Scheduled auto-backups to a folder (Settings → Automatische Backups).** Point it at any folder — a Google Drive or iCloud folder, say — and Inspector Rust writes a full backup (settings, snippets, notes, 2FA, optionally the clipboard history) into it on an interval you choose, optionally AES-256 encrypted with a keychain-stored password, keeping the newest N timestamped snapshots and pruning older ones (only its own files). Restore any snapshot from Settings — merge (additive, never deletes) or replace-all (an exact point-in-time restore, with a confirmation). Snapshots use the exact manual-export format, so the existing "Import" button loads them too. Off by default; nothing runs until you enable it. Details: [docs/auto-backup.md](./docs/auto-backup.md).
- **Only writes when something changed.** A full export every hour would otherwise stack byte-identical multi-MB files in the cloud folder. The change fingerprint hashes the CONTENT — ignoring the export timestamp and the backup's own heartbeat settings (which a backup writes as a side effect) — so an unchanged interval writes no file. Encryption keeps the password in the OS keychain only, never in a file; with encryption off, the app warns that your 2FA secrets would be stored in clear text.

## [0.169.2] - 2026-09-06

### Added
- **Changing the volume while muted now unmutes** — up or down, matching what the hardware volume keys do. It covers every volume path on macOS: the 3-finger swipe, Shift+↑/↓ in the popup, and the sound slider. The unmute clears the whole path (default output and, while boom bridges, both bridge devices), so a mute hiding behind boom is cleared too; it only acts when actually muted, so an ordinary volume change is untouched. The decision takes only the mute state, never the direction, so up and down behave identically by construction.

## [0.169.1] - 2026-09-06

### Fixed
- **Mute/unmute no longer strands you in System Settings.** Field report: "after mute/unmute I often have to untick the Mute box in System Settings → Sound to hear anything." The 3-finger-tap (and the `mute` command) was a blind toggle on the DEFAULT output only — boom Audio while boom fronts the system — so a mute sitting on the real output behind it was invisible: the toggle read "unmuted", wrote "muted" on boom Audio, and you were silent twice over; worse, the typing guard's unmute exemption looked at the same narrow read, so the one tap that could have restored sound was the one being vetoed. The log showed the signature — bursts of two and three toggles within seconds, then Settings. Now the toggle decides from the WHOLE path (default output or either boom bridge device muted ⇒ this is an unmute), an unmute clears every device on the path (the same rule the boom panel's Unmute button already used), and the state is read back after writing so the HUD shows what the output actually reports — a write that did not take is logged, not announced.
- Not the rhythm game: `beat-bytes` was suspected; it was not running and installs no audio driver. Mute lives in CoreAudio device properties.

## [0.169.0] - 2026-09-06

### Added
- **`disk` / `daisy` can now delete — DaisyDisk's collector, keyboard-first.** Deleting existed before only on the hovered segment's detail row (mouse-only, gone the moment the mouse moved) and in the largest-files list (files only); the child list — the real navigation surface — could not delete at all. Now **Space** (or ＋) collects the selected row, folders and files alike and across folders, a bar shows the running count and size, and **`⌘⌫`** — the Finder's own "Move to Trash" chord — moves the whole collection to the Trash, **two-stage**: the first press arms (the row or bar turns red and says so), the second commits; Esc, moving the selection or four seconds of silence disarm. With nothing collected, `⌘⌫` trashes the selected row directly. Every ＋ elsewhere (hovered segment, largest files) only *collects* — the sole thing that deletes is the collector's button or `⌘⌫`, so a stray click can never delete.

### Fixed
- **Deleting no longer throws you back to the root and re-scans.** The old flow re-walked the whole folder after every trash (seconds for `~`) and reset the drill to the top, so deleting three things deep in a tree meant three trips back and three re-navigations. The view is now pruned in place — the trashed bytes are subtracted from every ancestor, the largest-files list drops what went under a trashed folder — and **you stay in the folder you were in**. The position is re-resolved by *name*, not by index: removing a sibling shifts every index after it, and a stale index chain kept "working" while silently pointing at a different folder (caught by the new tests before it shipped).
- **Badge updater no longer deadlocks with its own parity test.** Adding a line to `features.txt` turned the frontend suite red (the features badge must equal the line count) — and the updater refused to rewrite badges while a suite was red, so the only way out was a hand edit. The pure count badges (commands, docs, modules, crates, features) are now written *before* the suites run, through one shared rule set for both READMEs; test-count badges stay gated on green suites.
- The volume's free space deliberately does **not** change after a trash: the bytes sit in the Trash until you empty it, and the panel says so. Items that could not be moved (permissions, path gone) are listed with the reason and stay in the collector rather than vanishing silently.

## [0.168.0] - 2026-09-06

### Fixed
- **No more Dock icon — the app lives only in the menu bar.** Inspector Rust is a tray-only background app, but the macOS bundle never declared itself a menu-bar *agent* (`LSUIElement`), so macOS gave it a Dock icon (and a brief Dock flash at every launch, since the app only demoted itself to an accessory a moment after starting up). Two things were needed, because either alone still flashed: the bundle now carries `LSUIElement` (merged from `macos/src-tauri/Info.plist` by the Tauri bundler) so macOS never gives it a Dock icon before launch, AND the app is demoted to an accessory *before* the event loop starts rather than a beat after it — the toolkit otherwise applies its default (Dock-visible) policy at launch, re-adding the icon for a frame. The result is a clean menu-bar-only start: no Dock icon, no flash, only the fedora icon in the menu bar. A macOS-only test pins the `LSUIElement` declaration so it can't silently regress.

## [0.167.0] - 2026-09-05

### Fixed
- **Tip-tap switched tabs far too often.** Four separate holes let everyday trackpad use reach the gesture, and all four are closed:
  - **A slow two-finger scroll was read as a tip-tap.** The "resting finger must hold still" rule was checked frame-to-frame, and at 60–125 Hz each finger of a scroll moves far under the bar per frame — so a brief flick-scroll whose fingers happened to land ≥ 80 ms apart walked straight through and switched a tab on lift. Stillness is now measured **cumulatively against an anchor for the whole attempt**, the way the pre-tap settle rule already did (that fix, from v0.109.0, had simply never been carried past the moment the tap landed).
  - **A drag was read as a tap.** Only the *resting* finger was ever movement-checked, so the classic thumb-anchored posture — thumb parked, index finger dragging to move the cursor or select text — fired a tab switch on every drag. The tapping finger now has its own travel budget: a tap is stationary, a finger that travels is a drag.
  - **A plain two-finger tap (the macOS secondary click) could switch tabs.** When the resting finger and the tap vanish in the same frame, nothing distinguishes the two gestures after the fact — the whole point of the posture is that the resting finger *stays*. That case no longer emits; a tip-tap whose tap lifts first and rest follows is unaffected.
  - **Two fingers lying side by side produced a direction.** A fingertip's contact patch is ~10–15 mm wide, so the old 5 mm minimum separation meant the two patches physically overlapped and "left or right of it" was below the noise floor. It now takes ~1 cm — still far under the ~2 cm between two adjacent fingertips. The height tolerance also dropped from over half the pad to 0.40, so a thumb parked at the bottom edge and an index finger tapping mid-pad no longer count as "the same row".
- **Rejected tip-taps are now visible.** Every disqualified attempt logs its reason once at debug level (`tip-tap rejected: the tapping finger dragged`), on the edge into the rejected state so a scroll doesn't log per frame. Positions are never logged. Diagnosing "it fires when it shouldn't" no longer means guessing.

Deliberate tip-taps are unaffected: the guards block travel, not the user, and a new test drives a realistic tap — a breathing rest finger and a fingertip rolling as it flattens — to prove the tightening left real usage alone. Four new recogniser tests; all 81 gesture tests pass and every new guard was mutation-verified.

## [0.166.1] - 2026-09-05

### Fixed
- **3-finger-tap mute got stuck — the typing guard vetoed the UNMUTE.** Field report: "I keep having to unmute in System Settings." The log showed four taps in one morning discarded as "typing 0.01–0.34 s ago": a tap is dispatched ≥ 160 ms after the fingers lift (settle + tick), and the guard measured key recency against that dispatch — so typing that merely *resumed* after a deliberate tap read as a palm brush. When the vetoed tap was the one meant to unmute, no gesture could undo the silence. The guard now (a) samples the typing clock when the fingers LAND and judges the touch against that plus keys pressed *during* the touch — a key after the lift never counts — and (b) never vetoes an unmute: an accidental unmute costs nothing, a vetoed one strands you muted. The veto log line now names both distances ("… before touch, … before lift").

## [0.166.0] - 2026-09-05

### Changed — performance (PERFORMANCE-PLAN.md, measured before/after)
- **Database compaction**: `history.db` had grown to 331 MB with 39 % dead pages. A full VACUUM (+ `auto_vacuum=INCREMENTAL` so later frees are reclaimed page-by-page) now runs from the hourly maintenance tick when dead space exceeds 10 % (first pass 5 min after launch, never in the start-up window), and on demand via **Settings → Clipboard history → "Compact now"**, which also shows size + dead-space share.
- **Gesture settle ticker parks**: the thread that finalises multi-finger taps woke every 24 ms around the clock (~42 wakeups/s with no finger on the pad). It now waits until a tap cluster actually needs it and parks again after — recognition and timing unchanged.
- **Snippet search no longer decrypts per keystroke**: a process-wide read cache (invalidated by every write path — snippet/category CRUD, backup restore, seed) replaces the up-to-300 AES decrypts the body search did on each keystroke without an abbreviation/title hit.
- **Popup open without a copy since last time is free**: the history refetch on `window-shown` runs only when a `clipboard-changed` arrived while the popup was hidden (dirty flag) instead of unconditionally (1000-row decrypt + IPC per open).
- **41 panels, games and takeovers load lazily**: the eager App chunk shrank from 952 KB to 363 KB; only the open-path components (search bar, history list, preview, footer) stay in the start-up chunk. `scripts/check.sh` now enforces bundle budgets (`scripts/check-bundle.mjs`).
- **Stats collector**: the once-a-minute history sample no longer walks every mounted disk, reads SMC fan keys or host strings it never stores.
- **Measurable**: `scripts/perf-probe.sh` prints one JSON line (startup, idle CPU, RSS, threads, DB size/dead space, bundle sizes); a `db ready in N ms` start-up marker replaces the misleading "db at" timing.
- Verified-no-change (documented in the plan): timesheet heartbeat was already gated to ~6 s; `track_events` queries already use their indexes; `clipboard-changed` emitters already fire once per operation; the `combined` list memo depends only on query-derived state.

### Fixed
- **boom routed the EQ into a virtual loopback** (field: "I can't hear anything" — the log said `restoring remembered output 'BlackHole 2ch'`): a screen recording had made BlackHole the system default, the adoption watcher remembered it as "the device the user was on", and every later bridge start played into a device without speakers. One rule now governs all five real-output decisions: a virtual-transport device (BlackHole/loopback/boom Audio) is never a playback target; aggregate/Multi-Output devices stay allowed.

## [0.165.0] - 2026-09-04

### Changed
- **Window snapping now waits for intent**: the edge-zone preview only appears after the cursor DWELLS at the edge (default 350 ms, configurable under Settings → Window snapping → "Suggestion delay", 0 = the old instant behaviour) — briskly placing a window near an edge no longer triggers window management, and without a visible preview releasing never snaps. A perfectly still cursor is armed by a run-loop tick (drag events alone would never elapse the dwell); the setting applies live. Zone classification and hysteresis are unchanged — arming is a layer on top, and switching zones restarts the clock.

## [0.164.1] - 2026-09-04

### Fixed
- **3-finger-tap mute was dead since ~Aug 18** — root cause was no code path at all: `gestures.mute=false` sat in the settings DB as a lone key (the app's only writer persists all six gesture keys together), most plausibly a leftover external sqlite3 debug write from the mute-debugging sessions of that week. The value is healed; more importantly, the diagnosis hole is closed: a gesture dropped by a per-gesture config switch now logs `gesture dropped by config: Tap (3 fingers) — gestures.mute is off` at the dispatch chokepoint (the typing guard already logged its vetoes; the config gate was the one silent path). The pure `config_drop_reason` names the responsible switch ONLY for gestures that would otherwise have dispatched — 1-finger taps stay out of the log.

## [0.164.0] - 2026-09-03

### Added
- **Settings search in the main list** (macOS/Android-style): from 3 typed characters, matching Settings sections surface as jump rows (max 2, right after the app-launcher hit — navigation class, below every command row) — Enter opens the Settings tab scrolled to the section with the familiar highlight. Matching is deliberately stricter than the `settings <arg>` command: exact / name-prefix / word-start only, never the fuzzy subsequence, so ordinary clipboard queries stay noise-free. Same DE+EN synonym registry as the `settings` command (enriched: `animationen` (animations)/`bewegung` (motion) → Appearance, `datenschutz` (privacy) → Clipboard privacy). The new `settings-section` rows are neutral (not command-rose); the selection indicator stays accent-coloured over them.

## [0.163.0] - 2026-09-03

### Added
- **CSS animation layer** across the popup — sharp, native-tool motion (no springs, no framework): a single **sliding selection indicator** glides between history rows (rose over command rows, accent otherwise — coloured from the same `CUSTOM_COMMAND_KINDS` registry as the row accent; snaps during key-repeat and whenever typing re-ranks the list), the tab pill/panel swap/preview crossfade run on shared timing tokens (`--duration-instant/fast/base/slow` + `--ease-sharp`), typed rows (command/calc/colour/bruno/otp) fade in over 80 ms (enter-only, never exit), modals and takeovers scale in without overshoot, top-of-popup permission banners unfold via `grid-template-rows`, Settings confirmations fade in and status cards glide amber↔green, and the interactive theme switch cross-fades colours.
- **Settings → Appearance → "Animations"** — Full / Reduced / Off (`appearance.animations`, live via `animation-stage-changed` in every window). Full additionally honours the OS "reduce motion" hint; Reduced makes every transition instant and skips the CRT power-on; Off kills all decorative animation in the popup while `anim-keep`-marked functional animations (TOTP countdown ring, download progress wave) keep running.
- `@starting-style` enter transitions are feature-detected (`has-enter-anim` from `CSS.supports("transition-behavior: allow-discrete")`) — on older WKWebView/WebKitGTK elements appear instantly instead of hanging in half states.
- `.claude/rules/animation.md` — the animation rule file: tokens, constraints, named exceptions, and the M3E override for this repo.

### Changed
- **TOTP countdown ring is a free-running CSS keyframe** (linear drain, negative `animation-delay`, re-anchored per code) — the 100 ms ticker that re-rendered every list row ten times a second is gone.
- The three legacy `transition-all` sites are explicit property lists now; the NoSleep switch knob moves via `translate-x` (compositor) instead of `left`. Repo-wide `transition-all`: 0.
- Deliberate contract change: a SELECTED history row no longer paints its own background — the indicator carries the fill; the row keeps its selected text colours.

### Honest deviations from the animation brief
- No screenshot FLIP: macOS `screencapture -i` returns PNG bytes only — the marquee rect never reaches the process, so the HUD gets an honest sharp scale-in instead of an invented flight origin. No "S-key region frame" and no timer countdown ring — neither exists in the codebase.

## [0.162.0] - 2026-09-01

### Changed

- **Brand icon now also on the `otp`/`2fa <issuer>` rows of the main list and in the TOTP preview** (user request — those still showed the generic key). All three surfaces render through **ONE shared, self-loading component `TotpBrandIcon`**: mounting triggers the memoised lazy load, so the 4.5 MB chunk stays out of the startup path (it only loads when a TOTP surface actually renders); `peekIconIndex` returns already loaded data synchronously so a remount never flashes the monogram. The v0.161.0 sentence "main list deliberately without icon" is now history.

## [0.161.0] - 2026-09-01

### Added

- **2FA entries carry their brand icon**: every row in the `2fa` overlay shows the icon of its issuer (GitHub, Google, PayPal, …) — brand colour on a light chip, in both themes. The source is the **full Simple Icons set 16.29.0** (3457 icons, generated via `scripts/gen-totp-icons.mjs`, pinned), shipped as a **lazily loaded 4.5 MB chunk** — it only loads the first time the overlay is opened; curating a subset would silently miss the next issuer. Matching (`lib/totp-icons.ts`, pure + tested): whole issuer → domain labels **from right to left** (for "x.github.com" "github" is the brand, not the subdomain) → first word ("Google (private)"); aliases from the data package.

### Notes

- ⚠️ **No icon is ever invented**: an issuer without a match gets a deterministic monogram (initial + stable FNV hue), never a similar-looking brand — the same honesty rule as in the icon catalogue (Amazon/AWS/Slack etc. are deliberately missing from Simple Icons).
- ⚠️ **The chip is light in BOTH themes** (catalogue lesson: GitHub #181717 is invisible on a dark background); only near-white brands flip to a dark chip via `chipNeedsDark` (luminance threshold). `fill` is set as a **presentation attribute** on `<svg>` AND `<path>` (survives loss of the stylesheet/CSP).
- ⚠️ **Drift pin**: a test compares the version in the generated JSON with the pinned devDependency — a package bump without running the generator turns red. In the lookup, a slug beats a colliding title (mutation-checked), as does the right-to-left domain order.
- The `otp <issuer>` rows in the main list deliberately stay without a brand icon (v1 scope: the overlay; the main list would need the chunk in the startup path).

## [0.160.0] - 2026-09-01

### Fixed

- **boom: manually choosing "boom Audio" as the output device played no music** (field report). Cause: the bridge (loopback → real device) only runs while boom is enabled, and the default-output watcher ONLY existed while the bridge was running — so with boom off, choosing it manually in the sound menu was pure silence that nobody observed. The watcher is now **permanent** (armed at app start, never removed), and manually choosing "boom Audio" is the **enable gesture**: boom activates, persists that, starts the bridge and routes to the device the user was **just now** listening on (more precise than the persisted last UID, which is only updated during bridged sessions). A passive toast names the target device.

### Notes

- ⚠️ **Choosing a REAL device while boom is off remains a pure no-op** — boom must never switch itself on when you just pick your BT speaker. This exact mutation is pinned by `should_adopt_selection` (mutation-checked); likewise that a running bridge never takes the adoption path (it owns its own re-bridge path).
- ⚠️ **No self-enable loop:** `start_locked` always stores the resolved REAL device (never boom Audio) as the "previous device" — so switching off restores a real device, and the watcher then sees no boom Audio. The adoption path deliberately uses `set_active`, not `apply`: its `reset_stale_default` would have immediately torn away the choice just made.
- ⚠️ A default that is already stuck on boom Audio **at app start** still counts as a crash artefact and is reset (no auto-enable) — only an observed CHANGE to boom Audio is a gesture.
- Verified live: `SwitchAudioSource -s "boom Audio"` with boom off → log "treating it as the enable gesture" + "boom: enabled — routing …", bridge running, teardown checked.

## [0.159.0] - 2026-09-01

### Added

- **`bluetooth` / `bt` — manage Bluetooth devices** (macOS): paired devices with live connection status, **disconnect/connect** per row, and **unpair** behind a two-step inline confirmation (unpairing deletes the pairing — pairing again needs the device's pairing mode once more). Shows while you type (`sound` pattern), Enter hands over the arrow keys (↑↓ · ⏎ connect/disconnect · ⌫⌫ unpair). Directly via **IOBluetooth over FFI** — no `blueutil`, no extra tool.

### Notes

- ⚠️ **Unpairing has no public API** — the private `remove` selector (the same one `blueutil` uses), guarded with `respondsToSelector`: if it disappears in a future macOS, the panel says so and points to System Settings instead of crashing.
- ⚠️ **A device can be paired TWICE** (Classic + LE — measured live: the reference speaker holds two MAC addresses). The address is therefore part of the interface; without it the twins would be indistinguishable. Sorted connected-first, twins address-stable (no flicker between polls).
- ⚠️ **LE devices send no device class** (measured: an MX Master reports major 0) — the category then honestly stays "Device", never guessed. Battery is deliberately **not** shown (IOBluetooth does not deliver it reliably).
- ⚠️ `openConnection` **blocks** until the macOS timeout (~10 s for a switched-off device) — `spawn_blocking` is load-bearing here, and the busy state locks only that one row, never the panel.
- Verified live: `bluetooth::list` in-process against `system_profiler` — 5 devices matching, including the doubly paired speaker.

## [0.158.1] - 2026-08-30

### Fixed

- **The window palette no longer reacted to hovering over the green button** (user report). This was the v0.151.0 decision itself: the default trigger had moved to "title bar + ⌃⌥" to avoid the macOS tiling menu — and it failed with real users. **Field evidence from the log: monitor armed for a whole day, zero hits.** Nobody discovers a chorded hover, and the gesture everyone actually tries did nothing silently — a silent non-reaction to the expected gesture is worse than the collision.
- **Default trigger back to the hover, collision now solved SPATIALLY:** in hover mode the palette places itself **next to** the system popover's zone (250 pt to the right of the button, further below the title bar) instead of centered on it. The cursor's path to the palette leaves the button — which is exactly what closes the system menu; the two never stack. The shortcut path still centers (no popover is open there).

### Notes

- ⚠️ **Lesson about the v0.151.0 trade-off:** "guessing wrong in the new direction only costs convenience" overlooked discoverability — a trigger nobody finds is functionally identical to a disabled feature. The default test has been honestly rewritten (with the field evidence in a comment), the two alternative triggers remain selectable, the Settings recommendation has been reverted.
- Verified with **synthetic mouse movements** (mouse only — no click, no keyboard, no focus change) over the real zoom button of a TextEdit window, including log and image evidence of the offset placement.

## [0.158.0] - 2026-08-30

### Changed

- **General documentation pass.** README feature list extended with the four newest capabilities (section download, CPU benchmark, `dezibel`/`db`, signed reports) — in **both** languages; the Bruno bullet mentions the tab switch and report export.
- **Two dishonest badges removed, three new computed ones added.** The LoC split badges (Rust/TypeScript) were **hand-typed and off by about a factor of 2** (~44k/~38k claimed, ~83k/~81k real — relics of the source-only policy before v0.126.1); they now run through `update-badges.mjs`. The `source-~81k` badge (a term that has been wrong since the policy change) is replaced by a **computed `features` badge** (lines in features.txt); plus a `last-commit` badge (dynamic via shields).
- ⚠️ **The German README had drifted for weeks on the computed badges** (`docs-22`/`modules-84` next to English 24/87) — its replacement block in the badge script simply did not know these rules. A rule that exists in only one language IS the drift it is meant to prevent; the DE block now carries all rules.

### Added

- **Four new documentation integrity tests** (`readme-badges.test.ts`, run in CI): the features badge == lines in features.txt (both languages); **every computed badge shows the same value in EN and DE** (mutation-checked — exactly the drift that happened turns it red); **all nine version manifests carry ONE version** (a forgotten bump in the release ritual now fails in CI); the **top of the CHANGELOG is the current version** (docs must not lag behind the artifact).

## [0.157.1] - 2026-08-30

### Changed

- **Docs brought up to date:** the Bruno CommandDoc now mentions the tab mode switch and the HTML/PDF export (feeds the `?` help, README matrix and Features tab); the "section" appears as an in-popup action in the Features tab (`feature-extras.ts`); the report signature has its `features.txt` line.
- **11 new tests:** `TrimBar.test.tsx` (6 — proxy exactly once and via the asset protocol, honest error texts including `yt-dlp missing`, "Whole video", typed times including the rule that garbage input does NOT move the handle [mutation-checked], arrow keys coarse/fine) and 5 more `buildBrunoExport` pins (church tax only when due, federal state spelled out instead of abbreviation, visible fallback for an unknown abbreviation, private health insurance without a care row, freelancers without trade-tax rows).
- **Signature integration mutation-checked:** unconditional signing (even empty documents) → 1 red test; integration removed → 2 red tests.

## [0.157.0] - 2026-08-30

### Added

- **All report exports carry signature and seal** — LoC, PageSpeed, Repo, Benchmark (single + comparison), Bruno and the timesheet, in HTML as well as PDF. The template is 1:1 the portal (`celox-portal/server/certificate.js`): the same `signature.png` (vendored, embedded as a data URI — the reports are pinned to "self-contained"), the seal as a **faithful SVG port** of `drawSeal` (double ring, bead ring with 52 beads, circular text, guilloche band with 22 arcs, shield with checkmark and braid, year, −8° hand stamp), the same layout from `drawSignatures` (date left, signature right, **seal on the ink**, name + issuer below).

### Notes

- ⚠️ **One integration, not six copies:** the block hangs in `report_style::shell()` — every present AND future report is automatically signed. An empty footer (the "Nothing to compare" benchmark special case) stays unsigned: signing an empty document would be wrong (pinned).
- ⚠️ **Ring wording follows the portal's honesty rule** ("the seal must not contradict the sheet"): a scan is neither a completion nor an assessment, the lower arc says **`DURCHGEFÜHRTE ANALYSE`**; `ABSCHLUSS`/`ASSESSMENT` are forbidden by test. Likewise deliberately **no "digitally signed"** — the PDFs carry no cryptographic signature (forbidden by test).
- ⚠️ **Base64 can contain ANY letter triple — even "NaN".** The content pins (no NaN, no external `src=`) ran over the 115 KB blob after embedding and fired falsely; they now strip data URIs before checking. And a class name in the stylesheet is not markup: the signature pin checks `<div class="rp-sign">`, not the bare word (the first version matched the CSS).
- Verified: all 8 visual dumps carry exactly 1× signature + 1× seal, one PDF each generated (310–420 KB); the block approved in the image (seal lies on the signature, ring leaves it readable).

## [0.156.0] - 2026-08-30

### Added

- **Trim feature in the social download (YouTube and others).** Below the download buttons sits a collapsible "Clip" section in the QuickTime model: yellow handles above a bar, everything outside is discarded, the range can be moved as a whole, playhead by click/drag, time fields for typing (YouTube Studio pattern), buttons Start · Range · End for checking, arrow keys (⇧ = fine). On download (video OR audio) yt-dlp fetches ONLY the active sequence via `--download-sections` + `--force-keyframes-at-cuts` — measured: 20 s from an 83-minute set in 21 s as 1.24 MiB instead of 175–330 MiB.
- **Listening to check, via an audio proxy.** Measured on the reference video, YouTube has NO progressive format (all 13 variants are video-only or audio-only) — a media element cannot play the source. The bar therefore scrubs a small m4a (format 139, 48.8 kbit/s; 30 MB for 83 min, ~5 s load time) from the app cache, which is already inside the asset scope. For a video download the picture in the preview is deliberately left off — the honest price for not loading 300 MB first.

### Notes

- ⚠️ **The trim is ADDITIVE**: without an expanded, narrowed range the yt-dlp argv is byte-identical to before — pinned for video and audio; `sectionFor` then returns `undefined` (mutation-checked).
- ⚠️ **The leading `*` in `--download-sections` is load-bearing** — without it yt-dlp reads the value as a chapter regex and silently downloads the whole video. Its own pin; likewise that the trim arguments come BEFORE the `--` terminator.
- ⚠️ **The proxy is pinned to a progressive m4a, not `worstaudio`** — which, as measured, picks an HLS variant with unknown bitrate.
- ⚠️ **Regression pin: the `section` parameter was declared in the first draft but not passed on to `invoke`** — a silent no-op, the UI would have shown a range and downloaded the whole video.
- The handles PUSH each other instead of swapping (a swap in the middle of dragging feels as if the bar resists); half-finished time input leaves the handle alone (`parseClock` → null instead of 0).

### Added (Bruno)

- **Mode switch employee <-> entrepreneur via Tab.** Previously the only way to change the mode was retyping the amount with or without the `f` suffix; now Tab on the Bruno row switches (pure `toggleSelfMode`, the suffix remains the single truth). The `einnahmen-ausgaben` (income-expenses) form is resolved when switching to employee (the parser rejects it there) - the amount keeps its meaning as the PROFIT that was on screen. Catalogue text and result row name the mode and the way to the other one.
- **Bruno export as HTML and PDF** in the shared `report_style` design (like `loc`, `pagespeed`, `bench`): key-figure strip, composition bar (light = net, saturated = deductions), tax/social-contribution tables with colour chip + share track, result block. Export chips in both preview branches (one component). The export only RENDERS - calculation stays in the frontend, the rows come from the pure `buildBrunoExport` (same mapping for preview and PDF; sum check base - deductions = net pinned).

### Notes (Bruno)

- Three findings from the VISUAL CHECK that no test could see: (a) `name_cell` returns a <span> that belongs inside a <td> - without a cell the browser lifts it out of the table (labels stood ABOVE the table, amounts nameless); (b) the dump fixture without RV/AV (pension/unemployment insurance) produced a document whose own totals did not add up (bar gap, 63.0 % + 26.4 %); (c) net and income tax were two almost identical blues side by side - net is now deliberately light and NOT from the series palette (pinned).
- Solidarity surcharge 0 euro stays as a row: under the 2025 tariff the zero is a STATEMENT, not a noise row.
- The section 35 credit appears as a NEGATIVE row in the taxes, otherwise the sum check would not add up.

## [0.155.0] - 2026-08-30

### Fixed

- **The dark-wake toggle in the footer had become practically invisible — a regression from v0.152.0.** User report: "I can't see the toggle button in the footer anymore either". Three causes working together: (1) merging the two sleep indicators put an **always-visible, labeled, colored** badge in front of the button — until then the indicator sat behind it, and with the wakelock off the ☾ was the **first** element in the footer; (2) at rest it carried **no label** (`srv` only appeared in the active state), while every other footer element is glyph + uppercase label; (3) on top of that, `opacity-60` on an already muted color at 11 px glyph size.
- **Fixed in all three places:** the toggle is back **before** the sleep indicator, carries a label in **both** states (`dark` / `srv`), and loses the resting opacity reduction in favor of a hover contrast.

### Notes

- ⚠️ **A control must not be styled quieter than the indicators next to it.** The button was rendered and clickable the whole time — it just could no longer be found. Design changes to one element can make *another* unusable; here, the neighborhood getting louder was enough.
- Three regression pins in `Footer.test.tsx`: label in both states, no `opacity-60` at rest, and DOM order before the sleep indicator. The order pin is mutation-checked (swapping back turns it red).

## [0.154.0] - 2026-08-30

### Added

- **`dezibel` / `db` — live loudness in the preview.** One command under two names (`db` is the short form, same `kind`, no logic of its own). Enter opens the microphone; the preview shows the level in **dBFS** as a large monospace number whose glow, scale and opacity follow the level, with a level bar below.

### Notes

- **The animation is that of the `bpm` detector, lifted rather than reinvented**: the same smoothing `smoothStep(current, rmsToDbfs(rms(buffer)), 0.5, 0.12)` (fast attack, slow release), the same scale mapping `dbfsToLevel(db, −60, −6)`, the same ~7 Hz readout interval and the same visual language (number + glow + thin bar). Where to find it: `BpmDetector.tsx` — the `dbRef` line in its rAF loop and its display interval.
- ⚠️ **The value is read every frame, but handed to React only ~7×/s.** This separation is the point: a meter must not re-render the tree at frame rate, and a number changing 60×/s is unreadable anyway.
- ⚠️ **Enter-activated, not while typing** — house rule for panels that open the microphone (like `shazam` and bare `iris`). In addition the mode is explicitly reset when the popup is hidden: a microphone panel that survives a click-away would keep recording invisibly (the `bpm`/`equalizer` lesson from v0.105.0).
- ⚠️ **The `kind` is called `dezibel` because the panel canonicalisation sets the input to the KIND string.** A kind that is not a valid keyword would make the panel flash up and close again on the same tick (v0.84.247). `db` + Enter therefore rewrites the line to `dezibel` — the same behaviour as `performance` → `benchmark`.
- **Capture is the shared native cpal capture** (`startFedMic`, reference-counted); running `bpm` or `disco` at the same time opens no second stream. The shared warm AudioContext is never closed.
- ⚠️ **No platform gate.** `mic_capture.rs` carries no `cfg(target_os)`, cpal is cross-platform — claiming a macOS restriction would have been invented (a first draft had it and was removed after review).
- **dBFS is relative to full scale, not a calibrated sound pressure** — this is not an SPL meter, and the UI says so.

## [0.153.0] - 2026-08-30

### Added

- **`rz` can scale by percentage, not just in pixels.** **One number is percent** (`rz 50` brings every image to half its size), **two numbers stay pixels** (`rz 1200x800`). A named mode always wins: `px`/`pixel`/`pixels` and `%`/`pc`/`pct`/`percent`/`prozent`, the latter also as a suffix (`rz 50%`, `rz 50x25%`). Axes can be scaled individually (`rz % 150x100`).
- **Preview while typing `rz`**: the available modes with examples and — for the current Finder selection — how many images are affected and what each becomes (`3024×4032 → 1512×2016 (JPEG)`), including a per-image warning if a target would exceed the 16 MP limit.

### Notes

- ⚠️ **The mode rule has two cases, for backward compatibility.** `rz 1200x800` has meant pixels since v0.84.72; silently turning that into "1200 % × 800 %" would have reinterpreted an established input — it would have hit the 16 MP cap instead of scaling. A test carries the three examples from the command's own documentation as a pin; the mutation probe (two numbers as percent after all) makes it fail.
- ⚠️ **The preview hangs on the INPUT, not on the parsed command.** `rz` has a required argument, so on its own it is not a complete command — attached to `parsedCommand`, a bare `rz` showed the generic suggestion card instead of the mode list, i.e. in exactly the one case the preview exists for. Only a visual check in the running program found this; a test could not have seen it.
- ⚠️ **Percent is per image, not per batch.** Every source has its own size, so a batch cannot share one common target. The target sizes come from the same pure `targetSize` that the preview uses — the preview must not promise a size the run does not deliver.
- ⚠️ **The preview measures header-only and is debounced.** `image_dimensions` reads the header and does not decode; decoding a selection of 40 MP JPEGs on every keystroke would be the one thing here that freezes the UI. The Finder selection itself (osascript, ~300 ms) is fetched once when entering the command, not per character.
- ⚠️ **An unreadable selection is named, not shown as "0 images"** — "permission missing" and "nothing selected" are two different facts.
- **`parseResizeArg` is removed** (replaced by `parseResizeCommand`); its guarantees are carried over into the new suite, including the one deliberately changed (`rz 200` used to be invalid and is now 200 %).

## [0.152.0] - 2026-08-30

### Fixed

- **The sleep indicator in the footer was inconsistent — four causes, all measured.** (1) The amber "no-sleep" could **not** follow the wakelock at all: it hangs on the stored pmset profile, and with `sleep 0` the branch bailed out before the assertions were even looked at — `wakelock on`/`off` visibly changed nothing on such a machine. (2) **"Off" was invisible**: the red LED was only rendered when *on*, so "off" could not be told apart from "indicator broken". (3) After a toggle the status lagged **by up to 10 seconds** (no listening for `wakelock-changed`), so the LED and the badge temporarily contradicted each other. (4) `nosleep_set` sent **no event at all**, even though exactly this command is the reason for the amber.
- **One indicator instead of two.** Two badges answering the same question ("is the Mac about to sleep?") were the root of the inconsistency. Now a single display, always visible, prioritized by **cause**: `wake` (Inspector) > `no-sleep` (profile) > `awake ∞` > `awake 4:12` > `sleep`. The decision is the pure, tested `sleepIndicator`; the component only paints.
- **The hook fetches on mount**, not just on `window-shown` — `listen()` resolves asynchronously, a `window-shown` sent earlier was lost and left the indicator empty until the popup was closed and reopened once.

### Notes

- **The wakelock deliberately ranks ABOVE the profile.** It is the one cause the user has just triggered themselves; showing it is the point of the display. The profile remains reachable — turn the wakelock off and the display falls back to it. Mutation-checked.
- **The tooltips name the cause.** "no-sleep" now says explicitly that it comes from the profile and **not from the wakelock**, and points to `nosleep off` — exactly the mix-up that triggered the report.
- ⚠️ Deliberate behavior change compared to v0.114.0, which showed both indicators side by side; the old coexistence test was rewritten accordingly instead of deleted.

## [0.151.0] - 2026-08-30

### Fixed

- **The window palette collided with the system on macOS 15+.** Its trigger was hovering over the green zoom button — and macOS has claimed exactly that since Sequoia for its own tiling menu ("Move & Resize" / "Fill & Arrange"). Both popovers appeared on top of each other.
- **Measured instead of believed:** the WindowManager binary on macOS 26.6.2 knows exactly three tiling switches (`enableTilingByEdgeDrag`, `enableTopTilingByEdgeDrag`, `enableTilingOptionAccelerator`) — **none** of them affects the hover menu, and System Settings offers nothing for it. So there is **no** `defaults` key against it; anyone offering one is inventing it. The conflict cannot be solved on Apple's side.

### Added

- **The window palette trigger is selectable** (`windowpalette.trigger`): **title bar + ⌃⌥** (new default), **green button via hover** (the old behaviour, conflict-free up to macOS 14) or **hotkey only**.
- **Global hotkey `Ctrl+Shift+Alt+W`** (rebindable) opens the palette on the **focused** window and closes it again. It works in **every** trigger mode, so it is not a replacement but an additional way.

### Notes

- **No migration key needed — "nothing stored" IS the migration.** An existing setup without an explicitly chosen trigger gets the operating-system-dependent default and leaves the conflict without anyone having to change anything; a deliberate choice is kept.
- **An unreadable macOS version leads to the conflict-free trigger, not the old one.** Erring toward "old macOS" costs two fighting popovers on every window; erring toward "new macOS" costs only a bit of convenience.
- **The title-bar trigger deliberately requires TWO modifiers.** Control alone is the right-click substitute on macOS, and Option-click on a title bar has a meaning in several programs — with either alone the palette would go off in everyday use.
- ⚠️ **The mouse tap keeps running in every mode**, even with "hotkey only": the palette is a non-activating floating window whose WKWebView hover is unreliable — the tap is what passes the pointer on to it. Only the hit test depends on the trigger.

## [0.150.0] - 2026-08-30

### Added

- **`benchmark` / `performance` - CPU benchmark in the style of Geekbench.** Seven disciplines (integer sorting, SHA-256, matrix multiplication, N-body, prime sieve, Deflate, text processing), first single-core, then across all threads. Both names are the same command.
- **Preview before the measurement.** Typing only shows what WOULD happen - disciplines, estimated duration, threads, this machine. Nothing is measured until the start button is pressed; the run loads all cores for ~9 s, which one does not start by accident.
- **System details are read out, not estimated** - device, OS + version, kernel, architecture, CPU, cores, RAM. Whatever cannot be read shows as "not available"; a test fails on a placeholder number.
- **Comparison across devices and operating systems.** Every run is stored as JSON under `<Daten>/InspectorRust/benchmarks/` - which is also the exchange format. Matching is done by **discipline ID, never by position**: a run from another version may carry a different set, and aligned by position one would compare SHA-256 with a prime sieve.
- **HTML and PDF export** in the house report design (`report_style`), i.e. the same form as `loc`, `repo` and `pagespeed`.

### Notes

- **The reference values had to be measured in the release profile.** Under the debug profile of `cargo test`, the same disciplines ran 30-50x slower (SHA-256 at 17 instead of 241 MB/s); against debug references the shipped release build would have produced values around 10,000. Measured on an Apple M1 Pro; the run there gives single **1031** / multi **5098**, i.e. the intended ~1000.
- **Measured, not assumed: two consecutive runs vary by up to 5 %** (prime sieve 1284 -> 1212 Mcand/s). The comparison marks anything below that as noise instead of presenting it as a finding.

## [0.149.1] — 2026-08-28

### Changed

- **The menu bar icon has been redrawn.** The old hat had a 22 px tall crown on a 2 px flat brim — a ratio of 11:1 that read as a bucket, not a hat — plus a fine droplet cut-out that blurred into a smudge at @1x, and no margin: 21 of 22 pt width. Now a fedora with a pinched dent and an upturned brim, **18 pt wide** (2 pt of air on each side), crown to brim roughly 2:1, without inner detail.
- ⚠️ **The size was never the problem.** 44 × 44 px is exactly 22 pt @2x — measured, not estimated: `NSStatusBar.system.thickness` returns 22.0 pt on this machine. Only the drawing was wrong.
- The geometry is **computed** in `scripts/gen-tray-icon.py`, not typed as a path, so the shape stays balanced when a proportion is adjusted.
- Three new tests pin what makes a template icon: 44 × 44, **every visible pixel the same colour** (macOS renders only the alpha channel), and air to the edge. A coloured icon turns the middle test red — mutation-checked.

## [0.149.0] — 2026-08-28

### Added

- **The download preview now shows what is actually coming:** title, channel, duration, a small thumbnail and the description — before downloading. For several links, the same list, row by row with thumbnail and title; it is therefore visible **before** the start and tells you what you are about to download.
- ⚠️ **Measured ~4 s per link — the whole design follows from that:** a per-URL cache (the grabber re-renders on every keystroke), de-duplication of in-flight requests, a 600 ms debounce (otherwise links that are still being typed would be fetched) and a cap of **3** concurrent requests — a pasted list of thirty would otherwise start thirty yt-dlp processes at once.
- ⚠️ **`--no-playlist` is mandatory:** a `watch?v=X&list=Y` would otherwise pull EVERY entry of the list.
- ⚠️ **The thumbnail is the smallest one from 160 px up**, not the top-level `thumbnail` field — that is the largest one yt-dlp knows (YouTube: 1280 px), i.e. an unnecessary megabyte per 64 px row.

## [0.148.1] — 2026-08-28

### Fixed

- **A volume gesture that cannot have any effect now says so.** Field report: "volume change no longer works, I updated macOS". The update was innocent — the default output was set to a **multi-output device**, and macOS aggregate devices by design have **no master volume**. Proven: the gesture was recognized and fired (`gesture dispatch: SwipeDown → VolumeDown` in the log), no suppression, no error — but `osascript` reported `output volume: missing value`, while input and alert sound responded normally.
- ⚠️ **The actual flaw was the silence.** `nudge_volume` returns `None` for two very different situations: "set, but no return value" and "there is nothing to set". Both showed the same direction arrow — the no-op looked as if it had worked. Now the pure `volume_failure_reason(level, has_control)` decides, and without a control the toast names the reason. The detection for this had long been in the code (`volume_elements`: "Empty = no volume control (HDMI)"), it was just never passed outward.

## [0.148.0] — 2026-08-28

### Changed

- **`alias` now writes a FUNCTION where one is needed — and says why.** Until now it always produced an alias, even where an alias does the wrong thing.
  - **`cd` followed by a command → subshell function.** As an alias, **your** shell would stay in the target folder afterwards; every further command in that terminal would run elsewhere. You go there to do *one* thing.
  - **Command reads `$1`/`$@` → function.** An alias cannot receive arguments at all: the shell expands it and appends what you typed at the **end**, `$1` stays empty.
  - ⚠️ **`cd` ALONE stays an alias.** `work='cd ~/projekte'` exists to take you there — a subshell would make it ineffective. This is the load-bearing distinction, pinned first accordingly and mutation-checked.
  - ⚠️ **`"$@"` is appended in the cd case**, because an alias passes trailing arguments through for free and a function does not — without it the switch would silently take behavior away.
  - Functions are **listed, edited and deleted like aliases**; the editor shows the typed command, not the wrapper. **Editing decides the form anew** — `cd x` becomes a function when `&& run` is appended and an alias again when it is removed.
  - For the cd case, Windows uses `Push-Location`/`Pop-Location`: a PowerShell function runs in the **caller's scope**, a bare `cd` inside it strands the prompt just the same.
  - The interface justifies the choice in one sentence. Silently writing different syntax than someone typed would be the kind of cleverness one rightly distrusts.

## [0.147.0] — 2026-08-28

### Added

- **Link grabber: any number of links at once.** Under the download/status bar there is now a paste field — put in whatever you have: a list, a chat log, an e-mail. Every contained YouTube/Instagram/TikTok/Facebook/Dailymotion link is extracted, de-duplicated and downloaded in order, with a state per row.
  - ⚠️ **The real difficulty is where a link ENDS.** Running text puts a period after it, parentheses around it and a comma between; a URL that takes those along is a 404. Closing parentheses are only dropped when they are **unbalanced** — a URL may contain `(`…`)`. Both halves mutation-checked.
  - **A failure does not stop the queue** — one dead link among twelve is normal, it is noted in its row; "Retry" repeats only the failed ones.
  - **Sequential, not parallel:** yt-dlp saturates a line on its own, and the retry with cookies from the browser would have let several processes compete for the same keychain dialog.
  - **The popup stays pinned for the run.** It hides on focus loss — and that would tear down the component driving the run. That is why the batch downloads with `reveal: false` and opens Finder **once at the end** instead of after every file.
  - Audio is offered when **all** links are YouTube: yt-dlp could do it elsewhere too, but the single bar promises YouTube — two different answers to the same question are worse than a missing option.

### Fixed

- **The bar charts in the `repo` panel were empty** — "Weekday" and "Hour" showed only the labels. The row container carried `items-end`, which shrank every column to its content height; the bar's percentage height then had no definite reference and fell to 0. Alignment now happens **inside** the column, and the column fills the row height. ⚠️ The defect had been in the program since at least v0.138.0 **and in the published gallery screenshot** — found only when the panel was looked at for a different check.

### Changed

- **The export shortcuts of the `repo` panel are now chords: ⌘E (HTML) and ⌘P (PDF).** ⚠️ The bare `E` was **unreachable** and nevertheless advertised in the button tooltip: the panel never takes the DOM focus (no `tabIndex`, no `.focus()`), the search field keeps it — so the `typing` guard always applied. Unlocking bare letters instead would have repeated the weather bug: with `repo` the argument stays editable, a `p` in the path would have silently started an export. A chord cannot be typed by accident.
- `social_download` takes an optional `reveal` (absent = true, the single path stays unchanged); a new `reveal_path` IPC shows a file in Finder.

## [0.146.0] — 2026-08-28

### Added

- **`repo` and time tracking now also export as PDF.** Since v0.145.0 all five documents share one design — the formats did not: `loc` could do HTML/PDF/PNG, `repo` and the timesheet only HTML. The rule behind it: **PDF everywhere, PNG only where the document fits at a glance** (a `loc` report is one card, a weekly timesheet is multi-page — turning that into an image would mean folding it into illegibility).

### Changed

- **One writer instead of four** (`commands::write_report`): HTML/CSV directly, PDF/PNG through WebKit on the main thread. The same ~15 lines already stood twice and would have grown to four with `repo` and the timesheet. ⚠️ Every caller must be `async` — a synchronous `#[tauri::command]` itself runs on the main thread and waited for itself; `track_export` was converted for that.
- **`ExportRow` is a shared component** and **generic over the offered formats**, so that `onExport` returns exactly those a panel shows — otherwise each one would have to narrow away a format it never displayed.
- **`track_export` now rejects an unknown format** instead of silently falling back to CSV.
- Removed the dead `repo_stats::export_html` — the shared path replaced it.

## [0.145.0] — 2026-08-28

### Fixed

- **The time-tracking exports had never really been switched to the shared design.** v0.143.0 gave them the *values* (light, A4, print rules, same accent) — as a **copy** in two hand-written stylesheets. They kept framed cards, their own pastel palette and English labels, while the docs claimed "one design for all". Noticed on the first **render and look**; the structure pin was green because it checked the spelling of the copy instead of the wiring. Both documents now run through `report_style` and can no longer be told apart from `loc` and `repo`.
- **Columns bumped into each other.** Between a right-aligned number column and the next left-aligned text column there was no gutter at all — measured `2.5010:00:00–12:30:00`. In `loc`/`repo` this never shows because the numbers are at the end there.
- **One test was green-blind, and completely so.** `an_empty_report_renders_rather_than_dividing_by_zero` cleared exactly the data that triggers the division with `languages.clear()` — it stayed green even when the divisor guard was **removed entirely** (verified). Now two tests: one with languages present and a divisor of 0 (mutation-checked red without the guard), one for the empty document. Its `inf` search also ran over the whole document and broke on the word "bernste**inf**arbene" (German for amber-colored) in a CSS comment — it now checks the content, not the stylesheet.

### Changed

- **Three gaps in the shared vocabulary closed**, all visible only in the rendered image: `.rp-text` (left-aligned text column — by default only the first one was left), the column gutter, and `.rp-lede` for a neutral explanatory sentence (`.rp-note` is the amber **warning** box and read as a caveat).
- **`report_style::pct` is the single percent formatter.** The same formula stood in three places — with the result that the legend showed "11,8 %" next to a table column with "11.8 %".
- **Time-tracking documents in German**, like every other report; the project table gets a color chip and share track next to the name, as in `loc`.

### Added

- **Visual-dump tests** (`#[ignore] dump_…`) for `loc`, `repo` and both timesheet documents: they write the HTML to `$IR_DUMP_DIR` so it can be looked at. Test-green and looks-right are different statements — exactly this gap caused the finding above.

## [0.144.1] — 2026-08-28

### Fixed

- **Two source files were invisible to every search.** `SettingsPanel.tsx` and `clown.ts` contained **raw NUL bytes** as separators in template literals. A NUL turns the file into `data` for `file` and makes grep/ugrep **silently skip** it — no error, no output, no exit code. A 219 KB file returned zero hits for every search, which twice led to the confident wrong claim that code located in it did not exist. The **value** was well chosen (a NUL can occur in no hotkey) — the notation was wrong: now the Unicode escape `\u0000`, the same string at runtime, plain ASCII on disk.

### Added

- **Guard against invisible control characters** (`source-hygiene.test.ts`): scans both source trees (256 TS/TSX + 117 Rust files) for NUL and every other C0 control character except tab, line feed and carriage return, and names file, line, column and byte. With its own guard that the glob finds anything at all — an empty glob made the checks true-by-emptiness. All three mutation-checked.

### Changed

- **CLAUDE.md contradicted itself on the device sync.** The section "planned, NOT implemented" stood 23 lines above the description of the module shipped since v0.139.0; it is removed. In its place it now says what requirement 1 demands and the text did not: default **off**, `should_run` is a triple gate (switch **and** password **and** folder), the worker thread exists even in the off state and exits before any file and crypto access, 2FA secrets are a separate opt-in.

## [0.144.0] — 2026-08-27

### Added

- **Reference index in both READMEs.** The 24 pages under `docs/` were practically invisible — nothing linked to them. Now a table with one row per page.
- **Two new reference pages:** `docs/reports.md` (the shared design behind all HTML/PDF/PNG exports including print pitfalls) and `docs/pagespeed.md` (key, IP restriction, limits).
- **Eight new badges**, four of them **computed** from the repo and enforced by the `posttest` hook: commands, doc pages, Rust modules, crates in the dependency tree. Plus license, Tauri, "offline first", "no telemetry".

### Changed

- **Badges can no longer go stale, even without the hook.** New tests check in CI that the command counter matches the registry, the test total adds up, every file under `docs/` is linked and the index points to no dead page.

## [0.143.1] — 2026-08-27

### Added

- **`countdown` is an alias of `timer`** — same arguments, same alarm, same flow. The alias carries no logic of its own: it points to the same `kind`, so everything behind it stays unchanged.

## [0.143.0] — 2026-08-27

### Changed

- **All exports now share ONE design.** Five documents carried four handwritten stylesheets — two of them **dark** (`repo`, timesheet). The shared `report_style` gives all of them the same typography, the same table and key-figure shape and the same paper.
- **Light and print-oriented**, everywhere: a dark report is the wrong product when printing and passing on.
- **A4 instead of US Letter** — the readers are here. Letter left a strip on every printed page.
- **Craft instead of boxes:** numbers consistently `tabular-nums` and right-aligned (digit under digit), hairlines and white space instead of frames, share bars directly in the table row, header with provenance and footer with method.
- **PageSpeed: desktop and mobile sit side by side** — in a fixed four-column grid, so the values line up category by category. Previously SEO wrapped into a second row and the comparison fell apart.

### Fixed

- **Language colours are distinguishable again.** A hash straight onto 0–360° gave consistency but no separation — two languages came out as almost identical teals. Now a curated palette of twelve, still deterministic per name.
- **`Node.js` is `Node.js` again.** In the legend a `.replace('.', ",")` replaced every dot in the line — including the one in the language name.
- **The PDF export no longer loses colour areas:** without `print-color-adjust: exact` WebKit discards every background when rendering, i.e. exactly the bars, chips and rings that carry the message.

## [0.142.0] — 2026-08-27

### Added

- **`pagespeed <url>` — Google PageSpeed Insights in the preview.** The four Lighthouse categories (Performance, Accessibility, Best Practices, SEO) plus the core metrics, **desktop and mobile side by side**: both runs are fetched in parallel and shown together, because a page is regularly good on desktop and bad on mobile. Export as **HTML or PDF — also both views in ONE document** (same renderer structure as the `loc` export).
- **Settings → PageSpeed** for the API key. Without your own key, all users share a small daily quota from Google; the key stays on the machine.

### Note

- Failures are **named instead of swallowed**: an exhausted quota and an **IP-restricted** key each get their own actionable message — the latter is the case where a key is only valid from an allowed address.

## [0.141.0] — 2026-08-27

### Added

- **Export the `loc` report — HTML, PDF and PNG.** Three buttons above the statistics; the file lands in `~/Downloads` and is shown in the Finder. **A single renderer in Rust** produces all three formats (the HTML goes out unchanged, through WebKit as a PDF and as a full-page snapshot as a PNG) — so they cannot drift apart. The document is self-contained: embedded CSS, no script, no network request.

## [0.140.0] — 2026-08-27

### Added

- **`disk`: a list below the chart — the way into small folders.** The sunburst is area-true, and that is exactly what made source directories unreachable: a 2 MB `src` next to a 20 GB `target` is a hairline of 0.01 % of the circle that cannot be hit. The list has no minimum angle and shows **every** child, with size and share. `↑↓` select, Enter opens.
- **`loc` now navigates.** A path bar above the statistics (every segment clickable) plus a row of the subfolders that counts one folder deeper; `⌫` goes back up. Hidden folders follow the ignore toggle, so the list shows what was also counted.

## [0.139.0] — 2026-08-27

### Added

- **Device sync (opt-in, default OFF).** Several Macs keep the same data state through a **shared folder** (default: iCloud Drive) — no server, no ports, no account. Each device drops ONE encrypted file and reads those of the others. Settings → **Device sync**: switch, folder, password (lives in the keychain, is never synced along), 2FA opt-in, "Sync now".
- Synchronised are history, snippets including groups, notes and — only on request — 2FA accounts. **Settings and time tracking deliberately not**: hotkeys, monitor brightness and the sync configuration itself are device-bound.

### Security

- **An empty state can never overwrite a filled one.** Four mechanisms independent of each other: applying is structurally additive only (there is no delete path), publishing checks the previous state and refuses empty-over-filled, writing is atomic (tmp + rename, plus `.bak`), and an unreadable file is skipped entirely instead of being half applied.
- **Deletions therefore do not travel along** — the devices merge their data. A deliberate price for the guarantee above.

## [0.138.2] — 2026-08-27

### Fixed

- **`~` now works in every path-taking command**, not just `disk`: `loc`, `repo` and `md2pdf` took a leading `~` literally too. The expansion moved into one shared, tested helper, so the next command that accepts a path inherits the behaviour instead of the bug.

## [0.138.1] — 2026-08-27

### Fixed

- **`disk ~/Downloads` scans `~/Downloads` again.** A leading `~` was taken literally, so the command looked for a *relative* folder named `~` — which does not exist. The command's own help had been giving `daisy ~/Downloads` as an example the whole time. Surrounding quotes (what you get when a path is dragged in from a terminal) are dropped too.

### Added

- **`scripts/screenshot-macos.sh`** — the docs gallery was hand-made and undocumented; it is one command per image now.

## [0.138.0] — 2026-08-26

### Added

- **`disk` is a browser now, not a one-shot view.** A path bar always spells out the absolute path of the folder on screen, and every segment of it is clickable — segments inside the scanned tree jump instantly, ones above it re-scan there. `⌫` (or `←`) climbs a level and keeps climbing past the folder you started in, so you can walk the whole disk without retyping a path.
- **Unlimited depth.** Clicking a folder that the walk stopped at — where there was nothing left to show — now scans that folder afresh instead of doing nothing.
- **`R` re-scans.** The footer had advertised the shortcut since v0.120.0; the key handler only ever matched `Escape`, so it never worked. It works now, and it re-scans the folder you are actually looking at.

### Changed

- **Bare `disk` uses the Finder selection**, like `touch` and `mkdir` do, falling back to the home folder.
- **Faster sizing.** The scan now walks the top-level folders in parallel across up to eight workers.

## [0.137.0] — 2026-08-26

### Changed

- **`x!` names what the app DOES, not what its commands are called.** The showcase drew raw command keywords — `REPO`, `SNITCH` and the like tell a stranger nothing. It now runs a curated list of ~60 capability words (TRANSLATOR, RIPPER, SECTOOLS, FIREWALL, AUTHENTICATOR …), freshly shuffled per run, so every launch names a different eleven. The sign-off is set properly too: `⌃ SPACE` instead of the lowercase `…strg+leertaste.`, twice the size, fading in and HOLDING while the stars die rather than blinking past.

## [0.136.0] — 2026-08-26

### Added

- **Dailymotion downloads.** A Dailymotion link in a clip or the search bar now offers video/audio download like the other platforms, including the `dai.ly` short form and the `geo.dailymotion.com` embed host. Fixed alongside: the history row built its "Download from …" label from a hard-coded chain, so any platform beyond the four it knew was announced as "Facebook" — it uses the shared label map now.

## [0.135.0] — 2026-08-26

### Added

- **`x!!` plays today's headlines.** The same piece, fed by tagesschau's official key-less API — headlines only, source credited in the HUD, never article text. They're fetched BEFORE the window is built, so a slow network can't leave a black full-screen rectangle sitting there; with no connection it falls back to the showcase rather than announcing an error.

### Changed

- **`x!` now shows off the app itself** — a randomised draw from the LIVE command registry plus a few claims, so it can never go stale as commands come and go. Both modes run **30 seconds** (the v0.134 proportions, doubled), each with its own HUD captions, and a **mouse click** aborts alongside any key.

## [0.134.0] — 2026-08-26

### Changed

- **`x!` speaks a different line.** One sentence, stammered across the six acts — the pauses are the rhythm — building through the grid, drowning in the review flood, surviving the defence and detonating into full academic regalia at the nova, with a quiet epilogue in the void. The HUD now narrates an academic career to match (Immatrikulation → Regelstudienzeit → Peer Review → Disputation → **Berufung** → Emeritierung), and act III's glyph rain is made of the word itself. `stab()` gained auto-fit so the long regalia line can't run off a narrow screen, and all six acts now read from the word registry — two of them had their text hard-coded, which is now pinned by a test.

## [0.133.1] — 2026-08-26

### Fixed

- **`x!` now plays the moment you press Enter.** The spectacle opened and was immediately hidden again — the popup's normal dismiss ends in `app.hide()` on macOS, which hides *every* window this process owns, the fresh overlay included (and deactivates the app, so it couldn't take key focus either). The command now hides the popup window itself instead of firing an app-hide, and the overlay is additionally exempted from any app-hide via `setCanHide:NO`.

## [0.133.0] — 2026-08-26

### Fixed

- **`?re` now searches like `? re`.** A leading `?` followed by a PREFIX jumped straight into the top match's doc, hiding the other candidates — the space after the `?` must not change what you get. It filters the index now (exact command names like `?repo` still jump directly, and the trailing `sni?` form keeps its prefix resolution — there the `?` hangs off a command token, which is a different intent).

### Added

- **`x!` — a full-screen spectacle.** A hidden trigger that takes over the entire display (menu bar and Dock included) for ~15 seconds: six acts — ignition, grid, slop, burn, nova, void — of ember light, a technocrat horizon rushing the viewer, a corrupted glyph flood with screen tearing, everything catching fire, a supernova into warp space, and the stars going out. One canvas, one rAF loop, pre-allocated particle pools, deterministic noise instead of `Math.random`. Enter starts it (never a stray keystroke), any key aborts. ⚠️ Full-screen luminance jumps are gated below the WCAG 2.3.1 three-per-second threshold — violent to look at, but not a photosensitivity hazard.

## [0.132.0] — 2026-08-26

### Added

- **`clown` — silly text styles.** `clown <text>` lists twelve transforms at once, every row showing your own text already transformed (alternating case + sparse leet as the default "Clown" style, plus Mock, Leet, Vaporwave, Double-struck, Bold, Script, Small caps, Upside-down, Strikethrough, 👏-Clap and Spaced). Enter pastes the picked one, `@style` jumps to one directly, and bare `clown` takes the clipboard so long text needn't be retyped. Deterministic by design — the same text always yields the same result, so the list doesn't flicker while typing.

## [0.131.0] — 2026-08-26

### Fixed

- **Doc text in the preview is formatted instead of showing raw Markdown.** The `?` help, the command box, the list rows and the Features tab rendered the registry strings verbatim, so users saw literal `**Info**` and backticks. All 12 render sites now go through a small tokenizer (`` `code` `` → a tinted mono chip, `**bold**` → bold) built as real React nodes. Code spans win over bold, so glob patterns like `src/**/*.ts` stay intact, `*italic*` is deliberately unsupported (a real caveat reads "PowerShell *function*"), and any unmatched marker stays literal — the round-trip invariant guarantees no text can be swallowed. The chip derives its colour from `currentColor`, so it stays legible on the white-on-rose selected row too.
- **Doc search matches across a marker.** `searchDocs` and the Features-tab filter now search the marker-stripped text — a query like "info — live" previously missed a doc whose description reads `**Info** — live`.

## [0.130.0] — 2026-08-26

### Changed

- **A fully typed panel command shows its content directly in the preview.** Typing the complete keyword (`clock`, `stats`, `weather`, `hue`, `adb`, `tokens`, `snitch`, `uptime`, `brightness`, `boom`, `rickroll`, bare `nosleep`, …) renders the panel immediately — no Enter needed; Enter only hands over keyboard focus. Heavy scans (`disk`, `loc`, `repo`, `clean`) and microphone commands (`shazam`, bare `iris`) deliberately stay Enter-activated.
- **The footer's dark-wake toggle keeps the popup open.** Toggling ☾ in the footer no longer closes the overlay: the status-toast flourish still pops (over the popup, click-through), and the LED + tooltip update live via the `wakelock-changed` event. The typed `wakelock`/`caffeine` command keeps the historical hide-then-toast flow, and the toast's hide path never `app.hide()`s while the popup is visible.

## [0.129.0] — 2026-08-26

### Changed

- **Social downloads get library-style names.** Instead of yt-dlp's `Title [videoid].m4a`, audio AND video downloads are renamed to `Artist - Track (Edition).ext`: YouTube's music metadata (artist/track) wins when present, otherwise the title is split at its first dash and junk brackets (`Official Video`, `Lyric Video`, `4K`, `Visualizer`, …) are dropped while real editions survive (`Live in Paris`, `Acoustic`, `feat. X`, a year — and a kept `Remastered` without a year picks up the release year); no separator → the cleaned channel name (` - Topic`/`VEVO`/`Official` stripped) becomes the artist. Collision-safe, best-effort (a rename failure never loses the download), and without any metadata at least the ` [videoid]` tail is stripped.

## [0.128.3] — 2026-08-26

### Fixed

- **`rickroll` playback is smooth.** The clip stuttered because WKWebView streams media via Range requests, which the embedded-asset protocol serves poorly — the panel now fetches the 5 MB once into a Blob and plays from an object URL (full random access from memory, revoked on unmount, direct-URL fallback on fetch failure).

## [0.128.2] — 2026-08-26

### Fixed

- **`rickroll` plays again.** The YouTube embed died in the Tauri webview with "Error 153: Video player configuration error" (embed/referer restrictions) — the panel now plays a bundled, heavily compressed clip (480p, ~5 MB, faststart) in a native `<video>` element: zero network, unmuted-autoplay attempt with an honest blocked-hint, native controls, restart + browser fallback.

## [0.128.1] — 2026-08-25

### Fixed

- **`alias` lists aliases from sourced files too.** The manager only read the rc file itself — aliases living in a `source`d file (e.g. `~/.claude/aliases/aliases.zsh`) were invisible. The walk now covers the whole shell-startup chain (`.zshenv` → `.zprofile` → `.zshrc`, resp. the bash trio) and follows `source`/`.` lines recursively (only under `$HOME`, depth-capped, cycle-guarded); later definitions win exactly like the live shell. Each row names its defining file, edit updates the alias IN that file (not a shadow-fighting copy in the rc), and delete sweeps every file that defines the name.

## [0.128.0] — 2026-08-25

### Added

- **`alias` manages existing aliases.** Below the builder, the aliases already defined in the shell rc file are listed — searchable, alphabetically sorted — with edit (fills the builder fields; the create button flips to "Aktualisieren" and replaces the definition in place) and a two-stage inline delete. Running or Tab-autocompleting the `alias` command now focuses + selects the command field directly, so typing starts immediately.

## [0.127.0] — 2026-08-25

### Added

- **`alias` — guided shell-alias builder.** Type the terminal command and the alias name in the preview and get the exact create one-liner for each OS (macOS/zsh → ~/.zshrc, Linux/bash → ~/.bashrc, Windows/PowerShell → a `$PROFILE` function so arguments forward), each with a copy button — plus a create button that appends the alias to THIS machine's shell config directly (duplicates refused, fish refused honestly, quoting handled — commands containing quotes survive verbatim).

## [0.126.1] — 2026-08-25

### Changed

- **The LOC badge now counts tests too.** The README lines-of-code badge counted source only, understating the repo by ~40k lines of maintained test code — it now counts all written Rust + TS/TSX (only the generated `openers-data.ts` stays excluded): ~148k.

### Fixed

- **Esc while another window is focused now plays the CRT power-off.** The unfocused-popup Escape watcher used to hide the OS window directly from Rust, snapping the overlay away without the signature close animation. It now routes the dismiss through the frontend (`popup-dismiss` → `hidePopup`), like the Enter-to-paste path — with a 1.2 s native fallback so a wedged webview can never leave a zombie overlay.

## [0.126.0] — 2026-08-25

### Changed

- **`nosleep` remember/restore is now pure + unit-tested.** The logic deciding what timeout to stash before locking and what to restore afterwards moved out of the IPC command into `value_to_remember` / `restore_minutes` / `target_minutes`, with tests pinning the tricky contract: turning off never sets `0` (which would be an invisible re-lock), a garbage/absent remembered value falls back to a real timeout, and turning off records nothing.

## [0.125.0] — 2026-08-25

### Changed

- **The `?` help index is now sorted alphabetically by command name.** Bare `?` lists every command A→Z (was registry order), the grouped index sorts entries alphabetically within each category, and `? <text>` search results break score ties alphabetically — so the help is predictable to scan.

## [0.124.0] — 2026-08-25

### Added

- **`nosleep` — lock idle-sleep on AC, persistently (macOS).** Toggles the stored power profile with `pmset -c sleep 0` so the Mac never idle-sleeps on wall power and it survives reboots, through a single admin prompt (no terminal sudo). The panel shows the live AC + battery sleep timeouts and a switch; `nosleep on` / `nosleep off` act immediately, and off restores the timeout it overwrote (remembered per machine). This is the persistent counterpart to `wakelock dark` (a session-only assertion) — the footer's sleep indicator reflects it, and only system sleep is locked, the display still sleeps.

## [0.123.0] — 2026-08-24

### Added

- **`repo` — git repository activity stats, oriented on repo2viz.** Give a GitHub URL (read-only bare clone), a local path, or nothing (then it analyses the folder selected in Finder if it's a git repo) and the preview shows KPI tiles (commits, contributors, active days, longest streak, lines added/removed), a month-activity sparkline, weekday and hour-of-day charts, commit-category bars, and the most-active files, file types and contributors.
- **`export`** (or the ⬇ button / `E` in the panel) writes the same analysis as a single self-contained HTML report to ~/Downloads, named `<owner>-<repo>-activity.html` — inline styling, CSS bar charts, no external requests, dark MD3 look, like repo2viz's output.
- The git-log parser is pure + unit-tested (weekday via Zeller's congruence, longest streak, churn, conventional-commit categories) against a synthetic log; the HTML builder escapes every embedded name (injection-safe). URL analysis full-bare-clones for exact offline churn; local repos are read in place.

## [0.122.0] — 2026-08-24

### Added

- **`rickroll`** — plays Rick Astley's "Never Gonna Give You Up", with sound, right in the preview (privacy-friendly YouTube embed; a lyric marquee scrolls beneath). "↻ Nochmal" restarts it; if a webview blocks autoplay-with-sound, one button opens it in the browser. You knew what this was.

## [0.121.0] — 2026-08-24

### Added

- **`clock` — a world clock in the preview.** A grid of live time cards, one per timezone: current time with a ticking seconds tail, the local date, a ±1-day chip when it's another calendar day there, the UTC offset, and a warm/cool sun-moon wash for day vs night. Ships with a spread of major capitals; add any city through the autocomplete (matches on city, country or IANA timezone id — so `tokio`, `japan` and `asia/tokyo` all find Tokyo) and remove one with the × on its card. Times come from the OS timezone database, so DST is always right. Your set of clocks persists across sessions.

## [0.120.0] — 2026-08-24

### Added

- **`disk` (alias `daisy`) — DaisyDisk-style disk usage.** Scans a folder and draws it as a concentric sunburst: each ring a directory level, each segment sized by the space it actually occupies on disk. The centre hub shows the hovered item's size and share, a volume bar shows free space and how much of the whole disk the folder accounts for, clicking a segment zooms in (breadcrumb or Esc to go back), and a largest-files list sits below. Any segment or file can be moved to the Trash — DaisyDisk's collector — with confirmation, then the view re-scans to show the freed space. Bare `disk` scans your home folder; `disk /` the whole volume; `disk <pfad>` a specific one.
- On-disk sizes (allocated blocks, matching the volume readout), symlinks not followed, stays on one filesystem, unreadable folders skipped. A full home scan walks 10⁵–10⁶ files in a few seconds with a live progress count. Documented on three surfaces (`disk?`, docs/disk.md, README matrix).

## [0.119.0] — 2026-08-24

### Added

- **`adb` — control your Android phone from the popup.** The ADBOSS companion in five views: **Info** (live dashboard — battery with temperature, RAM, storage, WLAN/IP/signal, resolution; device screenshot straight into the Mac clipboard + history; screen recording pulled to ~/Downloads), **Steuern** (WiFi/Bluetooth/airplane/DND, brightness and media-volume sliders, screen wake/sleep/lock), **Remote** (navigation keys, D-pad, send text, tap/swipe), **Apps** (search, launch, force-stop, clear data, uninstall — destructive actions confirm natively), **WLAN** (switch a USB device to WiFi-ADB with auto-detected IP — cable off afterwards). `adb remote` / `adb apps` / `adb wifi` jump straight to a view and appear as discoverable sub-rows.
- Every device command uses the battle-tested ADBOSS invocation forms; every interpolated value passes strict validators (package names, keycodes, coordinate ranges, ip:port) and text input is POSIX-quoted correctly — the review caught that backslash-escaping inside single quotes would have been a device-shell injection vector, now test-pinned.
- Documentation on three surfaces: `adb?` inline help, docs/adb.md, and a new expandable **Settings → Android (adb)** section with live status (binary found? device authorized?) and the one-time setup guide (USB debugging, WiFi pairing). `settings adb` deep-links to it.

## [0.118.0] — 2026-08-23

### Changed

- **The volume/mute HUD comes alive ("Klangaura").** Every 3-finger-swipe / Shift+↑↓ trigger fires sonar waves from the speaker icon — outward blooms when getting louder, inward collapses when getting quieter, intensity following the level. The spring bar carries a glowing comet head on its leading edge and flashes a light streak on each rise; the % readout rolls like an odometer (only changed digits move, in the direction of travel). Muting plays a power dip on the bar with a wave collapse; unmuting blooms back. A repeated trigger at a boundary (holding volume-down at 0) deliberately fires nothing — a wave without a change would lie. `prefers-reduced-motion` keeps the previous static behaviour.

## [0.117.0] — 2026-08-23

### Added

- **`loc` — lines-of-code statistics.** Select a folder in Finder, type `loc`, press Enter: the preview shows per-language files / code / comment / blank counts (tokei engine, ~200 languages with real syntax knowledge — block comments, strings, embedded languages; documentation and Python docstrings count as comments, like IntelliJ's Statistic plugin), totals, a stacked language bar and a donut chart of language shares. `loc <pfad>` counts an explicit path without Finder. `.gitignore` respected by default (note: only inside git repos — that's how gitignore semantics work), toggleable to count everything; `R` re-counts.
- Correctness is pinned by a hand-counted fixture test (exact per-line expectations for Rust comments/docs and Python docstrings) plus a gitignore-behaviour test that documents the git-repo requirement.

## [0.116.0] — 2026-08-23

### Added

- **Dark wake — stay reachable while the screen sleeps.** `wakelock dark` (alias `caffeine dark`; `dark on`/`dark off` explicit) keeps the SYSTEM awake while the display is free to sleep: `caffeinate -is` on macOS (no `-d`/`-u`, which pin the screen), system-only execution state without the F15 nudge on Windows, a sleep-only logind inhibitor without cursor jiggle on Linux. Remote connections — SSH, Claude Code — survive a dark screen. Does not survive closing the lid (OS-forced clamshell sleep).
- **The footer moon toggles it with one click**: muted ☾ while off, violet ☾ `srv` with a breathing glow while on. Clicking from the full wakelock switches to dark; clicking while dark turns everything off. The red `wake` LED remains the full mode's indicator, and the system-sleep indicator consequently reads `wach ∞` with caffeinate as the named holder while dark wake runs.
- Switching modes while active swaps the underlying assertion atomically (kill + respawn under a transition lock) — `wakelock on` → `wakelock dark` never drops the keep-awake in between.

## [0.115.0] — 2026-08-23

### Added

- **The stats view animates.** Live values glide from old to new (600 ms, settled well before the next 1.5 s poll) instead of snapping — numbers, bars, per-core cells, byte/rate readouts (whose unit and decimals stay locked mid-flight, so nothing wobbles in width). Unchanged values don't move.
- **Heat glow for maxed resources.** From 70 % (the bars' amber threshold) an ember glow ramps in; at 90 % — exactly where a bar turns red — it becomes a heating filament: a molten gradient flows through the fill, the glow breathes, a directional heat beam radiates from the bar's tip into the empty track, and the card's headline number takes on the ember tint. Charging-green battery bars deliberately stay cool (charge level isn't load).
- All of it honours `prefers-reduced-motion` (values snap, a calm static ember remains) and none of it reintroduces the old stats-scroll jank: one shared rAF loop, ref-written styles, no `will-change`, and the animated heat layers only exist while something is actually hot.

## [0.114.0] — 2026-08-23

### Added

- **System sleep status in the popup footer (macOS).** A small indicator answers "is my Mac being held awake — and for how long?" at a glance: amber `no-sleep` when the active pmset profile has sleep disabled (`sleep 0` — profiles differ per power source, the indicator reflects the one in effect), `wach 4:12` counting down until idle sleep is possible again (the largest assertion timeout, e.g. caffeinate's 300 s bursts; ticks every second, corrected by a 10 s poll that only runs while the popup is visible), or `wach ∞` when a holder has no timeout. The tooltip names the holders (`caffeinate ×4, sharingd`). Hidden entirely when nothing prevents sleep. powerd's always-on "display is on" assertion deliberately doesn't count — it would read "prevented" forever. Distinct from the red `wake` LED, which shows Inspector's own wakelock.

## [0.113.1] — 2026-08-21

### Fixed

- **Touchpad gestures no longer die silently until you restart the app.** The private multitouch registration macOS hands out goes stale not just across a long sleep (already handled) but also after a short nap, a display sleep, a lid cycle or a trackpad re-enumeration — the capture keeps running on a device that never reports again, so every gesture stops working with no sign of it. A liveness watchdog now notices the actual symptom — no touch frames for 45 s *while the pointer is being used*, which on a laptop means the trackpad must be producing frames — and rebuilds the capture within about a minute. It never touches a disabled source, never fires before the device has delivered a single frame, and backs off (60 s, doubling to 15 min) so someone working purely on an external mouse can't be put on a retry treadmill.
- A three-or-more-finger gesture that produces no swipe now leaves one diagnostic line in the log with the numbers it was judged on (movers, coherence, travel). Previously only successful gestures were logged, so "the swipe didn't fire" left no trace at all. One- and two-finger use — including scrolling and pinching — never logs.

## [0.113.0] — 2026-08-21

### Added

- **The CRT popup animation's duration is now a setting** — Settings → Appearance → "Popup animation": one-click presets (Off · 150 · 250 ★ · 400 · 650) plus a free millisecond field, `0` turns the animation off entirely (instant show/hide). Applies from the next open.
- The closing animation is **derived** from the opening one (76 %, shown live under the field) rather than being a second setting: the popup waits for the power-off before it hides, so a separately configurable dismiss could be made to outlast the summon. Values above ~400 ms get an inline note that the window itself is on screen after ~20 ms — everything beyond that is the animation.
- `settings crt` / `settings animation` (and the German `animationsdauer`) jump straight to it.

## [0.112.3] — 2026-08-21

### Changed

- **The CRT power-on/off plays a touch slower, so the tube reads as a tube.** Power-on 190 → 250 ms, power-off 150 → 190 ms — the dot → scanline → picture sweep is visible again instead of flicking past. The picture still reaches full height early (118 → 140 ms, well inside the window a UI can spend before it stops feeling instant); the added time goes into the phosphor settle you can already read through. Geometry (dot size, overshoot, brightness flash) is unchanged, and the dismiss stays shorter than the summon.

## [0.112.2] — 2026-08-19

### Fixed

- **The "text expansion can't work in terminals" banner told a stale story.** Since v0.64.0 the abbreviation hotkey DOES work in terminals — it expands from the keys you just typed. The banner now says what actually happened and how to proceed: either nothing freshly typed was tracked (a click, arrow key, Enter or Esc right before the hotkey clears the typed-key buffer — type the abbreviation and press the hotkey immediately), or the typed word simply matches no snippet abbreviation. The no-match log line now records the buffer length and how recently the keystroke monitor last saw an event, so a genuinely dead monitor is distinguishable from an emptied buffer.
- New regression test pins the load-bearing contract: with auto-expansion off (hotkey-only config), the keystroke monitor still fills the buffer and the hotkey still expands from it — the entire terminal path.

## [0.112.1] — 2026-08-19

### Fixed

- **The v0.112.0 mute heal actually heals now.** The live repro showed the "adopt the real device's mute" rule healed nothing: real output devices carry stale master-mute readings that don't even reflect audibility (the MacBook speakers reported muted while audibly playing), so the adoption saw two matching mutes and did nothing. The rule is now simpler and honest — a bridge (re)start clears a set mute on **both** boom Audio and the real device: right after enabling boom or switching outputs, silence is never the desired state. A deliberate mid-session mute still survives the idle-gate's suspend/resume, and the panel's Unmute button now clears both devices too.

## [0.112.0] — 2026-08-19

Boom: no more invisible mute — the cause of every "boom is on and I hear nothing" incident.

### Fixed

- **A stale mute can no longer hide inside boom.** With boom active, mute lands on the virtual boom Audio device, where it used to persist invisibly across enabling boom and output-device switches — three real incidents of apparent silence were exactly this, never a broken bridge. boom Audio now adopts the real output device's mute state on every bridge (re)start (enable, crash recovery, device switch), mirroring how macOS itself treats mute as a per-device property; an intentional mute still survives the idle-gate's suspend/resume.
- **The boom panel says WHY it's silent:** while boom runs muted, an amber "Output is muted" banner with an Unmute button appears above the level meters.

## [0.111.0] — 2026-08-16

### Added

- **The screenshot sound is selectable** (Settings → Sounds): Snap — a sharp finger snap (the new default) — DSLR shutter (a newly synthesized mirror-slap + double-curtain shutter, added to the procedural sound-effects library first so it stays reproducible), mechanical switch click, or Off (screenshots stay silent while all other cues keep working). Picking a style plays it once as a preview.

## [0.110.0] — 2026-08-16

Gesture latency pass — actions fire mid-motion instead of after it.

### Changed

- **Volume swipes now fire while the swipe is still in motion.** A decisive 3-finger swipe emits as soon as its direction is unambiguous (double the recognition distance, full coherence) instead of waiting for the fingers to lift — the wait-for-lift was pure latency. Weak swipes, two-finger scrolls, taps and palm rejection behave exactly as before; a mid-flight emission consumes the rest of the gesture so nothing fires twice.
- **Volume and mute changes apply in microseconds.** The gesture actions went through `osascript` (~300 ms per spawn; the mute toggle spawned two = ~600 ms). They now write the default output's CoreAudio volume/mute property directly — same control AppleScript writes — with the osascript route kept as fallback for devices without a volume control (HDMI). Mute drops from ~0.8 s to ~0.2 s end-to-end; the volume-slider panel benefits too.
- The tap settle ticker runs at 24 ms (was 40), trimming average mute-tap latency; the 160 ms settle window itself is deliberately untouched — it is why sequential finger touches coalesce reliably.

## [0.109.0] — 2026-08-16

Accidental-gesture hardening, phase 1 — dispatch-layer guards only, so recognition can't regress.

### Added

- **Typing guard (default on):** volume and mute gestures are ignored for half a second after a real keystroke — palms brushing the trackpad while typing were the most common accidental trigger (40 of 48 suspect dispatches in a week of logs). Tab switching is unaffected; modifier-only chords don't arm the guard. Every suppression is logged, so the effect is measurable.
- **Per-gesture switches:** volume swipe, mute tap and tip-tap can now each be turned off individually in Settings → Touchpad gestures.

### Fixed

- **Tip-tap no longer fires right after moving the cursor.** The "resting finger must be still first" rule only caught per-frame jumps, so a thumb mousing slowly across the pad counted as a settled rest — a second finger grazing the pad then switched tabs. Stillness is now measured cumulatively; a deliberate tip-tap after the finger actually settles works unchanged.
- The Settings description of tip-tap still explained the old two-finger-rest posture; it now matches the actual one-finger-rest gesture.

## [0.108.1] — 2026-08-16

The remaining 13 findings from the bug hunt — leaks, wedges, and honesty.

### Fixed — leaks

- **OCR no longer leaks a copy of the image per run.** The Vision handler and request were never released and the worker thread had no autorelease pool — a day of region-OCRs grew memory by hundreds of MB. Same pool fix for the two frontmost-app readers (the timesheet ticks every 1.5 s all day; the clipboard watcher runs per copy).
- **Superseded screenshot temp files are deleted.** Taking a shot and ignoring the floating preview left a 10–20 MB PNG in the cache forever — per shot. The pinned-preview and edit-save paths orphaned files the same way; the eyedropper's temp snapshot also survived a failed read.
- **Touchpad gestures no longer leak a mach port + event-tap registration on every stop** — and the wake watchdog restarts gestures after every sleep/wake, so a laptop accumulated them daily. The EDR overlay also leaked a colorspace per arm.

### Fixed — wedges

- **A dead microphone is now noticed.** Closing the lid or unplugging a USB mic silently killed the stream while an armed `iris` kept claiming it was listening; the capture now reopens the (possibly new) input device with backoff.
- **A lost expander dispatch no longer disables the expander for the rest of the session** (the injection guard stayed latched).
- **The alarm respects reality:** if it cannot read the current volume it no longer forces 85 % with nothing to restore; it still overrides mute (an alarm must be heard) but now restores the mute state afterwards. And if its overlay fails to build, it falls back to a notification and stops — previously the bell looped at raised volume with no visible way to dismiss it.
- The boom idle gate no longer blocks the instant-resume path (up to 2.4 s of dead audio when pressing play during its probe); window snapping can no longer leak a live monitoring thread per toggle; setting a timer under resource exhaustion reports an error instead of crashing the app.

### Fixed — honesty

- **A cloud-sync tombstone can no longer delete a snippet outside the sync scope** (a purely local group sharing an abbreviation with a long-dead synced snippet lost data).
- **Padded and unpadded exports of the same 2FA secret import as one account**, not two.
- Stats-history DB failures are logged instead of rendering as "no data"; a refused start over the encryption key now shows a native dialog instead of dying invisibly (the app has no dock icon — silence would read as "broken").

## [0.108.0] — 2026-08-16

A four-front bug hunt (data integrity, concurrency/lifecycle, the untested OS/FFI shells, and an adversarial re-read of the last three releases). 26 defects found, the 13 most serious fixed here — each with a regression test that reproduces the trigger, not just the symptom. The self-review of v0.105–v0.107 came back clean.

### Fixed — data loss

- **The app could destroy every encrypted thing it owns.** If the keychain read *failed* (a denied prompt after re-signing is the routine case) and the keyfile was unreadable, the app treated it as "first run", minted a fresh key and overwrote the last copy of the real one — leaving clipboard history, snippet bodies, notes and **every 2FA secret** permanently undecryptable, with no error shown. A new key is now only ever created when both stores confirm they are genuinely empty; anything else refuses to start rather than replace a key it could not read. Relatedly, a failed encryption setup no longer degrades to writing your data to disk in the clear.
- **Renaming a snippet onto an existing abbreviation could delete it.** The rejected edit still left a deletion marker behind, which cloud sync faithfully carried out on the next round trip. The whole edit is one transaction now.
- **Restoring a backup discarded the original timestamps**, so restoring a history larger than your cap kept the *oldest* clips and threw away the newest, with everything re-dated to the moment of import.
- **2FA imports hid what they dropped.** Entries the parser can't use (Steam/HOTP, secretless rows) vanished from the count — "14 added" out of 20, no mention of the other six. Delete the source app and they were gone. They are reported now.
- **Merging time entries erased their Claude token history** (a cascade fired before the merge completed), and **creating a category rule overwrote every category you had assigned by hand**. Both fixed; manual labels are preserved.
- **Clearing timesheet data mid-session** deleted the running session's own row, after which tracking silently recorded nothing while still showing a green REC indicator. It stops tracking first now.

### Fixed — freezes and stuck input

- **Settings → "Diagnose" froze the app permanently** (force-quit only): the command waited on the main thread for work only the main thread could perform.
- **A failed keystroke could leave Cmd, Option or Shift held down system-wide** — every later keypress a shortcut, every click a modified click, until you physically tapped the key. Modifiers are now released on every path, including failure.
- **Stopping a screen recording froze the UI for the whole re-encode** (a 20-minute capture froze it for a long time); pause/resume, the boom audio settings and the gesture settings had the same problem. All moved off the main thread.
- **Toggling touchpad gestures twice in quick succession could hang the app** on a thread that never exited. The capture loop no longer depends on a stop signal arriving in the right window.

## [0.107.0] — 2026-08-15

### Changed

- **Ctrl+Space feels instant now.** Measurement first: the native window is already on screen ~20 ms after the hotkey (17–38 ms for position + show + focus), so the "slow popup" was never the backend — it was the opening animation. The CRT power-on kept the shell as a 1 %-height scanline for the first 150 ms and only reached full height at ~360 ms, with the row cascade still rippling until ~470 ms. The tube now opens in **190 ms with the picture legible at ~120 ms**, the row ripple finishes with it, and the animation starts a frame earlier (no `requestAnimationFrame` detour). The look is unchanged — dot → scanline → picture, just at the speed of a real tube. Dismissing got the same treatment (340 → 150 ms), since the popup deliberately stays visible for that animation before it hides.
- A test now pins the latency budget itself (power-on ≤ 200 ms, legible ≤ 120 ms, dismiss faster than open), so a future flourish cannot quietly grow past it — the rule that caught the dismiss timing when the open was sped up.
- The Rust show path logs its phases (position / show / focus) at debug level, so the next latency question is answered with numbers instead of guesses.

## [0.106.1] — 2026-08-15

A large test pass (~400 new unit tests across the Rust core and the frontend) that flushed out four real defects — all fixed here, each pinned by a regression test.

### Fixed

- **Time tracking could silently stop recording.** With a retention period set, the cleanup deleted the session row of the session *currently being recorded into* once its own events aged past the cutoff. Every later write then failed a foreign-key check — the timesheet looked alive but captured nothing until the next restart. Only ended sessions are swept now.
- **A tagged time block was badged as a guess.** The "strongest signal names the block" rule never actually fired (the first event's weaker origin was frozen in), so an explicitly tagged block could still show up as neighbour-guessed — misleading exactly when you check which rows to trust before booking.
- **`jwt` mojibaked non-ASCII claims.** A payload with `"Jörg"` decoded as `"JÃ¶rg"` (missing UTF-8 decode after base64); Umlauts, CJK and emoji in `name`/`given_name` are common. It now uses the same decode path the clipboard's base64 transform already used.
- **`figlet`'s font gallery had no command accent.** Typing `figlet hello` filled the list with neutral rows, so nothing signalled you were inside a command rather than browsing clips — the other whole-list pickers (`kill`, `meme`) were already rose.

## [0.106.0] — 2026-08-13

### Added

- **`weather` shows the next 12 hours.** A strip of up to five 3-hour slots between the current conditions and the 5-day forecast — compact animated scene, temperature, and a rain-probability badge (shown from 20 %). Hours are labelled in the **searched city's** local time (`weather tokyo` shows Tokyo hours), and the data comes from the forecast response the panel already fetches — no extra request.

## [0.105.0] — 2026-08-13

Performance + bug audit (4 parallel review passes over the whole codebase, every adopted finding re-verified at the source; DB claims EXPLAIN-verified).

### Fixed

- **The app can no longer freeze on network commands.** ~10 IPC commands (`hue_*`, `weather`, `tokens`, `stats`, the backup family, `terminal`) ran blocking work — up to 12 s of network timeouts — synchronously ON the main thread; a stale Hue bridge IP froze the whole app per arrow-keypress, and via the text-expander's event tap those stalls even paused system-wide keystroke delivery. All converted to the async worker pattern.
- **Ctrl+Space-close behaves like every other dismiss.** The toggle hotkey's hide path skipped the `popup-hidden` event (stale tab/query/overlay on the next open), skipped returning focus to the previous app (macOS), and could leave the Esc watcher armed (one swallowed global Esc).
- **The mic no longer records invisibly after click-away.** An unpinned BPM detector / equalizer now exits when the popup hides; a pinned one still deliberately survives.
- **Snippet body search works again.** It had silently matched AES ciphertext since encryption-at-rest landed (v0.47.0) — body matches were impossible. Now a decrypt-filter in Rust; ranking abbreviation > title > body.
- A hung iTerm2 can no longer wedge the `terminal` command (osascript watchdog, 8 s cap).
- Tray/CLI/permission-banner opens now fire the same reset/focus/refresh as the hotkey (they previously skipped `window-shown`).

### Changed (performance)

- History list: composite DB index (was a full scan + temp sort of up to 100k rows on every copy), prune only on genuine inserts (backup restore was O(N²)), decryption moved off the DB lock, and no more refetch-per-copy while the popup is hidden.
- Typing latency: row labels no longer flatten entire multi-MB clips per keystroke; the text preview caps huge clips with a "Show all" opt-in (was a multi-hundred-ms layout freeze); the HTML preview no longer rebuilds its themed frame per keystroke.
- `snitch map` no longer pins a CPU core while idle (basemap rendered once into an offscreen canvas and blitted; theme colours read 1×/s instead of 240×/s).
- Clipboard privacy exclude-list check is now a native NSWorkspace read instead of an osascript fork per copy; the Settings Finder-Automation probe backs off instead of forking osascript every second.

## [0.104.0] — 2026-08-12

### Added

- **`2fa add [issuer]` — straight to the add form.** The TOTP overlay's Add tab (Issuer · Login · Base32 secret) existed but was easy to miss. Typing `2fa` now surfaces **`2fa add`** as a visible sub-row (the `snitch map` / `shazam history` pattern) and Enter opens the overlay **directly on the add form**; an optional argument pre-fills the Issuer (`2fa add GitHub`, focus jumps to the Account field). `otp add` works too; `2fa addepar` stays an issuer search — `add` must be its own word. The 2fa preview also carries a subtle **"＋ Add account"** button as a mouse path to the same form.

## [0.103.1] — 2026-08-08

### Fixed

- **Window snapping maximize actually applies on release.** Dragging to the top edge showed the fullscreen preview, but releasing often left the window unchanged — mouse-up re-resolved the focused AX window *after* hiding the full-screen overlay, which could clear focus so the snap silently no-oped. The dragged window is now retained at mouse-down (same pattern as the window palette) and applied on release.

## [0.103.0] — 2026-08-06

### Added

- **`iris` strobes on the beat.** A beat detector now runs on the iris microphone capture — a faithful Rust port of the field-proven `BpmAnalyzer` core (the `bpm` detector / disco engine / raspi5 disco-controller lineage): energy onsets on the kick band (30–100 Hz), the SuperFlux lagged-peak gate against ghost onsets from kick decay and room echo, the 3 s calibration gate against the startup false-onset burst, a 300 ms refractory, and an IOI-median tempo with confidence. Each detected kick fires a volley **on the hit** — at least a pair, up to four for a hard kick over a loud room — and the full-rim flash follows the kick's own salience. Detection happens once in Rust and fans out as one `iris-beat` event, so **every monitor flashes on the same beat**. The random cadence stays as a watchdog: 2.5 s without an onset (music stopped, noise without rhythm) and the previous behaviour takes back over seamlessly. Onset timing verified deterministic in tests: synthetic 120/80 BPM kick tracks read within ±4 BPM, land within ~40 ms of the true beats, and steady tones, silence and the calibration window all stay quiet.

## [0.102.6] — 2026-08-06

### Changed

- **`iris`: deleting the number switches off — live.** Editing the query down to a bare `iris` (or `iris 0`) now disarms the running session while you type, no Enter — the exact mirror of the live arming. Quietly: no toast, no popup-hide. The 350 ms debounce keeps a fast "replace the number" edit from bouncing through a disarm; after a live-disarm the row label flips to "scharfschalten", so an Enter re-arming is announced, not a trap. (Supersedes the v0.102.4 rule that reserved disarming for Enter.)
- **`iris`: another dominance step.** A **full-rim flash** now fires on a share of volleys (probability rises with loudness, capped — a constant flash is not a flash), volleys reach 4 impulses, up to 7 airborne, flares ~15 % larger, calm peaks 0.55–0.80, cadence 0.55–1.7 s calm / 0.11–0.38 s loud, and the constant edge field is brighter.

### Fixed

- **Window snapping no longer crashes the app when the snapped window is Inspector Rust's own.** Dropping a dragged window onto a snap zone applied the AX frame **inline on the event-tap thread**. For other apps' windows that is a thread-safe out-of-process call and worked for years — but when the focused window belongs to our own process (a dragged screenshot pin, the popup), AX short-circuits in-process straight into AppKit, and macOS 26's WindowManagement hard-asserts the main thread: `EXC_BREAKPOINT`, no Rust panic, no `crash.log` — the app silently vanishes (field crash 2026-08-06, diagnosed from the `.ips` report; same family as the v0.102.2 iris overlay-build crash). The frame-set is now bounced through `run_on_main_thread`. The window palette's twin AX setter was audited and is safe — it runs inside a sync command, which already executes on the main thread.

## [0.102.5] — 2026-08-06

### Changed

- **`iris`: full strobe.** The impulse never settles into a hold any more — it flickers between its peak and near-black (3–15 % of peak) for its **entire** life, with one last half-strength flare before dying while growing. Each spawn tick now fires a **volley** of 1–3 simultaneous impulses (louder = more), the cadence tightens to 0.7–2.2 s calm / 0.14–0.45 s loud, peaks reach 0.98 (calm baseline 0.50–0.75; never fully opaque — that cap is what separates "strobe" from "screen takeover"), lives shrink to a blink (flares ≤ 1.0 s, streaks ≤ 0.45 s), and up to 6 impulses can be airborne at once. Also fixed a latently flaky life-floor test that only passed while the RNG missed the true minimum.

## [0.102.4] — 2026-08-06

### Changed

- **`iris` arms as you type — no Enter.** Typing `iris 50` starts monitoring the moment you stop typing (~350 ms debounce) and opens the live meter; editing the number (50 → 55) retunes the running session directly, and the meter's threshold marker follows. Deliberately asymmetric: only a valid positive number acts live — a bare `iris`, `iris 0` or garbage never live-arm and never live-disarm, so the transient states while editing a number can't kill the session, and the Enter toggle stays usable (a bare `iris` that auto-armed would instantly re-arm what you are trying to switch off). Typing `iris` while a background session runs now also brings up the live meter (no mic side-effect — the capture is already running). This supersedes the earlier "typing never opens the microphone" rule for the number-carrying form, on explicit request.
- **More aggressive flashing.** The attack strobes near-dark (dips to 8 %/15 % of peak instead of 25 %/50 %, first hit at 3 %), peaks reach up to 0.95 (calm baseline 0.40–0.65, never fully opaque), lives are blink-short (flares ≤ 1.3 s, streaks ≤ 0.6 s), the cadence tightens to 1.2–3.4 s calm / 0.3–0.85 s loud, up to 4 impulses at once, and the white core burns hotter.

## [0.102.3] — 2026-08-06

### Changed

- **`iris` impulses: soft flares at the rim, faster progressive fade.** The v0.102.2 clip-path shards were too harsh — each impulse is now a multi-lobed light flare (1–3 overlapping gradients: white-hot core falling through the tint into transparency), so the outline stays irregular but every edge is a falloff. Impulses spawn **only in a 24 % edge band**, quadratically biased against the rim — the middle of the screen is now genuinely clear for *both* layers (unit-tested), not merely translucent. The envelope deliberately diverges from the verbatim reference now: strobing attack, a **shimmering hold** (the counterpart of the reference's GRAD font-axis pulse), and a fade that starts earlier and drops steeply first (at 72 % of the life it is already down to ~14 %), plus a slight rotation drift over each impulse's life. Lives shortened overall (flares ≤ 1.6 s, streaks ≤ 0.75 s) — the fade-out is most of what lingers over the screen.

## [0.102.2] — 2026-08-05

### Fixed

- **`iris` could not be switched off again.** `iris 55` armed it, but a following bare `iris` left it running. Arming handed the calibration panel keyboard focus, and that focus disables the list navigation — so the second Enter never reached the dispatcher at all. The panel now takes **no** keyboard focus, and the toggle resolves against the **live backend state** (`iris_status`) instead of React state, so a popup reopened long after arming still flips the right way.

### Changed

- **The threshold is edited in the search bar.** With no keyboard focus to hand over, `iris 60` retunes a running session live (debounced) — the same "the argument drives it" model `weather` uses. This replaces the old ←/→ retune, which was what required the focus in the first place.
- **Sharper, flashier impulses.** The soft clouds are gone: each impulse is now a hard-edged shard cut by a generated `clip-path` polygon — spiky, jittered, never twice the same silhouette — and about a third of them are thin, fast streaks that are gone in ~0.4 s. Blur dropped from 14 px to 0.5–6 px so the edges survive, the core is white-hot, rotation uses the full circle, and the attack **stutters**: the opacity strobes through five steps on the way in instead of ramping smoothly, over the reference's unchanged 18/62/100 envelope. The constant edge field is muted further and its falloff tightened, so it reads as a taut rim behind the impulses rather than fog.

## [0.102.1] — 2026-08-05

### Changed

- **`iris` now fires impulses, like the dB-analysis page it was ported from.** The first port copied only the reference's background wash and missed the mechanism that actually gives it character: `spawnIrisWord()` — discrete bursts on a randomised gap, each snapping in hard, holding, then fading while it grows. That curve is now ported verbatim (`0% → 18% → 62% → 100%`, scale `.66 → 1.05 → 1 → 1.16`, same easing), so the attack lands ~270 ms in; the drifting edge field is muted to a backdrop behind it. Bursts are soft rotated light clouds in the reference's warm palette (red → salmon → amber → near-white), spread across the whole screen but translucent (peak ≤ 0.78) and short-lived. **Going past the reference:** the cadence is level-reactive — the gap tightens from 1.7–4.8 s toward 0.42–1.2 s and impulses grow brighter, bigger and shorter the further over the threshold the room is, while never settling into a fixed beat at any volume.

### Added

- **Test coverage for the whole `iris` signal path.** `mic_capture::chunk_rms` — until now the one completely untested module, and the entry point of the chain — is pinned against known waveforms (silence, square, sine ≈ 1/√2, DC offset, a lone spike in 1024 samples). `iris.rs` gained the persistence contract against an in-memory DB: an unset, blank, garbage or hand-edited-out-of-band threshold falls back or clamps instead of arming at a nonsense level, and `set_threshold` stores the clamped value rather than leaving a poisoned row. Plus a simulated 25 Hz frame feed asserting a transient lights **exactly once** and goes dark cleanly, and matching constant assertions on both sides of the language boundary so the TS mirror can't drift from the Rust source of truth. Suite: **2940 tests** (1183 Rust + 1757 frontend).

### Fixed

- **`iris` no longer crashes the app when armed.** `iris_start`/`iris_stop` are `async`, so they run on a tokio worker — and they called AppKit window APIs (`set_visible_on_all_workspaces`, `setCanHide:`, `orderFrontRegardless`, `close()`) directly from there. macOS 26's WindowManagement hard-asserts the main thread, killing the process with `EXC_BREAKPOINT` and **no** `crash.log` (it is not a Rust panic, so the panic hook never sees it). The window work is now bounced through `run_on_main_thread`, the pattern already used by the snap overlay and `md_to_pdf`.

## [0.102.0] — 2026-08-04

### Added

- **`iris [dB]` — microphone level watch with a red screen-edge glow.** Watches the default mic in the background; while the level exceeds your threshold, a field of drifting red light blobs breathes around the edges of **every** screen. Click-through, never focused, no text — the machine stays fully usable. `iris 55` arms at 55 dB, a bare `iris` toggles, `iris 0` switches off; the threshold persists. Enter also opens a live meter with a threshold marker so you can calibrate against your actual room (←/→ retune live); leaving that panel does **not** disarm — monitoring is a background job by design. Threshold unit is SPL on the raspi5/disco-controller convention (`dBFS + 90`, default 55 = its `warn_thr`), so values are portable between the two. Eight blobs sit jittered off the corners and edge midpoints, each with its own size, palette and drift period; the periods are mutually incommensurate so the motion has no visible loop, and overlaps screen-blend into moving hot spots. Arming pulls the lights inward like an aperture closing (spring overshoot, corner-first, under one brief flash); disarming lets them drift back out like embers, edge-first. Palette and rhythm come from the raspi5 dB-analysis `over-iris` wash; the middle of the screen always stays clear. Hysteresis (2 dB) plus a 400 ms minimum hold — which the purely level-triggered original lacks — keep it from strobing at the threshold. On macOS the overlays are exempted from the app-wide hide (`setCanHide:NO`), so the warning stays visible with the popup closed, and shown with `orderFrontRegardless` so arming never steals focus.

### Fixed

- **macOS "app is damaged" — correctly diagnosed and documented.** The v0.101.2 seal fixed a real but *different* problem (a linker-only signature); the shipped v0.101.5 DMG is properly sealed and `codesign --verify --deep --strict` passes on it. The remaining cause is that the app is **ad-hoc signed and not notarized**, so macOS quarantines the download and reports it as *damaged* — `syspolicy_check` confirms `Notary Ticket Missing (Fatal)`. **Right-click → Open does not clear this**, and the bundled `Fix Gatekeeper.command` inherits the same quarantine bit, so Gatekeeper refuses to run the rescue helper too. The DMG now ships a plain-text **`! READ ME FIRST.txt`** (sorts first; a `.txt` opens without a Gatekeeper gate) and the GitHub release body leads with the one-time fix `xattr -dr com.apple.quarantine /Applications/InspectorRust.app`. Both READMEs corrected — they claimed the message only affected releases ≤0.100.0, which was wrong; it affects every unnotarized release. A warning-free download still requires a paid Apple Developer ID + notarization.

## [0.101.5] — 2026-08-01

### Changed

- **`tr*` Enter copies the translation.** Enter puts the live result on the clipboard (and closes the popup); **Shift+Enter** opens Google Translate in the browser. Click the source or target box in the preview to copy that side.

## [0.101.4] — 2026-07-31

### Added

- **`shazam` lyrics: Copy button (+ `C`).** While viewing lyrics (Original or +DE), copy the visible text to the clipboard — bilingual copies as orig/DE pairs.

### Fixed

- **`tokens` opens fast and Today=0 is explained.** Fetches overview/models/projects **in parallel** (was sequential ~15 s); sessions load lazily only when that sub-view is open; default period is **Today**. A zero-token today with real usage yesterday shows yesterday’s totals plus a one-tap jump to 7d — Cursor/Composer traffic is not in the Token Tracker (Claude Code JSONL only). Period windows match the tracker (`7d`/`30d` = today−7/30).

## [0.101.2] — 2026-07-31

### Fixed

- **macOS GitHub-release DMG no longer reported as "damaged".** CI shipped a linker-only ad-hoc signature (`Sealed Resources=none`); Gatekeeper treated it as invalid and told M1/Intel users to move the app to the Trash. Release builds now deep-sign the `.app` and rebuild the DMG (`scripts/pack-macos-release-dmg.sh`), and the DMG includes a **Fix Gatekeeper.command** helper. Also cross-compiles the Intel DMG from `macos-14` (the retired `macos-13` runner was cancelling every Intel job).

## [0.101.1] — 2026-07-31

### Changed

- **`clean` keeps running after Esc.** Closing the overlay mid-scan or mid-delete no longer abandons the job — like `shazam`, work finishes in the backend. A closed overlay gets a status toast (`Scan ready` / `Cleaned`); reopening `clean` reconnects to an in-flight job or shows the finished scan picker.

## [0.101.0] — 2026-07-31

### Added

- **`tokens` (alias `usage`) — Claude Code usage in the preview.** Pulls live totals, cost, projects/sessions and model breakdown from the local [Token Tracker](https://github.com/pepperonas) dashboard on port 5010. Period chips (Today / 7d / 30d / All), a cache-include toggle, and a start-hint card when the tracker isn't running. Esc exits; R refreshes.

## [0.100.1] — 2026-07-31

### Fixed

- **`kill inspector` now lists Inspector Rust.** The process picker used to hide its own PID, so searching for the app returned nothing. Our process is included again (still behind the native confirmation before terminate). Multi-word filters also work — `kill inspector rust` matches `InspectorRust` / `inspector-rust`.

## [0.100.0] — 2026-07-30

### Added

- **`weather` now autocompletes cities as you type.** Typing `weather darm` surfaces matching major cities (Darmstadt …) as suggestions — **Tab** (or →) fills the city into the search bar, **Enter** completes it and shows the weather. The list is a bundled, offline set of ~250 major world cities (German cities down to ~100k, plus world capitals/metros), diacritic-insensitive and ranked by population, so `weather d` surfaces the biggest D-cities first. A city not in the list still works — the typed name is sent to OpenWeather as before.

## [0.99.1] — 2026-07-30

### Fixed

- **`weather <city>` no longer eats the letter "r" while you type the city.** After the weather panel opened, its `R`-refresh keyboard shortcut swallowed the "r" you typed into the search field — so `weather darmstadt` became `weather damstadt` and found nothing. The panel now never intercepts keys aimed at the search input (Escape still exits from anywhere); its scroll/refresh shortcuts apply only when you're not typing.

## [0.99.0] — 2026-07-30

### Fixed

- **3-finger tap no longer mutes by accident while you swipe.** The tap and swipe gestures overlapped: a gentle 3-finger swipe (just under the old magnitude threshold) fell through to the tap path and toggled mute — and tightening the threshold had previously broken swipes outright. The recogniser now tells them apart by **directional coherence, not just distance**: a swipe is **≥ 2 fingers travelling coherently the same way** (caught now even when weak → volume, while a pinch/spread cancels out and does nothing), and a tap is essentially stationary (at most one finger drifts). So swipes actually get **more** reliable while the accidental mutes stop. Finger travel is measured to its peak (robust to a fast lift). Three new unit tests lock it in; all existing tap/swipe/tip-tap tests still pass.

## [0.98.2] — 2026-07-29

### Changed

- **`rnd` now shows the rolled number live in the preview + a "Roll again" button.** Instead of a one-shot toast, typing `rnd` (or `rnd 100` / `rnd 5 500`) renders the number big in the preview column and re-rolls within the range on the button; **Enter pastes exactly the shown number**. The range parser also accepts a **dash range** now — `rnd 1-2`, `rnd 5-500` — which previously errored as an invalid argument.

### Fixed

- **`?snitch` (no space) now opens that command's help.** A leading `?` immediately followed by a command — `?snitch`, `?weather`, `?cal` — resolves straight to the command's inline help/doc, just like `snitch?`. `? <term>` (with a space) still runs the full-text help index search.

## [0.98.1] — 2026-07-29

### Fixed

- **In "click-outside doesn't close" mode, Enter now pastes the selected clip/snippet and closes the overlay.** With that setting on, the popup lingers on screen but unfocused — so the webview couldn't see Enter, and only Esc (via the native watcher) worked. The same macOS watcher now also catches Return / keypad-Enter, activates the highlighted history clip or snippet (pasting it, which closes the overlay), and consumes the key so it doesn't land as a newline in the app behind. Only active in that mode; when click-outside-closes is on, Enter is never swallowed. Pure `classify_key` decision unit-tested.

## [0.98.0] — 2026-07-29

### Added

- **The clipboard-history limit is now configurable (Settings → Clipboard history).** It was hard-coded at 1,000; you can now set any cap from 50 to 100,000. Lowering it prunes the oldest entries immediately; pinned + noted clips still never count against it. (`history.max_entries` setting; `get_/set_history_max` IPC, backend-clamped + unit-tested.)

### Fixed

- **CI was red on `v0.97.0`.** The new `weather` command called `snitch::geolocate_self()`, but the `snitch` module is macOS-only — so it compiled locally yet broke the Linux CI build. IP geolocation is now self-contained in `weather.rs` (`ip_locate`), so `weather` no longer depends on any platform-gated module.

## [0.97.0] — 2026-07-29

### Added

- **New `weather` command (alias `wetter`) — weather for your location, animated.** Shows the **current conditions + a 5-day forecast** in the preview column, each with a weather-appropriate animation: a spinning-ray sun, a moon with twinkling stars, drifting cloud puffs, falling rain/drizzle/snow, a periodic lightning flash, or drifting mist — all `prefers-reduced-motion`-guarded. With no argument it uses your **IP-geolocated** location; `weather berlin` overrides it with a city (multi-word names work). Auto-refreshes every 10 min; **R** refreshes now, ↑/↓ scroll, Esc exits.
- **Powered by OpenWeatherMap.** Set a free API key in **Settings → Weather** (or paste it into the panel's connect card the first time); the key is stored locally and only sent to OpenWeather. Metric/imperial units are switchable (the wind readout adapts). Backend parsing/URL/icon-mapping is pure + unit-tested (10 Rust tests); the display helpers are unit-tested too (`lib/weather.ts`).

## [0.96.1] — 2026-07-29

### Fixed / Docs

- **The in-app Features tab was missing recent features — and now can't drift again.** `equalizer` (a hidden trigger) had no Features-tab row for months, and the pinned-only view, lineage rails and the formatting-options hint were absent too. The hand-maintained rows now live in a data module (`lib/feature-extras.ts`) with a test (`feature-extras.test.ts`) that **fails by name if any hidden trigger has no row** — so a new game/visualizer can't ship undocumented. Added the missing rows and refreshed the Shazam command help (background continuation, Spotify-app open, +DE lyrics).
- **A single documentation contract.** CLAUDE.md now has one authoritative checklist of every doc surface (features.txt · CommandDoc · feature-extras · README matrix/badges · CLAUDE.md · CHANGELOG · docs/) and which to touch per change type, so future features stay documented everywhere. `features.txt` gained the CRT popup animation + the equalizer beat-reaction; the Shazam status-toast is listed.

## [0.96.0] — 2026-07-29

### Added

- **Shazam recognition keeps running when you close the overlay.** The record + match runs entirely in the backend, so navigating away or dismissing the panel mid-listen no longer interrupts it — it finishes, saves to history, and (when the panel is closed) pops a **status toast** with the recognized song. Reopening mid-listen now **reconnects** to the running recognition instead of opening the mic a second time (a new backend guard rejects a concurrent start; `shazam_is_listening` + a `shazam-done` event drive the reconnect).

### Fixed

- **The Spotify button now works — and opens the Spotify app.** It was dead whenever Shazam returned a `spotify:` app-URI (the opener couldn't handle that scheme). A new `open_spotify` command resolves the link to the right target and **opens the desktop app when installed, else the web player**; a direct track link is converted between the `spotify:` and `open.spotify.com` forms, a search link is rebuilt cleanly from the title + artist. Both the result card and the history rows use it.

## [0.95.0] — 2026-07-28

### Added

- **Snippet storage readout in Settings.** A new **Settings → Snippets** section shows how many snippets you have and how much space they occupy on disk (`get_snippet_storage` sums the stored column bytes; the AES-encrypted body counts at its real ciphertext size). Deep-linkable via `settings snippets` / `settings speicher`.

### Changed

- **The Snippets tab is virtualised** (`@tanstack/react-virtual`, same as the clipboard list), so thousands of snippets scroll smoothly instead of rendering every row at once.

### Note

- **There was never a 1000-snippet limit.** The `MAX_ENTRIES = 1000` cap applies only to clipboard *history*; the snippets table is never pruned and `list_all` returns every row — you can already store as many snippets as you like. The virtualisation above just makes browsing that many pleasant.

## [0.94.1] — 2026-07-28

### Changed

- **The Esc-swallow guarantee no longer depends on the "click outside closes the popup" setting.** v0.94.0 only consumed the dismissing Escape when that setting was OFF (the only path that armed the watcher). Now the Escape watcher is armed whenever the popup is **visible but unfocused**, in both settings — so "if IR is on screen, Escape closes IR and never reaches the app behind it" holds consistently. With the setting ON the popup still auto-hides on focus loss (and `hide_popup` disarms the watcher), so this only bites while the popup lingers visible — right after opening, or when a modal keeps it open — but there Escape is now swallowed too instead of leaking. macOS.

## [0.94.0] — 2026-07-28

### Added

- **Pinned-only view in the clipboard history.** A pin toggle in the history toolbar collapses the list to just your pinned clips (★) — commands, snippets, launcher hits and calc rows are hidden while it's on, so it's a clean "my pinned clips" browser (the search box still filters within them). The toggle shows the total pin count, lights up in the accent colour while active, and resets when the popup closes. New pure helper `lib/history-filter.ts::pinnedClips` (+ 4 tests).

### Changed

- **Esc that closes the popup no longer leaks to the app underneath.** With "click outside closes the popup" turned off, the popup can stay open while another app has focus; the global Escape watcher that dismisses it used to be *listen-only*, so that same Esc also reached the focused app (cancelling its dialog, exiting an editor mode, deselecting…). The watcher now **consumes** the dismissing Escape. Because it's one-shot (it disarms after firing), only that one closing Esc is swallowed — every later Escape flows to the focused app as before. macOS; needs the Accessibility grant the app already uses.

## [0.93.4] — 2026-07-27

### Added

- **~50 new unit tests over previously untested pure surfaces.** Two registry modules that had *no* tests now carry structural + parser guards, and six pure frontend helpers gained coverage:
  - **`faker/registry.rs`** — the `Args` parser (int-range: exclusive/inclusive/reversed-swap/whitespace/negatives/garbage; count clamping to the 1–200 band; `fmt` empty-vs-verbatim), `lookup` (case/whitespace-insensitive, exact-name-beats-alias), and catalogue invariants (globally-unique lowercase names/aliases, composites-declare-fields, every generator categorised).
  - **`sec/registry.rs`** — cross-tool invariants the per-tool checks in `sec/mod.rs` didn't cover: tool names/aliases globally unique, preset aliases never shadow a name, every preset starts with a real binary token, each tool invokes its own binary somewhere, required fields are actually emitted, and the tag vocabulary is the honest non-marketing set.
  - **Frontend** — `sec.ts` `findTool` + `presetFlagHelp`, `faker.ts` `fuzzyScore` (exact > prefix > infix > trailing-typo > anchored-subsequence > description), `commands.ts` `parseTrackArg`, `space-invaders.ts` `formationWidth` (centred, no trailing gap), `timesheet.ts` `shortDayLabel` (locale-robust, no month-boundary off-by-one), `bruno.ts` `brunoSelfAssumptions`.

### Fixed

- **`sec` `sharp` flagging is now pinned as author-curated, not tag-derived.** Writing the invariant test surfaced that `sharp` is *not* mechanically derived from the danger tags (`nmap os`/`stealth-syn` are `needs-root` but deliberately not sharp; `udp-top`/`vuln` are `long-running` but not sharp). The test asserts only the two directions that are actually guaranteed — a `writes-data` preset must confirm, and a sharp preset always carries a danger tag — rather than an over-strong rule the code never promised.

## [0.93.3] — 2026-07-26

### Fixed

- **Lineage survived nothing — a backup restore silently dropped it.** `derived_from` is a foreign key and row ids are reassigned on import, so the rails simply vanished when you restored a backup. The restore now maps old ids to new ones and re-points each rail; a rail whose source didn't make it into the backup is dropped rather than aimed at whatever unrelated clip now holds that id. Found by writing the round-trip test.
- **Lineage rails could draw over the row text.** The gutter the list reserves was capped at four lanes while the renderer drew *all* of them, so more than four concurrent lineages spilled into the entry text. The lane width and cap now live in one place (`LANE_W` / `MAX_LANES`) shared by `railGutterPx` (what gets reserved) and `visibleRails` (what gets drawn), with a test asserting every drawn lane fits.

### Added

- **[`docs/clipboard-shapes.md`](./docs/clipboard-shapes.md)** — full reference for how a clipboard entry gets its content: what a rich copy actually carries, why copied Markdown used to arrive flattened, the three rules for what each copy does to the list, the lineage data model and lane algorithm, every deliberate edge case, and the settings.
- **[`docs/translation.md`](./docs/translation.md)** — full reference for the `tr*` commands, including the **provider comparison** (Google `gtx`, MyMemory, DeepL Free, LibreTranslate, Argos — cost, keys, reliability, privacy and why each was chosen or rejected), the strategy pattern, and the debounce/cache/staleness model.
- **28 new unit tests.** Translation: the provider fallback is now testable without the network (`translate_with` + stub providers) — first-wins, fall-through on failure, an unsupported source being *skipped* rather than failed, last-error survival, blank input never reaching a provider. Clipboard: every read path returns the lineage (a guard against the column-index coupling in `row_to_entry`), `set_lineage_if_absent` fills only an empty lineage, backup round-trip with remapped ids, dangling rails dropped, chains with a pruned middle link, gutter/clamp agreement.

## [0.93.2] — 2026-07-26

### Changed

- **The formatting options announce themselves.** The transform chips on a text / HTML / RTF clip only appear while the platform modifier is held, which meant that until you knew the trick the whole feature was invisible. The preview now shows a quiet `Hold ⌘ for formatting options` line in that slot instead of nothing (`Ctrl` on Windows/Linux). Clicking the hint pins the chips open, so the options are reachable by mouse as well — a `×` in the header collapses them again.

## [0.93.1] — 2026-07-26

### Fixed

- **Copied Markdown is kept as Markdown.** A rich copy puts *two* flavours on the clipboard — the styled one (HTML) and the source text. The watcher stored the HTML and derived the preview by stripping its tags, and that stripper collapses **every newline into a space** — so a copied Markdown document was listed (and, on Enter, pasted) as one mangled line. The pasteboard's own text flavour is now used as the entry's text, so the Markdown source survives verbatim: it reads as Markdown in the list and lands in the clipboard as Markdown. The stripper stays as the fallback for the rare rich-without-text clipboard.
- **Pasting moves the entry back to the top right away.** The paste already refreshed the entry's recency, but nothing told the list — the reordering only showed up the next time the popup was opened.

### Added

- **Lineage rails — a commit-graph for your clipboard.** Copying an entry in another shape (plain text, UPPERCASE, Base64 …) has always made a *new* entry at the top while the original keeps its content and its position. Those two are now visibly tied together: coloured paths down the left edge of the list connect a copy to the entry it came from, with a node dot on each end and the line running through the rows in between — exactly like the branch lines in a commit history. Overlapping lineages get their own lane and colour; separate ones reuse lanes. Hovering a rail names the manipulation that produced the copy.
- **Settings → Appearance → "Lineage rails"** switches the paths off. Purely visual: nothing about what gets copied, stored or pasted changes.

## [0.93.0] — 2026-07-26

### Added

- **Live translation in the preview for the `tr*` commands.** Typing e.g. `tren enhancement` now shows the German translation **directly in the preview** while you type — no need to press Enter first. A ~350 ms debounce fires a keyless lookup; identical queries are cached (per session, keyed `sl|tl|text`) and a request-sequence guard drops stale results so fast typing always settles on the latest text. The result card shows the translated text, the detected source language (for `trauto`) and which engine produced it.
- **Provider (strategy) pattern with automatic fallback (`translate.rs`).** The unofficial, keyless **Google gtx** endpoint is primary (same engine as "open Google Translate in the browser", so quality + privacy trade-off are identical); **MyMemory** (also keyless) is an automatic fallback when Google is unreachable. Both are tried in order per request with a short 2.5 s timeout; response parsers are pure + unit-tested (8 tests). Adding another engine (LibreTranslate, DeepL, …) is one `impl Provider` + a list entry.

### Unchanged (deliberate)

- **Pressing Enter still opens Google Translate in the browser** — the live preview is purely additive and never removes the browser fallback. If every provider fails (timeout / rate-limit / offline), the preview says so and Enter still works.

## [0.92.1] — 2026-07-22

### Fixed

- **CRT popup animation: the scrollbar no longer animates weirdly at the edge.** During the power-on/off the shell scales + brightness-filters, which dragged the custom scrollbar thumb along (a jittery bar at the right edge). The scrollbar thumb is now made transparent for the duration of the animation (a `crt-anim` class on `<html>`, toggled by `playCrtOn`/`playCrtOff`/`primeCrtHidden`) — reflow-free, since only the thumb colour changes and the gutter width is untouched.

## [0.92.0] — 2026-07-22

### Changed

- **The popup now opens and closes with a CRT TV power-on / power-off animation** — the signature summon/dismiss. On open, a bright dot blooms out of the dark tube, snaps into a horizontal scanline, and the shell stretches vertically out of the line with a phosphor flash that settles to the real UI. On close (Esc / paste-and-close), it reverses: the picture collapses into the bright scanline, runs together into a dot and the phosphor burns out, *then* the window hides. Modeled on the reference cathode animation (deliberate hard ease-in collapse / ease-out arrival, not springs); runs on the app-shell via WAAPI (`playCrtOn` / `playCrtOff` in `lib/md3-motion.ts`), scaled about its centre with a brightness ramp. Replaces the MD3 spring pop-in/accelerate-away. `prefers-reduced-motion` → instant show / plain hide, no CRT; clicking away still hides immediately (the Rust focus-loss path is unchanged, deliberately snappy).

## [0.91.7] — 2026-07-22

### Tests

- **Six new unit tests for the timesheet export consolidation** (no behaviour change). `slots::project_totals`: the interval union excludes the idle gap between a project's own intervals (20 min of work, not the 50-min span); untagged terminal time whose window title carries a known project token is attributed and counted through to a bookable total; overlapping Claude + terminal focus on the *same* project counts the shared wall-clock **once**, not twice; results are sorted by time descending. `export`: the consolidated per-project block spans multiple days and still precedes the raw-events section in the CSV; the HTML card badge shows the correct grand total.

## [0.91.6] — 2026-07-22

### Changed

- **Tip-tap tab switching is now a one-finger-rest gesture** (macOS), reverted at the user's request from the two-finger-rest posture v0.84.266 had adopted: rest **one** finger on the pad and tap a **second** briefly to its left/right → previous/next tab. The `TipTapRecognizer` state machine, `split_rest_tap`, `tiptap_direction` and the macOS contact feed were rewritten for a single resting `Contact` (poison at ≥ 3 contacts). **Trade-off:** one resting finger overlaps thumb-anchored cursor use, so it is more false-positive-prone than the two-finger rest — mitigated by the settle gate (rest ≥ 80 ms before the tap, so a two-finger scroll's simultaneous landing is rejected), the 40–300 ms tap window, the movement guard and the direction/height bounds. All 14 tip-tap recogniser unit tests were rewritten for the one-finger posture.

## [0.91.5] — 2026-07-22

### Fixed

- **Tip-tap tab switching works again** (macOS). v0.85.6 widened the palm-aware feed to the on-pad states MAKE/TOUCHING/BREAK (a lightly-resting finger bounces between them frame-to-frame) but left the **tip-tap** feed on TOUCHING-only. So a resting finger dropping to MAKE/BREAK for a frame made the two-finger rest pair momentarily count as one — which resets the recogniser's `Rest2` "settled ≥ 80 ms" timer every time — and the third-finger tap never fired the gesture; the palm recogniser then logged it as a stray 1-/2-finger tap. The tip-tap contact feed now uses the same on-pad state set (only the true leaving states HOVER/LINGER/OUT and genuine size-palms are excluded), so the resting pair stays stable and the tab switch fires.

## [0.91.4] — 2026-07-22

### Fixed

- **Consolidated export block now leads the file instead of hiding at the bottom.** The overlap-corrected per-project consolidation (v0.91.3) works — verified live against the real tracking DB: a 518-event day yielded 16 clean per-project rows (bcsbook 0.74 h, celox-portal 0.53 h, …). But in the CSV it was appended *after* all the raw events, so opening the file showed only raw rows ("still not consolidated" — you had to scroll past hundreds of lines to reach it). The CSV now leads with the `# Consolidated per project` block, then a `# Raw events` section; the HTML report moves its "Consolidated per project" card to the very top, right under the summary stats.

## [0.91.3] — 2026-07-22

### Fixed

- **CSV/HTML export now consolidates correctly for parallel Claude sessions.** The export's consolidated block used the timeline-walk slot builder (`build_slots`), which assumes one focus at a time — but a real day of **parallel Claude sessions across many projects** produces thousands of heavily **overlapping** events (a raw sum reported 40+ h/day for a single project). The walk splintered on the overlaps and the 15-minute floor then dropped almost everything, so the export showed only the raw events. The export now uses a new **per-project, overlap-corrected consolidation** (`slots::project_totals`): it groups by inferred project and **unions each project's intervals** (`union_seconds`), so every project's real time is captured, correct even with parallel sessions and fragmented multi-project days. CSV gains a `# Consolidated per project (overlap-corrected)` block (date · project · hours · first · last · apps) and the HTML report a matching "Consolidated per project" card. The Slots view + bcsbook push keep the timeline model (they need bookable from–to blocks).

## [0.91.2] — 2026-07-22

### Changed

- **Equalizer now shows live BPM + dB and reacts to the beat like the BPM detector.** It runs the same detection chain as `bpm` (30–100 Hz kick-band bandpass → `BpmAnalyzer`, off the shared native mic — no extra permission) and a full-band dBFS meter. On screen: a glowing **BPM hero** number (top-centre, with a confidence-coloured dot) and a **dB readout** under it, both flaring on the beat. Each confident beat now fires an expanding **shockwave ring** from the baseline, a whole-scene **beat flash**, a springy **punch** that lifts the bars, and a **fountain of sparks** — on top of the existing per-band glow/peak/transient effects. Still one `<canvas>` + rAF loop (no per-frame React render).

## [0.91.1] — 2026-07-22

### Fixed

- **`equalizer` now surfaces the whole time you type it.** The trigger matched only the exact `eq` / `equalizer`, so the row flickered away for everything in between (`equa`, `equali`, …). It now matches any ≥2-char prefix of `equalizer`, so the row appears the moment you type `eq` and stays through to the full word.

### Changed

- **Prettier equalizer animation.** The spectrum bars gain a fake-bloom glow halo, a bright near-white crest highlight and a subtle idle shimmer; peak-hold caps now bloom on a fresh hit and cool to a thin marker; loud transients flick **rising glowing sparks** off the crests; the background bloom + baseline react to the overall level with a soft vignette. All still one `<canvas>` + rAF loop (no per-frame React render); glow is faked with gradients (no `shadowBlur`) to stay cheap.

## [0.91.0] — 2026-07-21

### Added

- **Timesheet: private-app filter + consolidated slots in the CSV/HTML export.** Two things:
  - **Private apps are filtered out of the bookable/exported timesheet by default.** A curated list of clearly-personal apps + hosts (music: Spotify/Music/Podcasts…; messengers: WhatsApp/Telegram/Signal/Messages/Discord…; streaming: Netflix/Disney/Twitch/VLC; social: Instagram/TikTok/Reddit…; dating: Tinder/Bumble/Grindr…; games: Steam/Epic…; plus common browser hosts youtube.com/netflix.com/…) is excluded from the **Slots** view **and** the CSV/HTML export, so personal time never becomes bookable work. It is **non-destructive** — the raw timeline keeps everything as audit; only the derived views are filtered, so re-including an app applies retroactively. Seeded once on first run (never overwrites a user list); edit or toggle it in the Slots ⚙ config — **removing a line "releases" that app**. Matched case-insensitively as a substring against app name / host / url. Deliberately excludes work-typical apps (Slack, Zoom, Teams, Mail, LinkedIn) and leaves password managers to the title-strip denylist.
  - **The CSV and HTML export now carry the consolidated slots** next to the raw events: the HTML report gains a "Consolidated slots" section (date · time · project · hours · description) and the CSV appends a delimited `# Consolidated slots` block. So a single export contains both the fine-grained measurement and the few bookable blocks.

## [0.90.0] — 2026-07-21

### Added

- **Timesheet: consolidated slots — the raw fragments become bookable blocks, and can be handed to bcsbook.** A tracked day is hundreds of focus events of a few seconds each (a real day reached 463 fragments of 1–30 s): correct as a measurement, useless as a timesheet. The Timesheet tab gains a third view, **Slots**, which derives from those fragments the few contiguous blocks a person would actually book — and it is **non-destructive**, unlike the existing "Clean up" button, which DELETEs idle spans and sub-15 s rows outright. Slots are recomputed on every call, every slot keeps the ids of the events it came from as an audit trail, and the raw timeline stays exactly as recorded.
  - **Project inference (`tracking/slots.rs`)** — most events carry no project, so it is taken from the strongest available signal: an explicit tag, the Claude working directory, project-name tokens in the window title/URL, and finally **temporal neighbourhood** (untagged time between two blocks of the same project belongs to that project; a real break stops the inheritance). Each slot reports which of these named it, so a guess is visible before it is booked.
  - **Consolidation** — contiguous runs of one project, bridging short gaps and **absorbing short foreign interruptions** (a 20-second glance at Slack must not split a two-hour block into three), split by real breaks. Everything is tunable in the view; the defaults suit a normal knowledge-work day.
  - **Rounding that does not inflate the day** — bounds snap to the *nearest* quarter hour and the minimum-length gate runs on the *measured* duration, before snapping. Both directions were verified the hard way in the sibling project: rounding outward turned a 7-hour day into 7.5, and filtering after snapping let a 20-minute stretch pass a 30-minute floor as a 45-minute block.
  - **Handover to bcsbook (`tracking/bcsbook.rs`)** — "An bcsbook" maps slots to that tool's rows via a `project = shortcut` table and posts them to its local API for review and booking. bcsbook's save endpoint **replaces the whole day**, so the push reads the day first and **merges**: by default only slots that don't collide with an existing entry are added, leaving git-derived rows, presence rows and manual corrections intact; the report says what was skipped and which projects still lack a shortcut. Replacing the day is possible but must be asked for explicitly.
  - IPC: `track_slots` · `track_slots_range` · `track_bcsbook_preview` · `track_push_bcsbook` · `get_slot_config` / `set_slot_config`. 41 new unit tests.

## [0.89.0] — 2026-07-21

### Added

- **`equalizer` (alias `eq`) — live microphone spectrum visualizer.** Type `equalizer` (or `eq`) → Enter for a classic 28-band, log-scaled vertical-bar analyzer with peak-hold markers, driven by the microphone. Built as a faithful sibling of the `bpm` detector: it reuses the same **shared native audio capture** (`startFedMic`, ref-counted with the BPM detector + disco — no extra device access or permission prompt), the same single-`<canvas>` + `requestAnimationFrame` render loop (zero React re-render per frame), the same theme-token palette (accent → hot gradient, additive bloom), and the **same pin mechanism** — **Enter** pins it (recolours rose + suppresses click-outside dismiss so it stays floating), **Esc** exits and releases the pin + mic. The FFT is done client-side by a Web Audio `AnalyserNode` (exactly like the BPM detector's spectrum ring); band bucketing (`spectrumBars`, log-spaced) + attack/release smoothing (`smoothBars`) + a new peak-hold helper (`peakDecay`) shape the bars. Frontend-only — no new Rust module. Hidden trigger, like `bpm`.

## [0.88.4] — 2026-07-21

### Fixed

- **Text expander intermittently deleted the word without pasting (esp. in terminals).** The buffer-backed hotkey path (v0.64.0, the one that works in iTerm2/Terminal by injecting `Backspace`s + `Cmd+V` instead of reading the field) synthesized those keystrokes **without waiting for the hotkey's own `Alt` to be released** — the AX path already waits, the buffer path forgot to. When the user held `Alt` a beat too long (intermittent by nature), our `Backspace` became **Alt+Backspace** (= delete word, wiping the whole word) and our `Cmd+V` became **Alt+Cmd+V** (≠ paste, so nothing was inserted) — exactly the reported "it deletes the word and no output comes" in an editor and "nothing happens" in a terminal. Both expansion paths now share one `wait_for_alt_release()` (polls the `Alt` key state, bounded at 80 ms) before synthesizing anything.

## [0.88.3] — 2026-07-21

### Fixed

- **Shazam: clicking the other list row now actually switches the view.** With the panel already open, clicking "Identify song" / "shazam history" in the left list did nothing — `initialView` was consumed once at mount, so the mounted panel never saw the choice (and after the internal Listen⇄History toggle the prop didn't even change). App.tsx now bumps a `viewSignal` on every shazam dispatch and the panel applies each click: the history row switches to the list without touching the mic (an in-flight recognition keeps running in the background — its match still lands in the history), the identify row starts a fresh listen, or — if a recognition is already running — brings its live view back instead of opening a second concurrent recording.

## [0.88.2] — 2026-07-19

### Fixed

- **CLI `--toggle-popup` crashed the app on macOS (SIGTRAP in AppKit).** The second-instance callback delivers CLI actions on a tokio worker thread, and `toggle_popup` → `show_and_position` does native `NSWindow setFrame` calls — main-thread-only on macOS. Two field crashes on 2026-07-19 (`EXC_BREAKPOINT` in `NSWMWindowCoordinator`, faulting thread `tokio-rt-worker`) pinpointed it. The TogglePopup arm of `cli_dispatch::dispatch` now hops to the main thread via `run_on_main_thread` (the tray call site is already on it — the hop is a direct call there). The OCR/screenshot/eyedropper arms already ran on their own worker threads by design and are unchanged.

## [0.88.1] — 2026-07-19

### Fixed

- **Esc-close → immediate reopen no longer closes the fresh popup.** `hidePopup` awaits the 130 ms exit animation before the hide IPC, so Esc key-repeat or a fast close+reopen left *stale hides in flight* that landed after the re-show and killed the new popup instantly. Now: only one hide runs at a time (in-flight guard), every `window-shown` bumps a show generation that invalidates in-flight hides (the straggler drops its IPC), the animation await is capped at 200 ms, and both Esc handlers ignore `e.repeat`.
- **Esc closes the overlay even without focus** (macOS). With "click outside closes the popup" disabled, the unfocused webview receives no key events — Esc could never reach it. New `esc_watch` module: a **listen-only** CGEventTap (never consumes the keypress — the focused app still gets its Esc) armed only while the popup is visible + unfocused + close-on-blur off; disarmed on focus-regain and on every hide. Uses the Accessibility grant the expander already holds; without it the tap degrades silently (the hotkey still closes the popup).

## [0.88.0] — 2026-07-19

### Added

- **App-wide motion pass — eight MD3-Expressive animation additions**, all `prefers-reduced-motion`-safe and compositor-friendly: a **sliding pill indicator** glides under the active header tab (shared element, measured, emphasized curve) instead of a hard background swap; the visible list rows **cascade in on every popup open** (opacity-only stagger — virtualizer-safe, never per keystroke); the **preview crossfades** on selection change (without remounting — image previews don't refetch); **Settings sections cascade up** when the tab opens; the **search field glows** softly on focus; **empty states float** gently (History "No matches", Shazam history); **"Copied!"/"Saved" confirmations pop** with a mini spring. The stats dashboard stays animation-free by design (documented perf constraint); games/visualizers keep their own aesthetics.

## [0.87.6] — 2026-07-19

### Fixed

- **Esc now closes the popup on EVERY tab.** The Esc handler lived in the History-tab list navigation only, so Settings, Snippets, Notes, Timesheet and Features had no Esc path at all (field report: "in Settings, Esc doesn't close the overlay"). A new global bubble-phase fallback closes the popup whenever no specialised handler consumed the Esc — the existing back/exit semantics (inline panels, games, TOTP/BPM overlays, lyrics view) are untouched, so a view that uses Esc as "back" still takes two presses. A focused form field (e.g. a Settings input) blurs on the first Esc and the second closes.
- **Text expander verified working, no code change.** Field report checked: 289 snippets intact, zero sync tombstones, the expander modules unchanged for months, and a live end-to-end test (synthetic keystrokes + Alt+1) expanded correctly. The logged failures were "no abbreviation matched" — the abbreviation wasn't in the keystroke buffer at hotkey time (typed before an app restart armed the monitor, or the terminal special case). If it reproduces, please note the app + mode (passive vs. hotkey).

## [0.87.5] — 2026-07-19

### Fixed

- **Restart no longer loses the chosen audio output (boom).** After an unclean exit (the install script's `killall`, a crash, a keepalive relaunch) the system default stays stuck on "boom Audio"; the next start detected that and fell back to the **built-in speakers** — dropping e.g. a selected Bluetooth box. boom now **persists the last real output device's UID** (`boom.last_output_uid`) on every bridge (re)start and re-targets that device first when the default is stale; the built-in fallback only applies when the remembered device isn't present (e.g. BT not yet connected — in that case it behaves like before).
- **Brightness/EDR levels survive restarts too.** Gamma dimming dies with the process and the EDR overlay is an app window, so every restart silently reset all displays to 100 %. The full slider value (EDR boosts > 100 included) is now persisted per display (stable CG-display-UUID keys, settings map `brightness.levels`) on every change and **re-applied at startup** (worker, ~1.5 s after launch so displays are enumerated); 100 % entries are pruned from the map. Levels of currently-disconnected displays are kept for their next connect.

## [0.87.4] — 2026-07-19

### Added

- **Settings → Popup behavior (topmost section): "Click outside closes the popup" toggle.** Off → the main overlay stays open when focus moves elsewhere (the `Focused(false)` auto-hide is skipped on every platform path); it then closes via **Esc** — with the existing semantics that an open inline panel (brightness, stats, clean, …) consumes the first Esc as "back", so it can take two — or via the popup hotkey. On (default) = the historical behaviour. Persisted (`popup.close_on_blur`), applies live without restart; deep-linkable via `settings overlay`.

## [0.87.3] — 2026-07-19

### Changed

- **shazam: brand icons, in-app lyrics, searchable history.** The labelled platform buttons are now **brand-icon buttons** (Shazam blue · Spotify green · YouTube red, inline Simple-Icons SVGs with tooltips) — on the result card as round buttons, in the history rows as compact icon chips. New **Lyrics** button (and `L` shortcut, plus a per-history-row chip): fetches the song text **in-app** from lrclib.net (keyless, anonymous — only artist + title are sent; prefers plain lyrics, strips LRC timestamps from synced ones — pure, unit-tested parser) with a browser-search fallback when the catalogue has no entry; Esc goes back to where you came from. The **history is searchable** — a search field filters live over title · artist · album · genre (all terms must match, pure unit-tested filter), the count shows `x of y`, and the load limit rose from 100 to 500. New async `shazam_lyrics` IPC. +8 tests.

## [0.87.2] — 2026-07-19

### Changed

- **Inline help (`?`) is now fully keyboard-driven and searchable.** Typing `?` no longer blanks the left list — it fills with **every documented command** (keyword · tagline · category chip), **↑/↓ browses** and the right pane shows the selected command's **complete doc live**; **Enter puts the command into the search bar**, with a trailing space when it takes an argument — from reading straight into doing. New **`? <text>` full-text search** filters the index across ALL docs (keyword/alias fuzzy matches rank first, then tagline and description/tips mentions — `? clip` finds everything clipboard-related); a no-match search falls back to the grouped index with a notice. In a command's doc view the **examples are now clickable** (they fill the search bar, honouring the long-promised "Tab-fillable" contract) and an **← Index** chip navigates back. All literal-`?` protections (templates, globs, URLs, trailing arguments) are unchanged and re-pinned by tests; pure `searchDocs` + the extended grammar carry 10 new unit tests.

## [0.87.1] — 2026-07-19

### Added

- **`settings` command — open the Settings tab by typing** (alias `config`). Bare `settings` opens the tab; with an argument it **deep-links to a section**, fuzzy-matched against German AND English names — `settings cue`, `settings sync`, `settings hotkeys`, `settings gesten`, `settings aufräumen` all resolve. The target section scrolls into view and flashes a brief accent highlight ring (`prefers-reduced-motion`-safe). 20 sections are anchored (`settings-<id>`) via a pure, unit-tested registry (`lib/settings-sections.ts`); `settings?` inline help documents it.
- **Cloud-Sync (cue) settings are now interactive — live ✓/✗ status chips.** Three chips show the real state at a glance: **Server reachable** · **Token valid** · **Last sync** (with timestamp). A new async `sync_test_connection` IPC probes the pull endpoint and classifies the outcome (2xx = ok · 401/403 = token rejected · other = reachable-but-broken · network error = unreachable — pure, unit-tested `classify_probe`); the probe runs automatically when the section opens and after every URL/token change, plus a manual **"Test connection"** button. The sync worker now emits `sync-status-changed` after **every** cycle (success or failure), so the chips and the "last sync" line update live — the old blind 4-second poll after "Sync now" is gone.

## [0.87.0] — 2026-07-19

### Added

- **Cloud sync with cue (`sync.rs`) — automatic bidirectional snippet sync.** A background worker polls cue (`cue.celox.io`, configurable) every 60 s **and** immediately after every snippet change (debounced): pull → deterministic merge → push. Merge rule (identical on both sides, builds on `merge_version` v0.84.267): the higher version wins the content; same version + same content = no-op; same version + different content → cue wins; the **group assignment always follows cue** (the scope configuration lives there too — which groups sync is toggled in cue at the ☁️ icon in the group header, IR stores no scope). **Deletions travel as tombstones** (`snippet_tombstones`, 90-day TTL): deleting **and renaming** leave `{abbreviation, version}`; the other side deletes only if its copy is not newer (a later edit beats the deletion), and a re-creation over a tombstone starts at `version + 1` — otherwise the next cycle would delete it again (`resurrect_floor` in create/update/upsert). After applied remote changes the auto-expansion table is rebuilt and the UI is refreshed via the `snippets-synced` event. **Settings → "Cloud sync (cue)"**: enable, server URL, sync token (generate in cue under Settings → Snippet sync), "Sync now" + status/error line. 13 new unit tests (merge matrix, tombstone rules, scope filter, two-cycle convergence, config roundtrip) + an ignored live E2E test against a locally running cue (`CUE_SYNC_URL`/`CUE_SYNC_TOKEN`) — verified for real: cycle 1 converges both sides, cycle 2 is a no-op. No new dependency (ureq/TLS present).

## [0.86.0] — 2026-07-19

### Added

- **bruno: freelancer/entrepreneur calculation (`f` suffix).** `bruno 80000f` calculates the annual **profit** of a self-employed person down to net — also `bruno 7000mf` (monthly profit) and `bruno 90000-15000f` (income − business expenses). Model (tax year 2025, simplified): **voluntary statutory health insurance** (14.0 % reduced / 14.6 % with sick-pay entitlement + additional contribution, on the profit between the minimum assessment basis and the contribution ceiling) **or a fixed private-insurance contribution**; **full long-term care insurance** (4.2 % childless / 3.6 % with a child, reductions for children 2–5); **no pension/unemployment insurance obligation**; income tax by **basic or splitting tariff**; **trade tax** for commercial businesses (allowance €24,500, base rate 3.5 % × municipal multiplier) including **section 35 EStG credit** — freelancers remain trade-tax-free. VAT is a pass-through item (section 19 note). The preview shows the full self-employed breakdown with an assumptions line (legal form · health insurance · tariff · multiplier); Enter inserts the period-appropriate net, **Shift+Enter copies the complete breakdown** — both as in employee mode. New settings under **Settings → Bruno → "Self-employed"**: legal form (freelancer/trade), trade-tax multiplier, statutory/private insurance, sick-pay entitlement, private contribution, joint assessment. All previous `bruno` inputs behave unchanged. +30 tests (parser forms, health-insurance clamps, private insurance, care-insurance tiers, trade tax/section 35 cap, splitting, zero profit, formatter); Rust defaults extended by 6 fields (whitelist + clamps, existing installs fall back cleanly to defaults). No new dependencies. As always: simplified, not tax advice.

## [0.85.12] — 2026-07-19

### Added

- **Real app screenshots in the README** (`docs/screenshots/` — history popup, figlet gallery, stats dashboard, inline calculator, bruno breakdown, `?` command index), captured from v0.85.11 against a **dummy clipboard history** (the real history DB was parked and restored — no private data on screen). New **Screenshots** and **Configuration** sections in both READMEs; footer now credits `© 2026 Martin Pfeffer | celox.io`.

### Changed

- **Repo cleanup:** removed 43 committed stray images from the repo root (screenshots of unrelated smart-home projects + old design mocks, all unreferenced).
- **Honest coverage figures refreshed (measured 2026-07-19):** frontend `src/lib` 83 % stmt / 95 % branch (was cited as 79 %), Rust workspace 57 % line, whole frontend 20 % stmt — updated in README/CLAUDE.md where cited.
- **Tests: 2 431 → 2 441** — `confirmDialog`'s fail-closed contract (mocked plugin: verdict pass-through, fail-closed on error, suppress-hide always released), `themePngColors` (CSS-var read, fallback palette, transparent flag) and `bannerPngBase64` guard paths.

## [0.85.11] — 2026-07-19

### Added

- **bruno: Shift+Enter copies the complete breakdown.** Plain Enter keeps pasting the period-matched net amount; **⇧⏎** now copies the FULL net-pay statement — the assumptions line (tax class · Bundesland · children · church) plus every row the preview shows (gross year/month, each social-insurance deduction, income tax, Soli/Kirchensteuer when non-zero, totals, deduction/marginal rates, net month/year) — as **column-aligned plain text** in German number formatting, ready for a mail or note. Pure, unit-tested `formatBrunoBreakdown` (zero-value rows omitted like the preview; `STATE_LABELS` now shared with the preview pane instead of duplicated). The preview hint line and `bruno?` inline help document both keys.

## [0.85.10] — 2026-07-19

### Changed

- **figlet ⌘⇧⏎ is now the transparent do-both variant.** Cmd/Ctrl+Shift+Enter renders the banner PNG with a **transparent background** (only the glyphs, in the current theme's text colour) and performs **both** outputs in one keystroke: **saved to `~/Downloads`** (`figlet-<slug>-<ts>.png`, revealed in Finder/Explorer) **and copied to the clipboard** (+ history) — the copy runs first so the focus-stealing reveal is the last visible action; the alpha channel survives the canonical clipboard re-encode. Shift+Enter keeps the opaque theme-look copy. Preview hint now reads **"Enter copies · ⇧⏎ PNG · ⌘⇧⏎ transparent"**; `figlet?` help and docs updated. (`bannerPngBase64` accepts `bg: null` = skip the background fill on the naturally-transparent canvas.)

## [0.85.9] — 2026-07-18

### Added

- **figlet: Cmd/Ctrl+Shift+Enter saves the banner PNG straight to Downloads.** Alongside Shift+Enter (copy the cropped, theme-coloured PNG to the clipboard), ⌘⇧⏎ now writes it directly to `~/Downloads/figlet-<text-slug>-<timestamp>.png` and reveals it in Finder/Explorer — create → file on disk in one keystroke, no clipboard detour. New `figlet_save_png` IPC; `useKeyboardNav`'s Enter handler passes Cmd/Ctrl through to `activate`. The preview-header hint reads **"Enter copies · ⇧⏎ PNG · ⌘⇧⏎ save"**, and the `figlet?` inline help documents both.

### Changed

- **Saved history images get descriptive filenames.** The every-image-clip **Save to Downloads** button (**Cmd/Ctrl+S**) in the preview no longer names everything `inspector-rust-image-<ts>.png`: command-generated images derive their name from the history label — `[figlet · Hello]` → `figlet-hello-<ts>.png`, `[qr · …]` → `qr-…`, `[screenshot · …]` → `screenshot-…` — via the pure, unit-tested `image_basename_from_summary` + `sanitize_file_slug` (multibyte-safe, length-capped); plain `[image W×H]` clips keep the generic name. (The save button + ⌘S shortcut for image clips already existed; this release makes them discoverable in the figlet help and the feature catalogue.)

## [0.85.8] — 2026-07-18

### Added

- **figlet: Shift+Enter copies the banner as a PNG image.** Enter still pastes the banner as text; **Shift+Enter** now renders it to a bitmap **tightly cropped to the glyphs** (blank edge lines, the common leading indent and trailing whitespace stripped — the pure, unit-tested `lib/figlet-png.ts::cropBanner`) and copies it to the clipboard + history (`[figlet · <text>]` image clip) — for chats/mails that mangle monospace text. The image is rendered in the **current theme's colours** (opaque background, 2× scale for crispness), so it looks exactly like the preview and stays readable on light *and* dark targets. Backend: new `figlet_copy_png` IPC sharing a `copy_png_to_clipboard_and_history` helper extracted from `qr_copy_png` (canonical clipboard re-encode + watcher self-write fuse — no duplicate image row); history labels are char-boundary-truncated (pure `png_history_summary`, unit-tested). The preview header hint now reads **"Enter copies · ⇧⏎ PNG"**, and the `figlet?` inline help documents the shortcut.

## [0.85.7] — 2026-07-18

### Fixed

- **Gesture tap settle window now runs from the LIFT frame.** `PalmAwareRecognizer` recorded pad activity only on frames with actively-touching fingers, so the tap-settle countdown started at the last *touching* frame rather than the lift — with sparse/erratic frame delivery (exactly this trackpad's failure mode) the settle ticker could finalise a cluster early and split one light multi-finger tap into several. A lift now counts as pad activity; caught by a new unit test asserting the window boundary to the millisecond.
- **`clean` panel path display: home-prefix collapse respected path-segment boundaries.** `prettyPath` shortened any path merely *string-prefixed* by the home dir — `/Users/xy/foo` under home `/Users/x` rendered as `~y/foo`. The prefix must now end at a path separator.
- **Timesheet category donut: a single-category day rendered as an invisible sliver — in BOTH renderers.** `donutSegmentPath` (frontend) and its Rust mirror `tracking/export.rs::donut_path` (the HTML export's "By app" donut) computed the SVG large-arc flag as `sweep % 360 > 180`, so a full-circle segment (sweep 360 → `% 360` = 0) cleared the flag and the ring collapsed. A full circle now keeps the large-arc flag set; regression tests on both sides.

### Changed

- **Test suite massively expanded: 2 121 → 2 406 unit tests** (+285; Rust 845 → 968, frontend 1 276 → 1 438) across gestures (cluster/settle model edges), figlet/calendar parsers, shazam, system-stats, audio-swap, hue, image-ops, sec, text-field, window-palette, cutout, bruno, edr, audio, media-trim, keepalive, sound, wakelock, meme, osascript-util, tracking-export, and 16 frontend pure-logic modules. Four of the new tests exposed the real defects fixed above.
- **README badge wall now describes every feature** — ~38 new per-feature badges (figlet · shazam · snitch + map · faker · sec · inline help · social download · audio swap · trim · meme · smart actions · calc/convert · dev tools · web bangs · Finder actions · text transforms · snippet groups · auto-expansion · notes · encrypted backup · clipboard privacy · kill picker · screenshot editor · disco · tip-tap · rebindable hotkeys · toasts · dice · multi-monitor · themes · sound cues · 2FA import · shazam history · popup sizes …); the full 69-badge feature block is now also in the German README (it had none). Stale numeric badges corrected (284 IPC commands, 33 events, 71 Rust modules) and `update-badges.mjs` now auto-refreshes the per-runner quality badges (`cargo test-N` / `vitest-N`) so they can never go stale again.

## [0.85.6] — 2026-07-18

### Fixed

- **Field note (after release): if a gesture *still* seems to double-fire, check for an external gesture tool.** The final piece of this hunt turned out to be **BetterTouchTool running with the same bindings** (3-finger tap → Mute, 3-finger swipes → volume) on the test machine — every tap fired BTT's action *and* Inspector Rust's, a double no in-app fix could remove. Inspector Rust logs one `gesture dispatch:` INFO line per action; if the log shows one dispatch but the effect doubles, the second actor is another tool (BetterTouchTool, Karabiner-Elements, …) — disable its overlapping binding.
- **3-finger tap mute double-toggle — the real root cause: the trackpad reports a light multi-finger tap as SEQUENTIAL single touches.** Contact-level logs showed a light 3-finger tap doesn't arrive as one clean `0→3→0`; the pad often reports it as three separate `0→1→0` touches ~25 ms apart. The recogniser (which decided a gesture on every `active→0` transition) therefore saw *several* one-finger sub-taps and emitted a tap for each → unmute-then-remute. **Rewrote the palm-aware recogniser to a cluster/settle model with clean swipe↔tap separation** (as requested — "finde hier klare Trennung"): a **SWIPE emits immediately** on a real finger *lift* when ≥2 fingers moved coherently (volume stays responsive); a **TAP is deferred** into an open cluster and finalised **once** by a new ~40 ms settle ticker after the pad has been quiet for `TAP_SETTLE_MS` (160 ms), coalescing the sequential sub-touches into **one N-finger tap**. Crucially, only an actual lift (present → absent) feeds the cluster — a contact merely going *resting* (a parked heel) no longer opens a phantom cluster, and finalising now **keeps still-present contacts** so a resting palm's rest-timer is never reset (that reset was making a parked heel spuriously re-count as an active finger and swallow real swipes). macOS runs the settle ticker on its own thread (frames stop arriving the instant fingers lift, so the frame callback can't drive it); it's joined on stop like the capture thread. Diagnostic contact-transition logging dropped from INFO to DEBUG. New unit tests cover the sequential-single-touch → one 3-finger tap, distinct-taps-after-a-pause, and held-chord-is-not-a-tap cases; all palm/scroll/swipe tests still pass.

## [0.85.5] — 2026-07-18

### Fixed

- **3-finger tap "audio jumps around" — the actual root cause: the tap/swipe classifier.** In the recogniser's `decide()`, **any single finger** drifting on lift (`moved_n > 0`) tried to classify a *swipe*. So one physical 3-finger **tap** with one slightly-moving finger would, depending on how far that finger drifted, either become a **SwipeUp → volume change** (≥ 0.12 of the pad) or fall below the swipe threshold and return **None, silently dropping the tap** (0.06–0.12); and a finger drifting into the 0.03–0.06 dead-zone shrank the count to a 2-finger tap (ignored). Same tap, three different outcomes — mute, nothing, or volume — which is exactly why the audio jumped around unpredictably. Rewrote `decide()`: a **swipe now requires ≥ 2 fingers moving coherently** (one stray finger can't hijack a tap; `fingers = moved_n` so a resting palm that lifts with a 2-finger scroll still reads as 2, never 3), and a **tap counts all non-palm fingers** regardless of a small individual drift — so a 3-finger tap reliably reads as 3 → one clean mute. All palm/scroll/swipe-rejection tests still pass; added a sweep test asserting a tap with one finger drifting 0.04/0.08/0.15/0.30 stays a 3-finger tap.

## [0.85.4] — 2026-07-18

### Fixed

- **3-finger tap mute — removed the debounce that was eating real taps; fixed the actual leak.** Contact-level logging finally showed the truth: each physical 3-finger tap is a single clean `0→3→0` cycle producing **exactly one** recognised `Tap` — the recogniser was never double-emitting for one tap. The "1.2 s double" I chased was **separate deliberate taps** ~1.2–1.9 s apart (each correctly toggling), and my growing action-layer *debounce* (0.85.2/0.85.3) had become the real bug: a legitimate quick re-tap (a clean tap 1.18 s after the previous) was **swallowed**, so a fast mute→unmute lost its second tap. Removed the action debounce entirely — it can't tell a bounce from an intentional quick re-tap. A genuine same-tap contact bounce is still collapsed at the recogniser by its emit refractory, widened to **600 ms** (safely between a few-frame bounce and the ~1.1 s+ spacing of deliberate taps). Separately fixed the genuine multi-toggle path: `stop()` now **joins the capture thread** so a sleep/wake rebuild can't leave a stale, delayed capture callback replaying the same tap through the shared recogniser a second later. Diagnostic INFO logging trimmed back to a single low-volume "gesture dispatch" line.

## [0.85.3] — 2026-07-18

### Fixed

- **3-finger tap mute — widened the debounce to the field-observed gap.** With INFO logging on the mute dispatch, the double toggle showed up **~1.2 s apart** (11:31:10.151 → 11:31:11.417), so the 0.85.2 debounce window (500 ms) was simply too short and both toggles passed. This is a recogniser *re-emit* (two `active → 0` transitions for one physical tap), not a quick lift-flicker. Widened `MUTE_DEBOUNCE_MS` to **1500 ms** and made the guard an atomic swap (race-proof against a duplicate arriving on a second thread). Added INFO logging of the raw contact-count stream + each recognised event (with the monotonic timestamp) so the underlying re-emit can be pinned and fixed at the recogniser level next (after which the window can shrink again).

## [0.85.2] — 2026-07-18

### Fixed

- **3-finger tap STILL toggled mute twice** (the v0.85.1 fix wasn't enough). The v0.85.1 refractory lived inside the palm-aware recogniser, but the duplicate `Tap` reaches the mute action through a path that guard can't see — a slow lift whose second tap lands just outside the recogniser's window, and/or a *leaked* second touch-capture callback after a sleep/wake rebuild (visible in the logs as a "starting capture" with no preceding "run loop exited"). Added a **source-agnostic debounce at the dispatch layer** (`perform`, `MUTE_DEBOUNCE_MS` = 500 ms): one physical tap toggles mute at most once per window no matter how many `Tap` events arrive or from which capture callback. Volume swipes are never debounced. The mute dispatch now also logs at INFO (`gesture: mute toggle` / `… debounced`) so any residual case is diagnosable from the log.

## [0.85.1] — 2026-07-18

### Fixed

- **3-finger tap (mute) toggled twice.** A single physical 3-finger tap could toggle system mute *twice* — the music unmuted and then instantly re-muted. On a slow/flickering lift, the trackpad's touch contacts cross the touch threshold more than once (touching → leaving → touching → gone within a few frames), so the palm-aware recogniser saw two `active → 0` transitions and emitted two `Tap` events. It now applies a Tap-only emit refractory (`TAP_EMIT_GAP_MS`, 400 ms) — the same guard the tip-tap recogniser already had — so a flickering lift toggles mute exactly once; volume swipes are unaffected (they're never rate-limited). Two regression tests cover the flicker (one emit) and two genuine taps far apart (both emit).

## [0.85.0] — 2026-07-18

### Added

- **`figlet` — ASCII-art banners in the search bar** (aliases `banner`, `ascii`). Type text and the selected font's banner renders **live** in the preview (monospace); the left list becomes a **font gallery** where every row previews *your* text in that font. **↑/↓** browse fonts (the big preview updates live), **`@name`** fuzzy-filters the hundreds of bundled fonts, **Tab** fills the selected font as `@font` to keep tweaking, and **Enter copies** the selected font's full banner — exactly the rendered monospace text, newlines and all — then pastes it where you were. Option **chips** (align · width · trailing-trim · comment-wrap `//`/`#`/`/* */`/`<!-- -->` · box border) apply without re-typing and combine (box first, then comment) for banner headers straight in source. Unrenderable characters are **reported** ("N characters not available"), never silently dropped; German umlauts render. `figlet Hi @slant` jumps straight to a font; `--width` wraps on word boundaries (each wrapped row stays a full, smushing-intact render). Settings → Figlet persists the default font/width/alignment/comment/trim/box, pinned fonts, and save-to-history. Full reference: [docs/figlet.md](docs/figlet.md).

### Notes

- **ADR — crate + full font bundle, compressed & lazy.** Rendering is the pure-Rust **`figlet-rs`** crate (MIT; parses fonts from in-memory strings, respects each font's smushing/kerning). The full **~550-font** set is vendored from **pyfiglet** (MIT) and embedded **gzip-compressed** (build.rs), inflated **lazily on first use** and `Arc`-cached — so the binary carries **~2.3 MB** (not the 5.7 MB raw) and nothing decompresses at startup. Per-font attribution + the redistribution posture are harvested into [THIRDPARTY-FONTS](THIRDPARTY-FONTS); a header-hostile-clause scan excludes non-redistributable fonts (0 found). Latin-1 fonts are transcoded to UTF-8 and a malformed code-tag tail (which figlet-rs's strict parser rejects on ~11 fonts incl. `standard`) is dropped at vendor time — the required 95 ASCII + 7 German glyphs survive. Every one of the 550 fonts is asserted to inflate+parse+render in tests.
- **ADR — `RenderEngine` trait for future ASCII styles.** The engine sits behind a small `RenderEngine` trait (render + font enumeration); FIGlet is the first implementation. A future `boxes`/`cowsay`-style engine plugs in behind the same trait — reachable via a reserved `@engine` selector — without touching the parser, gallery, or the (pure, unit-tested) layout/dev-extras pipeline. A `DummyEngine` test proves the extension point needs no parser/UI change.
- **Binary size.** Measured **+3.7 MB** on the release binary (48.56 → 52.29 MB): the compressed 550-font bundle is 2.3 MB, the rest is figlet-rs + flate2 + a transitive `zip` crate + the generated blob table. New minor because it's a substantial user-facing feature; no breaking changes.

## [0.84.273] — 2026-07-18

### Added

- **Inline help for every search-bar command (`?`).** Append **`?`** to any command (`kill?`, `faker ?`) or type a prefix (`sni?` → snitch) to render full, structured usage in the preview pane — synopsis, every argument and flag explained in plain English, ≥3 worked examples, tips, caveats, aliases, related commands, and a docs pointer. **`?`** on its own opens a browsable command index grouped by category; clicking a command (or a related-command chip) drills straight in without leaving the search. A selected command row shows a small **`? help`** cap so the affordance is discoverable. The trigger is deliberately narrow — a lone `?` after a bare command token — so a literal `?` inside a quoted template (`faker tpl "warum? {name}"`), a glob (`a?b`), a URL (`…?id=1`) or after an argument (`bruno hallo?`) never triggers it.

### Notes

- **ADR — one declarative registry is the source of truth.** Every command's help lives in a single `CommandDoc` (`core/frontend/src/lib/commandDocs.ts`). The same registry **generates** the README command matrix in both languages (`scripts/gen-docs.mjs`, injected between `<!-- COMMANDS:START/END -->` markers; English `tagline`, German `tagline_de`) and drives the Features tab, so the docs, the app catalogue and the inline help can never drift. A `gen-docs --check` gate in `scripts/check.sh` fails CI on drift or a missing `see_also` file, and a completeness test asserts every non-hidden command has a doc with ≥3 examples and a tip/caveat — a new command without help is a red build, not a TODO. No new runtime dependency (the generator transpiles the zero-import registry with the bundled esbuild); binary size unchanged.

## [0.84.272] — 2026-07-18

### Added

- **`sec` — wordlist existence check + curated autocomplete.** The Settings → Security default-wordlist field now autocompletes against common Kali/SecLists paths and shows a live **✓ found / ✗ not found** indicator; the builder preview warns when a command's wordlist isn't present on this machine. **John `--format`** offers the verified format names as a reference in the preview, filtered by your Core/Jumbo line (Core hides the Jumbo-only formats). All read-only (`sec_path_exists`) — no traversal, no network.

## [0.84.271] — 2026-07-18

### Added

- **`sec` — guided pentest-command builders.** Assemble syntactically correct command lines for **nmap · sqlmap · feroxbuster · John the Ripper** from presets, with a plain-English cheat-sheet for every flag. `sec` lists the four tools; `nmap` (or `sec nmap`) lists its presets; `nmap service 192.0.2.5` builds `nmap -sV -sC 192.0.2.5` and explains each flag in the preview. **Enter** copies the command + pastes it (the surprise-free default — it never runs anything); **⌘/Ctrl+Enter** hands it off to your terminal (macOS iTerm2 → Terminal.app) with the command *inserted but not submitted* by default. Argument order is irrelevant, a bare tool keyword followed by prose (`nmap output parsen`) yields to history search, and **every user value is shell-quoted** so a target like `a; rm -rf /` can never break the command. Conservative presets first; sharp ones (nmap full-tcp, sqlmap dump, `-T5`, john incremental) always confirm before the hand-off. `sec john prepare` lists the `*2john` hash-extraction helpers. Settings → Security (scope note, default wordlist/output, timing/threads/rate, John Core/Jumbo line, terminal + auto-enter [off], save-to-history). Authorized targets only.

### Notes

- **ADR — terminal hand-off, not in-app execution.** Inspector Rust **never runs the pentest tools**: no `Command::new("nmap")`, no subprocess with output capture, no sockets, no network origin (grep-verified in the `sec` module). It builds text and, only on the explicit ⌘⏎, hands the command to your terminal via `osascript` — the tool then runs in your own shell, environment, logging and sudo, under your responsibility. This keeps the app a productivity/cheat-sheet tool (and keeps the "no network, no telemetry" product promise intact) rather than an attack automator that encapsulates the tools.
- **ADR — a tool is data, not code.** The registry (`sec/registry.rs`) is the single source of truth; each tool is one declarative `ToolSpec` (presets → ordered segments + fields + flag explanations + safety tags). Adding metasploit/hydra/nuclei later is one registry entry with no parser/builder/UI change — proven by **gobuster**, which is in the catalogue purely as a ~15-line entry. A consistency test enforces that every preset's fields are defined and every flag it uses is explained (no cheat-sheet gaps). Near-zero binary impact (data + reuse of the existing terminal machinery, no new dependencies).

## [0.84.270] — 2026-07-18

### Added

- **`faker` — realistic fake test data in the search bar.** Type `faker` for a catalogue of **70+ generators** (names, emails, addresses, phones, companies, finance, lorem, dates, numbers, UUID/ISBN/…, plus composite **person / user / address / company / order** records), each shown with a live sample. `faker person 50 --csv @de` puts 50 German person records as valid CSV on the clipboard in one Enter; other formats are `--json` / `--sql[=table]` / `--ts` / plain. Argument order is irrelevant (`faker 20 email @de --csv` == `faker email @de 20 --csv`), `1.000` is accepted for `1000`, ranges like `faker int 1..100` work, `--seed=42` is byte-reproducible, and **⌘/Ctrl+R rerolls**. The right pane previews the output with switchable format chips, the locale + seed, and a reroll button; an unknown generator offers a *did-you-mean* suggestion instead of firing. `fake` is an alias. Free-form templates: `faker tpl "{name} <{email}>" 10`.
- **`{faker:…}` snippet placeholders.** Fake values now expand at paste time inside snippet bodies alongside `{date}` / `{clipboard}` / `{cursor}`: `Hallo {faker:first_name}, Kennung {faker:uuid}`. `#label` binds a value so the same person's name repeats in greeting + signature; each expansion is freshly seeded; unknown generators stay literal. Works in every expansion path including the direct hotkey → snippet slots.
- **Settings → Faker.** Default locale (only the 14 locales fake actually ships), default count, default format, pinned generators, and a *save results to history* toggle — persisted and applied without a restart.

### Notes

- **ADR — honest locale fallback.** `fake` inherits unspecified data from English via trait defaults, so *every* generator compiles for *every* locale but silently returns English where a locale has no data (verified: German localises names + addresses but **not** phone or company names). Rather than present English data as if it were localised, the registry records each generator's *real* locale support (derived from the fake-rs source, not guessed) and an unsupported request **falls back to EN visibly** — an amber chip in the catalogue row and preview. Default locale is DE_DE.
- **Binary size.** `fake` requires rand 0.10 while the rest of the workspace is on rand 0.8; rather than migrate the whole crypto/backup RNG stack, rand 0.10 is pulled in isolated (as `rand010`, scoped to the faker module). With the deunicode transliteration table + locale data this adds **~3.6 MiB** to the release binary (47.4 → 51.1 MB).

## [0.84.269] — 2026-07-18

### Fixed

- **Volume no longer stalls partway when changing it by gesture / Shift+↑↓.** With boom active the system output is the virtual "boom Audio" device, which reads a *set* volume back with jitter (set 85 → reads 84, and up to ~6 off on its 16-step grid). The v0.84.268 grid-snapping computed the next 5 %-step from that noisy read-back, so it kept landing on the *same* value — the volume got stuck (80 → 85 → 85 → 85), the swipe looked like it did nothing and the on-screen level froze. Stepping is now anchored to the exact value we last commanded (tracked in-process), so it always advances cleanly (80 → 85 → 90 → 95 → 100); a genuine external change (menu-bar slider, hardware keys) beyond a tolerance still resyncs to the device. Affects the touchpad-gesture and popup Shift+↑/↓ paths; the sound-panel slider was already immune (it snaps from its own state).

## [0.84.268] — 2026-07-17

### Fixed

- **Volume steps are a consistent 5 % now.** Every relative volume change — 3-finger gesture swipe, Shift+↑/↓ in the popup, the sound panel's ←/→ — snaps to the **next multiple of the step** instead of blindly adding to whatever the current value is: 81 % steps to 85, then 90, 85, 80 … The gesture default step also changes from the odd 6 to **5** (a one-shot migration resets installs that still carry the old default; a deliberately customised step is left alone). Note: the hardware volume *keys* still step in macOS's own 1/16 (6.25 %) — that's OS behaviour.
- **Music is audible below 50 % again (boom).** While boom is active, the playback bridge's perceptual volume taper was `scalar²` — 50 % = −12 dB, 25 % = −24 dB, which on quiet speakers (HDMI monitors) pushed the whole lower half of the slider below audibility. The taper is now `scalar^1.5` (50 % ≈ −9 dB, 25 % ≈ −18 dB, 10 % ≈ −30 dB): the usable range reaches back down the slider while the bottom still fades toward silence.

## [0.84.267] — 2026-07-15

### Added

- **Snippet versioning (protocol-compatible with cue).** Every snippet now carries a version number, shown as a `vN` badge on the Snippets tab, in the editor, and in the search preview. It starts at 1 and bumps only when the *content* changes (abbreviation, title or body) — assigning or renaming a group never touches it, and a save that changed nothing doesn't bump. The number travels through the backup file and merges with cue's exact `max()` rule, so a snippet's version survives a cue ⇄ Inspector Rust round-trip and re-importing the same file changes nothing. Existing snippets migrate to v1 automatically.

## [0.84.266] — 2026-07-15

### Changed

- **Tip-tap tab switching now uses two resting fingers + a third tap.** Rest **two** fingers on the trackpad and tap a **third** to their right (next tab) or left (previous tab) — BetterTouchTool's "TipTap 2 finger fix". The old one-finger version (rest one, tap a second) kept misfiring during thumb-anchored cursor use no matter how the height guards were tuned; two resting fingers is a deliberate posture that doesn't occur by accident, so that whole class of false positives is gone (and the thumb-zone special-case with it).

### Fixed

- **One tip-tap no longer jumps two tabs.** The deferred lift-confirmation is rebuilt around the new posture: a mid-hold contact flicker (the tapping finger's contact vanishing for a frame then returning — a common trackpad-driver glitch) is recognised as a flicker, not a second tap, so a single tap fires exactly once.

## [0.84.265] — 2026-07-14

### Added

- **Edit a snippet straight from the search results.** Type an abbreviation (`aisetup`), and the preview now has an **✏️ Edit** button — or press **Cmd/Ctrl+E** — which turns the preview into the full editor (abbreviation, title, group, body), exactly the one from the Snippets tab. Save with **Cmd/Ctrl+Enter**: the editor closes, your search is still there, and Enter pastes the edited version immediately. No tab switch, no retyping the query.

## [0.84.264] — 2026-07-12

### Added

- **Developer cleanup (macOS).** `clean` now finds what actually eats a developer Mac's disk: **stale `node_modules` and Cargo `target/` dirs** of projects you haven't touched in months (dev roots + threshold configurable in Settings → Cleaning; an artifact is only ever listed when its `package.json` / `Cargo.toml` sits right next to it), **JetBrains leftovers** of uninstalled or superseded IDE versions (the newest version is always kept), **Xcode archives** (opt-in, with a warning — they hold the dSYMs), and three tool-driven categories alongside Docker: `brew cleanup`, `pnpm store prune` and `xcrun simctl delete unavailable` (only if the tool is installed, previewed via its dry-run, never with sudo).
- **The clean picker shows folders, not categories.** The dry-run scan now renders as one row per **directory** with its aggregated size, largest first, grouped under category headers — each individually tickable (Space on a header toggles the whole group). The file-granular plan stays in the backend, so a 100k-file cache scan no longer travels through the webview and back. Deletion is still strictly file-by-file with the full allowlist re-validation, so nothing that appeared *after* the scan can be swept up.

## [0.84.263] — 2026-07-12

### Added

- **Export your snippets, drop them back in.** The Snippets tab gained an **export** button (all snippets + their groups → one JSON file) and a **drag-and-drop import**: drop a JSON file anywhere on the tab and it's imported, with a "Drop to import" overlay while you drag. The importer is format-agnostic — a snippet file, an exported snippets file, or a *full* app backup (from which it imports **only** the snippets + groups, never history/notes/2FA/settings). Together with the ungroup sentinel below, this makes snippets round-trip losslessly through an external editor.

## [0.84.262] — 2026-07-12

### Added

- **Snippet groups can be edited by an external tool, losslessly.** The backup import now understands a third grouping state: `"category": ""` on a snippet means *explicitly ungrouped*, while `null`/absent keeps its existing group (unchanged — a group-less re-import must never wipe your grouping). Internally `upsert_by_abbreviation` takes a three-valued `CategoryAssign { Keep, Clear, Set(id) }` instead of an `Option<i64>`. Export still writes `null` for an ungrouped snippet, so this is import-only — but it lets an external snippet editor express every grouping change (including "take this out of its group") through a plain backup file.

### Fixed

- **README badges were silently stale.** `scripts/update-badges.mjs` bailed with "Could not parse vitest output" because vitest colourises even when its output is a pipe, and the escape codes sit between the words the summary regex matches. Runner output is now ANSI-stripped before parsing.

## [0.84.261] — 2026-07-12

### Fixed

- **2FA export: issuer-only accounts round-trip exactly.** An entry with an issuer but no account name (e.g. a bare "GitHub") exported to a colon-less `otpauth://` label, which any authenticator re-reads as the *account* per the otpauth convention — so re-importing your own export drifted the empty account to the issuer name (`GitHub` → account "GitHub"). The export now emits a `Issuer:` label (trailing colon) so it splits back to issuer + empty account cleanly. Found by a new round-trip test added during the test-suite hardening.

## [0.84.260] — 2026-07-12

### Changed

- **Test-suite hardening.** +116 unit tests across both stacks — Rust 696 → 724 (crypto encrypt-at-rest edges, TOTP import/export batches, snitch IP/parser boundaries, Hue state/parse edges, stats-history downsampling + DB round-trip) and frontend 819 → 907 (world-map mask, relative-time formatting, Space Invaders game logic, text transforms, and targeted branch coverage for calc/convert/colors/bpm/bruno/pwgen/calendar/uptime/smart-actions/stats-chart). Frontend `src/lib` statement coverage 76.2 % → 78.8 % (branch 92.4 % → 95.4 %); Rust region coverage 53.3 % → 54.2 %.
- **Self-updating README badges.** `pnpm update-badges` (`scripts/update-badges.mjs`, also a `posttest` hook) recomputes the lines-of-code and unit-test headline badges in `README.md` + `README.de.md` from the real sources — LOC counted from the workspace source (test modules, `*.test.ts` and generated files excluded), test counts parsed from actual `cargo test` / vitest runs (aborts if a suite is red). Idempotent; the previously hand-maintained numbers had drifted.

## [0.84.259] — 2026-07-12

### Added

- **Snippet groups.** Organise your snippets into groups. The Snippets tab now has a group-filter chip row (**All** / each group / **Ungrouped**), a **Group** picker in the editor (with an inline "＋ New group…"), and a **Manage groups** panel behind the folder button — create, click-to-rename, reorder with ↑/↓, and delete (deleting a group keeps its snippets — they just become *Ungrouped*, never deleted). The bundled content ships pre-grouped into **AI Prompts** (the 27 AI-prompt templates) and **Colors** (the 255 Material colours); existing installs get this grouping automatically on the next launch (your own manual grouping is respected). Groups are carried in **both** the snippets-only export and the full-settings backup (by name, so they survive moving between machines) — no backup-format change, older backups still import.

## [0.84.258] — 2026-07-12

### Fixed

- **YouTube downloads: clearer guidance when they fail.** When a YouTube download fails with "content isn't available", "requested format is not available", a signature-extraction error, or a rate-limit — almost always because the installed **yt-dlp is out of date** (YouTube changes frequently), or a temporary rate-limit — the error now says so and tells you to update yt-dlp (`brew upgrade yt-dlp` / `yt-dlp -U`) or wait a few minutes, instead of showing the raw technical message. (If your downloads just started failing: updating yt-dlp is the fix.)

## [0.84.257] — 2026-07-12

### Fixed

- **Tip-tap tab switching no longer jumps two tabs.** One two-finger tip-tap (rest a finger, tap a second) sometimes switched to the tab *after* the next one — the tap finger's touch contact can flicker away for a single frame mid-tap, and the old recogniser counted that flicker plus the real lift as two taps. The recogniser now waits one frame to confirm the finger really lifted (a flicker that returns is ignored), so one tip-tap fires exactly once.

## [0.84.256] — 2026-07-12

### Fixed

- **Disco no longer pauses your music when it starts either.** Like the BPM detector and Shazam, the disco light-sync now captures the microphone **natively** (streamed from Rust) instead of through the web view, so turning it on no longer briefly cuts out whatever's playing. BPM and disco share one native capture (ref-counted), so running both at once works and neither stops the other's audio.

## [0.84.255] — 2026-07-12

### Fixed

- **The BPM detector no longer pauses your music when it starts.** Like Shazam, the BPM detector now captures the microphone **natively** (streamed from Rust) instead of opening it through the web view — so starting it no longer makes macOS reconfigure the shared audio device and briefly cut out whatever's playing. The tempo detection and visualizer are byte-for-byte the same graph as before (only the audio source changed), so detection quality is unchanged.

## [0.84.254] — 2026-07-12

### Fixed

- **Song recognition no longer interrupts your music at all.** `shazam` now records the microphone **natively** (in Rust) instead of through the web view. Opening the mic through the web view forced macOS to reconfigure the shared audio device on every recording — which briefly cut out whatever was playing; recording the input device directly leaves playback completely untouched. (The v0.84.253 shared-session change reduced the glitch but couldn't remove it, because the web view's mic-open itself was the trigger.) The listening animation, progress and results are unchanged.

## [0.84.253] — 2026-07-12

### Fixed

- **Recording with the mic no longer stutters other apps' audio.** Every microphone feature — song recognition (`shazam`), the BPM detector, and the disco light-sync — now shares one persistent audio session instead of spinning up a fresh one each time. Opening a fresh session made macOS reconfigure the shared audio device (sample rate / buffer) on every mic-open, which glitched whatever else was playing; `shazam` was the worst case (a brand-new low-latency context per recording). They all now reuse the single warmed-up session, so starting the mic is one brief, mild event rather than a full device reconfiguration — and the recording/detection quality is unchanged.

## [0.84.252] — 2026-07-12

### Added

- **`shazam history` command.** Opens the Shazam panel straight into your recognized-songs history (without starting the mic). Typing `shazam` now shows both options — *Identify song* and *shazam history* — as selectable rows, so the history is one keystroke away.

## [0.84.251] — 2026-07-11

### Added

- **Shazam: local history + open in Spotify / YouTube.** Every recognized song is now saved to a local history you can browse with the new **Listen ⇄ History** toggle — cover, title, artist and when you heard it, each with one-tap links. And beyond the Shazam link, the result (and every history entry) can now **open the song directly in Spotify or YouTube**. History is stored locally on your machine; re-listening to the same song doesn't create duplicates, and you can delete single entries or clear it all.

## [0.84.250] — 2026-07-11

### Added

- **`shazam` — identify the song that's playing.** Type `shazam`, press Enter, and it records ~10 seconds from the microphone, fingerprints it, and tells you the track: cover art, title, artist, album, genre, year, and a link to open it in Shazam (plus copy-title and listen-again). It's the full Shazam recognition pipeline built natively into the app — the audio-fingerprint algorithm runs in Rust (no file, no Python, no ffmpeg), verified bit-for-bit against the reference implementation and end-to-end against the real Shazam service. Needs microphone access.

## [0.84.249] — 2026-07-11

### Changed

- **The `snitch map` is now fully zoomable and pannable.** Scroll to zoom toward the cursor, drag to pan, double-click to zoom in, or use the on-map +/−/reset buttons and the keyboard (+/−, arrows, 0). Zoom and pan glide smoothly; the map stays crisp at every level (land dots scale with the zoom, off-screen detail is skipped so it never stutters), city names appear as you zoom in, and hovering a server shows an info-box with its location, provider, app and live throughput right on the map.

## [0.84.248] — 2026-07-11

### Changed

- **The `snitch map` connections view is prettier and shows live activity.** Connections that are **actively transferring data right now** light up emerald with a curved arc from your location and animated packets flowing along it, so you can see at a glance where data is going this second (per-process throughput sampled via `nettop`; idle servers stay as calm dim dots). A "home" marker at your own geolocated location anchors the arcs, and the server list sorts active connections first with their live throughput. **Both `snitch` views are now discoverable:** typing `snitch` shows two rows — the app blocker and **`snitch map`** — so you no longer need to know the `map` keyword; pick either and press Enter.

## [0.84.247] — 2026-07-11

### Fixed

- **Preview-panel commands open reliably from a partial suggestion — consistently.** Pressing Enter on a fuzzy suggestion (e.g. `snitch` or `clean` while the field still read `sni`/`clea`) opened the panel and immediately closed it again: the panel stays open only while the query still parses to its command, and those two never canonicalised the typed query the way the other inline panels (brightness/sound/hue/stats/boom/uptime/calendar) already did. That per-command step is now done **once, centrally**, for the whole panel-command family — so every one of them behaves identically (Enter from a partial suggestion opens and stays open) and a future panel command can't reintroduce the bug.

## [0.84.246] — 2026-07-11

### Added

- **`snitch` — a network monitor with best-effort per-app blocking (macOS).** `snitch` lists every app with live network connections and lets you toggle an app's internet access off; **`snitch map`** plots your live outbound connections on a world map, each dot a server located by country/city/ISP. The world basemap is fully offline (a dotted land map baked into the app); only the server coordinates are looked up online (public IPs only — LAN/loopback addresses are never sent out). **Honesty note:** a *real* per-app firewall like Little Snitch needs a macOS system extension with an Apple entitlement a self-signed app can't have, so blocking here is **best-effort** — a background watcher pushes a blocked app's server IPs into the pf firewall (one admin prompt the first time; the first packets of a brand-new connection can slip through, and blocking a shared server affects every app using it). It's a monitor + speed-bump, clearly labelled as such, not a hard firewall. Turning blocking off restores your firewall exactly as it was.

## [0.84.245] — 2026-07-11

### Fixed

- **3-finger tap reliably toggles mute again.** The palm-rejection rework (v0.84.233) judged taps **per finger** — each contact had to sit individually inside the 10–250 ms tap window. But real 3-finger taps land and lift staggered: one finger is easily down for only a single frame (too short) or lingers past 250 ms (too long), so the gesture kept counting as a **2-finger** tap and the 3-finger mute silently never fired. Taps are now judged over the **all-fingers-down overlap window** (the same phase the pre-palm-rejection recogniser measured), so staggered landings/lifts count all three fingers; a held chord still can't fake a tap, and all palm-rejection guards stay intact. Two regression tests pin the staggered-tap and held-chord cases.

## [0.84.244] — 2026-07-11

### Added

- **`clean` covers the developer-tool space hogs.** New **Editor caches** category (Standard, on): VS Code / Cursor / VSCodium keep their index/GPU/renderer caches under the app-data dir — invisible to the broad cache sweep until now; settings, extensions and state are never touched (their logs join the logs category). **Docker build cache** as a command-based category: sized via `docker system df`, freed via `docker builder prune -f` — the only safe way to reclaim Docker space (its images/volumes live inside one VM disk file; file-level deletion would destroy them); contributes nothing when Docker isn't running, and starts **unchecked** in the picker (rebuilds get slower until the cache re-fills). **Xcode** additionally sweeps `iOS DeviceSupport` (per-iOS-version debug symbols, re-extracted on the next device connect — routinely 5–20 GB of stale versions) + test/playground device dirs. **Dev caches** grow by Maven (`~/.m2/repository`), Gradle daemon logs + wrapper distributions, rustup downloads, the Android build cache and (Windows) NuGet. Go's module cache is deliberately excluded (read-only tree, needs `go clean -modcache`), as is `%LOCALAPPDATA%\Microsoft\VisualStudio` (its instance dirs mix caches with window layouts).

### Changed

- **Scanning is much faster.** The directory walk no longer canonicalises two paths per directory (symlinked dirs were already skipped via lstat; the canonicalise+containment security gate stays at execute time, where every single deletion is re-validated) — the scan is now a plain lstat walk, like `find`. The duplicate finder pre-filters same-size candidates with a cheap **64-KiB prefix hash** and only full-hashes prefix collisions — on a Downloads folder full of large same-size media this avoids reading gigabytes.

## [0.84.243] — 2026-07-11

### Added

- **`clean` finds more: duplicates, old installers, system logs.** Three additions to the picker: **Duplicate files in Downloads** — a content-hash finder (files grouped by size, then SHA-256, so only true byte-identical copies match) that always keeps the **oldest** copy and offers the rest; **Old installers in Downloads** (`dmg` / `pkg` / `iso` / `xip` / `msi` / `AppImage`, respecting the age filter — re-downloadable by definition); and the application-logs category now also sweeps `/Library/Logs` (root-owned files in there simply skip, never aborting). Because these touch files in your Downloads folder, they appear in the picker **pre-deselected** — deleting them is always an explicit tick. Categories can now carry an extension filter (pure, tested), and the duplicate finder is unit-tested (keeps-oldest, ignores unique/zero-byte files, never double-claims a file another category already listed).

## [0.84.242] — 2026-07-11

### Added

- **`clean` now lets you choose what gets deleted.** Enter on the `clean` command opens an interactive picker in the preview column instead of the old all-or-nothing confirm dialog: every scanned category is a checkbox row with its size and file count, the selected row previews its three largest files, and a live footer shows exactly how many files / how much space the current selection frees. Keyboard-first — ↑/↓ select, Space toggles, A toggles all, Enter twice (arm → confirm) deletes, Esc cancels; everything is also clickable. Only the checked categories are deleted (the backend still re-validates every single path against the allowlist).

### Fixed

- **Destructive commands could fire without their confirmation dialog.** `window.confirm` is unreliable in the Tauri webview — field-verified: triggering `clean` deleted immediately because its confirm **auto-passed without ever rendering a dialog**. The same broken primitive guarded `kill`, `reboot`, `shutdown`, Notes "delete all" and Snippets "restore defaults". All destructive confirmations now go through a real **native dialog** (`confirmDialog` → the dialog plugin's `ask()`, rendered by Rust independent of the webview), fail **closed** on any error, and suppress the popup's hide-on-focus-loss while open. `clean` itself no longer needs a dialog at all (the picker's two-stage Enter is the consent step).

## [0.84.241] — 2026-07-11

### Changed

- **`clean` frees far more space.** The cleaner's allowlist grew from a handful of specific roots to real coverage: at **Standard** it now sweeps the **whole user cache directory** (`~/Library/Caches` on macOS, `~/.cache` on Linux — routinely the largest reclaimable tree on a machine: Homebrew, pip, go-build, Playwright, Electron apps, …), with the browser and own-app roots carved out via new **per-category exclusions** so no file is ever claimed (or counted) twice. New opt-in **Aggressive** categories: **Xcode build caches** (DerivedData + simulator caches) and **Trash** (only items older than the age filter); the developer-cache category additionally covers the unpacked Cargo sources + git checkouts (they dwarf the `.crate` cache), and application logs now include PM2. All safety guarantees are unchanged — hard-coded allowlist, dry-run + confirm, canonicalise/containment + symlink refusal, age filter, and the exclusions are re-checked at execute time per category. The scan and execute IPC are now async, so scanning a multi-gigabyte cache tree never blocks the UI. (Defaults stay conservative: the level remains *Safe* until you raise it in Settings → Cleaning.)

## [0.84.240] — 2026-07-10

### Fixed

- **boom no longer keeps the Mac awake — it now sleeps through silence.** With boom enabled, its always-running audio pipeline (capture + playback IOProcs, plus the webview's warm AudioContext) made coreaudiod hold `PreventUserIdleSystemSleep` assertions around the clock — the Mac could **never idle-sleep**, and a full night with the display off burned 94 % → 41 % battery. boom now has an **idle gate**: after 60 s of true silence it suspends both IOProcs (the sleep assertions are released, the Mac sleeps normally) — but only after verifying that **no other app** still has a running client on the boom device, so audio can never be lost; the wake listener is armed before that probe, and the moment any app starts playing, the bridge resumes within milliseconds (with its ring re-primed to the exact startup cushion, so latency never creeps). The webview's warm AudioContext is parked and woken alongside (it refuses to park while a mic is live, so a running BPM detector / disco keeps everything up), the launch pre-warm only runs when boom is enabled, and disabling boom now also parks the context. With boom on and music playing, nothing changes — including the field-verified BPM-start behaviour.

## [0.84.239] — 2026-07-09

### Fixed

- **Battery drain: the timesheet browser bridge no longer pins a full CPU core.** On macOS/BSD a socket accepted from a non-blocking listener **inherits O_NONBLOCK** (Linux clears it, which is why the pattern looked fine in code review). The bridge's listener is non-blocking for its accept loop — so every accepted extension connection had a non-blocking stream: the 500 ms read timeout never engaged, `ws.read()` returned `WouldBlock` instantly, and the per-connection loop spun at ~100 % CPU for as long as the browser extension stayed connected. Measured live before the fix: **~4.6 CPU-hours in one morning** (99.5 % CPU, pinned by `sample` — the `recvfrom`/EAGAIN hot loop dominated the trace). Fix: `set_nonblocking(false)` on the accepted stream so the read timeout actually blocks, plus a 10 ms belt-and-braces sleep in the `WouldBlock` arm so the loop can never run hot even if the flag reset fails. A regression test pins the blocking behaviour. Verified live: with the extension connected the app now averages **~0.9 % CPU** (was 100 %).

## [0.84.238] — 2026-07-09

### Fixed

- **BPM detector: starting it no longer makes the currently playing music stutter.** The shared "warm" AudioContext was created lazily on the *first* `bpm` start — its output-unit spin-up reconfigured the audio device exactly while music was playing, and with **boom** enabled that drained the bridge's ring buffer → audible dropouts. The context is now **pre-warmed ~2 s after app launch** (a harmless moment: the popup is created hidden), so `bpm` attaches the mic to an already-running context; boom's ring cushion was also doubled (30 → 60 ms) to absorb capture stalls during the webview's mic open. Field-verified result: the first mic-open per app run is one clean ~3 s system-wide mute (macOS initialising the capture session) instead of ring stutter, then playback resumes cleanly — and detection quality is excellent (plausibly *because* the analyzer calibrates its noise floor inside that quiet window; the start sequence is deliberately left as-is).

## [0.84.237] — 2026-07-09

### Added

- **Full-app backup: one export now covers everything, optionally password-encrypted.** Settings → Backup & restore was reworked: export always includes the whole app (history, snippets, notes, 2FA, settings — the old per-section tickboxes are gone) plus an opt-in **Timesheet data** checkbox; an **Encrypt with password** checkbox reveals password + repeat fields (show-toggle, match validation, an explicit no-recovery warning). Encryption is AES-256-GCM with an Argon2id-derived key (the envelope format that already existed in the backend). Import picks a file, auto-detects encryption, and shows an **inline unlock row** for encrypted files — a wrong password keeps the row so you can correct it without re-picking the file. The result banner shows all counts.
- **Timesheet in the backup (format v3, backward-compatible).** Sessions, events, Claude turns and category rules round-trip; encrypted columns (window titles/URLs) are decrypted at export and **re-encrypted with the target machine's key on import**, so backups are portable across installs. Import merges with id remapping + dedup (re-import creates no duplicates); an imported `active` session is forced closed so it can never fight the machine's live session. A timesheet-less export still claims **version 2**, so older app builds keep importing it.

## [0.84.236] — 2026-07-09

### Added

- **2FA overlay: type to filter.** With the `2fa`/`otp` overlay open, just start typing — printable keys anywhere on the List tab feed a fuzzy issuer/account filter (the same ranker as `otp <issuer>`). The top match is accent-ringed and **Enter copies its current code and hides the popup** (immediately pasteable). Esc is two-stage: first clears the filter, then exits. Drag-reorder is disabled while filtering (a partial list has no meaningful persistent order), and a hidden overlay can no longer resurrect on the next popup open.

## [0.84.235] — 2026-07-09

### Added

- **`2fa <issuer>` now autocompletes accounts, like `otp <issuer>`.** Typing `2fa hosti` surfaces the matching 2FA accounts as live-code rows — Enter copies the current token to the clipboard. Both keywords are now interchangeable: bare `2fa`/`otp` opens the manager overlay, either keyword + an issuer fragment fetches tokens directly.

## [0.84.234] — 2026-07-09

### Added

- **`calendar` (alias `cal`) — a month-view calendar in the preview column.** Research which weekday a date was: the calendar shows directly while you type; Enter hands the keyboard over — **←/→** month, **↑/↓** year, **PgUp/PgDn** month, **T**/Home jumps to today, Esc exits. Clicking a day gives a full-date readout plus the distance from today ("in 142 days"). An argument jumps the view live: `calendar märz 1990` · `cal 3.2024` · `cal 2024-03` · a bare year (German + English month names, either word order). Monday-start weeks with an ISO-week-number gutter; today gets an accent ring, neighbour-month days are dimmed; month changes play a directional slide (reduced-motion-guarded). Pure, unit-tested date math (12 tests).

## [0.84.233] — 2026-07-09

### Fixed

- **Touchpad gestures: palm rejection.** A hand heel resting on one side of the trackpad made a 2-finger scroll read as a 3-finger swipe (spurious volume changes) or a 2-finger tap as mute. The macOS gesture source now feeds a per-contact recogniser with three layered guards mirroring libinput/Karabiner-Elements: a **size** threshold (a large contact is stickily a palm), **rest** detection (a contact parked ≥ 600 ms doesn't count as an active finger — and doesn't block gestures from the *other* fingers, so a 3-finger swipe still fires while the palm stays down), and **per-finger movement at decision time** (only fingers that actually moved count as swipe fingers). Palm + 2-finger scroll no longer swallows the legitimate scroll, and a resting heel no longer poisons tip-taps. 8 new unit tests.

## [0.84.232] — 2026-07-09

### Fixed

- **boom: while off, the settings are hidden — and it's obvious whether boom is on.** With boom disabled the whole settings surface (preset, pre-amp, EQ, boost, effects, meters) is now hidden — the engine is stopped, so the controls would do nothing; only the toggle, driver status and an "audio passes through untouched" hint remain. The on/off control is a **state-first switch** (knob + colour + an explicit "Active"/"Off" word and a state-aware status line) — the old "On"-labelled pill read as an *action* button, so you couldn't tell whether boom was currently active.

## [0.84.230] — 2026-07-06

### Fixed

- **Screenshot editor: the full screenshot really shows now (actual root cause).** The canvas element only mounts after the image has loaded (`imgReady`) — but its backing-store size was assigned inside `img.onload`, where the canvas ref is still null and a silent guard skipped the assignment. The canvas therefore mounted at the browser default **300×150** and the editor painted only the screenshot's top-left 300×150 crop, upscaled and blurry. The backing store is now sized in the redraw effect (which runs after the canvas is in the DOM), guaranteed. Reproduced and verified against the real component in a browser with a mocked Tauri IPC layer (`core/frontend/dev-editor.html`, kept as a dev harness): Retina 3456×2234 and ultra-wide 7000×600 both display in full and sharp. The v0.84.229 fit-to-viewport fix remains (it was necessary, just not sufficient).

## [0.84.229] — 2026-07-06

### Fixed

- **Screenshot editor: the full screenshot is always visible again.** The canvas is backed by the shot's physical pixels and was clamped only by CSS (`max-w-full`), but its wrapper's width derives from the canvas itself — a circular constraint the browser ignores. A Retina screenshot therefore rendered at full physical width, overflowed the 900-pt editor window, and only a crop was visible behind (invisible) scrollbars. The canvas is now fitted deterministically into the viewport (ResizeObserver-driven, aspect kept, never scaled above true on-screen size), live through window resizes. Verified against Retina-fullscreen, ultra-wide and ultra-tall captures; annotation coordinates and full-resolution save are unaffected (mapping goes through the live bounding rect).

## [0.84.228] — 2026-07-05

### Performance

Seven wins from a systematic three-agent performance audit (each verified at the source):

- **Auxiliary windows no longer load the whole app bundle.** Every window component is now code-split (`React.lazy`): the entry chunk shrank from ~760 kB to ~218 kB shared + a 0.4–14 kB chunk per window — the ~1.6 s status toast, screenshot pins and the record stop bar no longer parse the games/BPM/stats/timesheet code. The popup's own chunk loads once at app start (hotkey-to-visible latency unaffected).
- **Startup no longer runs the crypto legacy-scan synchronously.** The pre-encryption migration (a per-row N+1 over entries/snippets/notes) blocked tray + hotkey readiness on every launch; it now runs on a worker and is skipped entirely (settings flag) once a pass completed cleanly.
- **Typing in the popup stopped re-lowercasing the whole clipboard history.** The substring filter lowercased every clip (up to 1000, often multi-KB) on every keystroke; now once per history change.
- **Window palette: drag updates dedupe on the cell, not the pixel** — the 160-cell SVG re-render + the preview IPC now run once per cell entered instead of ~100×/s; the pointer stream also targets only the palette webview (`emit_to`) instead of broadcasting to every window at 60 Hz.
- **Window snapping: no more per-mouse-move heap allocation** (the drag tap cloned the screen list on every dragged event).
- **Timesheet: 75 % fewer DB writes** (heartbeat every ~6 s instead of every 1.5 s tick; crash-recovery window widens accordingly) and **Linux: 1 process spawn per tick instead of 4** (chained xdotool call + `/proc/<pid>/comm`).

## [0.84.227] — 2026-07-05

### Changed

- **Window palette: the hex selection now moves with real Material 3 Expressive spring physics.** The motion curves are generated from the MD3 spring motion tokens (analytic mass-spring-damper step response baked into CSS keyframes — `springScaleCss`, pure + unit-tested), not bezier approximations. **Search phase (subtle):** the hovered cell springs up with a visible overshoot-wobble, and its direct neighbours lift softly with it — a magnetic field that follows the cursor across the comb. **Select phase (strong):** while the mouse button is held, every newly-captured cell ignites with a hard spring pop (0.82 → overshoot → settle) plus a glow flash, riding the existing anchor sweep — and the held selection keeps gently breathing (staggered, organic) until release. De-selection settles back instantly. Honours `prefers-reduced-motion`.

## [0.84.226] — 2026-07-04

### Fixed

Five bugs from a systematic multi-agent code audit, each verified at the source before fixing:

- **Backup restore no longer duplicates all 2FA/TOTP accounts.** The restore path claimed to upsert but relied on catching a UNIQUE-constraint error the table can't produce — every restore into a non-empty DB duplicated every TOTP entry (twice per re-restore). Restore now dedupes by (issuer, account, secret), the same key the regular 2FA import uses.
- **Timesheet retention can no longer delete the live, in-progress tracking interval.** With `track.retention_days` set, the hourly prune deleted purely by start time — a long-open span (e.g. an idle weekend) could age past the cutoff while still being written to, silently stopping all further time recording until the next focus change. The live event is now excluded (new regression test).
- **2FA list: dragging an entry downward no longer overshoots by one position.** The insertion index wasn't adjusted for the removed row, so every downward drag landed (and persisted) one slot too far.
- **A rejected direct-hotkey-slot change no longer kills all existing slots.** Validation used to run *after* every working slot had already been unregistered — a collision error left all direct snippet hotkeys dead until the next successful save or restart. Validation is now side-effect-free, and a partial OS-registration failure rolls back cleanly instead of leaking shortcuts.
- **Popup/clipboard-history hotkey changes can no longer leave the hotkey dead.** If the OS-level registration of the new shortcut failed (e.g. it's owned by another app — invisible to our own collision set), the old binding was already gone. The previous binding is now restored on failure.

## [0.84.225] — 2026-07-04

### Fixed

- **Windows: the popup no longer opens and instantly closes again after prolonged use (the chronic `Ctrl+Space` flash bug).** Root cause chain finally identified: once the OS foreground lock engages, `SetForegroundWindow` from the tray process is refused; the previous `SPI_SETFOREGROUNDLOCKTIMEOUT` workaround was circular (that call itself requires foreground permission — it silently no-oped exactly when needed), and `AttachThreadInput` often activated the popup for a moment before Windows snapped foreground back — the settle-confirm then saw a foreign foreground and hid the popup ~250 ms after it appeared. Two-layer fix: (1) `force_foreground` now uses the proven launcher technique (PowerToys Run / Flow Launcher) — a benign synthetic ALT tap via `SendInput` makes our process the last-input receiver, a documented condition under which `SetForegroundWindow` is honoured; (2) the settle logic can no longer close a popup summoned < 2 s ago — on a snap-back it retries activation once and otherwise leaves the popup visible (unfocused) instead of hiding it. (Windows runtime-unverified; FFI compile-validated, decision logic exhaustively unit-tested.)

## [0.84.224] — 2026-07-04

### Fixed

- **Touchpad gestures survive sleep/wake.** The private MultitouchSupport capture goes stale across system sleep — after waking, gestures were recognised erratically or not at all until an app restart (the "gestures stopped working" report). A wake watchdog now detects sleep (monotonic vs. wall clock drift, no AppKit observer needed) and transparently rebuilds the touch capture. Also fixed a latent race where a stop/start overlap could leave the capture running without an action sink (gestures recognised but nothing dispatched).

## [0.84.223] — 2026-07-03

### Changed

- **Window palette: the drag selection itself now animates.** The selection fill genuinely crossfades (the old solid-colour → gradient `fill` swap couldn't interpolate and snapped), and the light-up **sweeps outward from the drag anchor** — each cell ignites with a small delay proportional to its distance from where the drag started, so pulling a region open reads as a wave. Shrinking the selection un-lights immediately (never laggy). Honours `prefers-reduced-motion`.

## [0.84.222] — 2026-07-03

### Changed

- **Window palette: hex cells now light up with a subtle animation.** Selecting cells (drag) springs each newly-lit hexagon up a touch (overshoot easing) and fades in a soft accent halo; the magnetic hover cell gets the same gentle glow. Honours `prefers-reduced-motion`.

## [0.84.221] — 2026-07-03

### Fixed

- **Hotkey collision checks now validate against the *live* bindings.** The popup, clipboard-history and direct-snippet-slot validators still compared against a hard-coded list of the *default* action hotkeys — so a default you had re-bound away (e.g. OCR moved off `Ctrl+Shift+O`) stayed falsely blocked, while a custom action binding could be silently double-bound (two handlers on one shortcut). All validators now share one live collision set (`live_bindings`, with self-exclusion per owner), with the actual conflicting binding named in the error.

## [0.84.220] — 2026-07-03

### Added

- **`boom` audio enhancement on Windows (via Equalizer APO; runtime-unverified).** The `boom` command now surfaces on Windows too: instead of a virtual driver (kernel-mode + WHQL-signed on Windows — not shippable ad-hoc), boom renders its config — pre-amp, 10-band EQ, presets, volume boost, Bass/Clarity/Fidelity shelves and the Ambience stereo-widen — into an Equalizer APO include file that EqAPO hot-reloads. `controlled_boost` reserves clipping headroom in the preamp (EqAPO has no limiter). The panel shows a "Get Equalizer APO" card when the backend is missing; Night (compressor) and the live level meters are macOS-only.

## [0.84.219] — 2026-07-03

### Fixed

- **Window palette: hover now works regardless of window focus.** WKWebView's own hover tracking only fires while the palette window is *key* — which a non-activating floating panel often never becomes (observed to depend on launch context: worked when the app was started from a terminal, dead when started via LaunchServices). The palette's mouse-move tap now forwards the cursor position (palette-local points) to the webview via a `window-palette-pointer` event; the webview hit-tests the preset row + hex grid from those coordinates, so preset previews and the magnetic hex hover work deterministically. Native pointer events remain as a fast path.

## [0.84.218] — 2026-07-02

### Fixed

- **Window palette: preset previews now show and switch reliably while hovering.** Root cause: the on-screen preview overlay was shown via Tauri `show()` = `makeKeyAndOrderFront` — every preview made the passive outline the *key window*, stealing key status from the palette and killing its hover tracking (previews froze after the first, then flapped hidden). The overlay is now ordered front via `orderFrontRegardless` (never takes key; also stops drag-snap previews stealing key from the dragged app), and moving between adjacent presets no longer blinks the preview (debounced hide).

## [0.84.217] — 2026-07-02

### Fixed

- **Window palette: palette window stacks above its own preview overlay** (NSWindow level floating+1) — at equal level the preview tinted the palette.

## [0.84.144] — 2026-06-27

### Added

- **`boom` phase 1b — live audio engine (experimental, macOS).** Enabling boom now routes system audio through the DSP engine via a Core-Audio process tap + private aggregate device + realtime IOProc (driverless). **Safe-first:** the tap is created UNMUTED for now, so it can never silence the Mac — while verifying youll hear the original plus the processed render (doubled); once confirmed it flips to muted (only the enhanced signal). Disabling boom tears the engine down. Still experimental: app-exit teardown, the permission UX, the all-zero-stream watchdog and sample-rate/output-change rebuild are next.

## [0.84.143] — 2026-06-27

### Added

- **`boom` — audio enhancement (macOS, phase 1a: DSP engine + controller).** A
  new command for driverless system-wide audio enhancement (Core-Audio process
  taps, macOS 14.2+ — no BlackHole/kext). This release ships the **complete,
  unit-tested DSP engine** + the controller UI: a 10-band graphic EQ (RBJ
  peaking biquads), pre-amp, volume boost (with a 100 % tick + over-100 %
  warning), a soft-knee limiter (transparent until it protects against clipping),
  20 presets (genre + per-device speaker correction), and enhancement-effect
  controls. `boom` opens the controller inline in the preview column (Esc
  closes); config persists. A banner notes that the **live system-audio routing
  arrives in the next update** (phase 1b) — until then this configures the
  engine. macOS-gated; needs macOS 14.2+.

## [0.84.142] — 2026-06-27

### Added

- **Window palette: live screen-outline preview.** While dragging the hex grid (and when hovering a preset) a frame now appears on the actual screen exactly where the window will land (reusing the window-snap outline overlay) — so you see the target before releasing.

## [0.84.141] — 2026-06-27

### Changed

- **Window palette: proper honeycomb.** The hex grid now renders as a real tessellating **pointy-top honeycomb** (rows offset half a cell, interlocking with a 0.75·height row pitch — the classic honeycomb in the reference) with regular, undistorted cells (natural-aspect viewBox, `preserveAspectRatio="meet"`) instead of the previous stretched flat-top tiling.

## [0.84.140] — 2026-06-27

### Changed

- **Window palette polish.** Direct control (`accept_first_mouse`) — the hex grid responds to the first click/drag without a focus-click first. Hexagons are now **flat-top, right-pointing** with a finer default grid (12×8), and the palette has a subtle spring entrance + smooth cell-selection transitions (`prefers-reduced-motion`-aware).

## [0.84.139] — 2026-06-27

### Fixed

- **Window palette didn't appear on hover.** The green traffic-light button reports AX subrole `AXFullScreenButton` in many apps (only some use `AXZoomButton`); the hover hit-test now accepts **both**. Added diagnostic logs (button hit / dwell / show) to trace the hover chain.

## [0.84.138] — 2026-06-27

### Added

- **Window palette — Moom-style hover palette (macOS, MVP).** Hover a window's
  green **zoom button** → a palette appears under it with **preset layouts**
  (maximize / left·right·top·bottom halves; hold **⌥ Option** for the four
  quarters) plus a **hex grid** you drag a rectangle over to snap the window into
  that region of its screen. Multi-monitor aware (grid maps the window's screen),
  the palette is clamped on-screen near edges, and it snaps the **hovered**
  window (not whichever is focused). A still-cursor dwell over the button (≈0.18 s)
  triggers it; moving away closes it (with a grace so button→palette travel
  doesn't dismiss); Esc cancels. Opt-in (Settings → **Window palette**, with a
  hex-grid density field 2–16); needs Accessibility. Pure cores unit-tested
  (`lib/hexgrid.ts` + `fraction_to_rect`): +22 tests. (Live screen-outline
  preview, per-app blacklist and configurable delays/colours are planned
  follow-ups.)

## [0.84.137] — 2026-06-27

### Added

- **System stats — Live ↔ History.** The Stats panel header now has a **Live /
  History** toggle; in History mode a **time-range dropdown** (1h / 6h / 24h /
  7d) shows per-metric trend charts of the last hours/days. A new always-on
  background collector samples the core series every 60 s (CPU %, memory %,
  network ↑/↓, power W, CPU temp, battery %) into a `stats_history` table,
  keeping 7 days (auto-pruned). The history query downsamples to ≤240
  bucket-averaged points so charts stay smooth. Charts: one line per metric
  (CPU/memory/battery on a fixed 0–100 % axis; power/temp auto-scaled) plus a
  dual-line network chart (download/upload), with min/avg/max readouts. Until a
  couple of samples have been collected the view shows a "Collecting history…"
  hint. Numeric telemetry only (not encrypted); the live 1.5 s polling pauses
  while viewing history. Pure cores unit-tested (`downsample`, `sample_from`,
  `lib/stats-chart.ts`): +21 tests.

## [0.84.136] — 2026-06-26

### Tests

- **21 new unit tests for the recently-added logic** (no behaviour change):
  - **BPM** (4): no onset fires during the calibration window; a kick's
    decaying tail fires only the attack; a sustained "bridge" between beats
    doesn't double the tempo; the calibration gate is robust to irregular frame
    spacing.
  - **Window snapping** (11 geometry + 5 `screen_for_cursor`): offset /
    multi-monitor screens (secondary at a non-zero origin, a display stacked
    above the primary), exact maximize enter/exit boundaries, odd-width half
    rounding (halves cover the full width), right-edge hysteresis, top-band vs.
    side-edge corner precedence, the menu-bar cold-zone, slop boundaries; and
    `screen_for_cursor` containment, shared-edge (half-open) ownership,
    between-display fallback, single-screen, empty-list.
  - **Windows popup settle** (1): an exhaustive truth-table sweep asserting
    `settle_should_hide` is exactly the conjunction of its guards.

## [0.84.135] — 2026-06-26

### Fixed

- **BPM detection read the tempo too fast.** Back-ported two improvements from
  the deployed raspi3 `disco-controller` (which is a descendant of IR's
  `BpmAnalyzer`): **(1) a SuperFlux onset gate** (Böck & Widmer maximum-filter) —
  an onset may only fire when the band energy *rises above a lagged-peak
  reference*, so a kick's decay / sustain / room-echo no longer fires **ghost
  onsets between real beats** (those pulled the median inter-onset-interval down
  and inflated the displayed BPM); **(2) the baseline-calibration gate now keys
  on elapsed-time-since-first-push** instead of the oldest buffered chunk's age —
  the old age gate only "opened" on the razor-thin frame where a chunk sat at
  exactly the window length, so irregular real audio frames never reliably
  satisfied it. Both the `bpm` detector and the `disco`/`HueBeatSync` beat engine
  benefit. +2 regression tests (ghost-onset suppression in a sustained passage;
  a fresh attack still re-fires).

## [0.84.134] — 2026-06-26

### Fixed

- **Window snapping — top-edge maximize vs. Mission Control.** Dragging a window
  all the way to the menu bar triggers macOS's own Mission Control (a system
  gesture a listen-only tap can't suppress). The **maximize zone is now a deeper
  band that activates *below* the menu bar** (`MAXIMIZE_ENTER_PX`), so a normal
  drag registers maximize before reaching the menu bar — release there and it
  maximizes cleanly. Once active it **latches** (`MAXIMIZE_EXIT_PX`) even if the
  cursor overshoots up into the menu bar, so a fast overshoot still maximizes on
  release. Left/right halves are unchanged. (Diagnostic drag logs demoted to
  `debug`.)

## [0.84.133] — 2026-06-26

### Added

- **Window snapping — live (phase 2, macOS).** Drag a window to a screen edge to
  snap it: **top → maximize, left/right → half**, with a translucent **preview
  overlay** over the target zone that follows the active edge and vanishes when
  you leave it; release to snap. A listen-only `CGEventTap` watches the
  left-mouse drag (the window still drags normally), the focused window is
  moved/resized via the Accessibility API (a fixed-size window is only moved),
  zones use `NSScreen.visibleFrame` (menu-bar/dock-aware) and pick the screen
  under the cursor (multi-monitor), and **Esc cancels** mid-drag. Opt-in
  (Settings → Window snapping); needs Accessibility. Builds on the phase-1
  geometry core (hysteresis so a fast pass doesn't stick a zone).

## [0.84.132] — 2026-06-26

### Added

- **Window snapping — core (phase 1).** Foundation for drag-a-window-to-a-screen-
  edge snapping (macOS, like Magnet / Rectangle): the unit-tested geometry core
  (`window_snap`) — snap-zone classification with **hysteresis** (top → maximize,
  left/right → half; a fast pass near an edge doesn't make a zone "stick"),
  target-rect tiling, and AX↔Cocoa (top-left ↔ bottom-left) coordinate
  conversion — plus the opt-in setting (`windowsnap.enabled`), IPC, `apply()`
  lifecycle, and a **Settings → Window snapping** toggle (macOS). The actual
  drag monitor (CGEventTap), AX window move/resize, and the preview overlay land
  in the next phase; no behaviour change yet (off by default, monitor is a stub).

## [0.84.131] — 2026-06-26

### Fixed

- **Windows: popup opening then closing by itself — durable fix.** The previous
  guards raced non-deterministic WebView2 focus bounces (which fire `Focused(false)`
  700–900 ms post-show, past any fixed grace) with a single foreground-PID
  snapshot, so it eventually mis-fired. Windows now **confirms after a settle**
  instead of deciding instantly: a `Focused(false)` schedules a re-check ~250 ms
  later; a monotonic generation counter (bumped on every show + focus) cancels
  the hide if anything intervened (a resolving bounce / re-show), while a real
  click-away — which keeps a foreign window foreground past the settle — still
  hides. A focus-loss before the first focus (the `SetForegroundWindow`-failed
  show-race) is ignored. Plus **foreground hardening**: the popup now forces
  itself to the foreground via the `AttachThreadInput` trick so it reliably
  activates from the tray process. Pure decision logic unit-tested;
  compile-validated against `windows` 0.61; macOS/Linux unchanged.

## [0.84.130] — 2026-06-25

### Changed

- **TikTok downloads — robustness.** TikTok (and Instagram / Facebook) were
  already downloadable to `~/Downloads` with the same animation as YouTube; this
  generalises the **auth-wall / cookie retry** that was YouTube-only: a TikTok /
  Instagram login-required or `--cookies` failure now also retries with
  browser cookies, and the error message is **named after the actual platform**
  (`Platform::display_name`) instead of always saying "YouTube". `is_bot_block`
  broadened to catch those walls; +tests (TikTok → H.264 mp4 args, wall
  detection).

## [0.84.129] — 2026-06-25

### Changed

- **Tray icon — monochrome fedora.** Replaced the colour app-icon in the menu
  bar / tray with a clean monochrome **hat** silhouette (`assets/tray-hat.png`),
  set as a **template image on macOS** so it inverts automatically for light /
  dark menu bars. Falls back to the app icon if the PNG can't be decoded.
- **More tray quick actions.** Added **Settings…**, **Timesheet**, **Screen
  Recording**, and (macOS) **Finder Selection** to the tray menu, regrouped into
  open/navigate · capture-actions · state. The new items reuse the action
  dispatcher / a new `open-settings-tab` event.

## [0.84.128] — 2026-06-25

### Added

- **Rebindable global shortcuts (Settings → Global shortcuts).** The 8 feature
  hotkeys that used to be hard-coded — OCR, screenshot, eyedropper, Finder
  selection, Markdown→PDF, screen recording, audio swap, **Timesheet** — can now
  be reassigned (or disabled). Each row is a capture field with Reset + Off;
  conflicts with any other binding (popup, clipboard-history, expander,
  direct-slots, other actions) are rejected with a clear message. Fixes e.g. the
  **Windows clash where `Ctrl+Shift+T` (Timesheet) collided with the browser's
  "reopen closed tab"** — just rebind it. Built on a single `ActionId` registry +
  one dispatcher (each action keeps its original threading); bindings persist
  under settings `hotkey.<id>` and re-register live. IPC `list_/set_/reset_
  action_hotkey`.

## [0.84.127] — 2026-06-25

### Added

- **Material-Design colour snippets for the expander.** 255 `shortcut → hex`
  snippets are now bundled (e.g. type `reda700` + the expander hotkey → `D50000`;
  also `bg500`, `grey700`, `blue900`, `mc`, …). Hex is written **without `#`**.
  Seeded like the AI prompts but behind a separate flag
  (`seed.material_colors_v1`), so existing installs receive them on the next
  launch; the Snippets-tab "Restore defaults" restores both packs. Source:
  `seed/material_colors.json` (tests assert 255 unique lowercase shortcuts +
  6-hex-digit bodies).

## [0.84.126] — 2026-06-25

### Added

- **Keep-alive — "Always keep running".** New opt-in (Settings → Startup) that
  makes sure Inspector Rust is always running: started at login **and**
  **auto-relaunched** within ~30 s if it ever isn't (crash / quit / kill). Uses a
  native OS supervisor with a **periodic-relaunch (poll)** model so it can't
  respawn-loop against single-instance: macOS LaunchAgent (`RunAtLoad` +
  `StartInterval=30`, verified), Linux systemd `--user` timer + detached oneshot
  service (`KillMode=none`), Windows Scheduled Task (`schtasks /SC MINUTE`).
  `keepalive.rs` with unit-tested content builders; IPC `get_/set_keepalive_
  enabled`. (While on, the app relaunches even after Quit — turn it off to quit
  for good.)

## [0.84.125] — 2026-06-25

### Fixed

- **Windows: popup no longer auto-closes on a focus bounce.** After a transient
  always-on-top window (status toast / record overlay) perturbs the foreground
  z-order, WebView2 emits a delayed `Focused(false)` ~700–900 ms after show that
  slipped past the 600 ms grace and closed the popup. The focus-loss handler now
  checks `GetForegroundWindow()` against our own PID and skips the hide when the
  foreground window still belongs to our process (a WebView2/compositor internal
  transfer); a genuine click-away always brings a foreign-process window forward.

## [0.84.124] — 2026-06-25

### Fixed

- **Gesture volume toast invisible over fullscreen / on another Space.** The
  live log proved the chain works (gesture recognised → action → toast placed
  dead-centre), but the toast wasn't seen: a passive (focus-free) window stays on
  the Space where it was first built and won't draw over a fullscreen app. The
  toast window now gets `CanJoinAllSpaces | Stationary | FullScreenAuxiliary` +
  `orderFrontRegardless` (objc2), so the HUD appears on the current Space and
  over fullscreen apps without stealing focus. Applies to every status toast.

## [0.84.123] — 2026-06-25

### Changed

- **Docs + log tidy for the now-complete touchpad gestures.** Updated the
  CLAUDE.md gestures section to the final macOS scroll-consume design (350 ms
  grace window + tap re-assert on monitor change + live-cursor-monitor toast),
  and demoted the per-gesture `scroll window: swallowed=…` diagnostic from `info`
  to `debug` so it no longer fills the log on every swipe.

## [0.84.122] — 2026-06-25

### Fixed

- **Touchpad gestures — underlying window scrolled again after a monitor change.**
  Two robustness fixes to the scroll-consume: (1) a **display reconfiguration
  (monitor unplug) can silently disable the `CGEventTap`** — the tap is now
  re-asserted enabled at the leading edge of each 3-finger gesture, recovering a
  tap killed by the unplug; (2) the swallow is now a **time window with a 350 ms
  grace tail** (re-pushed every ≥3-finger frame) instead of a flag cleared on
  lift, so the lift-phase frames + any momentum scroll are also consumed.
  Diagnostics (`scroll window: swallowed=N passed=N`) log per gesture. (The brief
  leading 2-finger phase before the 3rd finger lands is the one unavoidable
  race.)

## [0.84.121] — 2026-06-25

### Fixed

- **Status toast (gesture feedback, timer, wakelock…) went off-screen after a
  monitor change.** It centred using `win.current_monitor()`, which returns a
  **stale** monitor association — after unplugging an external display the toast
  was positioned on the now-gone screen and never appeared. It now resolves the
  monitor **under the cursor** via the global cursor query (the same robust path
  the popup uses) against the **live** `available_monitors()`, with a primary-
  monitor fallback, so a disconnected display can't be picked. Affects every
  status toast; surfaced via the touchpad-gesture volume/mute overlay.

## [0.84.120] — 2026-06-24

### Changed

- **Touchpad gestures — quieter logs.** Now that gestures are verified working,
  the per-gesture diagnostics (`recognised …`, `gesture action …`) are demoted
  from `info` to `debug` so they don't fill the rolling log on every swipe. The
  rare startup lines (device count, run-loop entry, scroll-tap installed, first
  frame) stay at `info`.

## [0.84.119] — 2026-06-24

### Added

- **Touchpad gestures — consume the swipe (macOS).** A 3-finger swipe changed
  the volume *and* still scrolled the app underneath (MultitouchSupport is
  read-only). Now an active **`CGEventTap`** on the capture thread **swallows
  scroll-wheel events while a 3-finger gesture is armed** (armed when ≥3 fingers
  touch, cleared on full lift), so the underlying app no longer scrolls. Needs
  **Accessibility** (System Settings → Privacy & Security → Accessibility →
  InspectorRust); without it the volume still changes but the scroll isn't
  consumed (logged). The tap's run-loop source also keeps the capture thread's
  run loop alive.

## [0.84.118] — 2026-06-24

### Added

- **Touchpad gestures — on-screen feedback.** macOS shows no HUD for programmatic
  volume changes, so a gesture felt like "nothing happened" (the volume *was*
  changing). Gestures now show a small **centred status toast** (like wakelock):
  a 3-finger swipe shows the **volume level + bar**, a 3-finger tap shows
  **Muted/Unmuted**. It's **passive** (never steals focus from the app you're in)
  and, crucially, **updates in place on rapid re-triggers** — swiping louder 3×
  in a row bumps the same readout instead of re-popping a new card. New
  `status_toast::show_passive` + `system_commands::nudge_volume` (returns the new
  level); persistent in/out/bump animations in `StatusToast.tsx`.

## [0.84.117] — 2026-06-24

### Fixed

- **Touchpad gestures — unreliable swipe direction.** Fingers don't land
  simultaneously (real frames go `0→2→3`); when the 3rd finger joins, the
  contact **centroid jumps** as it averages one more point, and that jump was
  contaminating the measured swipe vector — so a clean 3-finger up-swipe came
  out as `SwipeUp` *or* `SwipeDown` at random. The `Recognizer` now
  **re-baselines** `start` whenever the finger count reaches a new maximum, so
  the swipe is measured only across the stable peak-finger phase. New unit test
  for the `0→2→3` shape. (Verified end-to-end on macOS via the live log: the
  full chain frame → recognise → volume/mute action now fires correctly.) Also
  demoted the per-transition contact log to `debug`; the recognised-gesture and
  action logs stay at `info`.

## [0.84.116] — 2026-06-24

### Fixed

- **Touchpad gestures (macOS) never fired.** `MTDeviceStart(dev, 0)` delivers the
  multitouch callback via the **calling thread's CFRunLoop**, but the previous
  build started the devices on a transient IPC worker thread that returned
  immediately — no live run loop, so no frames. The macOS source now starts the
  devices on a **dedicated thread that runs `CFRunLoopRun()`** (same pattern as
  `input_lock`), with `CFRunLoopStop` on disable. Added diagnostics to the
  rolling log (device count, "entering run loop", first-frame received, gesture
  recognised) + a `MTDeviceCreateDefault` fallback when the device list is empty,
  so a non-firing setup is diagnosable.

## [0.84.115] — 2026-06-24

### Added

- **Touchpad gestures — Linux capture (phase 4, all platforms now wired).**
  Linux source via **libinput** (the `input` crate): builds a udev libinput
  context, filters `GESTURE_SWIPE_*` to 3-finger, accumulates `dx`/`dy` over the
  Update phase and classifies the total at `End` via the shared `classify_swipe`;
  a short non-cancelled 3-finger `GESTURE_HOLD` → Tap. 3-finger swipe up/down →
  volume, tap → mute. Reading `/dev/input/event*` needs the user in the `input`
  group; the `input` crate links libinput via pkg-config so this **only builds on
  Linux** (target-gated dep) and is **runtime-unverified** from the macOS host —
  API names verified against the `input` 0.9 source. **Wayland caveat:** the
  compositor may also own the 3-finger swipe (workspace/overview) — disable the
  desktop gesture if it double-acts. With macOS + Windows + Linux all wired, the
  gesture feature is platform-complete.

## [0.84.114] — 2026-06-24

### Added

- **Touchpad gestures — Windows capture (phase 3).** Real Windows source via
  **Raw Input + HID Precision Touchpad**: registers the digitizer HID (Usage
  Page `0x0D`, Usage `0x05`) with `RIDEV_INPUTSINK` on a message-only window
  (frames arrive without focus), parses the contact reports against the device's
  preparsed data (`HidP_*`) into per-frame finger count + centroid, and feeds the
  shared `Recognizer`. 3-finger swipe up/down → volume, tap → mute — same
  bindings as macOS. Compile-validated against `windows` 0.61 (isolated
  `windows-gnu` check); **runtime-unverified** (no Windows box), like the rest of
  the repo's Windows code. **Caveats** (Settings/README): needs a genuine
  Precision Touchpad; Raw Input is read-only, so set *Settings → Touchpad →
  3-/4-finger gestures* to **Nothing** to avoid double-triggering.

### Fixed

- Restored a clean build after the Windows popup-flicker fix: the `SHOW_GRACE`
  bump to 600 ms left its unit test asserting the old 300 ms boundary (now made
  constant-relative), and `toggle_popup` & friends sitting after the test module
  tripped `clippy::items_after_test_module`.

## [0.84.113] — 2026-06-22

### Added

- **Touchpad gestures — macOS capture + Settings toggle (phase 2).** The macOS
  gesture source is live: a 3-finger **swipe up/down** changes the system volume
  and a 3-finger **tap** toggles mute, system-wide, no focus needed. It reads the
  raw finger stream from the private **MultitouchSupport** framework (the same
  mechanism BetterTouchTool uses — the public NSEvent API can't deliver global
  3-finger gestures), **loaded at runtime via `dlopen`** so a missing/changed
  private framework degrades gracefully instead of breaking launch, and feeds the
  unit-tested `Recognizer`. New IPC `get_/set_gesture_config`; **Settings →
  Touchpad gestures** master toggle (opt-in, off by default). If gestures don't
  fire, grant **Input Monitoring** (System Settings → Privacy & Security).
  Linux (libinput) + Windows (Raw Input HID) sources follow.

## [0.84.112] — 2026-06-22

### Added

- **Touchpad gestures — core (phase 1 of the gesture feature).** New
  platform-independent `gestures` module: normalized `GestureEvent`
  (`SwipeUp/Down/Left/Right` + `Tap`, with finger count), opt-in `GestureConfig`,
  a `GestureSource` trait + `apply()` lifecycle (tray-resident, mirrors
  `auto_expand`), a config-gated dispatcher mapping 3-finger swipe up/down →
  the existing volume pipeline and 3-finger tap → mute toggle, and the **pure
  recognition** logic — `classify_swipe` + a `Recognizer` state machine (raw
  touch frames → gesture, peak-position tracking to avoid lift skew) — fully
  unit-tested (7 tests). The Linux (libinput) and Windows (Raw Input HID)
  capture sources land in the next phases; no behaviour change yet (off by
  default, no source on macOS).

## [0.84.111] — 2026-06-22

### Changed

- **Timesheet — clearer collapse/expand affordance.** The section headers (Day
  timeline, By app, By category, Top hosts, By project, Claude Code, Events, and
  the week cards) now read as an obvious tappable strip: hover highlight, larger
  hit area, bigger chevron, `aria-expanded`. The arrow toggles the section
  open/closed (state still persisted in localStorage).

## [0.84.110] — 2026-06-21

### Added

- **History list — styled-text indicator.** Clips that carry **styled** content
  (HTML / RTF) now show a subtle muted **HTML / RTF** tag next to the entry, so
  they're distinguishable at a glance from **plain text** (which shows no tag).

## [0.84.109] — 2026-06-21

### Added

- **Preview — "Copy text" for rich clips.** HTML and RTF clips get a **Copy text**
  button in the preview header (next to Add note) that copies their **plain-text**
  representation to the clipboard (and records it as a plain-text history entry,
  marked self-write so it isn't double-captured). Shows a brief "Copied ✓".

## [0.84.108] — 2026-06-21

### Added

- **Timesheet — collapsible sections (remembered).** Every section card in the
  Timesheet (Day timeline, By app, By category, Top hosts, By project, Claude
  Code, Events — and the week view's cards) now has a clickable header with a
  chevron to **collapse/expand** it. Each card's state is **persisted in
  localStorage**, so your layout (what's collapsed) is restored when you reopen
  the popup or switch back to the tab.

## [0.84.107] — 2026-06-21

### Changed

- **Timesheet — Claude-Code entries are now visually distinct.** Claude usage was
  already tracked correctly (and shows in the "Claude Code" card + "By project"),
  but in the Timeline event list it looked like any other row and was easy to
  miss among hundreds of focus events. Claude rows now get a **sparkle icon**, an
  accent **"claude"** badge, and show their **project** in the detail column.
  (Claude time stays excluded from the "By app" / active total by design — it
  runs alongside your terminal focus, so counting both would double-count.)

## [0.84.106] — 2026-06-21

### Added

- **Clipboard notes.** Any clipboard entry can carry a **note**. The note button
  sits **top-right in the preview**: empty → "Add note"; once set, the marker
  turns **yellow** and clicking it offers **Edit** or **Delete**. Noted entries
  are **highlighted yellow in the list** with a note icon (the note text on
  hover); deleting the note removes the highlight. Notes are **encrypted at rest**
  (like clip content), **exempt from the 1 000-row prune** (like pinned, so a
  noted clip is never auto-deleted), and included in backup export/import. New
  `entries.note` column (lazy migration); IPC `set_clip_note`; `db::set_note`
  + prune/round-trip unit tests.

## [0.84.105] — 2026-06-21

### Fixed

- **Timesheet — timeline legend now matches the bars exactly.** The legend is
  derived from the **same** colour function and the **same visible bands** the
  Gantt draws (deduped, in order), instead of being computed independently — so
  in every colour mode (App / Category / Project) each legend swatch matches its
  band, including an explicit **Idle** entry. Robust against empty-string
  category/project values too.

## [0.84.104] — 2026-06-21

### Added

- **Timesheet — project colours in the timeline + a By-project entries section.**
  The day timeline gains a **Project** colour mode (App ↔ Category ↔ Project
  toggle): project-assigned time is coloured per project (stable `projectColor`),
  unassigned time is muted, and a **legend** under the bar reflects the current
  mode. A new **By project** section lists the day's entries **grouped by
  project** (expandable per project → individual entries with time · duration ·
  activity + a project total), including a **"(no project)"** group so still-
  unassigned active time is easy to find and assign. (Replaces the old
  by-project totals bar with this richer, expandable view.) `projectColor` in
  `lib/timesheet.ts` (unit-tested).

## [0.84.103] — 2026-06-21

### Added

- **Timesheet — per-project & detail-level export.** The Project export now lets
  you pick a **single project** (so client A never sees client B's time; *All
  projects* stays the default) and a **detail level**: **Full** (every entry —
  default, current behaviour), **Per day** (one total per project per day, no
  app/title) or **Summary** (one total per project). Both HTML and CSV honour
  both; a single-client file is named with the project slug. IPC
  `track_export_projects(format, from, to, project, detail)`; `Detail` enum +
  builders unit-tested (incl. that a scoped export excludes other clients).

## [0.84.102] — 2026-06-21

### Added

- **Timesheet — interactivity (roadmap #4/#6/#9).** The Timeline gains a **search**
  box (filter events by app / title / host) and a **drill-down**: clicking an app
  or category in a donut filters the event list to it (removable chip; the count
  shows "shown / total"). The day timeline (Gantt) gets an **App ↔ Category
  colour toggle**. This completes the analysis/presentation roadmap (#1–#10; #11
  chart-polish is partial — value tooltips are present, the rest is optional).

## [0.84.101] — 2026-06-21

### Added

- **Timesheet — week analysis (roadmap #1/#8/#2).** The week view gains an
  **hours × days activity heatmap** (cell intensity = active time that hour —
  shows *when* you're productive), **stacked-by-category** per-day bars (using the
  stable category colours), and **Δ vs. the previous week** on the week totals.
  Backend `DaySummary` adds `hours[24]` (union-correct per hour, `hour_buckets`
  unit-tested) + per-day `by_category`.

## [0.84.100] — 2026-06-21

### Added

- **Timesheet — day insights (roadmap #2/#3/#5/#10).** The day view gains: an
  **insight sentence** ("Today: 4h 12m active, 78% productive, top: Code (2h)"),
  a **daily focus-goal** progress bar (set the target in Settings → Timesheet;
  0 = off), **Δ vs. the previous day** chips on Active + Productive (green/red),
  and a **Focus** stat (longest uninterrupted run + segment count). Backend adds
  `longest_focus_s` / `focus_segments` (`longest_run_seconds`, unit-tested) and
  `daily_goal_minutes` config.

## [0.84.99] — 2026-06-21

### Changed

- **Timesheet — consistent category colours + category donut (roadmap #7).** Each
  category now has a **stable colour** (hash → palette, "Uncategorized" = muted)
  used everywhere: the day "By category" chart is now a **donut**, the week's
  category bars get colour dots, and the "By app" category chips are tinted to
  match. Foundation for the upcoming stacked weekly bars + category-coloured
  timeline. `categoryColor`/`categoryColorMap` in `lib/timesheet.ts` (unit-tested).

## [0.84.98] — 2026-06-21

### Added

- **Timesheet — project export for clients (phase 2 of 2).** A **Project export**
  footer in the Timesheet tab: pick a free date range → **HTML** (printable /
  PDF: per-project sections with each entry's date · time · duration · activity,
  plus per-project and grand totals) or **CSV**
  (`project,date,start,end,duration_min,app,activity`). Billable = active,
  non-Claude, project-tagged events (so Claude time can't double-bill terminal
  focus). Pairs with the Gantt drag-to-assign from v0.84.97 to give a full
  "assign time to a project → hand the client a when/how-long/on-what list" flow.
  IPC `track_export_projects`; pure builders unit-tested.

## [0.84.97] — 2026-06-21

### Added

- **Timesheet — assign a time window to a project (phase 1 of 2).** Drag a window
  on the **day timeline (Gantt)** → a popover shows the range + matching entries →
  type/pick a **project** (autocomplete from existing projects incl. Claude cwd
  names) → every active event the window touches is assigned to it. Idle and
  Claude events are skipped. IPC `track_set_project` / `track_distinct_projects`.
  Next: the project-grouped customer export (CSV + HTML, free date range).

## [0.84.96] — 2026-06-21

### Added

- **Timesheet — Shift-drag adds to the selection.** Holding **Shift** while
  rubber-band-dragging in the Timeline list **adds** the new band to the existing
  selection instead of replacing it, so multiple separate ranges can be picked.

## [0.84.95] — 2026-06-21

### Added

- **Timesheet — drag-select (rubber band) in the Timeline list.** Drag across an
  empty area of the event list to draw a selection rectangle; every row its span
  covers is selected (then merge / act on them). Drags starting on a control
  (checkbox / button / input) are ignored, and a <5px move is treated as a click,
  so double-click-to-edit and the checkboxes still work.

## [0.84.94] — 2026-06-21

### Changed

- **Timesheet — Timeline is the default events view**, and **double-clicking an
  event opens its inline editor** (the ✎ button still works too). Footer hint
  updated.

## [0.84.93] — 2026-06-21

### Added

- **Timesheet — week overview + projects + productive% (UX overhaul, phase 3).**
  The Timesheet tab gains a **Day ↔ Week** toggle. **Week** shows the Mon–Sun
  week: per-day active/idle bars (click a day to open it), the week's
  category / app / project breakdowns, and a productive-vs-idle ratio
  (`track_get_range` → `range_report`). The **Day** view gains a **By project**
  card and swaps the "Sessions" stat for **Productive %**. New `by_project`
  breakdown (manual + Claude project tags) in the day report. Week helpers
  (`weekBounds`/`shiftWeek`) + `range_report` unit-tested. Completes the
  three-phase Timesheet UX overhaul (categories · fast editing · analysis).

## [0.84.92] — 2026-06-21

### Added

- **Timesheet — fast editing (UX overhaul, phase 2).** The Timeline view gains
  **+ Add entry** (manually log forgotten time — app · category · start · end on
  the viewed day; `track_add_event`, attached to the active session or a reusable
  "Manual entries" container) and **Clean up** (one click deletes the day's idle
  spans + sub-15s fragments; `track_cleanup_day`). The inline event editor now
  takes **Enter to save / Esc to cancel**. +3 unit tests.

## [0.84.91] — 2026-06-21

### Added

- **Timesheet — categories everywhere (UX overhaul, phase 1).** New events are
  now **auto-categorized** from a saved app→category rule. In the "By app" view,
  each app's expanded panel has a **category assign** field (datalist
  autocomplete) that sets the category on **all** the app's events *and* saves the
  rule for the future; the app's current category shows as a chip in the header.
  Settings → Timesheet lists the **app → category rules** with one-click delete.
  IPC: `track_category_rules` / `track_delete_category_rule` /
  `track_distinct_categories` (+ `category_for_app` auto-apply in the tracker).

## [0.84.90] — 2026-06-21

### Fixed

- **Timesheet over-counted today's usage** (e.g. "2 h+" an hour into the day).
  Two causes, both fixed: (1) **orphaned open events** left by unclean shutdowns
  of older builds had `ended_at IS NULL` and the day report counted each up to
  *now*, overlapping every later event → inflated totals. Startup now
  `finalize_all_open_events` (closes every dangling open event) and
  `end_stale_sessions` (ends leftover duplicate "active" sessions, keeping only
  the resumed one). (2) **Totals are now the union of intervals**, not the raw
  sum — so even if events ever overlap, "today's usage" can never exceed real
  wall-clock time. `union_seconds` + the new DB cleanups are unit-tested.

## [0.84.89] — 2026-06-21

### Fixed

- **Timesheet tracking now survives an app restart / update.** Tracking state
  lived only in memory, so restarting (or updating) the app silently dropped an
  active session. Now: the open event is **heartbeated** every tick
  (`db::touch_event`), so a crash/quit leaves it ended at the last-alive moment
  (no phantom offline time); at startup **`resume_if_active`** re-arms the focus
  loop + Claude watcher + browser bridge on the **same** session if it wasn't
  cleanly ended, so recording continues across the restart. The offline gap is
  simply not recorded. +2 unit tests.

## [0.84.88] — 2026-06-21

### Fixed

- **Timesheet "By app" groups now expand on click.** The grouped rows used a
  React-state toggle (`expandedApps`) that didn't reliably open on click; switched
  to **native `<details>`/`<summary>`** (browser-driven, no React state) — same
  robust, no-JS approach as the HTML export. The chevron rotates via CSS when
  open, and the expanded state now survives the tab's live-refresh re-renders.

## [0.84.87] — 2026-06-21

### Changed

- **Timesheet — expandable detail for every app + a view toggle.** The
  expand-to-detail idea (was browser-only) now covers **all apps**: the events
  area has a **By app ↔ Timeline** toggle. *By app* groups every app with its
  total usage and expands each to its detail/history — browsers list visited
  hosts, other apps list window titles (time + count). *Timeline* is the previous
  editable chronological event list (edit · merge · delete). The HTML export's
  "Browser history" section is likewise generalised to **By app (detailed)** —
  one native `<details>` per app. `DayReport.browser_history` →
  `app_breakdown` (`AppBreakdown`/`AppDetail`); still a sub-view of the active
  time already in `by_app` (not double-counted; idle + Claude excluded).

## [0.84.86] — 2026-06-21

### Added

- **Timesheet — expandable browser history.** Browser entries (e.g. Google
  Chrome) in the Timesheet tab now expand to reveal **what was visited** — the
  browsing history grouped by host with total time + visit count. The same
  appears in the **HTML export** as a collapsible `<details>` section per browser
  (native expand/collapse, still zero-JS / self-contained). Backed by
  `DayReport.browser_history` (a sub-view of the browser time already counted in
  `by_app` — not double-counted); `aggregate_day` + the export both group it. +2
  unit tests.

## [0.84.85] — 2026-06-21

### Added

- **`Ctrl+Shift+T` → open the Timesheet** (macOS). A global hotkey opens the
  popup on the Timesheet tab (the time-tracking overview); it doesn't start/stop
  tracking. Added to the reserved-hotkey sets + the Features tab.
- **Browser extension — save from the app.** The Timesheet tab's "Browser
  extension" disclosure gains a **Save extension to Downloads** button
  (`track_export_extension`) that writes the embedded extension to
  `~/Downloads/inspector-rust-timesheet-extension/` and reveals it (Chrome can't
  auto-install unpacked extensions, so: Developer mode → Load unpacked).

### Changed

- **Color loupe — bigger hex + airport split-flap.** The live hex under the
  eyedropper loupe is larger (21 px) and each digit now **flips like an airport
  split-flap board** (`rotateX` keyframe, `prefers-reduced-motion`-guarded) on
  change, on top of the existing colour-heat flare.
- **Docs/badges refreshed.** README LoC badge `~49k → ~68k`; tests
  `1198 → 1261` (515 Rust + 746 TS); IPC commands `189 → 197`; search-bar
  commands `61 → 64`; popup tabs `5 → 6`; global hotkeys `11 → 12`; Rust modules
  `51 → 57`. New **Timesheet** + **Privacy (offline · no telemetry)** badges. The
  Timesheet feature + `track` command + `Ctrl+Shift+T` are now documented across
  README.md / README.de.md / CLAUDE.md / the Features tab.

## [0.84.84] — 2026-06-20

### Added

- **Timesheet — step 10: Settings + Windows/Linux modules + footer LED
  (feature-complete).** Settings → **Timesheet** (macOS) exposes idle threshold,
  retention (days; old data pruned on next `track on` via `db::prune_before`),
  the Claude-watcher toggle, and a **privacy denylist** (apps/hosts for which
  only the app name + time are stored — title/url/host stripped). A footer
  indicator shows a pulsing **REC** dot while tracking (amber **PAUSED** while
  idle). New per-OS active-window/idle modules: **Windows**
  (`GetForegroundWindow` + `QueryFullProcessImageNameW` + `GetLastInputInfo`,
  isolate-validated against `windows` 0.61 on `x86_64-pc-windows-gnu`) and
  **Linux** (X11 `xdotool` + `xprintidle`; Wayland degrades cleanly). The
  `track` command stays macOS-gated in the UI until the other OSes are
  runtime-verified. IPC `get_/set_timesheet_config`. `parse_denylist` +
  `prune_before` unit-tested (23 tracking tests total).

  **Timesheet is now feature-complete** (steps 1–10): opt-in tracking, focus +
  idle, Claude-Code usage, browser bridge + extension, charted day view with
  inline editing, CSV/HTML export — all encrypted at rest, fully offline.

## [0.84.83] — 2026-06-20

### Added

- **Timesheet — step 9: browser bridge + extension.** A **loopback-only**
  (`127.0.0.1`), token-authenticated WebSocket server (`tracking::bridge`, sync
  `tungstenite`) runs while tracking; the new MV3 browser extension
  (`extension/`, Chromium + Firefox) reports the **active tab** (URL + title, or
  host-only) to it. The desktop stays the single clock — when a browser is
  frontmost the open interval is enriched with the tab's host/title and a tab
  change **splits** the interval (the tab URL is part of the interval key). The
  bridge binds loopback only, rejects non-loopback peers, requires the token
  before any frame, and never sends anything outbound. IPC `track_bridge_info`
  (port + token, shown under the Timesheet tab's "Browser extension") +
  `track_bridge_regenerate`. `host_from_url` unit-tested; `tungstenite` dep.

## [0.84.82] — 2026-06-20

### Added

- **Timesheet — step 8: Claude-Code usage detection.** While tracking, a
  `notify` file-watcher on `~/.claude/projects/**/*.jsonl` records active Claude
  Code usage as its own `claude` intervals **per project** (the `cwd` basename),
  extending an interval per appended assistant turn and starting a new one after
  a 3-minute gap — with per-turn **token usage** (model · in/out). Claude time is
  a **separate dimension**: it's excluded from the focus/browser "active" total
  and `by_app` (so terminal + Claude time isn't double-counted) and shown in its
  own **Claude Code** card (project · time · tokens) in the tab + HTML export.
  Defensive JSONL parsing (only `type`/`timestamp`/`cwd`/`message.model`/
  `usage.*`); only new appends after `track on` are counted. New `tracking/
  claude.rs` (+4 tests); `notify` dependency.

## [0.84.81] — 2026-06-20

### Added

- **Timesheet — step 7: CSV + HTML export.** The Timesheet tab gets **CSV** and
  **HTML** export buttons (the viewed day → `~/Downloads`, revealed). CSV is a
  flat `date,start,end,duration_min,app,category,project,host,title,source,idle`.
  HTML is a **single self-contained file** (CSS + server-rendered inline-SVG
  charts, **zero external requests**, offline-viewable, dark theme): totals
  header + top-3 apps, active-time-per-day bars, an app donut, category + top-
  host bars, and the full event table. Footer `© 2026 Martin Pfeffer | celox.io`.
  Pure builders (`tracking/export.rs`) unit-tested (CSV escaping, self-contained
  HTML, empty-day). IPC `track_export`.

## [0.84.80] — 2026-06-20

### Added

- **Timesheet — step 6: inline editing.** Each event in the Timesheet tab can
  now be edited in place (✎): **relabel** the app, set/clear a **category**
  (optionally applied to *all* events of that app), toggle **idle**, and adjust
  **start/end** times — plus **delete** a row and **multi-select to merge**
  adjacent intervals. Changes go straight to the encrypted DB and the day
  reloads. `EventPatch` switched to `Option<String>` with `""`-clears semantics
  (JSON-`null` can't express an explicit clear through serde's double-`Option`).

## [0.84.79] — 2026-06-20

### Added

- **Timesheet — step 5: the Timesheet tab.** A new **Timesheet** tab visualises
  tracked time: day navigation (← / → / Today / date picker, `t` = today), a
  totals header (Active / Idle / Sessions), and dependency-free **inline-SVG
  charts** — a 24 h day timeline (Gantt, app-coloured, idle dimmed), an app
  donut, a category breakdown, and top hosts — plus a per-event list (time
  range, app, host/title, source/idle badges, duration). While viewing *today*
  with tracking active it refreshes live. Bare **`track`** opens this tab. Pure
  chart/format helpers in `lib/timesheet.ts` (unit-tested).

### Fixed

- The popup's list keyboard-nav (↑/↓/Enter) is now gated to the **History** tab
  only — previously it stayed armed on other tabs, so Enter could activate a
  hidden History item from Snippets/Notes/Settings/etc.

## [0.84.78] — 2026-06-20

### Added

- **Timesheet — steps 2–4: the tracker core + `track` command (macOS).** A
  working opt-in time tracker. `track on` starts a session and a background
  focus/idle loop; `track off` ends it (with a status toast). The loop records
  **gap-free, non-overlapping app-focus intervals** (frontmost app + window
  title via `osascript`, ~1.5 s tick), and on input inactivity past a threshold
  (default 300 s) **retroactively** closes the active interval at the moment
  input stopped and marks an `idle` span — resuming on input (idle is kept,
  visible/editable, not counted as active). New `tracking/mod.rs` (state machine
  + tick logic, unit-tested), `tracking/os/macos.rs` (frontmost +
  `CGEventSourceSecondsSinceLastEventType` idle). IPC: `track_start/stop/status`,
  `track_get_day` (events + totals + app/category/host breakdowns), plus
  `track_update_event/delete_event/merge_events/set_category/clear_all`. 12
  tracking unit tests. The Timesheet **tab** (visualisation + editing), exports,
  Claude watcher and browser bridge land in the next steps (see
  `docs/timesheet.md`). macOS-first; Windows/Linux OS modules are step 10.

## [0.84.77] — 2026-06-20

### Added

- **Timesheet (time tracking) — step 1/10: data layer.** Foundation for an
  opt-in, offline time-tracking feature (search-bar `track on/off`, focus-based
  interval recording, idle auto-pause, browser-tab via a loopback extension,
  Claude-Code usage, a day-navigable editable timesheet tab with CSV + HTML
  export — delivered incrementally; see `docs/timesheet.md`). This commit adds
  the SQLite schema (`track_sessions` / `track_events` / `track_claude_turns` /
  `track_categories`, created idempotently in `db::open`) and the persistence
  layer (`tracking/db.rs`): session + event lifecycle, edit/merge/category,
  range query, Claude turns, clear-all. `window_title` + `url` are encrypted at
  rest via the existing AES-256-GCM path (no new crypto). 8 unit tests.

## [0.84.76] — 2026-06-20

### Added

- **Loud dismiss-to-stop alarm overlay for timers/countdowns (new default).**
  When a timer, countdown or `alarm` fires it now (by default) shows a focused,
  always-on-top **overlay you must click** (or press Esc/Enter/Space) to stop —
  and it's **much more audible** than the old OS notification: a new bell-
  arpeggio alarm sound **loops** until dismissed, and the **system volume is
  raised** while it rings (then restored). Settings → **Timer alarm** lets you
  switch back to the classic **OS notification** style. New `alarm.rs` module
  (volume raise/restore + looping player + overlay) + `AlarmOverlay.tsx`;
  setting `timer.alarm_style` (`overlay` default / `notification`). (Volume
  raise is macOS; the overlay + looping sound are cross-platform.)

## [0.84.75] — 2026-06-20

### Added

- **`mkdir` and `touch` create nested structures.** `mkdir neuesVerzeichnis/neuesUnterverzeichnis`
  and `touch neuesVerzeichnis/neuesUnterverzeichnis/neueHallo.txt` now create the
  intermediate directories as needed (`create_dir_all`). Path validation was
  reworked into `sanitize_relpath`, which allows `/` (and `\` on Windows) for
  nesting but still rejects absolute paths, `..` traversal, NUL and reserved
  characters, so creation can never escape the target folder.

## [0.84.74] — 2026-06-20

### Added

- **`touch` can write file content inline.** `touch hallo.txt > das ist ein test`
  creates `hallo.txt` containing `das ist ein test` in the active Finder/Explorer
  folder (split on the first `>`; no `>` = an empty file as before).
- **Command aliases:** `resize` now works as an alias for `rz`, and `optimize`
  for `optim`.

## [0.84.73] — 2026-06-20

### Changed

- **`rz` accepts a plain space between the dimensions.** In addition to
  `rz 200x200` and `rz 200 x 200`, you can now write **`rz 200 200`**
  (space-separated). `parseResizeArg`'s separator is an `x`/`X` (optionally
  padded) **or** whitespace.

## [0.84.72] — 2026-06-20

### Fixed

- **`rz` (resize) now works on the image(s) selected in Finder/Explorer.** Like
  `optim` in the previous release, `rz <W>x<H>` only acted on the selection if
  you were already in finder-mode — otherwise it silently targeted the clipboard
  image (a no-op when none was there), so it looked broken. It now reads the
  **live** Finder/Explorer selection and writes a resized `<name>-WxH.<ext>`
  next to each selected image (Lanczos3; PNG/JPEG/WebP/GIF/BMP), falling back to
  the clipboard image when nothing usable is selected.

## [0.84.71] — 2026-06-20

### Changed

- **`optim` now compresses the image(s) selected in Finder/Explorer.** Typing
  `optim` reads the **live** Finder/Explorer selection (you no longer have to
  open finder-mode first) and writes a compressed `<name>-optim.<ext>` next to
  each selected image — **PNG** lossless via oxipng, **JPEG** re-encoded at
  quality 85 (kept only if it's actually smaller). When nothing usable is
  selected (or Automation isn't granted), it falls back to the old behaviour:
  optimise the clipboard PNG to ~/Downloads. (Previously `optim` only touched
  the selection if you were already in finder-mode, and was PNG-only.)

## [0.84.70] — 2026-06-20

### Changed

- **Flappy Bird (`learningtofly`) controls.** Holding Space no longer makes the
  bird climb continuously — a flap now fires only on a **fresh** key press (OS
  auto-repeat is ignored). Flying into the **ceiling** now ends the run (it used
  to clamp). And a new **AI autopilot easter egg**: if you're *holding* the flap
  key the moment the bird hits the **ground**, the AI takes over — the bird
  becomes invincible and flies forever (🤖 Autopilot). Pure AI controller
  (`aiTargetY` / `aiShouldFlap`) + `step(..., invincible)` are unit-tested.

## [0.84.69] — 2026-06-20

### Added

- **Color-picker loupe with the live hex under it (macOS).** The eyedropper
  (`Ctrl+Shift+C`, the tray *Pick Color*, and the modal *Pick from screen*) now
  shows a **custom magnifier loupe** that follows the cursor with the **live hex
  rendered right under it** — Apple's `NSColorSampler` can't show that, so it's
  replaced by our own loupe. The hex animates (per-character accent "heat" flare)
  as the colour under the cursor changes. Implemented via a one-shot snapshot of
  the cursor's display magnified in a transparent overlay (smooth — no per-frame
  capture); pixel grid + centre reticle; click picks, Esc cancels. Reuses the
  Screen-Recording permission already granted for OCR/screenshots. Windows keeps
  its GDI picker; the old NSColorSampler path is retained as a fallback.

## [0.84.68] — 2026-06-20

### Changed

- **Space Invaders (`spacer`) got a proper visual pass.** Replaced the plain
  ellipse aliens / flat triangle ship with **classic pixel-art invader sprites**
  (squid / crab / octopus, two animation frames each) pre-rendered with a baked
  accent glow, a **player cannon with a flickering engine flame**, **glowing
  laser bolts**, a **parallax twinkling starfield**, **explosion particle
  bursts** + a player-hit flash, and a vignette — all reading the app's theme
  colours (accent-bright top row → cooler bottom). Crisp on Retina (DPR-aware);
  lives shown as ▲ ship glyphs. Game logic unchanged.

## [0.84.67] — 2026-06-20

### Changed

- **`uptime` hero now shows animated milliseconds** — `Dd HH:MM:SS.mmm`. The
  three ms digits are a smaller tail that changes every frame, so they shimmer
  constantly (heat-glow) while the readable clock stays dominant.

## [0.84.66] — 2026-06-20

### Changed

- **`uptime` readout redesigned around the readable time.** The hero is now the
  uptime in a normal clock format — **`Dd HH:MM:SS`** (big, clean) — with each
  digit pulsing (accent heat-glow) as it ticks. The converted total-seconds /
  microseconds representation is demoted to a **small, dimmed** line below, but
  kept animated (its sub-second digits shimmer constantly). Boot timestamp under
  both. (Earlier versions made the µs seconds the giant hero, which looked
  noisy.)

## [0.84.65] — 2026-06-20

### Fixed

- **`uptime` looked broken.** The v0.84.64 odometer translated each digit by its
  *continuous* value, so every cell showed two half-digits smeared together. It
  now renders **clean tabular monospace digits** (exactly one glyph each) and
  conveys the constant motion with a **"heat" glow**: a digit flares to the
  accent colour the instant it changes and cools back over ~0.6 s, so the fast
  sub-second digits stay lit/shimmering while the slower ones pulse as they tick.
  Still one rAF loop, paint-only (`color`/`text-shadow`), no per-frame re-render.

### Changed

- **Screenshot preview: controls reveal on hover (CleanShot X behaviour).** The
  bottom-left capture preview is now just a clean thumbnail at rest; its
  darkening overlay + all action buttons (Close / Pin / Copy / Save / Pin-to-
  screen / Edit / Cloud) fade in only while the cursor is over it.

## [0.84.64] — 2026-06-20

### Added

- **`uptime` command — a live, animated uptime readout.** Typing `uptime`
  renders the system uptime in the right preview column as a **continuous
  odometer**: the uptime in seconds with **6 decimals (down to microseconds)**,
  where each digit is a vertical 0–9 strip translated every animation frame to
  its continuous value — so the sub-second digits scroll/blur nonstop and the
  slower places tick, motion always visible. A human-readable `Dd HH:MM:SS` line
  + boot timestamp sit below; a per-second pop and breathing accent glow add
  polish (reduced-motion disables them). Driven by one `requestAnimationFrame`
  loop writing `transform` to DOM refs (no per-frame React render; compositor-
  only). Base uptime via a cheap new IPC `get_uptime_secs`, anchored to
  `performance.now()`. Pure odometer maths unit-tested (`lib/uptime.ts`). Esc
  closes. (Followed the new add-a-command checklist: catalogue, dispatch,
  priority/red, Features tab, docs + README.)

## [0.84.63] — 2026-06-20

### Fixed

- **`stats` panel: laggy wheel/trackpad scrolling.** Arrow-key scrolling was
  already smooth (discrete jumps), but continuous wheel/trackpad scrolling
  repainted on the main thread each frame. The scrollport is now promoted to its
  own GPU compositor layer (`transform: translateZ(0)` + `contain: paint`), so
  scrolling is a cheap GPU translate; and the 1.5 s stats refresh is **paused
  while a scroll is in flight** (resumes ~200 ms after it settles), so a
  mid-momentum re-render can't stutter it.

### Changed

- **Custom commands are robustly always-highest-priority + red now.** The
  `commandEntry` `default` arm in `App.tsx` builds a generic runnable command
  row instead of returning null, so any command kind (even one missing a
  tailored case) still outranks clipboard history and gets the red accent —
  preventing a recurrence of the v0.84.59 `stats`/`trim` "clip won Enter" class
  of bug. Documented a **required checklist** in CLAUDE.md for adding a new
  custom command (catalogue → dispatch → priority/red → **Features tab** →
  **docs + README**); added `stats` to both READMEs' command list + count badge.

## [0.84.62] — 2026-06-20

### Fixed

- **`stats` panel still janked while scrolling.** The v0.84.61 `will-change:
  transform` left ~15 permanent compositor layers (one per usage bar) that the
  compositor had to blend on every scroll frame — itself a scroll-jank cause.
  Removed `will-change` **and** the bar transitions: the bars now snap to each
  poll's value via `transform: scaleX/scaleY` (no layout, no persistent layers,
  no per-frame blending), which a stats readout doesn't need to tween.

### Added

- **Arrow-key scrolling in the `stats` panel.** While the panel is active,
  **↑ / ↓** scroll it (plus **PageUp / PageDown** and **Home / End**); Esc still
  closes. Instant `scrollBy` so held keys step responsively.

## [0.84.61] — 2026-06-20

### Fixed

- **`stats` panel janked while scrolling.** The CPU / per-core / memory / disk /
  battery usage bars animated `width`/`height`, which are layout-triggering
  transitions; with the panel polling every 1.5 s, ~15 bars ran a 500 ms layout
  animation on the main thread roughly a third of the time, fighting scroll. The
  bars now animate `transform: scaleX/scaleY` (GPU-composited — no layout/paint
  during scroll), and each card gets CSS `contain: content` so scroll repaints
  are isolated. Scrolling is smooth now.

## [0.84.60] — 2026-06-20

### Fixed

- **`stats` (and `trim`) pasted a matching clip instead of running the command.**
  Commands must always outrank clipboard history, but typing `stats` copied a
  clip whose text contained "stats". Root cause: a runnable single-row command
  only surfaces (spliced to the top of the list, above fuzzy clips) if it has a
  `case` in `App.tsx`'s `commandEntry` `switch`; `stats` and `trim` were wired
  into `dispatchCommand` but **missing** from that switch, so they hit the
  `default` arm (`return null`) → no command row → a fuzzy-matching clip won
  Enter. Added the missing `case`s and documented the invariant (CLAUDE.md +
  an in-code comment on the `default` arm): a new single-row command needs
  **both** a `dispatchCommand` branch **and** a `commandEntry` case.

## [0.84.59] — 2026-06-19

### Added

- **`stats` command — live system stats in the preview column.** Typing `stats`
  renders a read-only, auto-refreshing dashboard in the right preview pane (same
  inline family as `brightness` / `sound` / `hue`; Esc closes): **CPU** (overall
  + per-core usage bars, brand, frequency, core count, load average), **memory**
  (used / available + swap), **disks** (per-mount usage), **network** (live
  up/down throughput), **temperatures**, **fans**, and **battery & power draw**
  (charge %, state, time remaining, **instantaneous watts**, health, cycle count,
  temperature). New Rust module `system_stats.rs` + IPC `get_system_stats`,
  polled every 1.5 s.
  - **Cross-platform, best-effort per OS.** CPU / memory / disks / network /
    uptime / load come from `sysinfo` (reliable on macOS, Windows, Linux).
    Battery & power draw come from `starship-battery` (IOKit / WMI / sysfs) —
    `energy_rate` is the live system power in watts. Temperatures come from
    `sysinfo::Components` (hwmon on Linux, SMC on Intel macOS, WMI on Windows)
    and are **summarised** from the raw (often dozens of cryptic, duplicated)
    sensors into clean **CPU / GPU / Battery / SSD** rows. Fans are read directly
    where there's an API: **macOS via a self-contained SMC reader** (`F<n>Ac`
    keys, decoding the `flt`/`fpe2`/`sp78`/`ui*` value formats — verified live on
    Apple Silicon: 2 fans, ~1600 rpm), **Linux via `/sys/class/hwmon`**; Windows
    has no rootless fan API (none shown). On Apple Silicon, where `Components`
    can be sparse, the SMC reader also supplies a CPU temperature by averaging
    the per-core thermal sensors. Every source degrades gracefully — missing
    sensors are simply omitted, never faked.
  - Pure cores unit-tested: the SMC value decoders, the temperature summariser,
    and the frontend byte/rate/duration formatters (`lib/format-stats.ts`).

## [0.84.58] — 2026-06-19

### Fixed

- **Popup that "opens briefly then closes by itself" (Windows).** After some
  time of use the clipboard overlay would flash open and immediately dismiss on
  every hotkey press, only recovering after killing and restarting the app. The
  cause was the focus-loss auto-hide (`WindowEvent::Focused(false)` →
  `hide_popup`): on Windows, `show()` + `set_focus()` can emit a **spurious**
  `Focused(false)` the instant the popup appears — a focus flicker that becomes
  reliable once another transient always-on-top window (the status toast, the
  record overlay) has perturbed the foreground z-order during the session, which
  is why it only started after a while and cleared on restart. The auto-hide now
  honours a short **post-show grace window** (`hotkey::within_show_grace`,
  300 ms): a focus-loss arriving immediately after a show is treated as the
  flicker and ignored, while a genuine click-away (well after the grace period)
  still dismisses. The same auto-hide path exists on macOS; its Accessory-app
  focus model doesn't produce the spurious event, so the bug wasn't observed
  there, but the guard protects it too. Pure core (`is_within_grace`) unit-tested.

## [0.84.57] — 2026-06-18

### Added

- **Feedback sounds for more actions + a master toggle.** The expand/paste
  click is now joined by short cues for **OCR recognised**, **screenshot
  captured**, **recording started / stopped**, and **copy to clipboard**
  (eyedropper). A new **Settings → Sounds** toggle (at the very top) turns all
  feedback cues on or off; it takes effect immediately (no relaunch) and
  defaults to on. The `sound.rs` module grew from the single hard-coded click
  into a small `Sound` palette (each cue an embedded WAV played fire-and-forget
  on a worker thread), gated by an in-process `AtomicBool` seeded from the
  `sound.enabled` setting at startup so the hot path never touches the DB.
  IPC: `get_sound_enabled` / `set_sound_enabled`.

### Tests

- **+4 unit tests**: Rust — every embedded cue is a valid RIFF/WAVE, cue
  filenames are unique, and the enable/disable toggle round-trips
  (`sound.rs`); frontend — the `getSoundEnabled` / `setSoundEnabled` IPC
  wrappers round-trip (`ipc.test.ts`).

## [0.84.56] — 2026-06-17

### Fixed

- **Screenshot-preview buttons now act on the first click.** The floating preview
  (bottom-left after a capture) is a non-activating window (`focused=false`), so
  on macOS the first click only made it key — Close/Save/Edit/Pin needed a second
  click. Added `accept_first_mouse(true)` so that first click routes straight to
  the webview and the button fires immediately.

## [0.84.55] — 2026-06-17

### Fixed

- **About-footer alignment.** The GitHub link / "made with ♥ by Martin Pfeffer"
  icons sat slightly high — added `leading-none` so the icons and text share the
  same optical centre.

### Tests & docs

- **New unit tests** (+8): a pure, extracted **`monitor_index_for_point`**
  (`screenshot_preview.rs`) covering the multi-monitor cursor-hit logic
  (half-open bounds, shared edges, negative origins, out-of-bounds) — the
  per-OS `pick_cursor_monitor_globally` branches now share it; and frontend
  coverage for `parseOtpQuery`, `isBpmTrigger`, `isFlappyTrigger`. **1198 tests
  (477 Rust + 721 frontend).** Docs/badges refreshed.

## [0.84.54] — 2026-06-17

### Added

- **Draggable Hue brightness sliders.** The per-lamp (and "All lamps") brightness
  bars in the `hue` preview are now click-and-drag sliders — set the brightness
  directly with the mouse (pointer-capture keeps the drag alive outside the bar;
  the track grows slightly on hover). The keyboard ←→ ±10 % still works.

## [0.84.53] — 2026-06-17

### Tests & docs

- **Extracted the audio/disco maths into pure, unit-tested helpers** (and reused
  them across the BPM detector + disco engine): `lib/audio-level.ts` (`rms`,
  `rmsToDbfs`, `dbfsToLevel`, `smoothStep`), `lib/disco-math.ts` (`beatColor`,
  `floorBrightness`, `nextIndex`), and `bpm.ts`'s `onsetThresholdForSensitivity`.
  **+25 frontend tests (692 → 717).**
- Docs/badges refreshed: **1190 tests (473 Rust + 717 frontend)**, dev-section
  counts, and the disco-engine notes (rAF + AnalyserNode, pure helpers).

## [0.84.52] — 2026-06-17

### Fixed

- **Disco didn't drive the lamps at all.** Detection ran in a `ScriptProcessorNode`
  whose `onaudioprocess` never fired reliably in WKWebView → no beats, frozen
  gauge, dead lamps. Switched to the proven **rAF + `AnalyserNode`** path (the
  same one the BPM detector uses), so beats fire and the lamps pulse again.
  **Caveat:** rAF is throttled while the window is hidden, so disco now **pauses
  while the popup is closed** — true run-while-hidden needs an AudioWorklet
  (audio-thread), planned as a follow-up.

### Changed

- **BPM detector uses a shared "warm" AudioContext (option C).** One process-wide
  context with a silent output unit kept open between uses, so the output device
  is already running when the mic opens (smaller mic-open glitch). The mic is
  wired while the context is **suspended**, then resumed — input+output come up
  together, avoiding the v0.84.50 ducking. (`lib/warm-audio.ts`.)

## [0.84.51] — 2026-06-17

### Fixed

- **BPM detector made the music go super-quiet (regression from v0.84.50).**
  Establishing the silent output unit *before* opening the mic made macOS treat
  the context as a full-duplex "communication" session and **duck** other apps'
  audio. Reverted to the v0.84.49 order — mic first, silent output added after —
  which keeps the reduced-stutter benefit without ducking. (The remaining brief
  mic-open glitch is the inherent CoreAudio device-reconfiguration; fully
  removing it needs native capture — see notes.) The v0.84.50 dB-readout
  reposition/enlarge is kept.

## [0.84.50] — 2026-06-17

### Changed

- **BPM detector: further reduced the brief mic-open stutter.** The silent output
  unit is now established and resumed **before** `getUserMedia` (with an 80 ms
  settle), so macOS *adds input to an already-running play-and-record session*
  rather than reconfiguring the device from a record-only state — shrinking the
  residual glitch left after v0.84.49.
- **dB readout repositioned + more present.** It no longer overlaps the canvas
  status line: moved into the lower third (clear of the BPM hero and the bottom
  status), enlarged (26 px number + "dB" unit + a wide glowing meter bar that
  eases up in scale/opacity/glow with the level). Still quieter than the BPM
  hero; red while pinned.

## [0.84.49] — 2026-06-17

### Fixed

- **BPM detector audio stutter — real root cause.** The warm-up defer (v0.84.47)
  wasn't it. A **capture-only** `AudioContext` (only analysers, nothing wired to
  `destination`) makes WebKit/macOS use a record-oriented audio session that
  re-routes/reconfigures the shared device on mic-open, glitching other apps'
  playback for a few seconds. The detector now routes a **muted gain to
  `destination`** (+ `ctx.resume()`) — a stable play-and-record session with an
  already-running output unit, the exact setup the disco engine uses (which
  doesn't stutter). The viz warm-up is trimmed to 300 ms.

### Added

- **dB readout in the BPM detector.** A subtle, animated full-band **dBFS meter**
  (smoothed number + thin level bar with a soft glow that tracks the level,
  attack-fast/release-slow) under the BPM hero — deliberately quieter than the
  big BPM number. Goes red while pinned to match the visualizer.

## [0.84.48] — 2026-06-17

### Changed

- **Disco detection is much stronger / the gauge actually swings.** Three fixes,
  bringing it in line with the raspi3 disco-controller:
  - **Loudness-gated punches, not confidence-gated.** The lights now flash on
    *every* onset while music is playing (gate on the level), instead of only
    when a confident tempo had locked — the old behaviour dropped most punches on
    irregular music or before the lock.
  - **Full-band dBFS gauge.** The level meter was reading only the 30–100 Hz bass
    band (tiny on a laptop mic) ×8; it now meters the **whole mix** as a VU-style
    dBFS meter with attack/release smoothing, so it swings with the music.
  - **Input gain + higher default sensitivity** (`INPUT_GAIN` 4×, sensitivity
    0.5 → 0.65) lift quiet laptop-mic signals above the noise floor.

## [0.84.47] — 2026-06-17

### Fixed

- **BPM detector no longer stutters other apps' audio on start.** `latencyHint:
  "playback"` (v0.84.45) wasn't enough on its own: the AAA visualizer's per-frame
  canvas/GPU work piled onto the ~1 s window where macOS reconfigures the shared
  input/output device on mic-open. The detector now runs only the cheap detection
  during a 900 ms warm-up and **defers the heavy spectrum read + particles +
  `drawScene`** until the device has settled (the viz fades in a beat late;
  detection is unaffected — `BpmAnalyzer` needs ~3 s of baseline anyway).

## [0.84.46] — 2026-06-17

### Added

- **Disco persists + `disco` command.** The Hue beat-sync was lifted out of the
  `HueBeatSync` component into a **module-level singleton** (`lib/disco-engine.ts`)
  that keeps running after the popup is dismissed, until explicitly stopped.
  Detection now runs in a **`ScriptProcessorNode`** (audio-render thread) instead
  of `requestAnimationFrame`, so it isn't frozen by the hidden window's rAF
  throttling. New **`disco`** command toggles it (`disco 1` = on · `disco 0` =
  off · bare = toggle). `AudioContext` keeps `latencyHint:"playback"` (the
  mic-open output-stutter fix).
- **Pin the BPM detector.** In `bpm`, **Enter** pins the detector — click-outside
  no longer closes it (`set_suppress_hide`), and the whole visualizer recolours
  **red** with a "pinned" label. Enter again / Esc unpins.

### Changed

- **Hue: selected lamp auto-scrolls to centre.** Tab/↑↓ now keeps the selected
  row vertically centred in the preview (`scrollIntoView({block:"center"})`), so
  navigating a long lamp list keeps the selection in view.

## [0.84.45] — 2026-06-16

### Fixed

- **BPM detector / Hue beat-sync no longer stutter other apps' audio** for the
  first few seconds. Opening the mic reconfigures the shared macOS CoreAudio
  device; the default `latencyHint: "interactive"` AudioContext uses a tiny
  output buffer that glitches running playback while the device settles. Both
  mic graphs now create the `AudioContext` with `latencyHint: "playback"` (a
  comfortable buffer) — detection is unaffected (it reads the input).

### Added

- **Expand sound.** Expanding a snippet via the abbreviation hotkey (`Alt+1` &
  co.) now plays a short mechanical-keyboard click for tactile feedback. New
  `sound.rs` embeds a WAV (low-latency, no decode) and plays it off-thread via
  the per-OS CLI player (macOS `afplay` · Windows PowerShell `SoundPlayer` ·
  Linux `paplay`/`aplay`). It fires only on a *real* expansion (in-place AX
  replace, paste-over-selection, or the clipboard cycle) — never on a no-match,
  and passive auto-expansion stays silent.

## [0.84.44] — 2026-06-16

### Changed

- **Hue panel keyboard model.** In the lamp controls: **Tab** jumps to the next
  lamp (Shift+Tab previous; both wrap, the "All lamps" master is the top row),
  **← / →** dim / brighten the selected lamp by **10%**, and **Enter** (or Space)
  toggles the selected lamp on/off. Esc still closes; 1–8 still pick a colour;
  ↑/↓ still move the selection. (Enter previously handed the arrows back to the
  list — that's dropped in favour of on/off toggle.)

## [0.84.43] — 2026-06-16

### Added

- **Beat-sync for Hue lamps** (mic-driven "disco", ported in spirit from the
  raspi3 `disco-controller`). The `hue` panel gains a **Beat sync** section: it
  listens to the laptop mic, detects beats with IR's own `BpmAnalyzer` (reusing
  the `bpm` detector's mic graph), and pulses the lamps on the beat — a
  **round-robin chase** via `hue_set_light` (punch the next lamp bright + colour,
  settle the previous). Round-robin individual lamps is deliberate: the Hue
  *group* endpoint is rate-limited to ~1 cmd/s. Three modes (rainbow / pulse /
  strobe), a sensitivity slider, and a live BPM + level readout. Lamp state is
  snapshotted on start and restored on stop; the mic + audio graph tear down on
  stop and on dismiss (a hidden popup never keeps the mic open). Frontend-only —
  new `HueBeatSync.tsx` + a runtime `BpmAnalyzer.setSensitivity()` (the `bpm`
  command's analyzer is unaffected).

## [0.84.42] — 2026-06-16

### Fixed

- **`hue` command now surfaces.** The command-row label builder's `switch` had no
  `case "hue"`, so it fell through to the `default` that returns `null` — the row
  was silently dropped and typing `hue` did nothing. Added the label/hint case
  (the backend + panel from v0.84.40 were already wired).

## [0.84.41] — 2026-06-16

### Changed

- **Dismiss now reverses the summon.** Closing the popup (Esc, or after running a
  command) plays a short accelerate-away exit — fade + drop + scale-down on the
  MD3 emphasized-accelerate curve — *before* the OS window hides, mirroring the
  spring entrance instead of snapping out. New `playExit` (reverse of
  `playEntrance`) in `lib/md3-motion.ts`; all frontend `hidePopup()` callers route
  through a wrapper that plays it first. Honors `prefers-reduced-motion` (resolves
  instantly → no added dismiss latency), and the Rust focus-loss/click-away path
  stays immediate on purpose.

## [0.84.40] — 2026-06-16

### Added

- **Philips Hue control (`hue` command).** Type `hue` to control your lamps
  inline in the preview column (same arrow-key model as `brightness`/`sound`):
  an **All lamps** master (on/off + brightness + colour) plus a row per lamp with
  on/off, brightness (←→), and **8 colour-preset swatches** (1–8) on colour-capable
  bulbs. First run pairs the bridge — **local SSDP discovery** (or manual IP) →
  press the bridge's link button → Connect. All traffic is **LAN-only plain HTTP**
  (no Philips cloud, no TLS); bridge IP + username persist in settings.
  - New `hue.rs` module (pure, unit-tested: `hex_to_rgb`, `rgb_to_xy`,
    `percent_to_bri`/`bri_to_percent`, `build_state_body`, link-button error
    mapping, light parsing) + `HuePanel.tsx`. IPC: `hue_status` · `hue_discover`
    · `hue_set_bridge_ip` · `hue_pair` · `hue_forget` · `hue_list_lights` ·
    `hue_set_light` · `hue_set_all`. Adds a minimal `ureq` HTTP dependency.
  - Documented in both READMEs + the in-app Features tab.

## [0.84.39] — 2026-06-16

### Docs

- **Audited every function and reconciled the docs.** Updated `README.md`,
  `README.de.md` and the in-app **Features** tab so they reflect the current
  feature set:
  - Added to the READMEs' "what it does" list: **screen recording**, **media
    tools** (social download + audio swap + trim), **audio-output picker**,
    **QR code**, **dev quick-tools**, **web-search bangs**, **BPM detector**, and
    the **unit/base/time converter**; expanded the power-commands line accordingly.
  - Corrected stale facts: the annotation editor now lists **9 tools** (was 5);
    **`reboot`/`shutdown`/`lock`/`mute` are cross-platform** (macOS · Windows ·
    Linux), not macOS-only — fixed in both READMEs and the in-app note; the
    multi-tab list now includes the **Features** tab.
  - Refreshed counts: **1158 tests (466 Rust + 692 frontend)**, **181 IPC
    commands**, and the dev-section test numbers.

### Added

- **Meme starter pack.** A curated set of **351 reaction GIFs (14 categories,
  ~126 MB)** for the `meme` picker now ships in the repo under [`memes/`](./memes)
  and as a downloadable **`inspector-rust-memes.zip`** release asset. Both READMEs
  gained a step-by-step install guide (extract to the default `~/My Drive/media/memes`
  path, or point Settings → Meme library at any folder).

## [0.84.38] — 2026-06-16

### Fixed (CI green)

- **Rust CI build failed on Linux** — `ddc-hi` (Linux DDC/CI brightness) pulls
  `udev` → `libudev-sys`, whose build needs `libudev-dev`. Added it to the CI
  workflow's apt install step.
- **Frontend lint failed CI** — two issues: `ScreenshotEditor`'s `TextInputOverlay`
  read `canvasRef.current` during render (`react-hooks/refs` error) — it now takes
  the ref object and reads the canvas geometry in a `useLayoutEffect` (positioned
  before paint, no flash); and a stale, unused `eslint-disable` directive in
  `useTauriEvent` was removed.

## [0.84.37] — 2026-06-16

### Added

- **Tab switches video / audio on a YouTube download suggestion.** When a YouTube
  `social` row is selected, **Tab** now flips the download target between
  **Download video** and **Download audio** (the selected one is highlighted), and
  **Enter** downloads the chosen one. The Enter path is routed through the preview
  bar so it shows the same progress animation as a click. Non-YouTube platforms
  (video-only) are unaffected. (`socialMode` + a run-signal in `App.tsx`;
  `SocialDownloadBar` becomes controllable.)

### Verified

- **`wakelock` / `caffeine` are enterable on every OS.** Neither command carries a
  platform gate, and the keep-awake backend has macOS (`caffeinate`), Windows
  (`SetThreadExecutionState` + F15 nudge) and Linux (`systemd-inhibit`) impls — so
  the same command triggers the equivalent logic everywhere. Locked in with a
  cross-OS `isCommandAvailable` regression test.

## [0.84.36] — 2026-06-16

### Added

- **Bruno net-pay result animates like the calculator.** The two **Netto / Monat**
  and **Netto / Jahr** headline rows now slot-machine-roll their digits and settle
  left→right (via the existing `AnimatedNumber`), re-rolling while you type the
  gross — exactly the calculator-result reveal. The other breakdown rows stay
  static so the panel doesn't get noisy. (`BrunoRow` was hoisted to module scope so
  the animated rows keep a stable identity and don't restart on unrelated renders.)
- **Opener switch is animated.** Cycling openers with **← / →** now slides the new
  opener in from the direction of the switch (from the right for *next*, from the
  left for *prev*) with a fade — a small MD3 carousel. The switch direction is
  tracked in `App.tsx` and carried on the opener entry; the preview keys the text
  on its value so each press replays the slide. New CSS keyframes
  `md3-opener-in-right` / `md3-opener-in-left`, `prefers-reduced-motion`-aware.

## [0.84.35] — 2026-06-16

### Fixed

- **`qr <text>` Enter → clean clipboard copy.** Pressing Enter on the QR command
  already put the PNG on the system clipboard, but the watcher then re-captured
  it as a second `[image W×H]` row next to the intended `[qr · …]` entry (its
  read-back PNG bytes differed from the frontend-canvas bytes, so the
  self-write fuse never matched). `qr_copy_png` now writes via the new
  `image_ops::write_clipboard_png_canonical`, which re-encodes through
  clipboard-rs's own PNG encoder and returns that **canonical** base64 — used
  for both the `mark_self_write` fuse and the stored history payload. Result:
  one clean QR entry, and the stored clip is byte-identical to what's on the
  clipboard (paste-ready).

## [0.84.34] — 2026-06-16

### Added

- **Animated download progress** in the preview panel. While a YouTube / Instagram /
  TikTok / Facebook clip is being fetched, the `SocialDownloadBar` now plays a
  Material 3 Expressive flourish — a bobbing download glyph inside two expanding
  accent rings, over a scrolling wavy indeterminate-progress line (`DownloadAnimation`,
  CSS keyframes `md3-dl-ring` / `md3-dl-icon` / `md3-dl-wave`) — instead of a plain
  spinner. Respects `prefers-reduced-motion`.

## [0.84.33] — 2026-06-16

### Docs & tests

- **README badges** refreshed + extended: corrected stale counts (IPC commands 166,
  events 26, Rust modules 51, global hotkeys 11, SQLite tables 5, popup tabs 5) and
  added **tests (1157 passing)**, **search-bar commands (57)**, a **media**
  (record · download · trim · swap) and a **Material 3 Expressive motion** badge.
- New **"Media tools"** prose section in `README.md` / `README.de.md` covering
  screen recording, audio swap, social download, and trim.
- **More unit tests** for the new media features: real-world social-URL variants +
  audio-mode flags + the cookie-fallback list (`social_dl`), faststart / lossless-
  audio / time formatting (`media_trim`), and extra `detectSocial` shapes (frontend).

## [0.84.32] — 2026-06-16

### Docs

Careful documentation pass: `docs/ai-prompts.md` updated to **27 prompts** with the
two new templates (`aifrontend`, `aibanana`) added to the table; every stale
"25 prompts" reference fixed across `README.md` / `README.de.md` (intro, badge,
heading, source-tree comments). The social-download feature note (README matrices
+ in-app Features tab) now mentions H.264 (QuickTime-playable) and the YouTube
browser-cookie fallback.

## [0.84.31] — 2026-06-16

### Fixed — YouTube "confirm you're not a bot" download failures

YouTube increasingly blocks anonymous downloads with an anti-bot check. The
downloader now retries automatically with **`--cookies-from-browser`** (Chrome →
Firefox → Brave → Edge; first that works wins) when it hits that gate, so a
download succeeds using your logged-in browser session. The first time, macOS may
prompt to allow reading Chrome's keychain cookie key — click Allow. (Safari is
skipped: macOS sandboxing blocks reading its cookie store without Full Disk
Access.)

## [0.84.30] — 2026-06-16

### Fixed — Instagram (and VP9) video download was unplayable on macOS

Instagram/TikTok/etc. serve **VP9** video, which can't be muxed into a playable
mp4 and which macOS QuickTime can't decode — so a "video" download came out
audio-only / errored. The downloader now **prefers H.264** (`-S
vcodec:h264,res,acodec:m4a`); yt-dlp picks the H.264 rendition when one exists
(e.g. Instagram's combined format) → a Mac-playable mp4, no re-encode. Verified
on a real Instagram reel (h264 + aac).

### Docs

Thoroughly refreshed `README.md` + `README.de.md`: screen recording, audio swap,
social download, trim, brightness/sound/clean commands, dev-tools, web-search
bangs, QR, second clipboard hotkey, MD3 motion, the calc reveal, encrypted
backups, and the new hotkeys; AI-prompt count 25 → 27.

## [0.84.29] — 2026-06-16

### Fixed — social download: wrong file timestamp + YouTube SABR failures

- The downloaded file now gets the **download time**, not the video's upload date
  (`--no-mtime`). yt-dlp's default stamps the file with the metadata timestamp, so
  a download of an old video sorted to the wrong place when you sort Downloads by
  date — it now appears at the top as expected.
- Work around YouTube's new **"SABR streaming"** restriction (`--extractor-args
  youtube:player_client=default,ios,web_safari`) — without it, many videos failed
  with "Requested format is not available". Verified: both audio and video now
  download. Files save to `~/Downloads` (unchanged).

## [0.84.28] — 2026-06-16

### Added — social-media download + trim command

- **Download social media** (YouTube / Instagram / TikTok / Facebook via yt-dlp).
  IR auto-detects a social URL — in a copied clip **or** typed/pasted into the
  search bar (query params like `&list=…&index=…` are kept) — and the preview
  offers **Download video** (all platforms) + **Download audio** (YouTube only);
  files land in `~/Downloads` and are revealed. Needs yt-dlp (install hint shown
  if missing). URLs are scheme-checked + `--`-guarded against argv injection.
- **Trim** (`trim` search-bar command). Pick a local audio/video file, set
  start/end, and cut it **lossless & fast** (`-c copy`, keyframe-snapped) or
  **frame-accurate** (re-encode) in an overlay; saves a sibling `<name>-trim.<ext>`.

The platform detector, yt-dlp arg builder, and trim arg builders are pure and
unit-tested; the trim filter graphs are verified end-to-end.

## [0.84.27] — 2026-06-16

### Changed — calculator input is highlighted + animated like a command

Using the calculator/converter now feels as "active" as a keyword command: the
search input turns **rose** with a pulsing calculator icon while computing, and
the result row gets the same reddish accent + entrance/icon-pop animation as the
command rows (previously it stayed neutral). The calc row's React key was made
stable so the animation fires once when the result appears, not on every keystroke.

## [0.84.26] — 2026-06-16

### Added — two new curated AI-prompt snippets

Added two prompt templates to the seeded AI-prompt library (now 27):
`aifrontend` — an "AAA premium frontend" Material 3 Expressive design brief; and
`aibanana` — an agent pipeline to auto-generate a creative Open Graph thumbnail
with Nano Banana (Gemini image API). Type the abbreviation in the popup to expand
the full prompt. Both ship in `seed/ai_prompts.json` (fresh installs) and were
added to the existing database; the Features tab lists them.

## [0.84.25] — 2026-06-16

### Fixed — screen-recording audio: de-click the residual crackle

Diagnosed the remaining crackle precisely: the capture path is silent-clean, but
system audio captured through a BlackHole loopback clicks because the playing app
and ffmpeg read/write the virtual device on **different clocks** (periodic
over/underruns). The stop-time audio post-process now always runs `adeclick` —
which removes the impulse noise and, verified, leaves clean audio untouched (a
pristine sine stays crest 1.414), so it's safe for mic recordings too — plus the
existing `atempo` time-stretch when needed, in one re-encode (256 kbps / 48 kHz).
Measured: the worst click jumps roughly halved. (A complete fix for loopback
crackle would need native ScreenCaptureKit capture — a larger, macOS-only change.)

## [0.84.24] — 2026-06-16

### Fixed — screen-recording audio quality (low bitrate / crackle)

Recorded audio was poor and crackly because ffmpeg's native AAC encoder, with no
explicit bitrate, defaulted to a very low rate (~62 kbps measured) — which sounds
like artefacts/crackle on music and system audio. Every audio path (and the
`atempo` sync re-encode, which would otherwise silently downgrade it again) now
encodes at **256 kbps AAC** at a standardised **48 kHz**, and the avfoundation /
dshow / pulse capture inputs get a generous **`-thread_queue_size 1024`** so the
capture doesn't drop packets (clicks) under load. Measured: the audio bitrate
went from ~62 kbps to a proper 256/170 kbps; no encoder warnings.

## [0.84.23] — 2026-06-16

### Security — audio-swap YouTube URL hardening

Hardened the `yt-dlp` invocation against argv flag-smuggling: the audio-swap
overlay's YouTube field could otherwise pass a value starting with `-` straight
to yt-dlp as an **option** (yt-dlp has dangerous flags like `--exec`).
`download_youtube_audio` now rejects any URL that doesn't start with `http://` or
`https://` before spawning, and `build_ytdlp_args` inserts a `--` end-of-options
guard immediately before the URL. Unit-tested.

## [0.84.22] — 2026-06-16

### Added — replace / overlay a video's audio (`Ctrl+Shift+Alt+M`)

Select a video in Finder and press **`Ctrl+Shift+Alt+M`** to open an overlay that
swaps or layers in a new audio track:

- **Audio source:** a local file (native open dialog) or a **YouTube track**
  downloaded via `yt-dlp` (`-x --audio-format m4a`; found on PATH like ffmpeg, with
  an install hint if missing).
- **Placement:** set the **start position** in the video and optionally **trim** the
  audio (in/out) with sliders.
- **Mode:** **Replace** (drop the original audio; the new audio plays from the start
  position, silence elsewhere) or **Mix** (keep the original and overlay the new
  audio, with volume sliders for each).
- Output is a non-destructive sibling **`<name>-audioswap.mp4`** (video stream-copied,
  so it's fast and lossless — only the audio is re-encoded), revealed in Finder.

Needs ffmpeg (and yt-dlp for the YouTube option). The ffmpeg/yt-dlp argument
builders are pure and unit-tested; the filter graphs are verified end-to-end.
macOS-first (Finder selection); the overlay also lets you pick the video manually.

## [0.84.21] — 2026-06-16

### Fixed — screen recording: system audio now actually records (macOS)

macOS avfoundation can only *capture* a loopback device (BlackHole), and it's
silent unless the system **output** is routed through that loopback — so
recordings with "System" audio came out silent even with BlackHole installed,
because the default output was the plain speakers.

The recorder now arranges this automatically: when you record with system audio,
it checks whether the default output already routes to a loopback and, if not,
**temporarily switches the default output to a Multi-Output device that contains
both the loopback and a real output** (so the audio is captured *and* still
audible), then **restores the original output when the recording stops**. The
suitable device is found by inspecting each output's CoreAudio aggregate
sub-device list for a BlackHole/loopback member — no guessing. Verified
end-to-end: the captured BlackHole track went from −91 dB (silence) to −18 dB
(real audio) with the auto-switch.

If no Multi-Output device containing a loopback exists, recording proceeds as
before (the system track is silent) and a warning is logged — set one up in
Audio MIDI Setup (BlackHole + your speakers) and it'll be picked up automatically.

## [0.84.20] — 2026-06-16

### Added — calculator result "slot-machine" reveal

The calculator's big result (in the preview pane) now spins like a slot machine
before locking in. For ~0.5 s the digit characters roll through random values,
then settle **left→right** in a cascade, finishing with a spring "pop" + accent
flash the instant the final value locks. Only digits spin — signs, decimal
points, separators, hex/unit letters (`0xff`, `5 km`) and dates stay legible, so
it works for every result type.

The settle deadline is pushed forward on each keystroke, so the digits keep
rolling *while you type the expression* and lock in 0.5 s after you stop —
smooth at any typing speed, no restart flicker. Honours **prefers-reduced-motion**
(renders the value instantly). The per-frame roll/cascade math (`lib/scramble.ts`)
is pure and unit-tested.

## [0.84.19] — 2026-06-15

### Added — more Material 3 Expressive motion (focus: custom commands)

Extended the motion layer, especially around the keyword-triggered custom
commands (the reddish/rose rows):

- **Command rows** fade in when they surface as you type (opacity-only — the row
  carries the virtual list's transform, so animating transform there would fight
  the virtualizer). The `command` row's React key was made stable (no longer keyed
  on the raw input) so typing an argument updates it in place instead of
  remounting — the entrance fires once when the command appears, not per keystroke.
- **Selected command icon** does a one-shot spring "pop" — a small *ready to run*
  affordance that re-fires each time the row is re-selected.
- **Command-mode takeovers** now spring in: the **2FA** overlay (`2fa`), the **BPM**
  detector (`bpm`), and the inline **brightness** / **sound** panels scale in with
  the MD3 pop-in instead of a plain fade.

All of it still honours **prefers-reduced-motion**.

## [0.84.18] — 2026-06-15

### Added — Material 3 Expressive motion

Introduced a Material Design 3 *Expressive* motion layer at the app's key
interaction points, tuned to stay snappy for a keyboard-first launcher:

- **Popup open** — a real spring "pop-in" (the spring's overshoot/bounce is
  simulated and baked into the keyframes, played via the Web Animations API so
  it re-triggers on every open) using the MD3 *expressive spatial* token.
- **Tab switch** — content fades + slides in on the emphasized-decelerate curve.
- **Tab buttons** — press scales them down; the active tab rests slightly
  enlarged and pops in with a small overshoot.
- **Inline banners** (paste/permission/timer alerts) — drop in from the top.
- **Colour-picker modal** — springy scale-in with a fading backdrop.
- **Action buttons** (preview pane: cut-out, save, recolour, copy, transforms,
  smart actions, regenerate) — tactile press feedback.

Motion tokens (the MD3 easing curves + duration scale) are shared as CSS custom
properties; the spring token table + the second-order spring simulator that
generates the entrance keyframes live in `lib/md3-motion.ts` and are unit-tested
(overshoot for under-damped springs, no overshoot for critically-damped effects
springs, faster settle for stiffer springs). All of it honours the OS
**prefers-reduced-motion** setting.

## [0.84.17] — 2026-06-15

### Changed — build tooling: `target/` no longer balloons

The Cargo build dir had grown to ~32 GB. `scripts/install-macos.sh` now self-cleans
after a successful install (the app is already in `/Applications`, so `target/` is
disposable): it deletes `target/debug` (dev-server artifacts, never needed for a
release install — the biggest hog if `pnpm dev:macos` was ever run), keeps only the
newest `.dmg`, and runs a one-off `cargo clean` if `target/` is past a size cap
(`IR_TARGET_CAP_GB`, default 12 GB; `0` disables) — needed because Cargo never
garbage-collects the rlibs of *old* dependency versions in `release/deps`, which
creep up over many builds. The release build cache is otherwise kept so normal
rebuilds stay fast/incremental. (App behaviour unchanged.)

The script is also **self-healing**: if `node_modules` is missing (a disk cleaner
can wipe it), it runs `pnpm install` before building instead of failing with
`tauri: command not found`.

## [0.84.16] — 2026-06-14

### Fixed — popup overlay loads slowly (huge perf win)

The popup felt slow to open because every show (and every clipboard change)
fetched the **full** history — including the multi-MB base64 PNG of every image
clip — decrypted each, JSON-serialised it, and marshalled it all across the
IPC boundary into the webview. On a real library that was **~143 MB** of image
blobs the list never even renders (image rows show an icon, not the bitmap).

The history-list query now omits the image blob (`db::list_slim`): the same
real library drops from **142.6 MB → 2.1 MB** per fetch (~68×). When an image
clip is selected, the preview fetches its pixels on demand by id (`get_clip`);
paste, cut-out, save and recolor already worked by id, so nothing else changed.
The full-payload query (`db::list`) is unchanged and still used by the backup
export, which needs every byte. Measured on the maintainer's Mac; the native
window-show path was already fast (6–16 ms in the logs) — the lag was entirely
this payload.

## [0.84.15] — 2026-06-14

### Changed — BPM detector: premium beat-reactive visualization

Replaced the BPM detector's plain number + two progress bars with a full
beat-reactive `<canvas>` animation. A second AnalyserNode taps the *raw* mic
(the detection chain stays bandpassed to the kick band) to drive a mirrored,
slowly-rotating **spectrum ring** with an accent→white gradient and additive
bloom; each detected beat fires an expanding **shockwave** and a **particle
burst** sized by the kick intensity, a **core orb** breathes with the bass and
springs on the beat, a **confidence arc** sweeps rose→amber→emerald, and the
hero BPM number glows brighter on every beat. All colors come from the active
theme and update live on a theme switch.

Also a performance win: the animation is drawn from a `requestAnimationFrame`
loop reading refs — **no React re-render per frame** (the old version called
`setState` 60×/s); only a throttled ~7 Hz update drives the top-bar level label.
The pure visual helpers (`lib/bpm-visual.ts`: log-spaced spectrum binning,
attack/release bar smoothing, color mixing, easing) are unit-tested.

## [0.84.14] — 2026-06-14

### Fixed — screen recording: mic audio plays too fast / silent tail (the real fix)

Definitively diagnosed and corrected the recording-audio desync that 0.84.12 and
0.84.13 only chased. The root cause: **avfoundation systematically under-delivers
audio samples.** A capture whose *video* spans N seconds (steady CFR frames) ends
up with only ~85–90 % of `N × sample_rate` audio samples — verified empirically (a
real 9.27 s recording held just 8.14 s of actual samples). The samples are
continuous (no silence gaps), so the audio is *time-compressed*: it plays ~1.15×
too fast and runs out before the video ends.

The trap that defeated the earlier attempts: the MP4 muxer writes **stretched PTS**
for the under-delivered audio, so the audio stream's reported `duration` metadata
reads ≈ the video length (a lie). The ground truth is the decoded **sample count**
(`astats`), which is immune to PTS.

The fix measures each finished recording (true audio sample count vs. video
duration) and, when they diverge by more than 2 %, re-syncs with a single
pitch-preserving `atempo` stretch (video stream copied untouched, no inline
resampler → no stutter/crackle). The correction factor is computed **per recording**
(the shortfall varies per run), and the pass is a no-op when audio is already in
sync — so it's safe on every platform (Windows/Linux capture paths that don't
under-deliver simply skip it). Verified: the 8.14 s-of-audio / 9.27 s-of-video clip
came out with audio filling the full 9.27 s, A/V in sync. The pure ratio math
(`atempo_ratio`) is unit-tested.

## [0.84.13] — 2026-06-14

### Fixed — recording audio stutter/crackle (regression from 0.84.12)

0.84.12 added `aresample=async=1` to "stretch" the mic audio to the video
length. But a WAV silence-scan showed avfoundation's captured audio is actually
**continuous** (no real dropouts — the apparent shortfall is just irregular
packet timestamps), so the resampler was needlessly resampling clean audio and
introduced stutter/crackle. The resampler is **removed** from all paths. The
single-input case (mic shares the screen-capture input's clock) already matches
the video length; the two-input system+mic mix keeps only `amix … ,apad` +
`-shortest` (silence-pad to the video length, no resampling), so a short/silent
loopback still can't truncate the track. Verified: matched audio/video durations
with no resampling.

## [0.84.12] — 2026-06-14

### Fixed — screen recording: mic audio played too fast / silent tail; A/V sync

avfoundation delivers audio slightly slower than wall-clock, so the recorded
audio came out ~10% short of the video — it played too fast and the end of the
clip had no sound. Every audio path now runs through `aresample=async=1:first_pts=0`,
which pads/aligns the audio to the capture timeline (verified: an 8 s capture
went from ~7.1 s of audio to a full 8.0 s). The system+mic mix additionally uses
`amix … ,apad` + `-shortest` so a short or silent input (e.g. an unrouted
loopback) can't truncate the track. Applied to macOS/Windows/Linux builders.

**System audio note:** capturing system audio on macOS requires the output to
be routed through a loopback (BlackHole) — e.g. a Multi-Output Device combining
your speakers + BlackHole, or using Background Music as the output. With output
set directly to speakers, BlackHole receives nothing and the system track is
silent (a macOS limitation, not a recorder bug).

## [0.84.11] — 2026-06-14

### Fixed — abbreviation hotkey (Alt+1) opened the popup instead of expanding

In a terminal, the buffer-backed `try_hotkey_expand` is what expands (the
AX/clipboard path can't, and falls back to opening the popup). It was failing
because the passive keystroke monitor's tap only treated **Cmd/Ctrl**-modified
keys as non-text — **Option/Alt was not checked**, so the `Alt+1` keypress
itself was decoded as a character and appended to the tracked buffer, clobbering
the abbreviation's suffix right before the hotkey read it. The tap now leaves
the buffer untouched for Option/Alt-modified keys, so the hotkey expands the
abbreviation you just typed (in terminals too). Added breadcrumb logs to
`try_hotkey_expand` for future diagnosis.

## [0.84.10] — 2026-06-14

### Fixed — deadlock that froze the whole app (no hotkeys after using the recorder)

A process sample (via the new logging + `sample`) pinned it exactly: the global
Esc-cancel added in 0.84.7 called `global_shortcut().unregister`/`.on_shortcut`
**inside `screen_record_open_overlay`**. When that runs from the record hotkey,
it executes within the global-shortcut event handler, which holds the plugin's
manager mutex — so registering/unregistering there re-entered the same mutex and
**deadlocked the main thread**. After triggering the screen recorder once, the
main run loop was hung forever: no global hotkey fired again (Ctrl+Space,
Ctrl+Shift+V did nothing), and the app beach-balled. Fix: arm the global Esc on
a worker thread, which waits for the handler to release the mutex instead of
re-entering it. The recorder + all hotkeys keep working.

## [0.84.9] — 2026-06-13

### Added — persistent file logging + crash capture

Bundled builds had no terminal, so all `tracing` output was lost and field
hangs/crashes were undiagnosable. Now the app writes a **daily-rolling log
file** to `<data dir>/InspectorRust/logs/inspector-rust.log` (macOS:
`~/Library/Application Support/InspectorRust/logs/`) in addition to stderr, at
`info` by default (`RUST_LOG` overrides). A **panic hook** records crashes — with
thread + source location — to both the rolling log and a dedicated `crash.log`
written synchronously so the trace survives an immediate abort. Key
interactions (popup show/hide, hotkeys, recording, etc.) are logged as
breadcrumbs. New `logging` module; `tracing-appender` dependency.

## [0.84.8] — 2026-06-13

### Fixed — popup (Ctrl+Space) opened on the wrong monitor

`show_and_position` resolved the cursor's monitor via `pick_cursor_monitor`,
which used `WebviewWindow::cursor_position()` — stale on the popup window (it
only refreshes when that window receives a mouse event). So when the cursor was
on a secondary monitor, the popup centered on the **primary** and looked like
"Ctrl+Space doesn't open" (it was appearing on another display). `pick_cursor_monitor`
now uses the same global cursor query (`CGEventGetLocation`, point-space /
mixed-DPI aware) the screenshot preview and record overlay use, so the popup
opens on the monitor the cursor is actually on. Verified the show/toggle path
itself is healthy (a clean launch + one toggle puts the popup on screen).

## [0.84.7] — 2026-06-13

### Fixed — recorder region selection on a secondary monitor (root cause)

The real bug: `screen_record_open_overlay` picked the cursor's monitor with
`WebviewWindow::cursor_position()`, which on a **freshly-built** window is stale
(it only updates once that window receives a mouse event) — so it always
resolved to the primary monitor, and the overlay never moved to the secondary.
Now it uses the same **global** cursor query the screenshot preview uses
(`pick_cursor_monitor_globally` → `CGEventGetLocation`, point-space bounds-check
that handles mixed-DPI). The overlay geometry is also **re-applied ~90 ms after
show** because `set_size(PhysicalSize)` converts through the window's current
scale factor, which lags a move to a different-scale display (Retina ↔
non-Retina) and would otherwise leave the overlay half/double sized.

### Added — Esc aborts region selection globally

Esc now cancels the recording region selection from anywhere via a temporary
**global Esc shortcut** registered while the overlay is open (disarmed on
cancel / record-start) — you no longer have to click into the transparent,
focus-less overlay first. (Screenshot region selection on macOS already cancels
with Esc natively via `screencapture -i`.)

## [0.84.6] — 2026-06-13

### Fixed — recorder selection on a secondary monitor (mixed-DPI)

v0.84.5 made the select overlay span the whole virtual desktop, but on macOS a
single window can't reliably span monitors with different scale factors (a
Retina primary + a non-Retina external): the overlay only partially covered the
secondary screen. The overlay now covers **the monitor under the cursor**,
sized from that one monitor's self-consistent physical position+size — so the
selection fills the whole screen on any monitor. Move the cursor to the screen
you want before triggering. (The region is still mapped to the correct display
for capture, as in 0.84.5.)

## [0.84.5] — 2026-06-13

### Fixed — screen recorder: select a region on any monitor

The region selection couldn't reach all monitors, and a region wasn't mapped to
the right display. Now:

- The select overlay covers the **entire virtual desktop** (bounding box of all
  monitors, re-applied after `show` for macOS reliability), so the marquee can
  be drawn on any screen.
- The selected region is converted to **absolute virtual-desktop coordinates**
  (overlay window position + marquee). Windows (`gdigrab`) and Linux (`x11grab`)
  capture the whole desktop with absolute offsets, so any monitor records
  directly.
- macOS `avfoundation` records one display at a time, so the region is mapped to
  the display it lands on (CoreGraphics `CGGetActiveDisplayList`/`CGDisplayBounds`
  + the unit-tested `pick_display_for_region`), that display's `Capture screen N`
  device is selected, and the crop is taken relative to that display. Single-
  monitor behaviour is unchanged. (Mixed-DPI multi-monitor layouts assume a
  uniform scale factor and may be slightly off; macOS multi-display capture is
  runtime-unverified on this build host.)

## [0.84.4] — 2026-06-13

### Fixed — edited screenshots vanished from Downloads after saving

`editor_save` wrote the annotated PNG to `~/Downloads`, then re-pointed the
preview's pending entry at that file and re-showed the preview. Dismissing the
preview (its Close button, Pin-to-screen, or auto-hide) runs
`screenshot_preview_discard`, which `remove_file`d the pending path — so the
just-saved Downloads file got deleted moments later. Edited screenshots now
persist: `Pending` carries a `saved` flag (true once the file lives in
Downloads), discard only deletes unsaved temp captures in the cache dir, and
re-saving an already-saved file no longer needlessly renames it.

## [0.84.3] — 2026-06-13

### Fixed — `freeze` (input lock) only worked once per session

The macOS input-lock event tap was enabled exactly once (inside the
install-guarded path) and the callback didn't handle the OS disabling it.
macOS auto-disables a `CGEventTap` on callback-timeout / heavy user input
(`kCGEventTapDisabledBy{Timeout,UserInput}`), and a disabled tap stays dead
until `CGEventTapEnable(true)` is called again — so `freeze` locked the first
time but, after unlocking, every later invocation flipped the lock flag on yet
intercepted nothing. Fix: the tap port is now remembered (`TAP_PORT`) and
**re-enabled on every `start_input_lock`**, plus the callback re-arms the tap
when it receives a disable event. Locking now works on every invocation.

## [0.84.2] — 2026-06-13

### Performance — faster launch + snappier popup open

- **App init no longer blocks on the app-launcher scan.** The startup `setup`
  closure ran `app_launcher::scan()` synchronously (a ~20-100 ms walk of the
  app directories), delaying when the app — and the popup hotkey — became
  ready. The scan now runs on a background thread and fills the (already-managed,
  initially-empty) index when done; `refresh_apps` still re-triggers it.
- **The popup opens without the corner-flash-then-snap.** `show_and_position`
  parked the hidden window at a quarter-monitor offset, showed it, then moved
  it to centre — so the window visibly appeared off-centre and jumped. It now
  parks at the final centred position whenever the window size is already known
  (every open after the first), so it appears directly in place; the post-show
  clamp still corrects the first-ever open.

## [0.84.1] — 2026-06-13

### Changed — per-OS command gating + frontend performance

- **Commands gate by platform.** A `CommandSpec` can declare which OSes it works
  on; `isCommandAvailable` filters both the runnable command and the suggestion
  list (App.tsx). Commands whose backend doesn't exist on the current OS no
  longer surface — `freeze` only on macOS; `touch`/`mkdir`/`terminal`/`md2pdf`
  only on macOS + Windows — so the user can't trigger a guaranteed failure. On
  macOS nothing changes (every command is available). The pure parsers stay
  platform-agnostic (unit-tested); gating is render-layer only.

### Performance

- **`combined` list is memoised** (App.tsx) — it was rebuilt on every render
  (incl. unrelated state like toasts / focus), handing a fresh array to the
  history list + virtualizer each time. Now recomputes only when the list
  actually changes.
- **`parseCommand` runs once per keystroke, not three times** — `appEntry` and
  `pwgenEntry` reuse the memoised `parsedCommand` instead of re-parsing.
- **PreviewPanel image `src` + themed HTML `srcDoc` are memoised** on the entry,
  so the multi-MB base64 concat and the `getComputedStyle` + template assembly
  no longer run on every parent render — only when the selection changes.
- **Color preview copies via the Tauri clipboard plugin** instead of
  `navigator.clipboard` (which can fail silently in the WKWebView).
- **BpmDetector UI strings translated to English** (the rest of the app is EN).

## [0.84.0] — 2026-06-13

### Added — cross-platform feature parity (Windows + Linux)

Features that were macOS-only / stubs now have real Windows and/or Linux
implementations. macOS is unchanged; the new Windows paths are **compile-clean
but runtime-unverified**, the Linux paths are testable on a Linux box (pure
arg/parser logic is unit-tested on every platform).

- **`kill` works on Windows.** `kill_process_by_pid` now uses `sysinfo`'s
  cross-platform kill (Windows `TerminateProcess`) instead of a stub — the kill
  picker's action actually terminates on Windows.
- **Linux system commands.** `reboot` → `systemctl reboot`, `shutdown` →
  `systemctl poweroff`, `lock` → `loginctl lock-session` (with
  `xdg-screensaver` / GNOME / Cinnamon fallbacks), `mute` + volume → `wpctl`
  (PipeWire) then `pactl` (PulseAudio). Each tries a list of tools and reports
  which it attempted on failure.
- **Linux audio output picker (`sound`/`audio`).** Lists sinks via `pactl list
  sinks`, reads the default from `pactl get-default-sink`, switches with
  `pactl set-default-sink` (works on PipeWire via pipewire-pulse). Sink parser
  is pure + unit-tested.
- **Linux wakelock under Wayland.** A logind idle+sleep inhibitor
  (`systemd-inhibit … sleep infinity`) is now the primary keep-awake on Linux —
  it actually prevents idle/lock/sleep under Wayland, where the old cursor
  jiggle was a silent no-op. The jiggle remains a complement on X11.
- **Cross-platform timer notifications.** A timer firing while the popup is
  hidden now shows a real OS notification + sound on **Linux** (`notify-send` +
  `canberra-gtk-play`/`paplay`) and **Windows** (WinRT toast + system sound via
  PowerShell), not just macOS.
- **App launcher on Windows + Linux.** Linux scans XDG `.desktop` entries
  (`/usr/share/applications`, `~/.local/share/applications`, Flatpak exports;
  honours `Hidden`/`NoDisplay`/`Type`) and launches via `gtk-launch` (Exec
  fallback). Windows scans the Start-Menu `.lnk` shortcuts and launches via the
  shell. Desktop-entry parsers are pure + unit-tested.
- **Linux screen recording.** ffmpeg `x11grab` (region via `-video_size` +
  offset) + PulseAudio (default-sink monitor for system, default source for
  mic, mic gain-boosted, `amix` for both). Arg-builder is pure + unit-tested.
  X11 / XWayland only; a pure-Wayland session without XWayland gets a clear
  error.

## [0.83.1] — 2026-06-13

### Fixed — audit-driven correctness & resource-safety pass

A code audit surfaced several real bugs (independent of platform); all fixed,
all green on macOS (`cargo test` + `pnpm test`):

- **Screen-record pause no longer blocks for up to 5 s.** `screen_record::pause`
  held the session mutex across `finalize_child` (which waits up to 5 s for the
  MP4 trailer to flush), stalling any concurrent `resume`/`stop`/`is_recording`.
  It now takes the child out under the lock, finalizes with the lock released,
  then re-locks briefly — the same pattern `stop` already used.
- **No more UI freeze on text-expansion.** `trigger_expand_at_cursor` /
  `diagnose_expand_at_cursor` ran a 250 ms focus-settle `sleep` *inside* the
  main-thread closure, freezing the AppKit run loop on every expansion / "Test
  now". The sleep now runs on a worker thread; only the enigo synthesis is
  dispatched to the main thread.
- **No startup panic on a missing tray icon.** The tray builder `.unwrap()`-ed
  the default window icon; a stripped/misconfigured bundle would panic at launch.
  It now falls back to an icon-less tray with a warning.
- **Clipboard auto-clear no longer accumulates threads.** The per-copy timer
  slept the full (up to 3600 s) window; under rapid copying that piled up
  sleeping threads. It now sleeps in 1 s chunks and exits within ~1 s once a
  newer copy supersedes it.
- **OCR / text-transform history failures are logged, not swallowed.**
  `db::upsert_clip` errors were discarded with `let _ =`, silently losing the
  history entry; they now `warn!`.
- **Windows auto-expand hook can recover.** If `SetWindowsHookExW` failed, the
  `THREAD_STARTED` flag stayed set and every later `install()` silently no-op'd;
  the flag now resets on failure so a retry can re-install. *(Windows
  runtime-unverified.)*
- **Orphan-cleanup `pkill` constrained to ffmpeg** (`ffmpeg.*InspectorRust/recordings`)
  so it can't match an unrelated process referencing that path.
- **Frontend listener & timer leaks.** Five Tauri event listeners
  (`usePauseOnPopupHidden`, `ScreenshotPreview`, `HistoryList`,
  `ColorPickerModal`, `StatusToast`) could orphan if the component unmounted
  before `listen()` resolved — now guarded with a `cancelled` flag. The
  `HistoryItem` "Saved!" timeout and `BrightnessPanel` debounce timers are now
  cleared on unmount. `ScreenshotPreview`'s 200 ms cursor poll only runs while a
  shot is staged. `RecordOverlay` re-arms its one-shot start guard so a retry
  after an ffmpeg error actually records.
- **Windows recording graceful-stop** via `CTRL+BREAK` to ffmpeg's own process
  group (`CREATE_NEW_PROCESS_GROUP`) so the MP4 trailer flushes cleanly on stop.
  *(Windows runtime-unverified.)*

## [0.83.0] — 2026-06-09

### Added — second, configurable "clipboard history" hotkey

The popup can now be opened by a **second global shortcut** (default
**`Ctrl+Shift+V`**) in addition to the main `Ctrl+Space`, so you can bind a
dedicated clipboard-history key. Both hotkeys are now configurable in
**Settings**: *Popup hotkey* (existing) + the new *Clipboard-history hotkey*
(with presets, Reset, and a Disable button — an empty value turns the second
hotkey off). Both are validated against each other and the reserved global
shortcuts. The **Features tab** now names them clearly ("Open app / clipboard
history" + "Clipboard history (2nd hotkey)", shown only when set) and loads the
second hotkey live. IPC: `get_/set_/get_default_history_hotkey`.

## [0.82.8] — 2026-06-09

### Fixed — recording played too fast + mic too quiet

- **Video timebase locked to CFR (`-r 30`).** The avfoundation screen input
  reports an undefined "1000k fps" nominal rate (it's event-driven), leaving the
  output with an irregular timebase that can play back too fast in some players
  and makes the pause/resume concat unreliable. Forcing constant 30 fps on the
  output gives real-time playback and clean concatenation. (In controlled tests
  the raw capture already measured real-time — the deficit was avfoundation
  startup latency — but the CFR lock removes the irregular-timebase failure mode
  and is the standard fix.)
- **Mic boosted +10 dB.** macOS built-in mics record well below line level
  (measured), so the mic input now gets a `+10 dB` gain (`volume=`), applied only
  to the microphone — system/loopback audio is left at its proper level. Works
  for mic-only and the system+mic mix.

## [0.82.7] — 2026-06-09

### Added — `audio` as an alias for `sound`

Typing **`audio`** now opens the same output-device picker as `sound` (hidden
alias, so it doesn't clutter the autocomplete list).

## [0.82.6] — 2026-06-09

### Verified + clarified — recording audio

Tested the macOS audio paths end-to-end (3 s captures + ffprobe/volumedetect):
**mic** records real audio (aac 48 kHz; measured signal, not silent) and **both**
mixes correctly via `amix` (mic audible in the output). **System audio** produces
a valid stream but is **silent unless the system output is actually routed
through the loopback device** (BlackHole is a virtual cable — it only carries
what's sent to it; use a Multi-Output Device). That's inherent to
avfoundation/ffmpeg system-audio capture, not a bug. The record overlay's hint
now spells this out so "System audio → silence" isn't mistaken for a failure.

## [0.82.5] — 2026-06-09

### Fixed — Windows orphan-ffmpeg cleanup was broken

The v0.82.4 Windows branch of `cleanup_orphans` used `taskkill` with a
`WINDOWTITLE` filter — ffmpeg console processes have no window title matching our
cache path, and the marker used `/` not `\`, so it matched nothing. Rewrote it to
PowerShell, killing any `ffmpeg.exe` whose `CommandLine` references our cache
(separator-agnostic `*InspectorRust*recordings*`), with `CREATE_NO_WINDOW` so no
console flashes. Compile-validated for `x86_64-pc-windows-gnu`; still
runtime-unverified on a real Windows box (like the rest of the Windows record
path).

## [0.82.4] — 2026-06-09

### Fixed — Stop/Pause/Resume froze the UI; orphaned ffmpeg ate CPU

- **UI froze, buttons didn't respond.** `stop`/`pause`/`resume`/`start` were
  synchronous `#[tauri::command]`s, which Tauri runs **on the main thread**. Each
  blocks for seconds (ffmpeg finalize waits up to 5 s, device re-listing ~0.5 s,
  lossless concat), freezing the whole UI so Stop/Pause/Resume appeared dead.
  They're now `async`, so Tauri runs them off the main thread — the bar stays
  responsive.
- **Orphaned recording ffmpeg.** When a stop failed (or the app crashed), the
  ffmpeg child kept capturing at high CPU forever (the "bad performance"). Added
  `screen_record::cleanup_orphans()` at startup — it kills any ffmpeg writing to
  our segment cache and clears stale segments (matched by our cache path, so it's
  unambiguously ours), mirroring the wakelock orphan-reaper.

## [0.82.3] — 2026-06-09

### Fixed — recording stop bar was hidden behind the Dock

The stop bar was positioned against the full monitor height, so its bottom-centre
spot sat behind the macOS Dock. It's now placed against the monitor's **work
area** (`Monitor::work_area()`, which excludes the Dock + menu bar), 12 pt above
the bottom edge of the visible region.

## [0.82.2] — 2026-06-09

### Fixed — recording never actually started (the *real* real cause)

The stop bar wasn't appearing because **the recording never started** — a
frontend bug in the countdown overlay. When the countdown hit 0, the same
`useEffect` both did `setPhase("starting")` and scheduled the
`setTimeout(beginRecording, 150)`; because `phase` is in that effect's deps,
`setPhase` tore the effect down and ran its cleanup (`clearTimeout`) **before
the timer fired**, so `beginRecording` (hence `startScreenRecord`) was never
called and the overlay sat invisible in the "starting" phase. Split into two
effects — a countdown ticker and a one-shot start guarded by a ref — so the
recording reliably starts and the stop bar appears. (The v0.82.1 worker-thread
build fix is still correct and stays.)

## [0.82.1] — 2026-06-09

### Fixed — recording stop bar STILL never appeared (the real cause)

The v0.82.0 fix was wrong: it dispatched the stop-bar window build to the main
thread, but a synchronous `#[tauri::command]` already runs **on** the main
thread, and calling `WebviewWindowBuilder::build()` there **deadlocks** (the
build needs the main-thread event loop to pump, but the command is blocking it).
The stop bar is now built from a **worker thread** (`std::thread::spawn`), the
same proven pattern as the screenshot editor/preview — Tauri then marshals the
window creation onto the event loop cleanly. The overlay is still closed on the
main thread (closing isn't a build, so it's safe).

## [0.82.0] — 2026-06-09

### Fixed — recording stop bar never appeared

The floating stop bar was built from a Tauri command-worker thread; on macOS,
creating an `NSWindow`/webview off the main thread is unreliable, so it silently
never showed. Window open/close for the recording flow now runs on the **main
thread** (`run_on_main_thread`), so the bar appears reliably.

### Added — pause / resume a recording

The floating bar now has a **Pause/Resume** button next to **Stop**, and the
elapsed timer freezes while paused. Because ffmpeg can't truly pause a live
capture, pause is implemented as **segment + concat**: each contiguous run is a
temp segment; Stop concatenates them losslessly (`-c copy`, no re-encode) into
the final MP4. A never-paused recording is just moved to the output (no concat).

### Changed — record hotkey is now `Ctrl+Shift+Alt+S` (⌃⇧⌥S)

Was `Ctrl+Shift+R`. The extra Alt keeps it clearly distinct from `Ctrl+Shift+S`
(screenshot region).

## [0.81.1] — 2026-06-09

### Fixed — `meme` command found nothing on Windows; meme folder now configurable

The meme library path was a hard-coded macOS path (`~/My
Drive/media/memes` under one
fixed user name), so on Windows the `meme` command scanned a non-existent
folder and found nothing.

- The default is now **home-relative** (`~/My Drive/media/memes`) so it resolves
  per-user on every OS.
- **Settings → Meme library** lets you point the picker at any folder (with a
  Browse… picker). On Windows with Google Drive in *streaming* mode the library
  lives under a drive letter (e.g. `G:\My Drive\media\memes`); set it there. A
  blank value resets to the default. IPC `get_meme_dir` / `set_meme_dir`.
- The Windows/Linux asset-protocol scopes now include the default meme location
  so animated previews render there too. (A custom folder still lists and copies
  memes; only the in-app animated preview needs the scoped location.)

## [0.81.0] — 2026-06-09

### Added — screen recording (`Ctrl+Shift+R`)

Record a screen region to an **MP4 (H.264)**, the same workflow on **macOS and
Windows 11**. Press **`Ctrl+Shift+R`** → a fullscreen overlay lets you **drag a
region** → a small panel lets you choose which **audio tracks** to capture
(**System** and/or **Microphone** and/or **none**) → **Record** starts a **3-second
countdown** → recording begins. A floating **stop bar** (pulsing red dot + elapsed
timer + Stop button) sits at the bottom of the screen; Stop finalises the MP4 to
**Downloads** and reveals it in Finder/Explorer.

- **Engine: ffmpeg** (the one engine that gives an identical cross-platform
  workflow + MP4). macOS uses `avfoundation` (screen + device audio, region via
  `crop`); Windows uses `gdigrab` (region offsets) + `dshow` audio. Two audio
  tracks are mixed with `amix`. Output is `libx264 -preset ultrafast -pix_fmt
  yuv420p -movflags +faststart`.
- The pure ffmpeg-argument builders and avfoundation/dshow device parsers in
  `screen_record.rs` are unit-tested (8 tests).
- **Requirements / caveats:** ffmpeg must be installed (macOS: `brew install
  ffmpeg`; the overlay shows an install hint via the `record.no_ffmpeg`
  sentinel). System audio needs a loopback device (macOS: BlackHole). The
  Windows path is compile-validated; runtime verification on a real Windows box
  is pending. On macOS the OS may prompt ffmpeg for its own Screen-Recording
  permission the first time.

## [0.80.0] — 2026-06-09

### Added — `sound` command: pick the audio output device

Type **`sound`** and Enter to get an inline output-device picker in the preview
column (same arrow-key model as `brightness`): **↑/↓** select, **Enter** switches
the system default output, **Esc** closes. Mirrors the macOS Sound pane's Output
list.

- **macOS:** CoreAudio — enumerates output devices, marks the default, switches
  it. Tested live.
- **Windows:** MMDevice enumeration + the `IPolicyConfig` COM object to switch
  the default (the standard approach, since Windows has no public "set default
  device" API). Compile-validated against the `windows` 0.61 bindings; runtime
  verification on a real Windows box is pending.

## [0.79.2] — 2026-06-08

### Fixed — `kill` and `meme` picker rows now get the red highlight too

Completing the uniform command tint: the whole-list command pickers (`kill` /
`meme`, including with a parameter like `kill slack` or `meme cat`) now share
the reddish command styling. Every keyword-triggered command row is now
consistently red; only expression results (calc/color) and non-command rows
(app/finder/clip/snippet) stay neutral. (The `kill` chip keeps its more-alarming
`red-500` since it's destructive.)

## [0.79.1] — 2026-06-08

### Fixed — All keyword-commands now get the red highlight

Several command rows reached by typing a keyword — `otp`, `pwgen`, `bruno`,
`bpm` — were rendered in the neutral accent colour instead of the reddish
command tint, so they looked like plain results rather than commands.
`HistoryItem`'s `isCustomCommand` now covers every keyword-command row
(`command`, `command-suggestion`, `2fa`, `otp`, `pwgen`, `bruno`, `bpm`) — chip,
icon, and row background. Expression results (`calc`/`color`) and whole-list
pickers (`kill`/`meme`) intentionally keep their own styling.

## [0.79.0] — 2026-06-08

### Added / Fixed — Windows `touch` / `mkdir` / `terminal` in the Explorer folder

- **`terminal` now works on Windows** (it previously returned a macOS-only
  error): opens **Windows Terminal** (`wt.exe -d <dir>`), falling back to
  PowerShell then `cmd.exe`, each in a fresh console window with the working
  directory set to the active Explorer folder.
- **`touch` / `mkdir` more reliable**: when the precise frontmost-HWND / active
  tab match misses, `front_dir` now falls back to *any* open Explorer folder
  (`first_explorer_path`) before resorting to the Desktop — so the new item
  lands in an Explorer folder far more often.

(Builds on the pulled v0.79.0 Windows Explorer work — encrypted backup, TOTP /
settings export, Win11 tabbed-Explorer selection, EN locale.) Windows paths are
compile-validated against the `windows` 0.61 bindings; runtime verification on a
real Windows box is still pending.

## [0.78.0] — 2026-06-08

### Fixed — Keep-awake (`caffeine` / `wakelock`) could keep the Mac awake forever

`caffeinate` is now spawned as `-disu -w <ir-pid>`, tying its lifetime to
Inspector Rust: it exits the instant IR does (clean quit, crash, or a
reinstall). Previously the child was reparented to launchd on an unclean exit
and kept the Mac awake **forever**, unreachable by a later `caffeine off`. A
startup sweep (`cleanup_orphans`) also reaps any such pre-fix orphan.

### Fixed — `brightness` from a partial suggestion

Pressing Enter on the `brightness` autocomplete hint (while the field still read
e.g. `bright`) used to flip into brightness mode and immediately back out. The
command now canonicalises the query so it sticks.

### Changed — Features tab now lists everything

Audited the Features reference against the full feature set and added the
missing entries: inline calculator, unit/base/epoch converters, colour
converter, the six DE↔IT/ES/PL translate commands, web-search bangs, dev tools
(`uuid`/`slug`/`hash`/`json`/`jwt`), `qr`, `meme`, plus the in-popup actions
formatted paste, volume keys, pin-to-top, smart preview actions, and delete.
(The hidden `opener` easter egg is intentionally listed nowhere.)

## [0.77.0] — 2026-06-08

### Added — `kill` by PID

`kill <pid>` now targets a process by its exact PID (e.g. `kill 1234`,
`kill -9 1234`), in addition to the existing name/exe substring match. The
matched process floats to the top of the picker and is still shown with its
name + the confirm dialog before being killed.

## [0.76.1] — 2026-06-07

### Fixed — Features-tab search bar overlapped content while scrolling

The new search bar was a `sticky` element inside the scrolling list, so content
scrolled visibly behind it. It's now a separate fixed header above the scroll
area (with a divider), so it can never overlap the content.

## [0.76.0] — 2026-06-07

A big "Swiss-Army-knife" feature drop — all of **Tier 1** from the feature
roadmap, plus three UX fixes.

### Added — Web-search bangs

`g` · `ddg` · `gh` · `yt` · `npm` · `crates` · `so` · `mdn` · `wiki` `<query>`
open that site's search in the browser. Data-driven from a single table.

### Added — Dev quick-tools

`uuid [n]` · `slug <text>` · `hash <text>` (SHA-256) · `json` (pretty-print
clipboard JSON) · `jwt` (decode clipboard JWT) — all land on the clipboard.

### Added — Inline converters

The calculator box now also does unit conversions (`5 km in mi`, `72 f to c`,
`2 gb in mb` — length/mass/data/time/speed/temperature), number bases
(`0xff in dec`, `255 in hex`), and epoch→date (`1717000000 as date`).

### Added — QR codes (`qr <text>`)

Renders a QR live in the preview; Enter copies the PNG to the clipboard.

### Added — Smart preview actions

A text clip now offers one-tap buttons: **Open link** (URL/domain),
**Compose email**, **Call** (`tel:`), **Open in Maps** (`lat,lng`), and
**Make QR** for any short value.

### Added — Pinned clips

A pin ★ toggle on each history row floats the clip to the top and exempts it
from the 1 000-row prune.

### Added — Clipboard privacy

Settings → **Clipboard privacy**: never capture from listed apps (password
managers), and auto-clear the clipboard N seconds after a copy (opt-in).

### Added / Fixed — UX

- **Features tab** now has a **search bar** to filter the function reference.
- **Settings tab** fills the full width at the *large* window size (no more
  empty side margins).
- **Games**: leaving a running game by clicking outside the popup now re-arms
  the "press a key to continue" gate, exactly like pausing with Esc.

### Tests

974 → **1040 unit tests** (392 Rust + 648 frontend), incl. the new devtools,
converters, QR matrix, smart-action detector, pinned-clip prune/ordering,
app-exclusion matcher, and earlier RFC 6238 TOTP vectors.

## [0.75.0] — 2026-06-07

### Added — Six more translate commands (German ↔ Italian / Spanish / Polish)

`trde2it` · `trit2de` · `trde2sp` · `trsp2de` · `trde2pl` · `trpl2de` open
Google Translate for German↔Italian, German↔Spanish, and German↔Polish (same as
the existing `tren` / `trde` / `tr`). All translate commands are now data-driven
from a single `TRANSLATE_LANGS` table, so a new language pair is one map entry +
one catalogue row.

### Tests

25 new unit tests: the six new translate commands + `TRANSLATE_LANGS`/
`isTranslateKind` integrity, keyword-prefix collision guards, command-catalogue
guardrails, and the **RFC 6238 TOTP reference vectors** (SHA1/SHA256/SHA512) via
a new time-injectable `totp_store::generate_at`. 386 Rust + 588 frontend pass.

## [0.74.0] — 2026-06-07

### Added — Space Invaders is back, as `spacer`

The hidden Space Invaders game returns under a new trigger word: type **`spacer`**
(the old `space` was retired in v0.73.0). Same IR treatment as the other
easter-egg games — intro animation, Esc to pause/resume, persistent high score.

### Changed — `terminal` (and partial command names) outrank the app launcher

Command suggestions now rank **above** app-launcher hits, so typing `term`
surfaces the `terminal` command (open a terminal in the current Finder folder)
above Terminal.app — you no longer have to type the whole word to reach it.
Complete commands already won the top slot; this extends it to partial matches.

## [0.73.1] — 2026-06-07

### Changed — `pwgen` autocomplete inserts a trailing space; default length 12

Completing the `pwgen` suggestion (Enter / Tab / →) now fills `pwgen ` **with a
trailing space**, so you can type the length straight away. The same applies to
every argument-taking command. The default password length is now **12** (down
from 20) and is never shown in the input — completing a bare `pwgen` just
generates a 12-character password.

## [0.73.0] — 2026-06-07

### Changed — Brightness can now dim to 5%

The software-dimming floor dropped from 10% to **5%** (`MIN_PERCENT`), so a
monitor can be dimmed further while still staying recoverable. The inline
sliders' ←/→ steps reach 5%.

### Removed — Space Invaders hidden game

The `space` Space Invaders easter egg was removed (`SpaceInvadersGame.tsx`,
`lib/space-invaders.ts`, its CSS flourishes, and the `isSpaceInvadersTrigger`
trigger). Four hidden games remain: Pong (`getshaky`), Snake
(`rockthebox`/`rockthabox`), and Flappy Bird (`learningtofly`).

## [0.72.1] — 2026-06-07

### Changed — Brightness control is now inline in the popup (no separate window)

The brightness sliders no longer open a separate floating window (whose webview
didn't reliably load the monitor list — sliders never appeared). Pressing
**Enter** on the `brightness` row now renders the sliders in the **right preview
column** and keeps the popup open:

- **↑ / ↓** select a monitor
- **← / →** adjust the selected monitor's brightness (±5)
- **Enter** hands the arrow keys back to the left list
- **Esc** leaves brightness mode

This fixes "no slider is shown" and gives full keyboard control.

## [0.72.0] — 2026-06-07

### Fixed — Custom commands always win the top slot

Typing a command keyword that also happens to be an app name (e.g. `terminal`,
which fuzzy-matches Terminal.app) used to surface the **app-launcher** hit above
the custom command, so Enter launched the app instead of running the command —
that's why `terminal` opened Terminal.app in the home directory instead of the
custom "open a terminal at the Finder folder" command. A complete custom command
(`commandEntry`) is now spliced to the very top of the result list, above every
app/opener/special row.

### Added — Reddish highlight for custom-command rows

Command and command-suggestion rows (`terminal`, `freeze`, `wakelock`, `tren`,
`kill`, …) now render with a reddish (`rose`) accent — chip, icon, and row
background (selected = solid rose) — so it's immediately obvious you're about to
trigger a command rather than paste a clip or launch an app.

### Changed — Monitor brightness: software dimming on macOS + Windows

The brightness feature (`brightness` / `bri`) was rewritten after confirming on
real hardware that pure DDC/CI doesn't work on Apple Silicon — an external
monitor through a DP/HDMI adapter returned `invalid DDC/CI length` for every
read and writes silently no-op'd.

- **macOS** now dims in **software via the CoreGraphics gamma table**
  (`CGSetDisplayTransferByFormula`). This works on **every** display — the
  built-in Liquid Retina panel *and* external/adapter-connected monitors — with
  no DDC and no extra permission. (Previously: DDC-only, external-only, and
  broken on Apple Silicon.)
- **Windows 11** gets the same software-dimming approach via
  `SetDeviceGammaRamp`, covering built-in + external monitors uniformly.
  (Runtime-unverified; written compile-clean against the `windows` 0.61 GDI
  bindings and validated with a Windows-target `cargo check`.)
- **Linux** keeps hardware DDC/CI (`ddc-hi`).

A `MIN_PERCENT=10` safety floor means the screen can never dim to unrecoverable
black; the overlay slider min is 10. Note: software dimming reduces emitted
light, not the backlight — it can only go darker than native, never brighter.

### Tests

20 new unit tests: `percent_to_gamma_fraction` + `gamma_ramp_entry` (Rust),
`sh_squote`/`osa_escape` quoting helpers, and custom-command priority
preconditions (frontend). 380 Rust + 568 frontend tests pass.

## [0.71.1] — 2026-06-06

### Fixed — `terminal` opens in the Finder folder

The `terminal` command now opens the terminal **in** the frontmost Finder
window's folder. Previously iTerm2 was launched but landed in the home
directory (`open -b … <dir>` doesn't `cd`). It is now driven via AppleScript
(`tell application "iTerm" … write text "cd <dir>"`) when iTerm2 is installed,
falling back to `open -a Terminal <dir>` (Terminal.app honours the folder arg).
New pure helpers `sh_squote` (POSIX single-quote) and `osa_escape` (AppleScript
string escaping) are unit-tested.

## [0.71.0] — 2026-06-06

### Changed — Paused games wait for a keypress before resuming

When a suspended game (Pong, Snake, Space Invaders, Flappy) is reopened, the
loop now stays frozen on a **"▸ Resumed — press a key to continue"** overlay
until the first keydown/click, so the player isn't dropped straight back into
live action.

## [0.70.0] — 2026-06-06

### Added — Meme picker (`meme`)

Browse a folder of GIFs/images from the search bar: type **`meme`** (then a
fuzzy query like `meme cat`) to filter the library, the selected meme **plays
animated** in the preview, and **Enter copies it** to the clipboard (on macOS
as a file-URL, so pasting into a chat app / Finder keeps the animation). The
library scans recursively (category sub-folders), default
`~/My Drive/media/memes`, overridable via the `meme.dir` setting.

**Two build variants:** the meme command is gated by a build flag — the
default build includes it; `pnpm build:{macos,win,linux}:nomeme`
(`VITE_IR_MEME=0`) produces a build without the command, where the folder is
never surfaced.

## [0.69.0] — 2026-06-06

### Added — Flappy Bird (hidden game, `learningtofly`)

A fifth hidden easter-egg game, in the IR style. Type **`learningtofly`** in
the search bar. Space / ↑ / W / click to flap, Esc to quit (saving a live run
to resume next time), Space/click to rematch. Faithful physics (gravity +
flap impulse, scrolling pipe pairs with a fixed gap, +1 per pipe, death on
pipe/ground, ceiling clamp), an intro flourish, per-game high score, and the
bird tilts with its velocity. New `lib/flappy.ts` (pure, 21 unit tests) +
`components/FlappyGame.tsx`.

## [0.68.1] — 2026-06-06

### Fixed — `brightness` / `clean` / `shot*` / `random` showed no runnable row

The command-row builder (`App.tsx` `commandEntry`) was missing `case`s for the
screenshot, clean, brightness and random commands, so typing the full keyword
fell through to `default: return null` — no action row appeared and the command
could only be triggered while a fuzzy autocomplete suggestion was still showing.
Added the missing cases (+ the matching `CommandEntryView` kinds) so these
commands surface a runnable row like every other command.

## [0.68.0] — 2026-06-06

### Added — `rnd` / `random` command

Roll a random number, shown big in the on-screen toast (which lingers a bit
longer for this one). `rnd` = 1–6, `rnd 100` = 1–100, `rnd 5 500` = 5–500
(bounds swap if reversed). CSPRNG with rejection sampling, no modulo bias.

### Fixed — brightness overlay didn't open

`brightness` called `hide_popup`, which on macOS does `app.hide()` — that
deactivated the whole app, so the freshly-shown overlay never came to the
front (triggering the command appeared to do nothing). Now it hides only the
popup window and always rebuilds a fresh overlay (so monitors are re-probed
each open). External DDC monitors only; the built-in MacBook panel still
reports "no DDC-capable monitors".

## [0.67.0] — 2026-06-06

### Changed — Default popup hotkey is now `Ctrl+Space`

The popup-open shortcut default changed from `Ctrl+Shift+V` to **`Ctrl+Space`**
(everywhere: code default, tray, Settings presets, CLI/Linux shortcuts, docs).
A one-time migration bumps un-customised installs automatically; a custom
hotkey is left untouched. You can still change it in Settings → Popup hotkey.
Note (macOS): `Ctrl+Space` is also the system "previous input source"
shortcut — free it up in System Settings or pick another hotkey if it doesn't
open. (+4 tests: 877 → 881.)

## [0.66.1] — 2026-06-06

### Tests

Added 34 unit tests (843 → 877 total): `matchTotpEntries` fuzzy ranker (TS),
`fuzzyScore` command ranking (TS), `finder_selection::sanitize_name`
path-escape rejection (Rust), `brightness` percent↔VCP monotonicity +
round-trip bounds (Rust), and the editor window-size string parser (Rust).

## [0.66.0] — 2026-06-06

### Fixed — Screenshot editor: adding text

Placing a second text by clicking no longer closes the fresh input. In
WKWebView `mousedown` fires before the old input's `blur`; the click on
the canvas now suppresses that stray blur (`preventDefault`) so consecutive
text placement works.

### Added — Screenshot editor remembers its window size

The editor window's size is saved (debounced, `screenshot.editor_size`) and
restored on the next open.

## [0.65.0] — 2026-06-06

### Added — Edit the generated password (`pwgen`)

The pwgen preview shows the password in an editable field — type to tweak,
Enter copies, Esc done. Edits are keyed to the current generation so a
reroll / mode-switch / length-change discards a stale edit.

## [0.64.0] — 2026-06-06

### Changed — Abbreviation hotkey (`Alt+1`) now works everywhere, incl. terminals

When the abbreviation expander is enabled, a passive keystroke tracker
remembers the word you just typed, so the hotkey expands it from that
buffer (blind-Backspace + paste) **without reading the focused field** —
so it now works in terminals (iTerm2, Terminal.app, …) too. The AX/UIA
in-place paths remain as a fallback. The passive monitor is armed when
either the hotkey **or** automatic auto-expansion is on.

## [0.63.0] — 2026-06-06

### Added — Screenshot editor: copy + nicer arrows

- **Cmd/Ctrl+C** copies the *edited* screenshot to the clipboard (toolbar
  "Copy" button too), staying in the editor.
- Arrows redrawn with a concave-back head + round joins (CleanShot look).

## [0.62.1] — 2026-06-06

### Fixed

- Footer keep-awake LED now reconciles on every popup open, so `caffeine on`
  (and `wakelock on`) reliably show the status.

## [0.62.0] — 2026-06-06

### Added — Monitor brightness (`brightness` / `bri`)

Adjust the brightness of every DDC/CI-capable monitor — including
secondary/external ones — from a slider overlay (one per monitor + an
"all" master), Lunar / TwinkleTray style. Uses VCP feature `0x10` via
`ddc-hi` on macOS / Windows / Linux. Pure percent↔VCP mapping unit-tested;
DDC writes debounced. Internal laptop panels (no DDC) are a follow-up.

## [0.61.0] — 2026-06-06

### Added — Windows parity (first tranche)

- System `reboot` / `shutdown` / `lock` and `mute` / volume now work on
  Windows (`shutdown` CLI, `rundll32 LockWorkStation`, multimedia VK keys).
  IPC contracts unchanged. Compile-clean; runtime-unverified on real hardware.
- `docs/reports/WINDOWS_PARITY.md` audit (feature matrix + remaining gaps).

## [0.60.0] — 2026-06-06

### Added — Cleaning workflow (`clean`)

Delete cache/log/temp files with hard safety rails: strict per-OS allowlist,
canonicalise + containment check before every delete, symlinks never followed,
dry-run preview → confirm → re-validated execute. Conservative opt-in levels
(Safe/Standard/Aggressive) + age filter. Settings UI + 14 safety unit tests.

## [0.59.0] — 2026-06-06

### Added — Screenshot pin-to-screen

Float a capture as its own persistent, draggable, always-on-top window
(multiple pins coexist; close per pin).

## [0.58.0] — 2026-06-06

### Added — Screenshot editor parity

New annotation tools: line, ellipse, redact (opaque block), and
auto-numbered step badges. Geometry extracted to a unit-tested pure module.

## [0.57.0] — 2026-06-06

### Added — Screenshot capture modes

Full-screen and active-window capture, a self-timer, and repeat-last — all
feeding the same floating preview. Search commands `shot [n]` / `shotfull` /
`shotwin` / `shotlast`.

## [0.56.0] — 2026-06-06

### Added — Passive auto-expansion (aText-style)

A fourth text-expansion mode that needs **no hotkey**: a system-wide
keystroke monitor expands snippet abbreviations automatically as you
type, in any app — the way aText / TextExpander / Espanso work.

- **macOS** uses an active `CGEventTap` on the main run loop (the same
  raw-FFI pattern as the input-lock feature); **Windows** a
  `SetWindowsHookEx(WH_KEYBOARD_LL)` low-level keyboard hook (compiled
  cross-platform; Windows runtime still to be verified on real hardware).
  Linux stays on the clipboard-paste fallback (no rootless Wayland tap).
- **Trigger options:** expand after a delimiter (space / punctuation —
  the default, avoids accidental expansion) or *immediately* once the
  abbreviation is fully typed. Plus match-case, "expand inside words",
  and single-Backspace **undo** (restores the abbreviation).
- **Safe by design:** never expands in password / secure fields, ignores
  its own synthetic keystrokes, and clears its buffer on focus change,
  click and navigation keys. Dynamic placeholders (`{date}`,
  `{clipboard}`, `{cursor}`) work in this mode too.
- New module `auto_expand.rs` with a fully unit-tested pure core
  (ring-buffer matcher + trigger state machine); settings under
  `expander.auto_expand_*`; IPC `get/set_auto_expand_config`; a new
  "Auto-Expansion (aText-Stil)" section in Settings. The three existing
  expander modes are unchanged.

## [0.47.0] — 2026-05-30

### Added — 2FA / TOTP manager + `otp <issuer>` autocomplete

Full TOTP (RFC 6238) integration:

- **`otp ama` → live code copied on Enter.** Type `otp` plus a fuzzy
  query, and the matching entries surface as autocomplete rows at the
  top of the list with their currently-rolling 6-digit code and
  seconds-remaining. ↩ copies the code to clipboard + hides the popup.
- **`2fa` → full-screen management overlay.** List view with live codes
  + animated countdown rings + per-row copy/delete. Add tab with
  manual form (Issuer / Account / Secret + advanced digits/period/
  algorithm toggle). Import/Export tab with paste-and-go for every
  popular format.

### Supported import formats (autodetected)

| Format | Source |
|---|---|
| `otpauth://totp/...` | Single QR-code URI (universal) |
| `otpauth-migration://offline?data=...` | Google Authenticator bulk export |
| Aegis JSON (unencrypted) | Android Aegis Authenticator |
| 2FAS JSON | 2FAS Auth (Android/iOS) |
| Plain-text URI list (one per line) | manual / scripted exports |

The Google migration format is decoded via a hand-written protobuf
wire-format reader (no `prost` / `protoc` build-time dependency). All
parsers live in `core/rust-lib/src/totp_import.rs` and return a
common `ImportedEntry` shape that flows through the same
`totp_store::add` path as manual entries.

### Storage + encryption

Secrets are **never** stored in plaintext. Each base32 secret is
AES-GCM-encrypted via the existing `crate::crypto` (key in macOS
Keychain via `keyring`) before going into the DB, and decrypted
on-demand for code generation. The frontend never sees the raw
secret — only the live code.

DB schema:
```sql
CREATE TABLE totp_entries (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    issuer      TEXT NOT NULL,
    account     TEXT NOT NULL,
    secret_enc  TEXT NOT NULL,   -- crypto::encrypt(base32 secret)
    digits      INTEGER NOT NULL DEFAULT 6,
    period      INTEGER NOT NULL DEFAULT 30,
    algorithm   TEXT NOT NULL DEFAULT 'SHA1',
    created_at  INTEGER NOT NULL
);
CREATE INDEX idx_totp_issuer ON totp_entries (LOWER(issuer));
```

Export option dumps all entries as `otpauth://` URIs to the clipboard
— Plaintext, with a prominent warning in the UI.

### Files

- `core/rust-lib/src/totp_store.rs` (new) — DB schema, CRUD, code
  generation via `totp-rs`, base32 codec, normalization. 6 unit tests
  (base32 RFC 4648 vectors, padding tolerance, secret normalization,
  invalid char rejection, default-options code generation).
- `core/rust-lib/src/totp_import.rs` (new) — multi-format parsers +
  format autodetection + export. Hand-written protobuf reader (no
  `prost`). 11 unit tests cover all four parser families + the
  protobuf round-trip.
- `core/rust-lib/src/commands.rs` — 7 new IPCs: `totp_list`,
  `totp_add`, `totp_delete`, `totp_current_code`,
  `totp_current_codes_all`, `totp_import`, `totp_export`.
- `core/rust-lib/Cargo.toml` — added `totp-rs = "5.7"` (MIT, ~30 KB).
- `core/frontend/src/lib/totp.ts` (new) — `TotpEntry`/`TotpCode`
  types + `matchTotpEntries(query, entries)` (fuzzy issuer/account
  matcher with prefix-bonus ranking).
- `core/frontend/src/lib/ipc.ts` — 7 typed wrappers.
- `core/frontend/src/lib/types.ts` — new `ListEntry` kinds
  `"totp-manage"` + `"totp"` with full type info.
- `core/frontend/src/lib/commands.ts` — `is2faTrigger(query)` +
  `parseOtpQuery(query)`.
- `core/frontend/src/components/TotpOverlay.tsx` (new) — three-tab
  overlay (List / Add / Import-Export). Lives in App.tsx via the same
  full-screen-takeover pattern as `<BpmDetector />`. 1 s polling for
  live codes; SVG-based animated countdown ring per row that
  interpolates locally between server ticks for smooth animation.
- `core/frontend/src/App.tsx` — `totpMode` state, polling for
  `otp <query>` autocomplete, activate handler for `totp` (copy
  code) + `totp-manage` (open overlay) kinds.
- `core/frontend/src/components/HistoryItem.tsx` — icon + chip + row
  body for both new kinds; TOTP rows show issuer + account on the
  left and the big code on the right.
- `core/frontend/src/components/PreviewPanel.tsx` — preview panels
  for both new kinds (TOTP shows big code + countdown).

### Tests

**281 Rust + 450 frontend tests pass** (+17 new TOTP tests in Rust).

### Why 0.47.0

Major feature add: new search-bar shortcut family (`otp <query>`),
new command (`2fa`), new overlay, new DB table, new dependency
(`totp-rs`), new encryption usage. Minor bump.

## [0.46.1] — 2026-05-30

### Fixed — BPM displayed "too fast" for the first ~20 seconds

User report after 0.45.2 landed: BPM detection is accurate after about 20 seconds but shows clearly too-high values before that. Root cause traced to a single overly-lax guard in `bpm.ts::push`:

```ts
if (this.energyHistory.length < 4) return;   // ← way too short
```

The energy moving-average baseline is supposed to cover `AVG_WINDOW_MS = 3000 ms` so the per-chunk threshold (`avg × 1.4`) reflects real music-level baseline. The old guard only required 4 chunks (≈ 67 ms at 60 Hz rAF). The avg was therefore biased to whatever ambient / silence was at startup. As soon as music kicked in, EVERY chunk exceeded `avg × 1.4` → a burst of false onsets fired pinned to the refractory floor (300 ms ≈ 200 BPM) → IOI median locked at 200 → display showed 200 BPM. Those bad onsets then needed ~6 s to age out of the IOI window and another ~4 s to age out of the display mean → user-visible "wrong for ~15-20 s" before the system recovered.

**Fix:** replace the chunk-count guard with a duration guard — don't allow onsets until the energy history actually spans `AVG_WINDOW_MS`. Costs ~3 s of "Listening…" before the first BPM appears (vs ~15-20 s of wrong readings). Net UX win.

UI sub-label also updated: `"Listening… (Baseline-Kalibrierung ~3s, dann lock-in)"` so the user knows the 3-second wait is expected, not a bug.

### Files

- `core/frontend/src/lib/bpm.ts` — replaced `energyHistory.length < 4` with `nowMs - energyHistory[0].time < AVG_WINDOW_MS`.
- `core/frontend/src/components/BpmDetector.tsx` — listening sub-label mentions the 3-second baseline calibration.
- `core/frontend/src/lib/bpm.test.ts` — 2 new tests assert (a) no onsets fire while the gate is closed (silence-then-music worst case) and (b) estimates start firing once the gate opens. Existing tests adjusted to push 3 s of baseline before injecting onsets.

### Tests

**264 Rust + 450 frontend tests pass.**

## [0.46.0] — 2026-05-30

### Changed — Markdown → PDF is now fully standalone (no mrxdown CLI required)

Pre-0.46.0 `Ctrl+Shift+M` shelled out to the `mrxdown` Electron CLI to do the actual MD→PDF conversion. If mrxdown wasn't installed, the hotkey surfaced a "not installed" notification and did nothing. Now the whole pipeline runs in-process — every macOS install of Inspector Rust can convert Markdown to PDF, zero extra dependencies.

### Pipeline

```
.md / .markdown
   │
   │  pulldown-cmark::Parser
   │  (CommonMark + GFM tables + strikethrough + task-lists
   │   + footnotes + smart-punctuation)
   ▼
self-contained HTML doc with embedded GitHub-flavored CSS
   │
   │  WKWebView.createPDF (Apple's own Chromium-equivalent renderer)
   │  ↳ runs on main thread (WebKit requirement, dispatched via
   │    `app.run_on_main_thread`)
   ▼
.pdf next to source (foo.md → foo.pdf, same dir)
```

The CSS template is a GitHub-flavored Markdown-inspired stylesheet baked into the Rust binary: sober typography, syntax-highlighted code blocks (background-tinted), bordered tables with striped rows, `@media print` rules that tighten margins + prevent code/tables from breaking across pages. No external resources (no web fonts, no CDN CSS) so the renderer never needs network access.

Output PDF quality is comparable to mrxdown for plain markdown. KaTeX math + syntax-highlighting (syntect) are roadmap items for a future release if there's demand.

### Why WKWebView (not Chromium / wkhtmltopdf / weasyprint)

We're already in a Tauri app — WKWebView is the same engine that renders the popup UI, so we get Chromium-equivalent layout + CSS support **without bundling 100 MB of Chromium**. `createPDF` has been the Apple-blessed HTML→PDF API since macOS 11 (Big Sur, 2020), used by Safari's "Save as PDF…" itself.

### Files

- `core/rust-lib/src/md_to_pdf.rs` (renamed from `mrxdown.rs`):
  - `pub fn render_html(md) -> String` — pulldown-cmark + HTML template. Pure, deterministic, testable in isolation.
  - `pub fn convert_files(paths) -> ConvertSummary` — filters md, calls platform `write_pdf` per file. New `backend_unavailable` flag for Win/Linux fallback.
  - `mod macos` — raw `objc2`-based FFI to WKWebView + WKWebViewConfiguration + createPDFWithConfiguration:completionHandler:. CFRunLoop pumping between async stages (load, then PDF). Pure raw FFI to keep dependencies slim — no `objc2-web-kit` crate added.
- `core/rust-lib/src/hotkey.rs` — `Ctrl+Shift+M` handler now dispatches the conversion to the main thread via `app.run_on_main_thread` + oneshot channel (WebKit/AppKit assertion: main thread only). Per-file is brief (~50-300 ms) but a batch of 10 files briefly freezes the UI for the duration of the batch — acceptable trade-off for not bundling Chromium.
- `core/rust-lib/Cargo.toml` — new dep `pulldown-cmark = "0.10"` (~150 KB, zero unsafe, pure Rust, MIT).
- 11 unit tests in `md_to_pdf.rs`: filter behavior, sibling-path mapping, HTML rendering correctness (tables, strikethrough, task-lists, code blocks with language class), notification message variants including the new `backend_unavailable` case.

### What this does NOT solve

- **Windows + Linux not yet**: hotkey fires + notification reads "Markdown → PDF: macOS-only in v0.46.0 (Win + Linux folgen)". The architecture is set up to slot in `WebView2.PrintToPdfAsync` (Windows) + `webkit_print_operation_print_to_pdf` (Linux) — modules go behind the existing `cfg(target_os)` gate. Estimate: ~half a day per platform.
- **No KaTeX math** — mrxdown supports `$inline$` / `$$display$$`. To match, we'd embed KaTeX's ~300 KB JS lib in the rendered HTML. Doable, separate release.
- **No syntect / Prism syntax highlighting** — code blocks get a language-class attribute but no per-token coloring. Same story: embed a JS highlighter or pre-render via `syntect` crate.
- **No PDF template / theme picker** — single default theme (the embedded CSS). mrxdown's frontmatter `pdfTemplate` is not honored.

### Tests

**264 Rust + 448 frontend tests pass** (+3 new HTML-rendering tests, retaining the existing filter / notification tests).

### Why 0.46.0

Major feature swap on a tier-1 platform (standalone → no external dependency). UX is identical from the user's perspective (same hotkey, same output convention), but the dependency footprint goes from "needs mrxdown installed" to "works on any macOS 11+ install". Minor bump.

## [0.45.2] — 2026-05-30

### Changed — narrower bass filter + 4-second display mean

User feedback after 0.45.1 landed: BPM detection now locks correctly but (a) wants the high frequencies filtered out more, and (b) wants the displayed value to be properly averaged over a few seconds instead of updating per beat.

### Audio filter — 30-100 Hz bandpass

Replaced the single `lowpass(150 Hz, Q=1)` BiquadFilter with a cascade of `highpass(30 Hz, Q=0.7)` + `lowpass(100 Hz, Q=1.5)`. Effectively a 30-100 Hz bandpass — the prime kick-drum range (sub 30-50, fundamental 60-90, body 100). Vocals start at ~200 Hz, snare attack at 200 Hz+, hi-hats at 5 kHz+: all way outside the passband, so they no longer pollute the RMS envelope. Q=1.5 on the lowpass gives a small resonance bump at the kick fundamental — built-in boost where it matters. Highpass at 30 Hz cuts room rumble + BT-speaker low-end thump.

### Display — 4-second rolling mean

Replaced the EMA smoothing (α=0.12) on `smoothedBpm` with an explicit time-bounded mean of raw per-onset estimates over the last `DISPLAY_AVG_WINDOW_MS = 4000` ms. Each raw IOI-based estimate goes into a sliding history; the displayed value is the arithmetic mean of that history. Consecutive identical estimates are deduped so the rAF loop (60×/sec) doesn't oversample the same value between onsets.

At 120 BPM (~2 onsets/sec) the window holds ~8 raw estimates → reads "average tempo over the last few seconds", which is exactly what the user asked for. The number stops jumping per-beat; it stabilizes within ~6-8 seconds of locking on and only moves when the genuine average tempo moves.

Octave-snap + stale-reset from v0.45.1 still apply on top — display drops to "—" after 4 s of silence; rogue half/double IOIs get snapped to the locked octave before being averaged in.

### Files

- `core/frontend/src/lib/bpm.ts`: removed `SMOOTHING_ALPHA` config + `smoothedBpm` field. Added `DISPLAY_AVG_WINDOW_MS` config + `rawBpmHistory: Array<{time, bpm}>` + `displayBpm` field. `estimate()` now records each raw estimate (deduped) into the history, trims to window, and returns the mean.
- `core/frontend/src/components/BpmDetector.tsx`: cascaded `highpass(30 Hz) → lowpass(100 Hz, Q=1.5)` filter chain in the audio graph. Display sub-label now reads "4-Sekunden-Mittel · Confidence: N%".
- `core/frontend/src/components/PreviewPanel.tsx`: explainer updated to mention the bandpass + rolling-mean approach.

### Tests

`bpm.test.ts` unchanged for accuracy tests (windowed mean of a single estimate is just that estimate). Config-shape tests updated to assert `DISPLAY_AVG_WINDOW_MS` is in the 3-5 s range. **261 Rust + 448 frontend tests pass.**

## [0.45.1] — 2026-05-30

### Fixed — BPM detector stability + honest stale-reset

Two complaints after v0.45.0 shipped:

1. **"springt"** — over a Bluetooth speaker the BPM display flipped between 120 ↔ 240 (or similar octave pairs). Root cause: BT speakers introduce echoes / dropouts → some real beats get ghost-onsets in the IOI window → median IOI occasionally crosses an octave boundary → octave-correction multiplicatively doubles or halves the result → display flips.

2. **"soll live die aktuellen werte anzeigen"** — when audio stopped or BT dropped out, the last detected BPM stayed on screen indefinitely (smoothedBpm was sticky forever). Misleading — looked like a current reading but was historical.

### Algorithm changes (`core/frontend/src/lib/bpm.ts`)

**Octave snap** (`OCTAVE_SNAP_TOLERANCE_BPM = 8`): after octave-correcting the raw BPM into [60, 200], compare against the currently-locked smoothedBpm. If the raw value sits within ±8 BPM of half or double the locked value, snap to the locked octave instead of taking the multiplicative jump. Kills the 120↔240 oscillation directly — a few rogue IOIs no longer flip the displayed tempo across an octave.

**Stale-reset** (`STALE_RESET_MS = 4000`): track wall-clock time of the last estimate that had ≥ 4 onsets in window. If onsets drop below the threshold AND no valid estimate has happened in 4 s, force smoothedBpm to 0 → display reverts to "—". Brief onset droughts (BT mic stutter, song instrumental break) under 4 s still show the last value (no flicker); sustained silence honestly resets.

**Slightly stiffer refractory** (250 → 300 ms): drops max detectable from 240 to 200 BPM (still covers all popular music) but suppresses more BT-speaker echo onsets that arrived between the original refractory cutoff and the next real beat.

**Slower EMA** (α 0.20 → 0.12): displayed BPM lock-in still happens in ~6-8 s but the number stops flickering ±3 around the true value when echoes inject noise.

### Tests

`bpm.test.ts` gained **4 new tests** verifying the stale-reset (sticks through brief silence, resets after sustained) + octave-snap (a rogue half-IOI burst can't flip a locked value across an octave). **261 Rust + 448 frontend tests pass.**

## [0.45.0] — 2026-05-30

### Added — `bpm` live tempo detector from microphone

Type `bpm` in the popup → press Enter → full-overlay live BPM detector. The microphone is captured via `getUserMedia({ audio: true })`, lowpass-filtered to the bass band (~150 Hz, where popular music carries the kick drum), and analyzed by an energy-based onset detector with median IOI clustering. The big BPM number pulses on every detected beat; a confidence bar shows how steady the recent intervals are; an energy meter confirms audio is flowing.

Hold any speaker / phone playing music near the mic — within ~8 seconds the BPM locks onto the track. Esc exits + releases the microphone.

### Algorithm

Classic real-time DSP approach (Patin 2003 / used by Mixxx, RealtimeBPMAnalyzer.js, Spotify's web player):

1. Audio graph: `mic → BiquadFilter(lowpass 150Hz) → AnalyserNode → ∅`. The graph does NOT connect to the speakers — no monitoring, no feedback loop.
2. Per `requestAnimationFrame` (~60 Hz), read a 1024-sample Float32 time-domain frame from the analyser. Compute RMS energy.
3. Maintain a 3-second sliding moving average of energy. An "onset" fires when chunk-energy > avg × 1.4 AND ≥ 250 ms since the last onset (refractory).
4. Store onset timestamps in a 6-second sliding window. Compute inter-onset intervals (IOIs). Median IOI → `BPM = 60000 / median_ms`.
5. Octave-correct into the [60, 200] BPM range (halves a too-fast read, doubles a too-slow one).
6. EMA-smooth the visible value (α=0.2) so the displayed number doesn't flicker ±1 every beat.

Confidence = `1 - (stddev / median)` of recent IOIs. A track with steady quarter notes scores ~0.9, background noise ~0.1.

### Why not autocorrelation / spectral flux

Both are more accurate on syncopated material but 3-5× the CPU and substantially more code. For "what tempo is this music playing nearby" the energy-onset approach gives 85-95 % accuracy on 4/4 popular music, which matches the user expectation here.

### Files

- `core/frontend/src/lib/bpm.ts` (new) — pure-TS `BpmAnalyzer` class with `push(samples, nowMs)` + `estimate(nowMs)`. No DOM / no audio deps; testable in isolation.
- `core/frontend/src/lib/bpm.test.ts` (new) — **14 tests**: locks onto 90 / 120 / 175 BPM within 10 s of synthetic beat input; octave-corrects 50 → 100 and 240 → 120; rejects jittered onsets (low confidence); refractory period suppresses double-triggers; `beatJustFired` fires exactly once per beat.
- `core/frontend/src/components/BpmDetector.tsx` (new) — full-overlay React component. Three phases: `requesting` (mic prompt open) / `listening` (audio flowing) / `denied` (no mic / user said no). Builds the Web Audio graph, runs rAF loop, owns Esc-to-exit.
- `core/frontend/src/styles.css` — new keyframes `@keyframes bpmPulse` (slow breathing for the requesting state) + `@keyframes bpmBeatPulse` (0.3 s scale + accent flash on the BPM number per beat).
- `core/frontend/src/lib/commands.ts` — new `isBpmTrigger(query)` (exact `bpm` match, whitespace + case tolerant).
- `core/frontend/src/lib/types.ts` — new `ListEntry` kind `"bpm"` + `BpmTriggerView` data interface.
- `core/frontend/src/App.tsx` — `bpmEntry` useMemo, `bpmMode` state, activate handler routes Enter → `setBpmMode(true)`, render switch shows `<BpmDetector />` taking over the app-shell while active.
- `core/frontend/src/components/HistoryItem.tsx` — `Activity` icon + `bpm` chip + descriptive subtext for the trigger row.
- `core/frontend/src/components/PreviewPanel.tsx` — preview-pane explainer for the `bpm` row.
- `core/frontend/src/components/HistoryList.tsx` — react key fragment for the new entry kind.
- `macos/src-tauri/entitlements.plist` — added `com.apple.security.device.audio-input` (required by Hardened Runtime for any `getUserMedia({audio: true})` call).
- `scripts/install-macos.sh` — injects `NSMicrophoneUsageDescription` into the bundled `Info.plist` post-build (mirrors the existing `NSAppleEventsUsageDescription` pattern). This is the human-readable copy macOS shows in the first-time mic-permission prompt.

### Tests

**261 Rust + 444 frontend tests pass** (+14 new `bpm.test.ts`).

### Why 0.45.0

New user-facing surface (overlay + mic capture + DSP algorithm) + new entitlement + new Info.plist key → minor bump. No breaking changes; existing hotkeys / IPCs unchanged.

## [0.44.0] — 2026-05-30

### Added — `Ctrl+Shift+M` Markdown → PDF via mrxdown

New global hotkey: `Ctrl+Shift+M` reads the current Finder selection (via the same `osascript`-driven path as `Ctrl+Shift+F`), filters to `.md`/`.markdown` files, and shells out to the user-installed `mrxdown` CLI per file. Each PDF lands sibling to its source (`foo.md` → `foo.pdf` in the same directory) — mrxdown's own output convention, so we just pass paths through.

Native macOS notification on completion: `"3 konvertiert"`, `"1 konvertiert, 2 übersprungen"`, `"mrxdown ist nicht installiert"` (the PATH-scan pre-check surfaces this *before* spawning Electron N times). Glass sound on success, Funk sound on any failure.

The hotkey is non-fatal when mrxdown isn't installed — the user gets a clear actionable message instead of silent failure. Helpful for distributing the app to users who might not have mrxdown set up yet.

### Files

- **`core/rust-lib/src/mrxdown.rs`** (new) — `pub fn convert_files(&[PathBuf]) -> ConvertSummary` filters `.md`/`.markdown` extensions, runs `Command::new("mrxdown").arg(path)` per file. `mrxdown_available()` PATH-scans (cross-platform, also probes `.exe`/`.cmd`/`.bat` on Windows). `notify(&summary)` mirrors `timer.rs::notify_visual` pattern (`osascript display notification` + `afplay`). 8 unit tests pin the filter + summary-message invariants without requiring mrxdown to be installed.
- `core/rust-lib/src/lib.rs` — `mod mrxdown` declaration.
- `core/rust-lib/src/hotkey.rs`:
  - `Ctrl+Shift+M` registered in `register(app)` alongside the OCR/Screenshot/Eyedropper/Finder handlers. Worker thread dispatch (mrxdown spawns Electron per call, ~1-3 s).
  - Added to reserved-list in `register_popup` + `register_direct_slots` collision-check.

### Tests

**261 Rust + 430 frontend tests pass** (+8 new mrxdown unit tests).

### Why 0.44.0

New user-facing hotkey + new external integration → minor bump. No breaking changes; existing hotkeys + IPCs unchanged.

## [0.43.4] — 2026-05-30

### Changed — pwgen mode shortcut moves to Cmd/Ctrl+1…4

Pre-0.43.4 the pwgen mode-switch was bound to `Alt+1…4`, which collided with the default text-expander hotkey (`Alt+Digit1`). Even with the v0.43.2 event-forward workaround firing reliably, the user-facing model was confusing: "why does Alt+1 need a special path while Alt+2/3/4 just work?"

Bound the shortcut to `Cmd+1…4` on macOS and `Ctrl+1…4` on Win/Linux instead. No collision with anything global (the macOS Carbon dispatcher only swallows hotkeys we explicitly register, and none of our globals use `Cmd+Digit`). No collision with the `TransformBar` Cmd/Ctrl+1…9 listener either — that one only mounts for *text* entries, so pwgen rows have it unmounted.

Net effect: all four digits hit the same JS keydown path uniformly. The Tauri event-forward is kept as belt-and-suspenders in case a user binds `Cmd+Digit` to a direct snippet slot.

UI updated: mode buttons now display `⌘1`-`⌘4` (macOS) / `Ctrl+1`-`Ctrl+4` (else); bottom hint reads `⏎ copy · ⌘1–4 switch mode + regenerate`.

### Files

- `core/frontend/src/App.tsx`: pwgen keydown handler swaps `e.altKey` for the platform-correct `metaKey`/`ctrlKey` check; forwarded-event regex now matches `Cmd+Digit[1-4]` / `Ctrl+Digit[1-4]`.
- `core/frontend/src/components/PreviewPanel.tsx`: mode-button badges + bottom hint switch to `⌘`/`Ctrl+` formatting via `IS_MAC`.

### Docs

- `docs/macos-permissions.md` (new) — bug-story article on the three macOS quirks Inspector Rust hit on the way to a working expander: unstable code signature → TCC re-grants, System-Events Apple-Events grant missing → silent frontmost False, Carbon hotkey dispatcher → swallowed Alt+1. Written as a transferable lesson for other Tauri/Electron-on-macOS devs.

### Tests

**253 Rust + 430 frontend tests pass.**

## [0.43.3] — 2026-05-30

### Fixed — frontmost check no longer needs the System Events TCC grant

v0.43.2 still surfaced the "Text expansion failed — Accessibility not granted" banner on Alt+1, even though the bail-out was supposed to short-circuit before the AX check ever ran. Root cause: `inspector_rust_is_frontmost_public` calls AppleScript `tell application "System Events"` to read the frontmost process — which requires the *System Events* Apple Events grant, **separate** from the Finder one. On a fresh install where only Finder automation is granted (or neither), the probe silently returns `None` → the gate evaluates false → handler continues into the AX check → emits `expander-permission-needed` → Settings tab + amber banner.

**Fix:** replace the AppleScript probe with `popup_is_visible(app)` — a pure Tauri `Window::is_visible()` read. Needs zero TCC grants of any kind, works on a brand-new install with no permissions clicked. The "popup visible == we own the user's attention" heuristic is more accurate for our use-case anyway than "frontmost app name matches Inspector Rust"; the popup auto-hides on focus loss, so visibility is a reliable proxy for "user is interacting with us".

Both the expander handler and the direct-slot handler use the new check.

### Files

- `core/rust-lib/src/hotkey.rs`: new `fn popup_is_visible(app)` helper; both `register_expander` + `register_direct_slots` callbacks now gate on it instead of `expander::inspector_rust_is_frontmost_public`.

### Tests

**253 Rust + 430 frontend tests pass.**

## [0.43.2] — 2026-05-30

### Fixed — pwgen Alt+1 actually fires now (event-forward through the global hotkey)

After v0.43.1 stopped the Settings-tab from popping open on Alt+1, the in-popup pwgen mode-switch *still* didn't trigger on Alt+1 specifically — only Alt+2 / 3 / 4 worked. Root cause: macOS' Carbon hotkey dispatcher **swallows** the keydown of any registered global shortcut, so the webview never receives `Alt+Digit1` while the abbreviation expander is enabled on its default hotkey. The early-bail added in v0.43.1 prevented the wrong side-effect, but couldn't deliver the digit to the in-popup JS handler.

**Fix:** when the global expander / direct-slot hotkey fires while Inspector Rust is frontmost, the Rust handler now emits a new `expander-hotkey-forwarded` Tauri event carrying the hotkey string (e.g. `"Alt+Digit1"`). The pwgen handler in App.tsx listens for it and, if it matches `Alt+Digit1…4` and a pwgen row is selected, performs the same mode-switch + regenerate as the JS keydown handler would for the un-swallowed digits. Net effect: all four digits feel identical regardless of which one (if any) collides with the expander/slot binding.

### Files

- `core/rust-lib/src/hotkey.rs`: the expander + direct-slot handlers, on `inspector_rust_is_frontmost`, now `app.emit("expander-hotkey-forwarded", hotkey)` with the bound hotkey string instead of just bailing silently.
- `core/frontend/src/App.tsx`: new `useTauriEvent("expander-hotkey-forwarded", ...)` that translates `Alt+Digit1…4` into the same `setPwgenMode` + `setPwgenSeed` the keydown handler runs.

### Tests

**253 Rust + 430 frontend tests pass.**

## [0.43.1] — 2026-05-30

### Fixed — pwgen Alt+1…4 no longer hijacked by the global expander hotkey

Two issues with the v0.43.0 pwgen mode-switch shortcut:

1. **Alt+1 was opening the Settings tab.** If the user had the abbreviation expander enabled (default hotkey `Alt+Digit1`), pressing Alt+1 in our popup fired the *global* expander shortcut, which — on a fresh install with no Accessibility grant — emitted `expander-permission-needed` → the frontend switched to the Settings tab to show the permission banner. That was intrusive when the user is interacting with our own popup, not an external app.

   **Fix:** `hotkey::register_expander` now early-bails when Inspector Rust is the frontmost app (via `frontmost_app::name`, which uses NSWorkspace / AppleScript and doesn't need the Accessibility grant). When the popup owns focus the global hotkey is effectively a no-op, leaving the in-popup JS handler to do whatever the feature wants. Same early-bail added to `register_direct_slots`.

2. **Alt+1…4 was copying + hiding the popup.** Wrong UX — the user wants to tap Alt+1…4 several times to cycle through generated samples, then press Enter to commit. Now Alt+1…4 just switches the mode + regenerates; the password stays on screen + the popup stays open. Enter still copies + hides via the existing pwgen activate path.

### Files

- `core/rust-lib/src/expander.rs`: `inspector_rust_is_frontmost` now has a `_public` wrapper exposed for `hotkey.rs` callers.
- `core/rust-lib/src/hotkey.rs`: `register_expander` + `register_direct_slots` hotkey callbacks early-bail when Inspector Rust is frontmost.
- `core/frontend/src/App.tsx`: pwgen Alt+1…4 effect drops the `writeText` + `hidePopup` calls — pure mode-switch + regenerate.
- `core/frontend/src/components/PreviewPanel.tsx`: copy hints + tooltip text updated to "Enter copies".

### Tests

**253 Rust + 430 frontend tests pass.**

## [0.43.0] — 2026-05-29

### Added — `pwgen` mode-switch shortcuts (Alt+1…4)

While a `pwgen` row is selected in the popup, **Alt+1…4** switches the generator mode, regenerates the password with the new mode, copies to clipboard, and hides the popup — all in one keypress.

| Shortcut | Mode |
|---|---|
| `Alt+1` | All chars (A-Z a-z 0-9 + symbols) |
| `Alt+2` | Alphanumeric (no symbols) |
| `Alt+3` | Dictionary (English words + digit padding) |
| `Alt+4` | Leetspeak (dict + `a→@ e→3 i→1 o→0 s→$ t→7 …`) |

Mirrors the existing `Alt+Enter → alphanumeric + copy` shortcut. Uses `e.code = "Digit1"…"Digit4"` (W3C `KeyboardEvent.code`) not `e.key`, so it still works on German Mac keyboards where Alt+1 would otherwise type `¡`.

The mode-picker buttons in the preview pane now show each mode's `⌥1`-`⌥4` badge.

### Added — configurable popup hotkey (Settings → Popup hotkey)

The global shortcut that opens the search popup is now user-configurable from Settings. Pre-0.43.0 it was hard-coded to `Ctrl+Shift+V`; now any combination `parse_shortcut` accepts will do.

- New section **Settings → Popup hotkey** with `HotkeyCapture` widget + platform-aware preset chips:
  - macOS: `⌃⇧V (default)`, `⌘⇧V`, `⌘⇧Space`, `⌘J`
  - Windows: `Ctrl+Shift+V (default)`, `Win+Shift+V`, `Alt+Space`
  - Linux: `Ctrl+Shift+V (default)`, `Super+V`, `Super+Space`, `Alt+Space`
- Saved to the existing `settings` table under key `popup.hotkey`; restored at startup.
- Validation rejects collisions with the still-hard-coded `Ctrl+Shift+O/S/C/F` (OCR / Screenshot / Eyedropper / Finder) + the currently-armed expander hotkey + direct-slot hotkeys. On rejection the **old** hotkey stays armed (no orphaned popup access).

### Not yet — bare-modifier triggers (just ⌘ / Win / Super)

The OS-level global-shortcut plugin requires a non-modifier key, so registering a bare modifier ("just press ⌘ to open") isn't possible through the standard API. Adding it would need a separate `CGEventTap` (macOS) / `SetWindowsHookEx WH_KEYBOARD_LL` (Windows) / `libinput`-based monitor (Linux) and per-platform double-tap-vs-long-press logic. Tracked for a future release if there's demand — for now use any combo with at least one regular key.

### Files

- `core/rust-lib/src/hotkey.rs`:
  - New `pub struct PopupShortcutState` (Tauri state holding the current `Shortcut`).
  - New `pub const DEFAULT_POPUP_HOTKEY = "Ctrl+Shift+KeyV"` + `pub const KEY_POPUP_HOTKEY = "popup.hotkey"`.
  - New `pub fn register_popup(app, state, hotkey)` — collision-check + unregister-old + register-new. Validates against OCR / Screenshot / Eyedropper / Finder / expander / direct slots.
  - The popup registration is removed from `register(app)` (which now handles only the still-hard-coded globals).
- `core/rust-lib/src/commands.rs`: 3 new IPCs — `get_popup_hotkey`, `get_popup_hotkey_default`, `set_popup_hotkey`.
- `core/rust-lib/src/lib.rs`: manages `PopupShortcutState`; on startup, reads from settings (fallback to default) and calls `register_popup`. On failure (e.g. user-customised hotkey now colliding with something) falls back to the default so the popup is always reachable.
- `core/frontend/src/lib/ipc.ts`: 3 typed wrappers matching the new IPCs.
- `core/frontend/src/components/SettingsPanel.tsx`: new `PopupHotkeySection` component placed before the Text expander section.
- `core/frontend/src/App.tsx`: new `selectedPwgen` effect — Alt+1…4 keyboard listener firing only while a pwgen row is selected.
- `core/frontend/src/components/PreviewPanel.tsx`: pwgen mode buttons now display `⌥1`-`⌥4` badges; bottom hint updated to "`⏎ copy · ⌥1–4 switch mode + copy`".

### Tests

**253 Rust + 430 frontend tests pass.** No new tests added — the pwgen Alt+1-4 path reuses `generatePassword` (already tested), the popup-hotkey IPC path reuses the same code path as the existing `set_expander_config` (already tested via integration).

## [0.42.1] — 2026-05-29

### Changed — Transform chip overlay is now press-to-reveal (Cmd/Ctrl held)

The 12-chip "Transform" toolbar that surfaces under text / HTML / RTF / OCR previews was always-visible since it was added — taking ~2-3 rows of space at the bottom of the preview pane and pushing the actual clip content up. Hiding the content the user is actually trying to read defeats the purpose of the preview pane.

The toolbar is now **only rendered while Cmd (macOS) / Ctrl (Win+Linux) is held** — the same modifier the `Cmd/Ctrl+1…9` digit shortcuts already fire on. Release the modifier → it disappears + the text content expands back to fill the pane.

The digit shortcuts themselves still work without peeking at the overlay: the `keydown` handler is mounted regardless of toolbar visibility, so muscle-memory users who already know `Cmd+1` = "Remove vowels" never need the visual reminder.

### Files

- `core/frontend/src/hooks/useModifierHeld.ts` (new) — generic `boolean`-returning hook tracking platform-modifier hold state. Resets to `false` on window `blur` to dodge the "stuck modifier after Cmd+Tab" trap.
- `core/frontend/src/components/PreviewPanel.tsx` — `TransformBar` calls `useModifierHeld`; returns `null` when not held (keyboard `useEffect` keeps firing).
- `core/frontend/src/hooks/useModifierHeld.test.ts` (new) — 6 tests cover default-false, Meta + Control round-trip, blur-reset, accepting `metaKey` on non-modifier keys (Cmd+1 typed fast), and listener cleanup on unmount.

### Tests

**253 Rust + 430 frontend tests pass** (+6 for the new hook).

## [0.42.0] — 2026-05-29

### Changed — Windows wakelock now uses `SetThreadExecutionState` instead of cursor-jiggle

Sibling change to the v0.41.0 macOS fix. The Windows path keeps a worker thread alive while wakelock is on; on entry it calls `SetThreadExecutionState(ES_CONTINUOUS | ES_DISPLAY_REQUIRED | ES_SYSTEM_REQUIRED)` from `kernel32`, on exit it clears with `SetThreadExecutionState(ES_CONTINUOUS)`. The flag is per-thread and sticky between those two calls, so the worker just sleeps in 200 ms chunks waiting for the stop signal — no periodic re-arming, no `SetCursorPos`-jiggle, no visual blip.

Why this matters even though Windows generally honoured the old `SetCursorPos` jiggle (unlike macOS):

- **Group-policy-managed corporate Windows** can disable synthetic-input idle resets. `SetThreadExecutionState` is the documented + GPO-resistant API.
- Zero visual cursor disturbance every 60 s.
- No 60 s polling — the worker just blocks on the stop flag.
- Symmetric architecture with the macOS `caffeinate` path (both are "engage the kernel-side inhibit, hold, release").

### Files

- `core/rust-lib/src/wakelock.rs`:
  - New `mod win_power` (raw `extern "system"` FFI to `SetThreadExecutionState` from `kernel32`, no `windows`-crate feature added — pattern matches the existing raw macOS FFI in the file).
  - `worker` split into two `#[cfg]`-gated implementations: Linux keeps the jiggle loop with panic-shield; Windows engages power state on entry, sleeps for stop, disengages on exit.
  - The legacy `mod win` (`SetCursorPos` jiggle) is kept under `#[allow(dead_code)]` for documentation symmetry with the `#[allow(dead_code)] mod macos` from v0.41.0.

### Tests

**253 Rust + 424 frontend tests pass** (no test changes — the platform-internal CAS tests already split per OS in v0.41.0; Win path is covered by the shared `set_enabled_round_trip_returns_new_state`).

### Why 0.42.0

Backend swap on a tier-1 platform — same reasoning as v0.41.0's minor bump. macOS users see no change; Windows users see better reliability + no cursor twitch.

## [0.41.0] — 2026-05-29

### Fixed — wakelock now actually keeps macOS awake

Pre-0.41.0 the wakelock LED would pulse + the search-bar `wakelock1` command would report enabled, but **the screen still locked** after the user's "Require password after N minutes" timeout fired. The cursor-jiggle path (60 s `CGEventPost` mouse-moves) survives application-level idle detectors (Teams / Slack), but **does not** reset the macOS idle counter for screensaver / screen-lock on modern macOS — Apple hardens against synthetic `kCGEventMouseMoved` events being counted as user activity.

The fix replaces the macOS jiggle worker with a spawned `/usr/bin/caffeinate -disu` child process held alive while wakelock is on, killed on toggle-off. `caffeinate` raises proper IOPM kernel assertions (`PreventUserIdleSystemSleep` + `PreventUserIdleDisplaySleep` + `kIOPMAssertionTypeNoDisplaySleep`) — the supported way to keep macOS awake (and how Apple's own `caffeinate` CLI works internally). The screen now stays unlocked as long as the LED is on.

**Windows + Linux** keep the cursor-jiggle worker — those OSes don't ship an equivalent CLI in the base install. Future Win could use `SetThreadExecutionState(ES_DISPLAY_REQUIRED | ES_SYSTEM_REQUIRED)`; future Linux/Wayland could use `org.freedesktop.ScreenSaver` D-Bus inhibit.

### Files

- `core/rust-lib/src/wakelock.rs`:
  - New `WakelockState::caffeinate: Mutex<Option<std::process::Child>>` (macOS-only field; `handle` + `stop` are now `#[cfg(not(target_os = "macos"))]`-gated to the jiggle path).
  - `set_enabled(true)` on macOS spawns `caffeinate` with `Stdio::null()` on all 3 streams (no terminal noise).
  - `set_enabled(false)` on macOS calls `child.kill() + child.wait()` (no zombie).
  - CAS-based idempotency still applies — 16 racing `set_enabled(true)` callers still spawn exactly one child.
  - The legacy `mod macos` (jiggle FFI) is kept under `#[allow(dead_code)]` as documentation of the FFI shape, in case a future fallback wants it.
- 4 wakelock unit tests now: shared round-trip + panic-shield test, plus the idempotency + concurrent-CAS test in two variants (`stop`-Arc-pointer on non-mac, `caffeinate.id()` PID on mac).

### Tests

**253 Rust + 424 frontend tests pass.** 2 new macOS-specific tests verify the new `caffeinate` spawn / kill / no-double-spawn invariants.

### Why 0.41.0

A latent feature was advertised but didn't actually work on the primary platform. Bumping minor (not patch) because the macOS implementation backend swapped (jiggle → IOKit assertion via caffeinate) — observable in any monitoring tool that lists IOPM assertions (`pmset -g assertions`).

## [0.40.0] — 2026-05-25

### Added — `pwgen N` password generator with 4 modes

Type `pwgen 16` in the popup → generated 16-char password surfaces at the top of the list with the new `pwgen` chip. Four modes selectable via preview-pane buttons or keyboard:

| Mode | Charset | Example (`pwgen 16`) |
|---|---|---|
| **All chars** *(default)* | A-Z, a-z, 0-9, `!@#$%^&*()_+-=[]{};:,.?` | `7K$pX2#mQ@vN!9zR` |
| **Alphanumeric** | A-Z, a-z, 0-9 | `K7pXmQvN9zRwB2sT` |
| **Dictionary** | English words + digit padding to exact length | `BraveCoffee94Run` |
| **Leetspeak** | dict words with `a→@ e→3 i→1 o→0 s→$ t→7 l→1 g→9 b→8` | `8r@v3C0ff33Run` |

**Keyboard shortcuts on the pwgen row:**
- `Enter` — copy current password (current mode).
- `⌥ Enter` (Alt+Enter) — switch to alphanumeric mode + regenerate + copy in one shot. Quick path for "I want a password I can paste without breaking field validators that reject symbols".

**Preview pane:**
- The full password in big mono font (easy to eyeball-check).
- 4 radio-style mode buttons (active highlighted).
- `↻ Regenerate` button for fresh randomness without changing mode.
- Hotkey hint.

### Entropy

All four modes use Web Crypto's `crypto.getRandomValues` (CSPRNG, available since Node 19 in test env). `randInt(max)` does proper **rejection sampling** to eliminate modulo bias when the charset size doesn't divide 2³². Fallback to `Math.random` exists only for environments without Web Crypto — never hit at runtime.

### Length bounds

Minimum 4 chars (anything shorter is trivially brute-forceable); maximum 128 (web password fields commonly cap there). Anything outside that range — or any non-integer / negative — surfaces as a no-op (no entry in the list).

### Files

- `core/frontend/src/lib/pwgen-dict.ts` — 400 curated 4-7 letter English words. ~3 KB minified, no proper nouns / no ambiguous-looking glyphs (no `rn` → `m` lookalikes).
- `core/frontend/src/lib/pwgen.ts` — pure-TS generator with all 4 modes + CSPRNG.
- `core/frontend/src/lib/pwgen.test.ts` — 8 tests: exact-length invariant across all 4 modes × 8 lengths, charset guarantees, determinism (CSPRNG produces distinct outputs), leet-substitution presence.
- New `parsePwgenArg` in `commands.ts` + 5 unit tests (range, integer-only, edge cases).
- New `pwgen` entry in `COMMANDS`; new `PwgenEntryView` type + ListEntry kind.
- App.tsx owns `pwgenMode` + `pwgenSeed` state; `pwgenEntry` useMemo regenerates when query / mode / seed change.
- Activate handler: special-cased for `pwgen` — copies to clipboard via `@tauri-apps/plugin-clipboard-manager.writeText` (no paste-to-app — explicit user choice since you rarely want a generated password pasted into the previously-focused window).
- `useKeyboardNav.onEnter` signature widened to `(shiftKey, altKey)` so the Alt+Enter→alphanumeric shortcut works.
- PreviewPanel takes `pwgenMode` / `onPwgenModeChange` / `onPwgenReroll` props.

### Tests

+8 pwgen generator + +5 parser + +1 altKey-flag test in useKeyboardNav. **253 Rust + 424 frontend tests now pass.**

### Why 0.40.0

Substantial new user-facing surface: new search-bar command, new ListEntry kind, new preview-pane UX (4-mode radio + regenerate), new altKey keyboard semantic. Backwards-compatible. Minor digit bump.

## [0.39.0] — 2026-05-25

### Added — `timer N[s|min|h]` command with visual + audio notification

Type `timer 12` in the popup → 12-minute timer fires → macOS native notification + Glass system sound. Defaults: minutes (so `timer 12` = 12 minutes, the dominant pomodoro/cooking case).

**Parser (`parseTimerArg`)** accepts every spelling combination:

| Input | Result |
|---|---|
| `12` | 12 minutes |
| `12m`, `12 min`, `12 mins`, `12 minute`, `12 minutes`, `12 minuten` | 12 minutes |
| `30s`, `30 sec`, `30 secs`, `30 sek`, `30 sekunden`, `30 second(s)` | 30 seconds |
| `2h`, `2 hr`, `2 hrs`, `2 hour`, `2 hours`, `2 std`, `2 stunden` | 2 hours |
| `2,5 min`, `0.5 h` | comma + dot decimals supported |

Rejects: zero, negative, unknown units (`12 fortnights`, `12 d`), garbage suffixes.

**Backend (`core/rust-lib/src/timer.rs`)** spawns a worker thread per active timer (poll-sleep every 200 ms for responsive cancellation), then fires three notifications in parallel when it elapses:

1. **macOS native notification** via `osascript -e 'display notification …'` — top-right of screen, visible regardless of whether the popup is open. Quote-sanitised so a user-typed `"` can't break the AppleScript string.
2. **System sound** via `/usr/bin/afplay /System/Library/Sounds/Glass.aiff` — spawned (not `status()`), so the worker exits immediately even if audio takes ~500 ms to play through.
3. **Tauri `timer-fired` event** → popup, if open, shows a 4-second accent-coloured banner with the timer's label.

State is a `HashMap<TimerId, TimerSlot>` behind a `parking_lot::Mutex`; the frontend uses `list_timers` to count active timers for the footer's new `⏰ N` badge. `timers-changed` event fires on every start / cancel / fire so the badge updates without polling.

### Footer indicator

When ≥ 1 timer is active, a small `⏰ N` chip appears in the footer's left cluster next to the wakelock LED and the keyboard hints. Hover tooltip explains it will fire a macOS notification + Glass sound.

### Frontend wiring

- New `parseTimerArg(arg)` in `lib/commands.ts` + 9 unit tests covering every alias / case-sensitivity / German term / decimal format / rejection path.
- New `timer` entry in the `COMMANDS` catalogue + `CommandKind`.
- `commandEntry` switch surfaces a runnable command row with the parsed label (`Start timer · 12 minutes`).
- Activate handler dispatches via new `startTimer` IPC.
- App.tsx now subscribes to `timers-changed` (recount → footer) + `timer-fired` (set banner state, 4 s dwell) using the v0.38.2 `useTauriEvent` hook (no listener leak).

### Tests

+9 frontend (`parseTimerArg` — bare-number default-minutes, all unit aliases, singular/plural labels, case + decimal handling, every rejection class). **253 Rust + 412 frontend tests now pass.**

### Why 0.39.0

Substantial new user-facing feature surface: new search-bar command, new IPC trio, new Rust module, new footer indicator, new toast banner. Backwards-compatible. Minor digit bump.

## [0.38.2] — 2026-05-25

### Fixed — Pong bot div-by-zero on stationary ball + 11× listener-leak race

Two audit findings.

**A — `botBehavior` div-by-zero on `ballVx == 0`.** Pre-0.38.2 the predict-intercept branch fired on `ballVx > 0`. With `ballVx` exactly 0 (theoretical: serve-delay state, or a sub-frame axis-aligned bounce), the formula `dt = (botX - ballX) / ballVx` produced `Infinity`, `predictedY = ballY + ballVy * Infinity = ±Infinity`, then `clamp(0, fieldH)` → `fieldH` or `0`. Combined with the v0.38.0 hardcore-bot 15.7 px/frame cap, the paddle would jerk to a field edge. **Fix:** threshold is now `ballVx > 0.01` — anything below counts as "not approaching" and routes to the existing idle-to-centre branch. +2 regression tests pinned.

**B — Listener-on-unmount race (11 sites).** All `useEffect`-based Tauri event subscriptions in `App.tsx` had the standard race:

```tsx
let unlisten: UnlistenFn | undefined;
void listen("foo", handler).then(u => unlisten = u);
return () => unlisten?.();
```

If the component unmounts before the `listen()` promise resolves, the cleanup runs with `unlisten === undefined` → no-op, and the listener leaks for the app's lifetime. Symptom: under React strict-mode double-mount in dev, every event delivered twice; in production, slow leak across popup show/hide cycles.

Fixed two ways:
1. **6 simple single-listener cases** converted to a new `useTauriEvent(name, handler, deps?)` hook in `core/frontend/src/hooks/useTauriEvent.ts`. The hook owns the cancelled-flag + cleans up orphan listeners that resolve post-unmount.
2. **3 stateful / multi-listener cases** kept inline with a `cancelled` flag pattern: bruno-defaults-changed (paired with an IPC fetch), finder-loaded + finder-denied (two sequential listens), wakelock-changed (paired with the v0.37.1 `eventAlreadyFired` flag).

### Tests

+2 frontend (`botBehavior` Vx-0 + Vx-below-threshold). **253 Rust + 403 frontend tests now pass.**

### Why 0.38.2

Pure bug fixes. The Pong fix is a real crash-class issue (Infinity propagation through later code); the listener race was a slow leak. No IPC break, no behaviour change for the happy path. Patch-level → `0.x.y`.

## [0.38.1] — 2026-05-25

### Fixed — Pong mouse keeps working when cursor leaves the canvas

v0.37.1 moved the mouse listener from `window` to `canvas` to stop the keys-vs-mouse fight, but that meant the paddle stopped tracking the cursor as soon as it left the play field — annoying because `cursor: none` (v0.38.0) hides the cursor *inside* the canvas, so the user often has the cursor parked outside or off-screen while playing.

Better fix: listener back on `window` (so off-canvas + off-window movement reaches us), but **skip mouse updates while any paddle key is currently held** (`s.keys.up || s.keys.down`). Keys still win during keystrokes, mouse wins between. Off-canvas cursor → still drives the paddle.

The clientY-to-fieldY mapping uses the canvas's `getBoundingClientRect`; even when the cursor sits outside the rect, the formula produces a usable logical Y that `clamp` pins to the field bounds — sliding the cursor off the top/bottom edge parks the paddle at the corresponding extreme.

Header hint updated: "↑↓ / W/S / mouse" (was: "mouse on field").

## [0.38.0] — 2026-05-25

### Changed — Pong (`getshaky`): rubber-band AI + ball prediction + cursor hides on canvas

Three changes to the Pong easter egg, requested by the user. The bot is now actually a challenge, with a self-balancing dynamic that keeps matches close.

**1. Cursor hidden over the play field while the match is live.** Mouse controls the paddle, so the visible cursor was just a distraction during fast rallies. `cursor: none` on the canvas during `phase === "playing"`; stays visible during `intro` (so the user sees the page they triggered) and during `over` (so the rematch button is click-targetable).

**2. Rubber-band AI** — new `botBehavior(state)` in `lib/pong.ts` replaces the v0.37.x `botMaxSpeed(botScore)`. Takes *both* scores plus the live ball state and returns `{ targetY, maxSpeed }`. Skill multiplier curve:

| Score state | Skill | Max speed | Behaviour |
|---|---|---|---|
| Bot leads by 2+ | 0.45× | ~4.3 px/frame | **Plays badly** — slow paddle + ~50 px tracking error → human catches up |
| Bot leads by 1 | 0.78× | ~7.4 px/frame | Slightly slow |
| Tied | 1.00× | 9.5 px/frame | Baseline hard |
| Behind by 1 | 1.18× | ~11.2 px/frame | Slightly faster |
| Behind by 2+ | 1.35× | ~12.8 px/frame | Hard |
| **Player one away from winning** | **1.65×** | **~15.7 px/frame** | **HARDCORE** — perfect tracking, near-max ball-speed paddle. Match-point overrides any lead-based throwing. |

**3. Ball-intercept prediction.** When the ball moves toward the bot (`ballVx > 0`), the bot now predicts where it'll be at the bot's paddle column by straight-line extrapolation (ignoring wall bounces — refinement for later) instead of just chasing the live `ballY`. Makes the bot proactive — sharp-angle shots that used to slip past now get intercepted. When the ball moves *away*, the bot drifts toward field-centre as a defensive idle posture.

**Deterministic tracking error.** Low-skill bots add up to ±60 px error to their target via a pure `pseudoNoise(seed)` hash (FNV-1a-style `fract(sin)` hack) — no `Math.random`, so the bot's behaviour is reproducible per game state and unit-testable.

### Tests

+13 frontend tests in `pong.test.ts`:
- 3 `pseudoNoise` (determinism, bounds, distinct seeds).
- 10 `botBehavior` covering each skill bucket + ball prediction (forward + with vertical velocity + ball moving away) + the field-clamp invariant.

**253 Rust + 401 frontend tests now pass.**

### Why 0.38.0

User-feelable behaviour change (the bot now plays seriously) + new exported API (`botBehavior`, `pseudoNoise`). `botMaxSpeed` kept as `@deprecated` for the existing tests' baseline. Minor digit bump.

## [0.37.1] — 2026-05-25

### Fixed — 5 audit findings + Pong input-fight

Five real bugs caught in an audit pass over the v0.36–v0.37 surface, plus a UX glitch in the Pong easter egg.

**A — `app_launcher::icon_png_base64` race-condition with temp file.** Pre-0.37.1 the `sips` output path was `inspector-rust-appicon-<pid>.png` — PID is constant for a single process, so two concurrent `get_app_icon` IPCs (user scrolls list quickly, multiple rows lazy-load in parallel) both wrote to the SAME path → last writer wins → first reader gets the wrong icon → wrong icon cached for the path → wrong icon shown forever. Fix: per-call atomic counter suffix (`-<pid>-<seq>.png`).

**B — Wakelock LED init-state race.** The `wakelock-changed` listener registration and the initial `wakelock_get()` fetch were both async, with a ~10 ms window where an event-driven update could arrive *before* the fetch completed → fetch's stale value then overwrote the fresher event-set state → LED flickered wrong. Fix: register the listener FIRST, set a flag when an event has already fired, and skip the initial-fetch's setState if the flag is set.

**C — Wakelock worker died silently on `jiggle_cursor` panic.** A future FFI break (macOS update changing `CGEventCreate`-style symbol signatures) would propagate the panic up the worker thread and kill it — leaving `state.active == true` but no actual jiggling happening. LED-on-but-machine-still-sleeps. Fix: `std::panic::catch_unwind(AssertUnwindSafe(jiggle_cursor))` inside the loop logs + continues.

**D — Screenshot Editor: clicking the canvas during a text-input required two clicks.** First click only blurred the input (which committed via onBlur); second click finally triggered the action. Native macOS apps (TextEdit, Pages) commit + act on a single click. Fix: `onCanvasMouseDown` now commits any pending text-input inline before dispatching the click's normal action.

**E — App icon cache grew unbounded.** Was a plain `HashMap<String, String>` — no eviction. Worst-case 500 apps × 5 KB icon = 2.5 MB. Not catastrophic but not defensive. Fix: replaced with `IconCache` LRU (FIFO eviction by insertion order), capped at 100 entries (~500 KB). +3 unit tests pin the cap behaviour, overwrite semantics, and clear().

### Fixed — Pong (`getshaky`): mouse + W/S keys fought each other

The mouse handler was on `window`, so *every* cursor movement anywhere in the popup wrote to `playerY` — meaning if the user pressed W to fly up but their mouse cursor happened to be at canvas Y=200, every tiny mouse twitch snapped the paddle back to 200, paddle looked stuck. Fix: register the mousemove listener on the canvas itself, so off-canvas movement no longer fights the keys. Mouse + keys now coexist contextually exclusive — mouse owns when hovering the play field, keys own otherwise. Header hint updated: "↑↓ / W/S / mouse on field".

### Tests

- +3 Rust tests for `IconCache` (cap eviction, overwrite-keeps-position, clear).
- +1 Rust test for the `catch_unwind` panic-shield semantics used by the wakelock worker.
- **253 Rust + 388 frontend tests now pass.**

### Why 0.37.1

Pure bug fixes — no IPC break, no new feature, no behaviour change for the happy path. Patch-level → `0.x.y`.

## [0.37.0] — 2026-05-25

### Added — Spotlight-like app launcher in the popup search bar (macOS)

Type the start of an app name in the popup → an "app" row surfaces at the top of the list with the app's real icon → Enter launches it (activating an already-running instance instead of spawning a duplicate, via macOS Launch Services). One row, top of the list — Spotlight-like, never crowds the popup with marginal matches.

**Backend (`core/rust-lib/src/app_launcher.rs`)** scans the four standard macOS app directories at startup:

- `/Applications`
- `~/Applications`
- `/System/Applications`
- `/System/Applications/Utilities`

Top-level only, no recursion past `*.app`. Display name = the bundle's filename without the suffix (matches `CFBundleDisplayName` for ~99 % of installed apps). Results sorted alphabetically + deduped by path. Typical machine: 150–400 apps, scanned in 20–100 ms once at startup.

**Launching** via `/usr/bin/open <path>` — macOS Launch Services standard. Already-running instances get activated, not duplicated.

**Icons** (lazy): only the currently-selected app row triggers `get_app_icon`. First call shells out to `sips -s format png -z 128 128 <Resources/*.icns>` (~50 ms cold), result base64-encoded + cached in an `AppIndex.icons` HashMap. Re-selecting the same app = HashMap lookup. Icons fall back to a generic `<AppWindow>` lucide icon while loading or if the bundle has no standard `.icns`.

**Match heuristic** (pure-TS, client-side):

1. Exact prefix match wins (`saf` → Safari, `cal` → Calculator if it comes before Calendar alphabetically).
2. Substring match falls back (`code` → Visual Studio Code).
3. Anything that doesn't prefix- or substring-match: no app row. Spotlight-like — typos don't launch random apps.

The match is **suppressed** when a complete power-command parses (`kill safari` should kill, not launch).

**Settings**: not in v1; the `refresh_apps` IPC exists for a future "Refresh app index" button in the Settings tab. For now, the index is rebuilt on app restart.

### Tests

+4 Rust unit tests: scan finds Terminal.app, results lowercased + alphabetically sorted + deduped. Real-filesystem tests against the running macOS.

**249 Rust + 388 frontend tests now pass.**

### Why 0.37.0

Substantial new user-facing feature surface: new ListEntry kind, new IPC trio, new top-level Rust module, new lazy-icon UX, new lucide icon (AppWindow). Backwards-compatible — no IPC break. Minor digit bump.

## [0.36.0] — 2026-05-24

### Added — Wakelock LED indicator in the popup footer

When `wakelock=1` is active, a small pulsing red LED + `wake` label now appears at the left edge of the popup footer (next to the keyboard-shortcut hints). Toggling `wakelock=0` makes it disappear. Hovering shows a tooltip explaining what it means and how to disable.

The LED itself is a 8×8 px `bg-red-500` dot with a soft red box-shadow bleed-glow, animated via a new `wakelockPulse` keyframe (1.6 s ease-in-out cycle, opacity 0.55→1, shadow 3px→5px glow). Slow enough to read as a gentle status pulse, not a frantic warning.

**Event-driven, no polling.** Backend `commands::wakelock_set` now emits a `wakelock-changed` event with the resulting boolean state after every successful toggle. Frontend reads the initial value once on mount via `wakelock_get`, then subscribes to the event for updates.

### Tests

+3 frontend tests for the LED visibility (hidden default / hidden when false / visible when true).

**245 Rust + 388 frontend tests now pass.**

### Why 0.36.0

User-visible new feature (LED indicator). Backwards-compatible: `wakelockActive` is an optional prop on `Footer`, IPC surface unchanged. Minor digit bump.

## [0.35.2] — 2026-05-24

### Fixed — Three audit findings: timer leak, TOCTOU race, hung-osascript wedge

Three correctness issues spotted during an audit pass, all real but low-frequency. None of them surfaced via user reports yet; better caught now than after a bug report.

**1. `ScreenshotPreview` "Copied" toast timer leaked on unmount.** Clicking Copy then immediately closing the preview within 1.4 s would fire `setCopied(false)` on a stale component, triggering React's "Can't perform a state update on an unmounted component" warning. Fixed by tracking the timer ID in a `useRef` + clearing it both before re-arming and in an unmount-effect cleanup.

**2. `wakelock::set_enabled` TOCTOU race.** The pre-0.35.2 code did `load → compare → store`. Two concurrent `set_enabled(true)` IPC calls could both observe `active=false`, both pass the equality check, and **both spawn a worker thread** — leaving one orphaned (its `stop` Arc overwritten by the second call in `state.stop`, the first worker now running on a now-unreachable stop flag, ticking forever until process exit). Fixed by replacing the load+compare+store with a single `compare_exchange` — the losing thread bails without doing any side-effects. Added 3 new unit tests including a 16-thread concurrent torture test that pins the invariant.

**3. `osascript` calls had no timeout.** Both `frontmost_app::name()` and `finder_selection::read()` shell out to `/usr/bin/osascript` and block on `.output()`. If the target app is hung (frozen Finder, stuck System Events daemon), the call blocks forever — wedging the hotkey handler indefinitely. New module `osascript_util` provides a watchdog wrapper: `Command::spawn()` + `try_wait()` poll loop with `Child::kill()` on timeout. `frontmost_app` uses a 1.5 s cap; `finder_selection` uses 2 s (more headroom for large selections on slow network volumes). Two unit tests pin the behaviour: a fast script returns `Done`, a `delay 5` script is killed within ~250 ms.

### Tests

- +3 Rust wakelock tests (round-trip, idempotent-no-double-spawn, concurrent 16-thread CAS torture).
- +2 Rust osascript-util tests (quick-script Done, slow-script TimedOut + killed in ~250 ms).
- +1 expander test (`block_reason_round_trips_through_anyhow`).
- **245 Rust + 385 frontend tests now pass.**

### Why 0.35.2

Pure bug fixes — no IPC change, no new feature, no behaviour change for the happy path. Patch-level → `0.x.y`.

## [0.35.1] — 2026-05-24

### Fixed — Expander silent-no-op (or wrong-paste!) in terminals

User report: `mfg + Alt+1` expands in CotEditor but does nothing in Terminal.app / iTerm2. Root cause was actually worse than "silent no-op":

1. AX read fails for terminals (no AX-exposed input line) → falls to the clipboard cycle.
2. The clipboard cycle synthesises `Option+Shift+Left` to select the previous word + `Cmd+C` to copy it.
3. **In terminals, `Option+Shift+Left` is not a selection** — it becomes an ESC-sequence (`ESC b` / readline word-back) that the shell interprets as text input. **Nothing gets selected; nothing new lands on the clipboard.**
4. We then read the clipboard, get the *old* contents back, look it up against the snippet table. **If the old clipboard text happens to match a configured abbreviation, we paste the WRONG body** into the terminal command line.

Two-layer fix:

**1. Terminal-frontmost short-circuit.** New `is_terminal_frontmost()` helper checks `frontmost_app::name()` against an allow-list (`Terminal`, `iTerm`, `iTerm2`, `Warp`, `kitty`, `Alacritty`, `Ghostty`, `WezTerm`, `Tabby`, `Hyper`) + substring catch-all. When matched, `expand_at_cursor` bails before the clipboard cycle even starts, with new sentinel `ax.terminal_unsupported`.

**2. Clipboard-unchanged guard.** Even for non-terminal apps that mistreat the keystroke selection (some browser text fields with custom key handlers, etc.), `expand_via_clipboard` now compares the post-cycle clipboard text against the saved pre-cycle text. If they're equal — meaning our select+copy was a no-op — bail with the same sentinel instead of looking up stale clipboard contents.

**Loud failure UX.** The hotkey handler reacts to `BlockReason::TerminalUnsupported` by **opening the popup** with the search bar focused + an 8-second amber hint banner: "Text expansion can't work in terminals. Workarounds: (a) type the abbreviation here in the popup, press Enter to paste; OR (b) configure a Direct hotkey → snippet in Settings (those bypass reading and work in any app, terminals included)." The user knows exactly what happened and what to do.

New tests:
- `error_sentinel_is_stable` extended to pin the new sentinel.
- `block_reason_round_trips_through_anyhow` — pins the `to_sentinel` / `from_error` round-trip for all five variants.

### Why 0.35.1

Real-world bug report fix. No new feature surface, no IPC break. Patch-level → `0.x.y`.

## [0.35.0] — 2026-05-24

### Performance — Expander: caching, batched-AX, smart sleeps (~80–150 ms faster per expansion)

Seven optimisations on top of the v0.34.0 security work — every one based on actual measurement of where the expander loop spends time.

**Caching: 3-4 redundant inits per expansion → 1 cached singleton each.**

| Resource | Pre-v0.35 | v0.35 |
|---|---|---|
| `Enigo::new()` | 3-4× per expansion (one per `select_previous_word` / `send_copy` / `send_paste` / `send_backspaces`) | Cached `OnceLock<Mutex<EnigoCell>>`, init once |
| `IUIAutomation` (Windows) | 2× per expansion (one for `read_word`, one for `is_focused_field_secure`) | Cached `OnceLock<Mutex<UiaCell>>`, init once |
| macOS `AX*` CFString constants | Allocated + released on every call (~5 strings × ~4 calls) | Cached, deliberately-leaked `CFStringRef` per attribute name |

**macOS AX batched read.** `read_focused()` now uses `AXUIElementCopyMultipleAttributeValues` to fetch `AXValue` + `AXSelectedTextRange` in a single XPC round-trip instead of two sequential `AXUIElementCopyAttributeValue` calls. Each AX call is ~2-5 ms; one batched vs. two sequential saves ~5 ms per expansion.

**Smart Alt-release wait.** Pre-v0.35 the handler slept a flat 40 ms at the top of `expand_at_cursor` to let the hotkey's own Alt come up before synthesising chords. Now polls the Alt key state directly:

- **macOS** — `CGEventSourceKeyState(kVK_Option_Left / Right)`.
- **Windows** — `GetAsyncKeyState(VK_MENU)`.

If Alt is already released (the dominant case for any fast typist), the wait is **0 ms**. If still held, we tick at 8 ms granularity up to 80 ms. Median user saves the full 40 ms.

**Background clipboard restore.** `paste_over_selection` + `expand_via_clipboard` used to block the caller for 180 ms after paste, waiting for the target app to consume the body before restoring the user's clipboard. Now the restore is **spawned in a background thread**: the expander returns immediately after the visible paste, and a worker waits 120 ms then checks if the clipboard still equals our body. If yes → restore the saved text. If no (user / another app wrote something in the meantime) → leave it alone, don't clobber. User-perceived expansion latency drops by ~180 ms.

`WatcherState` now derives `Clone` (cheap — two `Arc::clone`s) so the background thread can take an owned handle.

### Reliability — Stale direct-slot pruning

If you delete a snippet that's bound to a direct hotkey, the slot would previously linger forever pointing at a deleted ID — silent no-op on every press, log spam on each. v0.35 sweeps stale slots once at startup via the new `expander::prune_stale_direct_slots(db)`, called in `lib.rs::run::setup` before `register_direct_slots` arms the global shortcuts.

### Code quality — Typed `BlockReason` enum

The four expander error sentinels (`ax.permission_denied`, `ax.secure_input_active`, `ax.inspector_frontmost`, `ax.password_field`) now route through a typed `expander::BlockReason` enum. Hotkey handlers pattern-match on the enum instead of doing fragile string equality on `e.to_string()` — fewer copy-paste typos, easier to spot in code review. The string sentinels stay as the public IPC surface (`BlockReason::to_sentinel()` and `::from_error()` round-trip).

### Why 0.35.0

User-feelable latency improvement (~80-150 ms faster per expansion median) plus a real reliability fix (stale slots) and a typed-API refactor. No breaking changes to the IPC surface. Minor digit bump.

## [0.34.0] — 2026-05-24

### Security — Text-expander hardening across all OSes

Four new safety gates fire **before** the expander does any AX/UIA query or keystroke synthesis. Each one solves a real failure mode that v0.33.x could hit.

**1. Password-field refusal (macOS + Windows).** Before reading the focused field, we now query its security flag and refuse to expand into a password input:
- **macOS** — `AXSubrole == "AXSecureTextField"` on the focused element (catches Cocoa `NSSecureTextField` + WKWebView'd `<input type="password">`).
- **Windows** — `IUIAutomationElement::CurrentIsPassword` on the focused element (catches WinUI / WPF / WinForms password boxes + legacy Win32 EDIT with ES_PASSWORD style).

Without this, an unfortunate `mfg`-typed-in-password-field could expand the signature into a credential store or sudo prompt. New sentinel `ax.password_field`; backend emits `expander-blocked` event with reason `"password"`; popup (if open) shows an amber banner.

**2. macOS `IsSecureEventInputEnabled` check.** When the OS-level secure-event-input flag is on (typical for sudo prompts, password dialogs, some terminal apps), `CGEventPost` is silently dropped at the HID layer. Pre-0.34 the expander would fire, fail invisibly, and the user wondered why nothing happened. Now we probe via `Carbon::IsSecureEventInputEnabled` and bail with sentinel `ax.secure_input_active` + the same banner reason `"secure_input"`.

**3. Inspector-Rust-frontmost guard.** If the user has the popup open and accidentally fires the expander hotkey, the expansion used to dispatch into our own search bar (no-op at best). Now `frontmost_app::name()` is checked first and the expansion is silently skipped with sentinel `ax.inspector_frontmost`.

**4. Windows: clipboard-paste replaces `enigo.text()`.** The old replace path on Windows did `Backspace × N + enigo.text(body)` — which translates each char to a SendInput key event. That breaks:
- Dead-key layouts (US-International `"` + `e` → `"e` instead of `ë`).
- Active IMEs (CJK / Korean input).
- Supplementary-plane Unicode (emoji, math symbols).
- Speed on long bodies (each char is press + release).

New path mirrors macOS: save clipboard → write body → `Ctrl+V` → restore. IME-safe, dead-key-safe, fast. Adds a 4 ms pace gap between Backspaces too (same fix v0.33.0 made on macOS).

**5. macOS AX replace verification — poll instead of fixed sleep.** v0.33.x slept 15 ms after the AX `setAttributeValue` then re-read once to verify. Slow Electron apps occasionally take 20-40 ms to apply, and we'd mis-classify those as `SelectionActive` then double-paste. Now polls every 5 ms up to 60 ms total — returns fast (5-10 ms) when the app is snappy, gives slow ones a fair shake.

### Frontend

- New `expander-blocked` event listener in App.tsx with a 4-second amber banner explaining what happened ("focused field is a password input" / "secure event input is active"). Banner only fires if the popup is already visible — the safety guards explicitly don't steal focus from a password field by raising the popup.

### Why 0.34.0

User-visible behaviour change (expansions can now be blocked, with reasons). Plus a real cross-platform bug fix (Windows IME / dead-keys). Minor digit bump.

## [0.33.0] — 2026-05-24

### Added — `bruno`: Brutto/Netto-Rechner als Power-Command

Type **`bruno 60000`** (yearly gross) or **`bruno 5000m`** (monthly gross) in the search bar and get a full German income-tax + social-contributions breakdown for Steuerjahr 2025 (§32a EStG, simplified). Inline row shows net/month + net/year + Abgabenquote; preview-pane shows the full split (KV / PV / RV / AV + ESt / Soli / Kirche + Grenzsteuersatz). Enter copies the net amount to the clipboard (period-matched: `bruno 5000m` → monthly net, `bruno 60000` → yearly net).

- **Smart defaults**: Steuerklasse I, NRW, 0 children, no church, 2.45 % health-insurance surcharge (TK 2025). Override per user in **Settings → Bruno** (tax-class selector, all 16 federal states, kids spinner, church toggle, health-insurance surcharge numeric). Persisted via SQLite `settings` table; `bruno-defaults-changed` event refreshes the popup without restart.
- **Pure-TS compute** (`core/frontend/src/lib/bruno.ts`) — no IPC round-trip per keystroke. Ported from the maintainer's [steuerschleuder](https://steuerschleuder.celox.io/) web app. Number-format-tolerant parser (`bruno 60.000` ↔ `bruno 60,000` ↔ `bruno 60000`).
- **32 new frontend tests** (parser + compute + edge cases) + **4 new Rust tests** (settings round-trip).
- Backend: new `core/rust-lib/src/bruno.rs` owns only the persisted defaults (compute lives in TS for instant feedback). New IPCs `bruno_get_defaults` / `bruno_set_defaults`.

### Fixed — Text expander pollution & backspace timing

Two real bugs in the expander code, caught during a code audit:

1. **`paste_over_selection` and `expand_via_clipboard` polluted history** — they wrote the snippet body to the clipboard without arming `mark_self_write`, so the clipboard watcher captured every expansion as a new history entry (and sometimes the restored clipboard too). Pre-v0.33.0 every `Alt+1` expansion silently added the snippet body as a "new" clip.
   - **Fix:** thread `Option<&WatcherState>` through `expand_at_cursor` / `paste_snippet_body` / `expand_via_clipboard` / `paste_over_selection`; arm the watcher before BOTH the body-write and the clipboard-restore. Hotkey handlers in `hotkey.rs` pass `app.try_state::<WatcherState>()`. Backward-compatible signature: `None` = no protection (used in tests).
2. **`send_backspaces` synthesised key events with zero pacing** — older Electron + IME-active terminals coalesce or drop consecutive Backspace presses, leaving a residual character before the snippet body. **Fix:** 4 ms pace gap between presses (skipped after the final key so we don't add idle time before paste). Total overhead: <80 ms for a 20-char abbreviation — imperceptible.

### Docs — README refresh + new image + badges + LoC

- **New hero image** (`docs/ir-w1024.png`, 1.9 MB) — replaces the v3 inspector-rust.png + ir-ff-w1024-optimized.png pair in both READMEs.
- **+5 badges** in the status block: Last commit, Issues, Stars, Tests (235 Rust + 385 TS), Code Style (clippy + eslint).
- **Feature-matrix expansion** with v0.28.0–v0.33.0 entries: `freeze`, `wakelock`, Finder selection actions, resize-preset autocomplete, `bruno`, screenshot preview HUD, annotation editor, app-name filenames.
- **5 new feature sections** (Screenshot preview HUD + editor, Finder selection actions, Bruno, freeze, wakelock) in both `README.md` and `README.de.md`.
- Test counts updated: 213 + 162 → **235 Rust + 385 TS**.

### Why 0.33.0

New user-facing power command (bruno) + bug fixes in the expander (history pollution was real and user-visible). Additive on the IPC surface; backwards-compatible. Minor digit bump.

## [0.32.0] — 2026-05-24

### Added — CleanShot-X-style preview HUD, annotation editor, app-name filenames

Three additions, each useful on its own, packaged together because they all flow from the same screenshot pipeline.

**1. New preview HUD.** The screenshot-preview window is now a CleanShot-X-style dark card with the screenshot itself as the background and six controls floating on top:

- **X** (top-left) — close + discard the capture.
- **Pin** 📌 (top-right) — toggle pin state. While pinned, a *subsequent* screenshot doesn't replace the on-screen preview (new PNG still goes to clipboard + history as usual). Frontend-driven optimistic state, backed by an `AtomicBool` in `PendingScreenshot`.
- **Copy** (centre) — re-write the image to the clipboard. Keeps the preview open. 1.4 s "Copied" confirmation chip.
- **Save** (centre) — write to `~/Downloads` with the app-name prefix + clipboard + history + close.
- **Pencil** ✏️ (bottom-left) — open the annotation editor (see below).
- **Cloud** ☁️ (bottom-right) — placeholder, no-op, tooltip "Coming soon" — wired in a future commit when we pick a host.

**2. Annotation editor.** New Tauri window `screenshot-editor` (routed in `main.tsx` by window label). Five tools:

- **Arrow** (A) — line + filled arrowhead, stroke + colour configurable.
- **Text** (T) — click position, inline overlay input, Enter commits.
- **Rectangle** (R) — empty-outline box.
- **Highlight** (H) — translucent yellow marker, always #facc15 (ignores colour picker on purpose).
- **Blur** (B) — pixelate the underlying source pixels (mosaic, sampled from the original screenshot — non-destructive across undo/redo). Block size scales with the stroke-width slider.

Hotkeys: `⌘Z` / `⌘⇧Z` undo/redo, `⌘S` save, `Esc` cancel. Single-key tool shortcuts (A/T/R/H/B). 4 colour presets (red/yellow/white/black). 2–16 px stroke slider. Canvas is sized to the screenshot's natural pixel dimensions so the saved PNG is full-resolution; CSS scales to fit the viewport. Save bakes the canvas to PNG via `canvas.toDataURL`, ships it to the backend, which writes it as `<App>-<ts>-edited.png`, pushes to clipboard + history, closes the editor, re-shows the preview with the edited image.

**3. App-name in filenames.** The screenshot pipeline now captures the frontmost app's name (`osascript` → `tell application "System Events" to get name of first application process whose frontmost is true`) BEFORE the region picker opens (so we don't catch ourselves). Saved files become **`<App>-YYYYMMDD-HHMMSS.png`** (or `Screenshot-…` if the lookup fails — never blocks the save). Alphabetical sort in Finder groups all screenshots of the same app together. Edited variants get the `-edited` suffix. Uses the same Automation TCC grant the Finder-selection feature already needs.

### Backend changes

- New module `core/rust-lib/src/frontmost_app.rs` — best-effort `osascript` wrapper, 4 unit tests pinning the sanitiser (path separators, control chars, length cap, Unicode).
- New module `core/rust-lib/src/screenshot_editor.rs` — owns the editor webview, the `editor_save` (decode base64 → write Downloads → clipboard + history → re-show preview) and `editor_cancel` (close + re-show preview) IPCs.
- `PendingScreenshot` extended: now holds `current: Mutex<Option<Pending>>` (path + app_name) + `pinned: AtomicBool`. New IPCs `get_pending_screenshot_info`, `set_screenshot_pinned`, `screenshot_preview_copy`. `screenshot_preview_save` updated to bake the app name into the destination filename.
- `commands::run_screenshot_pipeline` captures `frontmost_app::name()` before `hide_popup`, respects the `pinned` flag (skips preview replacement but still writes to clipboard + history).

### Misc

- Tauri capabilities updated on all three platforms — `screenshot-editor` window added to the allow-list alongside `popup` + `screenshot-preview`.
- Frontend `main.tsx` routing extended to mount `<ScreenshotEditor>` for the new window label.

### Why 0.32.0

New user-facing surface (new preview HUD, new editor window, new filename schema), additive on the backend (existing IPCs untouched apart from the filename change in Save). Minor digit bump.



## [0.31.0] — 2026-05-24

### Added — `optim` on Finder files + resize-preset autocomplete

Three small but compounding improvements to the v0.30.0 Finder-selection flow.

**1. `optim` for Finder PNGs.** Same shape as `rz`: select one or more PNGs in Finder, `Ctrl+Shift+F`, type `optim`, Enter. Each PNG is run through oxipng (lossless, max compression) and written next to the source as `<stem>-optim.png`. Non-PNG selections are skipped (oxipng is PNG-only — JPEG support would need `mozjpeg` and is deferred). Mixed selections work; only the PNGs get touched. Originals are untouched. New backend `image_ops::optimize_file_to_neighbor(src)` + IPC `optimize_file(path)`. Outside finder-mode, `optim` still does the v0.18.0 thing (clipboard PNG → `~/Downloads/inspector-rust-optim-<ts>.png`).

**2. Multi-file resize.** Already shipped in v0.30.0 — `rz <W>x<H>` with multiple Finder images selected runs in parallel (`Promise.all`) and writes a `<stem>-<W>x<H>.<ext>` for each. Documented now in the CHANGELOG since the user asked.

**3. Resize-preset autocomplete.** Type `rz` (or `rz <partial-digits>`) and a list of preset dimensions appears in the suggestion list — `1920x1080`, `1280x720`, `1024x768`, `800x600`, `500x500`, `200x200`, `100x100`. Each is a labelled suggestion ("Full HD · 1920×1080", "HD · 1280×720", …). Filter narrows as you type (`rz 19` → only `1920x1080`; `rz 5` → only `500x500`).

Three keys do different things on a focused preset row:

- **Enter** — runs the resize directly (operates on Finder selection if in finder-mode, else clipboard image).
- **Tab** — fills the preset's completion into the search bar, parks the caret at the end. Lets you tweak before hitting Enter.
- **→ (Arrow Right)** — same as Tab, but *only when the caret is already at the end of the input* (so → still moves the caret within typed text otherwise).

### Behind the scenes

- New pure function `resizePresetSuggestions(query)` in `core/frontend/src/lib/commands.ts`. Filter-by-prefix on the dimension string; returns empty once the user typed a complete `WxH` (the runnable command row carries the load from there). 7 new unit tests pin the behaviour.
- New `command-suggestion` Enter branch in App.tsx: if the completion parses as a complete `resize` command, dispatch the resize directly (finder vs. clipboard logic mirrored from the regular `command` branch). Otherwise the existing autocomplete-only behaviour.
- Global keydown handler attached when a `command-suggestion` row is selected: intercepts Tab unconditionally, and → only when the caret is at the input's end. Same shape as the existing opener `← / →` cycling handler — capture-phase listener that's mounted/unmounted with the selection state.

345 frontend tests (+7).

### Why 0.31.0

New IPC + new user-visible interaction surface (preset rows + Tab/→ semantics). Additive. Bumping the minor digit.

## [0.30.1] — 2026-05-23

### Changed — Automation→Finder folded into the Set-up-permissions flow

The v0.30.0 Ctrl+Shift+F feature introduced a third macOS TCC grant (Automation → Finder) — but only surfaced it as an in-popup amber banner when the user hit the hotkey and it failed. That left a gap: the consolidated permissions card in Settings only tracked Accessibility + Screen Recording, so a user setting up Inspector Rust for the first time wouldn't know the third grant existed until they happened to try Finder selection.

Now the card tracks **all three** grants:

- **New `PermRow`** — "Automation → Finder" with the same live-status indicator, deep-link "Open Settings" button, and 1 s poll-while-not-granted pattern as the other two rows.
- **"Set up permissions" chains all three** — clicking the button walks Accessibility → Screen Recording → Automation→Finder in order, auto-firing each next still-missing grant once the previous flips to granted.
- **Initial probe on Settings mount** — `getFinderAutomationStatus()` calls a no-op `tell application "Finder" to get selection` through `osascript`. macOS has no separate "not determined" state for AppleEvents TCC, so the first probe ever doubles as the prompt — that's the only way to fire it. The `NSAppleEventsUsageDescription` injected into Info.plist (v0.30.0) gives the prompt its explanation copy.
- **"Reset stale grants" + "Re-check now"** also extended — both now cover the AppleEvents bucket via `tccutil reset AppleEvents io.celox.inspector-rust`.

New IPCs: `get_finder_automation_status`, `open_finder_automation_settings`, `force_reset_finder_automation_grant`. Same shape as the existing `get_screen_recording_status` / `open_screen_recording_settings` / `force_reset_screen_recording_grant` trio.

### Why 0.30.1

UX polish on the v0.30.0 feature — no new feature surface, just folding the third permission into the existing setup flow so it's discoverable + recoverable from one place. Patch-level → `0.x.y`.

## [0.30.0] — 2026-05-23

### Added — `Ctrl+Shift+F` reads the Finder selection (macOS)

Press **`Ctrl+Shift+F`** anywhere on macOS → the popup opens with whichever files you have selected in Finder listed at the top, ready to act on. Currently shipping action:

- **Resize images** — with one or more images selected, type `rz 1200x800` and hit Enter. Each selected image is Lanczos3-downscaled and written next to its source as `<stem>-1200x800.<ext>` (PNG → PNG, JPEG → JPEG, etc. — format is preserved). The originals are untouched.
- **Open in default app** — hit Enter on a file row to launch it.

Mixed selections (some images, some non-images) work fine: `rz` only touches the image rows. Non-image rows are still listed and openable.

### Behind the scenes

- New module `core/rust-lib/src/finder_selection.rs` shells out to `osascript -e 'tell application "Finder" to get selection'` and parses the POSIX paths back. ~30 ms cold round-trip. The `-1743` errAEEventNotPermitted (TCC Automation denied) error is translated to a `finder.automation_denied` sentinel, mirroring the existing `ax.permission_denied` / `screen.permission_denied` pattern, so the frontend can show a tailored "open System Settings → Privacy → Automation → Inspector Rust → Finder" banner instead of a generic error.
- New `image_ops::resize_file_to_neighbor(src, w, h)` — opens the source file, Lanczos3-resizes, writes the result with the same format alongside the original.
- New IPCs: `get_finder_selection() -> Vec<FinderItem>`, `resize_file(path, w, h) -> String` (returns the output path), plus the `run_finder_selection_pipeline` worker for the hotkey path.
- New global shortcut `Ctrl+Shift+F` registered alongside the existing OCR / screenshot / eyedropper hotkeys.
- New `ListEntry` kind `"finder-file"`; rendered with the existing file icon + a "finder" chip in the row; PreviewPanel shows the path + size + a "type `rz 1200x800` to resize all selected images" hint for images.

### Permissions

To talk to Finder via AppleEvents, a Hardened-Runtime app needs three things in alignment:

1. **Entitlement** `com.apple.security.automation.apple-events` (added back to `entitlements.plist`; the historical comment that warned against it applied only to apps that didn't actually use AppleEvents — we do now).
2. **Info.plist key** `NSAppleEventsUsageDescription` (injected post-build by `scripts/install-macos.sh` via `plutil -replace`, since the Tauri 2 bundler has no first-class field for arbitrary Info.plist keys).
3. **User grant** in *System Settings → Privacy & Security → Automation → Inspector Rust → Finder*. macOS prompts on the first Ctrl+Shift+F press; the in-app banner reminds you where to find the toggle if you missed the prompt.

### Why 0.30.0

New feature surface (new hotkey, new IPC, new entitlement, new Info.plist key), additive. Existing flows are unchanged. Bumping the minor digit.

## [0.29.0] — 2026-05-23

### Added — `wakelock=1` keep-awake mouse-jiggle

Type **`wakelock=1`** (or `wakelock1`) into the search bar and the cursor starts jumping 1 px right and immediately back every 60 s in the background. Defeats:

- macOS screen-saver / display-sleep idle timers.
- Teams / Slack / Discord "away" detection (anything that watches for HID activity).
- App-level "idle" UX (auto-pause on streaming sites, etc.).

Disable with **`wakelock=0`** (or `wakelock0`). State is in-memory only — restarting the app clears it (intentional: you shouldn't accidentally leave a stranger's machine awake).

Three platforms:

- **macOS** — `CGEventCreateMouseEvent(kCGEventMouseMoved, …)` + `CGEventPost(kCGHIDEventTap, …)` via raw `#[link(name = "ApplicationServices")]` FFI. Reads cursor with `CGEventGetLocation`. Same Accessibility TCC grant the paste / expander pipelines already need.
- **Windows** — `GetCursorPos` + `SetCursorPos` from the bundled `windows` crate (`Win32_UI_WindowsAndMessaging`). No extra permission.
- **Linux X11** — `XQueryPointer` + `XWarpPointer` on the root window via raw `#[link(name = "X11")]` FFI; `Display` connection cached for the app lifetime. Wayland is a no-op (the protocol denies global cursor synth at the security layer — a future D-Bus `org.freedesktop.ScreenSaver` inhibit would be the proper path there).

Architecture: `core/rust-lib/src/wakelock.rs` owns a Tauri-managed `WakelockState` (`active: AtomicBool`, worker `JoinHandle`, fresh per-worker stop `Arc<AtomicBool>` to avoid resurrecting a still-sleeping previous worker on rapid off→on→off). Worker thread polls a 200 ms cancel-tick wait so toggling off lands within 200 ms instead of waiting up to a minute. Two synthetic moves spaced 30 ms apart (one to `(x+1, y)`, one back to `(x, y)`) — the OS sees two distinct HID events, the user sees nothing.

Frontend: two visible `COMMANDS` entries (`wakelock=1` / `wakelock=0`) + two `hidden: true` aliases (`wakelock1` / `wakelock0`) so the autocomplete stays tidy. IPC: `wakelock_set(enable)` / `wakelock_get()`.

### Why 0.29.0

New user-facing command + new Rust module + new platform FFI surface (mouse synth on all three desktop OSes). Additive — no behaviour change for anyone who doesn't type the command. Bumping the minor digit fits.

## [0.28.9] — 2026-05-23

### Added — Native cursor queries on Windows + Linux X11

The screenshot preview's cursor-follow polling (every 200 ms it asks the backend to re-position itself if the cursor crossed to a different monitor) was macOS-only. The non-macOS path returned `None`, so the preview anchored to the primary monitor and never followed the cursor across screens. Filled in:

- **Windows** — `win_cursor::position_in_pixels` calls `GetCursorPos` (from the already-bundled `windows` crate, feature `Win32_UI_WindowsAndMessaging`). Result is physical pixels in the virtual-screen coord system, same units as Tauri's `Monitor::position` — direct bounds-check, no scale conversion.
- **Linux X11** — `x11_cursor::position_in_pixels` calls `XQueryPointer` on the root window via raw FFI (`#[link(name = "X11")]`). The `Display` connection is opened once via `OnceLock<Mutex<Option<DisplayPtr>>>` and reused for the app lifetime (opening one per 200 ms poll would burn server-side state).
- **Linux Wayland** — deliberately denied at the protocol level. `is_wayland()` (checks `WAYLAND_DISPLAY` + `XDG_SESSION_TYPE`) short-circuits to `None`, falling back to the primary monitor.

Same picker function (`pick_cursor_monitor_globally`) — now per-OS branch with each native API filling in the same `Option<Monitor>` contract.

### Why 0.28.9

Feature parity: cursor-follow now works on all three desktop OSes (modulo Wayland, where it's an OS-level restriction). Backwards-compatible. Patch-level.

## [0.28.8] — 2026-05-23

### Changed — Dock-aware preview position + no auto-hide + X-close button

Two refinements on the screenshot preview:

1. **Dock-aware bottom margin** — the v0.28.7 fixed 110 px bottom margin cleared the Dock but wasted space on monitors *without* a Dock (preview sat absurdly high). Now the bottom margin is computed dynamically from `NSScreen.visibleFrame`: the Dock height for whichever screen the cursor is on (0 if no Dock there) plus a 24 px gap. Preview sits just above the Dock on the Dock screen, and 24 px from the edge on every other screen. Works regardless of Dock size (default / Magnification: Large).

2. **No more auto-hide; X to close** — the 6 s auto-hide timer (which silently triggered Discard) is gone. The preview now stays put until you explicitly act on it. A new top-right **X** button closes the window (cleans up the temp file like Discard; the screenshot is already on the clipboard from the immediate-write step in v0.28.2, so closing is non-destructive).

Implementation: `cursor_screen_bottom_inset_pts()` in the new `ns_screen` sub-module uses `objc2` to call `[NSScreen screens]` + `[screen visibleFrame]` for whichever screen contains the global cursor (queried via `NSEvent.mouseLocation` in Cocoa coords).

### Why 0.28.8

Two UX refinements on the preview — backwards-compatible. Patch-level → `0.x.y`.

## [0.28.7] — 2026-05-23

### Fixed — Screenshot preview clears the Dock + follows cursor live

Two long-standing annoyances on the floating screenshot preview window:

1. **Dock occlusion.** The preview's 24 px bottom margin wasn't enough to clear the macOS Dock (default ~78 px, "Magnification: Large" up to ~128 px). Bumped the bottom margin to **110 px** so the preview sits cleanly above the Dock at any standard size. Side margin stays at 24 px.

2. **Cursor follow only on click.** The 200 ms reposition polling used `WebviewWindow::cursor_position()`, which is a Tauri/tao wrapper that returns coordinates from the *last mouse event delivered to the window* — so polling from an inactive preview window kept reporting a stale position until the user actually clicked on a different monitor. Replaced with **raw FFI `CGEventGetLocation`** on a freshly-synthesised event from the null source — returns the **global** cursor position in real time, exactly what we need. The preview now jumps to the new monitor the moment the cursor crosses the boundary.

The bounds check is done in POINTS (Carbon coords from `CGEventGetLocation`) against each monitor's physical-pixel bounds divided by its scale factor — handles mixed-DPI multi-monitor setups correctly.

Both changes are macOS-specific; the non-macOS code path falls back to `primary_monitor()`.

### Why 0.28.7

Two UX fixes on an existing feature — backwards-compatible. Patch-level → `0.x.y`.

## [0.28.6] — 2026-05-23

### Fixed — `freeze` callback now uses **raw FFI** (was: core-graphics wrapper)

The v0.28.5 callback used `core-graphics 0.24`'s `CGEventTap::new` closure API and returned `None` to drop events. Diagnostic logs proved the callback fired with `lock_active=true` on every key press — yet the events still reached focused apps. Best hypothesis: the core-graphics wrapper's `Option<CGEvent>` → C-ABI return path silently mis-translates `None` on macOS Sonoma (possibly due to having both 0.24 and 0.25 of the crate in the dep tree).

This release drops the wrapper entirely and uses **raw FFI**: `#[link(name = "ApplicationServices")]` for `CGEventTapCreate` / `CGEventTapEnable` / `CGEventGetIntegerValueField`, `#[link(name = "CoreFoundation")]` for `CFMachPortCreateRunLoopSource` / `CFRunLoopGetMain` / `CFRunLoopAddSource`. The callback is a plain `extern "C" fn` returning `CGEventRef` — `event` for pass-through, `std::ptr::null_mut()` for drop. Same C-ABI semantics as `macos-lock.py` (which works via PyObjC).

Tap installed on the main thread's run loop (where Tauri's NSApp is already spinning). Diagnostic log line gained `(raw FFI)` suffix so the install path is identifiable.

`core-graphics` + `core-foundation` dependencies dropped from `core/rust-lib/Cargo.toml` (transitive pulls from Tauri remain in the lock file).

### Why 0.28.6

Continuing to chase down the freeze regression — backwards-compatible. Patch-level → `0.x.y`.

## [0.28.5] — 2026-05-23

### Fixed — `freeze` event tap installed on the **main** run loop now

v0.28.3 / v0.28.4 ran the CGEventTap on its own worker thread with `CFRunLoopRun`. Compiled cleanly, returned success — but on macOS Sonoma+ never actually intercepted anything. Apple's docs don't promise that pattern works, and evidence (the user) said it didn't.

This release installs the Mach-port source on **the main thread's run loop** instead — the one Tauri's `NSApp.run` is already spinning. This is what the `macOS-lock` Python script does (it blocks main with `CFRunLoopRun`) and what every real Cocoa-app event-tap example does. The tap object is `std::mem::forget`-ed so it outlives the IPC handler that installed it (Drop would otherwise tear down the Mach port).

Plus first-eight-callback `tracing::info!` lines — launch the binary from a terminal (`/Applications/InspectorRust.app/Contents/MacOS/inspector-rust`) and you'll see whether the tap is receiving events.

### Why 0.28.5

Bug fix on top of v0.28.4 — backwards-compatible. Patch-level → `0.x.y`.

## [0.28.4] — 2026-05-23

### Fixed — `freeze` errors now surface to the user (silent-fail diagnosis)

v0.28.3 swallowed `CGEventTap::new` failures inside the background tap thread — if the tap couldn't be created (most commonly because Accessibility for the just-installed binary wasn't actually granted yet), the IPC returned Ok and the user saw "lock activated" but nothing actually blocked.

`start_input_lock` now uses a `mpsc::channel` handshake with the tap thread: it waits up to 2 s for the thread to report whether `CGEventTap::new` succeeded. On failure, the IPC returns the actual error string (mentions Accessibility) instead of pretending success. On 2 s timeout it surfaces a "stuck waiting on Accessibility prompt" hint. Extra `tracing::info!` lines around tap install / run loop entry-exit for log-side debugging.

If `freeze` still doesn't block input on your machine, the toast will now name the actual reason.

### Why 0.28.4

Diagnostic hardening of the v0.28.3 freeze implementation — backwards-compatible. Patch-level → `0.x.y`.

## [0.28.3] — 2026-05-23

### Fixed — `freeze` actually works now (native CGEventTap on macOS)

The v0.28.0 implementation used `rdev::grab` with the `unstable_grab` feature; that combination crashed Inspector Rust on macOS (v0.28.2 disabled it with a clear error). This release replaces it with a **native `CGEventTap`** via the `core-graphics` + `core-foundation` crates — the same Quartz Event Services API the original `pepperonas/macOS-lock` Python script uses through PyObjC.

- Tap installed at HID-session level + `HeadInsertEventTap` placement, so it sees every keyboard / mouse / trackpad event before any other process — exactly what's needed to swallow them.
- Runs on a dedicated `input-lock-tap` thread with its own `CFRunLoopRun`. Toggle behaviour via `LOCK_ACTIVE` atomic flag so subsequent lock cycles don't pay the tap-creation cost.
- Chord matching unchanged — press `i + r` (default) to unlock; configurable in Settings → Input Lock.
- Requires Accessibility (the existing grant covers it). If missing, the tap creation fails and `start_input_lock` returns an error without crashing.
- **Windows / Linux** still return "not implemented yet" — the Settings UI + trigger stay platform-agnostic; a native port (Windows `WH_KEYBOARD_LL`, Linux X11) is the next step.
- `rdev` dep dropped entirely.

Safety hatch: `⌥⌘Esc` (Force Quit) is processed by macOS WindowServer above any user-level event tap and cannot be intercepted — you can always recover even if you forget the chord.

### Fixed — Screenshot preview now actually follows the cursor between monitors

The v0.28.2 Rust background thread that called `set_position` from a `std::thread` was unreliable on macOS (Tauri's main-thread dispatch from a bare worker thread is flaky). Replaced with **frontend-driven polling**: the preview React component calls a new `reposition_preview_to_cursor` IPC every 200 ms, and Tauri's IPC layer marshals the `set_position` onto the main thread cleanly. Behaviour identical from the user's POV — the preview only "jumps" on monitor changes, not on every pixel of mouse motion — just actually working now.

### Why 0.28.3

Two real-feature-completes (freeze works, cursor-follow works) — backwards-compatible. Patch-level → `0.x.y`.

## [0.28.2] — 2026-05-23

### Fixed (critical) — `freeze` (input lock) was crashing the app

Typing `freeze` + Enter terminated Inspector Rust on macOS. Root cause: the v0.28.0 implementation spawned a worker thread that called `rdev::grab(...)` with the crate's `unstable_grab` feature — that combination triggers a process-level abort in the CGEventTap setup we couldn't isolate quickly.

`input_lock::start_input_lock` now returns an error immediately (with a clear message) instead of spawning the grab thread. The settings UI + the `freeze` trigger + the chord validation all stay in place so the planned replacement (native CGEventTap via `objc2`, parallel to how OCR uses Vision) just drops in.

If you typed `freeze` before and your app died — sorry. v0.28.2 is now safe; the worst that can happen is a clear error toast.

### Changed — Screenshot preview follows the cursor between monitors

The CleanShot-X-style preview spawned on the cursor monitor at capture time but stayed there if you dragged the mouse to another display. Now a 200 ms-ticking follower thread re-positions the window whenever the cursor crosses to a different monitor. Within a single monitor the target stays fixed (we anchor to the same bottom-left), so it only "jumps" on monitor changes, not on every pixel of mouse motion.

### Changed — Screenshots land on the clipboard immediately

Before, the captured PNG only hit the clipboard when you clicked **Save**. Now it lands on the clipboard the instant the capture completes — paste it anywhere right away. **Discard** still cancels the on-disk file + history entry, but leaves the clipboard alone (you may already have pasted it elsewhere; nulling it from under you would be surprising). **Save** still writes the file + history (and re-writes the clipboard idempotently in case you copied something else in between).

### Why 0.28.2

Critical crash fix + two UX refinements. Patch-level → `0.x.y`.

## [0.28.1] — 2026-05-23

### Added — "Plain text" string-transform (`Cmd/Ctrl+^`)

A new 12th transform on the TransformBar: **Plain text** — strips HTML / RTF markup, decodes named + numeric entities (`&amp;`, `&nbsp;`, `&#39;`, …), and commits the bare text as a new history entry + clipboard write. Use case: you copied a styled paragraph from a webpage / Notion / Slack and want the *text*, no formatting.

Bound to **`Cmd/Ctrl+^`** (Mac users on German ISO press a single bare `^` key with Cmd; US/intl users get the same chord as `Cmd+Shift+6` since `^` requires Shift on those layouts). The handler accepts either Shift state for `^` specifically — digit shortcuts (1–9) still reject Shift to leave `Shift+digit` (`!@#$…`) free.

Implementation uses the platform `DOMParser` for correctness — handles malformed HTML, nested tags, and the full entity set without us reimplementing an HTML spec. A regex-based fallback covers test environments without a DOM.

### Why 0.28.1

UX extension on an existing surface, backwards-compatible. Patch-level → `0.x.y`.

## [0.28.0] — 2026-05-23

### Added — Input lock (`freeze` command, macOS-lock-style)

Inspired by `pepperonas/macOS-lock`. Type **`freeze`** in the popup search bar → all keyboard, mouse and trackpad input is blocked until you press the configured **unlock chord**. The default chord is **`i + r`** (hold `i`, press `r`); configurable in **Settings → Input Lock** via a "Capture chord" widget that listens for keys held simultaneously.

Cross-platform via the `rdev` crate:

- **macOS** — `CGEventTap`. Uses the existing Accessibility grant.
- **Windows** — `WH_KEYBOARD_LL` + `WH_MOUSE_LL` low-level hooks. No extra permission.
- **Linux X11** — `XGrabKeyboard` + `XGrabPointer`. **Wayland is NOT supported** (rdev limitation); `start_input_lock` returns a clear error there.

**Safety hatches that always work** — OS-level system shortcuts cannot be intercepted by user-level event taps, so you can never truly lock yourself out of the machine:

- macOS: `⌥⌘Esc` → Force Quit Applications.
- Windows: `Ctrl+Alt+Del`.
- Linux: `Ctrl+Alt+F2` (switch VT).

### Implementation

- New module `core/rust-lib/src/input_lock.rs` with the persistent grab thread (spawned once at first lock activation, lives for the rest of the app — `rdev::grab` has no clean stop API; subsequent locks just flip an atomic flag), the `Key` parser (`key_from_str("i")` → `rdev::Key::KeyI`), and the chord-match callback. 4 unit tests.
- `start_input_lock` validates the chord and rejects empty / unparseable ones + Wayland sessions up front.
- Settings key `input_lock.unlock_keys` (JSON array). New IPCs `get_input_lock_chord` / `set_input_lock_chord` / `start_input_lock`.
- `lib/commands.ts::COMMANDS` gains the `freeze` entry; `App.tsx` dispatches it to `startInputLock()`.
- `SettingsPanel.tsx` gains a new **Input Lock** section with a chord-capture widget that listens for keydowns + commits on first keyup. Esc cancels.
- Workspace dep `rdev = "0.5"` with the `unstable_grab` feature.

### Why 0.28.0

A whole new system-level capability — backwards-compatible, no breaking changes. Feature-level → `0.x.0`.

## [0.27.0] — 2026-05-23

### Added — CleanShot-X-style floating screenshot preview

After `Ctrl+Shift+S` (or the tray "Screenshot Region" entry), a small frameless preview window now appears in the **bottom-left corner of the monitor your cursor is on** — exactly like CleanShot X. Three actions on the preview:

- **Save** — moves the PNG to `~/Downloads`, writes it to the system clipboard, adds a history entry.
- **Discard** — deletes the temp file. No clipboard, no Downloads, no history.
- **Edit** — moves to `~/Downloads` and hands the file to the system default image viewer (Preview.app on macOS, the default `.png` handler on Windows / Linux).

The preview **auto-hides after 6 s of no interaction** (counts as Discard, so a forgotten capture doesn't leave temp files around). Hovering the preview cancels the timer.

**Behaviour change**: until you click one of the three actions, the screenshot is **not** copied to the clipboard, **not** written to Downloads, and **not** added to history (the old v0.26.3 default did all three automatically). So Discard is now a true discard.

Multi-display aware via the existing `pick_cursor_monitor` machinery: the preview always pops on the screen the user just captured on, not a random fixed display.

### Implementation

- New module `core/rust-lib/src/screenshot_preview.rs` with `PendingScreenshot` Tauri state + `show_preview` window-builder + the three action IPCs (`screenshot_preview_save` / `_discard` / `_edit`).
- The capture pipeline writes the PNG to `~/Library/Caches/InspectorRust/screenshot-pending-<ts>.png` (or per-OS cache dir), stashes the path in `PendingScreenshot`, then builds (or reuses) a frameless transparent `screenshot-preview` Tauri window positioned at the cursor monitor's bottom-left with a 24 px margin.
- `main.tsx` routes by `getCurrentWebviewWindow().label` — the preview window mounts only the new `<ScreenshotPreview>` React component, not the full clipboard browser, so it's lightweight.
- `<ScreenshotPreview>` loads the PNG via `convertFileSrc(path)` (Tauri asset protocol — newly enabled in all three shells, scoped to the cache dir for safety) and renders the thumbnail + three action buttons + the auto-hide timer.
- Workspace `tauri` features gained `macos-private-api` (transparent windows) and `protocol-asset` (the `convertFileSrc` path); all three per-OS `tauri.conf.json` got matching `macOSPrivateApi: true` and `assetProtocol.scope` entries; capabilities extended to include the `screenshot-preview` window label.

### Why 0.27.0

Whole new interactive surface for an existing action — backwards-compatible (no IPC removed, no command renamed). Feature-level → `0.x.0`.

## [0.26.4] — 2026-05-23

### Added — String-transform bar on HTML + RTF entries

The transform bar (`Cmd/Ctrl+1…9` → remove vowels / UPPER / lower / Title / camel / snake / kebab / Base64 / URL-encode, plus click-only Base64/URL decode) now shows on **HTML** and **RTF** clipboard entries too, not just plain text. It operates on the entry's `content_text` (the plain-text representation), so the existing transforms apply directly.

This also covers a subtle dedup case: when the OCR-recognised text matches the SHA-256 hash of an existing HTML entry (e.g. the same text was previously copied from a webpage), the database upserts the existing HTML row rather than inserting a new Text row — without this fix the transform bar would have been hidden on that "OCR" result.

Plain-text and OCR-result entries (`content_type = Text`) already showed the bar; this extends the coverage so any text-bearing clip — text, OCR, HTML, RTF — has the same toolbox.

### Why 0.26.4

UX coverage extension on an existing feature — backwards-compatible. Patch-level → `0.x.y`.

## [0.26.3] — 2026-05-23

### Changed — OCR no longer saves the source PNG to history by default

The OCR pipeline used to upsert **two** history entries on every run — the source screenshot AND the recognised text — which doubled-up the history list with images you can't usefully paste back into a text field. The default is now **only the text**; the source PNG is captured for the recognition step and then discarded.

Settings → **Capture → "Keep OCR source image in history"** toggles the old behaviour back on for users who want to re-OCR or keep the source visible. Defaults to `false`. Persisted under the settings key `ocr.save_source_image`.

The system clipboard still receives only the recognised text (unchanged from before).

### Fixed — `Shift+↑` / `Shift+↓` system volume change is now instant

The volume shortcut spawned `osascript` **twice** per press (read current, then set new), ~150 ms each, so a single press took ~300 ms before the system moved — and a rapid Shift+↓ chord stacked latencies.

`adjust_system_volume` now:

- **Combines read + clamp + set into one `osascript` invocation** (multiple `-e` flags, atomic AppleScript). Saves ~50 % of the per-call latency.
- **Spawns the script on a worker thread** so the IPC resolves immediately — the next Shift+↑ / Shift+↓ press isn't queued behind the previous one. macOS plays its own native volume-change feedback, so the caller doesn't need to wait for the result.

Net result: pressing Shift+↑ feels native instead of laggy.

### Why 0.26.3

UX default flip + performance fix + new toggle — backwards-compatible (the old OCR behaviour is opt-in). Patch-level → `0.x.y`.

## [0.26.2] — 2026-05-23

### Fixed — HTML clipboard preview no longer clashes with the app theme

The HTML preview rendered the clipboard's HTML in a sandboxed iframe with a hardcoded white background, and the pasted HTML carried the source page's own inline `style="…"` attributes — so copying from any styled webpage produced a glaring white box on top of Inspector Rust's dark UI, often with the page's own colours leaking through (black-on-black blocks, neon highlights, etc.).

The iframe now:

- has its container `bg-` set to the app's `--color-surface` instead of hardcoded `bg-white`,
- ships a base `<style>` in its `srcDoc` that pulls live theme colours from the parent's CSS custom properties (`--color-fg` / `--color-surface` / `--color-accent` / …) and applies them with `!important` to `body, body *`, so pasted-in inline colours don't fight the theme,
- declares `color-scheme: dark` so browser-default scrollbars / form widgets match,
- gives `<a>`, `<code>`/`<pre>`, `<blockquote>`, `<table>` and `<img>` sensible theme-aware defaults.

Only colour and background are overridden — layout (margins, padding, sizing, borders' radius) survives, so the preview keeps the source's structure while reading like the rest of the app.

### Why 0.26.2

Visual polish for the HTML preview — no new feature, no breaking change. Patch-level → `0.x.y`.

## [0.26.1] — 2026-05-23

### Changed — `opener` easter egg: ← / → cycle through openers

Walking through the top-100 list via extra keystrokes (the seed-hash re-roll) was awkward. The opener row now reacts to **`←`** and **`→`** to step to the previous / next opener while the opener row is the selected entry:

- First activation seeds the index deterministically via `pickOpenerIndex(query)` — re-typing `opener` lands on the same starting line, so the easter egg feels predictable.
- The current pick lives in component state, so cycling state is preserved across additional keystrokes (the trigger is `^opener\b`, so `opener foo bar` still keeps your cycled pick).
- The arrow handler only attaches while `combined[selected].kind === "opener"`, so once you arrow Down to a clipboard row, ← / → fall through to the search-bar input's normal cursor-movement.
- HUD copy updated: "type any key to re-roll" → "← / → cycles to the previous / next opener" (HistoryItem chip tooltip + PreviewPanel hint).

`lib/openers.ts` gains the `pickOpenerIndex(seed)` helper (kept `pickOpener` as a thin wrapper). +3 unit tests pinning the new helper. Frontend total: **330**.

### Why 0.26.1

UX refinement of the v0.26.0 easter egg — no new feature surface, backwards-compatible. Patch-level → `0.x.y`.

## [0.26.0] — 2026-05-23

### Added — `opener` hidden German pickup-line easter egg

A third hidden trigger, alongside `getshaky` (Pong) and `rockthebox`/`rockthabox` (Snake). Typing **`opener`** in the popup search bar surfaces a random German pickup-line at the top of the list. Press Enter to paste it into the focused app.

- **Curated source** — 100 openers exported from the maintainer's own pickup-line database, ranked by their personal ratings + favourites (DESC), tie-broken on the global `avg_rating`. Embedded as `core/frontend/src/lib/openers-data.ts` (no live DB call at runtime).
- **Re-roll on every keystroke** — the picker is a pure FNV-1a-style hash of the full query string. Identical query → identical pick (React render loop is stable, no flicker), and each extra keystroke (`opener `, `opener a`, `opener xy`, …) re-seeds → new pick.
- **Trigger** — `^opener\b` (case-insensitive, whitespace-tolerant): matches `opener`, `Opener`, `opener foo`, but NOT `openers` / `bopener`. Deliberately **not** in the `COMMANDS` catalogue → never appears in autocomplete; you have to know the word.
- **Integration** — new `kind: "opener"` in the `ListEntry` union; `HistoryItem` renders it with a `Sparkles` icon + an italic line; `PreviewPanel` shows the full text with a "type any key to re-roll" hint. Enter triggers `pasteText(opener)`.
- **Coverage** — 18 new tests (10 openers + 8 trigger), 327 frontend tests total.

### Why 0.26.0

A whole new interactive surface — backwards-compatible, no breaking changes. Feature-level → `0.x.0`.

## [0.25.2] — 2026-05-23

### Fixed — Direct-hotkey snippets now delete the typed abbreviation

If you typed an abbreviation (e.g. `aiplan`) and pressed the direct hotkey for that snippet, the body was *appended* — you got `aiplan<body>` instead of `<body>`. `expander::paste_snippet_body` now synthesizes `len(abbreviation)` Backspaces before pasting the body, so typed-then-trigger replaces the abbreviation cleanly (character count, not byte length, so multibyte abbreviations like umlauts work).

Trade-off, documented honestly: this is **blind** — the slot still doesn't read the field (otherwise it'd lose the "works in terminals" guarantee). Pressing the hotkey **without** first typing the abbreviation deletes N characters before the cursor. The normal flow is type-then-trigger, so this matches user expectation in the common case.

### Fixed — `Ctrl+Shift+S` now saves the screenshot on a single press

Before, the shortcut needed an awkward *double-tap within 1.5 s* to actually save a PNG to disk — a single press only wrote the image to the clipboard, and the only way to discover the "save" behaviour was to read the source. Now **one press** of `Ctrl+Shift+S`:

- writes the PNG to the system clipboard (as before),
- **auto-saves** to `~/Downloads/inspector-rust-screenshot-<timestamp>.png`,
- emits the existing `screenshot-saved` event so the frontend toast confirms the file path,
- and persists the history entry.

The double-tap mechanism is removed entirely (along with the `SCREENSHOT_SAVE_FILE` / `SCREENSHOT_LAST_MS` atomics and the Windows in-marquee `S`-key save-mode toggle); the only remaining state is `SCREENSHOT_IN_PROGRESS`, which still debounces a second press while the picker is open.

A file-write failure is non-fatal — clipboard and history still succeed, so the user never loses a capture.

### Added — Frontend tests for the IPC contract + fuzzy-search hook

- **`lib/ipc.test.ts`** (25 tests) — pins the IPC wrapper contract: every wrapper in `ipc.ts` calls `invoke("<rust_command_name>", {…})`, and the two halves are wired only by an exact string + the snake_case argument keys Tauri's auto-conversion expects. A typo on either side silently breaks the call. These tests mock `@tauri-apps/api/core` and assert command name, argument shape, default values, return-value pass-through, and error propagation across the seven IPC namespaces (history, snippets, notes, settings, expander, permissions, lifecycle).
- **`hooks/useFuzzySearch.test.ts`** (8 tests) — empty / whitespace queries return the entry list unchanged, substring + fuzzy matches surface the right rows, the no-match case returns `[]`, the `useMemo` cache holds across re-renders with identical inputs, recomputes when the query changes, and an empty entry list doesn't crash.

Total frontend test count: **309** (was 276); Rust workspace: **227** (was 216 in v0.25.1).

### Why 0.25.2

Pure test additions, no behaviour changes. Patch-level → `0.x.y`.

## [0.25.1] — 2026-05-23

### Fixed — "Set up permissions" now resolves the stale-TCC-entry case

The most common stuck state — *"the System-Settings switch is on, but Inspector Rust still asks for permission"* — wasn't handled by the v0.24.2 "Set up permissions" button, which only opened the System Settings pane. That case is a stale TCC entry: the stored code-requirement is from a previous binary (e.g. the pre-v0.23.2 ad-hoc signature) and doesn't match the current cert-signed binary, so `AXIsProcessTrusted` returns false even though the switch looks on.

The button now **always resets the TCC entry first** via `tccutil reset` (no admin password required) and re-fires the macOS permission prompt. Click *Allow → Open System Settings*, flip the switch once, and this time it sticks against the *current* signature. The same flow handles fresh installs (the reset is a no-op there). The card explainer is updated to say so.

### Added — Release artifacts for every supported OS/arch

`.github/workflows/release.yml` now ships a full set of bundles:

- **Windows x86_64** — `.exe` + `.msi` (unchanged).
- **Linux x86_64** — `.deb` **and `.AppImage`** (the bundle target list in `linux/src-tauri/tauri.conf.json` gains `appimage`; the workflow installs `libfuse2` and uploads the AppImage).
- **macOS Apple Silicon AND Intel** — matrix job (`macos-14` aarch64, `macos-13` x86_64). Each runner builds natively for its own arch (no cross-compile snags with the arch-specific `ort`/ONNX prebuilt binaries) and uploads the corresponding `InspectorRust_<ver>_<arch>.dmg`.

### Added — Unit tests for the new Linux CLI dispatcher

`core/rust-lib/src/cli_dispatch.rs::parse_args` (which routes `inspector-rust --toggle-popup` / `--ocr` / `--screenshot` / `--pick-color` to the running instance under GNOME/Wayland) gains 11 unit tests covering every alias, the help flag, unknown flags, multi-flag tie-breaking, and prefix-overlap guards.

### Why 0.25.1

A fix for a long-tail permission UX bug + release-workflow expansion + new test coverage. No breaking changes. Patch-level → `0.x.y`.

## [0.25.0] — 2026-05-23

### Added — Linux (Ubuntu / Debian) support

Inspector Rust now runs natively on Linux, merged from the community Linux port (PR #4). A new `linux/` bundle shell joins `win/` and `macos/` — the same thin 2-line `main.rs` calling `inspector_rust_core::run(...)`; all logic stays shared in `core/`.

- **Build** — `pnpm dev:linux` / `pnpm build:linux` → a `.deb` + AppImage. `scripts/install-linux.sh` provisions the apt deps, Node and Rust toolchain. Full prerequisites + a per-feature support matrix in [`linux/README.md`](./linux/README.md).
- **Region capture** (OCR + screenshot) — Wayland uses `grim` + `slurp`; X11 uses `scrot -s`. A missing tool produces a descriptive error naming the `apt` package.
- **OCR** — the `tesseract` CLI (`apt install tesseract-ocr` + language packs, e.g. `tesseract-ocr-eng` / `-deu`). Offline, no extra Rust dependencies.
- **GNOME / Wayland shortcuts** — Tauri's global shortcuts often don't receive key events under Wayland. The new `cli_dispatch` module exposes CLI flags (`--toggle-popup`, `--ocr`, `--screenshot`, `--pick-color`) routed to the running instance via `tauri-plugin-single-instance`; the Linux-only `desktop_shortcuts` module auto-registers GNOME/Cinnamon `gsettings` custom keybindings on first start.
- **Non-fatal shortcut registration** — a global-shortcut registration failure now logs a warning instead of aborting startup; the tray menu and CLI flags remain usable.
- System commands (kill / reboot / shutdown / lock) and the encryption keyring gained Linux backends. Data path on Linux: `~/.local/share/InspectorRust/history.db`.
- **Not yet on Linux** — the in-app eyedropper and the in-place AX text expander; the clipboard-paste expander fallback is used instead.
- A `.github/workflows/release.yml` job and the `inspector-rust.code-workspace` file round out the port.

### Why 0.25.0

A whole new supported operating system — backwards-compatible, no breaking changes. Feature-level → `0.x.0`.

## [0.24.2] — 2026-05-23

### Changed — consolidated macOS permissions card with one-click guided setup

The two separate amber permission banners (Accessibility, Screen Recording) are replaced by a single **macOS permissions** card with a **Set up permissions** button.

- **One-click chained setup** — clicking *Set up permissions* opens the first still-missing System Settings pane; the moment that grant flips on (the panel polls live), the card automatically opens the *next* missing pane. So one click walks you through both grants.
- Each permission has a live status row — an amber ring while missing, a green check + "Enabled" once granted — plus its own *Open* button.
- Troubleshooting (reset stale grants, re-check, quit) is tucked into one collapsible section instead of being duplicated across two banners.

**Note on automation:** there is no "grant everything with one password" — macOS deliberately does not let any app grant Accessibility or Screen Recording; the toggle must come from the user in System Settings, password or not. The button removes every other piece of friction (finding the panes, the right order, the stale-grant dance) but the final switch is, by Apple's design, yours to flip. Combined with the v0.23.2 stable-signing fix, you only ever do this once.

### Why 0.24.2

A UX rework of existing permission handling — no new IPC, no new capability, backwards-compatible. Patch-level → `0.x.y`.

## [0.24.1] — 2026-05-23

### Added — `rockthabox` wrap-around Snake variant

The `rockthebox` easter egg now has two modes, picked by the trigger spelling:

- **`rockthebox`** — *walls* mode (classic): hitting a wall ends the game.
- **`rockthabox`** — *wrap* mode: the snake reappears on the opposite edge instead of dying. Only a self-collision ends a wrap-mode game.

`lib/snake.ts::step` gained an optional `wrap` parameter (modulo the head back into the field instead of returning `dead`). `commands.ts` replaces `isRockTheBoxTrigger` with `rockTheBoxMode`, returning `"classic" | "wrap" | null`. The Snake HUD shows a `walls` / `wrap` mode chip. Pure-logic coverage extended (`snake.test.ts`).

### Why 0.24.1

A gameplay variant of the v0.24.0 easter egg — no new surface, backwards-compatible. Patch-level → `0.x.y`.

## [0.24.0] — 2026-05-23

### Added — `rockthebox` hidden Snake easter egg

A second hidden game, alongside `getshaky` (Pong). Typing **`rockthebox`** (or the variant **`rockthabox`**) into the popup search bar full-screen-takes-over the app shell with a game of Snake.

- **Gameplay** — steer with the arrow keys or **WASD**, eat the glowing food to grow, a wall or your own tail ends the run. The tick speed ramps up as your score climbs (capped so it stays playable). Score + a session-best are shown in the HUD; `Space` rematches, `Esc` quits.
- **Intro animation** — a ~1.9 s "box-assembling" flourish: the whole overlay rocks gently side-to-side while a glowing outline draws itself clockwise around the box, the grid dots sweep in on a diagonal wave, the snake's segments pop into place one by one (head first, with a back-ease bounce), and the food drops in with an expanding ring. The "ROCK THE BOX" title drops in with the letters spaced wide and snaps them tight.
- **Frame-rate independent** — the game advances on a fixed-timestep wall-clock accumulator, so it runs at the same real speed on 60/120/144 Hz displays (same lesson as the v0.23.1 Pong fix).
- Pure, unit-tested game maths in the new `core/frontend/src/lib/snake.ts` (`step`, `spawnFood`, `tickInterval`, collision rules — 24 tests); the stateful `<canvas>` loop is `components/SnakeGame.tsx`. Like `getshaky`, the trigger is **deliberately not** in the `COMMANDS` catalogue — it never surfaces in autocomplete; you have to know the word.
- Entirely client-side: no backend, no IPC, no new Rust module.

### Why 0.24.0

A whole new interactive surface (a second game mode), backwards-compatible. Feature-level → `0.x.0`.

## [0.23.2] — 2026-05-22

### Fixed — macOS permissions no longer need re-granting on every rebuild

`scripts/install-macos.sh` now signs every build with a **stable self-signed code-signing certificate** instead of leaving it ad-hoc-signed.

- **Root cause** — macOS TCC keys an Accessibility / Screen Recording grant to the app's code signature. An ad-hoc signature is keyed to the `cdhash` (binary hash), which changes on every rebuild → the grant was lost on every new version.
- **Fix** — the script creates (once, fully non-interactively) a self-signed certificate in a dedicated keychain `~/Library/Keychains/inspector-rust-signing.keychain-db` and signs with it. With a real certificate, TCC keys the grant to the app's *Designated Requirement* (`identifier "io.celox.inspector-rust" and certificate leaf = H"…"`) — which is **cdhash-free** and stable across rebuilds. Grant Accessibility + Screen Recording **once**; it now survives every future build.
- **One-time re-grant** — the first install after this change needs a single re-grant (the stale ad-hoc TCC entry won't match the new signature). The in-app Settings panel auto-detects the grant and offers the one-click relaunch as before.
- No admin password and no GUI prompt: the signing keychain has a hard-coded local password (it holds only a worthless self-signed key). If certificate creation fails for any reason, the script falls back to ad-hoc signing — it never hard-fails.
- The Settings panel's "Why does this keep happening on rebuild?" explainer is updated to reflect the new stable-signing behaviour.

### Why 0.23.2

Build-tooling fix for a long-standing macOS annoyance plus a docs-copy update — no runtime code change, no new IPC, backwards-compatible. Patch-level → `0.x.y`.

## [0.23.1] — 2026-05-22

### Fixed — `getshaky` Pong: frame-rate, serve delay, Shift boost, collision

Four fixes to the hidden Pong easter egg, all client-side (`lib/pong.ts` + `components/PongGame.tsx`):

- **Frame-rate independence** — the game ran "deutlich schneller" on a 144 Hz Windows display than on a 60 Hz MacBook because every frame advanced by a fixed step. The loop now scales all movement by `frameScale(dt)` — the wall-clock time since the previous frame, normalised to a 60 fps baseline — so the ball, both paddles and the Shift boost run at the same real-world speed on 60/120/144 Hz screens. A long stall (backgrounded tab) is clamped to 2.5× so the ball can't teleport.
- **1 s serve delay** — after a point the ball is parked at centre and the next serve fires `SERVE_DELAY_MS` (1000 ms) later, giving the player a beat to reposition.
- **Shift speeds up the paddle** — holding Shift while driving the paddle with the keys multiplies its travel speed by `SHIFT_SPEED_MULTIPLIER` (2×).
- **Swept paddle collision** — the per-frame point test is replaced by `paddleHit()`, a crossing test on the ball's leading edge: it registers a hit whenever the edge crossed the paddle face this frame, so a fast ball can no longer tunnel clean through a thin paddle.

New pure helpers `frameScale` / `paddleHit` + constants `REFERENCE_FRAME_MS` / `SHIFT_SPEED_MULTIPLIER` / `SERVE_DELAY_MS`, all vitest-covered (38 `pong.test.ts` tests).

### Why 0.23.1

Bug fixes to an existing feature, no new IPC, backwards-compatible. Patch-level → `0.x.y`.

## [0.23.0] — 2026-05-22

### Added — string-manipulation transforms on text entries

Select a **text** entry in the History list and the preview pane now shows a **Transform** toolbar — 11 string operations, each producing a new History entry + clipboard write (the original entry is untouched).

- **Transforms**: remove vowels, UPPERCASE, lowercase, Title Case, camelCase, snake_case, kebab-case, Base64 encode, URL encode (these nine are also keyboard-bound), plus Base64 decode and URL decode (click-only).
- **Keyboard**: `Cmd+1…9` on macOS / `Ctrl+1…9` on Windows trigger the first nine — the same `CmdOrCtrl` pattern as the existing `⌘B` / `⌘S` image actions. Plain digit keys can't be used (they'd type into the search bar); Shift+digit / Alt+digit type characters and Alt+1–3 collides with the text-expander hotkey, so `Cmd/Ctrl+digit` is the only conflict-free cross-platform choice.
- **Output**: each transform commits via the new `commit_transformed_text` IPC — clipboard self-write + a new Text History entry. Non-destructive; chain by selecting the new entry and transforming again.
- camel/snake/kebab share a tokeniser that breaks camelCase boundaries *and* splits on whitespace / `_` / `-`, so any of the three round-trips into any other. Base64 is Unicode-safe (`TextEncoder`/`TextDecoder`, not raw `btoa`). Decode transforms are total — invalid input is a no-op, never an error.
- Transform logic lives in the new pure, vitest-tested `core/frontend/src/lib/text-transform.ts` (24 tests); the `TransformBar` UI + `Cmd/Ctrl+1–9` handler are in `PreviewPanel.tsx`. Text entries only — image / files / html / rtf entries show no toolbar.

### Added — `mute` system command

The search-bar command palette gains **`mute`** — toggles the macOS system output mute (reads the current state via `osascript`, flips it). Like `lock` / `reboot` it surfaces in autocomplete. macOS-only; Windows returns "not implemented". IPC: `toggle_mute`.

### Why 0.23.0

A new interactive surface (the transform toolbar + `Cmd/Ctrl+digit` shortcuts), two new IPC commands, a new command-palette entry. Backwards-compatible. Feature-level → `0.x.0`.

## [0.22.0] — 2026-05-22

### Added — `Shift+↑` / `Shift+↓` adjust system volume

While the popup is open, **`Shift+ArrowUp`** raises and **`Shift+ArrowDown`** lowers the macOS output volume by 6 percentage points per press (≈ the 1/16 step macOS's own hardware volume keys use). Plain `↑`/`↓` still navigate the list — only the Shift modifier reroutes to volume.

- Backend: `system_commands::adjust_system_volume(delta)` reads the current level via `osascript`, applies the delta clamped to 0–100, sets it, and returns the new level. New IPC command `adjust_volume`. macOS-only — Windows returns "not implemented". The pure `clamp_volume` helper is unit-tested.
- Frontend: `useKeyboardNav` gained an `onShiftArrow` callback — `Shift+Arrow` invokes it (and skips list navigation) instead of moving the selection. App.tsx wires it to `adjustVolume(±6)`. Fire-and-forget; macOS plays its own volume feedback.
- No on-screen HUD — macOS's volume-change feedback sound is the confirmation, same as its hardware keys.

### Why 0.22.0

A new user-facing keybinding + a new IPC command. Compatible addition — plain arrow navigation is unchanged — but a new capability, so `0.x.0` per `docs/RELEASING.md`.

## [0.21.0] — 2026-05-22

### Added — `getshaky` 🏓 (hidden Pong easter egg)

Type **`getshaky`** into the search bar and the popup overlay shakes itself apart and reassembles as a game of Pong.

- **Hidden** — `getshaky` is *not* in the command catalogue, so it never appears in the autocomplete suggestions. It triggers only on an exact, fully-typed match (case-insensitive, whitespace-tolerant). You have to know the word.
- **The transformation** — a ~1.3 s flourish: the overlay jitters with an intensifying-then-settling shake (the "shaky" the command is named for), a big "GET SHAKY" title zooms in with an overshoot, then the play field + HUD fade in and the ball serves.
- **The game** — Pong against a bot, first to 5. Player paddle is driven by **mouse *and* arrow keys / W-S, both live at once**. The bot uses **ramp-up difficulty**: it starts fair and beatable (tracking-speed cap 4.5) and gains a little with every point it scores (cap → 7.5 at 4 points), so a deficit genuinely tightens. The ball speeds up slightly on every rally hit. Themed to the current Light/Dark palette — player paddle is the accent colour, board matches the app.
- **Esc is the only abort**, as specified. (After a match ends, Space offers a rematch — not an abort, so it doesn't break that rule.)
- Entirely client-side — a `<canvas>` + `requestAnimationFrame` loop. No backend, no IPC. Pure game maths (`clamp`, `botMaxSpeed` ramp-up, `paddleBounce` deflection, `serveBall`) lives in the new testable `lib/pong.ts`; the stateful loop + intro/over phases live in `components/PongGame.tsx`. `useKeyboardNav` gained an `enabled` flag so the popup's normal nav handler cleanly hands all keyboard control to the game.

### Why 0.21.0

A whole new (if playful) interactive surface — new module, new component, a search-bar trigger. No existing behaviour changed. Feature-level → 0.x.0.

## [0.20.2] — 2026-05-22

### Fixed — footer credit overflowing onto a second line

The footer is a fixed-height (`h-8`) single row: six keyboard hints on the left (`⏎ Paste`, `↑↓ Navigate`, `Esc Close`, `⌃⇧O OCR`, `⌃⇧S Shot`, `⌃⇧C Color`) and the credit + version + counter on the right. Six hints (OCR / Shot / Color were added incrementally over v0.9–v0.17) plus the verbose "made with ♥ by Martin Pfeffer" credit no longer fit the 600 px popup — the flex row wrapped, and the wrapped lines spilled out the bottom of the `h-8` strip.

Two-part fix:

- **Shortened the credit** — "made with ♥ by Martin Pfeffer" → "♥ Martin Pfeffer". The full wording is preserved in the hover `title` tooltip and the About dialog.
- **Widened the popup** 600 → 700 px. The list/preview split (40/60) and the cursor-monitor centring logic both scale automatically — no other change needed.
- Defensive: footer item groups are now `shrink-0` + `whitespace-nowrap`, so any future overflow clips cleanly at the edge instead of wrapping and breaking the row height.

### Why 0.20.2

Pure layout fix — a shorter string + a 100 px window-width bump + two CSS classes. Patch level.

## [0.20.1] — 2026-05-21

### Fixed — permission banners overlapping the Settings content (for real this time)

The two macOS TCC permission banners (Accessibility + Screen Recording) were `position: sticky`. The v0.16.2 attempt to fix their overlap gave them *staggered* `top` values so they'd stack instead of collide — but that just moved the bug: with both banners pinned at different heights, any section rendered between/below them (the new v0.20.0 **Appearance / Theme** section was the visible victim) got sandwiched and clipped between the two pinned bars.

Root cause: two **independently**-sticky elements in the same scroll container fundamentally don't coexist — there's no `top` arithmetic that makes scrolling content flow cleanly past *both*.

**Fix:** drop `sticky` from both banners entirely. They're now plain in-flow elements at the top of the Settings panel — the amber border + warning triangle keep them impossible to miss, and they scroll away like any other content when the user scrolls down. No pinning, no sandwich, no overlap.

### Fixed — stale `--color-text` in the permission banners

Two banner containers still used `text-[var(--color-text)]` — the CSS variable renamed to `--color-fg` in v0.20.0. The banner body text was resolving to an undefined variable. Corrected to `--color-fg`.

### Why 0.20.1

Two CSS/layout fixes in `SettingsPanel.tsx`, no API change. Patch level.

## [0.20.0] — 2026-05-21

### Added — Appearance theme control (Light / Dark / System)

Inspector Rust always *had* a dark theme — the `@theme` block in `styles.css` was the dark palette, and a `prefers-color-scheme: light` media query flipped to a light palette when the OS was in light mode. But that was invisible and un-overridable: the app simply followed macOS, with no way to force one or the other.

v0.20.0 makes the theme a first-class, user-controllable setting.

- **New "Appearance" section in Settings** — a three-way segmented control: **System** (follow the OS, the previous behaviour), **Light**, **Dark**. Light and Dark are hard overrides — they ignore the OS setting until you switch back to System. The choice persists in the `settings` table under `appearance.theme` and is re-applied on every launch.
- **Theme resolution** is now driven by a `data-theme` attribute on `<html>` (written by the new `lib/theme.ts`). `styles.css` carries explicit `:root[data-theme="light"]` / `:root[data-theme="dark"]` override blocks plus a system-scoped media query — so an explicit choice always wins, and "System" still tracks the OS live.
- **The dark palette was refined** — deeper near-black background (`#0c0d11`) with a faint cool undertone, the surface layer lifted enough to read as distinct, borders subtle but visible. Restrained, no neon. The light palette got a matching touch-up.

### Fixed — undefined `--color-fg` CSS variable

Components across the app referenced `var(--color-fg)` in hover states (`HistoryItem`, `AboutModal`, `SettingsPanel`, …), but `styles.css` only ever defined `--color-text`. `--color-fg` resolved to nothing, so those hover states silently fell back to inherited colour. Renamed the canonical variable to `--color-fg` (the name the component layer already standardised on) and defined it in every theme block — the hover states now work.

### Backend

- New IPC commands `get_theme_preference` / `set_theme_preference` (settings key `appearance.theme`), with a `normalise_theme` whitelist that collapses any unrecognised value to `"system"` so a hand-edited DB can't wedge the UI.

### Why 0.20.0

New Settings surface + two new IPC commands + a user-facing behaviour change (the app can now be themed independently of the OS). Compatible — a fresh install still defaults to `"system"`, i.e. the old behaviour. Feature-level → 0.x.0.

## [0.19.2] — 2026-05-21

### Added — Windows OCR + screenshot region parity, screenshot save-to-file mode

Merged via [#3](https://github.com/pepperonas/inspector-rust/pull/3). Brings the screen-region features — previously macOS-only — to Windows, and adds a save-to-file capture mode on both platforms.

- **Windows screen-region OCR** — `Ctrl+Shift+O` now works on Windows. Region selection uses a GDI fullscreen overlay; text recognition uses **WinRT `Windows.Media.Ocr`** + `Windows.Graphics.Imaging`. Picks up whatever OCR language packs are installed via *Settings → Time & Language → Language* — no bundled model, no extra install. COM is initialised per-thread on the capture worker; the WinRT futures are `.get()`-blocked to keep the pipeline synchronous like the macOS Vision path.
- **Windows screen-region screenshot** — `Ctrl+Shift+S` likewise works on Windows now (same GDI overlay, no OCR step).
- **Screenshot → save to file** — instead of writing the captured PNG to the clipboard, you can save it straight to disk via a native save dialog. On Windows the `S` key toggles the mode mid-overlay (the selection border turns green to confirm). On macOS — where `screencapture -i` is Apple's own process and can't have its keystrokes intercepted — a **double-tap of `Ctrl+Shift+S`** (second press within 400 ms of the first) flips the in-flight capture into save-to-file mode.
- **Docs** — README + README.de updated: Windows OCR/screenshot documented, the "macOS-only" limitation rows removed, a new note added about Windows OCR language packs. Region-picker module gained ~325 lines for the Windows path.

### Fixed — version manifests left at 0.19.1 by the merge

PR #3 bumped the README version badge to 0.19.2 but not the seven version manifests / `Cargo.lock` / the CHANGELOG. This release commit reconciles them — `Cargo.toml`, the four `package.json`s, both `tauri.conf.json`s, the three `Cargo.lock` workspace entries, and this CHANGELOG are now all 0.19.2.

## [0.19.1] — 2026-05-20

### Fixed — Color Picker on multi-screen setups (loupe appeared on main display instead of cursor display)

The `NSColorSampler` loupe always appeared on the **main display**, regardless of which monitor the user's cursor was actually on. Symptom: trigger `Ctrl+Shift+C` (or the in-modal Color Picker → "Pick from screen" button) with your cursor on a secondary monitor, and the magnifier appeared on the primary one — invisible to you until you moved the cursor over.

Root cause: macOS positions `NSColorSampler` on the calling app's **primary screen**. The "primary screen" is decided by where the app's most-recently-active window was. Inspector Rust's popup was hidden *before* the sampler was launched, and the popup's last known position (= whichever screen the user opened it on) was sometimes a different display than the cursor's. The `setActivationPolicy: Regular` + `activateIgnoringOtherApps:` pair that's needed to make `NSColorSampler` render its loupe then anchored the app to that stale screen.

**Fix:** before hiding the popup for either the eyedropper-pipeline (`Ctrl+Shift+C`) or the modal-flow Pick-from-screen button, park the popup at the centre of the cursor's monitor via the new `hotkey::park_on_cursor_monitor` helper (reuses the existing `pick_cursor_monitor` lookup that the popup-show path already uses). The hidden popup's "last seen" screen is then the right one, the activation snaps to the cursor's display, and the loupe renders where the user expects it.

- One-liner in two call-sites (`commands::run_eyedropper_pipeline` + `commands::pick_screen_color`); no behaviour change for single-screen users.
- No new dependencies. Cost: a single `set_position` call before each pick (~µs).

### Changed — fresh launcher icon set

App icons regenerated via `tauri icon` from `docs/inspector-rust.png` (the detective-themed hero artwork — same image used at the top of the README). Affects every bundled icon size: macOS `.icns`, Windows `.ico`, all `Square*Logo.png` Microsoft Store tile sizes, plus the platform PNG ladder (32×32 → 1024×1024).

- macOS Dock + Spotlight + Cmd-Tab → new icon.
- Windows Start menu + taskbar → new icon.
- New install ⇒ new icon. Existing macOS installs may need a Dock relaunch (`killall Dock`) to refresh the cached icon.

### Why 0.19.1

Two patch-level changes: a one-line multi-screen UX fix + an asset refresh (no code semantics changed by the icon swap). 0.x.y bump per `docs/RELEASING.md`.

## [0.19.0] — 2026-05-20

### Added — system-level power commands (kill / reboot / shutdown / lock)

Four new commands extend the v0.18.0 search-bar palette into a
proper power-user system control surface. Destructive commands
guard against accidents with native `window.confirm` dialogs;
locking the screen runs unconfirmed because it's cheap to undo.

**`kill [-9] [pattern]` — live process picker** *(macOS / Linux)*

Type `kill` alone → full process list (sorted by memory desc).
Type `kill slack` → filtered to processes whose name or exe path
contains "slack" (case-insensitive). Press Enter on a row → confirm
dialog showing PID + name + signal → SIGTERM is sent.

Add `-9` for SIGKILL: `kill -9 slack` filters the same way but
arms the row for force-quit instead of graceful shutdown. After a
successful kill the picker stays open and removes the killed PID
from the snapshot, so you can chain kills without re-typing.

- Backend: new `sysinfo`-crate-based `system_commands::list_running_processes` + `kill_process_by_pid(pid, force)`. List excludes the Inspector Rust process itself. ~10 ms for a full refresh on a typical desktop with 200+ processes.
- Frontend: new `ListEntry` kind `kill-target`; App.tsx detects kill-mode and overrides the whole list (history is hidden in kill mode — no point conflating clipboard rows with destructive process rows). New picker preview card in `PreviewPanel` with PID / memory / signal / executable path.

**`reboot` / `shutdown`** *(macOS only)*

Both shell out to `osascript` driving `loginwindow` via the legacy
Apple Events `aevtrrst` / `aevtrsdn`. No sudo required; macOS
handles its own "These apps have unsaved changes" dialog after
ours. Inspector Rust shows a native `window.confirm` first so a
typo-then-Enter doesn't reboot your machine.

**`lock`** *(macOS only)*

Shells out to `pmset displaysleepnow`. Instant, no confirmation —
the lock screen requires your password to dismiss, so the cost of
an accidental lock is just one password entry. No privilege needed.

### Why 0.19.0

Four new IPC commands + one new `ListEntry` kind + one new Rust
module + one new Cargo dep (`sysinfo`, ~150 KB). Backwards-compatible —
non-system queries route as before. New feature-level surface → 0.x.0.

### Windows

System commands are macOS-only in this release. Windows attempts return
`"not implemented on this platform"` and the frontend surfaces it as a
toast. Follow-up planned: `ExitWindowsEx` for reboot/shutdown,
`LockWorkStation` for lock, `OpenProcess` + `TerminateProcess` for kill.

## [0.18.0] — 2026-05-20

### Added — power-command palette in the search bar (six commands + autocomplete)

The search bar gains a shell-style command palette. Type a known
keyword + argument and Enter runs it; type a partial keyword and the
matching commands surface as autocomplete `hint` rows underneath.
Tab-completion not strictly needed — the suggestion row is itself
selectable, and activating it populates the search bar with the full
keyword prefix so you can just type the argument.

**Translation (open Google Translate in browser):**

- **`tren <text>`** — English → German.
- **`trde <text>`** — German → English.
- **`tr <text>`** — auto-detect → German.

Frontend constructs the canonical `https://translate.google.com/?sl=…&tl=…&text=…&op=translate` URL and opens it via `tauri-plugin-opener`'s external-URL handler. No translation runs locally; no network call from the app itself.

**Image ops (clipboard image in / out):**

- **`rz <W>x<H>`** — resize the clipboard image to the given dimensions via Lanczos3 sampling (best-quality downscaling), write the result back to the clipboard, push a fresh History entry. 16 MP target cap, `image` crate (already a workspace dep — no new system requirement).
- **`optim`** — read clipboard PNG, run through `oxipng` (lossless, zopfli + filter selection), save to `~/Downloads/inspector-rust-optim-<ts>.png`. Does *not* touch the clipboard. Returns before/after byte counts so the UI can confirm.

**Text:**

- **`rmvvls <text>`** — strip vowels (`aeiou` + uppercase + German umlauts `ä/ö/ü/Ä/Ö/Ü`) from text → clipboard + History entry. `rmvvls hello` → `hll`.

**Architecture:**

- New `image_ops.rs` Rust module (resize + optim pipelines, shared by IPC).
- Three new IPC commands: `resize_clipboard_image(W, H)`, `optimize_clipboard_image()`, `remove_vowels_to_clipboard(text)`.
- New workspace dep: `oxipng = "9"` (pure Rust, zero-config, statically linked, ~200 KB binary cost).
- New frontend `lib/commands.ts` with parser + autocomplete logic + `translateUrl` URL-builder.
- `ListEntry` discriminated union extended with `command` (runnable) and `command-suggestion` (autocomplete) kinds. Both render via existing `HistoryItem` + `PreviewPanel` paths.

**Tests** — 13 new Rust unit tests (`strip_vowels` + `image_ops` parse/serde) + 38 new frontend tests (`commands.test.ts` for parser/suggestions/URL builder/parseResizeArg).

### Why 0.18.0

Six new user-visible commands + new IPC surface + new frontend lib + new optional Cargo dep = clearly a feature release per `docs/RELEASING.md`'s 0.x.0 rule. Backwards-compatible — existing search behaviour unchanged when the input doesn't match a command keyword.

## [0.17.0] — 2026-05-20

### Added — `Ctrl+Shift+C` global eyedropper

- **New `Ctrl+Shift+C` global shortcut** fires the screen color picker directly from anywhere on the system. Cursor turns into the NSColorSampler loupe (macOS) / GDI overlay (Windows); one click on a pixel and the hex string (`#RRGGBB`) lands on the system clipboard **and** as a Text History entry. Parallel UX to the v0.15.0 `Ctrl+Shift+S` screenshot shortcut — fire-and-forget, no popup, no modal. The existing **Color Picker** button in the History tab still opens the HSV modal as before; this is the no-modal, just-give-me-the-hex path. — *#feat(color)*
- **Tray menu entry** "Pick Color (⌃⇧C)" / "Pick Color (Ctrl+Shift+C)" next to *Screenshot Region*. Same threading model as OCR + screenshot: dispatched to a worker thread.
- **Footer hint** gains `⌃⇧C Color` next to `⌃⇧O OCR` + `⌃⇧S Shot`.
- **Settings → Keyboard shortcuts** cheat sheet gains a row for the eyedropper alongside the OCR + screenshot rows.
- **Backend** (`commands.rs`): `run_eyedropper_pipeline(app)` reuses `screen_picker::pick_color_async` / `pick_color_blocking` but writes the hex to the clipboard via `ClipboardContext::set_text` + persists as a Text history entry instead of emitting `color-picked` for the modal. New `eyedropper_to_clipboard` IPC command (parallel to `screenshot_region`). New private helper `clear_eyedropper_no_popup` mirrors `clear_pick_suppress_hide` but doesn't re-show the popup window — appropriate for the global-hotkey flow.
- **Hotkey registration** (`hotkey.rs`): fourth global shortcut. `register_direct_slots` collision check now rejects `Ctrl+Shift+C` alongside popup / OCR / screenshot / expander.
- **No Screen Recording TCC grant needed** — NSColorSampler reads pixels via Quartz / GDI overlay reads via `GetPixel`, neither goes through `screencapture`.

### Why 0.17.0

New global shortcut + new IPC command + new tray entry + new event-emitting handler = feature-level addition per `docs/RELEASING.md`'s 0.x.0-vs-0.x.y rule. Backwards-compatible — no existing functionality changed.

## [0.16.2] — 2026-05-20

### Fixed — overlapping permission banners in Settings tab

- **Both TCC permission banners (Accessibility + Screen Recording) had `position: sticky` with the same `top` value.** When one banner was expanded and the user scrolled, the other banner's *header* would stick on top of the first banner's *body* — the "Quit Inspector Rust / Force re-grant / Try system prompt" button block of the Accessibility banner would visually appear *below* the Screen Recording banner header, even though they belong to the Accessibility section. — *#fix(ui)*
- **Fix:** drop sticky positioning when a banner is expanded (the user is reading it, no need to pin it); stagger the `top` values when both banners are simultaneously collapsed-and-sticky so they stack instead of overlap.

### Why 0.16.2

Pure CSS / layout fix in `SettingsPanel.tsx`. No API change. Patch level.

## [0.16.1] — 2026-05-19

### Fixed — backup-export default filename regression from the v0.16.0 rebrand

- **Settings → Backup & restore → Export** proposed `inspector-rust-backup-.json` (no timestamp) instead of `inspector-rust-backup-<iso>.json`. The v0.16.0 brand rename ran a perl substitution that interpreted the JS template-literal `${stamp}` as a Perl variable lookup and silently dropped it. Caught during the v0.16.0 doc audit while sweeping for other rename damage; the file in question (`SettingsPanel.tsx`) is opaque to plain `grep` on this machine, which is why this and a dozen "ClipSnap" mentions slipped through the original rebrand. Now correctly proposes `inspector-rust-backup-2026-05-19T22-30-15.json` etc. — *#fix(backup)*

### Why 0.16.1

A one-line code fix to a user-visible default filename. Pure patch.

## [0.16.0] — 2026-05-19

### Changed — full rebrand: ClipSnap → Inspector Rust

This is a hard rebrand. Every user-visible "ClipSnap" string is now "Inspector Rust"; every technical identifier (Cargo package names, npm package names, bundle ID, app bundle, install paths) flipped to `inspector-rust` / `InspectorRust`. GitHub repo renamed from `pepperonas/clipsnap` to `pepperonas/inspector-rust`. **This is a breaking change at the install level** — see migration notes below.

- **Display name** (window title, tray tooltip, About modal, README, all docs): `ClipSnap` → `Inspector Rust` (two words, capitalised).
- **Bundle identifier**: `io.celox.clipsnap` → `io.celox.inspector-rust`. Triggers fresh macOS TCC grants on first launch (Accessibility, Screen Recording, PostEvent — all bound to bundle id + cdhash).
- **macOS app bundle**: `/Applications/ClipSnap.app` → `/Applications/InspectorRust.app`. **The old .app stays on disk** — uninstall it manually if you want a clean Spotlight / Launchpad. The new bundle name is CamelCase (no space) so terminal paths stay quote-free; the window title and tray label still render the spaced "Inspector Rust".
- **macOS LaunchAgent**: `~/Library/LaunchAgents/ClipSnap.plist` → `~/Library/LaunchAgents/InspectorRust.plist`. Old plist left in place — delete it manually or toggle autostart off in Inspector Rust before quitting the old build.
- **Data directory**: `~/Library/Application Support/ClipSnap/` → `.../InspectorRust/` (macOS); `%APPDATA%\ClipSnap\` → `%APPDATA%\InspectorRust\` (Windows). **Fresh start by design** — no auto-migration. To carry over snippets / notes / history, open the *old* ClipSnap one last time, Settings → Backup → Export, then import the JSON into Inspector Rust.
- **Keychain entry**: service `io.celox.clipsnap` → `io.celox.inspector-rust`. The old AES-256-GCM master key stays in Keychain (the migration plan above re-encrypts with the new key on import, so no plaintext leak).
- **Cargo packages**: `clipsnap-core` → `inspector-rust-core`, `clipsnap-win` → `inspector-rust-win`, `clipsnap-macos` → `inspector-rust-macos`. Lib code identifier `clipsnap_core` → `inspector_rust_core` (Rust auto-converts the hyphen).
- **Binary name**: `clipsnap` → `inspector-rust` (`win/src-tauri/Cargo.toml`'s `[[bin]] name`).
- **npm packages**: `clipsnap` → `inspector-rust`, `clipsnap-frontend` → `inspector-rust-frontend`, `clipsnap-{win,macos}` → `inspector-rust-{win,macos}`. The `pnpm dev:macos` / `pnpm build:win` aliases at the workspace root still work — they were already platform-named, not brand-named.
- **Release-artifact filenames**: `ClipSnap_<ver>_x64_en-US.msi` → `InspectorRust_<ver>_x64_en-US.msi`; `ClipSnap_<ver>_aarch64.dmg` → `InspectorRust_<ver>_aarch64.dmg`; the `clipsnap.exe` Windows standalone → `inspector-rust.exe`.
- **Output file prefixes**: `~/Downloads/clipsnap-image-<ts>.png` / `clipsnap-cutout-<ts>.png` → `inspector-rust-image-<ts>.png` / `inspector-rust-cutout-<ts>.png` (cutout-ML feature).
- **GitHub remote**: `https://github.com/pepperonas/clipsnap` → `https://github.com/pepperonas/inspector-rust`. GitHub auto-redirects the old URL for clones / git fetches, but please update your remotes (`git remote set-url origin https://github.com/pepperonas/inspector-rust.git`).
- **Win32 window class** (eyedropper overlay): `ClipSnapEyeDropper` → `InspectorRustEyeDropper`.

### Why 0.16.0

The rebrand changes the bundle identifier, the app bundle name, the data directory, and the binary name — anyone with the v0.15.x build installed will end up with both apps on disk after the upgrade. That's the upper bound of "breaking change" for a desktop app — `0.x.0` per `docs/RELEASING.md`'s SemVer policy.

### Migration notes

| You had                                           | After upgrade                                       | What to do                                              |
|---------------------------------------------------|-----------------------------------------------------|----------------------------------------------------------|
| `/Applications/ClipSnap.app`                      | `/Applications/InspectorRust.app` (new) + old one  | Manually drag the old `ClipSnap.app` to Trash            |
| TCC grants for `io.celox.clipsnap`                | Stale entries in System Settings → Privacy & Security | Manually remove them (or `tccutil reset ...`)             |
| Autostart entry (`~/Library/LaunchAgents/ClipSnap.plist`) | Old plist still firing on next reboot              | Delete it manually, or toggle autostart off in *old* ClipSnap, *then* delete the old app |
| Encrypted history at `~/Library/Application Support/ClipSnap/history.db` | Untouched on disk; unreachable from Inspector Rust | Open old ClipSnap → Backup → Export → import into Inspector Rust |

## [0.15.0] — 2026-05-19

### Added — dedicated screenshot region capture (no OCR required)

- **New `Ctrl+Shift+S` global shortcut** (literal Control on every OS, same convention as `Ctrl+Shift+O` / `Ctrl+Shift+V`): drag a marquee over any region → PNG lands on the system clipboard *and* in History. Same `screencapture -i` UX as `Cmd+Shift+4`, same Screen Recording (TCC ScreenCapture) gate as OCR, but **no OCR step** — works on regions that contain no recognisable text (a chart, a button, a UI mockup, a photo). The OCR shortcut still works as before; the screenshot shortcut is a strict superset of "what OCR couldn't preserve". — *#feat(screenshot)*
- **Tray menu entry** "Screenshot Region (⌃⇧S)" next to "OCR Region (⌃⇧S)". Same threading model — dispatched to a worker thread because `screencapture -i` blocks until the user finishes the marquee.
- **Footer hint** shows `⌃⇧S Shot` next to `⌃⇧O OCR` so the shortcut is discoverable every time the popup opens.
- **Settings → Keyboard shortcuts** cheat sheet gains a row for the screenshot shortcut alongside the OCR one.
- **Backend** (`core/rust-lib/src/commands.rs`): new `ScreenshotResult { cancelled, bytes }` type, `run_screenshot_pipeline(app)` function (parallel to `run_ocr_pipeline`), and `screenshot_region` IPC command. Shares `region_picker::capture` with OCR. Image is written to clipboard via `ClipboardContext::set_image` and persisted to history as a `[screenshot · N B]` entry. `mark_self_write(Image, b64)` arms the watcher so the round-trip doesn't double-record.
- **Hotkey registration** (`hotkey.rs`): added third global shortcut. `register_direct_slots` collision check now rejects `Ctrl+Shift+S` alongside the popup/OCR/expander hotkeys.

### Fixed — tray label for OCR shortcut

- macOS tray label said `OCR Region (⌘⇧O)` since the v0.14.1 hotkey change — the Cmd glyph should have been Control (`⌃⇧O`). Caught during the screenshot work; fixed in the same release.

### Why 0.15.0

New global shortcut + new IPC command + new event-emitting tray path = feature-level addition per `docs/RELEASING.md`'s 0.x.0-vs-0.x.y rule. Backwards-compatible — no existing functionality changed.

## [0.14.2] — 2026-05-19

### Fixed — OCR history ordering: text on top, image below

- **OCR pipeline persists the source PNG *first*, then the recognised text.** Both rows get a `last_used_at` of `now()` at insert time, so the second insert wins the "most recent" slot. The popup sorts history `last_used_at DESC` — previously the *image* was on top (because text was inserted first), which is confusing because the *text* is the OCR result the user actually wanted: opening the popup post-OCR and pressing Enter pasted the screenshot instead of the recognised string. Now the text entry is on top and matches what's on the system clipboard. — *#fix(ocr)*
- No behaviour change for the clipboard write itself — `ctx.set_text` still runs once, before either history insert, with `mark_self_write(Text, ...)` so the watcher doesn't double-capture.

### Why 0.14.2

Pure ordering fix in `commands::run_ocr_pipeline`. No API surface change, no version-bump rationale beyond "patch level for a user-visible UX bug".

## [0.14.1] — 2026-05-19

### Changed — OCR hotkey is now literal `Ctrl+Shift+O` on every OS

- **macOS OCR shortcut moved from `⌘⇧O` to `⌃⇧O`** (literal Control, not Cmd). `Cmd+Shift+O` collides with **Go to Symbol** in VS Code, IntelliJ, WebStorm, and a host of other IDEs — pressing it inside an editor opened the IDE picker instead of triggering OCR. The Windows binding (`Ctrl+Shift+O`) was already correct; this just brings macOS in line. Same key combo, same physical position, no platform branching. — *#fix(macos)*
- **Hotkey registration** (`core/rust-lib/src/hotkey.rs`): both `register` and `register_direct_slots` now build the OCR `Shortcut` with `Modifiers::CONTROL | Modifiers::SHIFT` unconditionally — the `#[cfg(target_os = "macos")]` SUPER branch is gone. Direct-slot collision detection also tracks the new combo, so a slot can't shadow OCR.
- **Frontend display** (`core/frontend/src/components/Footer.tsx` + `SettingsPanel.tsx`): footer hint, Screen Recording explanation, direct-slot help text, and the Keyboard-shortcuts cheat sheet now render `⌃⇧O` on macOS (instead of `⌘⇧O`).
- **Docs** updated across `README.md`, `CLAUDE.md`, `macos/README.md`, and `docs/text-expander.md`. The Windows `Ctrl+Shift+O` references stayed correct.
- **Existing user impact** — pure muscle-memory change; the previous binding (`⌘⇧O` on mac) simply stops working after upgrade. Users who'd granted Screen Recording to Inspector Rust don't need to re-grant.

### Why 0.14.1

A targeted hotkey fix with no public-surface additions — pure patch.

## [0.14.0] — 2026-05-16

### Added — autostart UI: state-visible tray + Settings toggle

- **Tray menu's "Start at Login" / "Start with Windows" item is now a checkable menu item** that visibly reflects the current state (`☑` / ` `) and probes `~/Library/LaunchAgents/InspectorRust.plist` (macOS) / the run-key (Windows) on every tray build, so the checkmark stays right even if the autostart was enabled/disabled outside the app. Toggling updates the check in place and emits the new `autostart-changed` event so other UI surfaces stay in sync. — *#feat(tray)*
- **New "Startup" section in Settings** with a clearly-labelled "Start at login" (macOS) / "Start with Windows" toggle that explains where the entry lives — much more discoverable than the tray menu for users who don't routinely browse it. Listens for `autostart-changed` so toggling from the tray reflects immediately. — *#feat(ui)*
- **Two new IPC commands** `get_autostart_enabled` / `set_autostart_enabled` wrapping `tauri-plugin-autostart`'s `AutoLaunchManager`. Both read back the *now-effective* state from the OS rather than echoing the requested value, so the UI reconciles against actual filesystem / registry state if a toggle partially fails.
- The `tauri-plugin-autostart` default of `MacosLauncher::LaunchAgent` was already correct — no plugin-config change. Removed two dead-code lines (`let _ = autostart;` in setup; `let _ = MacosLauncher::LaunchAgent;` at the end of `build_tray`).

### Why 0.14.0

Adds a new event surface (`autostart-changed`), two new IPC commands, a new Settings section, and a tray menu item type change (`MenuItem` → `CheckMenuItem`). Compatible additions but a meaningful UX feature — new-feature bump per `docs/RELEASING.md`'s 0.x.0-vs-0.x.y rule.

## [0.13.0] — 2026-05-13

### Added — direct hotkey → snippet slots (a paste-only expansion mode that works *everywhere*, including terminals)

- **New "Direct hotkey → snippet" section** in Settings → Text expander. Bind a hotkey straight to a snippet — e.g. `Alt+2` → the `aiplan` body — and pressing it pastes the body at the cursor, **no abbreviation typed**. Because it reads nothing from the focused field (it just writes the body to the clipboard and synthesizes `Cmd/Ctrl+V`, then restores the clipboard), it works in **any** app — including terminals (iTerm2, Terminal.app, kitty, Alacritty, …) where the abbreviation-based expander can't see the input line. — *#feat(expander)*
- **Backend**: `expander::DirectSlot { hotkey, snippet_id }` persisted as a JSON array under the `expander.direct_slots` settings key; `expander::paste_snippet_body` (AX-gated on macOS, same as the abbreviation expander); `hotkey::register_direct_slots` validates against collisions with the popup hotkey (`Ctrl+Shift+V`), the OCR hotkey, the abbreviation expander hotkey, and other slots, then registers each as a global shortcut whose handler dispatches to the main thread. Two new IPC commands `get_direct_slots` / `set_direct_slots`; `ExpanderShortcutState` grew a `direct` field; slots are re-registered from settings at startup. `snippets::get_by_id` added.
- **UI**: per-slot rows of `[hotkey recorder] → [snippet picker] [remove]`, an "Add slot" button, and a Save (which registers + persists; nothing is written if registration fails, so the previous slots stay live on error). A deleted bound snippet shows as `⚠ snippet deleted — pick another` so the slot can be rebound or removed. Missing-Accessibility warning mirrors the abbreviation expander's.
- **Why this mode exists:** the abbreviation expander ("type `aiplan`, press the hotkey") fundamentally can't work in a terminal — terminals don't expose the readline input buffer through accessibility, and a shell prompt has no GUI "select the word I just typed". Direct slots sidestep that by not needing to read anything.

### Why 0.13.0

New feature (a second expansion mode + its UI + storage + a new event-free IPC pair) with no breaking changes. New-feature bump per `docs/RELEASING.md`'s 0.x.0-vs-0.x.y rule.

## [0.12.0] — 2026-05-12

### Fixed — text expander: hotkey now actually fires, failures are no longer silent

- **New default hotkey: `Alt+1`** (the `1`-row digit, not the numpad). The pre-0.12 default `Alt+Backquote` was *unreachable* on German ISO MacBooks — the physical `^`/`°` key under Esc reports as `IntlBackslash` (and on some layouts a different Carbon keycode), so the registered shortcut never matched the key the user pressed and the expander looked dead. Digit-row keys have a fixed `KeyboardEvent.code` on every layout, aren't dead keys anywhere, and aren't reserved by macOS or Windows. A one-time settings migration ([`expander::migrate_legacy_default`](./core/rust-lib/src/expander.rs)) bumps an un-customised `Alt+Backquote` install to `Alt+1`; a migration flag means it won't clobber a value the user deliberately re-picks afterwards. — *#fix(expander)*
- **Accessibility-missing no longer fails silently.** Previously, if macOS Accessibility wasn't granted, pressing the expander hotkey ran the whole capture/paste cycle — but `enigo`'s synthetic keystrokes silently no-op without the grant, so *nothing happened* and the user had no clue why. Now `expand_at_cursor` returns the `ax.permission_denied` sentinel instead of attempting a doomed clipboard roundtrip on macOS, and the hotkey handler pre-checks `AXIsProcessTrusted()` before dispatching — on a miss it pops the popup, switches to the Settings tab, and emits `expander-permission-needed` so the frontend shows an actionable amber banner ("Force re-grant → Restart now"). Mirrors the existing OCR `screen.permission_denied` pattern. — *#fix(macos)*
- **`diagnose_at_cursor` reports the real reason** when Accessibility is missing instead of an empty capture ("Accessibility permission isn't granted — … Grant it in the section above, then relaunch.").
- **Settings → Text expander: one-click presets** `Alt+1` / `Alt+2` / `Alt+3` next to the hotkey-capture button, so the common case doesn't require fighting the recorder widget. The capture widget still accepts any combination; help text now nudges toward digit keys for layout stability. Stored hotkey codes (`Alt+Digit1`) render in the friendly form (`Alt+1`) in tooltips, status text, and the keyboard cheat sheet.
- **Settle delay** (40 ms) at the start of the expand cycle so a physically-still-held `Alt` (from the hotkey itself) is released before `enigo` synthesizes its own modifier chords — avoids a stuck-modifier state in the source app. Invisible: the popup is hidden the whole time.
- **Expansion now works in Electron / Chromium / Mac-Catalyst text fields** (WhatsApp Desktop, Slack, Discord, VS Code, …). Those expose `AXValue` read-only: the old code set `AXSelectedTextRange` (which *selects* the abbreviation) then `AXSelectedText` (which returns success but does nothing), so the abbreviation just sat there highlighted, never replaced. The AX replace now **verifies** by re-reading `AXValue`; on a no-op it reports a new `ReplaceOutcome::SelectionActive` and `expander.rs` pastes the snippet body over the live selection (no re-select — `Cmd+Shift+←` would only swallow the previous word). Native Cocoa apps still get the clean in-place `AXSelectedText` replace with no clipboard touch. — *#fix(macos)*
- **Known limitation, now documented loudly:** the hotkey expander **cannot** work on a terminal command line (Terminal.app, iTerm2, kitty, Alacritty, WezTerm, …). Terminals don't expose the input line via AX, and there's no GUI-style "select previous word" shortcut on a shell prompt — pressing the hotkey there does nothing. Use the popup (`Ctrl+Shift+V` → search the abbreviation → Enter) for terminals.
- Windows is unaffected-positive: `Alt+1` registers cleanly there, `SendInput` needs no permission, and the UIA Backspace+type / clipboard-fallback paths are unchanged (the new `ReplaceOutcome` enum maps to `Replaced` / `Unsupported` there).

### Changed — bundled AI prompts: no more `[REQUIREMENT]` fill-in slots

- **All 25 `ai*` prompt snippets reworked** ([`core/rust-lib/src/seed/ai_prompts.json`](./core/rust-lib/src/seed/ai_prompts.json)) to drop the `[REQUIREMENT]` / `[CODE]` / `[CHANGE]` / `[SYSTEM]` / `[DOMAIN]` … input placeholders. The prompts are now the **structured-instruction half only** — designed to be appended to (or pasted alongside) your own prompt / code / context, so the subject comes from the surrounding text rather than a fill-in slot. Openers changed accordingly (`"…for: [REQUIREMENT]"` → `"…for the requirement at hand"`; `"the following code"` → `"the code at hand"`); choice-placeholders (`[PostgreSQL / SQLite / …]`, `[vitest / pytest / …]`, downtime budget, …) became `"as specified, or ask / default to X"` instead of literal brackets; the `## …` output structure is unchanged. — *#chore(snippets)*
- **Seed flag not bumped** (`seed.default_snippets_v1` stays). New installs get the new prompts automatically; existing installs keep their current `ai*` snippets until they click **Restore defaults** in the Snippets sidebar — deliberate, since a forced re-seed would clobber customised prompts and resurrect deleted ones.

### Why 0.12.0

Changes the default hotkey (a user-visible behaviour change with a settings migration), adds a new event surface (`expander-permission-needed`) and new public error sentinel, plus the presets UI. Beyond a 0.11.x patch — minor bump per `docs/RELEASING.md`'s 0.x.0-vs-0.x.y rule.

## [0.11.0] — 2026-05-10

### Fixed — OCR no longer fails silently when Screen Recording is denied

- **Root cause.** macOS treats Accessibility and Screen Recording as **independent** TCC grants. Before this release, OCR pre-checks only knew about Accessibility — when the user had granted Accessibility (so paste worked) but never Screen Recording, pressing `⌘⇧O` would call `screencapture -i`, macOS would deny the spawn, the process would exit cleanly with an empty file, and the user saw … nothing. No marquee, no error, no clue. — *#fix(macos)*
- **New permission API** in [`core/rust-lib/src/screen_recording.rs`](./core/rust-lib/src/screen_recording.rs): `screen_recording_granted()` (`CGPreflightScreenCaptureAccess`), `request_screen_recording_grant()` (fires the macOS prompt), `open_screen_recording_settings()` (jumps straight to the right Privacy pane). Wired through four IPC commands plus a `tccutil reset ScreenCapture io.celox.inspector-rust` recovery path for stale grants.
- **`run_ocr_pipeline` pre-checks the grant** and returns the new `screen.permission_denied` sentinel when missing — same pattern as the existing `ax.permission_denied` for paste.
- **Hotkey handler surfaces the failure**: when `⌘⇧O` returns the sentinel, Inspector Rust now opens its popup and emits `ocr-permission-needed` so the frontend switches to the Settings tab and shows a clear amber banner pointing at the right System Settings pane. No more silent fail.
- **Settings panel** gets a second collapsible permission banner (parallel to the Accessibility one): one-line warning with `Open System Settings` button + chevron toggle for the full walkthrough (Quit · Force re-grant · Try system prompt · Re-check). Polls every second while not granted, like Accessibility, so the badge flips green within ~1 s of toggling in System Settings.
- **App-level toast banner** for the OCR-permission-needed event in `App.tsx`, mirroring the existing paste-failed banner. Auto-dismisses after 15 s (longer than the 8 s paste banner — the user needs more time to read + click into System Settings).

### Why 0.11.0

The change adds a whole new TCC permission grant the app depends on, plus four new IPC commands, a new Rust module, and a new event surface. That's beyond the bug-fix scope of a 0.10.x patch — minor bump per `docs/RELEASING.md`'s 0.x.0-vs-0.x.y rule.

## [0.10.7] — 2026-05-10

### Added — Shortcut discovery

- **Footer now surfaces the OCR shortcut** (`⌘⇧O` on macOS, `Ctrl+⇧+O` elsewhere) next to the existing Paste / Navigate / Close hints. OCR was previously discoverable only via the tray menu, which most users rarely open. — *#feat(ui)*
- **New "Keyboard shortcuts" section in Settings** with a three-group cheat sheet: Global (Ctrl+Shift+V open popup, ⌘⇧O OCR, ⌥+` text expander), Popup list (Enter / Shift+Enter / arrows / Esc), and Image entry actions (⌘B cutout, ⌘S save). Modifier glyphs adapt to the running OS via the new `IS_MAC` helper in `core/frontend/src/lib/platform.ts`. — *#feat(ui)*
- The platform helper also exposes a `shortcut(...keys)` formatter so any future shortcut-rendering site can stay consistent without re-detecting macOS each time.

## [0.10.6] — 2026-05-09

### Changed — Accessibility banner is now collapsible

- **The Settings tab's Accessibility-required banner collapses to a single warning row by default.** When the macOS Accessibility permission is missing, the user sees a sticky amber-bordered bar with `⚠ Accessibility access required (macOS)` + the primary `Open System Settings` button + a chevron toggle. The full step-by-step walkthrough, the cdhash explanation, and the secondary buttons (Quit Inspector Rust / Force re-grant / Try system prompt / Re-check) only appear when the chevron is expanded. — *#chore(ui)*
- **Granted state is fully hidden** — when Accessibility is OK, no banner renders at all (previously the whole block was always present, which made the settings page feel cluttered for users who'd already granted). The `Restart now` prompt for the just-granted edge case still surfaces inside the Text-expander section as before.
- The collapsed bar stays prominent (amber border + warning icon + primary action button visible at all times), so the problem state is impossible to miss while occupying just one row of vertical real estate. — *#fix(ui)*

## [0.10.5] — 2026-05-09

### Fixed — Modals overflowing the popup window

- **About dialog** is now bounded to `max-h-[calc(100vh-2rem)]` and uses a three-row layout (sticky header / scrollable body / sticky footer). The natural height (~700 px) exceeded the 500-px-tall popup on the previous release, which clipped both the rounded top corners and the bottom credit line off-screen. The body now scrolls inside the modal, both sticky sections stay visible, the rounded `rounded-xl` corners are guaranteed visible. — *#fix(ui)*
- **Color picker dialog** gets the same `max-h-[calc(100vh-2rem)] overflow-y-auto` safety net so its rounded corners survive on small popup heights too. The picker is more compact (~450 px) so scrolling rarely triggers, but the constraint costs nothing and matches the About-dialog treatment.

## [0.10.4] — 2026-05-09

### Changed — UI consistency pass on modals

- **About dialog and Color picker dialog now share `rounded-xl` corners** (12 px instead of 8 px) for a softer, more macOS-native look. Inner cards inside the About dialog (identity block, workflow pitch) bumped to match. Establishes the visual hierarchy: modals = `rounded-xl`, inline cards/strips = `rounded-lg`, inputs/buttons = `rounded` / `rounded-md`. — *#chore(ui)*

### Added — Restore-defaults inline confirm

- **Snippets sidebar's "Restore defaults" icon now uses a two-step inline confirm**, matching the pattern History's "Clear all" introduced in v0.6.1. First click on the `RotateCcw` icon → toolbar row swaps to `Restore defaults? Yes / Cancel` in red; second click on `Yes` actually re-imports the bundled AI-prompt templates. Previously a single misclick would silently overwrite all default-abbreviation snippets — destructive without confirmation. — *#feat(snippets)*

## [0.10.3] — 2026-05-09

### Added — History time chip is now interactive

- **Hover the relative-time chip** (`just now`, `1h ago`, `3d ago`) on any history row → tooltip shows the absolute timestamps for both `Captured` and `Last used` (or `Captured: ... · (never re-used since)` when the entry hasn't been pasted again). — *#feat(history)*
- **Click the chip** → toggles the chip text in place between relative (`1h ago`) and absolute (`9 May 2026, 06:41:05`) display. `stopPropagation` so the click doesn't double-fire the row-select handler. Per-row state, so different rows can be in different display modes simultaneously.
- New `formatAbsolute(unixMs)` helper in [`core/frontend/src/lib/format.ts`](./core/frontend/src/lib/format.ts) using `Intl.DateTimeFormat` with the user's locale — matches Finder / Mail formatting muscle memory.

### Fixed — Snippets sidebar toolbar layout

- **Three sidebar actions are now icon-only.** `+ New Snippet`, `Import`, and `Restore defaults` previously wrapped two-line in the ~40 % sidebar column, with `Restore defaults` spilling outside the section. Replaced with three 28×28 icon buttons (`Plus`, `Upload`, `RotateCcw`) carrying the labels in `title` tooltips and `aria-label`s. — *#fix(snippets)*

## [0.10.2] — 2026-05-09

### Fixed — CI build on Linux runners

- **`ocr.rs` and `region_picker.rs` now have catch-all stubs for non-macOS / non-Windows targets.** Both modules were `#[cfg]`-gated for macOS + Windows but never declared a fallback impl, which made the `pub fn recognize` / `pub fn capture` wrappers fail to resolve their delegated `recognize_impl` / `capture_impl` symbol on Linux. The release CI runs on `ubuntu-latest` and broke as a result. The new stubs return `"OCR is not implemented on this platform"` / `"region capture is not implemented on this platform"`. — *#fix(ci)*
- Cleaned up the unused `anyhow::Context` import in `region_picker.rs` — only the macOS impl uses it, so it's now `#[cfg(target_os = "macos")] use anyhow::Context;`. Silences the `unused_imports` warning on Linux/Windows builds.

### Changed — README badge wall

- Doubled the badge set with grouped sections (Status / Platforms / Stack / Security / Quality / Community). Adds Linux planned, x86_64, ONNX Runtime, Apple Vision, U²-Net, AES-256-GCM, OS keychain, local-first, no-telemetry, offline, power-user, keyboard-first, Prettier, vitest count, contributors, forks, watchers, closed issues, PRs open, commit activity, lines-of-code. Test-count badge updated 98 → 107 (recolor + cutout + cutout_ml).

## [0.10.1] — 2026-05-09

### Added — Save image entry to Downloads

- **New "Save to Downloads" button + `Cmd/Ctrl+S` shortcut** below the cutout button on every image entry. Writes the selected entry's PNG bytes unchanged to `~/Downloads/inspector-rust-image-<ts>.png`. Companion to recolor — clicking a recolor swatch creates a new history entry with the tinted image; this lets the user grab that entry as a real file on disk without going through cutout (which would transform it). Same UX shape as the cutout button (busy state, saved-filename feedback, error toast). — *#feat(image)*
  - **IPC:** `save_image_entry_to_downloads(id) → path`. UI in `SaveImageButton` inside [`PreviewPanel.tsx`](./core/frontend/src/components/PreviewPanel.tsx).
  - Workflow: select image → recolor swatch → ↑ to the new tinted entry → `Cmd+S` → done.

## [0.10.0] — 2026-05-09

### Changed — Cutout switched from chroma-key to ML

- **U2Netp ONNX model now drives the cutout pipeline** (`cutout_ml.rs`). Cross-platform via the `ort` crate (ONNX Runtime, statically linked). Same architecture as Python's `rembg`, no Python dependency. — *#feat(cutout)*
  - **Why the switch.** The v0.8.0 chroma-key approach (corner-sampled background colour) only worked on truly uniform backgrounds. Real photos — airplane in gradient sky, person against cluttered background, anything where subject and background share colours — produced cutouts that left most of the background intact. Subject segmentation is the right tool; chroma-key is the wrong one.
  - **Pipeline:** decode any input format (PNG / JPEG / WebP / GIF / BMP) → resize to 320×320 → ImageNet-normalise → run U2Netp inference → resize the resulting saliency mask back to the original dimensions → apply as alpha on the original RGB → encode as PNG. ~1–4 s on CPU for a typical-size photo.
  - **Bundled artifacts:** [`core/rust-lib/models/u2netp.onnx`](./core/rust-lib/models/u2netp.onnx) (4.5 MB, Apache-2.0). The ONNX Runtime native library is statically linked via `ort`'s `download-binaries` feature, growing the release binary from ~12 MB to ~40 MB.
  - **Deps added:** `ort = "2.0.0-rc.12"` + `ndarray = "0.17"` (workspace); pulled into `core/rust-lib`. We tried `tract-onnx` first (pure Rust, no FFI) but it can't run U2Net's `Resize` ops with `pytorch_half_pixel` correctly; ort handles them natively.
  - **Old chroma-key code** in `cutout.rs` is kept around (marked `#![allow(dead_code)]`) as a future fast-path for known-uniform-background inputs.
  - **Tests:** 3 unit tests in `cutout_ml::tests` cover the smoke path (synthetic input → valid PNG out), oversize rejection, and corrupt-input rejection.

## [0.9.0] — 2026-05-09

### Added — Screen-region OCR (macOS)

- **`Cmd+Shift+O` triggers an interactive screen-region picker.** Drag a marquee over any text on screen, Inspector Rust runs Apple Vision OCR on the selection, writes the recognized text to the system clipboard, and pushes it into history. The source PNG is kept as a separate image entry so the user can re-OCR a different region without rescreenshotting. Tray menu also exposes an **OCR Region (⌘⇧O)** entry for discoverability. — *#feat(ocr)*
  - **Region picker** ([`region_picker.rs`](./core/rust-lib/src/region_picker.rs)) shells out to `/usr/sbin/screencapture -i -x -t png`, the same binary backing Cmd+Shift+4 — battle-tested marquee UX (Esc cancels, Space drags the rect, etc.) without reinventing an `objc2` overlay window. Captured PNG read from a temp file then deleted.
  - **OCR engine** ([`ocr.rs`](./core/rust-lib/src/ocr.rs)) uses Vision's `VNRecognizeTextRequest` (accuracy=Accurate, `usesLanguageCorrection=true`) via raw `objc2` `msg_send`. Joins one `\n` between observations (Vision returns one observation per visual line). Empty results are surfaced as `OcrResult { chars: 0 }` rather than an error so the UI can differentiate "engine ran but found nothing" from "engine failed".
  - **Build** — new `core/rust-lib/build.rs` emits `cargo:rustc-link-lib=framework=Vision` on macOS so the framework is linked. No new crate dependencies.
  - **IPC:** `ocr_region() -> { text, cancelled, chars }`. Both the global shortcut and the tray menu route through the shared `commands::run_ocr_pipeline(app)` helper, which dispatches the screencapture wait to a worker thread.
  - **Watcher integration:** the OCR pipeline calls `mark_self_write` before writing, so the clipboard watcher doesn't double-capture the result as a fresh user copy.
  - **Windows:** stubbed — both `region_picker::capture` and `ocr::recognize` return "not yet implemented on Windows" so the workspace still builds. Implementation will use `Windows.Media.Ocr` + a snipping overlay in a follow-up release.

## [0.8.0] — 2026-05-09

### Added — Image cutout / Freistellen

- **Background-removal action** in the image preview pane. Selecting an image entry shows a "Cut out background" button (plus `Cmd/Ctrl+B` shortcut); clicking it chroma-keys the image and saves the transparent PNG to `~/Downloads/inspector-rust-cutout-<timestamp>.png`. — *#feat(image)*
  - **Algorithm.** Sample the four corners of the image (8×8 patches per corner, median per channel — robust to subject pixels bleeding into the corner regions), treat that as the background colour, and replace each pixel with `alpha = 0` if its colour is within 30 RGB units of the background, `alpha = original` if beyond 50 units, with linear feathering in the band between (smooth cutout edge).
  - **Sweet spot.** Subjects on uniform backgrounds — sky, studio backdrops, solid logo fields. Cluttered / busy backgrounds hit the limit of chroma-keying; pro-grade results would need ML (rembg / U2Net), which is out of scope for a clipboard utility.
  - **Bounds & safety.** Hard cap at 16 megapixels. Output goes to `~/Downloads` (or `$HOME` if that doesn't resolve); the source history entry is left untouched.
  - **Module:** [`core/rust-lib/src/cutout.rs`](./core/rust-lib/src/cutout.rs) (~210 LOC). 5 unit tests cover background detection, subject preservation, oversize rejection, the all-background degenerate case, and transparent-corner handling.
  - **IPC:** `cut_out_image_entry(id) → saved_path`. Frontend wrapper in [`ipc.ts`](./core/frontend/src/lib/ipc.ts), UI in `CutoutButton` inside [`PreviewPanel.tsx`](./core/frontend/src/components/PreviewPanel.tsx).

### Added — About dialog + footer credit

- **About dialog** behind a button in **Settings → About**. Shows version, developer, license, year, target-audience pitch, and a tabular tech-stack overview (Tauri 2 / Wry / Rust / SQLite + AES-256-GCM / React 19 / TypeScript 5 / Vite 7 / Tailwind v4 / `image` 0.25). Esc / backdrop / X all close. — *#feat(ui)*
- **Author credit** ("made with ♥ by Martin Pfeffer") added to the popup footer next to the version chip and entry counter. — *#feat(ui)*

### Changed — Documentation

- **README rewrite.** Subtitle now reads "The keyboard-first clipboard toolkit for power users — Windows 11 & macOS"; new **Workflow** section frames the `Ctrl+Shift+V → type → Enter` loop; **Features** section reorganised by theme (Clipboard core / Text expander / AI prompts / Calculator / Color tools / Image tools / Notes / Backup / Plain-text paste / Tray + multi-monitor) with each block tightened to a scannable header + 3–6 bullets. Encryption (v0.6.0) promoted from "Limitations" into the Clipboard core feature list where it belongs.
- **Tauri bundle metadata** (`copyright`, `shortDescription`, `longDescription`) updated to drop the `celox.io` chatter and reflect the broader feature set / power-user audience. Bundle id stays `io.celox.inspector-rust` — that's a stable technical identifier the keychain & TCC depend on.
- **Snippet example signatures** anonymised to use `Your Name` / `https://example.com` placeholders so they're useful as templates for any user.

## [0.7.0] — 2026-05-08

### Added — Image recolor

- **Recolor toolbar in the image preview pane.** Selecting a mostly-grayscale image entry (logo, icon, silhouette) reveals a row of 9 preset swatches plus a hex input below the preview. Clicking a swatch or pressing Enter on a hex tints the image and stores the result as a new history entry — the original stays put. — *#feat(image)*
  - **Algorithm.** Decode PNG → for each RGBA pixel, replace RGB with `lerp(target, white, BT.601_luminance)`, preserve alpha → re-encode. Equivalent to ImageMagick's `+level-colors target,white`. Pure Rust via the `image` 0.25 crate (PNG-only feature set, no other format codecs pulled in).
  - **Photo guard.** Chromaticity sampling (`max((max-min)/max)` over up to 4096 opaque pixels) gates the UI: ≥ 0.12 hides the toolbar so saturated photos can't get accidentally tinted into Photoshop disasters.
  - **Bounds.** Hard cap at 16 megapixels to keep the synchronous recolor on the UI thread responsive on slower hardware.
  - **Module:** [`core/rust-lib/src/recolor.rs`](./core/rust-lib/src/recolor.rs) (~140 LOC). 6 unit tests cover dark→target mapping, white→white anchor, alpha preservation, oversize rejection, and chromaticity probe edges (pure-grayscale → ~0, pure-red → > 0.9).
  - **IPC:** `recolor_image_entry(id, hex) → new_id`, `image_chromaticity(id) → 0..1`. Frontend wrapper in [`core/frontend/src/lib/ipc.ts`](./core/frontend/src/lib/ipc.ts); UI in `RecolorToolbar` inside [`PreviewPanel.tsx`](./core/frontend/src/components/PreviewPanel.tsx).
  - **Deps added:** `image` 0.25 with `default-features = false, features = ["png"]` (avoids BMP/GIF/HDR/EXR/etc. baggage).

### Fixed — Clipboard capture priority

- **Image-before-files in the watcher.** macOS puts both the bitmap *and* the file path on the pasteboard when you copy an image file (PNG / JPG / HEIC) from Finder or use "Share → Copy Image" in many apps. The previous priority order (`files → image → …`) meant Inspector Rust stored only the path — users would see `/Users/.../foo.png` in history instead of the actual picture. Order is now `image → files → html → rtf → text`; pure file copies (PDFs, ZIPs, …) still capture as Files exactly as before. — *#fix(watcher)*

## [0.6.1] — 2026-05-07

### Fixed

- **Clear all confirmation** — replaced unreliable `window.confirm` (silent in Tauri's WebView2) with an inline "Delete N clips? Yes / Cancel" prompt in the history toolbar. — *#fix(ui)*
- **Bookmark visual feedback** — clicking the bookmark icon now shows a filled `BookmarkCheck` icon in accent color for 1.5 s so the user can see the note was saved. — *#fix(ui)*
- **Color picker modal height** — reduced SVPicker height (`h-44 → h-32`), swatch height (`h-16 → h-10`), and tightened margins so the modal fits inside the 500 px popup on Windows without scrolling. — *#fix(color-picker)*

## [0.6.0] — 2026-05-06

### Added — At-rest encryption for sensitive content

- **The SQLite database now encrypts every sensitive content field with AES-256-GCM.** Closes the long-standing "Unencrypted storage" limitation row in the README — passwords, tokens, snippet bodies, and note bodies are no longer readable to anyone who can `cat` the DB file. — *#feat(security)*
  - **Encrypted columns:** `entries.content_text`, `entries.content_data`, `snippets.body`, `notes.content_text`, `notes.content_data`. **Not encrypted:** timestamps, content-type tags, dedup `hash`, snippet abbreviations, note titles/categories — those are metadata that doesn't reveal clipboard content.
  - **Storage format.** Each encrypted value is stored as TEXT prefixed with `v1:` followed by base64 of `12-byte random nonce ‖ ciphertext+tag`. Legacy plaintext rows (no `v1:` prefix) are detected on read and returned as-is, then re-encrypted in place by the migration step at next startup. The migration is idempotent — already-encrypted rows are skipped.
  - **Key storage.** Per-install random 256-bit key kept in the **OS keychain** (macOS Keychain / Windows Credential Manager / Linux Secret Service) under service `io.celox.inspector-rust`, account `history-db-key-v1`. Falls back to a 0600 keyfile (`<data-dir>/.dbkey`) if the keychain is unavailable so the app stays usable instead of crashing. The fallback is strictly weaker — file-system access gets you the key — but matches the previous threat model floor.
  - **Roundtrip-safe across paths.** `save_from_clip` (Notes ← Clipboard) passes the already-encrypted ciphertext straight into the notes row instead of decrypt-then-reencrypt — same key, same scheme, ~free. `append_imported` from a JSON backup re-encrypts on the way in (backups stay plaintext for portability).
  - **Module:** [`core/rust-lib/src/crypto.rs`](./core/rust-lib/src/crypto.rs) (~280 LOC). 6 unit tests cover roundtrip, legacy plaintext passthrough, empty strings, fresh-nonce-per-encrypt, tampered-ciphertext rejection, wrong-key rejection.
  - **Deps added:** `aes-gcm` 0.10, `rand` 0.8, `keyring` 3 (cross-platform OS-keychain crate).

### Why 0.6.0

This is a feature with security implications and a one-time data migration on first launch — not a bug fix. Per `docs/RELEASING.md`'s 0.x.0-vs-0.x.y rule, that earns a minor bump.

## [0.5.2] — 2026-05-06

### Added — System-wide screen color picker (eyedropper)

- **The Color picker modal now has a "Pick from screen" button** that lets you sample a color from anywhere on the desktop, not just inside Inspector Rust's own UI. The picked hex is automatically inserted into the modal — ready to copy as HEX / RGB / HSL. — *#feat(colors)*
  - **macOS:** uses Apple's own `NSColorSampler` (AppKit, 10.15+) — the same magnifier-loupe used by Pages, Keynote, and Sketch. Clicking outside the loupe cancels.
  - **Windows:** spawns a fullscreen layered overlay; click anywhere on screen to sample (`GetPixel` on the desktop DC). Press Esc to cancel.
  - **Async architecture.** The `pick_screen_color` IPC returns immediately; the result arrives later via the `color-picked` Tauri event with `string | null` payload. Keeps the UI responsive while the user is targeting their click.
  - New module `core/rust-lib/src/screen_picker.rs` (≈180 lines, fully `#[cfg(target_os = …)]`-gated). Adds `objc2` 0.6 + `block2` 0.6 as macOS-only deps for the Objective-C runtime calls; Windows reuses the existing `windows` 0.61 crate with extra features (`Win32_UI_WindowsAndMessaging`, `Win32_Graphics_Gdi`, `Win32_UI_Input_KeyboardAndMouse`).
  - **Tahoe quirk worth knowing.** macOS Tahoe's `NSColorSampler` only renders its loupe when the calling app is a *Regular* (Dock-visible) NSApplication. Inspector Rust normally runs as `Accessory` (Dock-hidden tray app), so the picker briefly promotes the activation policy to Regular while the loupe is up, then demotes back 500 ms after the popup is restored. The popup itself stays visible during the pick — hiding it kills the loupe rendering ("no key window → no loupe").

### Docs

- README tagline updated to "Windows 11 & macOS"; previously said Windows 11 only.
- New / refreshed badges: separate Windows / macOS / Apple Silicon platform badges, plus Vite 7, ESLint flat-config, Vitest 3, cargo-test count, last-commit, repo-size, code-size, top-language.
- `docs/colors.md` rewritten end-to-end to describe the v0.5.x custom HSV modal, the click-to-select UX, and the screen eyedropper. The old "OS-native NSColorPanel / Win32 ChooseColor / GTK ColorChooser" copy was outdated since v0.5.0.

## [0.5.1] — 2026-05-06

### Fixed — Accessibility prompt fired on every paste

- **The actual root cause of "permission keeps re-prompting" is finally identified and fixed.** `enigo`'s `Settings::default()` ships with `open_prompt_to_get_permissions = true` on macOS — meaning every `Enigo::new()` call internally invokes `AXIsProcessTrustedWithOptions` *with the prompt option enabled*. So **every paste action on an untrusted process fired the standard "Inspector Rust would like to control this computer" dialog as a side effect** — even though we just wanted to silently fall back. — *#fix(macos)*
  - **Fix:** new `enigo_settings()` helper in `paste.rs`, `expander.rs`, and `text_field/windows.rs` constructs `Settings { open_prompt_to_get_permissions: false, ..Settings::default() }`. Every `Enigo::new()` now uses it. enigo silently returns `NoPermission` when the process is untrusted; the dialog never fires as a paste-time side effect.
  - **Plus AX guard at the top of every paste IPC.** `paste_entry`, `paste_entry_formatted`, `paste_text`, `paste_snippet`, `paste_note`, `paste_note_formatted` all start with `require_accessibility()?` — short-circuits before even touching enigo and returns the structured `ax.permission_denied` error string to the frontend.
  - **Frontend toast.** `App.tsx` catches paste errors and renders an amber sticky banner: *"Paste failed — macOS Accessibility access not granted. Open the Settings tab and click Force re-grant…"* with an **Open Settings** button. Auto-dismisses after 8 s. The user finally has clear feedback instead of a silent failure or a recurring system dialog.
- **Live-debug methodology** documented in the commit history (kept in `git log` rather than the codebase): a temporary background AX-poller revealed that `AXIsProcessTrusted()` does *not* cache per-process on Tahoe — it re-queries TCC on every call. So our SettingsPanel polling has always been correct; the `ax.permission_denied` toast is the right user-facing complement.

### Changed — Color picker UX

- **Modal opens in a "no selection yet" state.** v0.5.0 default-filled the picker with `#3366FF` so the toolbar-button click felt like it had already selected a color. Now the modal opens with: empty hex input, dashed-border placeholder swatch reading "Click in the picker above (or type a hex) to select a color", and Copy disabled. **The first click in the SV picker is the selection** — matching the user's mental model of "1st click opens, 2nd click selects". — *#fix(colors)*
  - SV-picker crosshair indicator hidden until first click.
  - Hue-slider drag and hex-input typing also count as "selection" once the user engages with them.
  - Closing & re-opening the modal resets to the no-selection state.

## [0.5.0] — 2026-05-05

### Added — 25 default AI prompt snippets, working color picker

- **Bundled default snippet library — 25 curated AI prompts.** First-launch seeds your snippet table with `ai*`-prefixed prompts covering programming (`aiplan`, `aireview`, `airefactor`, `airegex`, `aisql`, `aitest`, `aimigration`, `aibench`), web/frontend (`aithumb`, `aimobile`, `aia11y`, `aiseo`, `aicomponent`), IT security (`aithreat`, `aipentest`, `aiauth`, `aigdpr`), business workflows (`aibrief`, `airfp`, `aiokr`, `aichange`), data analysis (`aidataq`, `aiml`, `aidashboard`), and architecture (`aiapi`). Each prompt is a structured, opinionated brief — sections, bullets, output-format directives — written to be handed straight to an LLM without further massaging. Type the abbreviation in the search field, press Enter (or use the text expander), get the full prompt. — *#feat(snippets)*
  - **Idempotent seeding.** Tracked via `seed.default_snippets_v1` in the settings table. Runs once on first install; user-deleted prompts stay deleted on subsequent launches.
  - **Restore defaults button** in the Snippets-tab sidebar (rotate-counter-clockwise icon, next to Import). Re-imports all 25 prompts, upsert-by-abbreviation — your custom snippets with different abbreviations are untouched, but a deleted/edited `aiplan` *is* reset to the bundled version.
  - Embedded via `include_str!` so no external file is needed at runtime.
  - 3 new Rust unit tests (`embedded_json_parses_and_has_25_prompts`, `maybe_seed_inserts_on_first_run_and_skips_after`, `restore_defaults_re_imports_explicitly`).
- **Working cross-platform color picker.** v0.4.0's HTML5 `<input type="color">` was unreliable in WKWebView (Tauri's macOS renderer) — the OS picker often didn't open, and even when it did, `navigator.clipboard.writeText` got blocked because the `change` event fires outside the user-gesture context. Replaced with a **custom modal** that runs entirely in the WebView. — *#fix(colors)*
  - Hue slider + 2D saturation/value picker + live hex input + format tabs (HEX/RGB/HSL) + WCAG-readable preview swatch + Copy button.
  - Clipboard write goes through `@tauri-apps/plugin-clipboard-manager`'s `writeText` (no browser-API restrictions).
  - Esc / backdrop-click closes; copy feedback flashes "Copied!" for 2s.
  - Capabilities updated: `clipboard-manager:allow-write-text` added to both `macos/src-tauri/capabilities/default.json` and `win/src-tauri/capabilities/default.json`.

### Why 0.5.0 (not 0.4.3)

The 25-prompt seed is a real new feature surface, AND first-run behavior changes (new users automatically get a populated snippet library — that's an opinion, not a fix). Bumping minor signals it.

### Tests

`cargo test --workspace`: **84 → 87 green** (+3 seed). `pnpm test`: **77 → 85 green** (+8 HSV/HSL/hex helpers).

## [0.4.2] — 2026-05-05

### Fixed

- **No more duplicate history entries from plain-text paste.** v0.4.0's plain-text-paste downgrade for HTML / RTF clips was leaking back into the watcher: Inspector Rust wrote the plain-text version of an HTML clip to the OS clipboard → the clipboard watcher saw the change → recorded a *new* Text-type entry `just now`, sitting next to the original HTML clip from earlier. Hash-based dedup didn't catch it because `hash(Html, "<p>foo</p>") ≠ hash(Text, "foo")`. — *#fix(watcher)*
  - **Fix:** `WatcherState` gets a one-shot `self_written: Mutex<Option<String>>` fuse holding the SHA-256 of the most recent payload we wrote ourselves. The watcher checks this hash before storing and consumes-and-skips any matching event. Every paste IPC (`paste_entry`, `paste_entry_formatted`, `paste_text`, `paste_snippet`, `paste_note`, `paste_note_formatted`) calls `watcher.mark_self_write(content_type, payload)` immediately before triggering the OS clipboard write. Net effect: pasting from history never creates a duplicate entry, regardless of the plain-text setting.
- **Macros prompt no longer fires as an unwanted side effect.** When `expand_at_cursor` (hotkey trigger) or `diagnose_at_cursor` (Test button) call `AXUIElementCopyAttributeValue` on the system-wide element while Inspector Rust is **untrusted** (typical post-rebuild stale-cdhash state), macOS triggers the standard "would like to control this computer" prompt as a side effect — even when we just want to silently fall back to the clipboard path. — *#fix(macos)*
  - **Fix:** both functions now check `accessibility_granted()` *before* calling any AX function. When `false`, they go straight to the clipboard fallback (or return an empty diagnose result), and the macOS prompt isn't triggered as a no-op cost. The Settings panel's amber banner + **Force re-grant** button remain the right place to surface the underlying permission issue.

## [0.4.1] — 2026-05-05

### Changed

- **`paste_note` now respects `paste.plain_text_only`.** v0.4.0 added the plain-text-paste toggle for clipboard history, but notes (a separate paste path via `paste_note`) kept their old behaviour — HTML / RTF notes always pasted with formatting. The user's original ask was "always plain text in all OSes" which implicitly covers notes too. Now: HTML / RTF notes get downgraded to their plain-text preview when the toggle is on; image / files notes remain unaffected. — *#fix(paste)*
- New `paste_note_formatted` IPC command mirrors `paste_entry_formatted` — bypasses the setting and uses the note's original content type. Wires up symmetrically; the NotesPanel UI doesn't surface a Shift+click override yet but the IPC is ready when we add one.

### Docs

- `docs/notes.md` paste-behaviour table updated to call out which content types respect the plain-text-only toggle and which are unaffected.

## [0.4.0] — 2026-05-05

### Added — Plain-text paste, hex color preview, color picker

- **Plain-text paste mode (default on).** Settings → Paste section gets a new toggle. When on, HTML and RTF clipboard entries are stripped to their plain-text preview at paste time — so copy-from-Word / browser / mail and paste-into-anything no longer leaks the source app's font / colour / hyperlink styling. The original formatted content is preserved in the history (preview pane still renders it; the type icon still shows HTML / RTF), only the *paste action* downgrades. Image / Files entries are unaffected. — *#feat(paste)*
  - **Per-row override:** hold <kbd>Shift</kbd> while pressing <kbd>Enter</kbd> in the popup to paste *with* original formatting, regardless of the toggle. New IPC `paste_entry_formatted` bypasses the setting; `useKeyboardNav` forwards `event.shiftKey` to the activate handler.
  - Backend: `paste.plain_text_only` setting key (default `true`); `paste_entry` reads it and routes Html / Rtf entries to `paste::paste_text(content_text)`. `paste_entry_formatted` always uses `paste::paste_entry` for original-content-type behaviour.
- **Inline hex color preview** in the search input — Alfred-style. — *#feat(colors)*
  - Type `#3366FF` (or `3366FF`, `#abc`, `#abcdef12`, …) and a color row appears as the top list item with a swatch + hex + RGB summary. Press <kbd>Enter</kbd> to paste the canonical `#RRGGBB` (uppercase) into the previously focused app.
  - Heuristic: 3 / 4-digit forms require the `#` prefix (too ambiguous with search otherwise — `abc`, `f00d`, …); 6 / 8-digit forms accept either form.
  - Preview pane shows a full 128 px swatch with the hex overlaid (foreground auto-picked black/white via WCAG luminance for readability), plus copy-to-clipboard buttons for hex / `rgb(…)` / `hsl(…)` strings.
  - Pure frontend (`core/frontend/src/lib/colors.ts`); 24 vitest cases covering valid / invalid / canonicalisation / RGB-HSL conversion / readable-foreground.
- **OS-native color picker** — new "Color picker" button in the History tab's toolbar. Opens an `<input type="color">` which Tauri renders via the OS-native picker (NSColorPanel on macOS, Win32 ColorDialog on Windows, GTK ColorChooser on Linux). The chosen hex (uppercase) is written to the system clipboard via the Web Clipboard API; the watcher captures it as a fresh history entry within the next event tick. — *#feat(colors)*

### Changed

- `App.tsx` activate handler: signature changes to `activate(i, shiftKey)`. Color-row activation pastes the canonical hex via the existing `paste_text` command. Calc-row activation unchanged.
- `useKeyboardNav.onEnter` callback signature is now `(shiftKey: boolean) => void`.
- `HistoryItem` and `PreviewPanel` learn a fourth row kind (`color`) alongside clip / snippet / calc.
- `ListEntry` discriminated union gains `{ kind: "color"; data: ColorEntryView }`.

### Tests

`pnpm test`: **53 → 77 frontend** (+24 colors tests). `cargo test --workspace`: 84 unchanged (paste-plain-text logic exercises through existing paste tests; the wiring is straightforward enough that integration testing is overkill here).

### Why 0.4.0 (not 0.3.2)

Plain-text-paste-by-default is a **behaviour change**: clipboard entries that *used* to paste with formatting now arrive as plain text, by default, without the user opting in. That's a semver-meaningful flip. Two new user-facing features (hex preview, color picker) compound it. Bumping minor signals the change.

## [0.3.1] — 2026-04-29

### Fixed

- **macOS Accessibility prompt loop after rebuilds.** Common state after a real source-change install: the toggle in System Settings → Accessibility shows Inspector Rust as **enabled**, but Inspector Rust still asks for permission on every hotkey press. Cause: the toggle's underlying TCC entry is bound to the *previous* binary's cdhash; the new build has a different cdhash and is treated as a new app. The toggle UI just reports the bundle id, which masked the discrepancy.
  - **Fix:** new **Force re-grant (clear stale)** button in the amber Accessibility banner. Shells out to `tccutil reset Accessibility io.celox.inspector-rust` + `tccutil reset PostEvent io.celox.inspector-rust` (no sudo needed for the user's own bundle), then fires `AXIsProcessTrustedWithOptions(prompt: true)` so macOS re-adds Inspector Rust to the Accessibility list with the *current* cdhash. Toggling on again creates a TCC entry that matches what the running process actually is. — *#fix(macos)*
  - The legacy "Try system prompt" button stays as a secondary option (for the rare cases where the entry is sane and just needs a re-prompt).
- New IPC command `force_reset_and_request_grant` (macOS-only meaningful behaviour; no-op elsewhere). Backend in [`core/rust-lib/src/expander.rs`](./core/rust-lib/src/expander.rs); wrapper in [`core/frontend/src/lib/ipc.ts`](./core/frontend/src/lib/ipc.ts).

## [0.3.0] — 2026-04-28

### Added — Accessibility-first text expander

- **The text expander now reads the focused field directly via the OS accessibility layer** instead of synthesising `Cmd/Ctrl+Shift+←` + `Cmd/Ctrl+C` as the *primary* path. macOS uses **`AXUIElement`** (ApplicationServices), Windows uses **`IUIAutomation`** (UIAutomationCore). Same Accessibility permission already required for paste; no new permission added. Native FFI — no objc2/winRT macros needed. — *#feat(expander)*
  - **Why it matters:** the keystroke approach works in 90 % of apps but breaks in terminals (iTerm2, kitty, gnome-terminal — they reinterpret `Cmd/Ctrl+Shift+←` as pane-switch / mark-selection), web apps with custom keyboard handlers (Google Docs, online IDEs), and password fields. The accessibility approach succeeds wherever the focused element exposes its value to assistive tech — which is essentially every text field a screen reader can read.
  - **No more clipboard touch on the happy path.** When AX/UIA succeeds the user's clipboard is left completely untouched and there's no visible selection flicker.
  - **Clipboard fallback retained.** When the focused element doesn't expose the necessary attributes (rare native Carbon, Java/Swing without AccessBridge), Inspector Rust falls back to the previous keystroke + clipboard roundtrip seamlessly.
- **`text_field` module** — new abstraction in [`core/rust-lib/src/text_field/`](./core/rust-lib/src/text_field/):
  - `mod.rs` — `FieldAccess` trait + `CapturePath { Ax, Uia, Clipboard }` enum + UTF-16 ↔ char-index helpers + the platform-agnostic `word_start_before_cursor` algorithm. 7 unit tests covering ASCII, German umlauts, emoji (supplementary plane), cursor past end, whitespace-only.
  - `macos.rs` — raw FFI to `AXUIElementCreateSystemWide` / `AXUIElementCopyAttributeValue` / `AXUIElementSetAttributeValue` for the three attributes that matter: `AXFocusedUIElement`, `AXValue`, `AXSelectedTextRange`. UTF-16 helpers because AX reports cursor positions in UTF-16 code units. 3 unit tests.
  - `windows.rs` — `windows` crate bindings to `IUIAutomation`, `IUIAutomationTextPattern`, `IUIAutomationTextRange`. Uses UIA for the *read* (reliable) but deliberately uses Backspace×N + `enigo.text(body)` for the *write*, because UIA's `IUIAutomationTextEditPattern2::Replace` is patchily implemented across real-world Windows controls.
- **`Capture path` row in the Diagnose UI** — Settings → *Text expander* → Diagnose now shows whether the run used `macOS AX (clean — no clipboard touch)`, `Windows UIA (clean — no clipboard touch)`, or fell back to the `Clipboard fallback` path. Lets you tell at a glance whether the app you're testing in has working accessibility.

### Changed

- `expander::expand_at_cursor` and `expander::diagnose_at_cursor` now try AX/UIA first; the legacy clipboard roundtrip is the second-choice fallback. The fallback path can also be invoked with prefetched abbreviation+body so the lookup isn't repeated when AX read succeeded but AX replace didn't.
- `core/rust-lib/Cargo.toml` — added `windows = { version = "0.61", features = ["Win32_Foundation", "Win32_System_Com", "Win32_UI_Accessibility"] }` as a `target.'cfg(target_os = "windows")'` dependency. macOS / Linux builds don't pull it in.
- **`DiagnoseResult`** gains a `path: "ax" | "uia" | "clipboard"` field. Frontend `ipc.ts` interface updated to match.

### Why bump to 0.3.0

This is a real architecture change for the expander — the keystroke path is no longer the default. Bumping the minor signals that the failure modes (and therefore the user-visible behaviour) shift. The fallback path keeps full backward compatibility — every app that worked in 0.2.x still works in 0.3.0, just often via a cleaner mechanism.

### Tests

`cargo test --workspace`: **74 → 84 green** (+7 word-boundary, +3 UTF-16). `pnpm test`: 53 unchanged.

## [0.2.12] — 2026-04-28

### Changed

- **Backup Export / Import moved to the Settings tab.** Lived under the Notes tab's sidebar since v0.2.6, but conceptually belonged with the rest of the app-level configuration. The Notes tab keeps **+ New Note** and **Clear All**; everything backup-related is now under the new **Backup & restore** section in Settings. — *#feat(settings)*
- **Selective export.** Three checkboxes — *Clipboard history*, *Snippets*, *Notes* — let you choose which sections land in the file. All checked by default; unchecking any of them writes an empty array for that section in the JSON. Intended use: share snippets without leaking your clipboard history.
  - Backend: new `backup::ExportOptions { include_history, include_snippets, include_notes }` with `::all()` / `::default()` constructors. Both `export_backup` and `save_backup_to_file` IPC commands take three optional flags (default `true`). Existing callers stay backward-compatible.
  - Frontend: `BackupExportOptions` interface in `ipc.ts`. `exportBackup()` / `saveBackupToFile(path, opts)` accept the same fields.
  - 3 new Rust unit tests (`export_with_only_snippets…`, `export_with_all_off…`, `export_options_default…`). Backend total: 71 → **74 green**.

### Fixed

- After an Import, the Notes / Snippets / History tabs now refresh immediately. The Settings panel takes an `onBackupImported` prop from `App.tsx` that re-fires the three list hooks (`refreshHistory`, `refreshSnippets`, `refreshNotes`) once the merge returns.

## [0.2.11] — 2026-04-26

### Fixed

- **Crash on hotkey / Test now: `EXC_BREAKPOINT` from `_dispatch_assert_queue_fail`.** The text-expander dispatched `enigo` work onto a worker thread (`std::thread::spawn` in `register_expander`, plus the IPC handler thread for `trigger_expand_at_cursor` / `diagnose_expand_at_cursor`). On macOS, enigo's `Key::Unicode(...)` mapping calls `TSMGetInputSourceProperty` (Text Services Manager) which **asserts main-thread**. Calling it from any other thread fires a libdispatch assertion and aborts the process with SIGTRAP. Confirmed by three crash reports today: `inspector-rust-2026-04-26-070927.ips`, `…-070931.ips`, etc — all ended at `enigo::macos_impl::keycode_to_string` from a worker thread.
  - **Fix:** all three call sites now dispatch the expand cycle to the main thread via `AppHandle::run_on_main_thread`. The hotkey path is fire-and-forget; `diagnose_expand_at_cursor` ferries the result back through an `mpsc::channel`. The popup is hidden during the cycle, so the ~290 ms main-thread block is invisible to the user.

## [0.2.10] — 2026-04-26

### Fixed

- **macOS Accessibility re-grant loop is finally broken.** Real root cause this time, not symptoms: macOS Tahoe (26.x) binds the TCC Accessibility grant to the tuple `(bundle id, cdhash)`. `scripts/install-macos.sh` previously ran `codesign --force` on every install — even when the user re-installed an *unchanged* binary — which embedded a fresh CMS timestamp into the signature blob and produced a new cdhash. macOS then dropped the prior grant, prompting again. — *#fix(macos)*
  - **Idempotent install.** The script now SHA-256 compares the freshly built binary at `target/release/bundle/macos/InspectorRust.app/Contents/MacOS/inspector-rust` against the currently installed binary at `/Applications/InspectorRust.app/Contents/MacOS/inspector-rust`. If they're identical (and the bundle identifier already matches), the script **skips both `cp` and `codesign`** entirely — your install is preserved verbatim, the cdhash stays stable, and your TCC grant survives. Net effect: rebuilds without source changes never ask you to re-grant.
  - **Cleaner re-sign output.** When source *did* change, the script now prints both old and new SHA-256 prefixes plus the resulting cdhash, with an explicit "TCC grant must be re-given" warning so you know what to expect.
- **Wrong entitlement removed.** `com.apple.security.automation.apple-events` was misleadingly attached "for enigo to simulate paste" but actually covers AppleScript automation (NSAppleEvent / OSAScript), not `CGEventPost`-style synthetic input. Worse, on macOS Tahoe with Hardened Runtime its presence can trigger an unrelated TCC "Automation" prompt and confuse the permission flow. Removed from `macos/src-tauri/entitlements.plist`. The remaining three entitlements (`allow-jit`, `allow-unsigned-executable-memory`, `disable-library-validation`) correctly cover WebKit / Tauri plugin loading.

### Added

- **Auto-restart prompt after grant detected.** The Settings panel's polling loop now distinguishes the false→true transition of `accessibility_granted`. When it fires, an inline emerald-bordered prompt appears: **"Access detected — one more step"** with a **Restart now** button. Click → Inspector Rust spawns a fresh `/Applications/InspectorRust.app` process via `open -n` and exits cleanly. The new instance picks up the just-granted TCC state correctly (the running process couldn't, because macOS caches `AXIsProcessTrusted()` per-process). Total post-grant flow: ~30 seconds, one click. — *#feat(settings)*
  - New `relaunch_app` IPC command in `core/rust-lib/src/commands.rs`.
  - `relaunchApp()` wrapper in `core/frontend/src/lib/ipc.ts`.
- **"Why does this keep happening?" disclosure** in the amber banner of the Settings panel, explaining the cdhash binding in plain language so users understand the constraint instead of feeling gaslit by the OS.

### Changed

- **`[profile.release]`** at the workspace root: `codegen-units = 1`, `lto = true`, `strip = "debuginfo"`, `opt-level = 3`. Won't make Rust release builds fully byte-reproducible, but reduces non-determinism so the SHA-256 idempotency check has a fighting chance for trivial source changes.
- **`scripts/install-macos.sh`** — full restructure with helper functions (`bin_sha256`, `cdhash`, `current_identifier`, `kill_running`, `resign_app`, `reset_tcc`) and clearer printed status. The script's docstring at the top now accurately describes the cdhash binding and how the idempotent path works.
- **`macos/README.md`** "Why the dialog re-appears" section rewritten with the honest truth instead of the previous wishful "Sequoia and earlier accept this; later releases may still re-prompt." Now says: every meaningful rebuild requires re-grant on Tahoe; the script + auto-restart prompt make it bearable; the only permanent fix is an Apple Developer ID.

### Verification recipe

```bash
# 1) idempotent rebuild preserves grant
bash scripts/install-macos.sh        # initial install
# … grant Accessibility once via Settings panel banner …
bash scripts/install-macos.sh        # re-run with no source changes
#   ⇒ prints "Binary unchanged — keeping existing install"
#   ⇒ green banner stays green; Diagnose works without intervention

# 2) source change triggers single re-grant
echo "// touch" >> core/rust-lib/src/lib.rs
bash scripts/install-macos.sh
#   ⇒ prints "Binary changed — full reinstall"
#   ⇒ amber banner appears in Settings tab
#   ⇒ click Open System Settings → enable toggle → switch back
#   ⇒ green "Restart now" prompt appears within 1 s
#   ⇒ one click → app relaunches → Diagnose works
```

## [0.2.9] — 2026-04-26

### Added

- **Accessibility status badge in the Settings panel** — green when Inspector Rust has macOS Accessibility access, amber when it doesn't, with an inline explainer of what to do. Polled once per second while not granted, so the badge flips to green within ~1 s of the user toggling Inspector Rust on in System Settings — no panel reload needed. — *#feat(settings)*
- **`Test now` button** in the Settings panel — runs the full expand-at-cursor cycle without using the hotkey after a 2-second grace period (long enough to switch back to the source app and place the cursor after an abbreviation). Lets you tell whether the *hotkey* is the problem or the *expansion logic* is. Wired through the existing `trigger_expand_at_cursor` IPC.
- **`get_accessibility_status` Tauri command** + `ExpanderConfig.accessibility_granted` field — backed by macOS `AXIsProcessTrusted()` via FFI to `ApplicationServices.framework`. Returns `true` unconditionally on Windows / Linux, where synthetic input is either ungated or gated by a different mechanism.

### Fixed

- **`scripts/install-macos.sh`** — new helper that builds + re-signs Inspector Rust with a stable ad-hoc identifier (`io.celox.inspector-rust`) before copying into `/Applications`. Without an Apple Developer ID, every fresh `pnpm build:macos` produced a *random* identifier (e.g. `inspector-rust-c64f925d…`); macOS TCC then treated the rebuild as a brand-new app and discarded the previous Accessibility grant. The script's stable identifier lets the grant survive across rebuilds (where macOS allows bundle-id matching), and `--reset` runs `tccutil reset` to wipe stale carcass entries when needed.
- **macOS README** — new "Why the dialog re-appears after every rebuild" section explaining TCC binding to code-signature, plus how to use `install-macos.sh`.

## [0.2.8] — 2026-04-26

### Fixed

- **Expander hotkey capture failed for the `^` key on German ISO macOS keyboards.** WebKit reports the top-left key (`^`/`°`) as `event.code = "IntlBackslash"`, but the Tauri `tauri-plugin-global-shortcut` parser (`Shortcut::from_str`) maintains a hand-written allow-list that doesn't include any `Intl…` codes — the captured combo `Alt+IntlBackslash` was rejected with `UnsupportedKey("IntlBackslash")`. Two-part fix: — *#fix(expander)*
  - **Frontend** (`HotkeyCapture.tsx`) — new `normalizeCode()` maps WebKit's `IntlBackslash` back to `Backquote` (the layout-stable W3C name; same Carbon virtual keycode `kVK_ANSI_Grave` = 0x32 the OS will see at hotkey time).
  - **Backend** (`hotkey::parse_shortcut`) — replaces the plugin's narrow parser with our own. Routes the code token through `keyboard_types::Code::from_str`, which understands the **full** W3C `KeyboardEvent.code` spec. Future-proofs against other gaps in the plugin's allow-list (`IntlBackquote`, `IntlRo`, `IntlYen`, less-common media keys, …).
  - 9 new unit tests for the parser (modifier aliases, `IntlBackslash` accept, single-key, error cases). Backend tests: 62 → **71 green**.
- **HotkeyCapture button never recorded on macOS.** Safari/WebKit does **not** focus a `<button>` on click, so the button-level `onKeyDown` never fired. The capture indicator stayed at "Press a key combination…" forever. Fix: while capturing, attach a window-level keydown listener in *capture phase* — wins over the global keyboard-nav hook (which would otherwise consume Esc as "close popup"). — *#fix(settings)*
- **Search bar placeholder + Notes/Snippets/Settings titles ran behind the absolutely-positioned tab strip.** With four tabs (after Settings was added in 0.2.7) the strip overlapped the input. Fix: reserve `pr-[260px]` on the search bar and on the inactive-tab title row, tighten tab buttons to `px-2 whitespace-nowrap`, shorten the placeholder to `Search or calculate…`. — *#fix(ui)*

### Added

- **Per-row delete + Clear all** for clipboard history. Hover any clip row in the History tab → trash icon appears next to the bookmark icon → one click removes that single entry. A new toolbar at the top of the history list shows the clip count and a **Clear all** button (with `window.confirm` guard) for nuking everything at once. Wired through the existing `delete_entry` / `clear_history` IPC commands. — *#feat(history)*

### Changed

- `useClipboardHistory` now exposes its `refresh` callback to `App.tsx` so the list refetches immediately after delete/clear-all instead of waiting for the next `clipboard-changed` event.

## [0.2.7] — 2026-04-25

### Added

- **System-wide text expander.** Type a snippet abbreviation in any text field — code editor, browser, mail client, Slack — then press the configured hotkey, and Inspector Rust replaces the abbreviation in place with the snippet body. Default hotkey is `Alt+Backquote` (the `^` key on a German keyboard, ` on US). Disabled by default — opt in from the new **Settings** tab. — *#feat(expander)*
  - **How it works:** the popup stays out of the way. Inspector Rust synthesizes `Cmd/Ctrl+Shift+←` (select previous word) → `Cmd/Ctrl+C` (copy), looks the captured word up in the snippets table via the new `find_by_exact_abbreviation` (case-sensitive first, case-insensitive fallback), writes the body to the clipboard, and synthesizes `Cmd/Ctrl+V`. The user's clipboard is saved before the cycle and restored after.
  - **Trigger semantics, not silent watch.** No global keylogger — you decide when to expand.
  - **Configurable hotkey.** New **Settings** tab → click the hotkey field → press your combination (Backspace clears, Esc cancels). The string is stored in the new `settings` SQLite table and re-registered with the OS via `tauri-plugin-global-shortcut`. Bad combinations are rejected before the previous registration is touched, so you can't accidentally lose your hotkey to a typo.
  - **Cross-platform.** macOS / Windows / Linux X11 work the same. Linux Wayland depends on the compositor's global-shortcut portal (GNOME/KDE OK; sway-flavoured stacks may not).
  - Full reference: [`docs/text-expander.md`](./docs/text-expander.md).
- **Settings tab** in the popup, alongside History · Snippets · Notes. Designed to grow — first home for the expander toggle + hotkey capture; future settings (capture pause defaults, image-size cap, …) will land here.
- **`settings` SQLite table** — new key/value store via `core/rust-lib/src/settings.rs`. Idempotent migration; created on first launch of v0.2.7.
- **`HotkeyCapture` React component** that converts a `KeyboardEvent` into the W3C-code shortcut format the global-shortcut plugin's parser expects (`Modifier+...+Code`).
- **14 new Rust unit tests** — settings store roundtrip (6), `snippets::find_by_exact_abbreviation` semantics (5), expander helpers (3). `cargo test --workspace`: 48 → **62**.

### Changed

- IPC surface gains `get_expander_config`, `set_expander_config`, `trigger_expand_at_cursor`. The latter is a programmatic alternative to the hotkey — useful for testing and for any future tray-menu entry.
- `hotkey.rs` gains `ExpanderShortcutState` (Tauri-managed) and `register_expander(...)`, which idempotently swaps the previously-registered expander shortcut. Runs the actual expansion on a worker thread so the global-shortcut callback returns instantly (avoids platform-specific deadlocks).

### Caveats — what *won't* work cleanly

These are documented in [`docs/text-expander.md`](./docs/text-expander.md), surfaced in the Settings panel's "How it works" disclosure:

- **Terminals** (iTerm2, kitty, gnome-terminal) sometimes interpret `Cmd/Ctrl+Shift+←` as a pane-switch / mark-selection — the expander may grab the wrong "word" or nothing at all.
- **Password fields** in many apps refuse synthetic paste; the abbreviation gets selected but the body never lands.
- **Linux Wayland** in restrictive compositors blocks global shortcuts entirely.
- **Image / files snippets** are not supported by the expander (the orchestration only handles text). This is intentional for v1.

## [0.2.6] — 2026-04-25

### Added

- **Notes — a third tab for persistent, categorized clipboard items.** Notes live in their own SQLite table and are *not* affected by the 1 000-entry pruning of the clipboard history, so they're the right place for things you want to keep. — *#feat(notes)*
  - Three-pane layout: **Categories sidebar** (with note counts per category, plus virtual `All` and `Uncategorized` groups), **note list**, and **detail/edit pane**.
  - **Free-form categories** — typing a new category name in the edit form auto-creates it; the input has a `<datalist>` for autocomplete from existing categories.
  - **Editable bodies** for `text`, `html`, `rtf` notes; `image` and `files` notes are read-only (you can still rename them and change category). The detail pane renders images inline and shows file paths as a list.
  - **Paste from a note** preserves the original content type — image notes paste as images, HTML notes paste as HTML, etc.
- **Star button on history rows** — hover any clipboard entry in the History tab and the bookmark icon appears next to the timestamp; one click promotes the entry to a note in the `Uncategorized` bucket. The note is decoupled from the clip thereafter, so even if the clip gets pruned out of history, the note stays.
- **Full-app backup** — Notes tab toolbar gets `Export…` and `Import…` actions wired through `tauri-plugin-dialog`. Export writes a single pretty-printed JSON file (`{ version, exported_at, history, snippets, notes }`); import merges that file back into the live database with sensible per-table semantics:
  - **Snippets** — upsert by `abbreviation` (existing rows are overwritten).
  - **History** — upsert by SHA-256 hash; duplicates just bump `last_used_at`, new rows respect the existing 1 000-entry cap.
  - **Notes** — appended verbatim with original timestamps preserved (no natural dedup key, so re-importing the same backup creates duplicates — use Clear All first if you want a clean replace).
- **`Clear All` for notes**, with a `window.confirm` guard.
- **Tray menu entry "Manage Notes"** — opens the popup directly on the Notes tab via a new `open-notes-tab` event.
- **15 new Rust unit tests** for the notes module (CRUD, categories, save_from_clip, image-note read-only update) and the backup module (roundtrip into empty db, merge into populated db, version-rejection guard, replace-all). `cargo test --workspace` is now **48 → was 33**.

### Changed

- `paste.rs::write_to_clipboard` was refactored to take primitives `(content_type, data, text)` instead of a `&ClipEntry`, exposed via the new public `paste::paste_payload(...)`. This lets the `paste_note` IPC command paste any content type without needing to construct a fake `ClipEntry`.
- New IPC commands wired into `invoke_handler`: `list_notes`, `list_note_categories`, `save_clip_as_note`, `create_note`, `update_note`, `delete_note`, `clear_notes`, `paste_note`, `export_backup`, `save_backup_to_file`, `import_backup`.
- New permissions in both shells' `capabilities/default.json`: `dialog:allow-save` (for the export file picker).

### Database

- New table on first launch (idempotent `CREATE TABLE IF NOT EXISTS`):
  ```sql
  CREATE TABLE notes (
      id INTEGER PRIMARY KEY AUTOINCREMENT,
      content_type TEXT NOT NULL,
      content_text TEXT NOT NULL DEFAULT '',
      content_data TEXT NOT NULL DEFAULT '',
      title        TEXT NOT NULL DEFAULT '',
      category     TEXT NOT NULL DEFAULT '',
      byte_size    INTEGER NOT NULL DEFAULT 0,
      created_at   INTEGER NOT NULL,
      updated_at   INTEGER NOT NULL
  );
  ```
  Indexed on `category` and `updated_at DESC`.

## [0.2.5] — 2026-04-25

### Added

- **Inline calculator in the search field** — Alfred-style. As you type, Inspector Rust evaluates the input as a math expression and shows the result as the top list item; press Enter to paste the result into the previously active app. Bare numbers (`42`) and plain text (`hello`) are ignored; only inputs with at least one operator, function call, or named constant trigger calc mode. A leading `=` forces evaluation (so `=42` or `=pi` displays a result for a single literal). — *#feat(calc)*
  - Supported operators: `+ - * / % ^` (power is right-associative), unary `+`/`-`, parens.
  - Supported numbers: integers, decimals (`0.5`, `.5`), scientific (`1e3`, `1.5e-2`), digit grouping (`1_000`).
  - Constants: `pi` / `π`, `tau`, `e`.
  - Functions: `sqrt`, `cbrt`, `abs`, `sign`, `floor`, `ceil`, `round`, `ln`, `log` (base 10), `log2`, `exp`, `sin`/`cos`/`tan` (radians), `asin`/`acos`/`atan`/`atan2`, `sinh`/`cosh`/`tanh`, `min`, `max`, `pow`, `mod`.
- **`paste_text(text)` Tauri command** — generic "compute & paste" entry point used by the calculator (and available for future flows like unit-conversion / date-math). Hides the popup, writes `text` to the clipboard, and synthesizes Cmd+V / Ctrl+V via `enigo`, same as the existing snippet-paste path.
- **27 new vitest cases** for `tryEvaluate` and `formatResult` covering precedence, right-associative power, parens, decimals + scientific notation, every supported function/constant, `=`-forced evaluation, and rejection of plain numbers / malformed input. (`pnpm test`: 24 → 51 frontend tests.)

### Changed

- **Search field rebranded as a general input.** Placeholder is now `Search history or type an expression (2+2, sqrt(16), …)`. The leading icon is a chevron by default and switches to a calculator glyph the moment the input parses as a math expression — making the field read as an entry box, not just a search box.
- New `CalcEntry` variant in `ListEntry`; `HistoryItem` renders calc rows with a `calc` chip and `expr = result` formatting in monospace, `PreviewPanel` shows a centered large `= result` view.

## [0.2.4] — 2026-04-25

### Fixed

- **Paste did not land in the previously active app on macOS.** Hiding only the popup window left Inspector Rust (an `Accessory`-policy app) in a state where the OS could not reliably hand key focus back to the prior frontmost app, so `enigo`'s synthesized `Cmd+V` either dropped on the floor or arrived back at Inspector Rust. — *#fix(paste)*

### Changed

- `hotkey::hide_popup` now also calls `AppHandle::hide()` on macOS (no-op on other platforms), which invokes `NSApplication.hide(nil)` and forces the OS to restore the prior frontmost app as key window. The popup window is hidden first, then the app.
- The settle delay between clipboard write and the synthesized paste keystroke is now platform-specific: **120 ms on macOS** (was 50 ms — `NSApp.hide()` takes a frame or two), unchanged 50 ms on Windows / Linux.

## [0.2.3] — 2026-04-25

### Fixed

- **Import button appeared to crash the app on macOS.** When the native file dialog (`NSOpenPanel`) opened, the popup window lost focus, which fired our existing `Focused(false)` window event → `hide_popup()` ran → the popup vanished. The dialog often stayed half-up but with its parent gone, the user perceived the whole app as having crashed. — *#fix(snippets)*

### Added

- New `UiState { suppress_hide: AtomicBool }` shared state and IPC command `set_suppress_hide(suppress: bool)`. The Snippets-tab Import handler now wraps the `dialog.open()` call in `setSuppressHide(true) … finally setSuppressHide(false)` so the popup stays put while NSOpenPanel owns focus.
- `core/rust-lib/src/ui_state.rs` — new module owning the shared UI flag.

### Changed

- The popup's `Focused(false)` handler in `lib.rs` consults the suppress flag before calling `hide_popup`. Default behaviour (auto-hide on click-outside, Esc, alt-tab) is unchanged.

## [0.2.2] — 2026-04-25

### Fixed

- **JSON snippet import was broken on macOS.** The 0.2.1 implementation used a hidden `<input type="file">` triggered by `.click()` from React. WKWebView (Tauri's macOS renderer) does not reliably surface a native file picker for hidden inputs in this pattern, so the Import button appeared to do nothing on macOS. — *#fix(snippets)*

### Changed

- **Switched the snippet-import file picker to `tauri-plugin-dialog`.** The Import button now opens the native NSOpenPanel / Win32 OpenFileDialog via `@tauri-apps/plugin-dialog`'s `open()`, with a `.json` filter and a localized "Select snippets JSON file" title. Selected path is read in Rust (`std::fs::read_to_string`) and parsed by the existing `import_from_json` pipeline.

### Added

- New IPC command `import_snippets_from_file(path: String) -> ImportResult` (in addition to the existing `import_snippets(json: String)` which is still used by tests).
- `tauri-plugin-dialog` workspace dep + capability permission `dialog:allow-open` in both the Windows and macOS shells.
- Import button shows "Importing…" while the dialog/import is in flight.
- **5 themed example JSON files** under `docs/examples/snippets/` — `getting-started.json` (3 entries), `signatures.json` (4), `dev.json` (8), `markdown.json` (5), `wrapped-form.json` (2, demonstrates the `{ snippets: [...] }` shape). Each is a stand-alone, ready-to-import file; the folder has its own `README.md` indexing them and showing how to merge multiple files via `jq -s 'add'`.
- `docs/snippets-import.md` extended with a Tips & anti-patterns section.
- Root `README.md` Snippet-import section now lists all example files in a table instead of a placeholder code block.

## [0.2.1] — 2026-04-25

### Added

- **JSON snippet import** — bulk-load snippets from a `.json` file via **Snippets → Import** in the popup. Existing abbreviations are upserted in place, so re-importing the same file is idempotent. Both `[…]` (bare array) and `{ "snippets": [...] }` (wrapped) shapes are accepted; per-row failures are collected in the result without aborting the whole import. See [`docs/snippets-import.md`](./docs/snippets-import.md) for the schema and [`docs/snippets-example.json`](./docs/snippets-example.json) for a sample. — *#feat(snippets)*
- **`macos/README.md`** with installation, Gatekeeper bypass, Accessibility-permission setup, and troubleshooting (DMG bundle failures, missing tray icon).
- **`docs/snippets-import.md`** — full reference: file format, field semantics, sample-file walkthrough, manual export recipe via `sqlite3` + `jq`, IPC surface, test matrix.
- **`CHANGELOG.md`** (this file).
- **6 new Rust unit tests** for the snippet import path (`cargo test --workspace`: 27 → 33).

### Fixed

- **CI was failing** with `ERR_PNPM_OUTDATED_LOCKFILE` because `macos/package.json` (added in 0.2.0) declared `@tauri-apps/cli` without a lockfile refresh. The lockfile is now in sync. — *#fix(ci)*
- **macOS build was broken** in 0.2.0:
  - `tauri.conf.json` declared `macOSPrivateApi: true` but the corresponding `tauri/macos-private-api` cargo feature was not enabled — `tauri-build` aborted. — *#fix(build)*
  - `app.set_activation_policy(...)` was wrapped in `if let Err(e) = …`, but the function returns `()`, not `Result`. The whole crate failed to typecheck on macOS. — *#fix(build)*
- **Multi-monitor popup placement** — the popup occasionally opened in the bottom-right of the active monitor and could even extend past the screen edge, most reliably reproducible on mixed-DPI setups (MacBook Retina + external display). The show/position pipeline was restructured: pick cursor monitor first, park the hidden window onto it, **then** `show()` + `set_focus()` (so `outer_size()` returns a real value), then re-resolve the monitor and finally call new helper `clamp_into_monitor()` which hard-clamps `x`/`y` to the monitor's bounds so the window can never overflow. — *#fix(hotkey)*

### Changed

- **`README.md`** — added a Multi-monitor placement subsection, surfaced the JSON-import feature, refreshed the repo layout to include `macos/` and the new docs, bumped test counts (24 frontend, 33 Rust).
- **`.gitignore`** — ignore `.claude/` (per-machine agent session state).

### Known issues

- The macOS DMG bundling step (`bundle_dmg.sh`) occasionally fails on busy disks (FileVault background indexing, Time Machine snapshot in progress). The `.app` itself is built first and is unaffected — see [`macos/README.md` § Troubleshooting](./macos/README.md#troubleshooting).
- macOS builds are **arm64 only** (Apple Silicon). Intel-Mac users need to build from source with `--target x86_64-apple-darwin`.
- Bundles are **not Apple-signed** — Gatekeeper will refuse to open on first launch. Workarounds documented in `macos/README.md`.

## [0.2.0] — 2026-04-24

### Added

- **macOS bundle shell** under [`macos/`](./macos) — DMG + `.app` targets, `entitlements.plist`, capabilities, thin `main.rs` reusing `inspector-rust-core`.
- **Text expander** ("snippets") — abbreviations (e.g. `mfg`) with optional title and body. Matching snippets appear at the top of the History list when you type their abbreviation; Enter pastes the body. Dedicated **Snippets** tab for create/edit/delete, **Manage Snippets** entry in the tray menu.
- **GitHub Actions CI** — Rust + frontend tests on every push/PR ([`ci.yml`](./.github/workflows/ci.yml)).
- **GitHub Actions release** — builds Windows MSI/EXE and publishes a GitHub Release on `v*` tags ([`release.yml`](./.github/workflows/release.yml)).
- **Frontend unit tests** — vitest + happy-dom + @testing-library/react (`Footer`, `format` helpers — 24 tests).
- **Rust unit tests** — in-memory SQLite tests for `db` (insert/dedupe/list/touch/prune — 27 tests).
- README badges, icon header, polished layout.

### Known issues (resolved in 0.2.1)

- macOS build broken (`macos-private-api` cargo feature missing, `set_activation_policy` type mismatch). Fixed in 0.2.1.
- CI failing due to stale `pnpm-lock.yaml`. Fixed in 0.2.1.

## [0.1.0] — 2026-04-23

### Added

- Initial release. Windows-first clipboard history manager.
- Global hotkey `Ctrl+Shift+V` opens a frameless, always-on-top popup centered on the cursor's monitor.
- Captures **text**, **RTF**, **HTML**, **images** (≤ 5 MB, base64 PNG), and **file lists** via real OS clipboard change events (no polling).
- Fuzzy search (`fuse.js`, threshold 0.4) over preview text.
- Auto-paste with `enigo` (simulates `Ctrl+V` after the popup hides).
- SQLite history at `%APPDATA%\InspectorRust\history.db`, deduped on SHA-256, capped at 1 000 entries.
- System tray menu: Open · Pause Capture · Clear History · Start with Windows · Quit.
- pnpm + Cargo workspaces with shared [`core/`](./core) and [`win/`](./win) bundle shell.

[0.5.1]: https://github.com/pepperonas/inspector-rust/releases/tag/v0.5.1
[0.5.0]: https://github.com/pepperonas/inspector-rust/releases/tag/v0.5.0
[0.4.2]: https://github.com/pepperonas/inspector-rust/releases/tag/v0.4.2
[0.4.1]: https://github.com/pepperonas/inspector-rust/releases/tag/v0.4.1
[0.4.0]: https://github.com/pepperonas/inspector-rust/releases/tag/v0.4.0
[0.3.1]: https://github.com/pepperonas/inspector-rust/releases/tag/v0.3.1
[0.3.0]: https://github.com/pepperonas/inspector-rust/releases/tag/v0.3.0
[0.2.12]: https://github.com/pepperonas/inspector-rust/releases/tag/v0.2.12
[0.2.11]: https://github.com/pepperonas/inspector-rust/releases/tag/v0.2.11
[0.2.10]: https://github.com/pepperonas/inspector-rust/releases/tag/v0.2.10
[0.2.9]: https://github.com/pepperonas/inspector-rust/releases/tag/v0.2.9
[0.2.8]: https://github.com/pepperonas/inspector-rust/releases/tag/v0.2.8
[0.2.7]: https://github.com/pepperonas/inspector-rust/releases/tag/v0.2.7
[0.2.6]: https://github.com/pepperonas/inspector-rust/releases/tag/v0.2.6
[0.2.5]: https://github.com/pepperonas/inspector-rust/releases/tag/v0.2.5
[0.2.4]: https://github.com/pepperonas/inspector-rust/releases/tag/v0.2.4
[0.2.3]: https://github.com/pepperonas/inspector-rust/releases/tag/v0.2.3
[0.2.2]: https://github.com/pepperonas/inspector-rust/releases/tag/v0.2.2
[0.2.1]: https://github.com/pepperonas/inspector-rust/releases/tag/v0.2.1
[0.2.0]: https://github.com/pepperonas/inspector-rust/releases/tag/v0.2.0
[0.1.0]: https://github.com/pepperonas/inspector-rust/commits/main
