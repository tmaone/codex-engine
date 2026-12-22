# Implementation research — progress and search-quality log

Live log of the fan-out pass over `R-IMPL-1` … `R-IMPL-14`. One row per item in §2 is updated when its
report lands; §3 records search-provider health and any degradation taken.

## 1. Fan-out method in use

Per `research/README.md` §2: for every item, 4–8 query angles, each run as
`web_search_plus(mode="research", count=20)` (fused, up to 5 providers per call) **and** as
per-provider loops (`provider=<p>`, `count=20`, `detail="links"`) over the six configured providers
— **brave, exa, parallel, keenable, tavily, firecrawl** — plus `donsetch_search` for first-party
verticals (GitHub, arXiv, HN, StackExchange, crates.io/PyPI), then 8–15 primary pages read with
`donsetch_fetch` (`focus=`/`toc=`/`section=`). Walls: one `web_extract_plus(provider="firecrawl")`
escalation, recorded. Raw evidence: `research/data/R<n>-fanout.jsonl`.

## 2. Item status

| Item | Report | Status | Fan-out (calls / results / unique URLs / pages read) | Provider failures | Host probe |
|---|---|---|---|---|---|
| R-IMPL-1 | `research/20-R1-tier-rss.md` | complete (M1; x86_64 + ort embedder blocked) | 46 / 789 / 187 recorded / 25 | 1 zero-result (firecrawl, one angle) | 33 llama.cpp RSS runs, 0.8B/2B/4B @ 4K/8K/16K + embedder |
| R-IMPL-2 | `research/20-R2-grammar-coverage.md` | complete | 46 / 796 / 454 / 16 | 0; LLGuidance not in Homebrew build | 5 run, 2 blocked |
| R-IMPL-3 | `research/20-R3-engine-choice.md` | complete | 74 / 1,299 / 866 / 16 | 0 | ort static build + sizes, cold load, determinism |
| R-IMPL-4 | `research/20-R4-constrained-decoding-failures.md` | complete | 101 / 1,746 / 1,004 / 19 | 0 | P1–P12 grammar probes |
| R-IMPL-5 | `research/20-R5-eval-set-construction.md` | complete | 48 / 863 / 228 / 14 | firecrawl 3/3 zero precision; 2 PDF fetches failed | 6 run, 1 blocked |
| R-IMPL-6 | `research/20-R6-learning-lift.md` | complete | 72 / 1,210 / 758 / 37 | 0; firecrawl low precision | bandit simulation, 72 runs |
| R-IMPL-7 | `research/20-R7-deletion-propagation.md` | complete | 60 / 1,078 / 395+ / 23 | 0; firecrawl off-topic ×3 | sqlite WAL/FTS5 deletion probe |
| R-IMPL-8 | `research/20-R8-poisoning.md` | complete | 53 / 938 / 673 / 23 | 0; firecrawl low precision ×4 | corroboration simulation |
| R-IMPL-9 | `research/20-R9-lora-on-device.md` | complete (0.8B MLX measured; 2B + GGUF round-trip blocked) | 50 / 813 / 117 recorded / 14 | 2 firecrawl rate-limited | 23 executions: 2 training runs, 7 evals, fuse, load timings |
| R-IMPL-10 | `research/20-R10-write-gate-durability.md` | complete | 41 / 717 / 493 / 27 | 0; 4 pages unreadable | fsync/F_FULLFSYNC/F_BARRIERFSYNC latency, clonefile, locks |
| R-IMPL-11 | `research/20-R11-platform-divergence.md` | complete (macOS measured; Linux documented) | 61 / 1,058 / ~540 (est.) / 17 | 0; 1 walled page | peer-token, kqueue/FSEvents, defaults/sysctl/launchctl costs |
| R-IMPL-12 | `research/20-R12-card-grounding-corpus.md` | complete | 40 / 712 / 179 recorded / 13 | firecrawl 19/20 off-topic (dropped) | census: 1,988 binaries, n=40 seeded sample |
| R-IMPL-13 | `research/20-R13-tui-relay-corpus.md` | complete | 74 / 1,279 / 908 / 24 | pass 1 empty stdout (re-run) | 80-sample byte-exact corpus, pty/SIGWINCH probes |
| R-IMPL-14 | `research/20-R14-licence-distribution-audit.md` | complete | 62 / 673 / 473 / 32 | 0; 1 gated README 401 | 58 HF API pulls, no weights downloaded |

