---
id: "D253"
type: "dec"
title: "M4 audit: state/audit.jsonl (0700/0600), one line per attempt for resolve/children/recall/mutate/exec/resources/read, fields incl. prev_hash = BLAKE3 of canonical JSON without prev_hash, rotation 16 MB keep 5; codex audit [--since --path --json --verify]"
status: "agreed"
defined_in: "§19.6"
reason: "M4-RESULTS.md (ORD-128, ORD-131)"
refs: ["19.6", "25.1"]
---

Append-only `<state>/audit.jsonl` through `codex-write`'s state dir (`CODEX_STATE_DIR` in tests; 0700 dir, 0600 file). One line per call attempt, allowed or refused, for `resolve`, `children`, `recall`, `mutate`, `exec`, `resources/read` (`status` excluded — recorded): `{ts (RFC 3339 UTC), agent (id or "unknown"), op, path, base_hash, new_hash, result (ok|dry_run|error), code, duration_ms, warnings, prev_hash}`. `prev_hash` = BLAKE3-256 hex of `canonical_json(record without prev_hash)` (recursively sorted keys, compact JSON, floats formatted canonically; `null` on the first line of a file); `--verify` recomputes the chain line by line and exits 1 naming the first broken line, else 0. Rotation at 16 MB, five kept (`audit.jsonl.1…5`). `codex audit [--since <dur|RFC3339>] [--path <prefix>] [--json] [--verify]`: table by default, `--json` = JSONL of raw selected lines, `--path` filters the recorded path prefix; a missing file is empty output, exit 0.