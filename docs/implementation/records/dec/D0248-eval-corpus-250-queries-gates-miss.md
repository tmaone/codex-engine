---
id: "D248"
type: "dec"
title: "M2 evaluation: eval/recall corpus (30 files, 796 cells) + 250-query set (100 fuzzy / 80 lexical / 70 semantic) + release runner; gates pre-stated; first run FAILs two gates honestly (fuzzy recall@10 0.90; 300k p50 17.6 ms); P8 clean"
status: "agreed"
defined_in: "§25.8"
reason: "M2-RESULTS.md (ORD-124)"
refs: ["25.8", "19.5", "J.2"]
---

Repo-root `eval/recall/`: `corpus/` (30 self-authored config files: TOML 17, JSON 6, fish 6; 796 cells; `gh/config.yml` skipped, no YAML adapter in M2), `queries.jsonl` (250 deterministic: F001–F100 fuzzy — 35 typos, 20 prefixes, 20 wrong-case path-likes, 25 fragments; L001–L080 lexical; S001–S070 semantic, not evaluated), `run.sh`, `README.md`; `codex-index/examples/recall_eval.rs` builds the index in a temp cache (blue-green) and runs every query in forced-fuzzy, forced-lexical and auto modes. Planted secrets (5 shapes + `.netrc` + `.docker/config.json`) are generated at run time into a temp copy — never committed (GH013). Pre-stated gates (unchanged after the miss): fuzzy recall@10 ≥ 0.95 / @5 ≥ 0.85 / MRR ≥ 0.65; lexical 0.90 / 0.80 / 0.60; Annex I latency (fuzzy p50 ≤ 5 ms / p95 ≤ 15 ms at 300k paths; lexical 15 / 40 ms); runner exits non-zero on FAIL; every `expected` path validated against the index. First run: lexical PASS (0.9750/0.9625/0.9365), fuzzy recall@10 0.9000 FAIL (10 misses — all transposition or separator), 300k fuzzy p50 17.585 / p95 23.529 ms FAIL (O(paths) nucleo scan); P8 `ok=true` (5 shapes, 15 secret nodes, 807 docs, 24 raw index files). Query set, corpus and gates were left untouched — the misses went to ORD-124b.