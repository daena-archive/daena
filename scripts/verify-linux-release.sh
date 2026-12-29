#!/bin/bash
set -euo pipefail

archive=${1:?Expected release tarball}
case ${2:?Expected architecture} in
  x86_64) machine='Advanced Micro Devices X86-64' ;;
  aarch64) machine='AArch64' ;;
  *) echo "Unsupported Linux architecture: $2" >&2; exit 1 ;;
esac
original=${3:?Expected original AppImage}

check_executable() {
  if [[ ! -f "$1" || ! -s "$1" || ! -x "$1" ]]; then
    echo "Missing, empty or non-executable file: $1" >&2
    exit 1
  fi
}

check_architecture() {
  check_executable "$1"
  local header
  header=$(LC_ALL=C readelf -h "$1")
  if ! grep -Eq 'Class:[[:space:]]+ELF64$' <<< "$header" ||
     ! grep -Eq "Machine:[[:space:]]+$machine$" <<< "$header"; then
    echo "Expected ELF64 ($machine) at $1." >&2
    grep -E 'Class:|Machine:' <<< "$header" >&2
    exit 1
  fi
}

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
tar -xzf "$archive" -C "$work"
cmp "$original" "$work/Daena.AppImage"
check_architecture "$work/Daena.AppImage"

# Extract without FUSE or a display and check the payload independently of the runtime.
(cd "$work" && ./Daena.AppImage --appimage-extract > /dev/null)
check_executable "$work/squashfs-root/AppRun"
check_architecture "$work/squashfs-root/usr/bin/daena"
echo "Verified AppImage and bundled daena ($2) in $archive."
