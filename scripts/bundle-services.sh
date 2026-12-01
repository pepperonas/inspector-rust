#!/usr/bin/env bash
# Copy the localized titles of the macOS services into an app bundle.
# Usage: bundle-services.sh <path to .app>   (run before signing)
set -euo pipefail
APP="${1:?path to the .app}"
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
SRC="${ROOT}/macos/src-tauri/resources"
for lang in en de; do
  mkdir -p "${APP}/Contents/Resources/${lang}.lproj"
  cp "${SRC}/${lang}.lproj/ServicesMenu.strings" "${APP}/Contents/Resources/${lang}.lproj/ServicesMenu.strings"
done
# The plist the bundler merged must carry the services.
if ! /usr/bin/plutil -extract NSServices xml1 -o /dev/null "${APP}/Contents/Info.plist" 2>/dev/null; then
  echo "✘ ${APP}: Info.plist has no NSServices — services would not appear" >&2
  exit 1
fi
echo "▸ Bundled the services' menu titles (en, de)"
