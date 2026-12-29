#!/bin/bash
set -euo pipefail

archive=${1:?Usage: bash scripts/verify-macos-release.sh <release.zip>}
work=$(mktemp -d)
mount="$work/mounted"
mounted=false
cleanup() {
  if [[ "$mounted" == true ]]; then
    hdiutil detach "$mount" || exit 1
  fi
  rm -rf "$work"
}
trap cleanup EXIT

unzip -q "$archive" -d "$work/archive"
shopt -s nullglob
images=("$work"/archive/*.dmg)
if [[ ${#images[@]} -ne 1 || ! -s "${images[0]}" ]]; then
  echo "Expected one non-empty disk image in $archive." >&2
  exit 1
fi

mkdir "$mount"
hdiutil attach -readonly -nobrowse -noautoopen -mountpoint "$mount" "${images[0]}"
mounted=true

# Verify the shipped app, since the executable alone can pass with a linker signature.
app="$mount/Daena Archive.app"
codesign --verify --deep --strict --verbose=2 -R='identifier "com.daena.archive"' "$app"
if [[ ! -s "$app/Contents/_CodeSignature/CodeResources" ]]; then
  echo "Missing resource seal in Daena Archive.app." >&2
  exit 1
fi
