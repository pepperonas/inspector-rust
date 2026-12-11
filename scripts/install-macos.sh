#!/usr/bin/env bash
#
# install-macos.sh — build, sign, and install Inspector Rust into /Applications.
#
# WHY THIS SCRIPT EXISTS:
#   Inspector Rust has no Apple Developer ID. macOS TCC (Accessibility,
#   Screen Recording) keys a permission grant to the app's *code
#   signature*. A plain `tauri build` leaves the binary ad-hoc-signed,
#   and macOS keys an ad-hoc grant to the cdhash — the binary hash —
#   which changes on every rebuild. So "rebuild → install → grant →
#   rebuild" used to silently invalidate the grant on every iteration.
#
#   THE FIX — a stable self-signed certificate:
#   This script creates (once) a self-signed code-signing certificate in
#   a dedicated, script-managed keychain
#   (~/Library/Keychains/inspector-rust-signing.keychain-db) and signs
#   every build with it. With a real certificate — even self-signed —
#   TCC keys the grant to the app's *Designated Requirement*:
#
#       identifier "io.celox.inspector-rust" and
#       certificate leaf = H"<stable cert hash>"
#
#   That requirement does NOT reference the cdhash, so it stays constant
#   across rebuilds. Net effect: you grant Accessibility + Screen
#   Recording ONCE and the grant survives every future build.
#
#   The certificate is created fully non-interactively — no admin
#   password, no GUI "Always Allow" prompt. Its keychain has a hard-coded
#   local password: that keychain holds nothing but a self-signed
#   code-signing key, worthless off this machine and granting access to
#   nothing, so the password is not a secret.
#
#   ONE-TIME re-grant: the first install after switching from ad-hoc to
#   the self-signed cert needs a single re-grant — the stale ad-hoc TCC
#   entry won't match the new signature. After that it sticks. The in-app
#   Settings panel auto-detects the grant and offers a one-click relaunch.
#
#   If certificate creation fails for any reason, the script falls back
#   to ad-hoc signing (the previous behaviour) so it never hard-fails.
#
#   The build itself is still skipped when the source tree is unchanged
#   (SHA-256 over .rs / .ts / .tsx / .json / locks / entitlements) — now
#   purely a build-time optimisation, since the signature is stable
#   regardless. We hash the *source*, not the binary, because Rust
#   release builds aren't byte-reproducible.
#
# USAGE:
#   bash scripts/install-macos.sh         # build + install (idempotent) + launch
#   bash scripts/install-macos.sh --reset # …also tccutil-reset stale grants
#
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BUNDLE_ID="io.celox.inspector-rust"
APP_NAME="InspectorRust.app"
BUILD_OUT="${REPO_ROOT}/target/release/bundle/macos/${APP_NAME}"
INSTALL_PATH="/Applications/${APP_NAME}"
ENTITLEMENTS="${REPO_ROOT}/macos/src-tauri/entitlements.plist"

# Stable self-signed signing — see the header block for the full why.
SIGN_KEYCHAIN="${HOME}/Library/Keychains/inspector-rust-signing.keychain-db"
SIGN_CERT_CN="Inspector Rust Local Code Signing"
# Hard-coded on purpose: this keychain holds only a self-signed
# code-signing key that is worthless off this machine. A fixed password
# is what makes signing fully non-interactive (no admin password, no
# GUI prompt). It is not a secret.
SIGN_KEYCHAIN_PW="inspector-rust-local"

DO_RESET=0
for arg in "$@"; do
  case "$arg" in
    --reset) DO_RESET=1 ;;
    -h|--help)
      sed -n '2,/^set -euo pipefail/p' "$0" | sed 's/^# \{0,1\}//' | head -n -1
      exit 0
      ;;
    *) echo "unknown arg: $arg" >&2; exit 2 ;;
  esac
done

# ── helpers ─────────────────────────────────────────────────────────────────

bin_sha256() {
  # SHA-256 of the actual Mach-O — not the .app bundle wrapper.
  # NB: bash 3.2 (the macOS default) propagates non-zero exits from
  # command substitutions in `set -e` mode, so every helper here ends
  # with `return 0` to keep the caller's `var=$(helper)` from blowing up
  # the whole script when the helper just had nothing to print.
  local app="$1"
  local exe="${app}/Contents/MacOS/inspector-rust"
  if [[ -f "${exe}" ]]; then
    shasum -a 256 "${exe}" | cut -d' ' -f1
  fi
  return 0
}

