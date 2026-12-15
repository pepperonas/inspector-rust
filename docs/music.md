# `music` — licence-safe music generation

`music <style>` (alias `musik`) generates new **instrumental** tracks
locally on Apple Silicon with ACE-Step 1.5 — no cloud, no upload, no licence
fees. Design: `docs/superpowers/specs/2026-12-11-music-design.md`; plan:
`docs/superpowers/plans/2026-12-11-music.md`.

**Status (v0.301.0, stage 4 of 5 + 3b):** the engine is set up on first use
and checked; **text mode works** — a style text gives 2–4 variants side by
side. **File modes** (`--like`, `--meta`, a dropped file, the Finder selection)
analyse a template locally and build the prompt from its numbers; every
variant is then compared with the template. Since 0.301.0 the check is
**calibrated** (a melody contour tracker replaced the per-beat skyline, see
*Similarity check*): a variant under both thresholds is **clear** and can be
exported, a variant over one is **too close** and cannot. **Export**:
WAV/M4A/MP3 normalised to −14 LUFS, seamless loops on bar lines and a licence
receipt next to every file (see *Export*); `music library` lists earlier jobs.

## Use

Type `music` (or `musik`). Nothing runs while you type — the panel only reads
the state. When the engine is missing, the panel shows what will be downloaded
and how much disk it needs; **Enter** or **Set up** installs it, with one line
per step, a progress bar for downloads and **Cancel**. A cancelled or failed
setup continues where it stopped on the next start (downloads resume with an
HTTP Range request). At the end a probe confirms that PyTorch sees the Apple
GPU (MPS) and no CUDA.

Once the engine is ready the panel shows the **form**. Typing fills it:

| You type | Becomes |
|---|---|
| free text | the style (genre, mood, instruments) |
| `122 bpm`, `122bpm` | tempo (40–220) |
| `a minor`, `am`, `c#m`, `f# major`, `eb min`, `a-moll`, `es-dur`, `h-dur` | key (German `b` = B♭, `h` = B) |
| `90s`, `2:30`, `2min`, `1,5min` | length (10–150 s) |
| `x3` | variants (2–4) |
| `--like <file>`, `--meta <file>`, a bare audio path | file modes: the file is analysed on Enter, then Enter generates |
| `library` / `bibliothek` first | the library view (see *Library*) |

Values outside the ranges are clamped and the panel says so. The fields can be
edited in the panel; Enter (in the search bar or a field) or **Generate**
starts the job — **nothing runs while typing**, and one Enter is one job
(handled once per signal, a remount repeats nothing). The estimate is
`20 s + variants × length × RTF` with the last measured real-time factor
(0.85 until the first job).

While the job runs the panel shows the phase (loading the model, generating,
decoding, writing) and an overall progress bar that never runs backwards;
**Cancel** stops the helper's process group (SIGTERM, SIGKILL after 2 s) and
removes unfinished files. The job keeps running when the popup closes — a
toast says when it is done. Up to three jobs wait in a queue. Finished
variants sit **side by side** (2–4 columns), each with a waveform (min/max
pairs computed by the helper), a player (no autoplay), the seed, generation
time and real-time factor. **Same seeds again** repeats the job with identical
parameters.

Settings → Music generation shows the state and the space the environment,
the weights and the library use, and removes the environment again (two
clicks; the weights stay).

Apple Silicon only (`music::supported()`); on Intel Macs, Windows and Linux
the IPCs answer `music.unsupported` and the command does not appear.

## Export

**Export** under a finished variant opens a small menu; nothing is written
before **Export** is pressed.

- **Formats:** WAV (48 kHz, stereo, PCM 24-bit), M4A (AAC 256 kbit/s) and MP3
  (320 kbit/s). M4A and MP3 are encoded by the user's ffmpeg
  (`ffmpeg_util::ffmpeg_path()`, not bundled) from the normalised WAV; MP3 only
  when `ffmpeg -encoders` lists `libmp3lame` (asked once per run) — otherwise
  the chip is disabled with the reason.
