#!/bin/bash
# cli-deps guard — the CLI verb seam (ORD-200 / T204; 2-R101 §2–§4, §9.2).
# The front `codex` must not link the heavy engine crates: the verbs that need them live in
# `codex-daemon` (`codexd`) and the front execs `codexd <verb> <args…>`.
# Checked on the NORMAL dependency tree (`cargo tree -p codex-cli -e normal`), so dev-dependencies
# (the integration tests) are not part of the rule.
set -u
cd "$(dirname "$0")/../.." || exit 1

FORBIDDEN='iroh|libp2p|ort|tantivy|ratatui|codex-netnode|codex-models|codex-index|codex-tui|codex-mcp|codex-vfs|codex-jobs|codex-cron'

tree="$(cargo tree -p codex-cli -e normal --prefix none 2>/dev/null)"
lines="$(printf '%s\n' "$tree" | wc -l | tr -d ' ')"
hits="$(printf '%s\n' "$tree" | grep -E "^(${FORBIDDEN}) " | sort -u || true)"

if [ -n "$hits" ]; then
  echo "::error::codex-cli links a heavy engine crate (ORD-200 guard)"
  printf '%s\n' "$hits"
  for crate in $(printf '%s\n' "$hits" | awk '{print $1}' | sort -u); do
    echo "--- path to $crate:"
    cargo tree -p codex-cli -e normal -i "$crate" --depth 4 2>/dev/null | sed -n '1,10p' || true
  done
  exit 1
fi
echo "cli-deps guard: ok — codex-cli normal tree: $lines crates, none of $FORBIDDEN"