# SHA-256 over every input that meaningfully affects the built binary.
# Rust release builds aren't byte-reproducible (paths, timestamps, LLVM
# non-determinism), so comparing the *output* across rebuilds always
# differs. Comparing the *inputs* gives us a reliable "did anything that
# matters actually change?" signal — and lets us skip the build itself,
# not just re-signing, when nothing did.
source_sha256() {
  (
    cd "${REPO_ROOT}"
    {
      find core/rust-lib/src core/rust-lib/Cargo.toml \
           core/frontend/src core/frontend/index.html \
           core/frontend/package.json core/frontend/tsconfig.json \
           core/frontend/vite.config.ts \
           ocr-helper record-render record-render-protocol record-cli \
           transcribe-core transcribe-helper transcribe-protocol scripts/bundle-transcribe.sh \
           music-protocol music-helper scripts/bundle-music-helper.sh \
           vendor/openscreen-compositor vendor/ffmpeg-licence \
           scripts/bundle-record-render.sh scripts/build-ffmpeg-macos.sh scripts/bundle-record-cli.sh \
           macos/src-tauri/src macos/src-tauri/Cargo.toml \
           macos/src-tauri/tauri.conf.json macos/src-tauri/entitlements.plist \
           macos/src-tauri/build.rs macos/src-tauri/capabilities \
           macos/src-tauri/Info.plist macos/src-tauri/resources \
           Cargo.toml Cargo.lock pnpm-lock.yaml \
           -type f \( -name '*.rs' -o -name '*.ts' -o -name '*.tsx' \
                   -o -name '*.json' -o -name '*.html' -o -name '*.toml' \
                   -o -name '*.lock' -o -name '*.yaml' -o -name '*.css' \
                   -o -name 'entitlements.plist' -o -name '*.c' -o -name '*.h' \
                   -o -name '*.sh' -o -name '*.md' -o -name 'COPYING*' -o -name 'LICENSE' \
                   -o -name '*.py' -o -name '*.pin' \) \
           2>/dev/null
    } | LC_ALL=C sort | xargs shasum -a 256 2>/dev/null | shasum -a 256 | cut -d' ' -f1
  )
}

stored_source_hash() {
  local app="$1"
  local f="${app}/Contents/Resources/.inspector-rust-source-hash"
  [[ -f "${f}" ]] && cat "${f}"
  return 0
}

write_source_hash() {
  local app="$1"
  local hash="$2"
  echo -n "${hash}" > "${app}/Contents/Resources/.inspector-rust-source-hash"
}

cdhash() {
  local app="$1"
  if [[ -d "${app}" ]]; then
    # `--verbose=4` is required to get the `CDHash=...` line; -dv alone
    # only prints `CodeDirectory v=… size=… flags=… hashes=… location=…`.
    codesign -dvvv "${app}" 2>&1 | sed -n 's/^CDHash=//p'
  fi
  return 0
}

current_identifier() {
  local app="$1"
  if [[ -d "${app}" ]]; then
    codesign -dv "${app}" 2>&1 | sed -n 's/^Identifier=//p'
  fi
  return 0
}

kill_running() {
  local pids
  pids=$(pgrep -f "${INSTALL_PATH}/Contents/MacOS/inspector-rust" || true)
  if [[ -n "${pids}" ]]; then
    echo "  stopping Inspector Rust PIDs: ${pids}"
    kill ${pids} 2>/dev/null || true
    sleep 1
  fi
}

# Add our signing keychain to the user's keychain search list (idempotent).
# codesign only resolves a `--sign <name>` identity from keychains on the
# search list — its `--keychain` flag is unreliable for this — so the
# dedicated keychain has to be on the list for signing to find the cert.
# Non-destructive: every existing keychain is preserved, ours is appended.
add_keychain_to_search_list() {
  local kc="$1"
  if security list-keychains -d user | grep -qF "${kc}"; then
    return 0
  fi
  local -a list=()
  local line
  while IFS= read -r line; do
    line="${line#"${line%%[![:space:]]*}"}"   # strip leading whitespace
    line="${line%\"}"; line="${line#\"}"        # strip surrounding quotes
    [[ -n "${line}" ]] && list+=("${line}")
  done < <(security list-keychains -d user)
  security list-keychains -d user -s "${list[@]}" "${kc}" 2>/dev/null || true
}

