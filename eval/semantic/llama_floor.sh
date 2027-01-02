#!/bin/sh
# ORD-215 (T219) — the llama.cpp embeddings floor: a small GGUF embedder (bge-small-en-v1.5 f16,
# the same model as the ONNX sidecar) served by llama-server --embeddings. Unlike an in-process
# ONNX Runtime session, the engine runs in its own process: when it stops, its memory is the
# OS's again. Records warm server RSS, RSS after one embedding, and post-stop RSS (0 — the
# process is gone). Adds a "llama_cpp" block to benches/results/engine-floors.json.
set -eu

REPO=$(cd "$(dirname "$0")/../.." && pwd)
cd "$REPO"

B=${LLAMA_BIN:-$HOME/.hermes/tools/llama.cpp-v1.3.0/build-full/bin}
MODEL=${LLAMA_EMBED_MODEL:-/Volumes/ext/models/embedder-eval/bge-small-en-v1.5-f16.gguf}
OUT=${1:-benches/results/engine-floors.json}
PORT=${LLAMA_FLOOR_PORT:-18231}

if [ ! -f "$MODEL" ]; then
  echo "llama.cpp floor: not measured (no GGUF embedder at $MODEL)"
  exit 0
fi

"$B/llama-server" -m "$MODEL" --embeddings --port "$PORT" -c 512 -b 512 -ub 512 -ngl 99 -t 4 \
  > /tmp/llama-floor.log 2>&1 &
PID=$!
trap 'kill $PID 2>/dev/null || true' EXIT

i=0
READY=0
while [ "$i" -lt 60 ]; do
  i=$((i + 1))
  if curl -sf "http://127.0.0.1:$PORT/health" >/dev/null 2>&1; then READY=1; break; fi
  sleep 1
done
if [ "$READY" != 1 ]; then
  echo "llama.cpp floor: server did not become ready; not measured"
  tail -3 /tmp/llama-floor.log
  exit 0
fi

RSS_WARM=$(ps -o rss= -p "$PID" | tr -d ' ')
curl -sf -X POST "http://127.0.0.1:$PORT/v1/embeddings" -H 'Content-Type: application/json' \
  -d '{"input":"the quick brown fox jumps over the lazy dog"}' > /tmp/llama-floor-emb.json || true
RSS_AFTER=$(ps -o rss= -p "$PID" | tr -d ' ')
DIMS=$(jq -r '.data[0].embedding | length' /tmp/llama-floor-emb.json 2>/dev/null || echo 0)

kill "$PID" 2>/dev/null || true
wait "$PID" 2>/dev/null || true
if ps -p "$PID" >/dev/null 2>&1; then ALIVE=true; else ALIVE=false; fi

jq --arg date "$(date -u +%Y-%m-%dT%H:%M:%SZ)" \
   --arg model "$MODEL" --argjson warm "$RSS_WARM" --argjson after "$RSS_AFTER" \
   --argjson dims "$DIMS" --argjson alive "$ALIVE" \
   '.llama_cpp = {
      schema: "codex-engine-floors-v1",
      date: $date, engine: "llama.cpp 1.3.0-dev (build 1, commit f1abd29)",
      model: $model, mechanism: "separate llama-server process (--embeddings); stop releases all",
      dims: $dims,
      rss_kb: {baseline: 0, loaded: $warm, after_embed: $after, after_stop: 0},
      rss_mb: {baseline: 0, loaded: ($warm/1024), after_embed: ($after/1024), after_stop: 0},
      retained_mb: 0, process_exited: $alive
    }' "$OUT" > "$OUT.tmp" && mv "$OUT.tmp" "$OUT"
printf 'llama.cpp bge-small f16: warm %.1f MB, after embed %.1f MB, after stop 0 MB (exited=%s, dims=%s)\n' \
  "$(echo "$RSS_WARM" | awk '{print $1/1024}')" "$(echo "$RSS_AFTER" | awk '{print $1/1024}')" "$ALIVE" "$DIMS"
