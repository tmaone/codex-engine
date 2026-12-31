# Hardening — fuzz the network parsers, DRISL restricted floats, the pty flake (T192 / ORD-188)

**Status:** closed · **Order:** ORD-188 (T192) · **Record:** D335 · **Exit:**
`tests/HARDENING-EXIT.md` · **Fuzz run:** `tests/HARDENING-EXIT.md` § Fuzz run

## What landed

| Piece | Where | What it does |
|---|---|---|
| DRISL restricted floats | `crates/codex-netnode/src/drisl.rs` (`RestrictedFloat`, `Value::Float`, `write_float`, `f16_lossless`, `f32_lossless`, `f16_to_f64`, `Reader::float`) | finite binary64 only; NaN/±Inf refused at construction and on decode; shortest of binary16/32/64 (RFC 8949 §4.2.1); −0.0 canonicalised to +0.0 and refused on decode; `Eq` over the bit pattern; JSON floats stay numbers (`Value::from_json` → `Float`, `to_json` → number) |
| Decoder tightenings | `drisl.rs` (`argument`, major 1 branch) | non-shortest integer arguments refused; a negative argument above `i64::MAX` (a value below `i64::MIN`) refused instead of wrapping — both found by the fuzz target |
| Schema synthesis + embeddings | `crates/codex-netnode/src/model.rs` (`synthesize` `"number"` → a half-exact float), `crates/codex-cli/tests/m91b.rs` (the embed vector must be JSON numbers) | `MODEL_EMBED` vectors arrive as numbers on the client; a `number` schema field synthesises a float |
| Fuzz targets | `crates/codex-fuzz/tests/network.rs`, `crates/codex-fuzz/src/lib.rs` (`Budget::from_env`), `crates/codex-fuzz/Cargo.toml` (`serde_json` dev-dep) | four bounded seeded targets: DRISL decode (canonical re-encode invariant), invite/ticket parse, share manifest parse, dispatch script parse; CI default 1500 cases / 5 s; `CODEX_FUZZ_ITERATIONS`/`CODEX_FUZZ_SECONDS` raise it for the recorded run |
| Golden vectors | `drisl::tests::restricted_float_golden_vectors_use_the_shortest_width`, `…refuses_nan_infinity_negative_zero_and_wider_forms`, `json_floats_stay_numbers_through_drisl`, `a_negative_integer_below_i64_min_is_refused_not_wrapped` | 10 encode vectors + every one decoded back and re-encoded; the refusal matrix (NaN/±Inf half/f32/f64, −0.0, wider forms, `n = 2^63`) |
| pty flake | `crates/codex-cli/tests/tui_wiring_a.rs` (the SIGKILL leg) | waits for the `before the kill` record in `session show --json` (polling, 60 s ceiling) before the kill instead of a fixed 400 ms sleep; other waits raised to 60 s / 30 s / 20 s |

## The DRISL float decision (D335)

§37.2 lists **restricted floats** among what DRISL carries; the implementation had none (D10-era
text fallback: a JSON float crossed as its decimal text, so `MODEL_EMBED` vectors arrived as
strings). The decision is the restricted float, not a decimal-string tag:

- finite IEEE-754 binary64 only — NaN and ±Inf cannot be constructed and are refused on decode;
- shortest form: binary16 if exact, else binary32 if exact, else binary64; a wider form than
  necessary is refused on decode;
- one zero: −0.0 canonicalises to +0.0, and a negative zero on the wire is refused (so zero is
  `f9 00 00`);
- equality over the bit pattern, so `Eq` holds (no NaN to break reflexivity).

Golden encodings: `1.0` `f9 3c 00` · `1.5` `f9 3e 00` · `-1.0` `f9 bc 00` · `65504.0` `f9 7b ff` ·
`2^-24` `f9 00 01` · `65536.0` `fa 47 80 00 00` · `100000.0` `fa 47 c3 50 00` · `0.1`
`fb 3f b9 99 99 99 99 99 9a` · `f64::MAX` `fb 7f ef ff ff ff ff ff ff`.

Rejected: the decimal-string tag (the state being removed, and §37.2 names restricted floats);
an int8 quantised vector encoding (still needs a numeric carrier for scores; not what the wire
question asked). Reversal condition: a peer that cannot carry binary16, or a §37.2 change.

## Fuzz findings (fixed in the parser, with regression tests)

