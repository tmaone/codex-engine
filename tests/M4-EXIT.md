# M4 Exit Checklist — Agent surface (MCP bridge)

**Milestone:** M4 · **Date:** 2026-12-30 · **Orders:** ORD-126 … ORD-132 (T126–T132; this closing
document is ORD-132/T132) · **Host:** macOS arm64, Apple M1, 8 CPUs, 16 GiB, macOS 27.3.1 (build
26C91), rustc 1.101.0.

**Tests:** **701 passed, 0 failed** (`cargo test --workspace`; 700 prior + 1 new end-to-end
harness). **Binary:** one binary, `codex` (`codex mcp` is a subcommand; no second binary).
**Harness:** [`crates/codex-cli/tests/m4_exit.rs`](../crates/codex-cli/tests/m4_exit.rs) — a
scripted **raw JSON-RPC 2026-07-28 client** over the real `codex mcp` stdio process, in a temporary
`HOME` / `CODEX_CONFIG_HOME` / `CODEX_STATE_DIR` / `CODEX_CACHE_DIR` with a fixture fish config.

**Annex D M4 row (quoted):**

> | M4 | Agent surface | `rmcp` stdio bridge, grants, audit, `dry_run`+confirm tokens, subscriptions, `status` | Hermes Agent can resolve, recall and mutate a fish path end-to-end with one call each; a write outside the grant is refused with `E_GRANT_DENIED` | 2 | R19, R21, G2 |

This file maps M4-DoR §4 (exit criteria 1–3) and the M4-closed requirements (R19, R21, G2) to
concrete tests, commands and files. No code or tool behaviour is changed by this checklist. Every
evidence name below resolves in the tree at this milestone (`grep` checked before commit).

## Table A — exit criteria (Annex D M4 / M4-DoR §4)

