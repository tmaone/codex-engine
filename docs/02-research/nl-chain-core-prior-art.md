# NL→execution-chain core: prior art and design options (round 13)

Research annex, 2026-12-22; sources read that day. `UNVERIFIED` = not primary-confirmed or id uncertain.
Existing annexes already cite NL2Bash, ReAct, LLMCompiler, LLM+P, Reflexion, CLAM, AmbigQA, RRF, BM25F,
tantivy, fastembed, rerankers, saga; this pass covers what the spec has not cited.

## 1 Semantic parsing → programs and commands

- **Seq2seq parsing.** Dong & Lapata, *Language to Logical Form with Neural Attention* (ACL 2016,
  arXiv:1601.01280): encoder-decoder emits logical forms as sequences or trees, no hand lexicons.
  Lineage: CCG/lambda-calculus (Zettlemoyer & Collins 2005), SQL/SPARQL, SPIRAL's iterative
  augmentation (NeurIPS 2020, id `UNVERIFIED`). Lesson: the grammar and the corpus come from the same
  schema; with no corpus, the grammar *is* the specification.
- **Grammar-constrained decoding** (Vinyals et al. 2015, *Grammar as a foreign language*; llama.cpp
  GBNF grammars 2023; OpenAI Structured Outputs 2024-08-06, cited): the decoder can only emit
  schema-valid trees. Valid shape still ≠ valid value.
- **Text-to-SQL as plan evaluation.** Spider (Yu et al., EMNLP 2018, arXiv:1809.08887; 10,181 q, 200
  DBs) replaced exact match with **execution accuracy**; BIRD (arXiv:2305.03111, 2023-05-04; 12,751
  pairs, 95 DBs, 33.4 GB, value grounding, dirty data) made **execution accuracy (EX)** the leaderboard
  metric. Zhong, Yu & Klein (arXiv:2010.02840, 2020) show a single execution run accepts *spurious*
  queries: **test-suite accuracy** over distilled witnesses is the sounder oracle. A plan is verified
  by executing postconditions on several witnesses, not one; schema validity is scored separately.
- **Program-aided reasoning.** PAL (arXiv:2211.10435, 2022-11-20) and Program of Thoughts
  (arXiv:2211.12588, 2022-11-23) offload computation to an interpreter; the analogue is that the
  engine enumerates, counts and validates — the model never holds lists or arithmetic.
- **Tool learning.** Toolformer (arXiv:2302.04761, 2023-02-09) self-labels API calls; ToolLLM/ToolBench
  (arXiv:2307.16789, 2023-07-24) retrieves over 16,464 RapidAPI tools and evaluates pass rate; API-Bank
  (arXiv:2304.08244, 2023-04-16) tests retrieval + call; Gorilla (arXiv:2305.15334, 2023-05-25) is
  **retriever-aware** and scores calls by **AST sub-tree matching**, exposing hallucinated flags.
  Lesson: retrieve → rerank → validate the call tree against the card, before it becomes a step.
