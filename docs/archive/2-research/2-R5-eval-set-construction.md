# 2-R5 — Eval-set construction: size, mix, labels, contamination (`R-IMPL-5`)

| Field | Value |
|---|---|
| Item | `R-IMPL-5` → `2-R5` |
| Roadmap § | `20-codex-engine-implementation-research.md` §5 round 20-16, §6 row R-IMPL-5 |
| Feeds | round `20-16` (exit: §J / Annex I.2 gates on the host; calibration beats baseline) and `20-19` (learning eval gates) |
| Date | 2026-12-22 |
| Status | complete |
| Evidence grade | strong for the statistics (closed-form + host probes + peer-reviewed IR evaluation literature); moderate for the labelling-cost and contamination checks (method from the LLM-contamination literature, no in-repo corpus yet to run them against) |
| Fan-out | providers used: brave, exa, parallel, keenable, tavily, firecrawl, research-fused, donsetch — queries: 7 angles · calls: 48 · results: 863 · unique URLs: 228 (recorded, lower bound) · pages read: 14 |
| Host probes | 6 run, 1 blocked (see §6) |

## 1. Verdict

The spec's 250-query set is the right *order* of magnitude but wrong in its split: with 70 semantic queries the `+8 points recall@10` gate of §25.8 cannot be decided at 80 % power unless the per-query difference sd σ_d ≤ 0.24, and a gate whose instrument cannot resolve its own threshold is not a gate. **Build a 500-query quality set** (160 fuzzy / 90 lexical / 250 semantic; cells 200, tools 140, packages 100, chains 60), **plus four frozen per-kind regression sets of 40**, and **calibrate `p_relevant` on ≥1,000 labelled (query, candidate) pairs** — which 500 queries × 12 judged candidates produces twice over. Labels should be *binary* ("this is the thing") for the gate and gates should be reported with a bootstrap CI and a measured σ_d, because at n=250 a single-system recall@10 estimate carries ±5.7 pts and a paired difference ±2.2–6.4 pts depending on σ_d; at 250 the gate needs σ_d ≤ 0.45 and at 500 σ_d ≤ 0.64. Synthetic queries are acceptable *if* the gold is human-judged: published evidence gives system-ordering agreement τ = 0.815 for synthetic queries with human judgments, but τ = 0.157 with sparse synthetic judgments. Contamination cannot be excluded for a pretrained embedder (no training-data access), so the design uses a **nonce-card control set** and a disjoint dev/test split instead of claiming decontamination. Confidence high on the arithmetic, moderate on label-cost and contamination engineering.

## 2. The research question

### 2.1 As posed by the roadmap

> **R-IMPL-5 — Eval-set construction**: how many queries, synthetic vs captured traces, inter-annotator agreement, contamination risk. *Why / what it changes:* the entire recall/language quality claim depends on it.

Round 20-16 deliverable, verbatim: "a **250–500 query eval set** and a per-kind frozen regression set; `codex eval`", with research: "the eval set construction (synthetic vs captured traces); chunk sizes on our card corpus; calibration data requirements."

### 2.2 What the question involves

| Sub-question | What answers it | Decision it moves |
|---|---|---|
| `Q5.a` How many queries for each gate, at what CI width and power? | Topic-set-size design arithmetic, applied to the spec's gates; host probe of Wilson/bootstrap widths and paired power | Fixes the count in §25.8 (250 → 500) and whether per-kind numbers are reportable |
| `Q5.b` Mix by query kind and record kind | Reconcile §25.8's 100/80/70 with §26.9's "200–500 per kind"; assign power where the gate is | Replaces the 100/80/70 split; defines per-kind floors |
| `Q5.c` Synthetic vs captured traces | What traces exist at 20-16 (none); evidence on LLM-generated queries and judgments | v1 is authored; defines the trace-capture lane and where synthetic is banned |
| `Q5.d` Label production and agreement | Kappa/α literature, host probe of CI widths at n and prevalence | Whether labels are 2-grade or 4-grade; how many are double-annotated |
| `Q5.e` Calibration data requirements | Isotonic/Platt fits vs calibration-set size; ECE estimator variance; band-boundary precision | Number of judged pairs before `p_relevant` can ship; isotonic vs Platt at small m |
| `Q5.f` Contamination risk and detection | n-gram, black-box and control-set methods; internal dev/test leakage | What `codex eval audit` checks; what is recorded as unverifiable |
| `Q5.g` Frozen regression sets and drift | Test-collection shelf life evidence; regression-gate practice; drift triggers | Size (40/kind), composition, re-audit cadence |

**Scope.** In scope: the recall/language-quality sets and their statistical justification. Out of scope: chunk-size measurement (separate item), the NL `IntentFrame` 200-query eval of 20-18 (same set can carry it, not designed here), and weights tuning (uses the dev split only).

## 3. Background

### 3.1 What the specification commits to

