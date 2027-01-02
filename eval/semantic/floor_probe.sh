#!/bin/sh
# ORD-215 (T219) — the engine-floor probe driver: one ORT session lever per process.
#
#   eval/semantic/floor_probe.sh [out.json]
#
# Runs crates/codex-index/examples/mem_probe.rs for each lever (own process → clean baseline)
# and writes the JSON array to benches/results/engine-floors.json (default). The floors are the
# post-drop RSS of the process; the warm RSS is the loaded session.
set -eu

REPO=$(cd "$(dirname "$0")/../.." && pwd)
cd "$REPO"

MODEL=${CODEX_SEMANTIC_MODEL:-/Volumes/ext/models/bge-small-en-v1.5/model.onnx}
OUT=${1:-benches/results/engine-floors.json}
BIN="$REPO/target/release/examples/mem_probe"
if [ ! -x "$BIN" ] || [ -n "$(find "$REPO/crates/codex-index/examples/mem_probe.rs" -newer "$BIN" 2>/dev/null | head -1)" ]; then
  cargo build --release -p codex-index --example mem_probe >/dev/null
fi

TMP=$(mktemp -d)
for lever in auto cpu cpu-noarena cpu-threads1 cpu-threads1-nospin cpu-noarena-threads1-nospin; do
  "$BIN" --lever "$lever" --model "$MODEL" --json "$TMP/$lever.json" >/dev/null
  printf '%-28s %s\n' "$lever" "$(jq -c '{loaded_mb: (.rss_mb.loaded|.*10|round/10), after_drop_mb: (.rss_mb.after_drop|.*10|round/10), retained_mb: (.retained_mb|.*10|round/10)}' "$TMP/$lever.json")"
done

jq -s --arg date "$(date -u +%Y-%m-%dT%H:%M:%SZ)" \
      --arg cpu "$(sysctl -n hw.model 2>/dev/null || echo unknown)" \
      --argjson mem "${HOST_MEMSIZE_BYTES:-$(sysctl -n hw.memsize 2>/dev/null || echo 0)}" \
      '{schema: "codex-engine-floors-v1", date: $date, engine: "ORT 2.0.0-rc.15 (bge-small-en-v1.5 onnx, CPU)", host: {cpu: $cpu, memsize_bytes: $mem}, levers: .}' \
      "$TMP"/*.json > "$OUT"
rm -rf "$TMP"
echo "wrote $OUT"
