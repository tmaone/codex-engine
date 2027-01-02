#!/bin/sh
# T145 (ORD-179) — the semantic-tier measurement runner.
#
# Builds the cards-full lexical index and the dense sidecar (once per cache dir), scores
# BM25-only vs hybrid on the frozen subset (eval/semantic/subset.json), measures warm latency
# and cold load, and writes the raw report to benches/results/m3-semantic-eval.json.
#
#   eval/semantic/run.sh                 # the scored run (real bge-small-en-v1.5)
#   eval/semantic/run.sh --rebuild       # rebuild the index and the sidecar first
#   eval/semantic/run.sh --idle          # the idle-RSS run (observes the 300 s embedder unload)
#   eval/semantic/run.sh --tiny          # the hermetic hash embedder (smoke only, not a gate)
#
# Env: CODEX_M3_CACHE (cache dir, default $TMPDIR/codex-m3-eval), CODEX_SEMANTIC_RELEASE
# (the cards-full records path).
set -eu

REPO=$(cd "$(dirname "$0")/../.." && pwd)
cd "$REPO"

RELEASE=${CODEX_SEMANTIC_RELEASE:-data/lingual/releases/2026-12-26.3/records/card.description.jsonl}
CACHE=${CODEX_M3_CACHE:-${TMPDIR:-/tmp}/codex-m3-eval}
RESULT_DIR="$REPO/benches/results"
mkdir -p "$RESULT_DIR"

EMBEDDER=real
MODE=score
EXTRA=""
for arg in "$@"; do
  case "$arg" in
    --tiny) EMBEDDER=tiny ;;
    --idle) MODE=idle ;;
    --rebuild) EXTRA="$EXTRA --rebuild" ;;
    *) echo "run.sh: unknown argument $arg" >&2; exit 2 ;;
  esac
done

BIN="$REPO/target/release/examples/semantic_eval"
if [ ! -x "$BIN" ] || [ -n "$(find "$REPO/crates/codex-index/src" "$REPO/crates/codex-index/examples" \
      -name '*.rs' -newer "$BIN" 2>/dev/null | head -1)" ]; then
  cargo build --release -p codex-index --example semantic_eval
fi

if [ "$MODE" = idle ]; then
  OUT=${CODEX_M3_OUT:-"$RESULT_DIR/m3-semantic-idle-rss.json"}
  "$BIN" --release "$RELEASE" --subset eval/semantic/subset.json --cache-dir "$CACHE" \
    --embedder "$EMBEDDER" --idle --json "$OUT" $EXTRA >/dev/null
  echo "wrote $OUT"
else
  OUT=${CODEX_M3_OUT:-"$RESULT_DIR/m3-semantic-eval.json"}
  "$BIN" --release "$RELEASE" --subset eval/semantic/subset.json --cache-dir "$CACHE" \
    --embedder "$EMBEDDER" --limit 10 --json "$OUT" $EXTRA >/dev/null
  echo "wrote $OUT"
fi