| Spec | Commitment | Tension found |
|---|---|---|
| `§25.8` | "A 250-query set, versioned in the repo: 100 fuzzy, 80 lexical, 70 semantic, each with the expected cell path(s). Built from the fixture corpus (§J)". Metrics recall@5, recall@10, MRR, median latency/route. Gate: "hybrid must beat BM25-only … proposed: +8 points recall@10 on the semantic subset"; "a route that does not clear its gate is not enabled by default"; "hybrid weighting is tuned on this set only" | Tuning *and* gating on one set is leakage; 70 semantic queries give ±10.5 pts |
| `§26.9` | "200–500 **real queries per kind** with judged answers, kept in the repo" | × 4 kinds = 800–2,000 queries, contradicting §25.8's 250 (already logged as C87-28) |
| `§26.10` | Recall@5 and nDCG@10 per kind; **end-to-end rate**; "failure cases are kept as tests (a query that returned `du` instead of `dust` stays in the set)" | No count given; the failure-case rule is the seed of the frozen sets |
| `§26.13` | Bands `strong ≥ 0.8`, `plausible 0.5–0.8`, `weak < 0.5` **on `p_relevant`**, "boundaries set on the evaluation set" | Needs precision at the boundary, i.e. pairs per band |
| `§26.4` | Calibration maps `(rrf_norm, top1_margin, signal_agreement, rerank_logit?) → p_relevant` by isotonic/Platt "fitted on the eval set" | Four features need more pairs than one |
| `§31.5` | `p_relevant` fitted on held-out pairs; "a model with a worse Brier score than the deterministic baseline is not adopted" | Requires a Brier comparison harness |
| `§31.9` | Learned change evaluated "on the frozen set and a counterfactual replay"; regression beyond a threshold rolls back | Defines the second consumer of the frozen sets |

Standing decisions the answer respects: no external daemon behind the model runtime, no Python at runtime (so `codex eval` is Rust, the probes here are research-side only), soft tiers.

### 3.2 State of the field

