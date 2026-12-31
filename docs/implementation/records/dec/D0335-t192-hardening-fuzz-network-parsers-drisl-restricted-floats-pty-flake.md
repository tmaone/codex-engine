---
id: "D335"
type: "dec"
title: "T192 (ORD-188) hardening — DRISL restricted floats (finite only, NaN/Inf refused, shortest of binary16/32/64, -0.0 canonicalised, decoder refuses non-shortest widths, non-shortest integer arguments and negatives below i64::MIN); JSON floats stay numbers through DRISL (MODEL_EMBED vectors, schema synthesis); four codex-fuzz network targets (DRISL decode, invite/ticket, share manifest, dispatch script) run 200000 cases each with no panic; the tui_wiring_a pty flake made deterministic"
status: "agreed"
defined_in: "37.2 the op protocol, DRISL and the codex CID (restricted floats); 37.1 the network foundation; 19 the wire protocol; 17.3 typed errors"
reason: "ORD-188 (T192) delivered; tests/HARDENING-EXIT.md; results docs/implementation/plans/HARDENING-RESULTS.md"
refs: ["37.2", "37.1", "19", "17.3"]
---

ORD-188 delivered; `tests/HARDENING-EXIT.md` is the acceptance record, the account is
`docs/implementation/plans/HARDENING-RESULTS.md`.

1. **DRISL restricted floats — §37.2 says "restricted floats"; the profile now has them.**
   The carried gap was a text fallback (`Value::from_json` wrote a JSON float as its decimal text,
   so embedding vectors crossed as strings). The decision: a `Value::Float(RestrictedFloat)` where
   `RestrictedFloat` is finite IEEE-754 binary64 — `RestrictedFloat::new` returns `None` for NaN
   and ±Inf, so a non-finite float cannot exist in a DRISL value, and decoding `0xf9 0x7c00`
   (+Inf half), `0xf9 0xfc00`, `0xf9 0x7e00` (NaN) and the f32/f64 infinities is an error. The
   encoding is the **shortest of binary16/binary32/binary64 that preserves the value** (RFC 8949
   §4.2.1 preferred serialisation), and the decoder refuses a wider form for a value a narrower one
   preserves. Negative zero is canonicalised to `+0.0` on construction and refused on decode, so
   zero has one encoding (`0xf9 0x00 0x00`). Equality is over the bit pattern, so `Eq` is total
   (no NaN exists). Golden vectors live in `drisl::tests::restricted_float_golden_vectors…`
   (`1.0` → `f9 3c 00`; `65504.0` → `f9 7b ff`; `2^-24` → `f9 00 01`; `65536.0` → `fa 47 80 00 00`;
   `100000.0` → `fa 47 c3 50 00`; `0.1` → `fb 3f b9 99 99 99 99 99 9a`; `f64::MAX` → `fb 7f ef ff
   ff ff ff ff ff`). **Rejected alternatives:** the decimal-string tag (it is the state being
   removed, and §37.2 names restricted floats explicitly); an int8 quantised vector encoding (it
   answers a different question — a vector is a JSON array of numbers the schema gate and the
   client both read as numbers; quantisation would still need a float or text carrier for scores).
   **Reversal condition:** a peer implementation that cannot carry binary16 floats, or a spec
   change of §37.2. **Paths that follow:** `Value::from_json` keeps every JSON number a number
   (u64/i64 → `Uint`/`Int`, fractional → `Float`) and `to_json` returns a JSON number; the model
   domain's `MODEL_EMBED` vector arrives as numbers on the client (`m91b.rs` asserts every element
   `is_number`); the schema synthesis for `"number"` emits a half-exact float (`blake3` byte mod
   128 + 0.5) instead of an integer.
2. **Two decoder tightenings the fuzz target found.** (a) The fuzz target asserts that an accepted
   payload re-encodes to the identical bytes. The 200 000-case run failed on
   `3b a3 ac e9 3c 6f 07 24 a8` (major 1, n = 0xa3ace93c6f0724a8 > i64::MAX): the decoder computed
   `-1 - n as i64`, which wrapped to a *positive* `Value::Int` — a value below `i64::MIN` was
   silently accepted as a different number. Fixed: a negative argument above `i64::MAX` is
   `E` refused ("negative integer below i64::MIN is not representable"); regression
   `drisl::tests::a_negative_integer_below_i64_min_is_refused_not_wrapped` (the boundary
   `i64::MIN` round-trips, `n = 2^63` is refused). (b) The decoder accepted non-shortest integer
   arguments (`18 05` for 5, `19 00 05` for 5): the profile names shortest integer forms, so a
   non-canonical byte string was accepted and then re-encoded canonically — two byte strings for
   the same value, which §37.2 forbids ("two encoders cannot agree on two different byte strings").
   Fixed: `argument()` refuses an argument that fits a shorter form. With both, decode-then-encode
   is the identity on every accepted payload (the fuzz invariant).
3. **Four `codex-fuzz` network targets** (`crates/codex-fuzz/tests/network.rs`, `Budget::from_env`
   in `crates/codex-fuzz/src/lib.rs`): DRISL decode (with the canonical re-encode invariant),
   invite/ticket parse (`SignedInvite::from_json` / `from_value` / `Invite::from_value`,
   `libp2p_transport::parse_ticket`, the ticket predicates), share manifest parse (`Share` via
   serde, `manifest_entries`, `validate_workspace`, `manifest_json`), dispatch script parse
   (`script::parse`, `parse_value`, `overlay_from`). Each runs a seeded corpus (valid shapes
   mutated 1–6 ways, one case in four verbatim so the deep path is reached) plus random and
   syntax-byte payloads; the recorded run is 200 000 cases per target
   (`CODEX_FUZZ_ITERATIONS=200000 CODEX_FUZZ_SECONDS=60`), no panic; CI keeps the bounded 1500-case
   / 5-second default.
4. **The pty flake (`tui_wiring_a::pty_tui_session_is_listed_while_running_and_sigkill_leaves_a_readable_prefix`).**
   The test waited a fixed 400 ms after typing `before the kill` and then SIGKILLed the TUI; the
   journal record is written by the session writer, so under parallel load the record had not
   landed yet. Now the test polls `session show <id> --json` for that record (pumping the screen
   each turn) with a 60-second ceiling before the kill; the other waits in the test were raised
   from 20 s to 60 s (and the post-exit waits from 10 s/5 s to 30 s/20 s). Observed flaky once in
   six standalone runs after the first fix while a 200 000-case fuzz run shared the host (the
   20-second ceiling), stable afterwards.
