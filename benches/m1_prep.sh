#!/usr/bin/env bash
# benches/m1_prep.sh — per-run preparation for benches/m1_bench.sh (used as hyperfine --prepare).
#
# usage: benches/m1_prep.sh <mode>
#   modes: dry-run | commit | commit-toml | commit-json | rollback-cell | rollback-file
# env: M1_BIN (codex binary, absolute), M1_WORK (temp work dir), derives the repo root from the
#      script location for the fixtures.
#
# Every mode restores the fixture files under $M1_WORK/xdg and deletes $M1_WORK/state
# (cold state dir per run: the CLI recreates state/, snapshots/, history/, locks/). The
# rollback modes then commit one deterministic append; `rollback-file` also applies a
# third-party edit on another line and writes the `path@hash` spec to
# $M1_WORK/rollback-file.spec (the hash is deterministic: same fixture + same append).
set -euo pipefail

mode="${1:?usage: m1_prep.sh <mode>}"
: "${M1_BIN:?M1_BIN is required}"
: "${M1_WORK:?M1_WORK is required}"

repo="$(cd "$(dirname "$0")/.." && pwd)"
fish="$M1_WORK/xdg/fish/config.fish"
toml="$M1_WORK/xdg/app.toml"
json="$M1_WORK/xdg/app.json"

export HOME="$M1_WORK/home"
export XDG_CONFIG_HOME="$M1_WORK/xdg"
export CODEX_STATE_DIR="$M1_WORK/state"
export CODEX_AGENT="m1bench"

reset() {
  mkdir -p "$M1_WORK/home" "$M1_WORK/xdg/fish/conf.d" "$M1_WORK/xdg/fish/functions"
  cp "$repo/crates/codex-write/tests/fixtures/golden_config.fish" "$fish"
  cp "$repo/tests/fixtures/write/config.toml" "$toml"
  cp "$repo/tests/fixtures/write/pretty.json" "$json"
  chmod 644 "$fish" "$toml" "$json"
  rm -rf "$M1_WORK/state"
}

case "$mode" in
  dry-run | commit | commit-toml | commit-json)
    reset
    ;;
  rollback-cell)
    reset
    "$M1_BIN" set shell.fish.config.paths += '"/opt/homebrew/bin"' >/dev/null
    ;;
  rollback-file)
    reset
    json_out="$("$M1_BIN" set shell.fish.config.paths += '"/opt/homebrew/bin"' --json)"
    old_hash="$(printf '%s\n' "$json_out" | sed -n 's/.*"old_hash": "\([0-9a-f]*\)".*/\1/p')"
    if [ -z "$old_hash" ]; then
      echo "m1_prep: could not read old_hash from the setup commit" >&2
      exit 1
    fi
    # Third party edits a different line after our commit.
    sed -i.bak 's/set -gx EDITOR vim/set -gx EDITOR emacs/' "$fish"
    rm -f "$fish.bak"
    printf '%s@%s\n' "$fish" "$old_hash" > "$M1_WORK/rollback-file.spec"
    ;;
  *)
    echo "m1_prep: unknown mode $mode" >&2
    exit 1
    ;;
esac
