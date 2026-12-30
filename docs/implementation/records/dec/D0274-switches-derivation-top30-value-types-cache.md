---
id: "D274"
type: "dec"
title: "@switches derivation: TOP_30 constant, effective set = host ∩ corpus, captured help/man parsing (authored rg seed help where the snapshot lacks rg), value_type table (Path/Glob/Regex/Int/Enum/Bool/Any) with Any fallback, normalised keys, cache + SWITCH_SCHEMA_VERSION, facets @switches/@switches_origin/@switches_conf/@help; no table → old untyped path"
status: "agreed"
defined_in: "§27.3"
reason: "M2.5-RESULTS.md (ORD-136)"
refs: ["27.3", "8.6", "32.5"]
---

`codex-graph::switches` derives typed switch tables from the read-only captured corpus
(`data/programs/macos-27.3-arm64-2026-12-23/raw/help/<name>/*.out`, `os/man/…`; env
`CODEX_SWITCHES_CORPUS`/`CODEX_PROGRAMS_CORPUS`/`CODEX_CORPUS_DIR` override; absent data → skip
with a recorded reason; CI uses fixtures). The top-30 list is a recorded constant; the effective
set is what this host and the corpus have. `SwitchRecord { long, short?, takes_value, value_type,
metavar?, help, negatable? }`; `value_type` from the metavar/description table — `Path`, `Glob`,
`Regex`, `Int`, `Enum { values }`, `Bool`, else `Any` (never guessed). `rg` has an authored seed
help text (`seeds/rg.help.txt`, §8.6 names it as a recipe). Cells `bin.<name>.switches.<key>`
(key: leading `--` stripped, `_` folded to `-`); facets `@switches` (list), `@switches_origin`,
`@switches_conf`, `@help` (first captured help line); non-top binaries carry the null-facet
reason. Cache under the cache dir with `SWITCH_SCHEMA_VERSION`; derive verb
`codex switches derive [--limit 30] [--json]`.