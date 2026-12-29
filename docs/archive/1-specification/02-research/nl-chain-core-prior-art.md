# NL→execution-chain core: prior art and design options (round 13)

Annex, 2026-12-22; sources read that day. `UNVERIFIED` = not primary-confirmed or id uncertain.
Earlier annexes cover NL2Bash, ReAct, LLMCompiler, LLM+P, Reflexion, CLAM, AmbigQA, RRF, BM25F,
tantivy, fastembed, rerankers, saga; new material below.

## 1 Semantic parsing → programs and commands

- Dong & Lapata 2016 (arXiv:1601.01280): seq2seq to logical forms as sequences or trees; lineage CCG/lambda
  (Zettlemoyer & Collins 2005), SPIRAL (NeurIPS 2020, id `UNVERIFIED`). Grammar-constrained decoding
  (GBNF 2023; Structured Outputs 2024-08-06) guarantees valid **shape**, not value.
- Text-to-SQL teaches evaluation: Spider (arXiv:1809.08887, 2018) replaced exact match with execution
  accuracy; BIRD (arXiv:2305.03111, 2023-05-04; 12,751 pairs, 95 DBs, 33.4 GB) adds value grounding and
  dirty data; **test-suite accuracy** (Zhong et al., arXiv:2010.02840, 2020) shows one execution run
  accepts spurious queries — verify a plan on several witnesses.
- PAL (arXiv:2211.10435) and Program of Thoughts (arXiv:2211.12588) offload computation to an
  interpreter: the engine enumerates, counts, validates.
- Toolformer (arXiv:2302.04761, 2023-02-09); ToolLLM/ToolBench (arXiv:2307.16789, 2023-07-24; 16,464
  APIs); API-Bank (arXiv:2304.08244, 2023-04-16); Gorilla (arXiv:2305.15334, 2023-05-25;
  retriever-aware, **AST sub-tree match** exposes hallucinated flags).
- Shell: NL2Bash cited; ShellGPT (`-s`), aichat, Warp, Claude Code, Codex, Cursor auto-run (2026,
  date `UNVERIFIED`) gate execution; none ships a typed plan with postconditions.

## 2 Entity linking and slot filling to a KG

Pipeline: mention detection → candidate generation (exact, alias, prefix, fuzzy, embedding kNN) →
disambiguation (prior + context + cross-encoder) → NIL. KB-InfoBot (Kim et al. 2017, link `UNVERIFIED`)
keeps a belief over KB entities and requestable slots. GENRE (arXiv:2009.07701, 2020-09-15) decodes
into a prefix trie of entity names, so none can be invented. Slot schemas = type → values + synonyms:
Rasa lookup tables; Alexa slot types + Entity Resolution (2020 `UNVERIFIED`); Dialogflow entities;
LUIS list/prebuilt entities. Order: exact → normalised → alias → prefix (min length) → fuzzy →
embedding shortlist → ask; ties above a floor are ambiguous, never argmax.

## 3 IR fusion and retrieval design

- Weaviate hybrid: `alpha` (default 0.75), `relativeScoreFusion` default from v1.24, else
  `rankedFusion`. Elasticsearch RRF retriever with weighted children (docs merged 2023-05-11, v8.8).
  Vespa: multi-phase rank profiles. RRF (Cormack 2009, cited) is the scale-free default.
- Rankers: ColBERT (arXiv:2004.12832, 2020) / ColBERTv2 (arXiv:2112.01488, 2021); SPLADE
  (arXiv:2107.05720, 2021); BM25+ (Lv & Zhai 2011); BM25F already used. Cross-encoder rerank cited —
  gate on measurement.
- Matryoshka dimensions (arXiv:2205.13147, 2022); 1-bit + int8 rescore already specified. Rust:
  tantivy tokenizers (default/whitespace/ngram), fastembed, `ort`, `candle`; `llm` crate stale
  (`UNVERIFIED`). Hold a recall@k set per route.

## 4 Command and argument understanding