- **Loudness:** ITU-R BS.1770-4 in Rust (`music/loudness.rs`: K-weighting
  computed for the sample rate — at 48 kHz it equals the standard's table —,
  400-ms blocks with 75 % overlap, gates −70 LUFS and −10 LU; true peak with a
  4× windowed-sinc interpolator). **With the limiter (default since
  v0.304.0):** the full gain toward **−14 LUFS** (capped so at most 6 dB is
  over the ceiling), then a soft look-ahead peak limiter (5 ms look-ahead on
  each side, 80 ms release, channels linked) holds the true peak at
  **−1 dBTP**; limiting costs a little loudness, so the gain is raised again
  (up to three rounds) while the 6-dB budget allows. A very peaky track stays
  under −14 LUFS rather than being squashed. Loops are limited around their
  seam (three copies, middle kept) so the wrap has one gain. **Limiter off:**
  one gain toward −14 LUFS, lowered when the true peak would end above −1 dBTP
  (the pre-v0.304.0 behaviour). The receipt states the loudness reached and the
  limiter's largest reduction (`loudness.limiter_db`). Tested
  against EBU Tech 3341 (1 kHz stereo sine at −23 and −33 dBFS → ±0.1 LU, the
  quiet-edges case for the relative gate) and an inter-sample peak.
- **Never overwriting:** the file goes to `~/Downloads` as
  `<style-slug>-<seed>.<ext>` (a loop: `…-loop<bars>.wav`); the stem is chosen
  with `transcribe_out::free_stem` over **every** file of the export (audio,
  `.license.json`, the optional report), so `x 2.wav` is taken when only
  `x.license.json` exists. Each file is written in a private 0700 scratch folder
  and moved with `transcribe_out::move_new`, which refuses an existing target.
  The file is revealed in Finder.
- **Gate:** the export's first statement is `gate(row)` →
  `export::export_allowed(mode, similarity)` (pinned). File-mode variants stay
  blocked until the similarity check is calibrated.

### Seamless loops

Only WAV — AAC and MP3 add encoder delay and padding, which leaves a gap at
the seam. **Seamless loop** → **Measure the bars** runs the analyze helper
(librosa, no model, a few seconds) over the **variant itself** with the job's
tempo as hint; the beats are stored with the variant (`beats_json`) so it runs
once. Bars are every fourth beat from the bar phase (the beat phase with the
largest onset sum). The loop length is exact:
`bars × 4 × 60 / BPM × 48 000` samples, rounded, where BPM is the job's tempo
when the measured one agrees within 4 % (also at double/half tempo), otherwise
the measured one. Choose 4/8/16/32 bars and move the start bar by bar; the
strip shows the bar lines and the loop over the variant, and Rust says how
many start bars fit.

The cut `[s, e)` sits on sample positions; the first 30 ms are an
equal-power crossfade with the material **after** `e`
(`out[i] = a[s+i]·sin + a[e+i]·cos`), so the wrap `out[last] → out[0]` is the
same transition as `a[e−1] → a[e]` in the original. The loop is normalised
like any export. Test (`music/loops.rs`): a sine with 110.25 cycles per loop —
the crossfaded seam measures ≤ 1.5× the median window of high-pass energy, the
naive cut of the same signal > 3× (counter-check, so the metric is not blind).
Music has an onset on most bar lines, so the live check compares the seam with
the original's own transition at the same bar line (`seam_vs_original`).

### Licence receipt

Every export writes `<stem>.license.json` (schema `ir.music.receipt/1`): file
name and SHA-256, time with offset, app version, model (ACE-Step code commit
and weights revision from the pins, MIT/MIT, text encoder Apache-2.0), engine
(torch from the lock, mps, bfloat16, 8 steps), mode, prompt, BPM, key
(ACE-Step spelling), length, seed, template (**file name and hash only**),
similarity (score, threshold, verdict), loudness (target, achieved, true
peak), loop (bars, start, crossfade) and both notices in English and German
regardless of the UI language — text mode adds the residual-risk sentence, a
file mode says that a check ran. No value is an absolute path (pinned).
**Receipt as JSON + HTML / JSON + PDF** renders the same receipt through
`report_style::shell` (signature block included) and `commands::write_report`.

## Library

