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

Mode: **Principal Rust Architect / Principal AI Developer**. Scope: `crates/codex-mcp/**` (`exec.rs`, `server.rs`, `tools.rs`, `session.rs`, tests), `crates/codex-cli/tests/mcp_cli.rs`, this order file, `plans/NEXT-STEPS.md`. No `unsafe`, no literal secret-shaped strings, no `unwrap`/`expect` in library code. Decision recorded below: `exec.rs` runs `std::process::Command` directly over an argv vector (never a shell); jobs reads graph children of the `jobs` root; status keeps the T126 shape (graph epoch).

## RESULT

- **Exec grant and tool presence**: `exec` is present in `tools/list` only when the bridge is not `--read-only`, the identity has `write = true`, and the agent has a non-empty `exec.allow` (`tools_for` uses `write_ok && exec_granted`; spec §17.2 / this order: `write = false` removes both `mutate` and `exec`). A call with no grant, `write = false`, or `--read-only` is `E_GRANT_DENIED` (read-only says "read-only bridge"; otherwise the message names the binary and the grant file and the hint points at `<config_root>/agents/<id>.toml`). A binary not in `exec.allow` is `E_GRANT_DENIED` naming the binary and the grant file (`exec.allow in <path>`), with the hint `allowlist <binary> in <path>`. Unknown agents get the T128 unknown-agent denial with the file-to-create hint.
- **Absolute-path allowlist rule**: allowlist entries are compared as literal strings. A bare binary name (no `/`) must exactly match an `exec.allow` entry and is resolved on `PATH` (first executable regular file; missing → `E_NOT_FOUND` with a PATH hint). An absolute binary path is accepted only when an `exec.allow` entry is exactly that absolute path (entry itself absolute) and the file exists and is executable; otherwise `E_GRANT_DENIED`. Any relative binary containing `/`, and any binary containing a `..` path component, is refused with `E_GRANT_DENIED` (no path traversal; no `~` expansion in the binary argument). The local operator seam (`Server::call`) has no allowlist, but still refuses `..` and relative-separator paths; it accepts bare names on PATH and executable absolute paths.
- **Run semantics**: `std::process::Command::new(resolved_binary).args(argv)` — argv vector only, never a shell, no glob or `$()` expansion; environment is inherited, stdin is `Stdio::null()` unless `stdin_path` is given, stdout/stderr are piped and drained concurrently (so a large writer cannot deadlock), and the child is killed on timeout. `argv` defaults to `[]`; NUL bytes in `binary`/`argv` and non-string items are `E_VALIDATION`.
- **Caps and errors**: `timeout_ms` argument defaults to the grant's `timeout_ms` (grant default 10 000) and is `min(argument, grant.timeout_ms)`; `0` or non-integer is `E_VALIDATION`. On timeout the child is killed and the result is `E_TIMEOUT` (`isError: true`) with structured `{code:"E_TIMEOUT", message, hint, timed_out: true, status: null, stdout: <captured prefix>, stderr_tail, binary, argv, timeout_ms, duration_ms}`. Stdout is read up to the grant's `max_output` (parsed by `agents::parse_byte_size`: `8`, `8B`/`8 bytes`, `KB/K`, `MB/M`, `GB/G`; default `1MB` = 1 048 576 bytes) while draining the rest; more than the cap is `E_TOO_LARGE` with structured `{code:"E_TOO_LARGE", partial_bytes, limit_bytes, stdout: <prefix>, stderr_tail, binary, argv, status, duration_ms}`. `stderr_tail` keeps the **last 4 KiB (4096 bytes)** as lossy UTF-8 (`STDERR_TAIL_BYTES`).
- **Non-zero exit code**: the envelope uses the recorded custom code **`E_EXEC_FAILED`** (not added to `codex-proto` because scope is closed; it is a string in the MCP structured error, `isError: true`) with structured `{code:"E_EXEC_FAILED", message, status, stdout, stderr_tail, binary, argv, duration_ms, ttlMs: 0, cacheScope: "private"}`; a signal without an exit code uses status `null`. On success the structured content is exactly `{status: 0, stdout, stderr_tail, binary, argv, duration_ms, ttlMs: 0, cacheScope: "private"}` plus the text mirror (binary/argv, status, stdout, stderr_tail, timing). `binary` and `argv` in the result are the requested strings (not the resolved program path).
- **stdin_path**: `~/…` is expanded against the session home; the path must be absolute; containment uses the T128 symlink-safe `Identity::target_allowed` and an outside path is `E_GRANT_DENIED` naming the path and grant file; a contained missing file is `E_NOT_FOUND`; open errors other than missing are `E_UNAVAILABLE`; the file is passed as the child's stdin.
- **Jobs**: `jobs` routes through `call_jobs`; `op` defaults to `list`; `list` reads `graph.children(jobs)` and maps each child to `{name, schedule: null, last_run: null}` (`[]` when the domain has no provider, M4's normal state), returning `{jobs: [...]}` + text mirror; `op = "run"` is `E_UNSUPPORTED` with message `jobs run arrives in M6`; any other op is `E_VALIDATION`; `name` is validated as a string when present on list; annotations stay read-only from T126.
- **Status**: shape kept from T126 — `{epoch, uptime_s, index:{present, schema_version, built_at, lag_s}, semantic: null, model: null, queue_depth: 0, ttlMs: 5000, cacheScope: "private"}`. **`epoch` source**: the `codex-graph` graph epoch counter (`Graph::epoch()`), not a state-dir generation or wall clock (0 in a fresh bridge; graph writes bump it). `lag_s` is `max(0, now − built_at)` in seconds (`u64`), and `null` when the index meta is absent/invalid or `built_at` does not parse. The status tool description now says graph epoch and null semantic/model state.
- **Audit**: `exec` uses the T128 per-attempt line (`op = "exec"`, `path = binary`, `result = ok|error`, `code`, `duration_ms`), including grant denials, timeouts (`E_TIMEOUT`), cap failures (`E_TOO_LARGE`) and non-zero exits (`E_EXEC_FAILED`); `status` and `jobs` remain excluded. `codex audit --verify` passes in the new tests.
- **Tests**: new `crates/codex-mcp/tests/exec.rs` (6 tests: allowed `git --version` + audit, grants/tool absence/absolute/traversal/read-only, no-shell `echo` literal `; touch` without creating the file, `cat` stdin inside/missing/outside, timeout `sleep 5` at 50 ms + grant cap + `max_output = "8"` `E_TOO_LARGE` + non-zero `git rev-parse` `E_EXEC_FAILED`, jobs list/run/unknown + status final fields), plus one stdio `mcp_cli.rs` test for allowlisted `/bin/echo` with `codex audit --verify`. T128 auth test updated for `write = false` removing exec (per §17.2/T130); existing unsupported-tool tests now cover `jobs run`. Binaries used in tests (present on macOS and Linux): `git`, `echo`, `sleep`, `cat`; CLI stdio test uses absolute `/bin/echo`. `cargo fmt --all -- --check` clean, `cargo clippy --workspace --all-targets -- -D warnings` clean, `cargo test --workspace` **693 passed / 0 failed** (686 prior + 7 new; no prior test removed). No `unsafe`, no literal secret-shaped strings, no `unwrap`/`expect` in new library code. Docs `build.py`/`check.py` not rerun (no spec/record files edited; baseline records 813 / Q01 only).
- **Commit**: see the repository commit following this result (`feat(mcp): add exec, jobs list and final status (T130)`); push `origin main` remains blocked by the unattended remote-write guard and is reported to the user.