explainshell (Idan Kamara; explainshell.com, github.com/idank/explainshell) matches a command line
against man-page options — the spec cites the pattern, not the source. mandoc parses mdoc/man(7) to
markdown/html/tree (no JSON; `-T tree` unstable); no mature general man→JSON parser found
(`UNVERIFIED`). Prefer machine specs: clap (`get_arguments`, clap_complete), cobra
(`GenBashCompletionV2`), argh, `usage` (effect read|write|destructive), carapace, Fig/Amazon Q; then
`--help` templates, **docopt** (help text as grammar), .NET CommandLineParser, PowerShell parameter
reflection (`Get-Command -Syntax`, `ValidateSet`), `just --completions`, tldr. Ladder: machine spec >
completion script > `--help` template > man prose > LLM span-extraction (slice the document).

## 5 Provenance, lineage, transactions, journals

- PROV-O (W3C Rec 2013-04-30): Entity/Activity/Agent, `wasGeneratedBy`, `used`, `wasDerivedFrom`,
  timestamps — maps onto txn, step, artifact, cell. OpenLineage (LF AI & Data, spec 1.x): `RunEvent`
  START/COMPLETE/FAIL/ABORT, run/job/input/output facets with version and column lineage. DVC (2017):
  `dvc.yaml` + `dvc.lock` hashes, `dvc repro` — provenance and cache together. MLflow (2018-06).
- Event sourcing/CQRS (Fowler 2005-12-12): log is truth, projections derived. git reflog: append-only
  ref moves, 90-day expiry, undo by re-pointing head. History: zsh `EXTENDED_HISTORY` (`:ts:dur;cmd`),
  bash `HISTTIMEFORMAT`, Atuin SQLite + `author_kind` (2026-08-18; `session-journal` §7); Charm
  "himals" `UNVERIFIED`, not found.
- Saga (Garcia-Molina & Salem 1987) vs 2PC (Gray 1978): 2PC is short ACID locking; file ops need sagas
  plus **semantic locks, precedence, commutative** steps. SQLite WAL (since 3.7.0, 2010): append commit
  record, fence, checkpoint; `NORMAL` vs `FULL` durability.

## 6 Plan/chain libraries, macros, recipes

Just (casey/just: recipes, deps, `--dry-run`, `--list`, `--completions`), Make (targets/prereqs,
pattern rules, `-n`, `-j`, mtime). Task (taskfile.dev) adds `sources`/`generates` fingerprinting,
`status`, `preconditions`, `deps`, `vars` — the closest recipe model. Bazel action keys = hash(inputs,
command, env, tool), hermetic, remote-cacheable — the precise cache key. GitHub reusable workflows
(`workflow_call`) make a chain an API; Nix derivations make it pure. Shell pipes/`xargs`/`entr` stream;
ours is a typed DAG. Macros: Cargo/git aliases, fish `abbr`. Approved chains become parameterised
recipes with typed slots and content-hash cache.

## 7 Planning with LLMs

PlanBench (arXiv:2206.10498, NeurIPS 2023) and Valmeekam et al. (arXiv:2305.15771, 2023): LLMs plan
poorly outside familiar domains; the fix is an external verifier. PDDL (McDermott 1998) pre/effects;
HTN (Erol et al. 1994) decomposes tasks into methods — ancestor of saved recipes; LLM+P cited. ReWOO
(arXiv:2305.18323), Tree of Thoughts (arXiv:2305.10601), Self-Discover (arXiv:2402.03620), Step-back
(arXiv:2310.06117), **LLM-Modulo** (arXiv:2402.01817: LLM proposes, sound verifiers dispose).
Dependency-aware parallel calls: LLMCompiler (cited) + **cost model** (bytes/files/time/install/tokens,
critical path, budget) and cost-based choice (Selinger 1979). Verify: typed IR, pre/post, Design by
Contract (Meyer 1986), refinement types (Liquid Types, PLDI 2008), WDL 1.4 validation (cited). Repair:
Self-Refine (arXiv:2303.17651), CRITIC (arXiv:2305.11738), Reflexion (cited), bounded.

