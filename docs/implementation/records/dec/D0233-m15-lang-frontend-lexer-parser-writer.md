---
id: "D233"
type: "dec"
title: "M1.5 language front end: Pratt precedence (v3.9 nesting), spans on every AST node, canonical ASCII writer with round-trip, parse_lang fuzz target; glyph/keyword normalisation"
status: "agreed"
defined_in: "§8.2"
reason: "M1.5-RESULTS.md (ORD-110, ORD-110b)"
refs: ["8.2", "8.9"]
---

The `codex-lang` crate (T110) holds the lexer, a Pratt parser and a canonical ASCII writer. Precedence as implemented: `||`/`|` (1) < `&&`/`&` (2) < comparisons (3) < `..` (4) < `|>` (5) < `+ -` (6) < `* / %` (7) < unary (8) < postfix (9) — v3.9 nesting wins over the §8.2 prose. Every AST node carries a `Span`; errors are `E_PARSE`/`E_ENCODING`/`E_TOO_LARGE` via `codex_proto::CodexError`. The parser is split into small frames (debug-build recursion at depth 64 overflowed the test-thread stack; release margins are fine). T110b fixed 25 fuzz artifacts with named regression tests and curated seeds (`seed-09…33`); T110c ruled that **call arguments are full expressions** (§8.2 defines no narrower production than `expr`; the CI counterexample `set env.FOO = f(-true |> f(0))` is fixed at `flag_scan` — flag atoms only as whole call arguments on name-like tokens). The canonical writer round-trips AST equality (unspanned) and is idempotent.