# Ensure the stable self-signed signing certificate exists, creating it
# once on first run, and that it's usable by codesign. Echoes the
# signing identity to use on stdout:
#   • the certificate common-name  → sign with the stable cert
#   • "-"                          → ad-hoc fallback (cert unavailable)
# All progress text goes to stderr so the caller can capture the
# identity cleanly. Always returns 0 — failure just means ad-hoc.
ensure_signing_cert() {
  # ── Create the cert + keychain once, if not already present ───────────
  if [[ ! -f "${SIGN_KEYCHAIN}" ]] \
     || ! security find-certificate -c "${SIGN_CERT_CN}" "${SIGN_KEYCHAIN}" >/dev/null 2>&1; then
    echo "▸ Creating a stable self-signed signing certificate (one-time)…" >&2

    local tmp
    tmp="$(mktemp -d)" || { echo "-"; return 0; }

    cat > "${tmp}/cert.cnf" <<'CNF'
[ req ]
distinguished_name = dn
x509_extensions    = v3
prompt             = no
[ dn ]
CN = Inspector Rust Local Code Signing
[ v3 ]
basicConstraints   = critical, CA:false
keyUsage           = critical, digitalSignature
extendedKeyUsage   = critical, codeSigning
CNF

    if ! openssl req -x509 -newkey rsa:2048 -nodes \
          -keyout "${tmp}/key.pem" -out "${tmp}/cert.pem" \
          -days 3650 -config "${tmp}/cert.cnf" >/dev/null 2>&1; then
      echo "  ⚠ openssl cert generation failed — falling back to ad-hoc signing" >&2
      rm -rf "${tmp}"; echo "-"; return 0
    fi
    # Legacy PKCS#12 algorithms (SHA1/3DES) — macOS' `security import`
    # cannot read the AES-256/SHA-256 default that OpenSSL 3 produces
    # ("MAC verification failed"). These flags work on OpenSSL 3 and
    # LibreSSL alike.
    if ! openssl pkcs12 -export -name "${SIGN_CERT_CN}" \
          -inkey "${tmp}/key.pem" -in "${tmp}/cert.pem" \
          -out "${tmp}/cert.p12" -passout "pass:${SIGN_KEYCHAIN_PW}" \
          -keypbe PBE-SHA1-3DES -certpbe PBE-SHA1-3DES -macalg SHA1 >/dev/null 2>&1; then
      echo "  ⚠ openssl p12 export failed — falling back to ad-hoc signing" >&2
      rm -rf "${tmp}"; echo "-"; return 0
    fi

    # Dedicated keychain — created if absent, no auto-lock timeout.
    if [[ ! -f "${SIGN_KEYCHAIN}" ]]; then
      if ! security create-keychain -p "${SIGN_KEYCHAIN_PW}" "${SIGN_KEYCHAIN}" 2>/dev/null; then
        echo "  ⚠ keychain create failed — falling back to ad-hoc signing" >&2
        rm -rf "${tmp}"; echo "-"; return 0
      fi
    fi
    security set-keychain-settings "${SIGN_KEYCHAIN}" 2>/dev/null || true
    security unlock-keychain -p "${SIGN_KEYCHAIN_PW}" "${SIGN_KEYCHAIN}" 2>/dev/null || true

    # `-A` → any tool may use the key (no per-app ACL prompt).
    if ! security import "${tmp}/cert.p12" -k "${SIGN_KEYCHAIN}" \
          -P "${SIGN_KEYCHAIN_PW}" -A >/dev/null 2>&1; then
      echo "  ⚠ keychain import failed — falling back to ad-hoc signing" >&2
      rm -rf "${tmp}"; echo "-"; return 0
    fi
    # Clear the key's partition list so codesign never shows a password
    # dialog — our keychain, our known password → fully non-interactive.
    security set-key-partition-list -S apple-tool:,apple: \
      -s -k "${SIGN_KEYCHAIN_PW}" "${SIGN_KEYCHAIN}" >/dev/null 2>&1 || true

    # Trust the cert for the code-signing policy — without this the
    # identity is "not trusted" and codesign refuses it. User-domain
    # trust needs no admin password (no `-d`, no sudo).
    if ! security add-trusted-cert -r trustRoot -p codeSign \
          "${tmp}/cert.pem" >/dev/null 2>&1; then
      echo "  ⚠ could not trust the certificate — falling back to ad-hoc" >&2
      rm -rf "${tmp}"; echo "-"; return 0
    fi

    rm -rf "${tmp}"
    echo "  ✓ certificate created + trusted" >&2
  fi

  # ── Idempotent every-run setup: unlock + search-list membership ───────
  security unlock-keychain -p "${SIGN_KEYCHAIN_PW}" "${SIGN_KEYCHAIN}" 2>/dev/null || true
  add_keychain_to_search_list "${SIGN_KEYCHAIN}"

  # Final gate — codesign only signs with a *valid* (trusted) identity.
  if security find-identity -v -p codesigning "${SIGN_KEYCHAIN}" 2>/dev/null \
       | grep -qF "${SIGN_CERT_CN}"; then
    echo "${SIGN_CERT_CN}"
  else
    echo "  ⚠ signing identity not valid — falling back to ad-hoc" >&2
    echo "-"
  fi
  return 0
}

ocr_helper_sha256() {
  (
    cd "${REPO_ROOT}"
    find ocr-helper/src ocr-helper/Cargo.toml -type f 2>/dev/null \
      | LC_ALL=C sort \
      | xargs shasum -a 256 \
      | shasum -a 256 \
      | awk '{print $1}'
  )
}

