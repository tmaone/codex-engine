#!/usr/bin/env bash
# benches/m0_bench.sh — ORD-006 (M0-DoR D6): cold-start measurement for the two M0 commands.
#
# cold = a fresh process for every run (hyperfine's default: direct exec, no shell), 20 runs
# after 3 warmup runs; the OS page cache is warm, process spawn is included.
#
# usage: benches/m0_bench.sh <label> [codex-binary] [out-dir]
#   label        e.g. macos / linux
#   codex-binary default: target/release/codex
#   out-dir      default: benches/results (one JSON per command, hyperfine --export-json)
set -euo pipefail

label="${1:?usage: m0_bench.sh <label> [codex-binary] [out-dir]}"
binary="${2:-target/release/codex}"
out_dir="${3:-benches/results}"
runs="${RUNS:-20}"
warmup="${WARMUP:-3}"

if ! command -v hyperfine >/dev/null 2>&1; then
  echo "hyperfine is not installed (cargo install hyperfine, or apt-get install hyperfine)" >&2
  exit 1
fi
if [ ! -x "$binary" ]; then
  echo "binary not found or not executable: $binary (cargo build --release first)" >&2
  exit 1
fi

mkdir -p "$out_dir"
binary_abs="$(cd "$(dirname "$binary")" && pwd)/$(basename "$binary")"

run() { # name, command string (split by hyperfine's own shell-words parser)
  local name="$1" cmd="$2"
  echo "== $label · $name: $cmd"
  hyperfine --runs "$runs" --warmup "$warmup" --style basic \
    --export-json "$out_dir/$label-$name.json" "$cmd" | tail -2
}

run get-env-path "$binary_abs get env.PATH --json"
run tree-fs-depth2 "$binary_abs tree fs.~ --depth 2"
# Context, not a budget item: the process-spawn floor (clap parse only, no graph).
run context-version "$binary_abs --version"

echo "results: $out_dir/$label-*.json — summarise with: python3 benches/pcts.py $out_dir/$label-*.json"
