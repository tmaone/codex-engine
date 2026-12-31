# ORD-188 — T192: Hardening — fuzz the network parsers, the DRISL float question, the pty flake

status: queued · milestone: hardening (carried from M9.1-B; fuzz coverage) · refs: `crates/codex-fuzz` (M0 parse target); `M9.1-B-RESULTS.md` carried (DRISL float-text gap); `NEXT-STEPS.md` (the tui_wiring_a pty flake); §37.2 (DRISL), §19 (wire protocol)

CLI paths: domain/surface arrangement. Old spellings only as hidden aliases.

## Goal

1. **Fuzz the network parsers** — new `codex-fuzz` targets (the M0 `parse` target covered the
   grammar only): DRISL decode, invite/ticket parse, share manifest parse, dispatch script parse.
   Each target runs a seeded corpus + random input; a crash/panic is a finding to fix in the
   parser (not to filter in the target). Run each for a bounded time in this order and record the
   run (iterations, no panics) in the exit doc; the CI job keeps the bounded run.
2. **The DRISL float question** (carried from M9.1-B: "DRISL has no float type (D10), so a JSON
   float crosses as its text"): decide the canonical form — a restricted float per §37.2/D10 (with
   NaN/Inf refused) or an explicit decimal-string tag — implement it in the DRISL encoder/decoder
   (golden vectors updated), and the schema synthesis/embeddings paths follow; record the
   decision in the record. If the call is to keep text, record that with the reason and the
   typed gap.
3. **The pty flake** — `crates/codex-cli/tests/tui_wiring_a.rs::pty_tui_session_is_listed_while_running_and_sigkill_leaves_a_readable_prefix`
   failed once under parallel load and passes alone: make the wait deterministic (poll for the
   prefix records with a generous timeout, like the `daemon_cli`/`upgrade_cli` `wait_until`
   fixes) and run the suite twice to show it stable.

## Scope (allowed paths)

`crates/codex-fuzz/**`, `crates/codex-netnode/**` (DRISL, parsers), `crates/codex-cli/tests/**`,
`docs/implementation/plans/HARDENING-RESULTS.md`, record `D0335`, `tests/HARDENING-EXIT.md`,
`docs/implementation/plans/NEXT-STEPS.md`.

## Acceptance

1. Four fuzz targets exist and run (bounded) with no panic on the seeded corpus; any crash found
   is fixed with a regression test; the run is recorded.
2. The DRISL float decision is implemented (canonical form with NaN/Inf refused, golden vectors
   updated) or recorded with the reason; a JSON float round-trips through DRISL canonically.
3. The pty test is deterministic; `cargo test -p codex-cli --test tui_wiring_a` passes repeatedly
   and the full suite twice.
4. `cargo fmt --check`, `clippy --workspace --all-targets -- -D warnings`, `cargo test
   --workspace --no-fail-fast` green; exit doc; record D0335; `## ACK` / `## RESULT`; commit +
   push `main`.

Executor: **development** session (sequential, `main`); persona per `AGENTS.md`.

## ACK

ACK — ORD-188 (T192) taken (hardening): four bounded `codex-fuzz` network targets (DRISL decode,
invite/ticket parse, share manifest parse, dispatch script parse) with a recorded run; the DRISL
float question decided as restricted floats per §37.2 (finite only, NaN/±Inf refused, shortest
width, golden vectors) with the schema-synthesis and embedding paths following; the
`tui_wiring_a` pty flake made deterministic. No tag or push from this session.

## RESULT

- **Fuzz targets.** `crates/codex-fuzz/tests/network.rs`: DRISL decode (canonical re-encode
  invariant), invite/ticket parse (`SignedInvite::from_json`/`from_value`, `Invite::from_value`,
  `libp2p_transport::parse_ticket`, the ticket predicates), share manifest parse (`Share` via
  serde, `manifest_entries`, `validate_workspace`, `manifest_json`), dispatch script parse
  (`script::parse`, `parse_value`, `overlay_from`). `Budget::from_env` (`crates/codex-fuzz/src/lib.rs`)
  reads `CODEX_FUZZ_ITERATIONS`/`CODEX_FUZZ_SECONDS` over the CI default (1500 cases / 5 s); one
  case in four hands a valid shape verbatim so the deep path is reached. Recorded run: 200 000
  cases per target, no panic (counts in `tests/HARDENING-EXIT.md` § Fuzz run).
- **Findings fixed in the parser.** (a) a negative integer below `i64::MIN` wrapped to a positive
  `Value::Int` (`3b a3 ac e9 3c 6f 07 24 a8`) — now refused, regression
  `drisl::tests::a_negative_integer_below_i64_min_is_refused_not_wrapped`; (b) non-shortest
  integer arguments were accepted — now refused (`argument()`). With both, decode→encode is the
  identity on every accepted payload.
- **DRISL restricted floats (D335).** `RestrictedFloat` (finite binary64; NaN/±Inf `None`),
  `Value::Float`, shortest binary16/32/64 encode, decoder refuses NaN/±Inf, −0.0 and non-shortest
  widths; `Eq` over the bit pattern. JSON floats stay numbers: `Value::from_json` → `Float`,
  `to_json` → number; golden vectors in `drisl.rs` tests (10 encode vectors + the refusal matrix +
  the JSON round trip). Follow-on paths: `model.rs` `"number"` synthesis emits a half-exact float;
  `m91b.rs` asserts the `MODEL_EMBED` vector is JSON numbers.
- **pty flake.** `tui_wiring_a.rs`: the SIGKILL leg polls `session show <id> --json` for the
  `before the kill` record (60 s ceiling) before the kill; the other waits raised (20→60 s,
  10→30 s, 5→20 s).
- **Docs.** D335, `docs/implementation/plans/HARDENING-RESULTS.md`, `tests/HARDENING-EXIT.md`,
  `NEXT-STEPS.md` entry.
- **Not done.** libFuzzer targets for the network parsers (`fuzz/Cargo.toml` is outside the
  allowed paths); the iroh ticket parse is private and only `is_ticket` + the libp2p ticket parser
  are fuzzed.
- **Not pushed.** Committed on `main` with explicit paths; the push is left to the researcher (the
  acceptance line says `commit + push main`, flagged here).


### Suite

`cargo fmt --all -- --check` clean; `cargo clippy --workspace --all-targets -- -D warnings` clean;
`cargo test --workspace --no-fail-fast` twice: **1286 passed, 0 failed, 2 ignored** both runs
(prior 1278 + 4 `crates/codex-fuzz/tests/network.rs` + 4 `drisl` tests; ignored = the two
measurements); fuzz recorded run 200 000 cases per target, no panic; `python3 tools/docs/build.py`
911 records (D335 added).
