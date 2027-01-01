<!--# block name="none" --><!--# endblock -->
# Inspector Rust — Clipboard Manager & Command Palette

> Free, open-source (MIT) desktop utility for macOS, Windows and Linux by celox.io. Ctrl+Space opens a popup with an AES-256-GCM encrypted clipboard history, a text expander, and 86 search-bar commands — calculator, converters, live translation, weather, screenshots with OCR and annotation, screen recording, inline media trimmer with audio extraction, hotkey dictation at cursor, colour picker, system and audio tools, Android/ADB toolkit, local music generation and approval-gated AI tasks (Claude, Gemini or ChatGPT). Local SQLite database, no account, no telemetry.

This is the Markdown version of https://inspector-rust.celox.io/ for agents and text tools. A concise index lives at https://inspector-rust.celox.io/llms.txt.

## Download

- **Newest release:** https://inspector-rust.celox.io/download (redirects to the file for your platform)
- **Current version:** <!--# include virtual="/ssi/version.txt" stub="none" --> · released <!--# include virtual="/ssi/date.txt" stub="none" -->
- **Release data as JSON:** https://inspector-rust.celox.io/latest.json
- **Requirements:** macOS 11+ (Apple silicon & Intel), Windows 10/11 (x64 MSI or portable .exe), Linux x86-64 (.deb for Ubuntu 24.04+/Debian 13 or AppImage)

Files in the current release:

<!--# include virtual="/ssi/files.md" stub="none" -->

## Six areas. One window.

- **Clipboard & Snippets** — Multi-word search across text, images, files and rich text, with pins, notes, lineage rails, ⌘1–9 text transforms, offline ML background cutout (`⌘B`) and a global text expander with `{date}`, `{clip}` and `{cursor}`.
- **86 Search-Bar Commands** — Live calculator, 14 unit categories & ECB/crypto currencies (`cv`), instant translation (`tren`/`trde`), weather, Markdown to A4 PDF (`pdf`), passwords, QR/3D STL, encrypted 2FA TOTP and built-in help (`command ?`).
- **Screen, OCR & Media** — Annotated screenshots, region OCR, macOS screen recording with editor and MP4/GIF export, inline video/audio trimmer with audio extraction (`trim`), magnifying colour picker and media downloads (`yt`).
- **Dictation, AI Tasks & Music** — Hotkey dictation at cursor (`⌃⇧T`) with AI polish, natural-language AI automations via Claude, Gemini or ChatGPT that run only after your approval, plus on-device music generation (`music`).
- **System, Windows & Android** — Monitor brightness, audio output, Bluetooth, disk rings, cache clean-up, process killer, live stats, live network map (`snitch`), macOS window snapping & cursor wrap, plus Android/ADB toolkit.
- **Local, Encrypted & Synced** — Single local SQLite DB with AES-256-GCM encryption (compact binary BLOBs for images), OS keychain key, scheduled backups and optional end-to-end encrypted folder sync across your machines.

### In numbers

Counted from the source code, updated automatically:

- **Commands:** 86
- **Features:** <!--# include virtual="/ssi/features-count.txt" stub="none" --> across <!--# include virtual="/ssi/features-areas.txt" stub="none" --> areas
- **Lines of code:** <!--# include virtual="/ssi/stat-loc.txt" stub="none" --> (<!--# include virtual="/ssi/stat-loc-detail.txt" stub="none" -->)
- **Unit tests:** <!--# include virtual="/ssi/stat-tests.txt" stub="none" --> (<!--# include virtual="/ssi/stat-tests-detail.txt" stub="none" -->)

### Complete feature catalogue

<!--# include virtual="/ssi/features.md" stub="none" -->

## Install

1. **Download for your system** — DMG for Macs (Apple silicon or Intel), MSI installer or portable exe for Windows, .deb or AppImage for Linux.
2. **Allow the first launch** — On macOS, move the app to Applications and run `xattr -dr com.apple.quarantine /Applications/InspectorRust.app` once. On Windows, choose *More info → Run anyway* in SmartScreen.
3. **Press Ctrl+Space** — The popup opens anywhere. On macOS, grant Accessibility once so pasting and the text expander can type for you.

## Verify

<!--# include virtual="/ssi/checksums.md" stub="none" -->

- Compare the downloaded file with the SHA-256 above: `shasum -a 256` on macOS/Linux, `Get-FileHash` in PowerShell.

## FAQ

**Is Inspector Rust free?** Yes. Free and open source under the MIT licence, with no account, no ads and no telemetry.

**Does it send my clipboard anywhere?** No. History stays in a local SQLite database encrypted with AES-256-GCM at rest. Network access happens only for commands that require it (such as weather or translation) and only when you invoke them.

**Which systems does it run on?** macOS 11+ (Apple silicon & Intel), Windows 10/11 (x64), and Linux x86-64 (.deb or AppImage). On Intel Macs everything works except on-device background removal.

**macOS says the app is damaged. What now?** It is not. The release is not notarized, so macOS quarantines downloads. Move the app to Applications and run `xattr -dr com.apple.quarantine /Applications/InspectorRust.app` once in Terminal.

**Can I change the hotkey?** Yes. Ctrl+Space is the default; popup, clipboard-history and every feature shortcut can be configured in Settings.

**How do I back up or sync my data?** Settings offers password-protected export/import, scheduled auto-backups into any folder, and optional end-to-end encrypted folder sync across your devices.

## Limits

- macOS builds are not notarized and the Intel DMG has no on-device background removal; first launch requires one Terminal command.
- Some system features are macOS-only (network map, window snapping, cursor wrap, Force-Touch NoSpeaker).
- Under Linux/Wayland, global shortcuts may need to be bound in desktop environment settings.

## Links

- Source code: https://github.com/pepperonas/inspector-rust
- Changelog: https://inspector-rust.celox.io/changelog.md
- Licence (MIT): https://github.com/pepperonas/inspector-rust/blob/main/LICENSE
- Support: https://www.paypal.com/donate/?business=martin.pfeffer@celox.io&currency_code=EUR&item_name=Inspector%20Rust
- Author: Martin Pfeffer, https://celox.io — Imprint https://celox.io/impressum/ · Privacy https://celox.io/datenschutz/
