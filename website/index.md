<!--# block name="none" --><!--# endblock -->
# Inspector Rust — Clipboard Manager & Command Palette

> Free, open-source (MIT) desktop utility for macOS, Windows and Linux. Ctrl+Space opens a popup with a searchable, encrypted clipboard history, a text expander and 77 search-bar commands: calculator, unit and currency converter, translation, weather, screenshots with OCR and annotation, screen recording, colour picker, system and audio tools — plus AI tasks: describe what should happen and Claude, Gemini or ChatGPT writes a script that runs on a schedule or on events once you approve it. Data stays in a local SQLite database with AES-256-GCM encryption at rest; there is no account and no telemetry.

This is the Markdown version of https://inspector-rust.celox.io/ for agents and text tools. A short summary with every link lives at https://inspector-rust.celox.io/llms.txt.

## Download

- **Newest release:** https://inspector-rust.celox.io/download (picks the file for your platform; always the current release)
- **Current version:** <!--# include virtual="/ssi/version.txt" stub="none" --> · released <!--# include virtual="/ssi/date.txt" stub="none" -->
- **Release data as JSON:** https://inspector-rust.celox.io/latest.json
- **Requirements:** macOS: macOS 11+ · Apple silicon; Windows: Windows 10/11 · x64 · installer; Windows .exe: Windows 10/11 · x64 · no install; Linux .deb: Ubuntu 24.04+ / Debian 13 · x86-64; AppImage: Linux x86-64

Files in the current release:

<!--# include virtual="/ssi/files.md" stub="none" -->

## Features

- **Clipboard history** — Text, images, files and rich text, searchable as you type. Pin what you need often, add a note, and paste with Enter.
- **Text expander** — Type an abbreviation and get the full text — with placeholders for the date, the clipboard or the cursor position. Works in terminals too.
- **80 commands in the search bar** — Calculate, convert units and currencies, translate, check the weather, turn Markdown into A4 PDFs, generate passwords or QR codes. Add `?` to any command for its help. Or describe a task in your own words: an AI (Claude, Gemini or ChatGPT) writes the script, you approve it, and it runs on its own — on a schedule or when something happens.
- **Screen tools** — Screenshots with an annotation editor, text recognition (OCR) from any screen region, screen recording of a display or window with an editor and MP4/GIF export (macOS) and a colour picker with a magnifier.
- **System at your fingertips** — Monitor brightness, audio output, disk usage, cache clean-up, live system stats, world clock and calendar — each opens right in the popup.
- **Private by design** — Everything lives in a local database; clipboard contents, snippets and 2FA secrets are encrypted with AES-256-GCM. No account, no telemetry.

### In numbers

Counted from the source code, updated with every change:

- **Lines of code:** <!--# include virtual="/ssi/stat-loc.txt" stub="none" --> (<!--# include virtual="/ssi/stat-loc-detail.txt" stub="none" -->)
- **Unit tests:** <!--# include virtual="/ssi/stat-tests.txt" stub="none" --> (<!--# include virtual="/ssi/stat-tests-detail.txt" stub="none" -->)

### A look inside

