# `music` — licence-safe music generation

`music <style>` (alias `musik`) will generate a new **instrumental** track
locally on Apple Silicon with ACE-Step 1.5 — no cloud, no upload, no licence
fees. Design: `docs/superpowers/specs/2026-12-11-music-design.md`; plan:
`docs/superpowers/plans/2026-12-11-music.md`.

**Status (v0.297.0, stage 1 of 5):** the engine is set up on first use and
checked. Generating tracks (stage 2), template files and the similarity check
(stage 3), export with loudness, loops and licence receipt (stage 4) follow.

## Use

Type `music` (or `musik`). Nothing runs while you type — the panel only reads
the state. When the engine is missing, the panel shows what will be downloaded
and how much disk it needs; **Enter** or **Set up** installs it, with one line
per step, a progress bar for downloads and **Cancel**. A cancelled or failed
setup continues where it stopped on the next start (downloads resume with an
HTTP Range request). At the end a probe confirms that PyTorch sees the Apple
GPU (MPS) and no CUDA.

Settings → Music generation shows the state and the space the environment and
the weights use, and removes the environment again (two clicks; the weights
stay).

Apple Silicon only (`music::supported()`); on Intel Macs, Windows and Linux
the IPCs answer `music.unsupported` and the command does not appear.

## Where things live

| What | Where | Size |
|---|---|---|
| uv | `~/Library/Application Support/InspectorRust/music/bin/uv` | 40 MB |
| Python 3.12.11 (uv-managed) | `…/music/python/` | ~70 MB |
| Environment (venv) | `…/music/env/` | ~0.85 GB |
| ACE-Step source tarball | `…/music/src/` | 8 MB |
| Setup log | `…/music/logs/setup-<date>.log` | small |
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
  installed with `--require-hashes` (61 packages, torch 2.10.0).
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

Two build backends are fetched by uv without a hash (hatchling for the
ACE-Step tarball, setuptools for `ir_music`); they build packages and are not
part of the runtime environment.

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
Stage 2 adds a source pin on `generate.py` (text2music only, no
`reference_audio`/`src_audio`, DCW off).

**DCW:** ACE-Step turns DCW (wavelet correction, needs `pytorch-wavelets`) on
by default for turbo models (`dcw_enabled=None` resolves to `is_turbo`). The
environment does not install `pytorch-wavelets`, and stage 2's `generate.py`
must pass `dcw_enabled=False` explicitly (the spike ran with DCW on, so stage 2
listens again).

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

## Non-goals

No cloud, no upload, no vocals, no DAW editor, no stem separation, no
recreation of a specific song, no tagging model, no lengths over 150 s without
a new measurement, no Windows/Linux/Intel.

## Development

- Helper protocol by hand: `IR_MUSIC_HELPER_DIR=$PWD/music-helper` points the
  app at the repo copy; `IR_MUSIC_UV` at another uv.
- Probe against an existing environment:
  `cargo test -p inspector-rust-core --lib music_live_setup_probe -- --ignored --nocapture`.
- Re-audit after a lock change: install the lock into a scratch env, then
  `<env>/bin/python music-helper/tools/license_audit.py music-helper/requirements.lock music-helper/licenses.json`.
- Re-make the manifest: `python3 music-helper/tools/make_manifest.py music-helper/weights.manifest.json <checkpoints> <acestep/models/turbo>`.
