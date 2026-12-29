# Parser fuzzing (M0-DoR D5, ORD-005)

The libFuzzer target `parse` drives the three M0 parser entry points of `codex-proto`
(`parse_path`, `parse_expr`, `parse_facet_request`) with arbitrary UTF-8 text. It asserts the
same invariants as `crates/codex-proto/tests/parser_props.rs`:

- never panic on arbitrary input (the §7.2/§8.2 subset only returns `Result`);
- a successful parse's canonical text re-parses and writes the same text again.

The parser bounds recursion (`MAX_PARSE_DEPTH = 64` in `crates/codex-proto/src/path.rs`): deeper
nesting of literals / argument lists is `E_PARSE` ("nesting is deeper than 64 levels"), not a
stack overflow.

## Run

```fish
rustup toolchain install nightly --profile minimal   # once
cargo install cargo-fuzz                              # once
cargo +nightly fuzz run parse -- -max_total_time=600  # the T5 run (10 min)
cargo +nightly fuzz run parse -- -max_total_time=3600 # the M0 exit check (1 h, at T7/D8)
```

`fuzz/.gitignore` keeps `target/`, `artifacts/`, `coverage/` and the fuzz crate's `Cargo.lock`
out of git. The seed corpus in `fuzz/corpus/parse/` is committed; libFuzzer adds to it as it
runs (new files there are untracked additions, safe to commit after a run).

A crash writes `fuzz/artifacts/parse/crash-<hash>`; reproduce with
`cargo +nightly fuzz run parse fuzz/artifacts/parse/crash-<hash>`, then add it to the corpus.
