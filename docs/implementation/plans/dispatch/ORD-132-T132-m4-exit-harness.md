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
`codex mcp` has all seven tools live (`jobs run` refuses), resources + subscriptions; CI runs
ubuntu + macOS + docs.

## ACK