- **Topic set size design** is a solved methodology, not a matter of taste. Sakai's two methods (power-based and CI-based) take a variance estimate from past data and return *n*; his published tables make the trade-off concrete: for adhoc/web nDCG@10 with m=10 systems, α=.05, β=.20, a minimum detectable range of 0.10 needs **244 topics** (AP 281, Q 216) (Sakai, EVIA 2014, Tables 5–6, read 2026-12-22). Webber, Moffat & Zobel (CIKM 2008) introduced the incremental "add topics until power is met" procedure; Sakai's `n`–minD tables show for nDCG@10, m=10, α=.05, β=.20 the detectable range falling from ≈0.10 at n≈110 to ≈0.07 at n≈240 and flattening after — the dominance of the first 250 queries.
- **Power is now being taken seriously in NLP/LLM evals**: `sk-power` (LREC 2026) simulates power for paired comparisons and post-hoc analysis of >2,000 Open LLM Leaderboard comparisons found "many claimed improvements … are not statistically reliable" (LREC 2026, `2026.lrec-1.353`).
- **Benchmark construction and its biases.** BEIR (2021) documents the pooling trap with numbers: with the original pools `Hole@10` is 6.4 % (BM25) and 2.8 % (docT5query) but 14.4 % (ANCE) and 31.8 % (TAS-B) — dense retrievers find relevant documents nobody judged, because the pools were built lexically; annotating the holes (980 pairs in TREC-COVID) changed the results (BEIR §6). BEIR also deliberately mixes annotation strategies (crowd, expert, community) to avoid one bias dominating.
- **Synthetic queries and judgments.** Synthetic Test Collections for Retrieval Evaluation (SIGIR 2024, arXiv 2405.07767) on TREC DL 2023: synthetic queries with *human* judgments rank the 31 submitted systems at Kendall τ = 0.8151 versus real queries; fully synthetic (queries + GPT-4 judgments) τ = 0.8568; synthetic queries with *sparse* judgments τ = **0.157**. GPT-4 vs human judgments agree at Cohen κ = 0.24 (real queries) and 0.26 (synthetic) on the 4-grade scale. Synthetic queries are longer than real ones and have fewer relevant documents (77.9 vs 120.1 for GPT-4).
- **Source bias** is documented for LLM-*generated documents*: neural retrievers score them >30 % better than human-written equivalents, and re-rankers more so (arXiv 2310.20501). Its mirror (queries) is the bias our set is exposed to.
- **Calibration measurement.** ECE with M equal-width bins has a bias–variance trade-off set by bin population; static binning also suffers cancellation (over- and under-confidence in one bin) (Guo et al. 2017 §2; Nixon et al. 2019 §3.3–3.4, 2019-04). Nixon et al. recommend adaptive binning (rank correlation 0.59 vs 0.37 for even binning).
- **Isotonic regression's complexity** is now characterised sharply: on binary samples its worst-case degrees of freedom is (3/(4π²)^{1/3})·n^{2/3} (arXiv 2607.27301, 2026), i.e. 35 at n=250 and 55 at n=500 — so it fits noise at exactly the sample sizes we are considering.
- **Contamination**: n-gram overlap is the standard detector (OpenAI GPT-3 convention n∈[8,13]; EleutherAI's harness uses 13 and ships `should_decontaminate`), but the systematic study (arXiv 2411.03923) shows values of n > 8 produce false negatives across 13 benchmarks, and that "contamination detection is not assumed" — a developer-reported train-test overlap is the only complete answer (arXiv 2410.08385: only 9 of 30 models report it).
- **Test collections expire**: re-annotating TREC DL 2019, some systems "substantially degrade" with new judgments; 13 % of 800 sampled non-relevant documents change grade (77 % of those to grade 1) (arXiv 2502.20937, 2025). Fleiss κ over 4 grades is "near-random"; binary judgements agree better.
- **Agreement reporting**: report CIs, not point estimates; label prevalence widens kappa's interval (arXiv 2603.06865, 2026; Zapf et al. 2016).

## 4. Fan-out method and yield

| Provider | Calls | Results | Zero-result calls | Failures | Median latency |
|---|---|---|---|---|---|
| research (fused, `mode=research`) | 7 | 140 | 0 | 0 | 8,322 ms |
| brave | 7 | 138 | 0 | 0 | 266 ms |
| exa | 7 | 140 | 0 | 0 | 586 ms |
| parallel | 7 | 140 | 0 | 0 | 570 ms |
| keenable | 7 | 70 | 0 | 0 | 579 ms |
| tavily | 7 | 140 | 0 | 0 | 165 ms |
| firecrawl | 3 | 60 | 0 | 0 | 5,515 ms |
| donsetch_search | 3 | 35 | 0 | 0 | — |

Totals: 48 calls, 863 results, 228 unique recorded URLs (per-provider calls record the first 4–9 URLs, so this is a lower bound), **14 pages read**. Full log: `data/R5-fanout.jsonl`; roll-up `data/R5-fanout-summary.json`.

**Angles (7):** A1 pooling/test-collection construction · A2 dense-retrieval benchmark construction (BEIR/MTEB/MS MARCO/LLM queries) · A3 sample size and power · A4 calibration sample size (ECE, reliability diagrams, isotonic) · A5 contamination and leakage detection · A6 annotation agreement (κ, α, sample size) · A7 frozen regression sets and drift.

**Degradations taken, not hidden.** (1) *firecrawl*: 3/3 calls returned 20 results each but 16–18 were off-topic (bridge-scour PDFs, Google Scholar pages, Coursera, Merriam-Webster) — precision ≈ 0 on academic queries; dropped after angle 4 and recorded as a provider-quality finding, not a tool failure. (2) *keenable* caps at 10 per call. (3) `donsetch_search(intent="paper")` fell back to bravesearch (the paper vertical does not join when a hosted provider is configured) — results were mostly generic statistics pages for A3, better for A6. (4) `donsetch_fetch` returned `content.extract / Broken pipe` on all four PDFs tried; escalated once to `web_extract_plus(provider="firecrawl")`, which recovered Sakai EVIA 2014 and LREC 2026; Guo and Roelofs were read from ar5iv instead / dropped. (5) Springer's article page loops redirects in both tools. Field thinness: *none* for A3/A4/A6 (peer-reviewed literature is dense); **thin** for A7 — frozen-set practice exists only as vendor blogs and docs (MLflow, Langfuse, NVIDIA NeMo); no peer-reviewed source on "how many cases in a frozen regression set", so that number is derived here from power arithmetic and labelled modeled.

## 5. Findings

### 5.1 `Q5.a` — how many queries, and what the widths are

*Measured (host probes, `R5-probe-ci.json`, `R5-probe-power.json`).* Single-system proportion CI (Wilson, 95 %), half-width in points:

| p | n=70 | n=100 | n=125 | n=250 | n=500 |
|---|---|---|---|---|---|
| 0.50 | 11.4 | 9.6 | 8.6 | 6.2 | 4.4 |
| 0.70 | 10.5 | 8.8 | 7.9 | 5.7 | 4.0 |
| 0.80 | 9.3 | 7.8 | 7.0 | 4.9 | 3.5 |
| 0.90 | 7.2 | 6.0 | 5.3 | 3.7 | 2.6 |

Bootstrap on fractional per-query recall@10 (g gold items, hits~Binomial) agrees with the analytic figure within 0.5 pts (n=250, mean 0.75, g=1: 5.4 vs 5.4). A recall@10 estimate at n=250 is therefore a ±5–6 point statement; at n=500, ±4. Two systems differing by 3 points are indistinguishable at both sizes.

*Paired comparisons are what gates need*, and the binding quantity is σ_d, the sd of the per-query score difference: δ_MDE = (z_{.975}+z_{.80})·σ_d/√n = 2.80·σ_d/√n.

| σ_d | n=250 MDE (80 % power) | n=250 CI half-width | n=500 MDE | n=500 CI half-width | n for δ=0.08 at 80 % | n=70 MDE |
|---|---|---|---|---|---|---|
| 0.15 | 2.7 | 1.9 | 1.9 | 1.3 | 28 | 5.0 |
| 0.25 | 4.4 | 3.1 | 3.1 | 2.2 | 77 | 8.4 |
| 0.30 | 5.3 | 3.7 | 3.7 | 2.6 | 111 | 10.0 |
| 0.39 | 6.9 | 4.8 | 4.9 | 3.4 | 187 | 13.1 |
| 0.45 | 8.0 | 5.6 | 5.6 | 3.9 | 248 | 15.1 |
| 0.52 | 9.2 | 6.4 | 6.5 | 4.6 | 331 | 17.4 |

σ_d is not a free parameter, and it is larger than intuition suggests: a binary "gold in top-10" indicator at 0.70 vs 0.78 hit rate gives σ_d = 0.39–0.52 for per-query correlation ρ = 0.85–0.50 (host simulation on exact marginals: power for +8 pts is 30 %/21 %/16 % at n=70, 88 %/75 %/65 % at n=250, 99.7 %/97 %/93.5 % at n=500, for ρ = .85/.70/.50). Graded measures have lower σ_d — Sakai's tables imply σ_d ≈ 0.2–0.3 for nDCG@10/AP on TREC topics. **Therefore the +8 pt gate is decidable at n=70 only if σ_d ≤ 0.24, at n=250 if σ_d ≤ 0.45, at n=500 if σ_d ≤ 0.64** — and the spec's semantic subset of 70 sits on the wrong side of that line for any binary hit-rate formulation. This is the single most important number in the report: a pilot that measures σ_d is worth more than any prior guess about n.

### 5.2 `Q5.b` — the mix

The spec puts 40 % of the set on fuzzy, 32 % on lexical, 28 % on semantic (70 of 250). But the only quantified gate is on the semantic subset, and fuzzy/lexical effect sizes are large (a fuzzy route that resolves a path is right or wrong, not 8 points better), so power belongs where the gate is. The two spec statements also contradict each other: §25.8's 250 total vs §26.9's "200–500 per kind" (≥800 total). §26.9's number is not supportable: 2,000 queries × 12 judged candidates = 24,000 judgements, ≈40 h of labelling *per annotator*, and it buys nothing — at n=500 the MDE is already 3.1–4.9 pts, and Sakai's own tables show the marginal return collapsing past ~250.

*Recommendation:* one **500-query set**, weighted to the gate, with per-kind floors (matrix in §8.2: 160 fuzzy / 90 lexical / 250 semantic — the semantic subset alone is then as large as the spec's whole set). §26.9 should be amended to "≥125 per kind, floors by kind; 500 total", which satisfies its intent (no kind is under-measured) without an unjustifiable count.

### 5.3 `Q5.c` — synthetic vs captured traces

At 20-16 there are **no captured traces**: the daemon, the journal and `codex ask` do not exist yet. So the v1 set is necessarily *authored*: queries written against the fixture corpus (§J.2) and a real host corpus, gold chosen by the author and confirmed by a second reader. The literature supports this with a caveat: synthetic queries with human judgments preserve system ordering (τ = 0.815) and even GPT-4 judgments on synthetic queries do (τ = 0.857), but sparse "the seed document is the only relevant one" judgments collapse (τ = 0.157) — **never use sparse gold**. Two further constraints from the evidence: GPT-4-generated queries are longer and have fewer relevant documents than real queries (77.9 vs 120.1), and neural retrievers favour LLM-generated *text* by >30 %, so an LLM-written query that echoes the card's `desc` wording inflates the lexical/fuzzy arms. Rule: an LLM may *propose* phrasings, but (a) a human writes or rewrites the gold, (b) ≥30 % of semantic queries are written by someone who has not seen the target card's text, (c) a mechanical check rejects any semantic query sharing an 8-gram with its target's `desc`/`summary`.

Captured traces enter as a **second lane, not a replacement**: every confirmed miss in the journal (`codex ask` → wrong or empty card, user-visible) becomes a candidate frozen case (§26.10 already says failure cases are kept as tests). Target: by 20-19, half of each frozen set is trace-derived; the 500-query quality set stays authored and versioned so that scores remain comparable across releases.

### 5.4 `Q5.d` — labels and agreement

*Measured (`R5-probe-kappa.json`).* 95 % CI width of Cohen's κ (percentile bootstrap):

| π (relevant prevalence) | κ | n=100 | n=250 | n=500 | n=1000 |
|---|---|---|---|---|---|
| 0.5 | 0.6 | 0.30 | 0.19 | 0.14 | 0.10 |
| 0.2 | 0.5 | 0.42 | 0.26 | 0.19 | 0.13 |
| 0.1 | 0.5 | 0.57 | 0.36 | 0.25 | 0.18 |
| 0.05 | 0.6 | 0.74 | 0.47 | 0.33 | 0.23 |

Two consequences. First, κ on 250 double-annotated items is ±0.10 only if prevalence is balanced; on a candidate pool where ~10 % are relevant it is ±0.18, i.e. a reported κ = 0.55 is consistent with anything from 0.37 to 0.73 — report the interval, never the point (arXiv 2603.06865). Second, **grade granularity destroys agreement**: on 4-grade relevance, Fleiss κ over TREC DL 2019 re-annotation is "near-random" and binary judgments agree noticeably better; GPT-4 vs human agrees at κ = 0.24–0.26 on 4 grades. A 3- or 4-grade label set with a κ ≥ 0.6 target is not achievable. **Design: one binary label per pair — "this card is the thing the query asks for" (yes/no) — used for all gates; a 3-level convenience tag (strong/plausible/weak) is kept for analysis only and never gated.** Target: double-annotate 200 queries (2,400 pairs) and require the lower 95 % bound of κ on the binary label ≥ 0.50; where κ < 0.50 the item is ambiguous by definition and is rewritten or dropped — which raises the ceiling for later rounds.

### 5.5 `Q5.e` — calibration data requirements

*Measured (`R5-probe-calibration.json`, `R5-probe-calibration2.json`).* With a miscalibrated raw score (truth σ(1.6s), raw σ(0.5s), raw held-out ECE **0.149**), fitting on m pairs and evaluating on 5,000 held-out:

| m pairs | isotonic ECE (held-out) | isotonic Brier | Platt Brier |
|---|---|---|---|
| 125 | 0.066 ± 0.022 | 0.1765 | **0.1712** |
| 250 | 0.043 ± 0.012 | 0.1722 | **0.1691** |
| 500 | 0.040 ± 0.010 | 0.1715 | **0.1688** |
| 1,000 | 0.034 ± 0.009 | 0.1703 | **0.1685** |
| 2,000 | 0.025 ± 0.005 | 0.1691 | 0.1682 |
| 8,000 | 0.022 ± 0.004 | 0.1686 | 0.1682 |

Readings: (i) **m = 1,000 recovers ~77 % of the ECE gap** (0.149 → 0.034); m = 250 recovers 71 % but with 3× the run-to-run sd; below ~250 pairs the fit is unstable. (ii) **Platt is better than isotonic on Brier at every m < 2,000** and never worse — consistent with the n^{2/3} degrees-of-freedom result (35 levels at n=250, 55 at 500, of which many are noise). Recommendation, contradicting nothing in §26.4 (which allows "isotonic/Platt"): **Platt (1-D logistic on `rrf_norm`) until m ≥ 2,000, isotonic only above that**, and refit on ≥1,000 pairs. (iii) With an already-calibrated score, isotonic *adds* ECE (probe 2a: 0.019 raw vs 0.040 at m=500) — so a **no-calibration baseline must be in the harness** and §31.5's "worse Brier than the deterministic baseline is not adopted" applies to the calibrator itself. (iv) The ECE *estimator* at 15 equal bins has sd 0.017 at n=250 (16.7 pairs/bin) and 0.015 at n=500 → **ECE differences below ≈0.03 are noise**; use adaptive bins or report ECE with its interval.

The link from queries to pairs: 500 queries × 12 judged candidates = **6,000 pairs**, two thirds relevant-ish → 1,000–2,000 pairs, which is the isotonic threshold. Below 250 queries (3,000 pairs) the design would be marginal on every front.

Band boundaries (§26.13): to assert "strong ⇒ precision ≥ 0.8" with a ±0.05 interval needs 246 pairs *in that band*; if the strong band holds 20 % of returned pairs, that is ≈1,200 pairs in the band, i.e. the full 6,000-pair judged pool. This is the second reason the set cannot be 250 queries.

### 5.6 `Q5.f` — contamination

Three distinct risks, only two testable:

1. **Pretraining contamination of the embedder** (jina-code or EmbeddingGemma saw code and text before we indexed it). *Not verifiable*: no training-data access, and the developer-report norm is met by 9 of 30 models (arXiv 2410.08385). What is available: black-box tests (membership inference, canary strings) — both characterised as "quite limited at present" in the same paper. The design accepts this as a residual and *bounds* it rather than denying it: build a **nonce-card control set** (40 cards with invented names and descriptions containing a random token, e.g. `zorvath-3f9c`) that no model can have memorised, and report recall@10 on the real set *and* on the nonce set. A large gap is the measurable size of everything that is not generalisation.
2. **N-gram leakage between eval queries and the indexed text.** Testable. Use n = 8: arXiv 2411.03923 finds values above 8 produce false negatives across 13 benchmarks, while the GPT-3 convention used 8–13. Check every semantic query against its target card's `desc`/`summary` and the synonym table; apply to lexical/fuzzy queries only as a report (those *are* supposed to overlap).
3. **Our own leakage.** Right now §25.8 tunes weights *and* reports the gate on the same 250 queries — a train-on-test bias that will make the +8 gate unfalsifiable. Fix: fixed `dev`/`test` split by query id (60/40 within each route×kind cell), weights and band boundaries fitted on `dev`, gate reported on `test`, both printed. Plus a hash check that no `test` query appears in the tuning log, the failed-run log, or the prompt templates.

### 5.7 `Q5.g` — frozen regression sets and drift

A frozen regression set is a **unit-test suite, not a sample**: its gate is "no case regresses", so the arithmetic is McNemar-like and small sets only catch gross damage. Concretely 40 cases per kind: an (query, expected top-1 card, must-not-return card) triple, drawn 50/50 from authored adversarial cases and captured trace failures. At n=40 only a 15–17 point drop is detectable statistically (σ_d=0.39 → MDE 17 pts), which is why the *per-case* gate must be absolute: a case that passed at release N must still pass at N+1, and any flip is a review item even if the aggregate rate is unchanged. That is also how `du` vs `dust`-class failures (§26.10) stay fixed — they can't be averaged away.

Drift is real and quantified: TREC DL 2019 re-annotation shows systems degrading on new judgments and 13 % of sampled non-relevant documents changing grade (arXiv 2502.20937). Our corpus drifts for a stronger reason: it is the user's own machine, so a card's `desc` or a config's content changes. Policy: re-audit 10 % of the 500 (50 queries) every 6 months, on any chunker version change, and on any embedder change; **>5 % label flips triggers a full re-judge**; every reported number carries the eval-set version and index namespace, per §25.8's "numbers are recorded with the index version".

## 6. Try-outs and evaluation

| # | Try-out | Method | Result | Verdict | Artifact |
|---|---|---|---|---|---|
| 1 | Recall CI at n | Wilson 95 % half-width for p ∈ {.5…9}, n ∈ {70…500}; bootstrap check on fractional recall@10 | ±10.5 pts at n=70, ±5.7 at 250, ±4.0 at 500 (p=.7) | accept; 250 is a ±6-point instrument | `data/R5-probe-ci.json` |
| 2 | Paired gate power | Closed-form MDE table by σ_d; McNemar simulation on a Gaussian copula with exact marginals (ρ ∈ {.5,.7,.85}) | n=250: MDE 2.7–9.2 pts; binary hit-rate gate at ρ=.5 needs n=331 for 80 % power at +8 pts | accept; σ_d must be measured, not assumed | `data/R5-probe-power.json`, `R5-probe-power-sim.json` |
| 3 | Calibration size | Isotonic (PAVA, numpy) and Platt (IRLS) on m ∈ {125…8000}, 5,000 held-out, miscalibrated and calibrated raw scores | m=1,000 → ECE 0.034 from 0.149; Platt ≤ isotonic on Brier for m<2,000; isotonic adds ECE when raw is already calibrated | accept; use Platt until m≥2,000 | `data/R5-probe-calibration.json`, `R5-probe-calibration2.json` |
| 4 | Kappa CI vs n, prevalence | Multinomial two-rater draws, percentile bootstrap | ±0.19 (n=250, π=.5, κ=.6); ±0.36 (π=.1); ±0.47 (π=.05) | accept; double-annotate ≥200, binary labels | `data/R5-probe-kappa.json` |
| 5 | Iso degrees of freedom | Arithmetic from (3/(4π²)^{1/3})n^{2/3} (arXiv 2607.27301) | 35 levels at n=250; 55 at 500; 88 at 1,000 | accept; explains probe 3 | in `R5-probe-calibration.json` (`iso_dof_bound`) |
| 6 | Nonce-card recall differential | Requires built index + nonce cards | **blocked**: index does not exist until 20-16 builds it | run at 20-16 exit; expected ≤30 min | — |

Reproduce (numpy only; scipy absent on host; seeds 20261222/20261223/20261224): `data/R5-probe-script-ci-cal-kappa.py` → `R5-probe-ci.json`, `R5-probe-calibration.json`, `R5-probe-kappa.json`; `data/R5-probe-script-cal2.py` → `R5-probe-calibration2.json`; `data/R5-probe-script-power.py` → `R5-probe-power.json`; `data/R5-probe-script-power-sim.py` → `R5-probe-power-sim.json`.

## 7. Observations

- **The spec's two counts are both defensible in isolation and incompatible together**; whoever builds 20-16 will otherwise pick one at random. §26.9's "200–500 per kind" would consume ~40 h of labelling to answer a question already settled at 250.
- **The gating risk is not the count but the absence of a variance estimate.** Sakai's method needs σ̂² from prior data or a pilot; a team that fixes n=250 without a σ_d number has no way to know whether its gate is decidable. The cheapest fix is one day of pilot: run BM25-only on 50 dev queries, compute σ_d for the difference, plug into the table of §5.1.
- **End-to-end rate (§26.10) is the metric most likely to be reported without a CI**, being a proportion like any other: at n=250 it is ±4.9 pts at 80 %.
- **Same set, three consumers.** The 500 queries can carry the recall gates, the `p_relevant` calibration pairs, and the 20-18 NL schema-valid rate (each of the 500 has an intent, a target card and a chain) at no extra authoring cost if the schema is designed for it from the start. Conversely, splitting into three sets of 200 would give each a ±8 pt instrument.
- **firecrawl's precision on academic queries was the worst of six providers** (mean latency also 10× tavily's). Not a reason to remove it from the router — the queries that failed were not its strength — but no eval-design evidence should rest on it.

## 8. The design to execute

### 8.1 What is built

| Artifact | Count | Purpose |
|---|---|---|
| **E1 quality set** | 500 queries, 6,000 judged pairs | gates of §25.8/§26.10, calibration of `p_relevant`, band boundaries |
| **E1-dev / E1-test** | 300 / 200 (fixed split by query id, stratified by cell) | tune on dev, report gates on test |
| **E1-nonce control** | 40 cards, 80 queries | contamination bound (§5.6) |
| **E2 frozen sets** | 4 kinds × 40 cases = 160 | per-kind regression gate, zero-flip policy; 50 % trace-derived by 20-19 |
| **E2-adversarial** | 8 of each 40 | known failures (`du` vs `dust`), near-miss siblings, flag typos, path dialects |

### 8.2 E1 mix (query shape × record kind)

| | fuzzy | lexical | semantic | total |
|---|---|---|---|---|
| cell | 70 | 30 | 100 | **200** |
| tool | 45 | 30 | 65 | **140** |
| package | 35 | 15 | 50 | **100** |
| chain | 10 | 15 | 35 | **60** |
| **total** | **160** | **90** | **250** | **500** |

Rationale: semantic gets 250 — the +8 pt gate lives there and this is the only block whose size was derived from a power number, not a preference (MDE 7.7–8.0 pts at n=250 for σ_d 0.39–0.45 at 80 % power, matching Sakai's 244 topics for nDCG@10, m=10). It also makes the block equal to the spec's whole original set, so no comparison of old and new numbers is confounded by block size. Cells get 200 because most of the corpus is cells and the calibration curve is dominated by cell candidates; lexical drops to 90 because no lexical gate is quantified (BM25 is the baseline the hybrid must beat, not a gate subject); chains get 60 because no numeric gate is attached and 60 still yields per-kind numbers with honest ±12 pt intervals. If the pilot measures σ_d > 0.45 on the semantic block, add 100 queries there (total 600, version v1.1) **before** the gate is first declared.

### 8.3 Expected 95 % CI half-widths for the spec's gates

| Gate / quantity (spec §) | Statistic | n=250 | n=500 | Decidable? |
|---|---|---|---|---|
| hybrid vs BM25, +8 pts recall@10, semantic block n=250 (§25.8) | paired diff, σ_d=.25 / .39 / .52 | ±3.1 / ±4.8 / ±6.4; MDE 4.4 / 6.9 / 9.2 | — | yes if σ_d≤.45; pilot decides |
| recall@10 per kind (§26.10), p=.70 | proportion | ±5.7 | ±4.0 | level only; 3-pt differences invisible |
| recall@5 per kind, p=.60 | proportion | ±6.0 | ±4.3 | same |
| nDCG@10 per kind, mean .45, per-query sd .30 | mean | ±0.037 | ±0.026 | relative ordering only |
| end-to-end rate (§26.10), p=.80 | proportion | ±4.9 | ±3.5 | differences ≥7 pts at 250 |
| band boundary accuracy, "strong ⇒ ≥0.8" (§26.13) | precision in band | ±5.0 (246 pairs needed) | ±3.5 | needs the full 6,000-pair pool |
| ECE, 15 bins (§31.5) | estimator | ±0.033 | ±0.030 | differences <0.03 are noise |
| κ, double-annotated pairs (§5.4), π=.1 / .5 | agreement | ±0.18 / ±0.10 | ±0.13 / ±0.07 | report interval, always |
| per-kind subset of 60 | proportion | ±12 | ±8.8 | descriptive only |
| any block at the old spec size (n=70) | proportion | ±10.5 | — | **gate not decidable** (needs σ_d≤.24) |

### 8.4 How labels are made

1. Author writes query, picks gold card(s) and 2 distractors from the fixture corpus; `eval.jsonl` row: `{id, route, kind, text, gold[], negatives[], rationale, author, author_saw_card_text}`.
2. Pullback: run the current index for the query, take top-10, add to the candidate pool → **12 pairs per query**.
3. Judge each pair binary (`relevant`), independently, no auto-fill; 200 queries (2,400 pairs) are judged by two people.
4. Adjudicate: disagreements resolved by a third read; if still ambiguous, the query is rewritten or dropped and replaced (replacement keeps the cell count).
5. Compute κ on the binary label with a bootstrap interval and publish both; if the lower bound < 0.50, stop and fix guidelines before proceeding.
6. Freeze: `eval/v1/` with a SHA-256 manifest; every reported number records `{eval_version, index_namespace, model_id, date}`.

**Prohibited:** LLM judgments as gold; sparse gold (only the seed document relevant); labels copied from the retriever's own output; tuning on anything but the dev split.

### 8.5 Contamination checks (`codex eval audit`, exit non-zero on failure)

| Check | Rule | Basis |
|---|---|---|
| C1 string overlap | no semantic query shares an 8-gram with its gold card's `desc`/`summary`; lexical/fuzzy reported only | arXiv 2411.03923 (n>8 false negatives); EleutherAI harness |
| C2 split integrity | no `test` query id in dev, tuning log, prompt templates or failure log; hash set comparison | §25.8 leakage finding |
| C3 nonce differential | recall@10(nonce) reported beside recall@10(real); gap > 15 pts flagged in the release note | model of memorisation, marked heuristic |
| C4 embedder provenance | record model id, revision, dim, quant, namespace; refuse a gate report without it | §25.4 D14 |
| C5 pretraining overlap | **cannot be verified**; recorded as a stated residual in every gate report | arXiv 2410.08385 |

### 8.6 Frozen regression sets and drift

Per kind: 20 authored + 20 trace-derived (authored-only at v1); 8 adversarial inside the authored half. Gate: **zero pass→fail flips**; anything else is a review, never averaged. Re-audit 10 % (50 queries) every 6 months, on chunker change, and on embedder change; >5 % label flips ⇒ re-judge all 500 and bump the version.

### 8.7 Build cost

| Task | Hours |
|---|---|
| Query authoring (500 × ~1.5 min, two authors) + review pass | 12.5 + 4 |
| E2 authoring (160 cases) + 32 adversarial cases | 3 + 5 |
| Judging 6,000 pairs at ~6 s | 10 |
| Second annotator on 2,400 pairs | 4 |
| Adjudication (~300 disagreements at ~60 s) | 5 |
| `codex eval`: JSONL schema, runner, bootstrap CI, per-kind report, gate exit codes (Rust) | 16 |
| `codex eval audit` (C1–C5) | 6 |
| Variance pilot (σ_d from 50 dev queries) + power note | 4 |
| **Total v1** | **≈ 69 h** (≈48 h wall-clock with two annotators in parallel) |
| Recurring: 10 % re-audit + re-freeze | ≈2 h per cycle, twice a year |

### 8.8 Acceptance for 20-16

(1) `eval/v1/` frozen, 500 rows, 6,000 judged pairs, manifest committed. (2) κ lower bound ≥ 0.50 on 2,400 double-judged pairs. (3) `codex eval` prints per-cell recall@5/10, nDCG@10 with bootstrap CIs on the **test** split, plus end-to-end rate. (4) The +8 pt semantic gate decided at 80 % power on the reported σ_d — or the gate threshold amended in writing with the σ_d that justified it (Sakai's rule: amend, never quietly relax). (5) Calibration fitted on ≥1,000 dev pairs, Brier reported against the no-calibration baseline and against Platt, ECE with its interval. (6) 4 × 40 frozen sets, zero-flip gate wired into CI. (7) Nonce differential reported.

## 9. Suggestions

1. **S1 — 500-query E1 with the §8.2 matrix** (days) — implies §25.8 rewritten: count, mix, dev/test split, CI requirement; §26.9's "200–500 per kind" replaced by "≥125 per kind, 500 total".
2. **S2 — Mandatory variance pilot before any gate is declared** (hours) — implies §25.8 gains a sentence: σ_d estimated on 50 dev queries; the gate threshold and the n recorded together; §I.2 unchanged.
3. **S3 — Binary gold label, 3-level tag analysis-only; κ interval published** (hours of guideline work) — implies §26.10/§26.13: labels are binary; band boundaries derived from measured precision, not asserted.
4. **S4 — Platt until 2,000 pairs, isotonic above; no-calibration baseline in the harness** (hours) — implies §26.4 wording "isotonic/Platt" → "Platt for m<2,000, isotonic above; refit at m≥1,000" and §31.5 Brier baseline applies to the calibrator.
5. **S5 — `codex eval audit` with the C1–C5 table; nonce control set** (days) — implies a new clause in §25.8 (audit verb, exit non-zero) and a sentence in §26.13 that a gate report without the nonce differential is incomplete.
6. **S6 — Frozen sets as unit tests, zero-flip gate, trace lane from 20-16** (days) — implies §26.10's "failure cases are kept as tests" becomes a specified 4 × 40 format with the 20-19 trace-refill policy; §31.9's "frozen set" refers to it by name.
7. **S7 — Re-audit cadence and the 5 % flip threshold** (hours) — implies §25.8 gains an eval-set version lifecycle, tying numbers to `{eval_version, namespace}`.

## 10. Summary

- A 500-query E1 (160/90/250 by route; cells 200, tools 140, packages 100, chains 60) is the smallest set that decides the spec's own +8 pt gate and calibrates `p_relevant`; 250 is a ±6-point instrument placed on the gate itself, while the spec's 70-query semantic subset could not decide the gate at all.
- Paired gates hinge on σ_d, not n: +8 pts needs n = 187 at σ_d=0.39, 77 at 0.25, 28 at 0.15 — so a one-day variance pilot precedes the count.
- 6,000 judged pairs (500 queries × 12 candidates) is the right unit; isotonic needs ≥1,000–2,000 pairs to beat raw scores and Platt beats it below that; ECE differences under 0.03 are noise.
- Binary labels only (4-grade agreement is near-random in TREC re-annotation); κ interval on 200 double-judged queries is the reporting standard.
- Synthetic queries acceptable with human gold (τ=0.815), never with sparse gold (τ=0.157); captured traces are a second lane, empty at v1.
- Pretraining contamination is unverifiable; bound it with a nonce-card control set, split dev/test, and an 8-gram audit. Tuning and gating on one set, as §25.8 currently reads, is the leakage that must be removed first.

## 11. Conclusion

Position: adopt the 500-query E1 and 4 × 40 frozen sets of §8, make the variance pilot mandatory, and demote grade granularity to analysis-only. Confidence: high on the statistical design (closed-form + host probes + peer-reviewed IR evaluation methodology), moderate on labelling hours (estimated, not yet measured) and on the nonce-card test (a design, not yet a measurement). What would change the position: a pilot σ_d below 0.20 on the semantic subset would let n fall to ~250 with the semantic subset at 100–125; a κ below 0.50 on the binary label after guideline tuning would mean the *queries* are ambiguous rather than the assessors, and would force query rewriting before any count matters; a corpus of captured traces larger than 2,000 journal-confirmed misses by 20-19 would make the frozen sets trace-dominant and free authoring hours for E1 growth.

## 12. Sources

**Primary — spec and repo.** `docs/1-specification/codex-engine-spec-v2.6.md` §25.8, §26.3–4, §26.9–10, §26.13, §31.5, §31.9, Annex I.2, Annex J.1–J.2 (read 2026-12-22). `docs/3-implementation/20-codex-engine-implementation-research.md` §5 round 20-16, §6 R-IMPL-5. `docs/1-specification/02-research/model-pipeline.md` and `nl-chain-core-prior-art.md` (eval-set size not previously measured; only labelling cost ≈ 300–500 items noted).

**Primary — methodology and measurements.** Sakai, *Topic Set Size Design with Variance Estimates from Two-Way ANOVA*, EVIA 2014 — PDF read 2026-12-22 (Tables 5–6; n–minD tables). Sakai, *Topic set size design*, Springer 2015 (title/abstract; redirect wall on full text). Webber, Moffat & Zobel, POSTER/Bootstrap power paper, 2005 — and the 1998 "How reliable are the results…" DOI (title only, secondary). Basile et al., *How Many Samples Do We Need? A Toolkit for Power-Aware Evaluation Design*, LREC 2026 (`2026.lrec-1.353`) — read 2026-12-22. BEIR (`arXiv:2104.08663v4`) §6 annotation-selection bias, Hole@10 numbers, TREC-COVID 980 pairs — read 2026-12-22. Thakur et al. BEIR as published 2021-04-28. *Synthetic Test Collections for Retrieval Evaluation* (`arXiv:2405.07767`) τ = 0.8151 / 0.8568 / 0.157, κ = 0.24/0.26 — read 2026-12-22. *Variations in Relevance Judgments and the Shelf Life of Test Collections* (`arXiv:2502.20937`) 13 % grade change, near-random Fleiss κ — read 2026-12-22. Guo et al. 2017 (`1706.04599`) §2 ECE/reliability definition — read 2026-12-22. Nixon et al. 2019 (`1904.01685`) §3.3–3.4 bias–variance, adaptive binning 0.59 vs 0.37 — read 2026-12-22. *An analysis of binary isotonic regression* (`arXiv:2607.27301`) degrees of freedom — read 2026-12-22. Zapf et al. 2016, BMC Med Res Methodol (PMC4974794) kappa/α CIs — read 2026-12-22. *Counting on Consensus* (`arXiv:2603.06865`) report CIs — read 2026-12-22. *Evaluation data contamination in LLMs* (`arXiv:2411.03923`) n>8 false negatives — read 2026-12-22. *Language model developers should report train-test overlap* (`arXiv:2410.08385`) 9/30 models — read 2026-12-22. EleutherAI lm-evaluation-harness `docs/decontamination.md` (n=13, GPT-3 convention 8–13) — read 2026-12-22. *Neural Retrievers are Biased Towards LLM-Generated Content* (`arXiv:2310.20501`) >30 % source bias — read 2026-12-22.

**Secondary (titles only, no load-bearing numbers).** *How Many Crowd Workers Do I Need?* TOIS 2023 (`10.1145/3597201`). Koo & Li / ICQE22 kappa-variance note. MLflow, Langfuse, NVIDIA NeMo docs on regression gates. *Train-Induced Bias Toward LLM-Generated Content in Dense Retrieval* (`arXiv:2602.10833`). Vendor blogs on frozen sets (stackoverflow.blog 2026-10-07) — A7 field thinness noted in §4.

## 13. Proposed change list

| Target | Change |
|---|---|
| spec §25.8 | 250 → 500 queries; mix 160/90/250; dev/test split; CI + σ_d required with every gate number; "tuned on this set only" → "tuned on the dev split, gated on test" |
| spec §26.9 step 4 | "200–500 real queries per kind" → "≥125 per kind, 500 total, versioned; binary gold labels" |
| spec §26.4 | "isotonic/Platt" → Platt for m < 2,000, isotonic above; refit on ≥1,000 pairs |
| spec §26.10 | add frozen-set format (4 × 40, zero-flip gate) and the eval-set version lifecycle |
| spec §26.13 | band boundaries from measured precision in band (246 pairs/band); binary labels; nonce differential in every gate report |
| spec §31.5 | Brier baseline applies to the calibrator itself, not only the ranker |
| roadmap round 20-16 | exit criterion gains: `eval/v1` frozen, κ lower bound ≥0.50, σ_d pilot recorded, `codex eval audit` green |
| register | new row: eval-set version and audit rule (owner: 20-16) |