resign_app() {
  local app="$1"
  local sign_id="$2"
  local preserve_ir_ocr="${3:-0}"
  local -a dylib_args helper_args
  dylib_args=(--force --sign "${sign_id}")
  helper_args=(--force --sign "${sign_id}")
  if [[ -f "${ENTITLEMENTS}" ]]; then
    # Helper executables need `--entitlements` alongside `--options runtime`
    # so `disable-library-validation` lets `ir-record-render` load the
    # self-signed ffmpeg dylibs from `Contents/Frameworks/` (no Team ID).
    helper_args+=(--entitlements "${ENTITLEMENTS}" --options runtime)
  fi
  # The signing keychain is unlocked + on the search list by
  # ensure_signing_cert, so codesign resolves the identity by name.
  if [[ "${sign_id}" != "-" ]]; then
    security unlock-keychain -p "${SIGN_KEYCHAIN_PW}" "${SIGN_KEYCHAIN}" 2>/dev/null || true
  fi

  # Sign inside-out instead of `--deep` so a preserved `ir-ocr` binary keeps
  # its exact signature (and therefore macOS Vision's compiled model cache)
  # across app updates.
  if [[ -d "${app}/Contents/Frameworks" ]]; then
    for fw in "${app}/Contents/Frameworks/"*; do
      [[ -e "${fw}" ]] || continue
      codesign "${dylib_args[@]}" "${fw}"
    done
  fi
  if [[ -d "${app}/Contents/Resources/boom-driver.driver" ]]; then
    codesign --force --deep --sign "${sign_id}" "${app}/Contents/Resources/boom-driver.driver"
  fi
  for bin in "${app}/Contents/MacOS/"*; do
    [[ -f "${bin}" ]] || continue
    local name
    name="$(basename "${bin}")"
    [[ "${name}" == "inspector-rust" ]] && continue
    if [[ "${name}" == "ir-ocr" && "${preserve_ir_ocr}" -eq 1 ]]; then
      continue
    fi
    codesign "${helper_args[@]}" "${bin}"
  done

  local -a app_args
  app_args=(--force --sign "${sign_id}" --identifier "${BUNDLE_ID}")
  if [[ -f "${ENTITLEMENTS}" ]]; then
    app_args+=(--entitlements "${ENTITLEMENTS}" --options runtime)
  fi
  codesign "${app_args[@]}" "${app}"
}

reset_tcc() {
  echo "▸ Resetting stale TCC grants for ${BUNDLE_ID}…"
  tccutil reset Accessibility "${BUNDLE_ID}" 2>/dev/null || true
  tccutil reset PostEvent     "${BUNDLE_ID}" 2>/dev/null || true
  tccutil reset ScreenCapture "${BUNDLE_ID}" 2>/dev/null || true
  echo "  → next launch re-prompts for Accessibility + Screen Recording."
}

# ── 1) source hash — decide *before* building whether we even need to ──────

echo "▸ Hashing source tree…"
NEW_SRC_HASH="$(source_sha256)"
OLD_SRC_HASH="$(stored_source_hash "${INSTALL_PATH}")"
INSTALLED_ID="$(current_identifier "${INSTALL_PATH}")"

# A main binary that is not a Mach-O executable (e.g. truncated when the disk ran
# full: cargo only WARNS when stripping fails, the file stays corrupt) must never be
# kept or installed — "incorrect executable format" at launch.
binary_ok() {
  file -b "$1" 2>/dev/null | grep -q '^Mach-O'
}

UNCHANGED=0
if [[ -n "${NEW_SRC_HASH}" \
   && -n "${OLD_SRC_HASH}" \
   && "${NEW_SRC_HASH}" == "${OLD_SRC_HASH}" \
   && "${INSTALLED_ID}" == "${BUNDLE_ID}" \
   && -d "${INSTALL_PATH}" ]] \
   && binary_ok "${INSTALL_PATH}/Contents/MacOS/inspector-rust"; then
  UNCHANGED=1
fi

if [[ "${UNCHANGED}" -eq 1 ]]; then
  echo "▸ Source unchanged (sha256: ${NEW_SRC_HASH:0:12}…) — skipping build"
  echo "  Identifier: ${INSTALLED_ID}"
  echo "  cdhash:     $(cdhash "${INSTALL_PATH}")"
  echo "  → existing TCC grant survives (skipped build keeps the signature)"

  kill_running
  if [[ "${DO_RESET}" -eq 1 ]]; then
    reset_tcc
  fi
  echo "▸ Launching…"
  open "${INSTALL_PATH}"
  echo
  echo "✓ Re-launched $(defaults read "${INSTALL_PATH}/Contents/Info.plist" CFBundleShortVersionString) at ${INSTALL_PATH}"
  exit 0
fi

# ── 2) source changed — build ───────────────────────────────────────────────

echo "▸ Source changed (or first install) — full build + install"
[[ -n "${OLD_SRC_HASH}" ]] && echo "  old src sha256: ${OLD_SRC_HASH:0:12}…"
echo "  new src sha256: ${NEW_SRC_HASH:0:12}…"
echo "  ⚠ cdhash WILL change — TCC Accessibility grant must be re-given"
echo "    (the app's Settings panel auto-detects this and walks you"
echo "     through the steps; takes ~30 seconds)"

cd "${REPO_ROOT}"

# Re-use a just-finished release bundle (e.g. after a prior failed install
# step). Skips the multi-minute LTO rebuild.
if [[ "${IR_SKIP_BUILD:-0}" == "1" ]]; then
  if [[ ! -d "${BUILD_OUT}" ]]; then
    echo "✘ IR_SKIP_BUILD=1 but build output missing: ${BUILD_OUT}" >&2
    exit 1
  fi
  echo "▸ IR_SKIP_BUILD=1 — reusing ${BUILD_OUT}"
else

