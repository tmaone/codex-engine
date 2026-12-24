#!/usr/bin/env bash
# Reproduce the Cell 1 (llama-cpp-2 + llguidance) engine-matrix probes.
# Run from the repo root. One heavy step at a time (NFR81).
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
SURF="$ROOT/docs/2-research/data/program-surface"
BIN="$ROOT/probes/engine-matrix/target/release/engine-matrix"

python3 "$ROOT/eval/engine/build_schemas.py"

cd "$ROOT/probes/engine-matrix"
cargo build --release                      # llguidance build
$BIN info - 2>/dev/null > "$SURF/ENGINE-info.json"
$BIN tokcheck - 2>/dev/null > "$SURF/ENGINE-tokcheck.json"
$BIN maskcheck - 2>/dev/null > "$SURF/ENGINE-maskcheck.json"
$BIN compile - "$SURF/ENGINE-schema-fixed.json" "$SURF/ENGINE-schema-cards50.json" \
    2>/dev/null > "$SURF/ENGINE-compile.json"
$BIN tax - "$SURF/EVAL150-texts-snapshot.jsonl" "$SURF/EVAL-schema-150.json" \
    "$SURF/EVAL-schema-150.gbnf" 2>/dev/null > "$SURF/ENGINE-tax.json"

# 40-doc quality parity: man-00..13, help-00..12, sub-00..12
IDS="$(for i in $(seq -w 0 13); do printf 'man-%s,' "$i"; done)$(for i in $(seq -w 0 12); do printf 'help-%s,' "$i"; done)$(for i in $(seq -w 0 12); do printf 'sub-%s,' "$i"; done | sed 's/,$//')"
: > "$SURF/ENGINE-eval-llg.jsonl"
: > "$SURF/ENGINE-eval-gbnf.jsonl"
$BIN eval - llg "$SURF/EVAL150-texts-snapshot.jsonl" "$SURF/EVAL-set-150.jsonl" \
    "$SURF/ENGINE-preamble-P2.txt" "$SURF/EVAL-schema-150.json" - \
    "$SURF/ENGINE-eval-llg.jsonl" 40 "$IDS"
$BIN eval - gbnf "$SURF/EVAL150-texts-snapshot.jsonl" "$SURF/EVAL-set-150.jsonl" \
    "$SURF/ENGINE-preamble-P2.txt" - "$SURF/EVAL-schema-150.gbnf" \
    "$SURF/ENGINE-eval-gbnf.jsonl" 40 "$IDS"
python3 "$ROOT/eval/engine/score_matrix.py" > "$SURF/ENGINE-eval-score.txt"
python3 "$ROOT/eval/engine/compare_runs.py" > "$SURF/ENGINE-eval-parity.txt"

# Baseline binary without llguidance, same crate, for the size/build delta
CARGO_TARGET_DIR=/tmp/engine-baseline-target cargo build --release --no-default-features
ls -l target/release/engine-matrix /tmp/engine-baseline-target/release/engine-matrix
