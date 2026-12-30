# ORD-148 — CI red: fix the two platform-dependent test failures (recall grant filter before the limit; span assertions that pass by substring accident) and make CI surface every failure

status: queued — **runs immediately after ORD-142 (T147) and before ORD-143 (T148)** per the
owner's instruction ("some tests are failing in the ci … order developer a fix after his order
and before the next") · milestone: remediation (counts to the test baseline of M8.0) · refs:
CI runs 52784978455 (schedule push) and 52773738708 (M3-DoR push): both fail the same two tests
on the two OSes; §30 / M4 T128 agent grants (default deny, in-root reads), M4 `recall` tool,
§17.1 (error text `E_CODE: message` + `  at line:col`); T116 `run_set_cli.rs`; §18 nothing.
Repo at `1f146e2` + the T147 commits (this order must not revert any of T147).

## What CI says (verified from the logs, 2026-12-30)

1. **`rust · macos-latest`, `crates/codex-cli/tests/m4_exit.rs:312`** —
   `m4_exit_session_resolve_recall_mutate_denials_resources_and_audit` FAILED:
   `tools/call recall {"intent":"path","limit":8}` as agent `hermes` (roots =
   `<tmp>/home/.config/fish`) → `E_GRANT_DENIED: agent hermes: no recall result for path is
   inside the agent roots`. `grep` shows: the ubuntu job's `m4_exit` passed (9 tests), so this
   is host-dependent, not OS logic.