`music library` (or `bibliothek`) lists earlier jobs, newest first: prompt,
date, mode, tempo, key, length, the template's name for file modes, and per
variant a player (no autoplay), the seed and the export menu. **Star** keeps a
job (the 1.5 GB pruner never removes it), the bin deletes after a second
click, **Same seed again** queues a new job with exactly the stored
parameters (`library::same_seed_job`: caption, tempo, key, length, steps and
every variant's seed in order; the time signature is not stored and is 4/4 as
the panel always sends). A file-mode job gets its template back from the
stored analysis (numbers and features — never audio) so its variants are
checked again. Enter does nothing in the library view.

## File modes

Mode chips **Text · Like · Meta**. In a file mode the template comes from the
path after `--like`/`--meta`, **Use Finder selection** (first audio file), or a
file dropped on the popup (the popup stays pinned while dragging). The first
Enter (or **Analyse**) runs `music_analyze`: a separate helper process
(`--mode analyze`, librosa only — no torch, no ACE-Step) measures tempo
(beat tracker + confidence), key (Krumhansl–Schmuckler), loudness (BS.1770
LUFS, display only), energy (RMS dBFS), brightness (spectral centroid) and
sections (agglomerative segmentation, labelled intro/build/drop/main/
breakdown/outro by energy in Rust, `sections.rs`). Formats libsndfile cannot
read (m4a, aac, mp4, alac, caf) are converted with `/usr/bin/afconvert` into a
private 0700 scratch folder that is removed afterwards. The file is only read,
never copied elsewhere and never sent anywhere.

The panel shows the numbers and, in **Like**, the sections as a timeline; the
style field gets a prompt built from them (`prompt.rs`: genre text + tempo,
key, energy and brightness words, and in Like a `structure:` line). **Meta**
takes over only tempo, key, energy and brightness. The prompt stays editable.
The second Enter generates with the template's **token** — the generation
process never sees the path, the file name or the analysis.

## Similarity check

After a file-mode job, each finished variant is analysed (same analyze
process, the template's tempo as a prior) and compared with the template
(`similarity.rs`, pure Rust):

- beat-synchronous features: chroma (from C2, so kick leakage stays out), the
  **melody note per beat** and a 4-steps-per-beat onset pattern;
- the melody comes from a **contour tracker** over the CQT from C4 upwards
  (`analyze.py`, numpy only): per frame the power of each semitone relative to
  the frame's loudest, weighted towards the top (the lead usually sits above
  chords and bass), is the evidence; a Viterbi path over "which semitone, or
  none" with a preference for staying on a note follows the line through a
  held note's decay. Per beat the note is the most frequent one in the beat's
  first half. Notes are MIDI numbers (`Features.version = 2`);
- windows of 32 beats, hop 8; each variant window is matched against the
  whole template with subsequence DTW (one missed or doubled beat is absorbed,
  a shuffle is not);
- **harmony** = squared Pearson correlation of the chroma, best of 12
  transpositions, gated by rhythm (`h × (0.7 + 0.3 × rhythm)` — matching drums
  alone never make a copy);
- **melody** = agreement of the note line under the best whole-line
  transposition of −24…+24 semitones (another key or another octave is the same
  line; pitch classes scattered over other octaves are not): a matching step
  (note and previous note, the line moves) costs 0, a matching note alone or a
  matching *held* note 0.5, a missing note 0.9, a different note 1. Held notes
  earn note credit only — two drones always match under some shift;
- each arm has its own threshold; `score = max(melody / T_m, harmony / T_h)`,
  **1.0 = too close**.

The verdict is **too close** (score ≥ 1), **clear**, or **unverified**
(template or variant under 16 beats, or features of the old pitch-class
encoding from before 0.301.0 on either side — those are compared on harmony
only and never cleared; a job repeated from the library keeps its old template
measurement, so start a new job from the template file). Export is gated in
Rust by `export::export_allowed`: text mode passes; a file-mode variant passes
only when it is **clear** — too close gives `music.too_close`, unverified or
missing gives `music.not_checked`.

### Calibration