# Self-heal missing dependencies. A disk cleaner (or `cargo clean`'s sibling
# habit of nuking node_modules in "inactive" projects) can wipe node_modules,
# which makes the Tauri CLI vanish → `tauri build` dies with "command not found".
# `pnpm install` is idempotent and fast (~3 s) when the store cache is warm, so
# just run it whenever node_modules is absent.
if [[ ! -d "${REPO_ROOT}/node_modules" || ! -d "${REPO_ROOT}/core/frontend/node_modules" ]]; then
  echo "▸ node_modules missing — restoring dependencies (pnpm install)…"
  pnpm install
fi

# Build the "boom Audio" virtual driver first — it's bundled into the app as a
# resource (tauri.conf.json bundle.resources) for the in-app installer.
echo "▸ Building boom Audio driver…"
bash "${SCRIPT_DIR:-$(cd "$(dirname "$0")" && pwd)}/../boom-driver/build.sh" || echo "  (driver build failed — boom in-app install will be unavailable)"

echo "▸ Building InspectorRust.app (release, --bundles app)…"
# Cursor sandboxes may export CARGO_TARGET_DIR into a temp cache — that makes
# BUILD_OUT (repo target/) miss the real bundle. Always build into repo target/.
env -u CARGO_TARGET_DIR pnpm --filter inspector-rust-macos tauri build --bundles app

fi # IR_SKIP_BUILD

if [[ ! -d "${BUILD_OUT}" ]]; then
  echo "✘ build output missing: ${BUILD_OUT}" >&2
  exit 1
fi
if [[ "${UNCHANGED}" -eq 0 ]] && ! binary_ok "${BUILD_OUT}/Contents/MacOS/inspector-rust"; then
  echo "✘ the built binary is not a Mach-O executable (disk full while linking/stripping?)." >&2
  echo "  Free space, delete target/release/inspector-rust and run again." >&2
  exit 1
fi

# ── 3) install ──────────────────────────────────────────────────────────────

kill_running

# Preserve the existing signed `ir-ocr` helper if `ocr-helper/` has not
# changed, so its Mach-O signature stays byte-identical across app updates
# and macOS Vision keeps its compiled model cache warm.
NEW_OCR_HASH="$(ocr_helper_sha256)"
OLD_OCR_HASH=""
if [[ -f "${INSTALL_PATH}/Contents/Resources/.ir-ocr-source-hash" ]]; then
  OLD_OCR_HASH="$(cat "${INSTALL_PATH}/Contents/Resources/.ir-ocr-source-hash")"
fi
SAVED_IR_OCR=""
if [[ -n "${NEW_OCR_HASH}" \
   && "${NEW_OCR_HASH}" == "${OLD_OCR_HASH}" \
   && -f "${INSTALL_PATH}/Contents/MacOS/ir-ocr" ]] \
   && codesign --verify --strict "${INSTALL_PATH}/Contents/MacOS/ir-ocr" 2>/dev/null; then
  SAVED_IR_OCR="$(mktemp "${TMPDIR:-/tmp}/ir-ocr-saved.XXXXXX")"
  cp -p "${INSTALL_PATH}/Contents/MacOS/ir-ocr" "${SAVED_IR_OCR}"
fi

echo "▸ Replacing ${INSTALL_PATH}…"
rm -rf "${INSTALL_PATH}"
cp -R "${BUILD_OUT}" "${INSTALL_PATH}"

# Quarantine attribute: set by `cp` from a different volume; it triggers
# Gatekeeper "are you sure you want to open" and *also* invalidates the
# code signature for some macOS versions.
xattr -dr com.apple.quarantine "${INSTALL_PATH}" 2>/dev/null || true

