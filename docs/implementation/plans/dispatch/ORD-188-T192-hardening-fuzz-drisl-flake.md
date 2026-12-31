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

## RESULT