## 3. Search-provider health and calibration

Calibration call, 2026-12-22, query `llama.cpp GBNF grammar JSON schema constrained decoding
coverage limitations` (a representative literature query):

| Route | Results | Latency | Note |
|---|---|---|---|
| `web_search_plus(mode="research", count=20, detail="links")` | 20 (14 distinct domains, 0 duplicates) | 9.1 s | providers exa + tavily fused; quality report: high confidence, intent_docs |
| `web_search_plus(provider="brave", count=20, detail="links")` | 20 | 1.07 s | best breadth on this query; good primary-source mix |
| `web_search_plus(provider="keenable", count=20, detail="links")` | 10 | 0.88 s | provider cap is 10 results per call, not 20 |
| `donsetch_search(intent="code", --json)` | 8 | 1.49 s | first-party verticals; consensus scoring across engines |

Observations so far:

- **Result caps differ per provider.** Keenable returns at most 10 per call; asking for 20 is not
  an error but the yield is 10. Per-provider yield is recorded per item so the aggregate is not
  over-stated.
- **`mode="research"` is a fusion, not a broadcast** — one call fuses two to five providers (here
  exa + tavily). Per-provider loops are what actually interrogate all six.
- **Quality caveat seen in triage:** the fused set mixes primary sources (llama.cpp repo files,
  PRs, issues, arXiv JSONSchemaBench) with 2026 SEO-style blog posts of low verifiability. Triage
  rule enforced in the reports: a secondary source supports only what it states, and any numeric
  claim is checked against a primary source (repo, benchmark, paper, vendor docs) before it enters
  a report table.
- **CLI route not usable for the fan-out loop.** `python3 ~/.hermes/plugins/web-search-plus/search.py`
  run from the shell has no provider keys in its environment (`requested provider not configured`)
  — keys live in the Hermes host process. All fan-out therefore goes through `tool_call`
  (`web_search_plus`), and the raw records are written by the researching subagent, not by a shell
  loop.
- **Degradation policy in force:** zero-result or erroring provider → recorded, not substituted;
  ≥ 3 providers failing one query → one reformulation, then *thin field* is recorded as a finding
  (not a tool failure). Wall on a public page → one `web_extract_plus(provider="firecrawl")`
  escalation.
- **Firecrawl key: resolved.** R-IMPL-4 reported no `FIRECRAWL_API_KEY` on the host; R-IMPL-1, -11,
  -13 and -14 all got results from firecrawl, and `~/.hermes/.env` does contain the key (checked
  2026-12-22). Six search providers are therefore effective. Firecrawl's *yield* is still the
  weakest: 0 results on one R-IMPL-1 angle, 19/20 off-topic on one R-IMPL-12 angle (dropped after
  the quality check), 0/3 on R-IMPL-5's academic queries — it is kept for breadth but its links are
  triaged, not trusted.
- **PDF reads are the main extraction failure.** `donsetch_fetch` on arXiv/ACL PDFs returned
  `Broken pipe` in 2 of 2 attempts in R-IMPL-5; the arXiv HTML view (`arxiv.org/html/<id>`) and the
  firecrawl escalation are the working substitutes. Reports record which route produced each
  primary-source number.
- **`keenable` cap confirmed across items:** 10 results per call on every angle in R-IMPL-2, -4,
  -5, -10 — the aggregate unique-URL counts are therefore not inflated by it.