# Inject NSAppleEventsUsageDescription into the bundled Info.plist.
# Tauri 2's bundler has no first-class field for arbitrary Info.plist
# keys, so we add this one with plutil before (re-)signing. The text
# is what macOS shows the user in the Automation TCC prompt the first
# time Ctrl+Shift+F asks Finder for its selection (v0.30.0+).
INFO_PLIST="${INSTALL_PATH}/Contents/Info.plist"
if [[ -f "${INFO_PLIST}" ]]; then
  # The usage-description text is baked in at install time, so it follows the
  # OS language here (the app's "system" default). macOS still renders the
  # dialog chrome in its own language; only this sentence is ours.
  OS_LANG="$(defaults read -g AppleLocale 2>/dev/null || echo en)"
  if [[ "${OS_LANG}" == de* ]]; then
    AE_DESC='Inspector Rust nutzt Apple Events, um deine Finder-Auswahl zu lesen, damit das Popup Aktionen (Größe ändern, OCR, …) auf die ausgewählten Dateien anwenden kann.'
    MIC_DESC='Inspector Rust nutzt das Mikrofon zur Live-BPM-Erkennung („bpm“ im Popup) und, wenn du es wählst, um deine Stimme bei Bildschirmaufnahmen („record“) als eigene Spur aufzunehmen.'
    AUDIO_CAPTURE_DESC='Inspector Rust transkribiert den Systemton nur, während du eine Transkription startest.'
    CAM_DESC='Inspector Rust nutzt die Kamera, um dich bei Bildschirmaufnahmen („record“) als eigene Spur aufzunehmen — nur wenn du die Kamera für eine Aufnahme einschaltest.'
    BT_DESC='Inspector Rust nutzt Bluetooth für den „btsniff“-Live-Scan — er listet nahe sendende Bluetooth-LE-Geräte zur Inspektion. Aufzeichnungen bleiben auf diesem Mac.'
  else
    AE_DESC='Inspector Rust uses Apple Events to read your Finder selection so the popup can run actions (resize, OCR, …) on the files you have selected.'
    MIC_DESC='Inspector Rust uses the microphone for live BPM detection (type "bpm" in the popup) and, if you choose, to record your voice as a separate track in screen recordings ("record").'
    AUDIO_CAPTURE_DESC='Inspector Rust transcribes system audio only while you run a transcription.'
    CAM_DESC='Inspector Rust uses the camera to record you as a separate track in screen recordings ("record") — only when you turn the camera on for a recording.'
    BT_DESC='Inspector Rust uses Bluetooth for the "btsniff" live scan — it lists nearby advertising Bluetooth LE devices for inspection. Captures stay on this Mac.'
  fi
  # `-replace` works whether or not the key already exists.
  if plutil -replace NSAppleEventsUsageDescription -string "${AE_DESC}" \
       "${INFO_PLIST}" 2>/dev/null; then
    echo "▸ Injected NSAppleEventsUsageDescription into Info.plist"
  else
    echo "  ⚠ plutil replace of NSAppleEventsUsageDescription failed — Automation prompt may show generic copy"
  fi

  # Same trick for NSMicrophoneUsageDescription — required by macOS
  # before getUserMedia({audio: true}) can pop the mic-permission
  # prompt. Used by the `bpm` overlay (v0.45.0+) to detect BPM from
  # the microphone in real time, and by `record` for the mic track.
  if plutil -replace NSMicrophoneUsageDescription -string "${MIC_DESC}" \
       "${INFO_PLIST}" 2>/dev/null; then
    echo "▸ Injected NSMicrophoneUsageDescription into Info.plist"
  else
    echo "  ⚠ plutil replace of NSMicrophoneUsageDescription failed — Microphone prompt may show generic copy"
  fi

  # NSAudioCaptureUsageDescription: the Core Audio process tap of the live
  # transcription (ir-transcribe) asks for "audio capture" with this text.
  plutil -replace NSAudioCaptureUsageDescription -string "${AUDIO_CAPTURE_DESC}" \
       "${INFO_PLIST}" 2>/dev/null || echo "  ⚠ plutil replace of NSAudioCaptureUsageDescription failed"

  # Same trick for NSCameraUsageDescription — required by macOS before
  # AVFoundation may ask for the camera; without it TCC ends the process
  # on the first request. Used by `record` for the optional webcam track.
  # Unlike the other strings this one is not optional: a camera request without it is a
  # crash, not a generic prompt. So a failed write (or a read-back that doesn't match)
  # aborts the install instead of shipping an app that dies on "camera on".
  if plutil -replace NSCameraUsageDescription -string "${CAM_DESC}" \
       "${INFO_PLIST}" 2>/dev/null \
     && [[ "$(plutil -extract NSCameraUsageDescription raw "${INFO_PLIST}" 2>/dev/null)" == "${CAM_DESC}" ]]; then
    echo "▸ Injected NSCameraUsageDescription into Info.plist"
  else
    echo "✗ Could not write NSCameraUsageDescription into ${INFO_PLIST} — aborting (the app would be killed by TCC on the first camera request)." >&2
    exit 1
  fi

  # Same trick for NSBluetoothAlwaysUsageDescription — required by macOS
  # before CoreBluetooth can scan. Used by the `btsniff` live BLE scanner
  # (v0.180.0+) to log advertising devices in real time.
  if plutil -replace NSBluetoothAlwaysUsageDescription -string "${BT_DESC}" \
       "${INFO_PLIST}" 2>/dev/null; then
    echo "▸ Injected NSBluetoothAlwaysUsageDescription into Info.plist"
  else
    echo "  ⚠ plutil replace of NSBluetoothAlwaysUsageDescription failed — Bluetooth prompt may show generic copy"
  fi
else
  echo "✗ ${INFO_PLIST} not found — cannot write NSCameraUsageDescription; aborting." >&2
  exit 1
fi