| # | Exit criterion | Evidence (tests / commands / files) |
|---|---|---|
| 1 | A Hermes-Agent-style client can `resolve`, `recall` and `mutate` a fish path end-to-end with one call each (the mutate with the confirm-token round trip when required). | **End-to-end harness:** `crates/codex-cli/tests/m4_exit.rs::m4_exit_session_resolve_recall_mutate_denials_resources_and_audit` — one `tools/list` → seven tools with annotations/schemas; `resolve` `config."<fish config>".EDITOR` with `_meta` `codex/agent_token` → value/facets/meta `["vim"]`; one `recall` `path` → §25.1 card objects naming the `PATH` cell (never a bare string, text mirror carries `cell_path` and the cell path); `mutate` `set` on the fish `PATH` list (append `/opt/codex/bin`) `dry_run: true` → plan, no file write; commit on a new JSON-RPC id → `committed: true`, comments and `fish_add_path` intact, `resolve` reads the new value; subscription on the `PATH` URI receives `notifications/resources/updated` after the commit; `codex rollback` CLI restores `config.fish` **byte-for-byte** after the commit; a `confirmer` agent (`confirm = "always"`) exercises the **confirm-token round trip** on the same `PATH` cell (`dry_run` issues the one-shot token, a different id commits it, comments intact, CLI rollback byte-for-byte again). Inside `hermes`'s roots under `confirm = "outside_roots"`, the T129/§19.2 policy correctly needs no token; both flows are asserted. **Unit/integration coverage:** `crates/codex-mcp/tests/mutate.rs::set_append_remove_and_rollback_pass_the_write_gate`, `dry_run_shows_plan_and_writes_nothing`, `confirm_required_write_needs_confirm_and_one_shot_token`; `crates/codex-mcp/tests/server.rs::resolve_known_fish_cell_returns_value_facets_and_mirror`, `recall_returns_cards_route_total_index_and_text_mirror`; `crates/codex-index/tests/recall.rs::literal_path_returns_one_exact_card_without_search`, `two_runs_produce_identical_order`; `crates/codex-cli/tests/mcp_cli.rs::tools_list_round_trips_over_stdio_and_exits_zero_on_eof`, `stdio_resolve_returns_structured_content_and_text_mirror`, `stdio_recall_round_trip_uses_temp_cache_dir`, `stdio_mutate_dry_run_token_commit_and_audit_verify`. |
| 2 | A write outside the grant is refused with `E_GRANT_DENIED` and changed nothing. | **Harness:** `crates/codex-cli/tests/m4_exit.rs::m4_exit_session_resolve_recall_mutate_denials_resources_and_audit` — `hermes` (`confirm = "outside_roots"`) mutating a temporary `outside.fish` cell without a token → structured `E_NEEDS_CONFIRM`; `strict` (`confirm = "never"`, valid token, `write = true`) on the same outside cell → structured **`E_GRANT_DENIED`**; the outside file's bytes are unchanged after both refusals; the `strict` denial is in the audit chain with `code = "E_GRANT_DENIED"`. **Grant/refusal coverage:** `crates/codex-mcp/tests/auth.rs::unknown_agent_is_denied_with_the_file_hint`, `token_binds_agent_and_reads_are_root_contained`, `write_false_hides_mutate_and_read_only_hides_mutate_and_exec`; `crates/codex-mcp/tests/mutate.rs::expired_token_and_expect_hash_and_policies`; `crates/codex-mcp/tests/resources.rs::resource_read_enforces_grant_and_uri_errors`. |
| 3 | `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` green; docs check; `tests/M4-EXIT.md`; one binary (`codex mcp`, no new binary); no `unsafe`; no literal secret-shaped strings. | **Commands at this milestone:** `cargo fmt --all -- --check` → exit 0; `cargo clippy --workspace --all-targets -- -D warnings` → exit 0; `cargo test --workspace` → **701 passed, 0 failed**; `python3 tools/docs/build.py` → `records 813 sections 501 edition …`, generated views unchanged (`git status` clean of `spec/edition.md`, `spec/sections/00-contents.md`, `index/`); `python3 tools/docs/check.py` → `records: 813`, `ids referenced without record: Q01`, `duplicate record ids: none` (the pre-existing `Q01` baseline exits 1; no new undefined/duplicate IDs); one binary — `crates/codex-cli` is the only binary target and `mcp` is a `Cli` subcommand (`codex mcp`), no new `[[bin]]`; workspace lints deny `unsafe_code` and no new `unsafe` was added; tokens are generated at run time by `codex agents init` (no literal secret-shaped strings in tests or library). **This file:** `tests/M4-EXIT.md` maps criteria 1–2 and R19/R21/G2 above/below. |

## Table B — requirements (M4-closed)

