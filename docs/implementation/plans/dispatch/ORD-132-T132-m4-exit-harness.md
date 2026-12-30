# ORD-132 — T132: the M4 end-to-end harness and `tests/M4-EXIT.md`

status: queued for the development session · milestone: M4 (closing task) · refs: M4-DoR D10, §4
(exit criteria), §3; spec §17.2, §19.2, §19.6, §24; Annex D M4 row; requirements R19, R21, G2
(§B.5, §3.u1); ORD-126…131

## Goal
The milestone closes on a scripted end-to-end MCP session that proves the Annex D M4 exit
criterion — a Hermes-Agent-style client resolves, recalls and mutates a fish PATH end-to-end,
with one call each — plus a refusal outside the grant, and `tests/M4-EXIT.md` mapping every
criterion and requirement to named tests. No new tool behaviour in this task.

## Scope (allowed paths)
`crates/codex-cli/tests/m4_exit.rs` (new; a scripted client over the real `codex mcp` stdio
process), `tests/M4-EXIT.md` (new), `README.md` (a short "agent surface" section: agent config,
`codex mcp`), `docs/implementation/plans/NEXT-STEPS.md` (one line), this order file. Nothing
under `codex-mcp/src` unless a test reveals a genuine bug — if it does, stop and record it in
`## RESULT` (do not silently widen the scope).

## What to build