# Bundle the boom Audio driver into the app's Resources. NOT via tauri.conf
# `bundle.resources` — that path (boom-driver/build/…) doesn't exist on a fresh
# or CI checkout, and the tauri-build script validates resource paths at compile
# time, which broke `cargo build --workspace`. Copy it in here instead, *before*
# signing so `--deep` seals it (same reason as the source hash below). The app
# reads it from `resource_dir()/boom-driver.driver` for the in-panel installer.
DRIVER_SRC="${REPO_ROOT}/boom-driver/build/boom-driver.driver"
if [[ -d "${DRIVER_SRC}" ]]; then
  rm -rf "${INSTALL_PATH}/Contents/Resources/boom-driver.driver"
  # Strip provenance/quarantine xattrs — they make `cp` into /Applications fail
  # with "Operation not permitted" on recent macOS.
  xattr -cr "${DRIVER_SRC}" 2>/dev/null || true
  cp -R "${DRIVER_SRC}" "${INSTALL_PATH}/Contents/Resources/boom-driver.driver"
  xattr -cr "${INSTALL_PATH}/Contents/Resources/boom-driver.driver" 2>/dev/null || true
  echo "▸ Bundled boom Audio driver into Resources"
else
  echo "  ⚠ boom driver not built (${DRIVER_SRC}) — in-app boom install unavailable"
fi

# Menu titles of the macOS services ("IR: …") in the system language. Before
# signing, so the signature covers them.
bash "${REPO_ROOT}/scripts/bundle-services.sh" "${INSTALL_PATH}"

# Bundle the `ir-ocr` helper next to the app binary. OCR runs in this
# separate process because macOS caches the compiled Vision model per binary
# (keyed by binary + signature): the app binary changes every release (30–110 s
# cold OCR after each update), this one only when `ocr-helper/` changes.
# When `ocr-helper/` is unchanged we keep the previously signed binary untouched.
IR_OCR_PRESERVED=0
if [[ -n "${SAVED_IR_OCR}" && -f "${SAVED_IR_OCR}" ]]; then
  cp -p "${SAVED_IR_OCR}" "${INSTALL_PATH}/Contents/MacOS/ir-ocr"
  rm -f "${SAVED_IR_OCR}"
  echo -n "${NEW_OCR_HASH}" > "${INSTALL_PATH}/Contents/Resources/.ir-ocr-source-hash"
  IR_OCR_PRESERVED=1
  echo "▸ Preserved signed ir-ocr helper (ocr-helper unchanged — Vision cache stays warm)"
elif env -u CARGO_TARGET_DIR cargo build --release -p ir-ocr-helper --bin ir-ocr --manifest-path "${REPO_ROOT}/Cargo.toml"; then
  cp "${REPO_ROOT}/target/release/ir-ocr" "${INSTALL_PATH}/Contents/MacOS/ir-ocr"
  xattr -c "${INSTALL_PATH}/Contents/MacOS/ir-ocr" 2>/dev/null || true
  echo -n "${NEW_OCR_HASH}" > "${INSTALL_PATH}/Contents/Resources/.ir-ocr-source-hash"
  echo "▸ Bundled the ir-ocr helper"
else
  echo "  ⚠ ir-ocr helper build failed — OCR runs in-process (slow first OCR after updates)"
fi

# Bundle the `record` editor's render helper (ir-record-render) and the LGPL
# ffmpeg dylibs it links (Contents/Frameworks, @rpath install names), plus the
# licence notices — before signing so the deep sign seals them. Fatal on
# failure: a bundle whose helper points at a build-machine path must not ship.
# See scripts/bundle-record-render.sh.
bash "${REPO_ROOT}/scripts/bundle-record-render.sh" "${INSTALL_PATH}"
# The `ir-record` command line + MCP server (talks to the app over its control
# socket). See scripts/bundle-record-cli.sh.
bash "${REPO_ROOT}/scripts/bundle-record-cli.sh" "${INSTALL_PATH}"
# The live transcription helper (whisper.cpp on Metal). See scripts/bundle-transcribe.sh.
bash "${REPO_ROOT}/scripts/bundle-transcribe.sh" "${INSTALL_PATH}"
# The music helper (Python sources + pins; the env is set up on first use).
# See scripts/bundle-music-helper.sh.
bash "${REPO_ROOT}/scripts/bundle-music-helper.sh" "${INSTALL_PATH}"

# Stamp the source hash *before* signing so the file is covered by the
# code signature's resource seal. Writing it afterwards adds an unsealed
# file to Contents/Resources/ — `codesign --verify` then fails with "a
# sealed resource is missing or invalid", which can invalidate the
# signature macOS evaluates for the TCC grant.
write_source_hash "${INSTALL_PATH}" "${NEW_SRC_HASH}"

echo "▸ Signing with stable identifier ${BUNDLE_ID}…"
SIGN_ID="$(ensure_signing_cert)"
if [[ "${SIGN_ID}" == "-" ]]; then
  echo "  ⚠ signing ad-hoc (fallback) — TCC grant will need re-giving on rebuild"
else
  echo "  signing with stable self-signed cert: ${SIGN_ID}"
fi
if [[ -f "${ENTITLEMENTS}" ]]; then
  echo "  using entitlements: ${ENTITLEMENTS}"
fi
resign_app "${INSTALL_PATH}" "${SIGN_ID}" "${IR_OCR_PRESERVED}"

if [[ "${DO_RESET}" -eq 1 ]]; then
  reset_tcc
fi

echo "▸ Verifying signature…"
if codesign --verify --deep --strict "${INSTALL_PATH}" 2>&1 | sed 's/^/  /'; then
  echo "  ✓ signature verifies (seal intact)"
