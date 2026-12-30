#!/usr/bin/env bash
# T124 recall evaluation runner: copy the fixture corpus into an isolated temp directory,
# plant the runtime-only secrets, build the release example, run the 250-query evaluation and
# the 300k synthetic fuzzy bench, and write benches/results/m2-recall-eval.json.
set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$HERE/../.." && pwd)"
if [[ -d /opt/homebrew/bin ]]; then
  export PATH="/opt/homebrew/bin:$PATH"
fi

QUERIES="${QUERIES:-$ROOT/eval/recall/queries.jsonl}"
JSON_OUT="${JSON_OUT:-$ROOT/benches/results/m2-recall-eval.json}"
TARGET_DIR="${CARGO_TARGET_DIR:-$ROOT/target}"

WORK="$(mktemp -d "${TMPDIR:-/tmp}/codex-recall-eval.XXXXXX")"
cleanup() {
  if [[ -x /usr/bin/trash ]]; then
    /usr/bin/trash "$WORK" >/dev/null 2>&1 || true
  fi
}
trap cleanup EXIT

cp -R "$ROOT/eval/recall/corpus" "$WORK/corpus"
mkdir -p "$(dirname "$JSON_OUT")"

cargo build --release --manifest-path "$ROOT/Cargo.toml" -p codex-index --example recall_eval

cd "$WORK"
"$TARGET_DIR/release/examples/recall_eval" \
  --corpus corpus \
  --queries "$QUERIES" \
  --plant-secrets \
  --json "$JSON_OUT"