`music-helper/tools/make_calibration.py` synthesises deterministic tracks
(chords, bass, top line, drums) and analyses them with the real `analyze.py`:
copies (identical, transposed +3/−2, tempo ±5 %, an 8-bar hook copied into
foreign material) and foreign pieces (other progressions sharing at most two
bars, other tempi, hard negatives with the template's drums and sound). Set
**a** sets the thresholds (midpoints between the highest foreign and the
lowest copy score); sets **b**, **c** and **d** (other tempi, keys, drums,
seeds and hook positions) only check them, each pair at least 0.05 away from
its threshold. **b** and **c** were looked at while the melody method was
developed (see the plan, *Decisions during stage 3b*); **d** was made after
the method was fixed and never used to choose anything. Feature fixtures:
`core/rust-lib/src/music/fixtures/calibration/{a,b,c,d}/`.

| | copies (lowest) | foreign (highest) | gap |
|---|---|---|---|
| harmony, set a | 0.881 | 0.554 | 0.327 |
| harmony, set b | 0.860 | 0.570 | 0.290 |
| harmony, set c | 0.796 | 0.592 | 0.205 |
| harmony, set d | 0.914 | 0.579 | 0.335 |
| melody (hook), set a | 0.531 | 0.234 | 0.297 |
| melody (hook), set b | 0.484 | 0.222 | 0.262 |
| melody (hook), set c | 0.675 | 0.259 | 0.416 |
| melody (hook), set d | 0.637 | 0.250 | 0.387 |

Thresholds: harmony **0.718**, melody **0.383**. Smallest distance to a
threshold in any set: 0.078 (harmony copies, set c) and 0.101 (melody hooks,
set b) — every pair keeps the 0.05 margin, so `CALIBRATED = true`. The tests
pin every bound above, that the thresholds come from set a alone, and that
every set on disk is checked.

**Limits.** The sets are synthetic: one note per beat, a lead an octave above
the chords. On real music the evidence is thinner — the spike renders (all
foreign to each other) scored 0.74–0.79 against a deep-house template (clear),
the template itself 1.58; no real copy was available. Without the held-note
rule, two of those foreign renders scored 1.13–1.16 ("too close"), which is
why it exists. A melody played much quieter than the chords, mostly
syncopated lines, or a copy in a different rhythm can be missed; the receipt
states the check as a residual risk.

How the melody arm got here (stage 3b), measured as correct notes per beat
against the synthesiser's score (copies and hard negatives of sets a/b):
`librosa.pyin` on the harmonic part of the mix got 46 % of the pitch classes
on a sample of set a (it is a monophonic tracker and follows the chords) and
was rejected; the stage-3 skyline 81 %/79 %, the contour tracker 93 %/93 %
(exact MIDI notes). Octave-aware matching and the held-note rule moved the melody
gap from 0.087 to ≥ 0.26 on every set.

## Where things live

| What | Where | Size |
|---|---|---|
| uv | `~/Library/Application Support/InspectorRust/music/bin/uv` | 40 MB |
| Python 3.12.11 (uv-managed) | `…/music/python/` | ~70 MB |
| Environment (venv) | `…/music/env/` | ~0.85 GB |
| ACE-Step source tarball | `…/music/src/` | 8 MB |
| Setup log | `…/music/logs/setup-<date>.log` | small |
| Helper logs (torch is loud) | `…/music/logs/helper-<date>.log`, newest 7 kept | small |
| Library | `…/music/library/<job_id>/v<i>.wav` + table `music_variants` in history.db | capped at 1.5 GB |
| Weights | `~/Library/Application Support/InspectorRust/models/music/checkpoints` | 6.34 GB (5.9 GiB) |

Download on a fresh Mac: ~0.5 GB (uv, Python, wheels) plus 6.34 GB of weights.
The start needs the plan's disk space **plus 4.5 GB** free; a download stops
when the disk drops under 3 GB. After a successful setup the uv cache is
cleaned. Nothing outside `music/` and `models/music/` is ever written or
deleted; the spike folder `music-spike/` is never touched.

## What is pinned (and embedded in the app)

Everything the setup downloads is pinned in `music-helper/` and embedded into
the app binary with `include_str!`, so an installed app cannot be pointed at
other packages by editing its bundle:

- `uv.pin` — uv 0.7.15, release tarball sha256.
- `requirements.lock` — the environment, `uv pip compile --generate-hashes`,
  installed with `--require-hashes` (66 packages, torch 2.10.0, including the
  build backends hatchling and setuptools).
  `requirements.in` is the frozen tested set it was compiled from.
- `acestep.pin` — ACE-Step 1.5 @ `ca1e85fe…`, GitHub archive tarball sha256;
  installed with `--no-deps`.
- `weights.manifest.json` — HF `ACE-Step/Ace-Step1.5` @ `19671f40…`, 17 files
  (DiT `acestep-v15-turbo`, `vae`, `Qwen3-Embedding-0.6B`, `config.json`;
  **no LM**) with size and sha256. The two model-code files of the DiT folder
  have an `alt` hash: ACE-Step's `initialize_service` overwrites them with its
  own copies from the pinned code, so both contents are accepted.
- `ir_music` — the helper, installed with `--no-deps` from a copy of
  `Contents/Resources/music-helper` (building writes into its source folder;
  the bundle is signed and must stay untouched).

Weights already present (from the spike) are **hashed and reused**, never
downloaded again. A verified marker (`models/music/.ir-weights-verified`,
path/size/mtime) spares the hash on later checks; a touched file is hashed
again.

**Nothing unpinned runs during setup** (since v0.298.0): the build backends
(hatchling for the ACE-Step tarball, setuptools for `ir_music`) are in the
hash-locked `requirements.lock`, and both local packages are installed with
`--no-deps --no-build-isolation --no-index`, so uv builds them with the locked
backends from the venv and never asks an index (`local_install_args`, pinned
by `local_installs_fetch_nothing_and_build_with_the_locked_backends`). Until
v0.297.0 uv fetched the backends without a hash (security review finding).

## How a job runs

1. `music_generate` builds the `GenerateJob` (random seeds in `0..2^31` unless
   "same seeds again" sends the old ones), validates it and checks the start
   guards: **≥ 4.5 GB free** (`music.disk_low`), memory pressure **not
   critical** (`music.memory_critical`; "warn" starts with a visible note),
   **no transcription** running (`music.transcribe_busy`) and no setup. Up to
   three jobs wait (`music.queue_full`); the worker `ir-music` checks the
   guards again when it starts a job.
2. The job folder `music/library/<job_id>/` becomes the helper's working
   directory; `client::spawn_generate` starts
   `env/bin/python -I -m ir_music --mode generate` in its own process group and
   sends the one job line. The helper loads the model once, generates the
   variants one after another (batch size 1, `torch.mps.empty_cache()` between
   them), writes `v<i>.wav` (PCM 24-bit, 48 kHz, stereo, via `.part` + rename)
   and exits — the exit frees the model.
3. A watchdog checks every 0.5 s: free disk **under 3 GB** stops the job
   (`music.disk_abort`), a helper phys_footprint **over 14 GB** too
   (`music.footprint_abort`). Critical pressure during a run is expected and
   no reason to stop.
4. Each finished variant goes into the library table at once. At the end
   unfinished files are removed, the library is pruned to 1.5 GB (oldest jobs
   without a star first; never the job that just ran), the job's speed is
   stored for the next estimate, and `music-done` fires (plus a toast when the
   popup is closed).

## The helper protocol

One process per job: `env/bin/python -I -m ir_music --mode probe|generate|analyze`,
exactly one JSON command on stdin, JSON events on stdout
(`music-protocol/src/lib.rs`, mirrored in `ir_music/protocol.py`; a Rust test
keeps them in step). `sys.stdout` is rebound to stderr before any library
import so a stray print can never corrupt a protocol line; offline variables
(`HF_HUB_OFFLINE`, `TRANSFORMERS_OFFLINE`) are set before anything else. Errors
leave the helper only as `music.*` sentinels — never a message or a path.

## Legal core

**A template never reaches a generation process.** `GenerateJob` can carry
only `job_id, caption, bpm, key, time_signature, duration_s, seeds, steps` —
no path, no audio, not even an output location (`deny_unknown_fields`;
pinned by `generate_job_has_exactly_the_allowed_fields`,
`generate_job_rejects_audio_and_path_fields`,
`generate_job_source_has_no_path_or_audio_types`). A `--mode generate`
process accepts only the generate command (`music.wrong_command` otherwise).
`generate.py` builds `GenerationParams` with explicit `task_type="text2music"`,
`reference_audio=None`, `src_audio=None`, `audio_codes=""`,
`lyrics="[Instrumental]"`, `instrumental=True`, `thinking=False`, every
`use_cot_*=False` and `dcw_enabled=False`, then `assert`s them; it reads the job
only through the allowed field names and refuses a job with any other field
(`music.bad_job`) or without `HF_HUB_OFFLINE=1` (`music.not_offline`). The
Rust test `generate_py_is_text_to_music_only` reads the source and pins all of
it (and forbids `"cover"`, `"repaint"`, `"lego"`, `"extract"`, `"complete"`,
`use_mlx_dit=True`, `dcw_enabled=True`). The app starts a generation process
only through `client::spawn_generate(layout, &GenerateJob, out_dir, control)`
(pinned: nothing template-like in its signature, one command sent).

**DCW:** ACE-Step turns DCW (wavelet correction, needs `pytorch-wavelets`) on
by default for turbo models (`dcw_enabled=None` resolves to `is_turbo`). The
environment does not install `pytorch-wavelets`, and `generate.py` passes
`dcw_enabled=False` explicitly. The spike ran with DCW on, so the DCW-off sound
is new — part of the listening check.

**File modes:** the template path reaches a helper in exactly one place,
`client::spawn_analyze` (an analyze process, `Command::Analyze`), called only
from `template.rs`; the only generate start is the queue's
`spawn_generate(&l, &job.job, &dir, &CONTROL)`. `analyze.py` imports neither
torch nor ACE-Step. Pinned by `template_paths_reach_only_the_analyzer` and
`analyze_py_never_loads_the_model`; the template's file name never reaches the
caption (`the_template_name_never_reaches_the_caption`).

**Note in the app:** AI-generated music is most likely not protected by
copyright in Germany/the EU under current law. You may use it, also
commercially — but you cannot stop others from using it too. With text input
there is no copy check; a residual risk that a result resembles an existing
piece remains.

## Licences

Model and code (from the spike audit, 2026-12-11): ACE-Step 1.5 code MIT;
weights repo MIT (the model card allows commercial use of generated music);
VAE MIT (architecture class from diffusers, Apache-2.0; not the Stable Audio
Open weights); Qwen3-Embedding-0.6B Apache-2.0. No MusicGen (CC BY-NC), no
Essentia models (CC BY-NC-SA), no LM loaded.

The locked environment, audited by `music-helper/tools/license_audit.py` from
the real installed packages (`music-helper/licenses.json`). The Rust test
`music::licences` pins: every locked package has an entry, every licence is in
the allowlist (MIT, MIT-0, MIT-CMU, BSD-2/3-Clause, ISC, Apache-2.0 (also
`WITH LLVM-exception`), PSF-2.0, CNRI-Python, MPL-2.0, Unlicense, 0BSD,
CC0-1.0, HPND, LGPL only as an unmodified library), and `audiocraft`,
`musicgen`, `essentia*`, `pytorch-wavelets` never appear.

| Package | Version | Licence | Note |
|---|---|---|---|
| accelerate | 1.12.0 | Apache-2.0 |  |
| anyio | 4.16.0 | MIT |  |
| certifi | 2026.11.20 | MPL-2.0 |  |
| cffi | 2.1.1 | MIT-0 |  |
| charset-normalizer | 3.5.3 | MIT |  |
| cloudpickle | 3.1.3 | BSD-3-Clause |  |
| decorator | 5.3.2 | BSD-2-Clause |  |
| diffusers | 0.37.1 | Apache-2.0 |  |
| diskcache | 5.6.3 | Apache-2.0 |  |
| einops | 0.8.2 | MIT |  |
| einx | 0.4.3 | MIT |  |
| filelock | 4.5.0 | MIT |  |
| frozendict | 2.5.1 | LGPL-3.0-only | LGPL: used unmodified as a dynamically loaded library |
| fsspec | 2026.9.0 | BSD-3-Clause |  |
| h11 | 0.16.0 | MIT |  |
| hf-xet | 1.8.2 | Apache-2.0 |  |
| httpcore | 1.0.9 | BSD-3-Clause |  |
| httpx | 0.29.0 | BSD-3-Clause |  |
| huggingface-hub | 0.36.0 | Apache-2.0 |  |
| idna | 3.22 | BSD-3-Clause |  |
| importlib-metadata | 10.2.0 | Apache-2.0 |  |
| jinja2 | 3.1.6 | BSD-3-Clause |  |
| joblib | 1.6.0 | BSD-3-Clause |  |
| lazy-importer | 0.1.0 | Apache-2.0 |  |
| lazy-loader | 0.6 | BSD-3-Clause |  |
| librosa | 1.0.1 | ISC |  |
| llvmlite | 0.50.0 | BSD-2-Clause AND Apache-2.0 WITH LLVM-exception |  |
| loguru | 0.7.3 | MIT |  |
| markupsafe | 3.0.4 | BSD-3-Clause |  |
| mpmath | 1.3.0 | BSD-3-Clause |  |
| msgpack | 1.2.4 | Apache-2.0 |  |
| narwhals | 2.31.0 | MIT |  |
| networkx | 3.7 | BSD-3-Clause |  |
| numba | 0.68.1 | BSD-3-Clause |  |
| numpy | 2.3.5 | BSD-3-Clause | LICENSE.txt: BSD 3-clause; the macOS arm64 wheel links Accelerate (no bundled OpenBLAS/gfortran) |
| packaging | 26.4 | Apache-2.0 OR BSD-2-Clause |  |
| pillow | 13.0.0 | MIT-CMU |  |
| platformdirs | 4.14.10 | MIT |  |
| pooch | 1.9.0 | BSD-3-Clause |  |
| psutil | 7.2.2 | BSD-3-Clause |  |
| pycparser | 3.12 | BSD-3-Clause |  |
| pyyaml | 6.0.4 | MIT |  |
| regex | 2026.12.10 | Apache-2.0 AND CNRI-Python |  |
| requests | 2.34.2 | Apache-2.0 |  |
| safetensors | 0.7.0 | Apache-2.0 |  |
| scikit-learn | 1.10.0 | BSD-3-Clause |  |
| scipy | 1.17.0 | BSD-3-Clause |  |
| setuptools | 84.2.1 | MIT |  |
| soundfile | 0.13.1 | BSD-3-Clause | bundles libsndfile (LGPL-2.1) as an unmodified dynamic library |
| soxr | 1.2.0 | LGPL-2.1-or-later | LGPL: used unmodified as a dynamically loaded library |
| sympy | 1.14.0 | BSD-3-Clause |  |
| threadpoolctl | 3.8.0 | BSD-3-Clause |  |
| tokenizers | 0.22.2 | Apache-2.0 |  |
| torch | 2.10.0 | BSD-3-Clause |  |
| torchaudio | 2.10.0 | BSD-3-Clause |  |
| tqdm | 4.70.1 | MPL-2.0 AND MIT |  |
| transformers | 4.57.6 | Apache-2.0 |  |
| typing-extensions | 4.16.0 | PSF-2.0 |  |
| urllib3 | 2.8.0 | MIT |  |
| vector-quantize-pytorch | 1.27.20 | MIT |  |
| zipp | 4.1.2 | MIT |  |
| acestep | 1.5 @ ca1e85fe9430179831e6bc6be790c332190a3866 | MIT | github.com/ACE-Step/ACE-Step-1.5 LICENSE (MIT); installed --no-deps from the pinned tarball |
| ir-music | app | MIT | this repository |

## Measured (spike, M1 Pro 16 GB, PyTorch MPS bf16)

| | |
|---|---|
| 150-s track | 136–161 s end to end incl. load, generation ⌀ 124 s |
| Real-time factor (generation only) | ≈ 0.83 |
| Model load | ≈ 20 s per process |
| Peak phys_footprint | ≈ 11.5 GB |
| Memory pressure | critical in every run, no crash |

## Measured (stage 2, M1 Pro 16 GB, live test)

`music_live_generate`: one job of 2 × 10 s ("deep house, warm, chilled, rhodes
chords, soft kick", 122 BPM, A minor), then seed 1 again in a second process.

| | |
|---|---|
| Model load | ≈ 20–33 s per job |
| One 10-s variant | 22.8–36.6 s generation (RTF 2.3–3.7 — short tracks are dominated by a fixed cost) |
| Job of 2 × 10 s | 75–108 s end to end |
| Peak phys_footprint | 10.3 GB |
| Same seed, second process | correlation **1.0000** (identical RMS to four decimals) — here the result was reproducible; MPS does not guarantee it |
| Output | 48 kHz, stereo, 24-bit, RMS 0.077–0.083, no NaN |

The estimate is therefore `load + variants × (25 s + length × slope)` with
the last measured load time and slope (start: 20 s and 0.66, from the
spike's 150-s variants at ~124 s) instead of a single real-time factor, which
would make a 150-s estimate four times too long after a 10-s job.

## Measured (stage 4, export, M1 Pro)

`music_live_export` on the spike's 150-s deep-house render (ACE-Step output,
122 BPM, 16-bit), copied first, beats measured by the analyze helper:

| | |
|---|---|
| Beat analysis of the variant | 8.1 s (123.1 BPM measured → 122 used, bar phase 3) |
| WAV / M4A / MP3 export | 1.1 s / 4.4 s / 2.9 s (release build) |
| 8-bar loop export | 0.14 s, 15.74 s long = exactly 8 × 4 × 60/122 × 48 000 samples |
| Loudness after export | **−19.3 LUFS**, true peak −1.0 dBTP (ffmpeg `ebur128` agrees) |
| Loop seam vs the original's transition | **0.97** (naive cut of the same bars: 15.45) |

ACE-Step peak-normalises its output to −1 dBFS, and this render's true peak
already sits at −1 dBTP at −19.3 LUFS — so without a limiter (the spec rules
one out) the export cannot be louder and stays at −19.3 LUFS; the receipt
records that value. Reaching −14 LUFS would need a true-peak limiter (open
decision).

## Non-goals

No cloud, no upload, no vocals, no DAW editor, no stem separation, no
recreation of a specific song, no tagging model, no lengths over 150 s without
a new measurement, no Windows/Linux/Intel.

## Development

- Helper protocol by hand: `IR_MUSIC_HELPER_DIR=$PWD/music-helper` points the
  app at the repo copy; `IR_MUSIC_UV` at another uv.
- Live generation (one live test at a time, never next to a build; needs
  normal memory pressure and 8 GB free):
  `IR_MUSIC_TEST_ROOT=<root> IR_MUSIC_LIVE_OUT=<dir> cargo test -p inspector-rust-core --lib music_live_generate -- --ignored --nocapture --test-threads=1`
  (`IR_MUSIC_LIVE_ONCE=1` skips the same-seed rerun). Also runs
  `music_live_generate_refuses_analyze`.
- Re-make the calibration fixtures (needs an env with librosa; sets a, b, c, d):
  `<env>/bin/python music-helper/tools/make_calibration.py --set a --out core/rust-lib/src/music/fixtures/calibration/a`
  (same for `b`), then `cargo test -p inspector-rust-core --lib music::similarity -- --nocapture`
  prints the bounds and gaps.
- Live export (no model; needs an env with librosa for the beats, else a
  fixed 122-BPM grid): `IR_MUSIC_TEST_ROOT=<root> IR_MUSIC_EXPORT_DIR=<dir> cargo test --release -p inspector-rust-core --lib music_live_export -- --ignored --nocapture`
  (`IR_MUSIC_EXPORT_SOURCE=<wav>` picks the source; it is copied first, output
  never goes to Downloads).
- Probe against an existing environment:
  `cargo test -p inspector-rust-core --lib music_live_setup_probe -- --ignored --nocapture`.
- Re-audit after a lock change: install the lock into a scratch env, then
  `<env>/bin/python music-helper/tools/license_audit.py music-helper/requirements.lock music-helper/licenses.json`.
- Re-make the manifest: `python3 music-helper/tools/make_manifest.py music-helper/weights.manifest.json <checkpoints> <acestep/models/turbo>`.