- **`crates/codex-cli/tests/m4_exit.rs`** — temp `HOME`, `CODEX_CONFIG_HOME`, `CODEX_STATE_DIR`,
  `CODEX_CACHE_DIR`; a fixture `~/.config/fish/config.fish` (comments, `fish_add_path`,
  `set -gx EDITOR`, a `set -gx PATH` list) inside a root; an agent config `hermes.toml`
  (`roots = [<temp fish dir>]`, `write = true`, `exec = { allow = ["git"] }`, `confirm =
  "outside_roots"`) with its token file; a `codex index rebuild` first (the temp config is what
  the rebuild reads). Then spawn `codex mcp` and drive it over stdio as a client (JSON-RPC
  directly or rmcp's client — record):
  1. `tools/list` → the seven tools, annotations;
  2. `resolve` `config."<fish config>".EDITOR` with `_meta` token → value card;
  3. `recall` `path` (or `where does my PATH get set`) → cards naming the `PATH` cell (never a
     bare string);
  4. `mutate` `set` on the fish `PATH` cell (append a dir) — `dry_run: true` → plan; then with the
     `confirm_token` and a new request id → committed; `resolve` reads the new value; the file's
     comments are intact; `codex rollback` (CLI) restores the file byte-for-byte (or a second
     `mutate rollback` op restores the previous value — record which is asserted);
  5. `mutate` outside the root (e.g. `config."/etc/hosts"` or a second temp file outside roots) →
     `E_NEEDS_CONFIRM` without a token and `E_GRANT_DENIED` under `confirm = never` (re-run with a
     `confirm = never` config or assert the `E_GRANT_DENIED` path via an ungranted agent token) —
     at least one hard `E_GRANT_DENIED`; nothing changed;
  6. `exec` `git --version` → ok; `exec` a binary not in the allowlist → `E_GRANT_DENIED`;
  7. `resources/read` the EDITOR cell → JSON; a `subscriptions/listen` on the PATH cell receives
     `notifications/resources/updated` after the mutating commit;
  8. `codex audit --verify` exits 0 over the session's lines (the chain covers the calls).
- **`tests/M4-EXIT.md`**: header (milestone, orders ORD-126…132, tests count, host, the M4 row of
  Annex D quoted); **Table A — exit criteria**: (1) resolve/recall/mutate a fish path end-to-end
  with one call each → `m4_exit.rs` + the `mutate.rs`/`recall` tests; (2) a write outside the
  grant → `E_GRANT_DENIED` and nothing changed → `auth.rs`/`m4_exit.rs`; (3) fmt/clippy/test
  green, docs check, this file, one binary, no `unsafe`; **Table B — requirements**: R19 (agent
  surface covers resolve/children/recall/mutate/exec with structured output), R21 (per-agent
  identity, grants and audit; one shared graph), G2 (resolve, recall, mutate in one deterministic
  step instead of a search loop) — each with the test names; **smoke block**: create an agent
  (`codex agents init hermes`), edit the TOML, index, run `codex mcp` from a client with the token
  in `_meta`, `codex audit --verify` — expected shapes, temp-HOME note; **known limits** (honest):
  `jobs run` M6; semantic recall M3 (`semantic: null`); no network peers (M9.0); elicitation form
  vs structured `E_NEEDS_CONFIRM` payload as recorded in T129; the confirm token state files
  persist until expiry (cleanup by expiry only — record); watcher = compare-on-poll 250 ms (T131).

## Acceptance
`cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`
green (700 prior tests + the new harness); no `unsafe`; no literal secret-shaped strings (tokens
generated at run time); every evidence name in `tests/M4-EXIT.md` resolves (grep before commit);
`## ACK` / `## RESULT` (the test count, the client (raw JSON-RPC vs rmcp), the rollback assertion
chosen, any bug found); commit + push `main`.

Executor: the **development** session (sequential, `main`); persona per `AGENTS.md`.
Env: host macOS arm64, cargo 1.101; repo `main` at `4e53f7a` (T131) — 700 tests green;
`codex mcp` has all seven tools live (`jobs run` refuses), resources + subscriptions; CI runs ubuntu + macOS + docs.

## ACK

Mode: **Principal Rust Architect / Principal AI Developer**. Scope: `crates/codex-cli/tests/m4_exit.rs`, `tests/M4-EXIT.md`, `README.md` (agent-surface section), `plans/NEXT-STEPS.md`, this order file. No `codex-mcp/src` change. Client decision: raw JSON-RPC 2026-07-28 over the real `codex mcp` stdio process (not the rmcp client); tokens from runtime `agents init`; fixtures under a temp `HOME`/`CODEX_*` only.

## RESULT

- **Harness (`crates/codex-cli/tests/m4_exit.rs`)**: one scripted test
  `m4_exit_session_resolve_recall_mutate_denials_resources_and_audit` — temp `HOME`,
  `CODEX_CONFIG_HOME`, `CODEX_STATE_DIR`, `CODEX_CACHE_DIR`; fixture `config.fish` with comments,
  `fish_add_path ~/.local/bin`, `set -gx EDITOR vim`, `set -gx WORKER_PROCESSES 4`, `set -gx PATH
  /usr/local/bin /usr/bin /bin`; `hermes` agent config (`roots = [<temp fish dir>]`, `write = true`,
  `exec = { allow = ["git"], max_output = "1MB", timeout_ms = 10000 }`, `network = false`, `confirm
  = "outside_roots"`) plus a token group; `codex index rebuild --json` before spawning. It drives
  one `codex mcp` process over raw JSON-RPC stdio: (1) `tools/list` → the seven tools in order
  (`resolve, children, recall, mutate, exec, status, jobs`), each with `outputSchema` + annotations
  (read-only tools `readOnlyHint=true`, `idempotentHint=true`, `destructiveHint=false`; `mutate`
  destructive/not-idempotent/not-open-world; `exec` destructive/not-idempotent/`openWorldHint=true`);
  (2) `resolve` `config."<fish config>".EDITOR` with `_meta` `codex/agent_token` → value `["vim"]`,
  `facets.value`, `facets.meta.source`, `ttlMs: 1000`, `cacheScope: "private"`; (3) one `recall`
  `path` → §25.1 card objects naming `config."<fish config>".PATH` (never a bare string; text mirror
  carries `cell_path` and the cell path); (4) `resources/read` the `EDITOR` URI → `mimeType:
  "application/json"`, JSON body `{cell, value:["vim"], ttlMs:1000, cacheScope:"private"}`, result
  `ttlMs`/`cacheScope` too; (5) `mutate` `set` on the fish `PATH` cell appending `/opt/codex/bin`,
  `dry_run: true` → plan, `committed: false`, no file write; commit on a new id → `committed: true`,
  file comments + `fish_add_path` intact, `resolve` reads the new list; subscription on the `PATH`
  URI receives `notifications/resources/updated` after the commit; (6) a `confirmer` agent
  (`confirm = "always"`) exercises the **confirm-token one-shot round trip** on the same `PATH`
  cell: dry-run issues `confirm_token` (`expires_in_s: 600`, no write), a different id with the
  token commits, comments intact, resolve reads the new value; (7) `codex rollback <path cell>`
  CLI restores `config.fish` **byte-for-byte** after both the hermes commit and the confirm-token
  commit, and `resolve` reads the old value again; (8) outside roots: `hermes` without a token →
  `E_NEEDS_CONFIRM`, `strict` (`confirm = "never"`, valid token) → hard `E_GRANT_DENIED`, outside
  file bytes unchanged after both; (9) `exec git --version` → `status: 0`, stdout `git version …`,
  `ttlMs: 0`, `cacheScope: "private"`; `exec rm` → `E_GRANT_DENIED`; (10) process closes with exit
  0; `codex audit --verify` prints `ok`, and `state/audit.jsonl` carries `resolve`, `recall`,
  `mutate`, `exec`, `resources/read`, the `hermes` `ok` mutate, and the `strict` `E_GRANT_DENIED`.
- **Policy note (not a bug)**: under T129/§19.2, `confirm = "outside_roots"` allows an inside-root
  write without a confirm token; the order's `hermes` config is kept exactly as specified, so its
  `PATH` dry-run has no `confirm_token`. The confirm-token round trip is therefore asserted on the
  same `PATH` cell with the extra `confirmer` (`confirm = "always"`) agent, and the hard denial with
  `strict` (`confirm = "never"`); all three tokens are runtime-generated and share one graph/state.
- **`tests/M4-EXIT.md`**: header (M4, ORD-126…132, 701 tests, host macOS arm64 27.3.1 / rustc
  1.101.0, Annex D M4 row quoted verbatim); **Table A** criteria 1–3 with named tests/commands
  (`m4_exit.rs` test, `mutate.rs`, `server.rs` recall tests, `recall.rs`/`recall_cli.rs`, `auth.rs`,
  `resources.rs`, `mcp_cli.rs`, `exec.rs`, `audit_cli.rs`; docs/one-binary/no-unsafe evidence);
  **Table B** R19, R21, G2 each with test names; **smoke block** (`agents init hermes`, edit TOML,
  `index rebuild`, token in `_meta` `resources/read` over `codex mcp`, expected shapes, `audit
  --verify` → `ok`, temp-HOME-only note); **known limits** (`jobs run` M6, semantic recall M3 /
  `semantic: null`, no network peers M9.0, structured `E_NEEDS_CONFIRM` vs elicitation form as
  recorded in T129, confirm-token state files persist until expiry/cleanup by expiry only, watcher =
  compare-on-poll 250 ms T131, plus the T132 policy note). Every `.rs::test` evidence name and file
  path in the document resolves (grep checked before commit).
- **README**: added the short “Agent surface (M4)” section (agent init/list, TOML grant example,
  token in `_meta`, seven tools, resources/subscriptions, `--read-only`, audit/confirm tokens,
  link to `tests/M4-EXIT.md`). `NEXT-STEPS.md` T132 line added.
- **Verification**: `cargo fmt --all -- --check` exit 0; `cargo clippy --workspace --all-targets --
  -D warnings` exit 0; `cargo test --workspace` **701 passed / 0 failed** (700 prior + 1 new
  harness); `python3 tools/docs/build.py` → `records 813 sections 501 edition 1145303 chars` with
  generated views unchanged; `python3 tools/docs/check.py` exits 1 on the pre-existing `Q01`
  baseline (`records: 813`, `ids referenced without record: Q01`, `duplicate record ids: none`, no
  new IDs); one binary `codex` with `mcp` as a subcommand; no `unsafe`, no literal secret-shaped
  strings, no `codex-mcp/src` files changed, no bug found.
- **Commit**: `test(cli): add M4 exit harness and checklist (T132)`; push `origin main` remains
  blocked by the unattended remote-write guard and is reported to the user.
