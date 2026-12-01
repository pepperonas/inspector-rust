# macOS services

Inspector Rust registers its own entries with macOS. They appear as **"IR: …"**

- in the Finder: right-click a file → **Services**,
- in the menu bar of the app in front: *App name* → **Services**.

macOS shows an entry only when the selection fits it. Each entry can be switched off or given a keyboard shortcut in **System Settings → Keyboard → Keyboard Shortcuts → Services**. If the app is not running, macOS starts it for the call.

| Entry | For | Result |
|---|---|---|
| IR: Create PDF | text, Markdown, HTML, Word, spreadsheets, source files | a PDF next to the file (same as `2pdf`; the stored "planned page breaks" setting applies) |
| IR: Get Lyrics | audio files (mp3, m4a, flac, wav …) | `<name>.lyrics.txt` next to the file and the text on the clipboard |
| IR: Transcribe | audio and video files | the spoken text as `.txt` next to each file (local, same as `transcribe`) |
| IR: Identify Song | audio and video files | title and artist as a notice, and an entry in the Shazam history |
| IR: Replace Audio | one video | the audio-swap window with that video |
| IR: Trim | one audio or video file | the trim window with that file |
| IR: Optimise Image | PNG, JPEG | a smaller copy next to the file (`-optim`) |
| IR: Halve Image | pictures | a copy at half the width and height next to the file |
| IR: Cut Out Subject | pictures | the subject without background as a PNG in Downloads |
| IR: Recognise Text | pictures | the text on the clipboard and in the history |
| IR: Open in Editor | one picture | the screenshot editor |
| IR: Count Lines of Code | one folder | the popup with `loc <folder>` |
| IR: Disk Usage | one folder | the popup with `disk <folder>` |
| IR: Repository Statistics | one folder | the popup with `repo <folder>` |
| IR: Terminal Here | one folder | a terminal window in that folder |
| IR: Translate | selected text | the popup with the translation (`tr`) |
| IR: QR Code | selected text | the popup with the QR code (`qr`) |
| IR: Save as Snippet | selected text | the Snippets tab with a new snippet holding the text |
| IR: Save as Note | selected text | a new note |

The text entries are in the Services menu of every app (*App name* → Services, or the context menu of a selection).

Entries that open a window take the first selected file. Pictures are png, jpg, webp, gif and bmp.

Up to 50 files per call. Existing files are never replaced; a taken name gets a number.

## Lyrics

Three sources, in this order:

1. lyrics stored in the file,
2. the catalogue (lrclib.net) for the title and artist in the file's tags,
3. the catalogue for the song Shazam recognises in 12 seconds from the middle of the file. The match also lands in the Shazam history.

Sources 2 and 3 send the title and artist (and, for 3, an audio fingerprint) to those services. If nothing is found the app says so; `transcribe` writes down the vocals locally instead.

## If an entry is missing

macOS reads the services of an app when it is installed and now and then afterwards. Settings → **macOS services** → **Register again** asks it to read them now; a new entry can still take a moment, and some apps show it only after a restart.

## For developers

The list is `SERVICES` in `core/rust-lib/src/services.rs`. Tests keep three files equal to it: the `NSServices` block in `macos/src-tauri/Info.plist` and the two `ServicesMenu.strings` under `macos/src-tauri/resources/`. A new service is one entry in the list, one block in the plist, one line in each strings file, a description in both locale files and its branch in `services::run_files` / `services::takes`.

What a service receives comes from another program's pasteboard. Every action checks the files itself (existing, absolute, a type it handles); the type filter in the menu is not a guarantee.
