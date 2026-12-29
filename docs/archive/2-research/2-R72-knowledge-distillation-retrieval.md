# 2-R72 — Knowledge distillation, distillation for retrieval, knowledge retrieval: three-line research pass and pipeline reorganisation

| Field | Value |
|---|---|
| **Item** | Task 2-R72 — deep multi-provider research on three lines: (A) knowledge distillation from manuals/documentation into grounded descriptions, (B) distillation *for* retrieval (knowledge → retrievable units/queries/indexes), (C) knowledge retrieval in the runtime; translated into concrete pipeline recommendations |
| **Status** | complete — research only; no code change; parallel to 2-R71 (GPU pilot), no local compute run |
| **Basis** | protocol 26 (lingual kinds, P-\\*-v1/v2, ling-gate-v1.2), protocol 28 (claim ledger), protocol 29 (routines/intents), protocol 27 (docs corpus), 2-R47 (embedding study: unit texts C0/O2/D2/E0/K0, tier numbers, reranker measurements), 2-R67/2-R68/2-R69 (gate calibration and produce pilots), 2-R70 (ultra card marathon), 2-R63 (claim ledger) |
| **Artifacts** | `docs/2-research/data/program-surface/KDR-sources.json` (142 sources, every source with title, authors, year, venue, URL, key claim), `KDR-findings.json` (17 findings, 15-item verdict, 10 proposals, rejected list, open questions, state snapshot) |
| **Fan-out** | `web_search_plus(mode=research, count=20)` × 8 query angles (auto-routed exa/tavily/brave), 2 `donsetch_search` calls (code, paper), arXiv API: ~140 ids in 5 batches + 40 search queries → 124 distinct papers; 142 sources registered (61 A / 49 B / 33 C, overlapping) |
| **Date** | 2026-12-26 |
| **Evidence grade** | strong for the direction of the field (3 lines, 124 papers, 2020–2026 with 2015 foundation); moderate for transfer to our numbers (no local measurement in this round — that is 2-R71's job) |

---

## 1. Verdict — the 15 findings that matter for us

**Verdict first.** The field confirms the shape of our pipeline (anchor → grounded text → post-hoc gate) and points to four places where we can still gain: the *evidence pack* (context plan), a *semantic second opinion* on support instead of overlap alone, *contextual + vocabulary-constrained synthetic queries* for retrieval, and an explicit *sufficiency/abstention gate* at runtime. It also says clearly what not to build (semantic chunking, chunk-level KV caches, GraphRAG summarisation for fact lookup, online rerankers). And it says that our ultra-marathon output is the correct distillation corpus for a 4B student — the capacity-gap law puts the optimal teacher for a 4B model in the 10–40B range, not at a 200B API model.

| # | Finding | Evidence | Action | Conf. |
|---|---|---|---|---|
| 1 | **Support checking has a ceiling.** Best sub-1B fact-checkers score 65–69% accuracy on LLM-AggreFact (MiniCheck-Roberta-L 68.8, HHEM-2.1-Open 67.1, AlignScore-large 65.2); SummaC 74.4% balanced acc.; MiniCheck reaches GPT-4-level at ~400× lower cost [S041], [S055], [S006], [S027] | [S041][S055][S006][S027][S046] | G-L2 is a precision proxy: a fail is evidence of paraphrase, not of invention; add an opt-in semantic checker for calibration | high |
| 2 | **Citation quality is a retrieval property.** ALCE: best systems lack complete citation support ~50% of the time on ELI5; 2025 G-Cite vs P-Cite study: retrieval dominates attribution, post-hoc citation is the recommended paradigm [S023], [S053] | [S023][S024][S053] | Keep anchor+prompt+gate; spend effort on anchors, not on longer prompts | high |
| 3 | **Atomic claims are the verification unit** (FActScore auto estimator <2% error; SAFE 76% win vs humans, >20× cheaper) [S025], [S040] | [S025][S040][S052] | Emit 1–3 atomic claims per asset, tied to the anchor span; gate on claim support | high |
| 4 | **Middle of the context is lost** (U-shape); 20× prompt compression is possible [S028], [S029] | [S028][S029][S030] | Anchor first, fields as lines, ≤3 related claims, ≤~450 tokens, no examples before the anchor | high |
| 5 | **Small models are built by distillation.** Gemma 2 2B/9B trained with KD [S037]; Gemma 3 distilled [S047]; capacity-gap law: optimal teacher scales with student [S019]; KD helps when the teacher knows what the corpus does not [S056] | [S037][S047][S019][S056][S057] | Ultra 35B-A3B is the right teacher for 4B; distil where 4B fails and ultra passes | medium |
| 6 | **Grammar fixes form, not meaning.** Constrained decoding takes schema validity from 78.6–92.9% to 100% at 0.6B–4B, semantic failures remain; schema-key wording steers content [S058], [S059] | [S058][S059][S054][S060] | Keep grammar; put vocabulary in field names; G-L4 remains the semantic gate | high |
| 7 | **Judges are biased toward their own output** (>80% human agreement but position/verbosity/self-preference) [S032], [S042] | [S032][S042][S033][S035] | Never let the producing model judge; use a small NLI model or another family | high |
| 8 | **Dedupe and closed-world** are the same idea as support against a trusted source [S007], [S025] | [S007][S025] | Keep G-L3/G-L5; extend cross-family dedupe to doc pages only | medium |
| 9 | **Contextual chunk headers are the cheapest big retrieval win**: −35% / −49% / −67% failed retrievals@20; independent replication pass@5 80.9→88.4% [S044], [S109] | [S044][S098][S109] | Test a contextual unit text X1 ("program – kind – section – subject: text") on the 2-R47 bench | med-high |
| 10 | **Synthetic queries are the query-side distillator** (doc2query/InPars/Promptagator/Query2doc); large doc2query hallucinates terms, small does not [S082] | [S062][S082][S073][S074][S083][S101] | Closed-world vocabulary query generation, 3–5 per unit; reject any out-of-vocabulary term | medium |
| 11 | **The reranker is distilled into the embedder, not run at query time** (margin-MSE, TAS-B, ColBERTv2, NV-Retriever 60.9 BEIR, listwise KD 2025) [S064], [S087], [S102] | [S064][S087][S102][S103] | Only after the docs job: top-30 pools → reranker scores → LoRA Qwen3-Embedding-0.6B | medium |
| 12 | **Structure-first units beat semantic chunking**; simple structure-preserving retrieve (DOS RAG) matches complex pipelines [S095], [S106] | [S095][S106][S090][S091] | Keep block/span units; graph for resolution; reject semantic chunking and GraphRAG summaries for fact lookup | med-high |
| 13 | **Structured lookup beats both RAG and long-context for our job**; RAG ≈ LC when inputs match, RAG far cheaper [S124], [S125] | [S124][S125] | Keep intent → resolve → vendored text; 8K long-context only as a doc-page fallback | high |
| 14 | **Abstention is the weak point.** Adding context makes models overconfident; large models answer wrongly rather than abstain on insufficient context; salience-guided abstention +2–10% answer precision; reasoning tuning degrades abstention 24% [S136], [S126], [S132] | [S126][S132][S127][S136] | Sufficiency gate in `retrieve.py`; 20 unanswerable cases in the 71-case set; report correct-abstention rate | med-high |
| 15 | **Tool/intent retrieval is a different distribution**: strong IR models fail on ToolRet; BM25 NDCG@5 0.853 > dense 0.834 at router latency [S133], [S140] | [S133][S140] | Separate lexical-first intent index over protocol 29 verbs and 31 capability classes | medium |

*(KV-cache prefix reuse is finding F17 in the JSON: our −73% is consistent with the field's 8–60× latency numbers for shared prefixes [S120]; keep the invariant prompt prefix, reject chunk-level KV caching at our scale [S134], [S139].)*

---

## 2. Method and yield

| Angle | Call | Providers (auto-routed) | Results |
|---|---|---|---|
| A · citations & attribution | `web_search_plus(mode=research, count=20)` | exa, tavily | 20 |
| A · hallucination detection | `web_search_plus(mode=research, count=20)` | tavily, exa | 20 |
| B · contextual retrieval | `web_search_plus(mode=research, count=20)` | brave, exa | 20 |
| B · reranker→embedder distillation | `web_search_plus(mode=research, count=20)` | brave, exa | 20 |
| C · KV cache reuse | `web_search_plus(mode=research, count=20)` | exa, tavily | 20 |
| A/C · distilling into small models | `web_search_plus(mode=research, count=20)` | brave, exa | 20 |
| C · RAG vs LC, abstention | `web_search_plus(mode=research, count=20)` | brave, exa | 20 |
| C · tool/intent retrieval | `web_search_plus(mode=research, count=20)` | brave, exa | 20 |
| grammar engines (code) | `donsetch_search(intent=code, max_results=6)` | bravesearch | 6 |
| reranker distillation (paper) | `donsetch_search(intent=paper, max_results=8)` | bravesearch | 8 |
| papers | arXiv API `id_list` (5 batches, ~140 ids) + 40 search queries | arXiv | 124 distinct papers registered (metadata from the API) |

142 registered sources: 61 line A, 49 line B, 33 line C (a source can serve two lines). 124 arXiv papers (metadata fetched from the API, not from memory) + 18 web/benchmark/blog/docs/code sources. Limits: research-mode calls were auto-routed (2–3 providers each, not a six-provider broadcast); web claims come from search passages except where the abstract, appendix PDF or API metadata was read; most venue strings for pre-2024 papers are the arXiv comment when no journal ref existed. No local probe (§6 of the protocol template is empty by design — 2-R71 owns measurement).

---

## 3. Line A — Knowledge distillation from documents into grounded descriptions

### 3.1 What the field says

| Source (year) | Claim | Bearing on us |
|---|---|---|
| Hinton 2015 [S001]; DistilBERT 2019 [S002] | Soft-target KD; 40% smaller, 60% faster student keeps 97% of GLUE | The frame; not applied to text produce directly |
| Gemma 2 (2024) [S037]; Gemma 3 (2025) [S047] | 2B/9B trained with KD, not NLL; Gemma 3 family distilled | The 2B–4B class we run is *made* by distillation; SFT from a local teacher is a mainstream recipe, not a hack |
| Capacity-gap law (ACL 2025) [S019] | Optimal teacher ≈ linear in student size (<3B); a much larger teacher can hurt | A 4B student wants a ~10–40B teacher: our 35B-A3B ultra, not an API giant |
| KD in post-training (2026) [S056]; IOA (ICLR 2026) [S057] | KD helps when the teacher has what the corpus lacks; staged curriculum retains 94.7% at <1/10 params | Ultra data adds the *annotation* the manuals lack; stage by kind |
| Fine-tune-CoT 2023 [S008]; Distil step-by-step 2023 [S017]; Orca 2023 [S018]; Magpie 2024 [S036]; Self-Instruct 2023 [S009]; STaR 2022 [S010] | Rationale/explanation data from a large model transfers reasoning to small students (770M T5 beating 540B on some tasks) | Our `reasons`/rationale fields (P-knob, aspects) are the same lever |
| Local scoring for data selection (2025) [S051] | "Student-natural" selection fails across teachers; score steps locally | Select teacher rows by gate + step quality, not by low student loss |
| SummaC 2022 [S006]; FactCC 2019 [S003]; AlignScore 2023 [S027]; MiniCheck 2024 [S041]; TRUE 2022 [S013]; HHEM-2.1 2024 [S045]; FaithJudge 2025 [S055] | NLI-based consistency is a task family of its own; 110M–770M checkers at ~65–69% on LLM-AggreFact, far below GPT-4-judge with annotated examples | Our G-L2 overlap score is one member of this family: cheap, precision-leaning, ~1-in-3 error against a strong checker |
| AIS 2021 [S005]; Attributed QA 2022 [S011]; GopherCite 2022 [S012]; ALCE 2023 [S023]; verifiability 2023 [S024]; G-Cite vs P-Cite 2025 [S053] | Attributable generation = answer + supporting source; sentence-level NLI citation recall/precision; post-hoc citation recommended, retrieval dominates | Our anchored-produce + gate *is* post-hoc citation; the 2025 study endorses the design |
| FActScore 2023 [S025]; SAFE 2024 [S040]; OpenFActScore 2025 [S052]; CoVe 2023 [S026]; Hallucination survey 2022 [S014] | Atomic fact decomposition; auto estimator <2% error; open implementations exist | Claim-level gate (protocol 28 predicates) instead of sentence overlap |
| Lost in the Middle 2023 [S028]; LLMLingua 2023 [S029]; LongLLMLingua 2023 [S030] | U-shaped position effect; 20× compression at little loss; reorder documents | Order/density of the context plan is a lever at every model size |
| Outlines 2023 [S020]; GCD 2023 [S021]; SGLang 2023 [S022]; XGrammar 2024 [S039]; JSONSchemaBench 2025 [S054]; CD small models 2026 [S058]; schema-key wording 2026 [S059]; llama.cpp llguidance docs [S060] | Grammar guarantees structure only; quality preserved by grammar-aligned decoding; schema key names are an instruction channel | Keep llguidance; field names must carry the vocabulary; G-L4 cannot be delegated to the grammar |
| MT-Bench 2023 [S032]; G-Eval 2023 [S033]; Gilardi 2023 [S034]; RAGAS 2023 [S035]; self-preference 2024 [S042] | LLM judges: >80% human agreement but position/verbosity/self bias | No self-judging; prefer NLI detectors |
| Self-consistency 2022 [S015]; calibration 2022 [S016]; Just Ask 2023 [S031]; dedupe 2021 [S007]; Lynx 2024 [S043] | Sampling/consistency, verbalised confidence, dedupe, open hallucination detectors | Optional T=0.4 regen already measured (R69 +8/28 knobs); dedupe in G-L5 |

### 3.2 What applies to us — what we already do

- **G-L2 (support ≥0.80, drop <0.6)** is the right *kind* of check (sentence support against the anchor) but the field's number is sobering: the best small detectors are at 65–69% on grounded factuality [S055]. Our R69 result — 28 of 29 knob failures were G-L2-only, and one T=0.4 regeneration flipped 8/28 — is exactly what a precision-leaning proxy looks like: the texts were near-paraphrases, not inventions. *Implication:* do not tighten the floor; add a second opinion.
- **Anchors are the binding constraint, not the model.** R69's block anchors + P-*-v2 + v1.2 took knobs from 11.7% to 51.7% at 4B and config from 10% to 55%. The field says the same thing from the other side: post-hoc attribution quality is driven by retrieval, and adding context makes models more confident [S053], [S136]. The anchor *is* our retrieval.
- **Grammar is doing its job where we measure it**: G-L6 field agreement is 100% for knob layer/volatility (R69), consistent with 100% schema validity under CD [S058]. What grammar cannot fix is G-L3 (invented terms) and G-L4 (aspects) — same conclusion as the 0.6B–4B study.
- **The 25 invented terms in the 53-card v1 pilot** are a closed-world problem: the terms were not in anchor + fields (G-L3 counts 0 after v1.2 rules in the R68/R69 runs). This is the one gate the literature would call "support against a trusted source" [S025].
- **Our 4B is the right size for the production tier, and the ultra is the right teacher.** Nothing in the 2025–26 evidence supports replacing the local stack with an API tier; the capacity-gap law argues the opposite — a 4B student trained on a 35B-A3B's *accepted* outputs is inside the recommended teacher/student ratio, while distillation from a 200B+ model is outside it [S019].
- **We have no calibrated semantic checker and no atomic-claim layer.** Those are the two missing pieces on line A.

### 3.3 Adopt / consider / reject

- **Adopt:** anchor-first context plan with fields as lines and ≤3 ledger claims (P1); 1–3 atomic claims per asset (P3/P2); field names as vocabulary (cheap, prompt-only); "never the producer as judge".
- **Consider:** a 355M/110M semantic checker as an opt-in rule and calibration instrument (P2); a 4B SFT corpus from ultra-accepted rows (P7); staged curricula per kind [S057].
- **Reject:** raising the G-L2 floor; an LLM judge from the Qwen3.5 family [S042]; grammar-only quality assumptions; longer prompts as a substitute for better anchors; "more context is safer" (it reduces abstention [S136]).

---

## 4. Line B — Distillation for retrieval

### 4.1 What the field says

| Source (year) | Claim | Bearing on us |
|---|---|---|
| doc2query 2019 [S062]; Doc2Query-- 2023 [S082]; Doc2Query++ 2025 [S100] | Query prediction expands documents; small models match large; large models hallucinate terms that hurt; topic-coverage control fixes 2025 | Query generation must be vocabulary-closed |
| InPars 2022 [S073]; InPars-v2 2023 [S085]; Promptagator 2022 [S074]; Query2doc 2023 [S083]; prompted QE 2023 [S084]; UPR 2022 [S076]; HyDE 2022 [S075] | Synthetic queries (few-shot, 8 examples per task, pseudo-docs) train or expand retrievers with large BEIR gains | Synthetic queries from our own cards are the cheapest new retrieval asset |
| Qwen3 Embedding 2025 [S101], [S107]; Instructor 2022 [S077]; TART 2022 [S078]; MRL 2022 [S080] | Instruction-aware, MRL-dimensioned embedders trained on LLM-synthesised data; 0.6B/4B/8B, 32K context | We already run Qwen3-Embedding-0.6B; instruction prefix and MRL dims are free knobs |
| Margin-MSE 2020 [S064]; TAS-B 2021 [S067]; two-rankers 2021 [S068]; ColBERTv2 2022 [S066]; FID 2020 [S004] | Cross-encoder → bi-encoder distillation is standard; denoised supervision and topic-aware sampling are the refinements | The route to keep the +4–5 pp docs rerank lift at 33–36 ms |
| NV-Retriever 2024 [S087], [S099]; listwise KD + synthetic queries 2025 [S102]; InF-IR 2025 [S103] | Positive-aware hard negatives (60.9 BEIR); plain InfoNCE can *hurt* strong embedders, listwise KD fixes it; synthetic ≈ human queries; instruction-poisoned hard negatives for encoder embedders | If we fine-tune, use listwise KD + positive-aware negatives, not plain contrastive |
| ColBERT 2020 [S063]; SPLADE 2021 [S070]; SPLADE v2 2022 [S079]; BGE-M3 2024 [S088]; C-Pack 2023 [S086]; Contriever 2021 [S069]; DPR 2020 [S065]; Condenser 2021 [S072]; Echo 2024 [S089] | Late interaction, learned sparse, multi-granularity, unsupervised contrastive, corpus-aware pretraining, echo repetition (+5% zero-shot) | Echo/repetition is a cheap document-side test; hybrid stays off (measured) |
| MTEB 2022 [S081]; MMTEB 2025 [S104]; BEIR 2021 [S071]; RAGBench 2024 [S096]; CRAG 2024 [S097]; KILT 2021 [S112] | Generic benchmarks do not predict domain retrieval; dense loses to BM25 out of domain | Our J1–J5 jobs are the metric that matters; report per kind |
| Anthropic Contextual Retrieval 2024 [S044], [S098]; replication 2026 [S109] | −35% / −49% / −67% failed retrievals@20; replication 80.9→88.4% pass@5 | Unit text X1 (program · kind · section · subject) is the highest-value cheap experiment |
| Semantic chunking 2024 [S095]; chunk taxonomy 2026 [S108]; reconstructing context 2025 [S105]; DOS RAG 2025 [S106]; RAPTOR 2024 [S090]; GraphRAG 2024 [S091]; LightRAG 2024 [S092]; G-Retriever 2024 [S093]; graph survey 2024 [S094] | Semantic chunking not worth cost; structure-preserving simple retrieval matches complex pipelines; graph/tree methods pay off for global sensemaking and multi-hop | Our block/span units are structure-first; graph is for resolution |

### 4.2 What applies to us — what we already do

- **Unit text study 2-R47** tested C0/O2/D2/E0/K0 on 53.8k units and 1,437 queries; the STANDARD tier (Qwen3-Embedding-0.6B) wins the docs job (recall@5 0.983, nDCG@10 0.943 vs 0.906/0.770 for bge-small); rerankers only on docs (+4–5 pp at 933 ms/10); hybrid loses. Every field finding is consistent with that: our *docs* job is where generic retrieval weaknesses concentrate, and contextual headers are known to help most where chunks are short and context-free — our knobs/env units.
- **Our units are already "contextual"**: a card is program + summary; an option is program + flag + description; a knob is layer + type + default. What they lack is the *explicit* contextual header the field adds (document title, section, subject) — X1 is the one-line change.
- **We have no query-side layer.** Nothing in 2-R47 generates queries from the corpus. The vocabulary is already harvested (46k+ options, kinds, verbs), so closed-world synthetic queries are cheap; Doc2Query-- [S082] warns that uncontrolled LLM expansion hurts, and Doc2Query++ [S100] formalises the coverage fix.
- **Reranker is off by default** — correct by measurement. The field's answer to that is distillation, not turning it on: our 933 ms/10 vs 4–21 ms retrieval is the trade-off the KD literature exists for [S064][S102].
- **The graph (364,950 nodes / 934,314 edges) is a resolution graph**, not a summarisation tree; GraphRAG/RAPTOR gains are for global questions over ~1M-token corpora [S091][S090]. Our capability layer (31 classes) is the cheaper equivalent for "what can do X".

### 4.3 Adopt / consider / reject

- **Adopt:** unit text X1 with the contextual header (P3); closed-world synthetic queries (P4); instruction-aware query prefix test (P4); per-kind reporting.
- **Consider:** listwise KD of the reranker into Qwen3-Embedding-0.6B for the docs job (P8); echo/repetition test (one afternoon); MRL dims for the bge-small index.
- **Reject:** semantic chunking [S095]; hybrid dense+TF-IDF (measured); learned sparse / ColBERT (no measured need); online reranking default; GraphRAG summarisation for fact lookup.

---

## 5. Line C — Knowledge retrieval in the runtime

### 5.1 What the field says

| Source (year) | Claim | Bearing on us |
|---|---|---|
| RAG or LC 2024 [S124]; LC vs RAG 2025 [S125] | Comparable when inputs match; RAG much cheaper; LC wins on QA, chunk retrieval lags summarisation retrieval | Our exact-lookup resolver is cheaper and more faithful than either |
| Sufficient context 2024/25 [S126]; Google blog 2025 [S136]; AbstentionBench 2025 [S132]; UAEval4RAG 2024 [S127]; SQuAD 2.0 2018 [S110]; R-Tuning 2023 [S114]; DeclineCraft 2026 [S142] | Context makes models overconfident; large models don't abstain on insufficient context; salience-guided abstention +2–10% answer precision; abstention is unsolved and reasoning tuning hurts it | Sufficiency gate; unanswerable cases in the 71-case set |
| ToolRet 2025 [S133]; OATS 2026 [S140]; Gorilla 2023 [S115]; ToolLLM 2023 [S117]; Toolformer 2023 [S116]; ReAct 2022 [S113] | Generic IR poor on tool retrieval; BM25 beats dense on ToolBench tool selection at router latency | Separate lexical-first intent index (P6) |
| Prompt Cache 2024 [S120]; CacheGen 2024 [S121]; RAGCache 2024 [S129]; Cache-Craft 2025 [S134]; HyperRAG 2025 [S135]; chunk-level KV study 2026 [S141]; TurboRAG 2025 [S139]; llama.cpp PR 9866 [S131], disc. 13606 [S137], PR 16391 [S138] | Prefix reuse 8×/60×; chunk-level caches fix arbitrary-position reuse; llama.cpp has --cache-prompt, --cache-reuse, -sps, --cache-ram | Keep prefix reuse and invariant-prefix prompt layout; chunk-level caching not worth it at ≤8K |
| MultiHop-RAG 2024 [S130]; HippoRAG 2024 [S128]; Generative agents 2023 [S118]; MemGPT 2023 [S119] | Multi-hop and memory retrieval fail in retrieval-only pipelines | Our graph resolver is the multi-hop path; no episodic memory layer needed for system questions |
| Spider 2018 [S111]; BIRD 2023 [S122]; DIN-SQL 2023 [S123]; KILT 2021 [S112] | Schema-aware structured lookup is a benchmark problem in its own right | The ledger's predicate dictionary is our schema; expose it to intent routing |

### 5.2 What applies to us — what we already do

- **Our runtime is structured lookup, not RAG**: intent → resolve (program/option/knob) → vendored text → answer/act. That sits *prior* to the RAG-vs-LC debate and is the cheapest, most faithful branch of it. The 2-R47 timings (bge-small 4.3 ms, Qwen3-0.6B 33–36 ms, reranker 933 ms/10) leave the whole query-time budget to resolution; the field's KV-reuse evidence (8–60×) matches our measured −73% and says we should protect it with prompt layout.
- **Abstention is the one place we are measurably behind the state of the art.** Our 71-case runtime set is answerable-only; the evidence says context *lowers* abstention [S136] and reasoning-tuned models abstain 24% worse [S132]. If the resolver returns a near-subject with the wrong predicate, a small local model will answer rather than refuse. `retrieve.py` needs a sufficiency answer, not a confidence threshold alone: "the ledger has subject S, but no claim for predicate P — here are the predicates it does have."
- **Intent routing is a tool-retrieval problem.** Protocol 29's 29 routines with verbs, and the 31 capability classes, are a tool catalogue. ToolRet [S133] says embedding models behave differently on tools than on documents, and the 2026 router result (BM25 NDCG@5 0.853 vs dense 0.834 [S140]) says lexical-first is a strong baseline at router latency. Our dense-only resolver should not be assumed to cover intent matching.
- **The KV-cache gain is real but fragile.** llama.cpp's reuse is positional: anything that changes near the top of the prompt invalidates the rest [S131], [S137]. Concretely, our prompt order must put the grammar/schema/examples first, the anchor and record last, and use `-np 1` with `-sps 1.0`; a T=0.4 regeneration only invalidates the suffix.
- **Graph as multi-hop**: multi-hop benchmarks (MultiHop-RAG [S130]) show retrieval-only pipelines failing there; our graph answers "which option in which program governs which predicate" deterministically. Keep it exact — no community summaries.

### 5.3 Adopt / consider / reject

- **Adopt:** sufficiency/abstention gate + 20 unanswerable cases (P5); lexical-first intent index (P6); invariant-prefix prompt layout (P9).
- **Consider:** an "evidence pack" returned to the runtime: answer + asset id + anchor span + claim ids (this is what our P1/P2 produce anyway). Long-context 8K doc-page fallback only when no card exists.
- **Reject:** replacing resolution with embedding RAG; chunk-level KV caches; episodic/semantic memory layer; text-to-SQL on the ledger for now (the predicate dictionary route is cheaper than a SQL model).

---

## 6. Pipeline reorganisation proposals (prioritized)

| # | Proposal | Change | Effort | Expected gain (basis) |
|---|---|---|---|---|
| P1 | **Evidence pack / 3-block context plan** | ANCHOR first → DECLARED FIELDS as `<field>: <value>` lines → RELATED CLAIMS (≤3, same subject, tier-tagged); ≤~450 tokens; no examples before anchor; second block only if same subject | S (1–2 d) | R69 block+fields already 3–7× on short kinds; expect fewer G-L2 (field not stated) and G-L4 misses; ablate blocks 2/3 on the R69 sample [S028][S030] |
| P2 | **Atomic-claim support check (G-L2b, opt-in)** — `ling-gate-v1.3` | 1–3 atomic claims per asset tied to the span; G-L2 unchanged; G-L2b runs MiniCheck-Roberta-L (355M) / HHEM-2.1-Open (110M) on claim vs anchor+fields; calibrate on 200 assets | M (3–5 d) | Converts G-L2-only failures (28/29 at 4B) into principled passes/rejects; detector at ~65–69% on LLM-AggreFact [S041][S055] |
| P3 | **Contextual unit text X1** | `<program> – <kind> – <section> – <subject>: <asset text>` as a unit variant next to C0/O2/D2/E0/K0; bge-small and Qwen3-0.6B; J1–J5 | S (1 d) | −35% retrieval failures (Anthropic); replication +7.5 pp pass@5; expected largest on knobs/env [S044][S109] |
| P4 | **Closed-world synthetic queries + instruction prefix** | 3–5 queries per unit from harvested vocabulary only; out-of-vocab terms rejected; new synthetic query set + Qwen3 instruction prefix test | M (2–4 d) | InPars/Promptagator lineage; synthetic ≈ human for training [S102]; cheap recall@5 coverage [S073][S082] |
| P5 | **Runtime sufficiency gate** | `retrieve.py` returns (answer, span, score, sufficiency); abstain when score low or predicate absent; +20 unanswerable cases in the 71-case set; report CAR | M (3–4 d) | +2–10% answer precision from sufficiency-guided abstention; abstention is the known failure of local models [S126][S136] |
| P6 | **Separate lexical-first intent index** | BM25 over protocol 29 verbs/routines + 31 capabilities + 33 surface nodes; dense fallback; documents stay dense-only | M (2–3 d) | ToolRet: generic IR poor on tools; BM25 NDCG@5 0.853 > dense 0.834 [S133][S140] |
| P7 | **Ultra → 4B distillation corpus** | Persist (anchor, fields, ultra text, gate outcome) during the 3,539-card marathon; after ≥1k accepted pairs, LoRA/SFT 4B on accepted rows, staged by kind; eval on 2-R71 holdout | L (1–2 wk) | Capacity-gap law puts a 10–40B teacher in range for 4B [S019]; Gemma 2/3 [S037][S047]; target 4B ≥65% greedy knobs at ≤5 s/record |
| P8 | **Distil docs reranker into Qwen3-0.6B** | Top-30 pools on J3 docs → bge-reranker-v2-m3 scores → LoRA Qwen3-Embedding-0.6B, listwise KD + synthetic queries + positive-aware negatives | L (1 wk) | Moves the +4–5 pp docs lift from 933 ms/10 to 33–36 ms [S064][S087][S102] |
| P9 | **Invariant-prefix prompt layout for KV reuse** | system+grammar+schema+example → anchor → record → ask; `-np 1 --cache-prompt -sps 1.0`; measure TTFT with/without | S (h) | Protects the measured −73%; field shows 8–60× for shared prefixes [S120][S131] |
| P10 | **Record the rejections** | Semantic chunking, chunk-level KV caching, GraphRAG summaries for fact lookup, hybrid, online rerankers, same-family judges | S (doc) | Keeps the register aligned with measurements |

Suggested order: P1 → P3 → P9 (days, no new models) → P2/P5 (need one small detector + a gold set) → P4 → P6 → then the two L-projects, P7 before P8 (P7 reuses the marathon 2-R71 is already running; P8 only pays if docs retrieval becomes a runtime path).

## 7. What is explicitly rejected

| Item | Why | Source |
|---|---|---|
| Raising the G-L2 floor above 0.80 or adding a G-L2 "fail = invent" flag | best small checkers are at 65–69%; more G-L2 failures at 4B are paraphrase, not invention | [S055][S041] |
| Grammar as a semantic gate | CD gives 100% schema validity but leaves semantic errors at 0.6B–4B | [S058] |
| Semantic chunking / new chunker | cost not justified; structure-first units already in place | [S095][S106] |
| Chunk-level KV caching (Cache-Craft, TurboRAG) | benefit starts where chunks recur at arbitrary positions over long contexts; at ≤8K prefix reuse is enough and much simpler | [S134][S139][S141] |
| GraphRAG-style community summaries | pay off for global sensemaking over ~1M tokens; our graph is a resolution index | [S091][S090] |
| Hybrid dense+TF-IDF | measured loss on our corpus (2-R47) | [S071] |
| Online rerankers by default | +4–5 pp on docs only at 933 ms/10 | [S087][S102] |
| LLM judge from the producing family | self-preference bias | [S042] |

## 8. Open questions

1. What is the human-agreement ceiling of G-L2 on 200 assets, and does a 355M checker agree with humans better than the overlap floor?
2. Does an evidence pack (fields block + ledger claims) reduce G-L2-only failures, or shift failures to G-L4? (Block ablation on R69's 100 records.)
3. Is ultra 35B-A3B a better teacher than the 4B's own self-consistency for a 4B student, at the 10–40B range the capacity-gap law prescribes?
4. How much recall@5 does X1 add on *short* units (knob/env) as opposed to cards?
5. Can G-L3 (invented terms) and G-L4 (missing aspects) be calibrated without a larger model, within a 5% human spot-check budget for ~100k assets?
6. What is the false-answer rate of resolve when the subject exists but the predicate does not (sufficiency threshold)?
7. Should the ultra→4B corpus include only accepted rows (precision) or also ultra rows the 4B fails (recall)?
8. Do doc pages (protocol 26 §13) need evidence packs, or is the man-page block sufficient?

## 9. Sources

Full registry: `KDR-sources.json`, 142 records, each with title, authors, year, venue, URL and a one-line key claim. Citation IDs `[Sxxx]` in this report are `KDR-Sxxx`. Distribution: A 61, B 49, C 33 (overlapping). Primary: 124 arXiv papers (arXiv API metadata, 2018–2026), arXiv-abstract / appendix-PDF reads: Anthropic Contextual Retrieval + appendix [S044][S098], Qwen3-Embedding card [S107], Vectara HHEM-2.1 [S045], FaithJudge [S055], LLM-AggreFact [S046], llama.cpp docs/PRs [S060][S131][S137][S138], Google Research sufficient-context blog [S136], cookbook replication issue [S109], TurboRAG [S139]. Secondary: none relied on for a claim (blog pointers found but not used).

## 10. Conclusion

Position: the current design (protocol 26 anchored produce + ling-gate-v1.2; protocol 28 ledger; structured resolver) is the recommended one for a local 2B/4B/35B stack on a 16 GB M1, and the 2024–2026 literature points at four specific additions around it, in this order: evidence packs, atomic-claim support with a small semantic checker, contextual unit text + vocabulary-closed synthetic queries, and a runtime sufficiency gate. Confidence: high on the direction and on the rejections (multiple independent lines converge); medium on transfer of the numbers (all gains are literature-reported or modeled on R69 samples, not measured here) — 2-R71's pilot and the P1/P3 experiments would move it to high. What would change the answer: a measured G-L2 human-agreement rate far from the 0.80 floor; ultra-accepted rows proving too few or too noisy for 4B SFT; or runtime evidence that intent routing is dominated by dense retrieval on our own 29 routines.
