---
id: "D222"
type: "dec"
title: "M0 grammar-subset boundary and parser shape: hand-written recursive descent, nesting ≤ 64, finite float literals only"
status: "agreed"
defined_in: "§7.2"
reason: "M0-RESULTS.md §4 (ORD-005, ORD-007)"
refs: ["8.2"]
---

M0 parses the §7.2 path grammar with `~` after `.` (home), numeric indices incl. negative, `[lo..hi]` half-open ranges, `[*]`, `(args)` call slots and the `.(args)` shorthand, quoted keys and facet selectors (`@"a:b"`), string escapes `\" \\ \n \r \t \0 \u{…}`, literal arguments (numbers, strings, `true`/`false`/`null`, list, map, cell path), `~action[(args)]` postfixes over the closed R285 action set `{verify, on_fail, dry_run, undo}`, and `?`. **Not parsed in M0** (M1.5 `codex-lang`): statements, pipelines `|>`, comparisons, `{…}` interpolation, fenced/raw strings, glob literals `'…'`, env-overlay `ENV_IDENT[=expr]`, bare env reads, glyph aliases. **Choice:** hand-written recursive-descent parser (fused lexer; no `logos`/`winnow`) because the surface is context-sensitive (`~`, `-`, `@`), every node/error needs an exact `Span` with `line:col`, and no new dependency is needed. **Bounds:** nesting depth ≤ 64 (deeper → `E_PARSE`, not stack overflow); float literals must be finite (`1e999` → `E_PARSE`); a bracket postfix accepts `(args)`/`?` (`z[*](x)?`) as a superset of §8.2's postfix list because the AST/writer already allowed it. `?` after a bare path segment is the **segment's** `?` (§7.2 `cellpath := root { "." segment [ "?" ] }`); an expression-level `?` is only distinguishable after a facet/action or on a root. Rationale: DoR §5 risk 4 (no second grammar — same AST for M1.5).