| Requirement | What M4 provides | Evidence |
|---|---|---|
| **R19 — agent surface** (§17.2; §B.5) | The agent surface covers `resolve`, `children`, `recall`, `mutate`, `exec` (§17.2) with structured output: seven MCP tools with `outputSchema` + `structuredContent` + text mirror, annotations (`readOnlyHint`/`destructiveHint`/`idempotentHint`/`openWorldHint`), error envelope `{code, message, hint?}` carrying §17.3 codes. | `crates/codex-cli/tests/m4_exit.rs::m4_exit_session_resolve_recall_mutate_denials_resources_and_audit` (tools/list seven tools + annotations, resolve, recall, mutate, exec `git --version`, exec denied, resources/read); `crates/codex-mcp/tests/server.rs::tools_list_has_seven_tools_with_annotations_and_schemas`, `resolve_known_fish_cell_returns_value_facets_and_mirror`, `children_paginate_over_a_fixture_dir_and_filter_kinds`, `recall_returns_cards_route_total_index_and_text_mirror`, `unimplemented_tools_return_unsupported_with_wording`; `crates/codex-mcp/tests/mutate.rs::set_append_remove_and_rollback_pass_the_write_gate`; `crates/codex-mcp/tests/exec.rs::exec_allowed_binary_returns_stdout_status_and_audit`, `exec_grants_tool_absence_and_path_rules`; `crates/codex-cli/tests/mcp_cli.rs::stdio_exec_runs_allowlisted_absolute_binary_and_audits`. |
| **R21 — per-agent identity, grants and audit; one shared graph** (§19.2, §19.6) | Identity is `(uid, token)` from `~/.config/codex/agents/<id>.toml`; token only in `_meta` `codex/agent_token`, never `clientInfo.name`; default deny for unknown agents; roots read/write grants, `write = false` / `--read-only` removes `mutate`+`exec`; confirm policies `never|outside_roots|always`; every graph/fs call appends one hash-chained `state/audit.jsonl` record (rotate 16 MB × 5); `codex audit --verify` validates the chain; several agent configs (`hermes`, `strict`, `confirmer`) share one graph/state in the harness. | `crates/codex-mcp/tests/auth.rs::unknown_agent_is_denied_with_the_file_hint`, `token_binds_agent_and_reads_are_root_contained`, `fn_path_is_readable_without_roots_or_token`, `write_false_hides_mutate_and_read_only_hides_mutate_and_exec`, `audit_writes_chained_records_and_verify_detects_tamper`, `audit_rotation_at_limit_keeps_files_and_starts_new_chain`, `identities_carry_grant_helpers`; `crates/codex-cli/tests/m4_exit.rs::m4_exit_session_resolve_recall_mutate_denials_resources_and_audit` (three agent tokens, one bridge process, audit ops `resolve`/`recall`/`mutate`/`exec`/`resources/read`, `hermes` commit `ok`, `strict` denial `E_GRANT_DENIED`, `codex audit --verify` → `ok`); `crates/codex-cli/tests/audit_cli.rs`; `crates/codex-mcp/src/agents.rs`, `audit.rs`. |
| **G2 — one deterministic step instead of a search loop** (§3.u1) | "For a stated intent, one `recall` produces cards that name the cell, and one `mutate` succeeds or fails with a reason — no follow-up discovery calls." The harness's single recall `path` returns card objects with `cell_path` (`config."<fish config>".PATH`) and one mutate either commits (hermes, confirmer with token) or fails with a structured reason (`E_NEEDS_CONFIRM`/`E_GRANT_DENIED`); `recall` never returns a bare string. | `crates/codex-cli/tests/m4_exit.rs::m4_exit_session_resolve_recall_mutate_denials_resources_and_audit`; `crates/codex-mcp/tests/server.rs::recall_returns_cards_route_total_index_and_text_mirror`, `recall_limit_is_clamped_and_validates_intent_mode_and_limit_zero`, `recall_scope_filters_boundary_aware_and_empty_is_not_error`, `recall_mode_lexical_excludes_fuzzy_only_typo_hit`; `crates/codex-mcp/tests/mutate.rs::dry_run_shows_plan_and_writes_nothing`, `confirm_required_write_needs_confirm_and_one_shot_token`, `expired_token_and_expect_hash_and_policies`; `crates/codex-index/tests/recall.rs::literal_path_returns_one_exact_card_without_search`, `natural_language_routes_to_lexical_and_answers_path`, `two_runs_produce_identical_order`; `crates/codex-cli/tests/recall_cli.rs::recall_json_and_table_surfaces_work_after_rebuild`. |

## Smoke block (human-runnable, temp HOME only)

Never point this at the real config. Build once and use a temp `HOME`, `CODEX_CONFIG_HOME`,
`CODEX_STATE_DIR` and `CODEX_CACHE_DIR` (the same isolation the harness uses):

