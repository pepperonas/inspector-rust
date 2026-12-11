#!/usr/bin/env bash
# bundle-music-helper.sh — copy the `ir_music` Python helper sources and their
# pins into an app bundle (Contents/Resources/music-helper), before signing,
# so the bundle's signature covers them.
#
#   bash scripts/bundle-music-helper.sh <path/to/InspectorRust.app> [rust-target-triple]
#
# Apple Silicon only (music generation runs on MPS). For any other triple this
# is a no-op and the app reports music generation as unsupported. The app
# installs the helper from a copy of this folder into its own uv environment
# (see core/rust-lib/src/music/setup.rs); tools/ and caches stay out.
set -euo pipefail

APP="${1:?usage: bundle-music-helper.sh <app> [triple]}"
TRIPLE="${2:-}"
REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

arch="${TRIPLE%%-*}"
[[ -z "${TRIPLE}" ]] && arch="$(uname -m)"
if [[ "${arch}" != "aarch64" && "${arch}" != "arm64" ]]; then
  echo "▸ music-helper: skipped for ${TRIPLE:-$(uname -m)} (Apple Silicon only)"
  exit 0
fi

SRC="${REPO_ROOT}/music-helper"
DEST="${APP}/Contents/Resources/music-helper"
rm -rf "${DEST}"
mkdir -p "${DEST}"
rsync -a --exclude 'tools/' --exclude '__pycache__/' --exclude '*.pyc' \
  --exclude 'build/' --exclude '*.egg-info/' --exclude 'tests/' --exclude '.*' \
  "${SRC}/" "${DEST}/"
for f in pyproject.toml requirements.lock acestep.pin uv.pin weights.manifest.json licenses.json ir_music/__main__.py; do
  [[ -f "${DEST}/${f}" ]] || { echo "✘ bundle-music-helper: ${f} missing" >&2; exit 1; }
done
echo "▸ music-helper: $(find "${DEST}" -type f | wc -l | tr -d ' ') files → ${DEST}"