- **Shell generation.** NL2Bash numbers are cited (49% structure, 36% full command, "often executable
  despite semantic errors"). ShellGPT (`-s`), aichat, Warp, Claude Code, Codex CLI and Cursor's
  auto-run/allowlist (docs, 2026; date `UNVERIFIED`) gate execution but none ships a typed plan with
  postconditions (annex `nl-intent-planning` §1).

## 2 Entity linking and slot filling to a knowledge graph

Pipeline prior art: mention detection → **candidate generation** (exact name, alias dictionary, prefix,
fuzzy, embedding kNN) → **disambiguation** (prior/popularity + dialogue context + cross-encoder) →
**NIL**. KB-InfoBot (Kim et al. 2017, `UNVERIFIED` link) grounds user turns to KB entities with a belief
over entities and requestable slots. GENRE (arXiv:2009.07701, 2020-09-15, ICLR 2021) constrains
autoregressive output to a prefix trie of entity names, so the model *cannot* invent an entity. Lesson:
enumerate candidates first, decode only inside them, and make NIL a first-class result.

Production slot schemas are all "type → enumerated values + synonyms": Rasa NLU **lookup tables**
(regex/alias lists); Alexa custom/built-in slot types with **Entity Resolution** (synonyms → canonical
ID, 2020 `UNVERIFIED`); Dialogflow custom + system entities with aliases; LUIS list + prebuilt entities
(datetimeV2, geographyV2…). Recommended order: exact → normalised (case/Unicode/whitespace) → alias →
prefix above a minimum length → fuzzy (bounded edit distance) → embedding shortlist → ask. Every
candidate carries source and score; ties above a floor are ambiguous, never argmax.

## 3 IR fusion and retrieval design

- **Fusion.** RRF (Cormack et al., SIGIR 2009; k=60) is cited; Weaviate hybrid uses an `alpha` weight
  (default 0.75) with `relativeScoreFusion` (default from v1.24) or `rankedFusion`; Elasticsearch
  ships an RRF retriever with weighted child retrievers (docs merged 2023-05-11, v8.8). Vespa uses
  multi-phase rank profiles (cheap first phase, ML second phase). RRF is the scale-free default; weights
  are a learned knob.
- **Better rankers.** Late interaction: ColBERT (arXiv:2004.12832, 2020-04-27), ColBERTv2
  (arXiv:2112.01488, 2021-12-02, residual compression 6–10×). Learned sparse: SPLADE
  (arXiv:2107.05720, 2021-07-12; term expansion + weighting). BM25+ (Lv & Zhai, CIKM 2011) lower-bounds
  tf; BM25F per-field weights already used. Cross-encoder rerank is cited; gate it on measurement
  (annex `model-pipeline` §2).
- **Compression.** Matryoshka embeddings (arXiv:2205.13147, 2022-05-26) give nested cut dimensions;
  binary/int8 tiers are already specified (1-bit scan + int8 rescore). Rust stack: tantivy tokenizers
  (default/whitespace/ngram), fastembed, `ort`, `candle`; the old `llm` crate is stale (`UNVERIFIED`).
- **Evaluation.** Retrieval needs a held-out set and recall@k per route (spec §13.8); fusion weights
  and rerank gains must clear a gate stated before the model ships.

## 4 Command and argument understanding

- explainshell (Idan Kamara; explainshell.com, github.com/idank/explainshell) matches a command line
  against parsed man-page option text — the spec cites its *pattern* but not the source.
- man pages: mandoc parses mdoc/man(7) and renders markdown/html/tree (no JSON; `-T tree` unstable),
  measured irregular in annex `cli-grounding-sources`; no mature general man→JSON parser was found
  (`UNVERIFIED`). Machine-readable sources should come first: clap (`Command::get_arguments`,
  clap_complete), cobra (`GenBashCompletionV2`), argh, `usage` (effect read|write|destructive),
  carapace schema, Fig/Amazon Q specs; then `--help` framework templates; **docopt** (help text as a
  grammar); .NET CommandLineParser; PowerShell parameter reflection (`Get-Command -Syntax`,
  `ValidateSet`); `just --completions`; tldr shapes; shell completion specs (bash/zsh/fish, cited).
- Extraction ladder: machine spec > completion script > `--help` template > man prose > LLM
  span-extraction (return ranges, slice the document — a hallucinated value cannot enter the graph).

## 5 Provenance, lineage, transactions, journals

- **PROV-O** (W3C Recommendation 2013-04-30): Entity / Activity / Agent, `wasGeneratedBy`, `used`,
  `wasDerivedFrom`, `wasAttributedTo`, start/end times — maps directly onto txn, step, artifact, cell.
  **OpenLineage** (LF AI & Data, spec 1.x, 2021– `UNVERIFIED` date): `RunEvent` START/COMPLETE/FAIL/
  ABORT with run/job/input/output facets (dataset version, schema, column lineage) — emit one per txn.
  **DVC** (2017): `dvc.yaml` stages (`cmd`, `deps`, `outs`) + `dvc.lock` content hashes, `dvc repro` —
  pipeline provenance and cache in one mechanism. **MLflow** (2018-06): run params/metrics/artifacts.
- **Logs.** Event sourcing / CQRS (Fowler, 2005-12-12): log is truth, projections are derived (the
  session journal already follows this). **git reflog** = append-only ref moves with expiry (90 days
  default), undo by re-pointing head. Shell history: zsh `EXTENDED_HISTORY` (`:ts:dur;cmd`), bash
  `HISTTIMEFORMAT`, fish YAML, Atuin SQLite with `author_kind` (human/agent, migration 2026-08-18;
  annex `session-journal` §7). Charm "himals": `UNVERIFIED`, not found.
- **Transactions.** Saga (Garcia-Molina & Salem 1987, cited) vs 2PC (Gray 1978): 2PC is short ACID
  locking; file operations need sagas plus the paper's countermeasures for lost updates — **semantic
  locks, precedence, commutative steps**. SQLite WAL (since 3.7.0, 2010): append commit record, fence,
  checkpoint; durability differs between `NORMAL` and `FULL`.

## 6 Plan/chain libraries, macros, recipes

Just (casey/just: recipes, deps, `--dry-run`, `--list`, `--completions`) and Make (targets/prereqs,
pattern rules, `-n`, `-j`, mtime-based) are the macro layer. **Task** (taskfile.dev) adds `sources`/
`generates` fingerprinting, `status`, `preconditions`, `deps`, `vars`, includes — the closest recipe
model. **Bazel** action keys = hash(inputs, command, env, tool), hermetic and remote-cacheable —
the precise plan-cache key. GitHub Actions **reusable workflows** (`workflow_call` inputs/outputs/
secrets) make a chain an API; Nix derivations make it a pure function of inputs. Shell pipelines,
`xargs`, `entr` (re-run on change) cover streaming composition; ours is a typed DAG. User macros:
Cargo aliases, git aliases, fish `abbr` (text expansion, not a command). Lesson: an approved chain
becomes a parameterised recipe with typed slots, defaults, precondition skip and content-hash cache.

## 7 Planning with LLMs

PlanBench (arXiv:2206.10498, NeurIPS 2023) and "On the Planning Abilities of LLMs" (arXiv:2305.15771,
2023) show LLMs plan poorly outside familiar domains — an external verifier, not a longer prompt, is
the fix. PDDL (McDermott 1998) preconditions/effects; HTN (Erol et al. 1994) decomposes tasks into
methods — the formal ancestor of saved recipes; LLM+P is cited. ReWOO (arXiv:2305.18323, 2023-05-29)
separates planner/worker/solver; Tree of Thoughts (arXiv:2305.10601, 2023-05-17) searches plans;
Self-Discover (arXiv:2402.03620, 2024-02-06) selects reasoning structure; Step-back (arXiv:2310.06117,
2023-10-09) abstracts first; **LLM-Modulo** (arXiv:2402.01817, 2024-02-02) pairs LLM proposals with
sound verifiers. Dependency-aware parallel tool calling is LLMCompiler (cited); add a **cost model**:
per-node estimated bytes/files/time/install/tokens, critical path, budget — plan choice by cost
(Selinger 1979, cost-based access-path selection). Verification: typed IR + pre/post, Design by
Contract (Meyer 1986), refinement types (Liquid Types, PLDI 2008), WDL 1.4 validation (cited).
Repair: Self-Refine (arXiv:2303.17651, 2023-03-30), CRITIC (arXiv:2305.11738, 2023-05-19), Reflexion
(cited) — bounded, evidence-driven.

## 8 Agent capability discovery and security

MCP now has an official registry (registry.modelcontextprotocol.io; repo 2025-10-24; about page
2026-11-09) and a stateless 2026-07-28 spec. **Tool search / deferred loading**: Anthropic's Tool
Search Tool (2026-10-18; `defer_loading: true`; Opus 4 49→74%, Opus 4.5 79.5→88.1% on MCP evals) and
OpenAI's Responses `tool_search` tool. One note calls deferral host-side, not protocol (`UNVERIFIED`,
2026-08-01). Ontologies: schema.org `Action`/`potentialAction` (2011), W3C SOSA/SSN (Rec 2017-10-19;
Actuation/Observation), OWL-S (2004; Profile/Process/**Grounding**), WSMO (2005), hRESTS (2008).
OWL-S grounding binds an abstract process to a concrete binding — ours is argv + schema. Align
capability verbs to schema.org Action types to import/export vocabulary. Voyager (arXiv:2305.16291,
2023-05-25) keeps a library of verified skills; ToolLLM/API-Bank/Gorilla supply the retrieval +
validation evidence. Security: OWASP LLM Top 10 2025 (LLM06 Excessive Agency), the "lethal trifecta"
(Willison 2025-06-16 `UNVERIFIED` date), MCP tool-poisoning reports (2025): descriptions are untrusted
input and must never grant effects.

## 9 What the spec should adopt

The spec has the frame fields, pipeline, slot kinds, contract and txn, but not: (i) a typed frame with
span provenance; (ii) an explicit generate→filter→rank→decide slot pipeline with alias tables and
NIL; (iii) a plan-cache key; (iv) a cost model and cost-based plan choice; (v) an ambiguity taxonomy
beyond ask/assume; (vi) a diagnosed repair loop; (vii) multi-witness verification; (viii) PROV /
OpenLineage export; (ix) a recipe library; (x) AST-level validation of capability usage; (xi) deferred
capability search and untrusted-description rules.

## (a) Techniques, what each gives, source

| Technique | What it gives | Source |
|---|---|---|
| Grammar-constrained decode | only schema-valid frames/argv | Dong & Lapata 2016; llama.cpp GBNF 2023; Structured Outputs 2024 |
| Alias lookup + NIL | high-recall grounding, no forced pick | Rasa lookup; Alexa ER; Dialogflow/LUIS; GENRE 2020 |
| Candidate cascade | cheap filters then semantic disambiguation | KB-InfoBot 2017; EL pipeline; §23 ranking |
| Multi-witness execution eval | catches spurious plans | Spider 2018; BIRD 2023; test-suite 2020 |
| External verifier | sound plan check before/after run | PDDL; PlanBench 2023; LLM-Modulo 2024 |
| DAG scheduler + cost | parallel ready nodes, cheap plan chosen | LLMCompiler 2023; ReWOO 2023; Selinger 1979 |
| Content-addressed keys | exact cache, exact invalidation | Bazel action key; DVC lock 2017 |
| Recipes + status/preconditions | reusable chains, skip-if-done | Task; Just; Make; workflow_call; HTN |
| Saga + semantic locks | long transactions with compensation | Garcia-Molina & Salem 1987; Gray 1978 |
| Event log + PROV | audit, lineage, undo | PROV-O 2013; OpenLineage; Fowler 2005; git reflog |
| RRF + weighted fusion | robust hybrid ranking | Cormack 2009; ES 8.8 2023; Weaviate |
| Late interaction / sparse / MRL | recall at controlled cost | ColBERTv2 2021; SPLADE 2021; Matryoshka 2022 |
| Option-extraction ladder | fuller switch schema, less hallucination | explainshell; clap/cobra; docopt; mandoc |
| Capability retrieval + AST check | fewer invented flags/calls | Gorilla 2023; ToolLLM 2023; API-Bank 2023 |
| Deferred tool search | fewer tokens, higher tool accuracy | Anthropic 2026-10-18; OpenAI tool_search |
| Ontology alignment | shared/importable capability meaning | schema.org Action; SOSA/SSN 2017; OWL-S 2004 |
| Bounded self-repair | recovery without loops | Self-Refine 2023; Reflexion 2023; CRITIC 2023 |

## (b) Recommended architecture

```
text → N1 normalise/route (grammar | query | intent)
     → P1 parse: skeleton + constrained decode → Frame{goal, objects[], dest, constraints[], success[], fallback?, spans[]}
     → V1 type-check frame; unknown op → capability search
     → G1 ground nouns: generate(exact|alias|prefix|fuzzy|embed) → filter(type,safety,domain) → rank → decide
           Ref{kind, value, evidence, provenance} | CandidateSet | NIL
     → C1 ground verbs: BM25+dense → rerank → CapCandidate{present, switches, dry_run, undo, cost, risk}
           none → ensure sub-plan or unsupported
     → S1 synthesise: recipe lookup → instantiate; else compose from cards
           Step[]: typed args, pre/post, depends_on, when, on_fail, idempotency_key
     → V2 static check: types, complete slots, deny sets, precondition satisfiability vs anchor,
           locks/effects, budget → repair ≤1
     → D1 dry-run: engine diff + tool previews + Cost + risk + assumptions[]
     → K1 confirm/grant → E1 execute: parallel ready nodes, checkpoint, postcondition after each step
     → V3 verify: all postconditions + "no undeclared effects" + alternate witnesses
     → R1 report + journal; save recipe; emit PROV/OpenLineage record
```

`PlanKey = H(intent template ‖ bound slots ‖ toolcard versions ‖ policy version ‖ host profile)`; a full
plan is reused only while its anchor digest matches, otherwise the skeleton is reused and slots
re-ground. `Ambiguity{class, candidates, policy}` with classes lexical / referential / slot-multiple /
under-specified / conflicting / tool-choice / temporal. `Cost{io_bytes, io_files, spawn_ms,
install_bytes, tokens, risk}` + critical path; budget check before confirm. Failures: stale → replan;
ambiguous → popup/ask; unsupported → nearest capability; precondition fail → do not execute, replan;
postcondition fail → diagnose from evidence, compensate, at most one repair branch; timeout/lost lease
→ `uncertain`, probe state before any retry. Never retry a non-idempotent step blindly; cache recipes
with their evidence, not a free-form semantic cache.

## (c) Candidate additions to the spec

1. `IntentFrame` as a typed schema; the model returns spans only, text is sliced (Dong & Lapata; explainshell).
2. `slot.aliases` per cell/entity with provenance; synonym expansion stays type-checked.
3. NIL / unresolved as a first-class outcome; no argmax on ties.
4. Documented score bands and a calibration rule for candidate ranking.
5. `plan.recipes.*`: parameterised DAG with typed slots, defaults, precondition skip, origin txn.
6. Plan cache: structural `PlanKey` + anchor; skeleton cache always, concrete-plan cache only when anchor matches.
7. Per-step cost model, critical path and budget stop; estimate shown at confirm (Selinger; LLMCompiler).
8. Ambiguity taxonomy with per-class policy and a one-question budget (CLAM; AmbigQA; Horvitz 1999).
9. Multi-witness verification: postcondition variants, "no undeclared effects", authority counts (test-suite; BIRD).
10. Bounded repair loop: failure class → diagnosis → branch/compensate/replan ≤1, evidence recorded (Self-Refine; CRITIC).
11. PROV-O mapping and OpenLineage `RunEvent` facets emitted per txn; lineage export.
12. Journal: reflog-style head, Atuin-style metadata (cwd, exit, duration, actor_kind), derived projections.
13. Saga semantic locks on declared effects, plus precedence/commutative rules; explicit "no 2PC".
14. Option-extraction ladder with source and version stored per field (clap/cobra → completions → `--help` → mandoc → spans).
15. Capability matching: retrieve → rerank → schema/AST validate before a plan step exists (Gorilla).
16. Formal/informal capability ontology alignment (schema.org Action, SOSA/SSN acts; OWL-S-style profile optional).
17. Deferred capability search for agent surfaces; descriptions treated as untrusted and effect-free.
18. Evaluation harness: counterfactual/anchor variants; score exact-valid plan, execution success, postcondition pass, clarify rate, cost.
19. `assumed[]` as structured dry-run fields with a change handle, not only prose.
20. Reconciliation probe mandatory after `uncertain` before any retry.

## (d) Top five risks

1. **Schema-valid ≠ value-right.** Constrained decoding still hallucinates flags/values (measured small
   models were shape-valid, value-wrong). Keep deterministic extraction first, span slicing, card
   validation, provenance floor; inferred never the sole fill.
2. **Unsound plan reuse.** A cache hit or semantic shortcut against changed state/tool version
   executes the wrong plan. Anchor CAS, versioned keys, re-ground on mismatch.
3. **Weak oracle.** Postconditions are necessary, not sufficient; one execution run rewards spurious
   plans; counts from a directory can differ from the authority. Use multiple witnesses, negative and
   no-undeclared-effects checks.
4. **Grounding recall and drift.** Incomplete aliases, embedding/index drift, silent tie-breaks.
   Alias-first generation, NIL, blue-green index, measured gates, show every multi-candidate set.
5. **Capability surface as attack surface.** Man pages, registries and tool descriptions are untrusted
   input; `ensure` installs have no inverse; agent surfaces can complete the "lethal trifecta".
   Declared effects only, descriptions grant nothing, deny sets, fail-closed, sandbox, consent for
   non-compensable steps.

## Proposed V rows

- Round 13: Dong & Lapata 2016 = arXiv:1601.01280; BIRD = arXiv:2305.03111; PlanBench = arXiv:2206.10498; test-suite accuracy = arXiv:2010.02840; Elasticsearch RRF v8.8 (2023-05-11); Anthropic Tool Search 2026-10-18; MCP registry repo 2025-10-24.
