#!/usr/bin/env bash
# Step K (2-R37): build the broad llama-cpp-2 feature variants and record build time / size.
# Run from the repo root, one variant at a time (NFR81).
#   eval/engine/knobs_build.sh <variant>
# variants: base | sampler | dynamic | openmp | openmp_root
set -uo pipefail
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
CR="$ROOT/probes/engine-matrix"
BIN="$ROOT/data/knobs/bin"
LOG="$ROOT/data/knobs/build-logs"
mkdir -p "$BIN" "$LOG"
variant="${1:-base}"

t0=$(date +%s)
case "$variant" in
  base)
    cd "$CR" && cargo build --release 2>&1 | tee "$LOG/base.log" | tail -3
    cp "$CR/target/release/engine-matrix" "$BIN/em-base"
    ;;
  sampler)
    cd "$CR" && cargo build --release --features llg,sampler 2>&1 | tee "$LOG/sampler.log" | tail -3
    cp "$CR/target/release/engine-matrix" "$BIN/em-sampler"
    ;;
  dynamic)
    cd "$CR" && CARGO_TARGET_DIR=target-dyn cargo build --release --features llg,dynamic-backends 2>&1 | tee "$LOG/dynamic.log" | tail -3
    cp "$CR/target-dyn/release/engine-matrix" "$BIN/em-dynamic"
    ;;
  openmp)
    cd "$CR" && CARGO_TARGET_DIR=target-omp cargo build --release --features llg,openmp 2>&1 | tee "$LOG/openmp.log" | tail -3
    cp "$CR/target-omp/release/engine-matrix" "$BIN/em-openmp" 2>/dev/null
    ;;
  openmp_root)
    cd "$CR" && CARGO_TARGET_DIR=target-omp CARGO_CFG_TARGET_OS=macos OpenMP_ROOT=/opt/homebrew/opt/libomp cargo build --release --features llg,openmp 2>&1 | tee "$LOG/openmp_root.log" | tail -3
    cp "$CR/target-omp/release/engine-matrix" "$BIN/em-openmp" 2>/dev/null
    ;;
esac
rc=${PIPESTATUS[0]:-$?}
t1=$(date +%s)
echo "variant=$variant rc=$rc build_seconds=$((t1 - t0))"
