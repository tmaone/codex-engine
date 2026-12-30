# M4 — Agent surface: results and research sign-off

**Milestone:** M4 (Annex D, Ring 1) · **Closed:** 2026-12-30 · **Sign-off:** researcher ·
**Orders:** ORD-126 … ORD-132 (T126–T132) · **Records folded:** D251–D257 · **Tests:** 701 green
(macOS host; CI ubuntu + macOS + docs) · **DoR:** `M4-DoR.md` · **Exit checklist:**
`tests/M4-EXIT.md` · **Harness:** `crates/codex-cli/tests/m4_exit.rs` · **Binary:** one (`codex`
with the `codex mcp` subcommand).

## 1. Verdict

M4 is met. `codex mcp` is a real MCP **2026-07-28** stdio bridge on `rmcp 3.17.1`: seven §17.2
tools with structured output and a text mirror; identity `(uid, token)` from
`~/.config/codex/agents/<id>.toml`, default deny; `mutate` writes through the M1/M1.5 gate with a
one-shot `confirm_token` and `E_NEEDS_CONFIRM`; `exec` is argv-only from the allowlist; every
attempt lands in a BLAKE3-chained `state/audit.jsonl` that `codex audit --verify` checks;
resources and `subscriptions/listen` (compare-on-poll 250 ms) carry change notifications. The
harness drives one `codex mcp` process end to end: `tools/list` → `resolve` a fish `EDITOR` →
`recall` the `PATH` card → `resources/read` → `mutate` dry-run then commit with the token (comments
intact, subscription fires) → a confirmer agent → an outside-grant refusal → `exec` allowed and
denied → `codex audit --verify` exit 0. With this, the **M0–M4 chain of Ring 1** is complete;
**M8.5 (contract/top-down resolution) is the remaining Ring 1 milestone** and v1.0 is not claimed.

## 2. Exit criteria (Annex D M4 / M4-DoR §4) → evidence

| # | criterion | evidence | state |
|---|---|---|---|
| 1 | a Hermes-Agent-style client resolves, recalls and mutates a fish path end-to-end, one call each (confirm-token round trip where required) | `crates/codex-cli/tests/m4_exit.rs::m4_exit_session_resolve_recall_mutate_denials_resources_and_audit`; `crates/codex-mcp/tests/{server,recall? ,mutate}.rs` | ✅ |
| 2 | a write outside the grant refused `E_GRANT_DENIED`, nothing changed | `m4_exit.rs` (confirmer/outside), `crates/codex-mcp/tests/auth.rs`, `mutate.rs` | ✅ |
| 3 | fmt/clippy/test green; docs check; `tests/M4-EXIT.md`; one binary; no `unsafe`; no literal secret shapes | 701 tests; `tests/M4-EXIT.md`; check.py only `Q01` | ✅ |

Requirements: **R19** (agent surface covers resolve/children/recall/mutate/exec with structured
output), **R21** (per-agent identity, grants, audit; one shared graph), **G2** (one deterministic
step instead of a search loop) — all closed in `tests/M4-EXIT.md` Table B.

## 3. Tasks → commits

| task | commit | what landed |
|---|---|---|
| T126 | `7e33b32` | `codex-mcp` crate + `codex mcp` stdio bridge (2026-07-28, rmcp 3.17.1): tool registry, `resolve`, `children` (per-dir cursor, `E_STALE_CURSOR`), `status`, `ttlMs`/`cacheScope`, pagination limits |
| T127 | `2d73b43` | `recall` over `codex-index` (cards, scope prefix filter, limit cap 50, semantic refused until M3, missing-index hint) |
| T128 | `87c7c44` | agent configs + token in `_meta` (`codex/agent_token`), constant-time match, default deny, roots containment, `--read-only`, audit JSONL chain, `codex audit`, `codex agents init|list` |
| T129 | `3180818` | `mutate` via `codex-write` gate: dry-run plan, `confirm_token` (state-backed, one-shot, ≤10 min), `E_NEEDS_CONFIRM`, `expect_hash`, rollback, one re-plan |
| T130 | `4a10375` | `exec` (allowlist, argv-only, `E_TIMEOUT`/`E_TOO_LARGE`/`E_EXEC_FAILED`), `jobs list` (empty), `jobs run` `E_UNSUPPORTED`, `status` final |
| T131 | `4e53f7a` | `resources/read` (`codex://node/<path>[@facet]`), `resources/list` + template, `subscriptions/listen` (compare-on-poll 250 ms, 30 s TTL, 16 handles), audited reads |
| T132 | `33eeacb` | `crates/codex-cli/tests/m4_exit.rs` (718 lines) + `tests/M4-EXIT.md` + README agent section |

## 4. Records folded (D251–D257)

Bridge/protocol/tool surface (D251) · identity & grants config (D252) · audit log chain and
`codex audit` (D253) · `mutate` + confirm token + `expect_hash` + rollback (D254) · `exec`/
`jobs`/`status` (D255) · resources + subscriptions poll (D256) · sign-off (D257).

## 5. Carried forward (OPEN-ITEMS)

- `jobs run` / scheduling — M6.
- Semantic recall (`mode: "semantic"` refused; `status.semantic = null`) — M3.
- Protocol elicitation form — the structured `E_NEEDS_CONFIRM` payload is the recorded form.
- Confirm-token files expire only (no sweeper) — fine for M4; a sweeper when the daemon exists
  (M7.0/M9.0).
- Flake watch: `codex-index` `planted_secret_is_not_searchable_or_stored` — two unexplained
  sightings, not reproduced in 20+ runs; capture the message if it recurs.
- Network peers as agents (`network = false` recorded, unused) — M9.0.
- `E_EXEC_FAILED` is an MCP-level string code, not in `codex-proto` §17.3 (scope was closed) —
  register it if M6/M9.0 needs it on the wire.

## 6. Next

M2.5 (layers, components, context, switches) ordered; then M7.0 (service attachment); M3 when the
GPU is free. M8.5 remains the last Ring 1 milestone.