2. **`rust · ubuntu-24.04`, `crates/codex-cli/tests/run_set_cli.rs:195`** —
   `refusals_and_failing_values_stop_the_script_with_span` FAILED: the error is
   `E_NOT_FOUND: unbound identifier \`missing_name\`\n  at 1:62`; line 195 asserts
   `error.contains("at 1:1")`. Locally the same test passes because the fixture path is longer
   and the column is `1:105` — **"at 1:1" is a substring of "at 1:105"** (verified: the dev
   binary prints `at 1:105` for the same script with this host's temp path). The assertion is an
   accidental pass, not a check.
3. **Fail-fast hides the rest.** `cargo test --workspace` stops a job at the first failing test
   target, so ubuntu stopped at `run_set_cli` and macOS stopped at `m4_exit` — unknown whether
   other targets would fail (the 9-test `m4_exit` on ubuntu passed; the other macOS targets
   after `m4_exit` never ran).

## Root causes and the fixes (class, not just instance)

- **A — recall applies the scope and the agent grant after the limit cut (implementation bug,
  security semantics).** `Server::call_recall` calls `index_recall(..., limit)` and only then
  retains cards by `scope` and by the identity's roots: an agent's `limit` is spent on cards it
  may never see, so what it gets depends on what else is on the host (the GA macOS runner's
  candidate mix differs from the dev Mac → the fixture's in-root PATH card falls out of the
  top 8 → denial; locally it ranks 2 and passes). Fix: **scope and the allowed-predicate are
  applied inside the recall candidate set before the limit cut** (e.g. `RecallOptions { scope?,
  allowed: Option<&dyn Fn(&str) -> bool>, .. }`, or an over-fetch loop: request, filter, repeat
  while allowed < limit and candidates remain, capped). The agent gets up to `limit` cards that
  are inside its roots; `E_GRANT_DENIED … no recall result for \`intent\` is inside the agent
  roots` is returned **only when the index has no allowed match at all** (not merely none in
  the first `limit`). Operator identity unchanged. Ranking/tie-break stays deterministic
  (`compare_candidates`). `m4_exit`'s recall call may additionally pass the agent's `scope`
  (the tool supports it) so the test is host-independent either way; the regression test forces
  the starvation case with a fixture (N ≥ limit cards outside roots ranking above an in-root
  match).
  **Regression test** (in `codex-mcp` tests or `m4_exit`): a fixture whose index has ≥ `limit`
  cards outside the roots ranking above an in-root match → recall returns the in-root match;
  a roots scope with zero matches anywhere → still the denial. Confirm `m4_exit` still passes.
- **B — the span assertions pass by substring accident.** Fix `run_set_cli.rs:195` to compute
  the exact expected column from the source:
  `let col = failing_value.find("missing_name").unwrap() + 1;` and assert the error contains
  `format!("  at 1:{col}")` (the two-space indent of the span line), not `"at 1:1"`. Audit
  every `contains("at 1:1")` in the CLI tests (4 sites: `run_cli.rs:186`, `run_set_cli.rs:178`,
  `:184`, `:195`): the statement-level ones (`1:1`) must assert the exact span line (e.g.
  `lines().any(|l| l == "  at 1:1")`), never a substring that `1:10`–`1:19` / `1:100` also
  satisfy. **Do not change the error spans**: the identifier span (`at 1:<col of the
  identifier>`) is the correct behaviour for a failing value expression; the test was wrong.
- **C — CI must show every failure in one run.** `.github/workflows/ci.yml`: `cargo test
  --workspace --no-fail-fast` (both OSes) so a red run lists all failing targets. Keep the
  matrix otherwise unchanged.

## Scope (allowed paths)
`crates/codex-mcp/src/{server.rs, tools.rs?}` and `crates/codex-index/src/recall.rs` (the
allowed-predicate / over-fetch), `crates/codex-mcp/tests/*` (regression), `crates/codex-cli/
tests/{run_set_cli.rs, run_cli.rs, m4_exit.rs}` (assertions; a scope-check line if needed),
`.github/workflows/ci.yml` (one flag), this order file, `plans/NEXT-STEPS.md` (one line).
No `unsafe`; no `unwrap`/`expect` in library code; no change to T147's files; do not weaken a
test to make it pass (the grant semantics get stricter, the tests get exact).

## Acceptance
`cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace
--no-fail-fast` green locally (all prior tests intact; the new regression test counts); the
pushed commit's CI run on `main` is **green on ubuntu-24.04, macos-latest and docs** — paste
the run id/URL into `## RESULT` and wait for it before declaring done (if the run is still
queued, `## RESULT` records the run id and the verification step re-checks it); `## ACK` /
`## RESULT` (the implementation approach chosen, the sites fixed, the CI run).

Executor: the **development** session (sequential, `main`); persona per `AGENTS.md`.
Env: host macOS arm64 (reproduces the substring accident: `target/debug/codex run` with a
temp-HOME fixture prints `  at 1:<col>` where col = 105 here), cargo 1.101; CI runs ubuntu +
macOS + docs.

## ACK

Accepted at `01592c4` (T147 `a4b3d05` is on top; no T147 files touched). Scope held to
`crates/codex-index/src/{recall.rs,fuzzy.rs,lib.rs}`, `crates/codex-mcp/src/server.rs`,
`crates/codex-mcp/tests/recall_grant.rs`, `crates/codex-cli/tests/{run_set_cli.rs,run_cli.rs,m4_exit.rs}`,
`.github/workflows/ci.yml` (one flag), this order file and one line in `plans/NEXT-STEPS.md`.
No `unsafe`; no `unwrap`/`expect` in library code; tests strengthened, never weakened.

## RESULT

### Implementation approach chosen

- **`codex-index::recall_filtered`** (alongside unchanged `recall`): an `allowed: &dyn Fn(&str) -> bool`
  predicate is applied inside the candidate stages **before** each stage's limit cut:
  - fuzzy: `fuzzy_match_filtered` filters the scored map before ranking/truncation (including the
    exact literal-dictionary branch);
  - lexical: `lexical_candidates` grows the tantivy `TopDocs` fetch window (limit → 2× → … until
    exhausted or `limit` allowed hits) and filters each fetch, so no disallowed card spends the
    limit;
  - literal and shell alias paths filter the final cell path; merge, collapse and deterministic
    `compare_candidates` ranking are unchanged; `total` is the allowed merged count before
    collapse/limit.
- **MCP `Server::call_recall`**: combines the optional `scope` and (for non-operators) the
  identity's `cell_path_allowed` into one allowed predicate and calls `recall_filtered` whenever
  scope or agent filtering is needed; operator calls without scope still use the original
  `recall` path unchanged. `E_GRANT_DENIED … no recall result for <intent> is inside the agent
  roots` is returned only when the allowed result is empty **and** an unfiltered probe (limit 1,
  same intent/route) finds a matching card somewhere; a genuinely unmatched intent returns an
  empty result. A roots/scope filter with zero allowed matches anywhere still denies.
- **Regression**: new `crates/codex-mcp/tests/recall_grant.rs` builds a fixture with 10
  higher-ranking outside JSON cards and one in-root fish card; asserts the unfiltered limit-8
  window excludes the in-root card (the starvation condition), the `hermes` agent recall returns
  exactly the in-root card with rank 1 and allowed total, zero-root roots/scope combinations
  return `E_GRANT_DENIED`, and an absent intent stays empty.
- **Span assertions**: exact span-line checks replace substring checks:
  - `crates/codex-cli/tests/run_set_cli.rs`: `at 1:1` for the nix managed refusal and missing
    path, `at 1:5` for bare `set`, and `at 1:<find("missing_name")+1>` for the failing value
    expression (also asserts the two-space span-line prefix);
  - `crates/codex-cli/tests/run_cli.rs`: exact `at 2:1` for the shebang and unknown-name tests,
    exact `at 1:1` for `bin.false`.
- **`m4_exit.rs`**: the recall call passes the fixture fish file `scope` in addition to the agent
  token (host-independent), and still exercises the grant filter.
- **CI**: `cargo test --workspace --no-fail-fast` in `.github/workflows/ci.yml` so one red run
  reports every failing target; matrix unchanged.

### Verification

- `cargo fmt --all -- --check` clean.
- `cargo clippy --workspace --all-targets -- -D warnings` clean.
- `cargo test --workspace --no-fail-fast`: **808 passed, 0 failed** (806 prior + 2 new
  regression tests), including `m4_exit`, `run_set_cli`, `run_cli`, `recall_grant`, `server` and
  `auth`.
- **Pushed CI run id/URL: pending.** The local commit is created; `git push origin main` is
  blocked by the unattended remote-write guard in this environment, so the pushed run has not
  started and no run id/URL can be truthfully pasted yet. After the user pushes, verify the
  `rust · ubuntu-24.04`, `rust · macos-latest` and `docs` jobs are green and record the run
  id/URL here (the acceptance check must re-check it).
