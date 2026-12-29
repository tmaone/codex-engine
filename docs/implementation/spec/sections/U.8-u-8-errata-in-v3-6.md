### U.8 Errata in v3.6 corrected here

1. §32.4 called `subcommands[]` "recursive `ProgramSpec` nodes": the card field is an envelope of
   captured sub-command nodes with `name`, `short`, `options[]`, `depth`, `parent`, `source`,
   `confirmed`, `has_help`, `provenance` (schema v1.2, §34.10); the recursion is in the capture
   tree, bounded, and stored per node.
2. §32.6 said a program that prints its subcommands only on a TTY is recorded `subcommands:
   unknown`: the record is `subcommands: []` with a `pending` provenance — never null, never
   `unknown`, never guessed.
3. §32.11's "Subcommand depth is bounded at 3": the harness walks to depth 3, the stored captures
   and cards are depth 1–2 (8,381 nodes). The bound is the harness's; the stored depth is 2.
4. R308/§32.11's semantic surface ("bge-small int8 ONNX, TF-IDF fallback") is under-specified: the
   unit text is fixed per kind (C0/O2/D2/E0/K0), the tiers are LIGHT bge-small and STANDARD
   Qwen3-Embedding-0.6B, and bge-reranker-v2-m3 is measured too slow for query time (§25.9).
5. The 2-R75 program census counted verb phrases from 4,381 cards whose synopsis, description and
   usage was a capture-failure message; after the scrub the no-verb phrases fall 12,886 → 8,500
   and mapped rises 10,135 → 10,136. Counts derived from those cards are withdrawn.
6. The store names used in the protocols before the VM rounds (`data/operating-system/`,
   `cards-dev/`, `docs-dev/`) are retired: `data/programs/`, `data/development/`,
   `data/cards-development/`, `data/docs-development/` (§7.15).
7. The v0.1 gate wording ("support ≥ 0.80 / 0 invented / literal support") is incomplete for spans:
   v1.1 adds the stemmed scorer below 200 words, v1.2 the short-anchor leniency and the evidence
   vocabulary; a `system_knob` asset must declare `fields.layer` and `fields.volatility` (the 2-R44
   pilot assets fail G-L4 for not declaring them).
8. The expectation that vendored option text would carry the option kinds is measured false at 2B
   (0 fixes / 0 regressions): the produce is spent on card descriptions and system knobs.
