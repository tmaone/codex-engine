#!/bin/bash
# Surface guards — the same cargo-tree checks CI runs (ORD-196; 2-R101 9.3).
# codex-cli must not link the terminal UI or the workspace front;
# codex-workspace must not link an engine runtime crate.
set -u
cd "$(dirname "$0")/../.." || exit 1

fail=0
if cargo tree -p codex-cli -e normal --prefix none | grep -qE '^(ratatui|crossterm|codex-tui|codex-workspace) '; then
  echo "::error::codex-cli links the terminal UI or the workspace front (2-R101 9.3)"
  cargo tree -p codex-cli -e normal | grep -E '^(ratatui|crossterm|codex-tui|codex-workspace) ' || true
  fail=1
fi
if cargo tree -p codex-workspace -e normal --prefix none | grep -qE '^(codex-daemon|codex-netnode|codex-index|codex-cron|codex-vfs|codex-mcp|codex-jobs|iroh|libp2p|tantivy) '; then
  echo "::error::codex-workspace links an engine runtime crate (ORD-196 guard)"
  cargo tree -p codex-workspace -e normal | grep -E '^(codex-daemon|codex-netnode|codex-index|codex-cron|codex-vfs|codex-mcp|codex-jobs|iroh|libp2p|tantivy) ' || true
  fail=1
fi
if [ "$fail" -eq 0 ]; then echo "surface guard: ok"; fi
exit "$fail"
