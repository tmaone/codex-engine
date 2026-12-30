# ORD-130 — T130: the MCP `exec` tool (argv-only, allowlisted), `jobs list`, and the final `status` fields

status: queued for the development session · milestone: M4 · refs: M4-DoR D3/D8; spec §17.2 (`exec`:
`binary`, `argv? = []`, `stdin_path?`, `timeout_ms? = 10000`; destructiveHint true, openWorldHint
true; argv only, allowlisted binary, captured stdout as value; `jobs` `op ∈ {list, run}`), §19.2
(`exec = { allow, max_output, timeout_ms }`), §8.7 (argv-only, 8 MiB cap), §17.3; ORD-128
(grants evaluation), ORD-129 (mutate)

## Goal
The last two §17.2 tools become real: `exec` runs an allowlisted binary argv-only with the
grant's caps (never a shell), returning the captured stdout as a value; `jobs list` lists the
job nodes (`jobs run` stays `E_UNSUPPORTED` until M6); `status` is complete and honest.

## Scope (allowed paths)
`crates/codex-mcp/**` (`exec.rs`, `server.rs`, `tools.rs`, `session.rs`), `crates/codex-mcp/tests/**`,
`crates/codex-cli/tests/mcp_cli.rs`, this order file, one line in `plans/NEXT-STEPS.md`. No
`unsafe`; no `unwrap`/`expect` in library code.

## What to build

- **`exec` tool**: inputs `{binary: string (required), argv?: [string], stdin_path?: string,
  timeout_ms?: integer (default 10 000)}`.
  - **Grant**: `exec` must be enabled for the agent (the T128 evaluation: agent `exec.allow` is a
    list of binary names); a binary not in the allowlist → `E_GRANT_DENIED` naming the binary and
    the grant file; `exec` absent/`write = false`/`--read-only` → tool absent from `tools/list`
    (as T128) and a call → `E_GRANT_DENIED`. Binary resolved on `PATH`; no path traversal
    (`../`, absolute paths refused unless the allowlist entry is an absolute path — record).
  - **Run**: `std::process::Command` with an argv vector only — **never a shell**; no glob
    expansion; env inherited; `stdin` from `stdin_path` if given (the file must be inside the
    agent's `roots`, else `E_GRANT_DENIED`; missing → `E_NOT_FOUND`), else closed.
  - **Caps**: `timeout_ms` = min(argument, grant `timeout_ms`); on timeout kill the child and
    return an error `E_TIMEOUT` with structured `{timed_out: true, status: null, stdout: <partial>,
    stderr_tail}`; stdout capped at the grant `max_output` (parse "1MB"/bytes; default 1 MiB) →
    `E_TOO_LARGE` (structured with the partial size); non-zero exit → an error result
    (`E_EXEC_FAILED`? — pick a §17.3 code or record a new `E_*` in the envelope's `code` field
    with `status`, `stdout`, `stderr_tail` in structured content; spec §8.7 says `EvalValue::Error`
    with status + stderr tail — record the code used).
  - **Result**: `structuredContent = {status: n, stdout: <string, capped>, stderr_tail: <last 2 KiB|4 KiB>,
    binary, argv, duration_ms, ttlMs: 0, cacheScope: "private"}` + text mirror; annotations
    destructiveHint true, openWorldHint true (already declared — keep).
  - **Audit**: the T128 line (`op = "exec"`, `path = binary`, `result`, `code`, `duration_ms`).
- **`jobs` tool**: `op = "list"` → `{jobs: [...]}` — read the job nodes if present (e.g. cells
  under `jobs.*` via the graph; empty list when none — M4 has no scheduler, so normally `[]`),
  with `name`, `schedule` (null in M4), `last_run` (null); `op = "run"` → `E_UNSUPPORTED`
  ("jobs run arrives in M6"); unknown op → `E_VALIDATION`. readOnly for list.
- **`status`** final fields: `{epoch, uptime_s, index: {present, schema_version, built_at, lag_s},
  semantic: null, model: null, queue_depth: 0}` — keep T126's shape; confirm `epoch` is the
  graph/state epoch (record which) and `lag_s` is now − built_at (or "null when absent").
- **Tests**:
  - exec allowed binary (`git --version` or the host equivalent: choose a binary present on macOS
    and Linux — record; `sleep` for the timeout case) returns `{status: 0, stdout}`;
  - not allowlisted → `E_GRANT_DENIED`; `--read-only`/no exec grant → absent + refused;
  - **no shell**: an argv element containing `; touch <tmp>/pwned` is passed literally (assert the
    file does not exist and stdout shows the literal argument where the binary echoes it);
  - `stdin_path` inside roots ok, outside → `E_GRANT_DENIED`, missing → `E_NOT_FOUND`;
  - timeout (argument 50 ms on `sleep 5`) → `E_TIMEOUT` with `timed_out: true`, quick return;
  - `max_output` cap (grant 8 bytes on a binary that prints more) → `E_TOO_LARGE`;
  - non-zero exit → error result with status + stderr tail;
  - `jobs list` → `[]` (or the nodes present), `jobs run` → `E_UNSUPPORTED`;
  - `status` shape + audit lines for exec attempts; all in temp HOME/CODEX_STATE_DIR; a spawned
    stdio `codex mcp` round trip for one exec call.

## Acceptance
`cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`
green (686 prior tests unchanged); no `unsafe`; no literal secret-shaped strings; `## ACK` /
`## RESULT` (error code for non-zero exit, stderr tail size, absolute-path allowlist rule,
`epoch` source, binaries used in tests); commit + push `main`.

Executor: the **development** session (sequential, `main`); persona per `AGENTS.md`.
Env: host macOS arm64, cargo 1.101; repo `main` at `3180818` (T129) — 686 tests green;
`codex-mcp` has identity/grants/audit/recall/mutate; CI runs ubuntu + macOS + docs.

## ACK
