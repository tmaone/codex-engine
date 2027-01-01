#!/usr/bin/env bash
# T218 extension — fetch the second-wave GGUF builds of the candidates recorded "not on host" in
# T216 into /Volumes/ext/models/embedder-eval (the models root; nothing to the repo, no HF cache).
# The HF token is read from ~/.hermes/.env at run time (never stored here).
set -u
DEST="/Volumes/ext/models/embedder-eval"
mkdir -p "$DEST"
TOKEN="$(sed -n 's/^HF_TOKEN=//p' "$HOME/.hermes/.env")"
fetch() {  # repo file dest-name
  local repo="$1" file="$2" name="$3"
  if [ -s "$DEST/$name" ]; then echo "skip $name (exists)"; return; fi
  echo "== $repo/$file -> $name"
  curl -sL --fail --max-time 1800 -H "Authorization: Bearer $TOKEN" \
    -o "$DEST/$name" "https://huggingface.co/$repo/resolve/main/$file" \
    && echo "ok $name $(stat -f%z "$DEST/$name")" || echo "FAIL $repo/$file"
}
fetch calculatortamer/harrier-oss-v1-0.6b-Q8_0-GGUF harrier-oss-v1-0.6b-q8_0.gguf harrier-oss-v1-0.6b-q8_0.gguf
fetch ggml-org/bge-m3-Q8_0-GGUF bge-m3-q8_0.gguf bge-m3-q8_0.gguf
fetch kmgk/multilingual-e5-large-Q8_0-GGUF e5-large-q8_0.gguf e5-large-q8_0.gguf
fetch MongoDB/voyage-4-nano-GGUF voyage-4-nano-Q8_0.gguf voyage-4-nano-Q8_0.gguf
fetch HIT-TMG/KaLM-embedding-multilingual-mini-instruct-v1.5-GGUF model.q8_0.gguf kalm-mini-q8_0.gguf
fetch nomic-ai/nomic-embed-text-v2-moe-GGUF nomic-embed-text-v2-moe.Q8_0.gguf nomic-v2-moe-q8_0.gguf
fetch second-state/gte-Qwen2-1.5B-instruct-GGUF gte-Qwen2-1.5B-instruct-Q8_0.gguf gte-Qwen2-1.5B-q8_0.gguf
fetch ChristianAzinn/mxbai-embed-large-v1-gguf mxbai-embed-large-v1.Q8_0.gguf mxbai-large-v1-q8_0.gguf
fetch mykor/granite-embedding-97m-multilingual-r2-GGUF granite-embedding-97M-multilingual-r2-Q8_0.gguf granite-r2-97m-q8_0.gguf
fetch embedme/snowflake-arctic-embed-l-v2.0-Q8_0.gguf snowflake-arctic-embed-l-v2.0-Q8_0.gguf arctic-l-v2.0-q8_0.gguf
fetch unsloth/Qwen3-Embedding-4B-GGUF Qwen3-Embedding-4B-Q8_0.gguf qwen3-emb-4b-q8_0.gguf
