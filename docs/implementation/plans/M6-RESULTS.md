# M6 — Routines and polish: sign-off (2026-12-30)

**Status:** closed · **Order:** ORD-148 (T153) · **Tests:** 889 passing · **Exit:** `tests/M6-EXIT.md`
**Benches:** `benches/M6.md` · **Decisions:** D287, D288

## What landed

| Piece | Where | Note |
|---|---|---|
| Jobs as nodes | `crates/codex-jobs` | `jobs.<name>` domain mounted; `@last_run @next_run @status @last_result @schedule` facets; `jobs.d/*.toml` drop-ins |
| Cron | `crates/codex-cron` | 5-field + macros + intervals; runs inside `codex daemon run`; `codex cron list/next/run` |
| Audit | `codex job run` / scheduler hook | `job.run` records in `<state>/audit.jsonl` (hash chain) |
| Seed build | `codex seed check|build --check|install` | `@daily` `seed-build` job; both seed `--check`s reproduce |
| `codex-elevated` | `crates/codex-elevated` | allowlist in `elevated.toml`; `list/check/exec/allow/deny/config` |
| Env hygiene | `codex_proto::is_runtime_env_key` | macOS `__CF*` runtime vars excluded from `env.*`; pkg default tests platform-aware |

## Annex D criteria (Table A)

1. a job fires, updates `@last_run`, and its result is in the audit log — **PASS**
2. seed builds reproducibly in CI — **PASS** (`codex seed check` ok)
3. fmt/clippy/tests green + `tests/M6-EXIT.md` — **PASS** (889)

## Carried forward

- Reranker behind a flag → M3/M3.5 (semantic tier, GPU lease).
- R29 (ephemeral `nix run` offer when a routine is missing) → M6.5/M6.7.
- R23 verb-sequence job body → the language work (body is a command string for now).
- `codex-elevated` setuid/sudoers installation is documented, not automated.

## Next

M8.5 — ORD-151 (T155): contract envelope/nodes/result chain, arbitration with leases, slot
resolver, `net.*` cells; TUI ghost/popup deferred per D281.
