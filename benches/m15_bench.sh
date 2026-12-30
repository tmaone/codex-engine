#!/usr/bin/env bash
# benches/m15_bench.sh — ORD-118 (T118): M1.5 exit-script parse+evaluate and `codex run` spawn floor.
#
# In-process: `target/release/examples/m15_bench examples/m15-exit.codex --iterations N`
# (release build of `crates/codex-lang/examples/m15_bench.rs`; fake host, no process spawn, no
# writes). CLI: hyperfine over the release `codex` binary, 30 runs / 5 warm-up:
#   - tiny: `codex run <one-line 1 + 1>` (process start + parse + eval + print)
#   - exit-write: `codex run examples/m15-exit.codex <listing>` with a fresh fixture per sample
#     (includes `ls` spawn and the durable write-gate commit; --dry-run is not usable for the
#     exit script because T115's dry-run host returns an empty placeholder for `bin.ls`).
#
# usage: benches/m15_bench.sh <label> [codex-binary] [out-dir]
set -euo pipefail

label="${1:?usage: m15_bench.sh <label> [codex-binary] [out-dir]}"
binary="${2:-target/release/codex}"
out_dir="${3:-benches/results}"
runs="${RUNS:-30}"
warmup="${WARMUP:-5}"
iterations="${ITERATIONS:-100}"

if ! command -v hyperfine >/dev/null 2>&1; then
  echo "hyperfine is not installed (cargo install hyperfine, or apt-get install hyperfine)" >&2
  exit 1
fi
if [ ! -x "$binary" ]; then
  echo "binary not found or not executable: $binary (cargo build --release first)" >&2
  exit 1
fi

repo="$(cd "$(dirname "$0")/.." && pwd)"
prep="$repo/benches/m15_prep.sh"
mkdir -p "$out_dir"
binary_abs="$(cd "$(dirname "$binary")" && pwd)/$(basename "$binary")"
example_bin="$(dirname "$binary_abs")/examples/m15_bench"
if [ ! -x "$example_bin" ]; then
  echo "m15_bench example not built: cargo build --release -p codex-lang --example m15_bench" >&2
  exit 1
fi

work="$(mktemp -d "${TMPDIR:-/tmp}/m15bench.XXXXXX")"
trap 'rm -rf "$work"' EXIT
export HOME="$work/home"
export XDG_CONFIG_HOME="$work/xdg"
export CODEX_CONFIG_HOME="$work/xdg/codex"
export CODEX_STATE_DIR="$work/state"
export CODEX_AGENT="m15bench"
mkdir -p "$work/listing"
dd if=/dev/zero of="$work/listing/small.log" bs=10 count=1 2>/dev/null
dd if=/dev/zero of="$work/listing/spaced name.log" bs=30 count=1 2>/dev/null
dd if=/dev/zero of="$work/listing/large.log" bs=60 count=1 2>/dev/null
dd if=/dev/zero of="$work/listing/biggest.log" bs=100 count=1 2>/dev/null
dd if=/dev/zero of="$work/listing/tiny.txt" bs=5 count=1 2>/dev/null
dd if=/dev/zero of="$work/listing/medium.txt" bs=200 count=1 2>/dev/null
printf '1 + 1\n' > "$work/tiny.codex"
"$prep" "$work"

{
  date -u +"%Y-%m-%dT%H:%M:%SZ"
  if command -v sw_vers >/dev/null 2>&1; then sw_vers; fi
  uname -a
  uptime
  if command -v sysctl >/dev/null 2>&1; then
    echo "cpu: $(sysctl -n machdep.cpu.brand_string 2>/dev/null || sysctl -n hw.model 2>/dev/null || echo unknown)"
    echo "cpus: $(sysctl -n hw.ncpu 2>/dev/null || echo unknown)"
  else
    echo "cpus: $(nproc 2>/dev/null || echo unknown)"
  fi
  rustc --version
  cargo --version
  echo "binary: $binary_abs"
  echo "binary_bytes: $(wc -c < "$binary_abs" | tr -d ' ')"
  echo "profile: release (bench expects target/release/codex)"
} > "$out_dir/m15-$label-meta.txt"

echo "== $label · in-process parse/parse+evaluate ($iterations iterations)"
"$example_bin" "$repo/examples/m15-exit.codex" --iterations "$iterations" \
  > "$out_dir/m15-$label-inproc.json"
cat "$out_dir/m15-$label-inproc.json"

echo "== $label · cli tiny (codex run 1+1)"
hyperfine --runs "$runs" --warmup "$warmup" --style basic \
  --export-json "$out_dir/m15-$label-cli-tiny.json" \
  "$binary_abs run $work/tiny.codex" | tail -2

echo "== $label · cli exit-write (exit script against fresh fixture per sample)"
hyperfine --runs "$runs" --warmup "$warmup" --style basic \
  --prepare "$prep $work" \
  --export-json "$out_dir/m15-$label-cli-exit-write.json" \
  "$binary_abs run $repo/examples/m15-exit.codex $work/listing" | tail -2

# Optional peak RSS of one exit-script run (macOS `-l`, Linux `-v`).
if [ -x /usr/bin/time ]; then
  "$prep" "$work"
  if /usr/bin/time -l true >/dev/null 2>&1; then
    /usr/bin/time -l "$binary_abs" run "$repo/examples/m15-exit.codex" "$work/listing" \
      >/dev/null 2> "$out_dir/m15-$label-time-exit.txt" || true
  else
    /usr/bin/time -v "$binary_abs" run "$repo/examples/m15-exit.codex" "$work/listing" \
      >/dev/null 2> "$out_dir/m15-$label-time-exit.txt" || true
  fi
fi

echo "results: $out_dir/m15-$label-*.json — summarise with: python3 benches/pcts.py $out_dir/m15-$label-cli-*.json"
