#!/usr/bin/env bash
# benches/m1_bench.sh — ORD-109 (M1-DoR D9): end-to-end M1 write-path measurements.
#
# cold = a fresh process per sample (hyperfine executes the binary directly, no shell); the OS
# page cache is warm, process spawn is included. Each timed command is preceded by
# benches/m1_prep.sh (hyperfine --prepare), which restores the fixtures and deletes the state
# dir (cold state dir per run) and, for the rollback rows, commits a deterministic setup commit.
# The in-process gate bench is a separate row set: `target/release/examples/bench_gate`.
#
# usage: benches/m1_bench.sh <label> [codex-binary] [out-dir]
#   label        macos / linux
#   codex-binary default: target/release/codex
#   out-dir      default: benches/results  (files: m1-<label>-<bench>.json)
set -euo pipefail

label="${1:?usage: m1_bench.sh <label> [codex-binary] [out-dir]}"
binary="${2:-target/release/codex}"
out_dir="${3:-benches/results}"
runs="${RUNS:-30}"
warmup="${WARMUP:-5}"

if ! command -v hyperfine >/dev/null 2>&1; then
  echo "hyperfine is not installed (cargo install hyperfine, or apt-get install hyperfine)" >&2
  exit 1
fi
if [ ! -x "$binary" ]; then
  echo "binary not found or not executable: $binary (cargo build --release first)" >&2
  exit 1
fi

repo="$(cd "$(dirname "$0")/.." && pwd)"
prep="$repo/benches/m1_prep.sh"
mkdir -p "$out_dir"
binary_abs="$(cd "$(dirname "$binary")" && pwd)/$(basename "$binary")"
gate_bin="$(dirname "$binary_abs")/examples/bench_gate"

work="$(mktemp -d "${TMPDIR:-/tmp}/m1bench.XXXXXX")"
trap 'rm -rf "$work"' EXIT
export M1_BIN="$binary_abs"
export M1_WORK="$work"
# The timed commands inherit these from the harness (the --prepare script sets the same values).
export HOME="$work/home"
export XDG_CONFIG_HOME="$work/xdg"
export CODEX_STATE_DIR="$work/state"
export CODEX_AGENT="m1bench"

# Record the machine load alongside the numbers.
{
  date -u +"%Y-%m-%dT%H:%M:%SZ"
  uname -a
  uptime
  if command -v sysctl >/dev/null 2>&1 && sysctl -n hw.ncpu >/dev/null 2>&1; then
    echo "cpus: $(sysctl -n hw.ncpu)"
  else
    echo "cpus: $(nproc 2>/dev/null || echo unknown)"
  fi
} > "$out_dir/m1-$label-load.txt"

fish="$work/xdg/fish/config.fish"
toml="$work/xdg/app.toml"
json="$work/xdg/app.json"

run() { # name, prepare mode, command string
  local name="$1" mode="$2" cmd="$3"
  echo "== $label · $name: $cmd"
  hyperfine --runs "$runs" --warmup "$warmup" --style basic \
    --prepare "$prep $mode" \
    --export-json "$out_dir/m1-$label-$name.json" "$cmd" | tail -2
}

# 1. dry-run — plan + validate + process spawn; writes nothing.
run dry-run dry-run "$binary_abs set shell.fish.config.paths += '\"/opt/homebrew/bin\"' --dry-run"

# 2. durable commit — lock, CAS read, temp write + metadata copy, F_BARRIERFSYNC/fdatasync, two
#    snapshots, renameat, dir F_FULLFSYNC/fsync, verify re-read, epoch + history append.
run commit commit "$binary_abs set shell.fish.config.paths += '\"/opt/homebrew/bin\"'"

# 3. the other two formats.
run commit-toml commit-toml "$binary_abs set 'config.\"$toml\".daemon.workers' = 8"
run commit-json commit-json "$binary_abs set 'config.\"$json\".log.retain' = 9"

# 4. rollback-cell — one append committed in --prepare, then `codex rollback <addr>`.
run rollback-cell rollback-cell "$binary_abs rollback shell.fish.config.paths"

# 5. rollback-file — setup commit + third-party edit in --prepare, then the three-way restore.
"$prep" rollback-file
spec="$(cat "$work/rollback-file.spec")"
run rollback-file rollback-file "$binary_abs rollback --file '$spec'"

# 6. in-process gate bench (plan_write + validate, no process spawn) when the example is built.
if [ -x "$gate_bin" ]; then
  if [ -n "${GATE_ITERATIONS:-}" ]; then
    echo "== $label · gate (in-process, --iterations $GATE_ITERATIONS)"
    "$gate_bin" --iterations "$GATE_ITERATIONS" > "$out_dir/m1-$label-gate.json"
  else
    echo "== $label · gate (in-process, 500 iterations per case; 30 for the >500 KB file)"
    "$gate_bin" > "$out_dir/m1-$label-gate.json"
  fi
  cat "$out_dir/m1-$label-gate.json"
else
  echo "note: $gate_bin not built (cargo build --release -p codex-write --example bench_gate)" >&2
fi

echo "results: $out_dir/m1-$label-*.json — summarise with: python3 benches/pcts.py $out_dir/m1-$label-*.json"
