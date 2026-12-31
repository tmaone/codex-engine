#!/bin/sh
# pin-sha256.sh — pin the Homebrew formula's macOS digests from the release build's artifacts.
#
#   sh packaging/homebrew/pin-sha256.sh <dist-dir> [<formula>]
#
# <dist-dir> holds the `codex-<tag>-<target>.tar.gz` and `.sha256` files the release workflow
# produced (the draft release's assets, or the workflow's `dist/`). The digests are read from the
# `.sha256` files and written into the formula's `on_arm` / `on_intel` blocks. The version is taken
# from the tarball names and must match the formula's `version`.
set -eu

DIST=${1:?usage: pin-sha256.sh <dist-dir> [<formula>]}
HERE=$(cd -- "$(dirname -- "$0")" && pwd)
FORMULA=${2:-$HERE/codex.rb}
TMP=$(mktemp)
trap 'rm -f "$TMP"' EXIT

find_digest() {
  target=$1
  file=""
  for candidate in "$DIST"/codex-*-"${target}".tar.gz.sha256; do
    [ -f "$candidate" ] || continue
    file=$candidate
    break
  done
  [ -n "$file" ] || { echo "pin-sha256: no .sha256 for target ${target} in ${DIST}" >&2; exit 1; }
  awk '{print $1}' "$file" | head -1
}

arm=$(find_digest aarch64-apple-darwin)
intel=$(find_digest x86_64-apple-darwin)
for digest in "$arm" "$intel"; do
  case "$digest" in
    *[!0-9a-f]|"") echo "pin-sha256: not a sha256 digest: $digest" >&2; exit 1 ;;
  esac
  [ ${#digest} -eq 64 ] || { echo "pin-sha256: digest is ${#digest} chars, not 64: $digest" >&2; exit 1; }
done

awk -v arm="$arm" -v intel="$intel" '
  /on_arm do/ { arm_block = 1 }
  /on_intel do/ { arm_block = 0; intel_block = 1 }
  /sha256 "/ && arm_block   { sub(/sha256 ".*"/, "sha256 \"" arm "\""); arm_block = 0 }
  /sha256 "/ && intel_block { sub(/sha256 ".*"/, "sha256 \"" intel "\""); intel_block = 0 }
  { print }
' "$FORMULA" > "$TMP"
cp "$TMP" "$FORMULA"
echo "pin-sha256: aarch64-apple-darwin $arm"
echo "pin-sha256: x86_64-apple-darwin  $intel"
echo "pin-sha256: wrote $FORMULA"
