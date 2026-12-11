# ir_music — Inspector Rust music helper

The Python side of `music` (see `docs/music.md`). The app installs it with
`--no-deps` into its own uv environment under
`~/Library/Application Support/InspectorRust/music/env` and starts one process
per job: `python -I -m ir_music --mode probe|generate|analyze`, one JSON command
on stdin, JSON events on stdout (types in `music-protocol/src/lib.rs`, mirrored
in `ir_music/protocol.py`). For development point the app at this folder with
`IR_MUSIC_HELPER_DIR=$PWD/music-helper`. `requirements.lock` (hash-pinned),
`acestep.pin`, `uv.pin` and `weights.manifest.json` pin everything that gets
downloaded; `licenses.json` is the licence audit of the locked environment,
produced by `tools/license_audit.py`.
