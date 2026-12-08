# `adb` — Android-Gerät steuern

Der Popup-Companion zur Desktop-App **ADBOSS**: ein per USB oder WLAN
verbundenes Android-Gerät sehen und steuern, ohne die große App zu starten.
`adb` in die Suchleiste tippen, Enter — das Panel öffnet in der Preview-Spalte.

## Voraussetzungen (einmalig)

1. **adb auf dem Mac:** `brew install android-platform-tools`
   (fehlt es, zeigt das Panel eine Install-Karte).
2. **USB-Debugging auf dem Handy:** Einstellungen → Über das Telefon →
   7× auf „Build-Nummer" tippen → Entwickleroptionen → **USB-Debugging** an.
3. Beim ersten Verbinden erscheint auf dem Handy „USB-Debugging zulassen?" —
   bestätigen (Haken bei „immer erlauben"). Solange das aussteht, zeigt das
   Panel „nicht autorisiert".

## Ohne Kabel koppeln (QR-Code, ab v0.281.0)

`adb koppeln` (oder `adb` ohne verbundenes Gerät) zeigt einen QR-Code.

1. Handy und Mac im selben WLAN.
2. Am Handy: Einstellungen → Entwickleroptionen → **Drahtloses Debugging** einschalten.
3. **„Gerät über QR-Code koppeln“** antippen und den Code scannen.

Inspector Rust sieht das Handy danach in `adb mdns services` (Dienst
`_adb-tls-pairing._tcp` mit genau dem Namen aus dem QR-Code), ruft
`adb pair` auf und verbindet sich. Das ist dasselbe Verfahren wie in
Android Studio; die Kamera des Macs braucht es nicht.

**Rückfall Kopplungscode:** Reiter „Kopplungscode“, am Handy „Gerät über
Kopplungscode koppeln“ öffnen, die sechs Ziffern eintippen. Das Handy wird im
WLAN gefunden; den angezeigten Port nur eintragen, wenn mehrere Handys gerade
koppeln wollen, `IP:Port` nur, wenn die WLAN-Suche nicht läuft (Gast- und
Firmennetze sperren mDNS oft). Ein abgelehnter Code heißt fast immer: der
Dialog wurde inzwischen neu geöffnet und hat einen neuen Code.

**Gemerkte Handys:** nach der Kopplung merkt sich IR den mDNS-Namen des
Handys (`adb-<Seriennummer>-<Zufall>`), nicht `IP:Port` — der Port ändert sich
bei jedem Einschalten von Drahtlosem Debugging. adb selbst verbindet gekoppelte
Handys wieder, sobald sie im WLAN auftauchen. Zusätzlich kann IR das alle 15 s
nachholen (Settings → Android (adb), **standardmäßig aus**): Namen im WLAN sind
nicht abgesichert, ein fremdes Gerät könnte sich als gemerktes Handy ausgeben.
IR prüft nach dem Verbinden die Seriennummer (`ro.serialno`) und trennt bei
Abweichung — das fängt Verwechslungen, aber keine gezielte Fälschung, denn die
Seriennummer steht im angekündigten Namen. Eine Adresse, die unter mehreren
Namen auftaucht, wird übersprungen.

Ein Handy, das adb zweimal listet (einmal als `IP:Port`, einmal unter dem
mDNS-Namen), erscheint im Panel nur einmal.

## Die fünf Ansichten (ab v0.284.0)

`adb` oder `android`, dann Chips oder **⌘1–⌘5**. Ein Wort hinter dem Befehl
öffnet eine Ansicht oder löst beim Enter eine Aktion aus (deutsch oder
englisch, Wortanfänge reichen): `adb steuern`, `adb fernbedienung`,
`adb apps`, `adb koppeln`, `adb spiegeln`, `adb screenshot`, `adb aufnahme`,
`adb installieren`, `adb neustart`.

| Ansicht | Inhalt |
|---|---|
| **Gerät** | Modell, Android-Version, SDK, Auflösung, Laufzeit, kopierbare Seriennummer und Build · Akku mit Zustand, Gesundheit, Temperatur, Spannung, Technik · CPU, RAM, Speicher (Balken grün → gelb → rot) · WLAN. Darüber die Aktionsleiste: **Screenshot**, **Aufnahme**, **Spiegeln**, **Neustart**. |
| **Steuern** | Jeder Schalter liest nach dem Setzen neu und zeigt, was das Handy meldet. Verbindungen (WLAN, Bluetooth, mobile Daten, Flugmodus, Nicht stören) · Bildschirm (Helligkeit, Auto-Helligkeit, Dunkelmodus, Wach beim Laden, Timeout, Drehung, Schriftgröße, wecken/aus/sperren) · Ton (Medien, Klingeln, Wecker) · Entwickler (Layoutgrenzen, GPU-Überzeichnung, Tippen anzeigen, Zeigerposition, Animationen, Demo-Modus) · Simulation (Akku-Pegel melden, Stecker ziehen, laden, Ruhemodus erzwingen, zurücksetzen). |
| **Fernbedienung** | Navigation, D-Pad, Medientasten, Benachrichtigungen und Schnelleinstellungen aufklappen, Text (ASCII), **Link auf dem Handy öffnen** (ein Link aus der Mac-Zwischenablage wird angeboten), Tippen und Wischen auf Koordinaten. |
| **Apps** | Suche mit Version, Start, Stopp, App-Info am Handy, aktivieren/deaktivieren, Hintergrund einschränken, **Berechtigungen einzeln** schalten, **APK sichern** (alle Split-Dateien), Daten löschen, deinstallieren (auch mit „Daten behalten“). |
| **Koppeln** | QR-Code oder Kopplungscode (siehe oben); unter „Andere Wege“ USB → WLAN (`adb tcpip 5555`) und Verbinden per IP. |

### Befehle, die dahinter laufen

| Funktion | Gerätebefehl |
|---|---|
| Zustand lesen | ein `adb shell`-Aufruf mit `settings get …`, `cmd uimode night`, `getprop debug.*`, `media volume --get`, `dumpsys battery`, `dumpsys deviceidle get deep` |
| Mobile Daten | `svc data enable/disable` |
| Timeout | `settings put system screen_off_timeout <ms>` |
| Drehung | `accelerometer_rotation` + `user_rotation` |
| Dunkelmodus | `cmd uimode night yes/no` |
| Schriftgröße | `settings put system font_scale` |
| Wach beim Laden | `settings put global stay_on_while_plugged_in 7/0` |
| Layoutgrenzen / Überzeichnung | `setprop debug.layout` / `debug.hwui.overdraw` + `service call activity 1599295570` |
| Animationen | `window_/transition_/animator_duration_scale` |
| Demo-Modus | `sysui_demo_allowed 1` + `am broadcast -a com.android.systemui.demo` (Uhr 12:00, volle Balken, keine Benachrichtigungssymbole) |
| Akku-Simulation | `dumpsys battery set level/ac/status`, `unplug`, `reset` |
| Ruhemodus | `dumpsys deviceidle force-idle` / `unforce` |
| Link öffnen | `am start -a android.intent.action.VIEW -d '<link>'` |
| Berechtigung | `pm grant/revoke <paket> <recht>` — immer nur das eine angeklickte |
| Hintergrund | `cmd appops set <paket> RUN_ANY_IN_BACKGROUND ignore/allow` |
| APK sichern | `pm path <paket>` → jede Datei mit `adb pull` |
| Installieren | `adb install -r` · mehrere APKs/Ordner: `adb install-multiple -r` · `.apks`/`.apkm`/`.xapk`: entpacken, dann `install-multiple` |
| Neustart | `adb reboot [recovery|bootloader]` |

## Android-Werkbank (ab v0.286.0)

Ein eigenes Fenster für alles, was Platz oder Zeit braucht: `adb logcat`,
`adb werkbank` oder der Knopf **Werkbank** in der Aktionsleiste. Es bleibt
offen, wenn das Popup schließt; Schließen beendet laufende Ströme.

**Logcat** — `adb -s <Gerät> logcat -v threadtime -b <Puffer>`:

- Puffer main, system, crash, events, radio (vor dem Start wählbar).
- Filter: Mindest-Level, App (Paket; IR fragt alle 5 s `pidof` ab, ein
  Neustart der App mit neuer Prozess-ID wird mitgenommen), Tag, Text oder
  `/Regex/`, **Nur Abstürze** (Level F, `FATAL EXCEPTION`, `AndroidRuntime`-
  Fehler). Zeilen ohne Logcat-Kopf (Stacktrace-Fortsetzungen) folgen der
  Zeile davor, ein Stacktrace bleibt also unter seiner Exception.
- Filter wirken auch rückwirkend auf alles schon Empfangene (ADBOSS filterte
  nur neue Zeilen). Gehalten werden die letzten 50 000 Zeilen.
- Suchen mit Enter / ⇧Enter, Pause (Zeilen werden gesammelt und beim Weiter
  nachgereicht), **Leeren** (`logcat -c`, auch am Handy), **Speichern** der
  angezeigten Zeilen nach `~/Downloads/logcat-<Zeit>.log`.
- Am Ende der Liste läuft die Anzeige mit; wer hochscrollt, hält sie an,
  „↓ Mitlaufen“ holt sie zurück.

### Dateien (ab v0.287.0)

`adb dateien` oder der Reiter **Dateien**. Startet im zuletzt besuchten Ordner
des Handys (sonst `/sdcard`).

- Liste aus `ls -la` (Namen mit Leerzeichen bleiben ganz, Links zeigen ihr
  Ziel und lassen sich öffnen), Ordner zuerst. Versteckte Dateien nur auf
  Wunsch, Filter über den Namen.
- Tastatur: ↑↓ wählen, Enter öffnet (Ordner betreten, Datei mit der Mac-App
  öffnen), ⌫ eine Ebene höher, Leertaste markiert, ⌘A alle, F2 umbenennen.
- **Herunterladen** (`adb pull -a`) nach `~/Downloads`, bei belegtem Namen
  `name 2.ext`; **Öffnen** lädt in einen Cache-Ordner, markiert die Datei als Download (Quarantäne, Gatekeeper prüft sie) und öffnet sie; Apps, Skripte, Installer und Link-Dateien werden nur im Finder gezeigt, nie gestartet.
- **Hochladen** per Knopf oder Ziehen aus dem Finder in den angezeigten
  Ordner; belegte Namen werden zu `name 2.ext`, am Handy wird nichts
  überschrieben.
- Neuer Ordner, Umbenennen (verweigert, wenn der Name schon existiert),
  Löschen mit zwei Klicks. `/`, Ordner direkt unter `/` und die
  Speicherwurzeln (`/storage/emulated/0`, `…/Android`) werden nie gelöscht
  oder umbenannt.
- Fortschritt: adb meldet keinen, wenn es nicht an einem Terminal hängt —
  IR misst deshalb selbst (beim Herunterladen die Größe der lokalen Kopie,
  beim Hochladen `du -sk` am Handy, höchstens einmal pro Sekunde).
  Abbrechen entfernt die halbe Kopie.
- Ohne root liest adb nur den gemeinsamen Speicher; `/data` meldet „Kein
  Zugriff“. Mit root (`su` vorhanden) erscheint ein Schalter: Aktionen laufen
  über `su -c`, Downloads werden vorher in einen privaten Ordner (`mktemp -d` unter `/data/local/tmp`, nur für den adb-Nutzer lesbar) kopiert, der danach immer wieder gelöscht wird.
- Alle Pfade gehen nur über `sh_quote` in die Handy-Shell, an `adb pull/push`
  als einzelne Argumente.

### Shell (ab v0.288.0)

`adb shell` oder der Reiter **Shell**: `adb -s <Gerät> shell` (mit root
`shell su`) mit verbundenem Eingang. Es gibt kein Terminal — also keinen
Prompt am Handy und keine Zeilenbearbeitung dort; IR schickt ganze Zeilen.
Die Sitzung behält ihren Zustand (`cd`, Variablen). Ein laufender Befehl
lässt sich nicht mit Strg+C abbrechen; **Neu starten** beendet die Sitzung.
Verlauf (100 Einträge) je Handy, Farbcodes werden entfernt, die Ausgabe ist
auf 400 000 Zeichen begrenzt (ältere Zeilen fallen weg).

### Einstellungen (ab v0.288.0)

`adb einstellungen` oder der Reiter **Einstellungen**: `settings list|get|
put|delete` in `system`, `secure`, `global`. Suche über Schlüssel und Wert.
Ein Klick auf den Wert ändert ihn, danach liest IR den Wert neu — lehnt
Android still ab, zeigt der Hinweis den tatsächlich gespeicherten Wert.
Schlüssel nur aus Buchstaben, Ziffern und `_ . - :`, Werte einzeilig und
immer zitiert. Jede Änderung dieser Sitzung steht unten mit **Rückgängig**
(alten Wert zurückschreiben bzw. neu angelegten Schlüssel löschen).

### Netz & Ports (ab v0.288.0)

`adb ports` oder der Reiter **Netz & Ports**:

- Adressen aus `ip -o addr` (ohne Loopback), kopierbar.
- **Weiterleitung** Mac → Handy: `adb forward tcp:<Mac> tcp:<Handy>` oder
  `localabstract:<Name>`; **Rückwärts** Handy → Mac: `adb reverse`.
  Entfernen per ×.
- **DevTools**: die Sockets aus `/proc/net/unix` (`chrome_devtools_remote`,
  `webview_devtools_remote_<pid>`). „Weiterleiten“ nimmt einen freien Mac-Port
  (`tcp:0`) und nennt ihn; in Chrome am Mac unter chrome://inspect →
  Configure eintragen, oder „Seiten anzeigen“ öffnet `/json/list`.

## Spiegeln (scrcpy)

Spiegeln nutzt [scrcpy](https://github.com/Genymobile/scrcpy) — einmal
`brew install scrcpy`; fehlt es, zeigt die Karte den Befehl zum Kopieren.
Optionen (werden gemerkt): Bildschirm oder **Kamera** (scrcpy 2.2+,
Android 12+), Ton (Android 11+), Aufnahme nach Downloads, Handy-Bildschirm aus,
wach halten, Größe, **echte Tastatur/Maus** (scrcpy 2.4+, Umlaute und Kürzel
gehen) und **nur eine App** auf einer eigenen virtuellen Anzeige (scrcpy 3+ —
das Handy bleibt dabei bedienbar). Optionen, die die installierte Version
nicht kennt, werden nicht angeboten. scrcpy bekommt das adb von IR über die
Umgebungsvariable `ADB`, es startet also keinen zweiten adb-Server.

## Apps installieren

Dateien aufs Popup ziehen (es bleibt dabei offen) oder „APK installieren“:
eine `.apk`, ein `.apks`/`.apkm`/`.xapk`-Paket, mehrere `.apk`-Dateien einer
App oder ein Ordner damit (genau das, was „APK sichern“ bei Split-Apps
erzeugt). Fehlercodes wie `INSTALL_FAILED_VERSION_DOWNGRADE` werden als Satz
erklärt.

## Screenshot & Aufnahme

- **Screenshot** (`exec-out screencap -p`) landet direkt im **Mac-Clipboard
  und im IR-Verlauf** — sofort überall einfügbar. Der Screenshot-Sound folgt
  der Settings-Auswahl.
- **Aufnahme** startet `screenrecord` auf dem Gerät; „Stoppen" beendet sauber,
  zieht die MP4 nach `~/Downloads/android-record-<ts>.mp4` und zeigt sie im
  Finder.

## Grenzen (ehrlich)

- `input text` kann nur **ASCII** zustellen — Umlaute/Emoji lehnt das Panel
  mit Hinweis ab, statt kaputte Zeichen zu senden.
- Bluetooth-Toggle via `svc bluetooth` funktioniert nicht auf jeder
  Android-Version (herstellerabhängig eingeschränkt).
- Leistung und Bluetooth folgen in der Werkbank.
- Simulationen (Akku, Ruhemodus, Demo-Modus) bleiben am Handy aktiv, bis
  zurückgesetzt wird; solange zeigt „Steuern“ ein gelbes Banner mit
  „Alles zurücksetzen“.
- `cmd clipboard` (Text in die Handy-Zwischenablage) ist seit Android 10 für
  adb gesperrt — deshalb gibt es dafür keinen Knopf.
- Alle Werte werden vor jedem Shell-Aufruf strikt validiert (Paketnamen,
  Keycodes, Koordinaten-Ranges, IP:Port) — Shell-Metazeichen kommen nie durch.

## Sicherheit

Jede Geräte-Interaktion läuft über die von ADBOSS erprobten Kommandoformen.
Text-Eingaben, Links und alle freien Werte werden POSIX-korrekt gequotet (`sh_quote`) (`'\''`-Form — Backslash-Escaping
existiert in Single-Quotes nicht und wäre eine Injection-Lücke gewesen;
Sicherheitsreview 2026-08-24, per Test gepinnt).