## 8 Agent capability discovery and security

MCP registry (registry.modelcontextprotocol.io; repo 2025-10-24; about page 2026-11-09) and a stateless
2026-07-28 spec. **Tool search**: Anthropic (2026-10-18; `defer_loading: true`; Opus 4 49→74%, Opus 4.5
79.5→88.1% on MCP evals); OpenAI Responses `tool_search`; deferral is host-side, not protocol
(`UNVERIFIED`, 2026-08-01). Ontologies: schema.org `Action` (2011); SosA/SSN (W3C Rec 2017-10-19);
OWL-S (2004, Profile/Process/**Grounding**); WSMO (2005); hRESTS (2008); align verbs to schema.org
actions. Voyager (arXiv:2305.16291, 2023-05-25) keeps verified skills. Security: OWASP LLM Top 10 2025
LLM06 Excessive Agency; "lethal trifecta" (Willison 2025-06-16 `UNVERIFIED`); MCP tool-poisoning
(2025). Descriptions are untrusted and never grant effects.

## 9 What to adopt

The frame fields, pipeline, slot kinds, contract and txn exist; missing are (i) typed frame with span
provenance; (ii) generate→filter→rank→decide with alias tables and NIL; (iii) plan-cache key;
(iv) cost model and plan choice; (v) ambiguity taxonomy; (vi) diagnosed repair loop; (vii)
multi-witness verification; (viii) PROV/OpenLineage export; (ix) recipe library; (x) AST validation of
capability usage; (xi) deferred capability search and untrusted-description rules.
Anchor dates: Dong & Lapata = arXiv:1601.01280; BIRD 2305.03111; PlanBench 2206.10498; test-suite
2010.02840; ES RRF v8.8 docs 2023-05-11; Anthropic Tool Search 2026-10-18; MCP registry repo 2025-10-24.

## (a) Techniques, what each gives, source

| Technique | Gives | Source |
|---|---|---|
| Grammar-constrained decode | schema-valid frames/argv | Dong & Lapata 2016; GBNF 2023 |
| Alias lookup, cascade, NIL | high-recall grounding | Rasa; Alexa ER; Dialogflow/LUIS; GENRE 2020 |
| Multi-witness execution eval | catches spurious plans | Spider 2018; BIRD 2023; test-suite 2020 |
| DAG scheduler + cost | parallel nodes, cheap plan | LLMCompiler 2023; ReWOO 2023; Selinger 1979 |
| Content-addressed keys | exact cache/invalidation | Bazel action key; DVC lock 2017 |
| Recipes + status/preconditions | reusable chains | Task; Just; Make; workflow_call |
| Event log + PROV | audit, lineage, undo | PROV-O 2013; OpenLineage; Fowler 2005; reflog |
| RRF + weighted fusion | robust hybrid ranking | Cormack 2009; ES 8.8 2023; Weaviate |
| Late interaction/sparse/MRL | recall at controlled cost | ColBERTv2 2021; SPLADE 2021 |
| Option-extraction ladder | fuller switch schema | explainshell; clap/cobra; docopt; mandoc |
| Capability retrieval + AST check | fewer invented flags | Gorilla 2023; ToolLLM 2023 |
| Deferred tool search | fewer tokens, more accuracy | Anthropic 2026-10-18; OpenAI tool_search |

## (b) Recommended architecture

```
text → N1 route (grammar | query | intent)
 → P1 parse: skeleton + constrained decode → Frame{goal, objects[], dest, constraints[], success[], fallback?, spans[]}
 → V1 type-check; unknown op → capability search
 → G1 ground nouns: generate(exact|alias|prefix|fuzzy|embed) → filter(type,safety,domain) → rank → decide
      Ref{kind,value,evidence,provenance} | CandidateSet | NIL
 → C1 ground verbs: BM25+dense → rerank → CapCandidate{present,switches,dry_run,undo,cost,risk}
      none → ensure sub-plan or unsupported
 → S1 synthesise: recipe lookup → instantiate; else compose from cards
      Step[]: typed args, pre/post, depends_on, when, on_fail, idempotency_key
 → V2 static check: types, complete slots, deny sets, precondition satisfiability vs anchor, locks, budget; repair ≤1
 → D1 dry-run: engine diff + tool previews + Cost + risk + assumptions[]
 → K1 confirm/grant → E1 execute: parallel ready nodes, checkpoint, postcondition per step
 → V3 verify: postconditions + "no undeclared effects" + alternate witnesses
 → R1 report + journal; save recipe; emit PROV/OpenLineage record
```

`PlanKey = H(intent template ‖ bound slots ‖ toolcard versions ‖ policy ‖ host profile)`; a full plan
reuses only while the anchor digest matches, else the skeleton is reused and slots re-ground.
`Ambiguity{class,candidates,policy}`: lexical / referential / slot-multiple / under-specified /
conflicting / tool-choice / temporal. `Cost{io_bytes,io_files,spawn_ms,install_bytes,tokens,risk}` +
critical path; budget checked before confirm. Failures: stale → replan; ambiguous → popup/ask;
unsupported → nearest capability; precondition fail → no execute, replan; postcondition fail → diagnose,
compensate, ≤1 repair; timeout/lost lease → `uncertain`, probe before retry. Never retry non-idempotent
steps blindly; cache recipes with evidence, not free-form semantic hits.

## (c) Candidate additions to the spec

1. `IntentFrame` typed schema; model returns spans only, text is sliced.
2. `slot.aliases` per cell/entity with provenance; synonyms stay type-checked.
3. NIL / unresolved first-class; no argmax on ties.
4. Documented score bands and a calibration rule.
5. `plan.recipes.*`: parameterised DAG, typed slots, defaults, precondition skip, origin txn.
6. Plan cache: `PlanKey` + anchor; skeleton always, concrete plan only when anchor matches.
7. Per-step cost model, critical path, budget stop; estimate at confirm; `assumed[]` structured with a change handle.
8. Ambiguity taxonomy with per-class policy and a one-question budget.
9. Multi-witness verification, "no undeclared effects", authority counts.
10. Bounded repair loop: class → diagnosis → branch/compensate/replan ≤1; state probe after `uncertain` before retry.
11. PROV-O mapping + OpenLineage `RunEvent` facets per txn; lineage export.
12. Journal: reflog-style head, Atuin-style metadata, derived projections.
13. Saga semantic locks on declared effects, precedence/commutative rules, "no 2PC".
14. Option ladder storing source + version per field.
15. Capability matching retrieve→rerank→schema/AST validate before a step exists.
16. Ontology alignment (schema.org Action, SosA acts; OWL-S-style profile optional).
17. Deferred capability search; descriptions untrusted and effect-free.
18. Eval harness with counterfactual/anchor variants; exact-valid plan, execution success, postcondition pass, clarify rate, cost.

## (d) Top five risks

1. **Schema-valid ≠ value-right** — constrained decoding still hallucinates values. Span slicing, card
   validation, provenance floor, no inferred sole fill.
2. **Unsound reuse** — cache/semantic shortcut against changed state or tool version. Anchor CAS,
   versioned keys, re-ground on mismatch.
3. **Weak oracle** — postconditions are necessary, not sufficient; one run rewards spurious plans.
   Multiple witnesses, negative and no-undeclared-effects checks.
4. **Grounding recall and drift** — incomplete aliases, index/model drift, silent tie-breaks.
   Alias-first, NIL, blue-green index, gates, show every multi-candidate set.
5. **Capability surface as attack surface** — pages, registries, descriptions are untrusted; `ensure`
   installs have no inverse. Declared effects only, descriptions grant nothing, deny sets, fail-closed,
   consent for non-compensable steps.
