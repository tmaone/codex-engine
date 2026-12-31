# HARDENING-EXIT — fuzz the network parsers, the DRISL float question, the pty flake (T192 / ORD-188)

Date: 2026-12-31 · Order: ORD-188 (T192) · Record: D335 ·
Results: `docs/implementation/plans/HARDENING-RESULTS.md` ·
Host: macOS 27.3.1 arm64 (Apple M1), rustc 1.101.0, debug test profile.

## Acceptance rows

| # | Criterion | Verdict | Evidence |
|---|---|---|---|
| 1 | Four fuzz targets exist and run (bounded) with no panic on the seeded corpus; any crash found is fixed with a regression test; the run is recorded | **PASS (one finding fixed)** | `crates/codex-fuzz/tests/network.rs`: `fuzz_drisl_decode_is_total_and_accepted_bytes_are_canonical`, `fuzz_invite_and_ticket_parse_never_panics`, `fuzz_share_manifest_parse_never_panics`, `fuzz_dispatch_script_parse_never_panics`; `Budget::from_env` (`crates/codex-fuzz/src/lib.rs`) keeps the CI default (1500 cases / 5 s) and takes `CODEX_FUZZ_ITERATIONS` / `CODEX_FUZZ_SECONDS`. Recorded run (200 000 cases each) in § Fuzz run. **Finding:** the 200 000-case run failed the canonical re-encode invariant on `3b a3 ac e9 3c 6f 07 24 a8` (a negative integer below `i64::MIN` wrapped to a positive `Int`); fixed in `drisl.rs` (refused), regression `drisl::tests::a_negative_integer_below_i64_min_is_refused_not_wrapped`; a second tightening (non-shortest integer arguments refused) came from the same invariant. Rerun clean. |
| 2 | The DRISL float decision is implemented (canonical form with NaN/Inf refused, golden vectors updated) or recorded with the reason; a JSON float round-trips through DRISL canonically | **PASS (implemented)** | `crates/codex-netnode/src/drisl.rs`: `RestrictedFloat` (finite only; NaN/±Inf `None`), `Value::Float`, shortest binary16/32/64 (`write_float`, `f16_lossless`, `f32_lossless`), decoder refuses NaN/±Inf, −0.0 and non-shortest widths (`Reader::float`). Golden vectors: `restricted_float_golden_vectors_use_the_shortest_width` (10 vectors, each decoded and re-encoded), `restricted_float_refuses_nan_infinity_negative_zero_and_wider_forms`, `json_floats_stay_numbers_through_drisl` (a JSON float round-trips as a number, `0.5` → `f9 38 00`). Paths that follow: `crates/codex-netnode/src/model.rs` (`"number"` synthesises a half-exact float), `crates/codex-cli/tests/m91b.rs` (the `MODEL_EMBED` vector is JSON numbers). Decision recorded in D335 item 1. |
| 3 | The pty test is deterministic; `cargo test -p codex-cli --test tui_wiring_a` passes repeatedly and the full suite twice | **PASS** | `crates/codex-cli/tests/tui_wiring_a.rs` — the SIGKILL leg polls `session show <id> --json` for the `before the kill` record (pumping the screen each turn, 60 s ceiling) before `session.kill()`, replacing the fixed 400 ms sleep; the other waits raised (20 s → 60 s, 10 s → 30 s, 5 s → 20 s). Repeated: `tui_wiring_a` 3 passed in 6/6 standalone runs after the change (see § Suite twice for the full suite). |
| 4 | `cargo fmt --check`, `clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace --no-fail-fast` green; exit doc; record D0335; `## ACK` / `## RESULT`; commit + push `main` | **PASS (commit; push left to the researcher)** | See § Checks and § Suite twice. `docs/implementation/records/dec/D0335-…md`; `## ACK`/`## RESULT` in ORD-188; committed on `main` with explicit paths; not pushed (development-session protocol), flagged in the RESULT. |

## Fuzz run

`CODEX_FUZZ_ITERATIONS=200000 CODEX_FUZZ_SECONDS=60 cargo test -p codex-fuzz --test network --offline -- --nocapture`

| Target | Cases | Deep path reached | Panics |
|---|---|---|---|
| `fuzz_drisl_decode_is_total_and_accepted_bytes_are_canonical` | 200 000 | 53 991 accepted (canonical, re-encoded identical), 146 009 rejected | 0 |
| `fuzz_invite_and_ticket_parse_never_panics` | 200 000 | 16 693 verified invitations | 0 |
| `fuzz_share_manifest_parse_never_panics` | 200 000 | 21 001 shares parsed, 10 371 manifest entries read | 0 |
| `fuzz_dispatch_script_parse_never_panics` | 200 000 | 51 260 scripts parsed | 0 |

The CI budget (`Budget::ci`, 1500 cases / 5 s per target) runs inside `cargo test --workspace`.

## Checks

- `cargo fmt --all -- --check` clean; `cargo clippy --workspace --all-targets -- -D warnings`
  clean; `cargo build --workspace --all-targets --offline` clean.
- `python3 tools/docs/build.py` clean.

## Suite twice

- Run 1: **1286 passed, 0 failed, 2 ignored** — `cargo test --workspace --no-fail-fast`, exit 0.
- Run 2: **1286 passed, 0 failed, 2 ignored** — the identical run repeated, exit 0.
  (prior 1278 + 4 `crates/codex-fuzz/tests/network.rs` + 4 `drisl` tests; the 2 ignored are the
  measurements `m9_bench` and `audit_append_cost`.)

## Open / carried

| item | state |
|---|---|
| libFuzzer targets for the network parsers (`fuzz/Cargo.toml`) | **not done** — outside this order's scope (`crates/codex-fuzz` only); the bounded in-suite targets are the deliverable |
| iroh ticket parse | `iroh_transport::parse_ticket` is private; the target covers the libp2p ticket parser, the ticket predicates and the DRISL/JSON invite parses |
| push | left to the researcher |
