# `music` — lizenzsichere Musik-Erzeugung — Design

Stand 2026-12-11. Grundlage: der Auftrag „Lizenzsichere Musik-Erzeugung in
inspector-rust einbauen" und der vom Nutzer freigegebene Spike
(`~/Library/Application Support/InspectorRust/music-spike/out/RESULTS.md`,
`LICENSES.md`, `measurements.jsonl`, Skripte `scripts/gen.py`, `harness.py`,
`run.sh`, `batch.sh`). Gewählter Motorpfad: **PyTorch auf MPS mit bfloat16**
(Spike-Pfad „b"). Plan: `docs/superpowers/plans/2026-12-11-music.md`.

## Absicht

`music deep house 122 bpm warm chillig` erzeugt **lokal** einen neuen,
**instrumentalen** Track in diesem Stil, den der Nutzer kommerziell in eigenen
Apps, Spielen, Produktseiten und Trailern verwenden darf. Keine Cloud, keine
GEMA, keine Lizenzgebühren, keine Kopie eines bestimmten Songs.

## Feste Entscheidungen (aus dem Auftrag, nicht neu verhandelt)

1. **Drei Eingabewege**
   - **Text-Stil** — Genre, BPM, Tonart, Stimmung, Instrumente, Länge.
   - **„Ähnlich wie" (Vorlage)** — Audiodatei per Pfad, Finder-Auswahl oder
     Drag & Drop (wie `transcribe`). Die App misst Eckdaten und Struktur (Länge,
     Abschnitte intro/build/drop/outro) und baut daraus einen **editierbaren**
     Prompt.
   - **„Nur Eckdaten"** — aus der Datei werden nur Tempo, Tonart, Energie und
     Helligkeit übernommen.
2. **Motor:** ACE-Step 1.5, lokal, Apple Silicon über MPS.
3. **Nur instrumental.**
4. **Kein Kopie-Check bei reiner Texteingabe.** Das Restrisiko ist akzeptiert
   und steht als Hinweis in der Oberfläche und im Lizenz-Beleg.
5. **Genre und Stimmung trägt der Nutzer bei Datei-Eingabe selbst ein.** Kein
   Tagging-Modell. Die Analyse misst nur Tempo, Tonart, Energie/Lautheit,
   Helligkeit, Länge und Abschnittsgrenzen.

Schlüsselwörter: `music` und `musik` sind frei (geprüft 2026-12-11:
`core/frontend/src/lib/commands.ts` hat keinen Eintrag; `track` und `sound` sind
vergeben). `musik`/`music` stehen nur als Suchsynonyme der Spotify-Settings-
Sektion in `lib/settings-sections.ts` — das ist keine Kollision (Settings-
Treffer erscheinen unter Befehlszeilen), die neue Settings-Sektion bekommt
andere Synonyme (siehe „Einstellungen").

## Rechtlicher Kern

### Die Vorlage geht nie in die Erzeugung

Das ist die wichtigste Zusicherung des ganzen Features und wird **dreifach**
gesichert, nicht einfach:

1. **Protokoll, auf Typ-Ebene.** Der Erzeugungsauftrag
   `music_protocol::GenerateJob` enthält ausschließlich Prompt-Text, Zahlen und
   Seeds: `job_id: String`, `caption: String`, `bpm: Option<u16>`,
   `key: Option<Key>` (Enum, 24 Werte), `time_signature: u8`,
   `duration_s: f32`, `seeds: Vec<u32>`, `steps: u8`. **Kein `PathBuf`, kein
   Feld für Audio, keine Datei-Referenz — auch nicht für die Ausgabe**: der
   Helfer schreibt in sein Arbeitsverzeichnis, das die App beim Start setzt.
   `#[serde(deny_unknown_fields)]`. Tests pinnen (a) die exakte Feldmenge des
   serialisierten Auftrags gegen eine Allowlist, (b) dass JSON mit
   `reference_audio`, `src_audio`, `audio_codes`, `audio`, `path`, `template`
   oder `task_type` abgewiesen wird, (c) per Quelltext-Pin, dass
   `GenerateJob` kein `PathBuf`/`Path`/`Vec<u8>`/`f32`-Array-Feld trägt.
2. **Prozess-Trennung.** Analyse (liest die Vorlage) und Erzeugung laufen in
   **getrennten Helfer-Prozessen**. Ein Erzeugungsprozess wird mit
   `--mode generate` gestartet und nimmt nur `Command::Generate` an; jedes
   andere Kommando beendet ihn mit `music.wrong_command`. Die App-Funktion, die
   ihn startet (`music::client::spawn_generate`), nimmt nur `&GenerateJob`.
   Der Pfad der Vorlage existiert im Erzeugungsprozess nie — weder als
   Argument noch als Umgebungsvariable noch als cwd.
3. **ACE-Step-Aufruf.** Der Helfer baut `GenerationParams` mit expliziten
   Werten `task_type="text2music"`, `reference_audio=None`, `src_audio=None`,
   `audio_codes=""`, `audio_cover_strength` unverändert, `lyrics="[Instrumental]"`,
   `instrumental=True`, `thinking=False`, alle `use_cot_*=False`, und prüft sie
   nach dem Bau per `assert`. Ein Rust-Quelltext-Pin liest
   `music-helper/ir_music/generate.py` und verlangt genau diese Zeilen; jedes
   Vorkommen von `reference_audio=`/`src_audio=` mit anderem Wert als `None`
   macht den Test rot. Die Modi `cover`, `repaint`, `lego`, `extract`,
   `complete` werden nie benutzt.

Zusätzlich: Der Helfer läuft immer mit `HF_HUB_OFFLINE=1`,
`TRANSFORMERS_OFFLINE=1`, und die Download-Funktionen von ACE-Step sind wie im
Spike durch einen harten Fehler ersetzt — **Audio verlässt den Mac nie**, und
ein Modell-Update kommt nie still herein.

### Ähnlichkeits-Check (nur bei Vorlage, in beiden Datei-Modi)

Auch „Nur Eckdaten" prüft: die Datei liegt ja vor, und eine Prüfung mehr
schadet nicht. Reine Texteingabe prüft nicht (Entscheidung 4).

- **Merkmale** (im Analyse-Helfer, librosa) für Vorlage und jede Variante,
  **taktsynchron** (beat-synchron), damit Tempo ±5 % automatisch neutralisiert
  ist:
  - `chroma: Vec<[f32; 12]>` — `chroma_cqt` des harmonischen Anteils (HPSS),
    Median je Beat, L2-normiert (Harmonie/Akkordfolge).
  - `melody: Vec<Option<u8>>` — dominante Tonklasse je Beat aus dem oberen
    Register (CQT ab C4, nur wenn die Salienz über einer Schwelle liegt;
    sonst `None`) — als Proxy für Melodie/Hook. Verglichen wird die
    **Intervallfolge**, also transpositionsinvariant.
  - `rhythm: Vec<[f32; 4]>` — Onset-Stärke je Viertel-Subdivision eines
    Beats, normiert.
- **Rust, reiner Kern** `core/rust-lib/src/music/similarity.rs`:
  - Fensterweise Subsequenz-DTW: Fenster von 32 Beats (8 Takte 4/4), Schritt 8
    Beats, jedes Fenster der Variante gegen die ganze Vorlage. So wird ein
    **kopierter Hook von 8 Takten** auch dann gefunden, wenn der Rest anders
    ist.
  - Harmonie: Kosinus-Kosten, Maximum über alle 12 Transpositionen.
  - Melodie: Kosten 0 bei gleichem Intervall, `|Δ|/6` (zirkulär) sonst,
    `None` gegen alles 0,5.
  - Rhythmus: Kosinus-Kosten.
  - Fenster-Ähnlichkeit = `1 − normierte Pfadkosten`.
  - `score = max(melody, 0,7·harmony + 0,3·rhythm)` je Fenster, Gesamtwert =
    Maximum über die Fenster. Rhythmus allein blockiert nie (Genres teilen
    Schlagmuster); eine übernommene Melodie blockiert allein.
  - `verdict = TooClose`, wenn `score ≥ TOO_CLOSE`, sonst `Clear`.
- **Kalibrierung** (Stufe 3 des Plans): Testpaare aus einem deterministischen
  Synthesizer (`music-helper/tools/make_calibration.py`, nur numpy):
  **hoch** = identisch, transponiert (+3/−2 Halbtöne), Tempo +5 %/−5 %
  (tonhöhenerhaltend gestreckt), „Hook-Kopie" (fremder Track mit 8 Takten der
  Vorlagen-Melodie); **niedrig** = fremde Stücke, darunter „harte" Negative
  (gleiches Genre, gleiches Tempo, gleicher Drum-Loop, andere Akkordfolge und
  Melodie). Die Merkmale werden einmal mit dem Helfer berechnet und als kleine
  JSON-Fixtures eingecheckt (`core/rust-lib/src/music/fixtures/calibration/`),
  damit `cargo test` ohne Python läuft. `TOO_CLOSE` liegt mittig zwischen dem
  höchsten Negativ und dem niedrigsten Positiv; ein Test pinnt **alle
  Positiven ≥ `TOO_CLOSE`** und **alle Negativen ≤ `TOO_CLOSE − MARGIN`**
  (`MARGIN = 0,05`). Ein ignorierter Test berechnet die Fixtures neu und
  meldet Abweichungen (Fixture veraltet).
- **Sperre:** Eine Variante mit `TooClose` wird angezeigt („zu nah", mit
  Wert), ist aber **nicht exportierbar** — der Export-Befehl in Rust prüft
  selbst (`music::export::export_allowed`), nicht nur die Oberfläche. Eine
  Variante aus einem Datei-Modus **ohne** Prüfergebnis (Analyse
  fehlgeschlagen, noch nicht gelaufen) ist ebenfalls gesperrt (**fail
  closed**, `music.not_checked`). Text-Modus-Varianten haben kein
  Prüfergebnis und sind frei.
- **Bewusst konservativ:** Eine sehr gebräuchliche Akkordfolge
  (i–VI–III–VII) im selben Rhythmus kann „zu nah" ergeben, obwohl Akkordfolgen
  allein selten schutzfähig sind. Das ist gewollt: der Nutzer erzeugt neu
  (anderer Seed). Die Doku sagt das.

### Lizenzen

- Spike-Prüfung (`LICENSES.md`): ACE-Step-1.5-Code MIT, Gewichte MIT (Karte
  erlaubt kommerzielle Nutzung), Qwen3-Embedding Apache-2.0, torch BSD-3,
  transformers/diffusers/accelerate Apache-2.0. **Kein** MusicGen
  (CC BY-NC), **keine** Essentia-Modelle (CC BY-NC-SA).
- `pytorch-wavelets` wird **nicht installiert**: ACE-Step lädt es nur lazy für
  DCW (`acestep/models/common/dcw_loader.py`), das wir nie einschalten. Ein
  Quelltext-Pin verlangt, dass der Helfer DCW nicht aktiviert.
- `frozendict` (LGPL-3.0) bleibt als unveränderte Bibliotheksabhängigkeit
  erlaubt (dokumentiert).
- **Neu für die Analyse:** librosa (ISC), numba/llvmlite (BSD-2), numpy/scipy
  (BSD-3), scikit-learn/joblib/pooch/lazy_loader (BSD-3), audioread (MIT),
  msgpack (Apache-2.0), decorator (BSD-2), soundfile (BSD-3, bündelt
  libsndfile LGPL-2.1 als dynamische Bibliothek), soxr (LGPL-2.1, dynamisch,
  unverändert). Diese Liste ist **vorläufig**; Stufe 1 erzeugt mit
  `music-helper/tools/license_audit.py` aus der echten Umgebung
  `music-helper/licenses.json` (jedes Paket des Locks mit Version und Lizenz
  aus den Metadaten **und** der LICENSE-Datei). Ein Rust-Test pinnt: jedes
  Paket aus `requirements.lock` hat einen Eintrag; jede Lizenz liegt in der
  Allowlist {MIT, BSD-2/3-Clause, ISC, Apache-2.0, PSF-2.0, MPL-2.0, Unlicense,
  0BSD, CC0-1.0, HPND, LGPL-2.1(+) / LGPL-3.0 nur als unveränderte Bibliothek};
  `UNKNOWN`, `GPL`, `AGPL`, `CC-BY-NC*`, „research only" sind rot; die Namen
  `audiocraft`, `musicgen`, `essentia*` sind verboten.
- `docs/music.md` enthält die vollständige Tabelle.

### Hinweis in App und Beleg (i18n, en + de)

„KI-erzeugte Musik ist in Deutschland/der EU nach heutiger Rechtslage
vermutlich nicht urheberrechtlich geschützt. Du darfst sie nutzen, auch
kommerziell — du kannst aber Dritten nicht verbieten, sie ebenfalls zu nutzen.
Bei reiner Texteingabe findet kein Kopie-Check statt; ein Restrisiko, dass
ein Ergebnis einem bestehenden Stück ähnelt, bleibt." Keys
`music.notice.copyright` / `music.notice.text_risk`.

## Motorpfad aus dem Spike und seine Folgen

Gemessen auf M1 Pro 16 GB unter Last anderer Apps (13–17 GB Swap bereits
belegt), Spike-Pfad b (PyTorch-MPS bf16, VAE auf PyTorch-MPS, Kachel 32):

| Größe | Wert |
|---|---|
| 150-s-Track | 136–161 s Ende-zu-Ende inkl. Laden, Erzeugung ⌀ 124 s (115–139) |
| Echtzeitfaktor (nur Erzeugung) | ≈ 0,83 |
| Modell laden | ≈ 20 s je Prozess |
| Peak phys_footprint | ≈ 11,5 GB (11,4–11,8) |
| Speicherdruck | **kritisch (Stufe 4) bei jedem Lauf**, kein Absturz |
| Swap-Wachstum | bis 4,5 GB je Lauf (Swap liegt auf dem Datenvolume) |
| Gewichte | 5,9 GB (DiT 4,5 GB, Qwen3-Embedding 1,1 GB, VAE 322 MB; LM entfernt) |
| Umgebung | 1,2 GB (uv, Python 3.12.11, torch 2.10.0) |

Rezept aus `scripts/gen.py`, unverändert übernommen:
- Handler-Unterklasse setzt `self.dtype = torch.bfloat16` in
  `_load_main_model_from_checkpoint` (Repo-Default auf MPS ist float32 →
  passt nicht in 16 GB).
- `initialize_service(config_path="acestep-v15-turbo", device="mps",
  use_mlx_dit=False)`, danach `use_mlx_vae=False; mlx_vae=None` (der MLX-VAE
  ließ den Footprint auf 21,6 GB steigen).
- `MAIN_MODEL_COMPONENTS` ohne LM; `ensure_main_model`/`ensure_dit_model`
  werfen; `HF_HUB_OFFLINE=1`.
- `GenerationConfig(batch_size=1, use_random_seed=False, seeds=[seed])`,
  8 Turbo-Schritte, WAV 48 kHz Stereo.

Folgen fürs Design:

- **Genau ein Auftrag zur Zeit.** Eine Warteschlange (max. 3 wartende
  Aufträge) in der App, nie zwei Helfer gleichzeitig.
- **Modell nach jedem Auftrag freigeben — der Erzeugungsprozess endet nach
  seinem Auftrag.** Begründung: 11,5 GB Peak auf 16 GB treiben den Druck auf
  kritisch; ein warm gehaltenes Modell hielte im Leerlauf noch mehrere GB
  (Gewichte bf16 ≈ 5–6 GB plus MPS-Cache) und verdrängt Arbeitsspeicher der
  Apps, mit denen der Nutzer gerade arbeitet — für eine Funktion, die selten
  läuft. Die Kosten (≈ 20 s Laden je Auftrag) sind bei 124 s Erzeugung je
  150-s-Variante ≈ 15 % und fallen **einmal je Auftrag** an, nicht je
  Variante: alle 2–4 Varianten eines Auftrags laufen **nacheinander im selben
  Prozess** (`batch_size=1`, `torch.mps.empty_cache()` + `gc.collect()`
  zwischen Varianten), dann beendet sich der Prozess. Ein Prozess-Ende gibt
  sicher alles frei (MPS-Puffer inklusive), was kein `empty_cache` garantiert.
- **Länge 10–150 s.** 150 s ist gemessen; längere Längen sind ungemessen und
  werden erst nach einer Messung freigegeben (Folgearbeit).
- **Speicherplatz-Wächter** (App-seitig, wie `harness.py`): Start nur bei
  ≥ 4,5 GB frei (sonst `music.disk_low`, mit Zahlen; kein stilles Warten wie
  im Spike — die Oberfläche bietet „erneut versuchen"); während des Laufs
  misst ein Wächter-Thread alle 0,5 s den freien Platz (`free_space::current`)
  und beendet die Prozessgruppe unter 3 GB (`music.disk_abort`).
- **Speicherdruck-Wächter:** Start wird verweigert, wenn der Druck **vor**
  dem Start schon kritisch ist (`music.memory_critical`); bei „warn" startet
  der Auftrag mit sichtbarem Hinweis. **Während** des Laufs ist kritisch
  erwartet (Spike: jeder Lauf) und **kein** Abbruchgrund. Abgebrochen wird
  hart, wenn der phys_footprint des Helfers 14 GB übersteigt (Spike-Maximum
  11,8 GB; `music.footprint_abort`). Druck und Footprint werden über die
  vorhandenen Leser in `pulse/macos.rs` gelesen (`pressure_level` wird
  `pub(crate)`; der Footprint über denselben `proc_pid_rusage`-Weg wie der
  Prozess-Scan).
- **Nicht gleichzeitig mit Transkription:** `music` verweigert den Start,
  während `transcribe_client::is_busy()` (Meeting, Diktat, Datei) — whisper
  large-v3-turbo braucht zusätzlich ≈ 1,5 GB (`music.transcribe_busy`).
- **Die Tray-App bleibt frei:** Torch läuft nur im Helfer; alle IPCs, die
  warten, sind `async` + `spawn_blocking`; Abstürze des Helfers kommen als
  synthetisches Fehlerereignis an.

## Architektur

```
App (Rust)                                    Python-Helfer (eigener Prozess)
music::client  ──JSON-Zeilen (stdin)──▶  python -I -m ir_music --mode generate|analyze|probe
  ▲ Event-Fan-out ◀──JSON-Zeilen (stdout)──    (Umgebung unter …/InspectorRust/music/env)
music::job (reiner Zustand, apply/finish)
music::setup (Umgebung, Gewichte, uv)
music::similarity / prompt / sections / loops / loudness / wav_io (rein, getestet)
music::export / library / receipt
```

### Protokoll-Crate `music-protocol` (neu, Workspace-Mitglied)

Nach dem Vorbild `transcribe-protocol/src/lib.rs`: eine JSON-Zeile je Nachricht,
`Command` mit `"cmd"`-Tag, `Event` mit `"event"`-Tag, `encode`/`decode_*`,
plattformfrei, nur serde. Die Python-Seite (`ir_music/protocol.py`) spiegelt die
Typen; ein Rust-Test liest `protocol.py` und vergleicht die Varianten- und
Feldnamen (Drift-Pin, wie die TS-Spiegel im Haus).

```rust
pub enum Command {            // tag "cmd", snake_case
    Probe,                    // Umgebung prüfen → Ready
    Generate(GenerateJob),    // nur im Modus generate
    Analyze { path: PathBuf, want_features: bool }, // nur im Modus analyze
    Shutdown,
}
pub enum Event {              // tag "event"
    Ready { helper_version: String, torch: String, mps: bool, cuda: bool, python: String },
    Progress { phase: Phase, variant: u8, of: u8, done: u32, total: u32 },
    Variant { index: u8, seed: u32, file_name: String, duration_s: f32,
              gen_ms: u64, peaks: Vec<[f32; 2]> },   // file_name relativ zum cwd
    Analysis(Analysis),
    Done,
    Error { error: String },  // Sentinel, z. B. "music.mps_unavailable"
}
pub enum Phase { Load, Generate, Decode, Write, Analyze }
pub struct Analysis {
    pub duration_s: f32, pub bpm: f32, pub bpm_confidence: f32,
    pub key: Option<Key>, pub key_confidence: f32,
    pub lufs: f32, pub energy: f32, pub brightness_hz: f32,
    pub beats_s: Vec<f32>, pub downbeat_phase: u8,
    pub boundaries_s: Vec<f32>, pub section_energy: Vec<f32>,
    pub features: Option<Features>,
}
pub struct Features { pub chroma: Vec<[f32; 12]>, pub melody: Vec<Option<u8>>, pub rhythm: Vec<[f32; 4]> }
```

`Key` ist ein Enum (12 Grundtöne × Dur/Moll) mit `as_acestep()` → die
Schreibweise, die ACE-Step erwartet (Stufe 2 prüft sie gegen
`acestep/constants.py` und pinnt sie).

### Analyse-Ort: im Python-Helfer (librosa), Ähnlichkeit/Abschnitte/Prompt in Rust

Entscheidung und Begründung:
- Tempo-/Beat-Tracking, Constant-Q-Chroma, HPSS und Struktur-Segmentierung
  sind in librosa ausgereift; ein Nachbau in Rust (ohne vorhandene Crate dieser
  Qualität) wäre viel Code mit eigenem Fehlerrisiko — genau dort, wo die
  rechtliche Prüfung ruht.
- Die Python-Umgebung existiert ohnehin (Motor). librosa kostet ≈ 100 MB
  zusätzlich und ist ISC-lizenziert (Abhängigkeiten oben).
- Der Analyse-Prozess importiert **kein torch** (Module lazy importiert) und
  braucht deshalb kaum Speicher; numba-Cache unter
  `…/InspectorRust/music/cache/numba`.
- Alles, was **entscheidet**, bleibt in Rust und ist ohne Python testbar:
  Ähnlichkeitswert und Urteil (`similarity.rs`), Abschnitts-Beschriftung
  intro/build/drop/outro aus Grenzen + Energie (`sections.rs`), Prompt-Bau
  (`prompt.rs`), Loudness, Loop-Schnitt, Export-Sperre. Python liefert nur
  Messwerte.

### App-Seite `music::client` + `music::job`

Nach `transcribe_client.rs`, aber **ein Prozess je Auftrag** statt eines
langlebigen:
- `spawn(mode, cwd)` startet `<env>/bin/python -I -m ir_music --mode <mode>`
  mit eigener Prozessgruppe (`setsid` via `pre_exec` / `process_group(0)`),
  cwd = Auftragsordner der Bibliothek (generate) bzw. privater
  Temp-Ordner 0700 (analyze), stderr in `…/music/logs/helper-<datum>.log`
  (rotierend, nie in den App-Log gemischt — torch ist laut).
- Leser-Thread dekodiert Events; endet stdout ohne `Done`/`Error`, sendet der
  Client ein synthetisches `Error { error: "music.helper_died" }`.
- **Abbrechen** = `SIGTERM` an die Gruppe, nach 2 s `SIGKILL`; halbe
  Variantendateien werden gelöscht; Ergebnis `Cancelled`.
- `music::job::Job` ist **rein**: `apply(&mut self, &Event, now_ms)` und
  `finish(&mut self, Exit, now_ms)`. Zusicherungen (getestet):
  Fortschritt läuft nie rückwärts (auch nicht über Phasen hinweg —
  Gesamtfortschritt = Variante + Phasenanteil), eine `Variant` mit unbekanntem
  Index wird ignoriert, `finish` setzt jede noch „laufende" Variante auf
  fehlgeschlagen/abgebrochen — **keine Zeile hängt auf „läuft"**.
- Warteschlange (`music::queue`): FIFO, max. 3 wartend, ein Worker-Thread
  `ir-music`, der die Wächter (Platz, Druck, Footprint) während des Laufs
  bedient. Ereignis `music-progress` (gedrosselt ~8/s) und `music-done`.
- Fehler sind Sentinels (`music.*`); `music::user_error` macht daraus Sätze
  über den i18n-Katalog (wie `transcribe::user_error`).

### Umgebung: Einrichtung beim ersten Gebrauch (`music::setup`)

Ort: `~/Library/Application Support/InspectorRust/music/` — `bin/uv`,
`python/` (uv-verwaltetes CPython 3.12.11), `env/` (venv), `src/` (ACE-Step-
Tarball), `cache/`, `logs/`, `library/`. Gewichte bleiben unter
`…/InspectorRust/models/music/checkpoints` (neben `models/` der
Transkription). Schritte, je mit Fortschritt und Abbrechen:

1. **uv** — gepinnte Version (Stand Stufe 1: die Version, gegen die der Lock
   gebaut wurde) als `uv-aarch64-apple-darwin.tar.gz` aus dem GitHub-Release,
   sha256 gepinnt, nach `bin/uv`. `IR_MUSIC_UV` überschreibt (Entwicklung).
2. **Python** — `uv python install 3.12.11` in `python/`.
3. **Umgebung** — `uv venv env --python 3.12.11`, dann
   `uv pip install --require-hashes -r requirements.lock` (gepinnt, aus der
   Spike-Umgebung abgeleitet, ohne gradio/fastapi/uvicorn/mlx/pytorch-wavelets,
   plus librosa-Kette), dann ACE-Step aus dem gepinnten Tarball
   `github.com/ACE-Step/ACE-Step-1.5/archive/ca1e85fe….tar.gz` (sha256
   gepinnt) mit `--no-deps`, dann `ir_music` aus dem App-Bundle mit
   `--no-deps` (bei geänderter Helfer-Version neu).
4. **Gewichte** — gegen `music-helper/weights.manifest.json` (Datei, Größe,
   sha256; HF-Revision `19671f40…`, LM ausgeschlossen) prüfen; fehlende oder
   falsche Dateien per HTTP-Range mit Fortsetzung von
   `huggingface.co/ACE-Step/Ace-Step1.5/resolve/<rev>/<datei>` laden
   (`.part`, Hash-Prüfung, dann rename). **Vorhandene Gewichte aus dem Spike
   werden wiederverwendet** (gleicher Ort, Hash-Prüfung ≈ 15–30 s statt
   5,9 GB Download). Die Gewichte enthalten Python-Code
   (`modeling_acestep_v15_turbo.py`, `trust_remote_code`) — er ist durch den
   Hash im Manifest gedeckt.
5. **Prüfen** — `--mode probe`: `Ready` muss `mps: true`, `cuda: false`
   melden und die torch-Version muss dem Lock entsprechen; sonst Abbruch mit
   `music.mps_unavailable` / `music.wrong_torch` (eine CPU- oder CUDA-torch
   wird nie benutzt).

Platzbedarf, in der Oberfläche vor dem Start genannt: Download ≈ 0,4 GB
(uv, Python, Wheels) plus 5,9 GB Gewichte, falls nicht vorhanden; auf der
Platte ≈ 1,3 GB Umgebung + 5,9 GB Gewichte. Einrichtung startet nur mit
≥ Bedarf + 4,5 GB frei. Die reine Zustandsmaschine `SetupPlan::from_probe`
(was fehlt → welche Schritte) ist getestet; ein abgebrochener Schritt
hinterlässt nur `.part`/Temp-Ordner, die der nächste Lauf aufräumt bzw.
fortsetzt. Nichts außerhalb von `music/` und `models/music/` wird je
gelöscht; das Spike-Verzeichnis `music-spike/` wird nie angefasst (der Nutzer
kann es selbst entfernen).

Bundle: `scripts/bundle-music-helper.sh` kopiert `music-helper/` (Python-
Quellen, `requirements.lock`, `weights.manifest.json`, `acestep.pin`,
`licenses.json`) nach `Contents/Resources/music-helper/` vor dem Signieren
(`install-macos.sh`, `pack-macos-release-dmg.sh`; nur arm64). Entwicklung:
`IR_MUSIC_HELPER_DIR`.

### Plattform

Nur macOS auf Apple Silicon: `CommandSpec.platform = ["mac"]`, dazu
`music::supported()` = `cfg!(all(target_os = "macos", target_arch =
"aarch64"))` zur Laufzeit (Intel-Mac → `music.unsupported`). Die IPCs sind
überall registriert und antworten außerhalb mit dem Sentinel (wie
`transcribe_client`) — keine `cfg`-Inseln in `lib.rs`. Das Intel-DMG bekommt
keinen Helfer.

## Oberfläche

`MusicPanel` (lazy, Vorschau-Spalte), Befehl `music`, Alias `musik`
(`kind: "music"`), in `PANEL_KINDS` **mit `keepArg`**, **show-while-typed**:
Tippen füllt nur das Formular, **nichts läuft beim Tippen** — Einrichtung,
Analyse und Erzeugung starten ausschließlich auf Enter/Knopf (Spotify-Muster:
`musicRun`-Zähler, einmal je Signal behandelt über eine Modul-Variable, damit
ein Remount nichts wiederholt).

Argument-Grammatik (rein, `lib/music.ts::parseMusicArg`, getestet):
Freitext = Stil; `122 bpm`/`122bpm`; Tonart `a minor`, `am`, `c#m`,
`f# major`, `es-dur`, `a-moll`; Länge `90s`, `2:30`, `2min`; Varianten `x3`
(2–4); `--like <pfad>` / `--meta <pfad>` oder ein nackter, existierender
Audio-Pfad (= like); `library`/`bibliothek` als erstes Wort öffnet die
Bibliothek. Unbekanntes bleibt Teil des Stils.

Zustände:
1. **Nicht eingerichtet** — Karte mit Bedarf (Download, Platte, freier Platz),
   „Einrichten", danach Schrittliste mit Fortschritt und „Abbrechen".
2. **Bereit** — Modus-Chips Text · Ähnlich wie Datei · Nur Eckdaten; Felder
   Stil, BPM, Tonart, Länge (10–150 s), Varianten (2–4), Seed (zufällig/fest);
   Datei über Finder-Auswahl-Knopf, Drag & Drop (Fenster-`onDragDropEvent`,
   Popup währenddessen gepinnt wie im Snippets-Tab), Pfad im Argument. Bei
   Datei: Analyse-Karte (Tempo, Tonart, LUFS, Energie, Helligkeit, Länge,
   Abschnitts-Zeitleiste) und der **editierbare Prompt** (`prompt.rs`);
   „Nur Eckdaten" übernimmt nur Tempo/Tonart/Energie/Helligkeit in die Felder.
   Schätzung der Dauer: `20 s + Varianten × Länge × RTF` mit dem zuletzt
   gemessenen RTF (Start: 0,85).
3. **Läuft** — Fortschritt je Variante, Restzeit, „Abbrechen"; der Auftrag
   läuft weiter, wenn das Popup schließt (Status-Toast bei Fertig).
4. **Ergebnis** — Varianten **nebeneinander** (2–4 Spalten), je Wellenform
   (Min/Max-Paare aus dem `Variant`-Event — der Helfer rechnet sie, keine
   WAV-Leselogik im Frontend), Wiedergabe (`<audio>` über `convertFileSrc`;
   der Asset-Scope bekommt
   `$HOME/Library/Application Support/InspectorRust/music/library/**`),
   Erzeugungszeit + Echtzeitfaktor, bei Datei-Modus Ähnlichkeitswert mit
   ✓ / „zu nah", Export-Knöpfe (gesperrt bei „zu nah"/ungeprüft, mit Grund),
   Loop-Export, „Gleicher Seed nochmal".
5. **Bibliothek** (`music library`) — frühere Aufträge mit Prompt, Seed,
   Beleg, Wiedergabe, Export, „Nochmal mit gleichem Seed", Löschen
   (zweistufig inline, nie `window.confirm`), Stern = vom automatischen
   Aufräumen ausgenommen.

Hinweise (immer sichtbar, klein): Urheberrechts-Hinweis; bei Text-Modus das
Restrisiko; während des Laufs „Speicherdruck wird kritisch, andere Apps
können kurz langsamer werden".

Keine Wiedergabe startet von selbst. Animationen nach
`.claude/rules/animation.md` (nur opacity/transform, Tokens).

## Export

- **Ziel:** `~/Downloads`, **nie überschreibend** — Name über
  `transcribe_out::free_stem(dir, stem, &["wav","license.json"], &[])` bzw.
  mit `m4a`/`mp3`, Schreiben über temp + `transcribe_out::move_new`.
  Stamm = `<stil-slug>-<seed>` (Slug wie `sanitize_file_slug`).
- **WAV** 48 kHz Stereo, **PCM 24 Bit**. Bibliothek speichert das Modell-
  Ergebnis ebenfalls als WAV 24 Bit (≈ 41 MB je 150 s), damit Rust ohne
  Decoder-Abhängigkeit lesen kann (`music::wav_io`, Lesen 16/24/32-Bit PCM
  und float32, Schreiben 24 Bit).
- **M4A** (AAC 256 kbit/s) und **MP3** (320 kbit/s, nur wenn das gefundene
  ffmpeg `libmp3lame` kann — sonst Knopf gesperrt mit Grund) über
  `ffmpeg_util::ffmpeg_path()` aus der normalisierten WAV-Zwischendatei.
  ffmpeg ist ein Werkzeug des Nutzers, nicht gebündelt (wie bei den übrigen
  ffmpeg-Funktionen).
- **Lautheit:** Ziel **−14 LUFS integriert, True Peak ≤ −1,0 dBTP**.
  Begründung: gleiches Ziel wie die Plattform-Presets des Record-Exports
  (Stufe 9) und der Streaming-Plattformen; Spiele/Seiten pegeln ohnehin selbst
  herunter, lauter als −14 ist nie nötig. Messung in Rust (`loudness.rs`,
  ITU-R BS.1770-4: K-Filter, 400-ms-Blöcke 75 % Überlappung, Gates −70 LUFS /
  −10 LU; True Peak über 4-fach-Überabtastung), dann **eine** Verstärkung; wenn
  der True Peak danach über −1 dBTP läge, wird die Verstärkung gesenkt (kein
  Limiter, keine Klangfärbung) und das **erreichte** LUFS steht im Beleg.
  Tests gegen EBU Tech 3341 (1-kHz-Sinus Stereo −23 dBFS → −23,0 ± 0,1 LUFS;
  −33 → −33,0) und einen True-Peak-Fall (Sinus mit Inter-Sample-Spitze).
- **Nahtloser Loop-Export** (nur WAV — AAC/MP3 haben Encoder-Vorlauf und
  -Auffüllung, das gibt an der Naht eine Lücke; die Oberfläche sagt es):
  Taktraster aus den Beats der **Variante** (Analyse-Lauf über die eigene
  Ausgabe, 4/4, Taktphase = die Beat-Phase mit der höchsten Onset-Summe);
  der Nutzer wählt 4/8/16/32 Takte und verschiebt den Start taktweise.
  `loops.rs` (rein): Schnitt `[s, e)` exakt auf Sample-Grenzen; die ersten
  `X` Samples werden gleichleistungs-überblendet mit dem Material **nach**
  `e` (`out[i] = a[s+i]·sin + a[e+i]·cos`, X = 30 ms), sodass `out[last]` →
  `out[0]` denselben Übergang hat wie `a[e−1]` → `a[e]`. Test: Sinus mit
  nicht ganzzahliger Periodenzahl im Loop; die Naht (zweimal hintereinander
  gespielt) hat eine Hochpass-Energie (erste Differenz, 10-ms-Fenster) ≤ 1,5 ×
  Median der übrigen Fenster, während der naive Schnitt deutlich darüber liegt
  (Gegenprobe im selben Test, damit der Test nicht blind ist). Länge exakt
  `Takte × 4 × 60/BPM × 48000` gerundet. Loop wird ebenfalls auf −14 LUFS
  normalisiert.

## Lizenz-Beleg

Je Export eine `<stamm>.license.json` neben der Audiodatei (Schema
`ir.music.receipt/1`):

```json
{
  "schema": "ir.music.receipt/1",
  "file": "deep-house-122-418230.wav", "sha256": "…",
  "created": "2026-12-11T14:03:22+01:00", "app_version": "0.29x.0",
  "model": {"name": "ACE-Step 1.5 (acestep-v15-turbo)",
            "code": "github.com/ACE-Step/ACE-Step-1.5@ca1e85fe…", "code_licence": "MIT",
            "weights": "huggingface.co/ACE-Step/Ace-Step1.5@19671f40…", "weights_licence": "MIT",
            "text_encoder": "Qwen3-Embedding-0.6B (Apache-2.0)"},
  "engine": {"torch": "2.10.0", "device": "mps", "dtype": "bfloat16", "steps": 8},
  "mode": "text|like|meta",
  "prompt": "…", "bpm": 122, "key": "A minor", "duration_s": 90.0, "seed": 418230,
  "template": {"file_name": "…", "sha256": "…"} | null,
  "similarity": {"score": 0.41, "threshold": 0.72, "verdict": "clear"} | null,
  "loudness": {"target_lufs": -14.0, "achieved_lufs": -14.0, "true_peak_dbtp": -1.3},
  "loop": {"bars": 8, "start_s": 12.0, "crossfade_ms": 30} | null,
  "notice_en": "…", "notice_de": "…"
}
```

Von der Vorlage stehen nur **Dateiname und Hash** im Beleg, nie Audio.
Optional HTML/PDF über `report_style::shell` und `commands::write_report`
(ein Renderer, wie `loc`/`bench`), mit Signatur-Block (`shell` setzt ihn).

## Bibliothek

`…/InspectorRust/music/library/<job_id>/v<i>.wav` plus SQLite-Tabelle
`music_variants` in history.db (`id, job_id, created_ms, mode, caption, bpm,
key, duration_s, seed, steps, variant, file, gen_ms, analysis_json,
similarity_json, template_name, template_sha256, starred`; Schema in
`music::library::init_schema` aus `db::open`). Deckel 1,5 GB: älteste
Aufträge ohne Stern werden beim Einfügen gelöscht (nur Bibliotheksordner,
nie Exporte). „Nochmal mit gleichem Seed" stellt exakt dieselben Parameter
in einen neuen Auftrag. **Ehrlich dokumentiert:** MPS ist nicht bitgenau
deterministisch; derselbe Seed ergibt denselben Track „nahezu" — Stufe 2 misst
die Korrelation zweier Läufe und schreibt die Zahl in `docs/music.md`.

## Record-Editor

Eine „Als Musikspur in den Editor"-Schaltfläche nur, wenn sie billig ist:
Der Editor hat `editor_ipc::import_audio_into(app, dir, src)` und die
Bearbeitungs-Operation `track.add`. Stufe 5 baut den Knopf **nur**, wenn er
mit vorhandenen IPCs (offene Editor-Sitzung, `track.add` über den
Control-Edit-Pfad) in ≤ 1 Arbeitstag geht, ohne Editor-Code umzubauen; sonst
bleibt er Folgearbeit (dokumentiert in `docs/music.md`).

## Einstellungen

Sektion `music-gen` (Kategorie „Befehle"), Synonyme „musikerzeugung",
„music generation", „ace-step", „ki-musik" (nicht „musik"/„music" — die
gehören Spotify). Inhalt: Umgebungsstatus, belegter Platz (Umgebung,
Gewichte, Bibliothek), „Einrichten/Reparieren", „Umgebung entfernen" (löscht
nur `music/env`, `music/python`, `music/bin`, `music/src`; Gewichte separat
mit eigener Bestätigung), Bibliotheks-Deckel, Hinweistexte.

## i18n und Dokumentation

- Alle Texte in `locales/en.json` + `de.json` (`music.*`), Fehlersätze für
  jeden Sentinel; Hinweise in beiden Sprachen auch im Beleg.
- CommandDoc (`music`, Aliase `musik`, ≥ 3 Beispiele, ≥ 1 Tipp, Vorbehalte,
  `tagline_de`), `features.txt`, README-Matrix über `scripts/gen-docs.mjs`,
  CHANGELOG (Englisch, keine Pfade mit `/Users/<name>`), CLAUDE.md-Abschnitt,
  `docs/music.md` (Bedienung, Rechtliches, Lizenztabelle, Messwerte,
  Grenzen), Versionssprung je Stufe.

## Teststrategie

- **Rust, rein:** `music-protocol` (Feld-Allowlist des `GenerateJob`,
  Abweisen fremder Felder, Roundtrip, Drift-Pin gegen `protocol.py`),
  `job.rs` (Fortschritt monoton, keine hängenden Zeilen, unbekannte Indizes),
  `setup.rs` (`SetupPlan`), `similarity.rs` (DTW-Grundfälle, Transposition,
  Fenster/Hook, Kalibrier-Fixtures), `sections.rs`, `prompt.rs`,
  `loudness.rs` (EBU 3341), `loops.rs` (Klick-Test mit Gegenprobe),
  `wav_io.rs` (Roundtrip 24 Bit), `export.rs` (Sperre, nie überschreiben),
  `receipt.rs` (kein Vorlagen-Pfad/Audio im Beleg, Pflichtfelder), Lizenz-Pin
  (`licenses.json` × `requirements.lock`), Quelltext-Pins auf
  `generate.py` (text2music, kein reference/src audio, offline, kein DCW).
- **Frontend (vitest):** `lib/music.ts` (Grammatik, Schätzung, Sperrgrund),
  `MusicPanel.test.tsx` (nichts läuft beim Tippen, Enter startet einmal,
  Export bei „zu nah" gesperrt, Varianten nebeneinander), Konstanten-Pins
  gegen Rust (Grenzen 10–150 s, 2–4 Varianten, Schwelle wird aus Rust
  geliefert, nicht gespiegelt).
- **Mutationsproben** je Stufe (im Plan aufgezählt), jede erst per
  Prüfsumme als „gegriffen" belegt.
- **Ignorierte Live-Tests:** `music_live_generate` erzeugt wirklich einen
  10-s-Track (nur bei Druck normal und ≥ 8 GB frei, sonst Überspringen mit
  Meldung); `music_live_calibration` rechnet die Fixtures neu;
  `music_live_similarity_spike` misst die Spike-WAVs gegeneinander (gleicher
  Prompt, anderer Seed — soll unter der Schwelle liegen).

## Risiken

| Risiko | Gegenmittel |
|---|---|
| 16 GB: kritischer Speicherdruck, andere Apps stocken | ein Auftrag, Prozess-Ende nach Auftrag, Start-Verweigerung bei kritisch, Footprint-Deckel 14 GB, Hinweis in der Oberfläche |
| Platte: Swap wächst auf dem Datenvolume | Start ≥ 4,5 GB, Abbruch < 3 GB, Bibliotheks-Deckel, Platzbedarf vorher angezeigt |
| Erster Gebrauch: ≈ 6,3 GB Download | Wiederverwendung vorhandener Gewichte, Fortsetzen, Abbrechen, Bedarf vorher genannt |
| Modell-/Bibliotheks-Updates ändern Verhalten oder Lizenz | alles gepinnt (Commit, Revision, Hashes, Lock); ein Update ist eine bewusste Änderung mit neuer Lizenzprüfung und neuer Kalibrierung |
| MPS nicht deterministisch | dokumentiert, gemessen |
| Ähnlichkeits-Check übersieht eine Kopie (z. B. Melodie in anderem Register) | konservative Schwelle, Fenster-Suche, Hook-Fixture; bleibt Restrisiko und steht im Beleg |
| Ähnlichkeits-Check blockiert Allerweltsfolgen | gewollt, neuer Seed hilft, dokumentiert |
| ACE-Step importiert unerwartet Netzwerk-Code | Offline-Variablen, Download-Funktionen ersetzt, Hash-gepinnter Code |

## Nicht-Ziele

Kein Cloud-Dienst, kein Upload, kein Gesang, kein DAW-Editor (nur Trimmen und
Loop-Punkte), kein Stem-Separieren, kein Nachbauen eines bestimmten Songs,
kein Tagging-Modell, keine Längen über 150 s ohne neue Messung, kein
Windows/Linux/Intel.

## Fehlschlag-Kriterien (aus dem Auftrag)

Das Feature gilt als gescheitert, wenn
- ein Ergebnis erkennbar Melodie, Hook oder Akkordfolge der Vorlage
  übernimmt (und trotzdem exportierbar ist),
- eine Nicht-kommerziell-Lizenz in der Kette steckt,
- Audio der Vorlage den Mac verlässt oder in die Erzeugung gelangt,
- die Tray-App einfriert oder mit dem Modell abstürzt.

## Entscheidungen während Stufe 1 (v0.297.0)

Die vollständige Liste steht im Plan („Decisions during stage 1"). Was das
Design berührt:

- **DCW ist bei Turbo standardmäßig AN** (`dcw_enabled=None` → `is_turbo`),
  nicht aus wie oben angenommen. `pytorch-wavelets` ist nicht im Lock; der
  Helfer muss in Stufe 2 `dcw_enabled=False` ausdrücklich setzen, und der
  Quelltext-Pin auf `generate.py` verlangt das.
- **Lizenz-Allowlist** um MIT-0, MIT-CMU, CNRI-Python und
  `Apache-2.0 WITH LLVM-exception` erweitert (alle freizügig, aus dem echten
  Audit).
- **Gewichte-Manifest** akzeptiert für die zwei Modell-Code-Dateien des DiT
  einen zweiten Hash (`alt`): ACE-Step überschreibt sie beim Laden mit seinen
  eigenen Kopien aus dem gepinnten Code.
- **Pins sind in die App einkompiliert** (`include_str!`), der Helfer wird aus
  einer Kopie installiert (der Build schreibt in den Quellordner, das Bundle
  ist signiert).
- **Keine torchcodec/FFmpeg-Kette:** Stufe 2 ruft `generate_music` mit
  `save_dir=None` und schreibt die WAVs selbst (soundfile).
