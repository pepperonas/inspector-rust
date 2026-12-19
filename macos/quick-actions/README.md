# Tonspur als M4A sichern

Mit dieser Schnellaktion speicherst du die erste Tonspur eines Videos direkt im Finder. Inspector Rust muss dafür weder installiert sein noch laufen.

## Einmalig einrichten

1. Prüfe im Terminal mit `ffmpeg -version`, ob FFmpeg installiert ist. Falls es fehlt, installiere es über Homebrew mit `brew install ffmpeg`.
2. Öffne diesen Ordner im Finder. Wenn du auf GitHub liest, lade zuerst das Repository über **Code → Download ZIP** herunter, entpacke es und öffne `macos/quick-actions`.
3. Doppelklicke auf [Tonspur als M4A sichern.workflow](./Tonspur%20als%20M4A%20sichern.workflow) und bestätige die Installation.

## Tonspur speichern

Markiere ein oder mehrere Videos und wähle per Rechtsklick **Schnellaktionen → Tonspur als M4A sichern**. Je nach macOS-Konfiguration findest du den Eintrag auch unter **Dienste**.

Aus `Urlaub.mp4` wird im selben Ordner `Urlaub.m4a`. Ist der Name vergeben, folgt `Urlaub (2).m4a`. Das Video bleibt unverändert.

FFmpeg übernimmt kompatible Tonspuren wie AAC ohne erneutes Kodieren. Scheitert das Kopieren, versucht die Aktion eine Konvertierung in AAC mit 256 kbit/s. Bei einem Video ohne Tonspur meldet sie einen Fehler und verarbeitet die übrigen Videos weiter.

## Wenn der Eintrag fehlt

Wähle im Finder eine Videodatei aus. Prüfe unter **Systemeinstellungen → Tastatur → Tastaturkurzbefehle → Dienste**, ob die Aktion aktiviert ist.

Zum Entfernen öffne im Finder mit **⌘⇧G** den Ordner `~/Library/Services` und verschiebe `Tonspur als M4A sichern.workflow` in den Papierkorb.