- **Clipboard history** — Every copy, searchable as you type — with a preview, notes and pins. ([image](https://inspector-rust.celox.io/assets/gallery/history.jpg))
- **Snippets** — Type a short abbreviation and get the whole text: signatures, addresses, prompts. ([image](https://inspector-rust.celox.io/assets/gallery/snippets.jpg))
- **Calculator and converter** — Maths and unit conversions straight from the search field. ([image](https://inspector-rust.celox.io/assets/gallery/calculator.jpg))
- **Live translation** — `tren`, `trde` and friends translate while you type. Enter copies the result. ([image](https://inspector-rust.celox.io/assets/gallery/translate.jpg))
- **Built-in help** — Type `?` for every command, each with its syntax, examples and tips. ([image](https://inspector-rust.celox.io/assets/gallery/commands.jpg))
- **Weather** — Current conditions, the next twelve hours and five days ahead, for any city. ([image](https://inspector-rust.celox.io/assets/gallery/weather.jpg))
- **System stats** — CPU, memory, battery, temperatures and fans, live or as history. ([image](https://inspector-rust.celox.io/assets/gallery/stats.jpg))
- **2FA codes** — An encrypted authenticator: import from Google Authenticator, Aegis or 2FAS. ([image](https://inspector-rust.celox.io/assets/gallery/totp.jpg))
- **Disk usage** — See what fills your drive as rings, drill in and move files to the Trash. ([image](https://inspector-rust.celox.io/assets/gallery/disk.jpg))
- **World clock** — Your time zones at a glance, day or night. ([image](https://inspector-rust.celox.io/assets/gallery/clock.jpg))
- **Philips Hue** — Switch and dim your lamps and pick colours, from the keyboard. ([image](https://inspector-rust.celox.io/assets/gallery/hue.jpg))
- **QR codes** — Make a code from any text, copy it, or save it as PNG or a printable STL. ([image](https://inspector-rust.celox.io/assets/gallery/qr.jpg))
- **Units and currencies** — cv 100 usd lists every currency at once — ECB rates plus Bitcoin and Ether, and fourteen unit categories. ([image](https://inspector-rust.celox.io/assets/gallery/convert.jpg))
- **Calendar** — A month view with week numbers, right in the popup — jump to any month by typing it. ([image](https://inspector-rust.celox.io/assets/gallery/calendar.jpg))
- **Gross to net** — German net pay from gross, with every contribution itemised — employees and self-employed. ([image](https://inspector-rust.celox.io/assets/gallery/bruno.jpg))
- **BPM detector** — Listens through the microphone and shows the tempo, the level and the beat as it happens. ([image](https://inspector-rust.celox.io/assets/gallery/bpm.jpg))
- **Song recognition** — Identify the song that's playing; every match is kept, with links to Spotify and YouTube. ([image](https://inspector-rust.celox.io/assets/gallery/shazam.jpg))
- **Spotify history** — Every track you play, kept locally. An icon shows at a glance what was played to the end, played partly or skipped. Export as JSON, CSV or Markdown. ([image](https://inspector-rust.celox.io/assets/gallery/spotify.jpg))
- **Lines of code** — Count a project's code, comments and blank lines per language — and export it as HTML, PDF or PNG. ([image](https://inspector-rust.celox.io/assets/gallery/loc.jpg))
- **GitHub statistics** — Followers, stars, repositories and forks with their changes, a language donut and growth charts from local snapshots. Sign in through the browser, read-only. ([image](https://inspector-rust.celox.io/assets/gallery/github.jpg))
- **Password generator** — Strong passwords in four styles — random, alphanumeric, words or leetspeak — straight from the search field. ([image](https://inspector-rust.celox.io/assets/gallery/pwgen.jpg))
- **Fun text styles** — Mock case, leetspeak, vaporwave, upside down and more — pick a style by looking at it. ([image](https://inspector-rust.celox.io/assets/gallery/clown.jpg))
- **Random numbers** — A fair roll in any range, from a dice to a raffle — Enter pastes the number. ([image](https://inspector-rust.celox.io/assets/gallery/random.jpg))
- **Uptime** — How long the machine has been running, counting live down to the millisecond. ([image](https://inspector-rust.celox.io/assets/gallery/uptime.jpg))
- **Monitor brightness** — One slider per display, built-in and external — adjusted with the arrow keys. ([image](https://inspector-rust.celox.io/assets/gallery/brightness.jpg))
- **Audio output** — Volume and the output device in one place — switch between speakers and headphones without the menu bar. ([image](https://inspector-rust.celox.io/assets/gallery/sound.jpg))
- **Shell aliases** — Create, edit and search terminal aliases — the exact command for macOS, Linux and Windows included. ([image](https://inspector-rust.celox.io/assets/gallery/alias.jpg))
- **My IP** — Your public IP with approximate location, provider and time zone on a map. ([image](https://inspector-rust.celox.io/assets/gallery/ip.jpg))
- **Network map** — Which apps talk to which servers, on a world map — active connections glow with live traffic. ([image](https://inspector-rust.celox.io/assets/gallery/snitch.jpg))
- **Claude Code usage** — Tokens, cost, sessions and projects for today, a week or a month — from your local Token Tracker. ([image](https://inspector-rust.celox.io/assets/gallery/tokens.jpg))
- **Clean-up** — Caches, logs and build leftovers by folder — tick what goes; nothing is deleted before you confirm. ([image](https://inspector-rust.celox.io/assets/gallery/clean.jpg))
- **Bluetooth** — Paired devices with live status — connect, disconnect or forget one without opening System Settings. ([image](https://inspector-rust.celox.io/assets/gallery/bluetooth.jpg))
- **Process killer** — Every running process sorted by memory — filter by name and end the one that hangs. ([image](https://inspector-rust.celox.io/assets/gallery/kill.jpg))
- **Video download** — Paste a YouTube, Instagram, TikTok, Dailymotion or SoundCloud link: preview, then save video or audio — a SoundCloud set track by track. ([image](https://inspector-rust.celox.io/assets/gallery/social.jpg))
- **Command help** — Add ? to any command for its syntax, arguments, examples and tips. ([image](https://inspector-rust.celox.io/assets/gallery/help.jpg))
- **Sound level** — How loud it is right now, in decibels, from the microphone — an estimate, not a calibrated meter. ([image](https://inspector-rust.celox.io/assets/gallery/dezibel.jpg))
- **CPU benchmark** — Seven workloads, single- and multi-core, compared with your earlier runs. ([image](https://inspector-rust.celox.io/assets/gallery/benchmark.jpg))
- **PageSpeed** — Google PageSpeed for desktop and mobile side by side, with an HTML or PDF report. ([image](https://inspector-rust.celox.io/assets/gallery/pagespeed.jpg))

### Every feature

The complete feature catalogue, mirrored from the repository:

<!--# include virtual="/ssi/features.md" stub="none" -->

## Install

1. **Download for your system** — DMG for Macs (Apple silicon or Intel), MSI installer or portable exe for Windows, .deb or AppImage for Linux.
2. **Allow the first launch** — On macOS, move the app to Applications and run `xattr -dr com.apple.quarantine /Applications/InspectorRust.app` once. On Windows, SmartScreen may ask — choose *More info → Run anyway*.
3. **Press Ctrl+Space** — The popup opens wherever you are. On macOS, grant Accessibility once so pasting and the expander can type for you.

## Verify

<!--# include virtual="/ssi/checksums.md" stub="none" -->
['- **Lines of code:** <!--# include virtual="/ssi/stat-loc.txt" stub="none" --> (<!--# include virtual="/ssi/stat-loc-detail.txt" stub="none" -->)', '- **Unit tests:** <!--# include virtual="/ssi/stat-tests.txt" stub="none" --> (<!--# include virtual="/ssi/stat-tests-detail.txt" stub="none" -->)']
- Compare the file with the SHA-256 shown here: `shasum -a 256` on macOS and Linux, `Get-FileHash` in PowerShell.

## FAQ

**Is Inspector Rust free?** Yes. It is free and open source under the MIT licence, with no account, no ads and no telemetry.

**Does it send my clipboard anywhere?** No. The history stays in a local SQLite database, and its contents are encrypted at rest. The app only goes online for commands that need it, such as weather or translation, and only when you run them.

**Which systems does it run on?** macOS 11 or later on Apple silicon or Intel, Windows 10 and 11 (x64), and Linux x86-64 (.deb for Ubuntu 24.04+ and Debian 13, or the AppImage). On Intel Macs everything works except the on-device background removal, because its model runtime has no Intel macOS binary.

**macOS says the app is damaged. What now?** It is not. The release is not notarized, so macOS marks the download as quarantined. Move the app to Applications and run xattr -dr com.apple.quarantine /Applications/InspectorRust.app once in Terminal.

**Can I change the hotkey?** Yes. Ctrl+Space is the default; the popup hotkey, a second clipboard-history hotkey and the feature hotkeys for OCR, screenshots, colour picker and recording can all be changed in the settings.

**How do I back up my data?** Settings has a password-protected export and import of history, snippets, notes, 2FA entries and settings, plus optional scheduled backups into a folder of your choice.

## Limits

- macOS builds are not notarized and the Intel DMG has no background removal; the first launch needs one Terminal command.
- Some features are macOS-only (for example the network monitor and window snapping).
- Linux: global shortcuts may need to be bound in the desktop settings under Wayland.

## Links

- Source code: https://github.com/pepperonas/inspector-rust
- Changelog: https://inspector-rust.celox.io/changelog.md
- Licence (MIT): https://github.com/pepperonas/inspector-rust/blob/main/LICENSE
- Support the project: https://www.paypal.com/donate/?business=martin.pfeffer@celox.io&currency_code=EUR&item_name=Inspector%20Rust
- Author: Martin Pfeffer, https://celox.io — Imprint https://celox.io/impressum/ · Privacy https://celox.io/datenschutz/