else
  echo "  ⚠ codesign --verify failed — the TCC grant may not stick"
fi
codesign -dv "${INSTALL_PATH}" 2>&1 | sed 's/^/  /'
echo "  Identifier:        $(current_identifier "${INSTALL_PATH}")"
echo "  cdhash this build: $(cdhash "${INSTALL_PATH}")"
echo "  source hash:       ${NEW_SRC_HASH:0:12}…"
if [[ "${SIGN_ID}" != "-" ]]; then
  DR="$(codesign -d -r- "${INSTALL_PATH}" 2>&1 | sed -n 's/^designated => //p')"
  echo "  designated req:    ${DR}"
  echo "  → this requirement is cdhash-free — the TCC grant survives rebuilds"
fi

# The app binary itself must never link ffmpeg — only the helper does (an
# accidental dependency would load libav into every popup start).
if otool -L "${INSTALL_PATH}/Contents/MacOS/inspector-rust" | grep -q libav; then
  echo "✘ the app binary links libav — ffmpeg belongs to ir-record-render only" >&2
  exit 1
fi

# Smoke-test the signed render helper so dyld / library-validation issues are
# caught at install time instead of failing on the first video export.
if [[ -x "${INSTALL_PATH}/Contents/MacOS/ir-record-render" ]]; then
  if ! "${INSTALL_PATH}/Contents/MacOS/ir-record-render" </dev/null >/dev/null 2>&1; then
    echo "✘ signed ir-record-render failed to launch (check codesign entitlements / dylibs)" >&2
    exit 1
  fi
fi

# Have macOS read the app's services again (Finder → Services).
/System/Library/CoreServices/pbs -update 2>/dev/null || true
echo "▸ Launching…"
open "${INSTALL_PATH}"

echo
echo "✓ Installed $(defaults read "${INSTALL_PATH}/Contents/Info.plist" CFBundleShortVersionString) at ${INSTALL_PATH}"
echo

# ── 4) housekeeping: keep target/ from ballooning (balanced strategy) ─────────
# The app is now installed in /Applications, so target/ is disposable. We keep
# the *release* build cache (so the next rebuild stays fast/incremental) but:
#   1) drop target/debug — dev (`pnpm dev:macos`) artifacts, never needed for a
#      release install, and the single biggest hog if you ever ran the dev server;
#   2) keep only the newest .dmg (they pile up one per version);
#   3) hard-cap the total — over many builds, Cargo never garbage-collects the
#      rlibs of *old* dependency versions in release/deps, so it can creep up.
#      Past the cap, a one-off `cargo clean` resets it (next build is full). This
#      is what stops it ever reaching tens of GB again. Tune/disable via
#      IR_TARGET_CAP_GB (default 12; set 0 to disable).
TARGET_DIR="${REPO_ROOT}/target"
if [[ -d "${TARGET_DIR}" ]]; then
  rm -rf "${TARGET_DIR}/debug" 2>/dev/null || true
  DMG_DIR="${TARGET_DIR}/release/bundle/dmg"
  if [[ -d "${DMG_DIR}" ]]; then
    # newest first; delete everything after the first
    ls -t "${DMG_DIR}"/*.dmg 2>/dev/null | tail -n +2 | while IFS= read -r old; do
      rm -f "${old}"
    done
  fi
  CAP_GB="${IR_TARGET_CAP_GB:-12}"
  if [[ "${CAP_GB}" != "0" ]]; then
    SIZE_GB="$(du -sg "${TARGET_DIR}" 2>/dev/null | awk '{print $1}')"
    if [[ -n "${SIZE_GB}" && "${SIZE_GB}" -ge "${CAP_GB}" ]]; then
      echo "▸ target/ is ~${SIZE_GB} GB (≥ ${CAP_GB} GB cap) — running 'cargo clean' (next build will be a full compile)"
      ( cd "${REPO_ROOT}" && cargo clean ) || true
    fi
  fi
  echo "▸ Cleaned build dir → target/ now $(du -sh "${TARGET_DIR}" 2>/dev/null | awk '{print $1}')"
fi
if [[ "${SIGN_ID}" != "-" ]]; then
  echo "Signed with the stable self-signed cert — you grant permissions ONCE:"
  echo "  • If this is the first build since the switch to stable signing, you"
  echo "    need a single re-grant (the old ad-hoc TCC entry no longer matches)."
  echo "  • Open Inspector Rust → Settings tab. The green Restart prompt appears"
  echo "    once you toggle Inspector Rust on in System Settings → Accessibility."
  echo "  • After that, every future rebuild keeps the grant — no re-granting."
  echo "  • Stuck? bash scripts/install-macos.sh --reset (wipes stale TCC entries)."
else
  echo "If Accessibility access is missing after launch:"
  echo "  • Open Inspector Rust → Settings tab. The green Restart prompt appears once"
  echo "    you toggle Inspector Rust on in System Settings → Accessibility."
  echo "  • Or: bash scripts/install-macos.sh --reset (wipes stale TCC entries)."
fi