1. **Negative integer below `i64::MIN` wrapped to a positive value.** Payload
   `3b a3 ac e9 3c 6f 07 24 a8` (major 1, `n = 0xa3ace93c6f0724a8 > i64::MAX`) decoded with
   `-1 - n as i64`, which wraps: the value came back as a *positive* `Int`, and re-encoding
   produced different bytes (the invariant of the target). Fixed: `n > i64::MAX` is refused
   ("negative integer below i64::MIN is not representable"); `i64::MIN` itself round-trips;
   regression `drisl::tests::a_negative_integer_below_i64_min_is_refused_not_wrapped`.
2. **Non-shortest integer arguments were accepted** (`18 05` for 5, `19 00 05` for 5) — two
   byte strings for one value, which §37.2 forbids. Fixed: `argument()` refuses an argument that
   fits a shorter form. With both fixes, decode-then-encode is the identity on every accepted
   payload (asserted by the fuzz target over 200 000 cases).

## Measurements (fuzz run, 2026-12-31, Apple M1, macOS 27.3.1, debug test profile)

`CODEX_FUZZ_ITERATIONS=200000 CODEX_FUZZ_SECONDS=60 cargo test -p codex-fuzz --test network --
--nocapture`:

| Target | Cases | Deep path reached | Panics |
|---|---|---|---|
| `fuzz_drisl_decode_is_total_and_accepted_bytes_are_canonical` | 200 000 | 53 991 accepted (canonical, re-encoded identical), 146 009 rejected | 0 |
| `fuzz_invite_and_ticket_parse_never_panics` | 200 000 | 16 693 verified invitations, ticket parse on every UTF-8 payload | 0 |
| `fuzz_share_manifest_parse_never_panics` | 200 000 | 21 001 shares parsed, 10 371 manifest entries read | 0 |
| `fuzz_dispatch_script_parse_never_panics` | 200 000 | 51 260 scripts parsed | 0 |

The CI default budget stays 1500 cases / 5 s per target (`Budget::ci`), which the workspace suite
runs on every pass. The first 200 000-case run failed on finding 1; the rerun after the fix was
clean (the numbers above).

## The pty flake

`crates/codex-cli/tests/tui_wiring_a.rs::pty_tui_session_is_listed_while_running_and_sigkill_leaves_a_readable_prefix`
typed `before the kill`, pumped 400 ms and SIGKILLed the TUI, then asserted the journal carried
the record. The journal write is asynchronous to the terminal, so under parallel load the record
had not landed. The test now polls `session show <id> --json` (pumping the screen each turn) until
the record appears, with a 60-second ceiling, before the kill; the other waits in the same test
were raised (20 s → 60 s; 10 s → 30 s; 5 s → 20 s). Repeated runs: `cargo test -p codex-cli --test
tui_wiring_a` green repeatedly, and the full workspace suite twice (exit doc).

## Verification

- `cargo fmt --all -- --check` clean; `cargo clippy --workspace --all-targets -- -D warnings`
  clean; `cargo build --workspace --all-targets --offline` clean.
- `cargo test --workspace --no-fail-fast` twice: counts in `tests/HARDENING-EXIT.md`.
- `python3 tools/docs/build.py` clean.

## Carried / open

- The cargo-fuzz libFuzzer targets in `fuzz/` (`parse`, `parse_lang`) were not extended: this
  order's scope is `crates/codex-fuzz` (the bounded in-suite targets). A libFuzzer target for DRISL
  would need `fuzz/Cargo.toml` (outside the allowed paths) — noted, not done.
- The iroh ticket parse (`iroh_transport::parse_ticket`) is private; the fuzz target covers the
  libp2p ticket parser and the ticket predicates, and DRISL/JSON invite parses.
- Push of this commit is left to the researcher (development-session protocol).

**Sign-off (2026-12-31).** Verified by the researcher: fmt clean, clippy `-D warnings` clean,
`cargo test --workspace --no-fail-fast` **1286 passed / 0 failed / 2 ignored** (1278 + 8 net; the
dev ran it twice, the pty test stable), `tests/HARDENING-EXIT.md` rows 1–4 PASS. Four fuzz targets
in `crates/codex-fuzz/tests/network.rs` (DRISL decode, invite/ticket parse, share manifest parse,
dispatch script parse; one finding fixed with a regression test); the DRISL restricted float
implemented (finite binary64, shortest width, NaN/Inf/negative-zero refused, golden vectors);
the pty flake made deterministic. Commit `9bbe4da`. Closed; next is ORD-189 (M3.5 part 2b prep).
