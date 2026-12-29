### T.6 The extraction pipeline (protocol `23`; `2-R25`–`2-R31`)

**The card is a derivation DAG, not a document.** Thirteen fields — `program`, `synopsis`,
`description`, `description_synth`, `usage`, `inputs`, `outputs`, `options[]`, `positionals[]`,
`outcome`, `references[]`, `coverage`, `disagreements[]`, plus `undocumented_candidates[]` — each
an envelope `{value, provenance}`; list items carry their own provenance; `record_id` = sha256 of
`{field, depends_on, parser/mapping/model versions, value}`; `provenance.jsonl` is the append-only
audit trail and resume point; the schema is additive within `1.x`. A mapping version change
re-derives only the records that depend on it.

Stages **0–6**: 0 discovery/meta (missing meta → quarantined and logged) → 1 doc bundle (every
source hashed, spans aligned to the frozen file) → 2 deterministic parsers (mdoc tree, help
grammar, completions, SYNOPSIS, whatis/package) → 3 model pass on residue only → 4 merge and
adjudicate (both values kept in `disagreements[]`) → 5 gates **G1** name in the decoded full
document, **G2** dash retained, **G3** label kebab-case and unique, **G4** kind in the enum, **G5**
no invented subcommand, **G6** required fields present, **G7** provenance complete, **G8** the
description contract → 6 graph materialisation, idempotent by `record_id`.

Model configuration (from Annex R, unchanged): P2 `role+task`, bounded whitespace ≤ 8, the
closed-world gate over the decoded roff-unescaped **full** document (10.2 % → 0.0 % invented at
−0.1 recall, 0 ms), chunking at 12,000 chars into 6,000-char chunks (47.9 → 86.1 recall on the 9
long docs, 4.3× latency), fill flag, truncation double-cap once. Option names are never
model-only; values never come from the model.

| Area | Measured |
|---|---|
| Confidence (`2-R31`) | `{score, bucket, basis[], calibration, profile}`; Brier **0.159** evidence-profile lookup vs 0.172 corrected ordinal / **0.201** naive source-count ordinal; macOS weights fail on Linux (0.270 vs 0.250) → per platform and field class; bucket read from the score |
| Description (`2-R30`) | literal floor median **27 words**, 0/50 in band; **expanded extractive** 89.2 % option coverage, 100 % span-exact, 11/50 in band, 39/50 hold < 400 words of eligible text; 2B synth 50/50 valid, median 276 words, 35 % option coverage, **8.3 %** of sentences at ≥ 0.8 support → the support gate keeps 10/50 docs; extract+compress dropped (10/32 loops) |
| Consensus (`2-R29`) | 1,014 shared names (≥ 3 families); 20.6 % are different implementations; consensus adoption is right **2.2 %** (52/2,333) vs 75.6 % self-documented → annotation only |
| Completions (`2-R28`) | 1,583 files / 1,422 programs / **23,613 names** (17,830 long) / **8,550 descriptions** / 5,125 arities; 5,942 names beyond the docs (+17.3 %); macOS completions are GNU-variant (8.0 % binary match) |
| mandoc (`2-R28`) | **44,791 pages**, 0 parse failures; 117,794 option-like tokens, only **34 %** inside OPTIONS (13.7 % of macOS pages have one) — read the tree, not the heading |
| Strings probe (`2-R28`) | 4,817 (program, token) pairs, **64.1 % documented**; 90 % true on a 30-item review; Linux multicall 11 % / 45 % / 5 % own-doc → family-unknown tokens only, never a card option |
| Label vocabulary (`2-R35`) | 1,630 of 4,900 options (33 %) are `short-<letter>`; 2,964 of 7,032 (operation, host) pairs unresolved (42 %); **665 proposals** (653 unanimous, 12 conflicts) → +674 real pairs (+22 %), eval answerability **76.1 % → 91.5 %** |