```bash
cargo build --release -p codex-cli
WORK="$(mktemp -d)"
export HOME="$WORK/home" CODEX_CONFIG_HOME="$WORK/codex-config" \
       CODEX_STATE_DIR="$WORK/state" CODEX_CACHE_DIR="$WORK/cache"
mkdir -p "$HOME/.config/fish" "$CODEX_CONFIG_HOME/agents" "$CODEX_STATE_DIR" "$CODEX_CACHE_DIR"
printf '# temp fish fixture\nfish_add_path ~/.local/bin\nset -gx EDITOR vim\nset -gx PATH /usr/local/bin /usr/bin /bin\n' \
  > "$HOME/.config/fish/config.fish"

./target/release/codex agents init hermes
# edit $CODEX_CONFIG_HOME/agents/hermes.toml:
#   roots = ["$HOME/.config/fish"]
#   write = true
#   exec = { allow = ["git"], max_output = "1MB", timeout_ms = 10000 }
#   confirm = "outside_roots"
./target/release/codex index rebuild --json
TOKEN="$(cat "$CODEX_CONFIG_HOME/agents/hermes.token")"

# one resources/read round trip as a client; replace the path with an existing cell
printf '%s\n' '{"jsonrpc":"2.0","id":1,"method":"resources/read","params":{"uri":"codex://node/config.%22'"$HOME"'/.config/fish/config.fish%22.EDITOR","_meta":{"io.modelcontextprotocol/protocolVersion":"2026-07-28","io.modelcontextprotocol/clientCapabilities":{},"codex/agent_token":"'"$TOKEN"'"}}}' \
  | ./target/release/codex mcp
# expected shape: {"jsonrpc":"2.0","id":1,"result":{"ttlMs":1000,"cacheScope":"private",
#   "contents":[{"uri":"codex://node/…","mimeType":"application/json",
#   "text":"{\"cell\":\"config.…\\.EDITOR\",\"value\":[\"vim\"],\"facets\":{\"value\":[\"vim\"]},…,\"ttlMs\":1000,\"cacheScope\":\"private\"}"}]}}
# tools/list on the same process returns the seven tools (resolve, children, recall, mutate, exec,
# status, jobs) each with outputSchema + annotations; tools/call mutate with dry_run:true returns
# structuredContent {dry_run:true, committed:false, plan:[…], ttlMs:0, cacheScope:"private"} and
# writes nothing; a commit returns committed:true and a new_hash.

./target/release/codex audit --verify
# expected shape: `ok`
```

The executable version of this smoke block is `crates/codex-cli/tests/m4_exit.rs`; it uses a
temp `HOME`/`CODEX_*` only and never reads the real config. Its client is raw JSON-RPC over stdio
(`tools/list`, `tools/call`, `resources/read`, `subscriptions/listen`), not the rmcp client.

## Known limits (honest)

- **`jobs run` is M6.** `jobs list` returns graph children of the `jobs` root (normally `[]`);
  `jobs run` returns `E_UNSUPPORTED` with `jobs run arrives in M6` (ORD-130).
- **Semantic recall is M3.** `status.semantic` is `null`; `recall mode = "semantic"` returns
  `E_VALIDATION` until M3. Lexical + fuzzy recall are live (M2).
- **No network peers (M9.0).** The agent config carries `network = false`; no network/peer agent
  path is implemented in M4 (`§37.4` network peers are M9.0).
- **Elicitation form vs structured payload.** The 2026-07-28 spec describes an `input_required`
  elicitation form; the stateless rmcp bridge in M4 returns the recorded structured
  `E_NEEDS_CONFIRM` payload (plus `dry_run` → `confirm_token` retry), as recorded in T129/ORD-129.
- **Confirm-token state files persist until expiry.** Tokens live under
  `<state>/confirm/<hex>.json` (0600) and are consumed by rename to `.used`; they are cleaned up
  by expiry only (no sweeper in M4), so a temp state directory may retain used/expired token files
  until its tempdir is removed. `expires_in_s = 600` (10 min cap).
- **Watcher = compare-on-poll 250 ms (T131).** No `notify` watcher dependency is linked;
  `subscriptions/listen` compares canonical node hashes every 250 ms (default; `ttlMs` 30 s, 16
  active handles per client), emitting only on a changed hash. A `mutate` commit is observed by the
  next poll, not by an immediate hook.
- **T132 harness policy note.** `hermes.toml` is configured exactly as ordered (`confirm =
  "outside_roots"`), so its inside-root `PATH` mutation commits without a `confirm_token` per
  T129/§19.2. The confirm-token one-shot round trip is exercised on the same `PATH` cell by a
  second agent (`confirmer`, `confirm = "always"`), and a third (`strict`, `confirm = "never"`)
  provides the hard `E_GRANT_DENIED`; both commits are rolled back byte-for-byte by `codex
  rollback`. No bug was found; no `codex-mcp/src` file was changed.
