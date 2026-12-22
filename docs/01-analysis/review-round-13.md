# Review round 13 — the root taxonomy and the four-part restructure

The user asked for two things at once: (1) a root-level taxonomy that makes the **system itself**
the root domain (`sys`), populated at initialisation and unified across macOS and Linux, with a
fan-out research pass to fix the leaves; (2) a restructuring of the whole specification into four
parts — conception, architecture, end-to-end system, implementation and algorithms — plus annexes
for the ledgers, with nothing dropped and with the semantic, grounding, indexing, LLM and
chain-synthesis material elaborated as deeply as possible.

| C | Ask | What was done |
|---|---|---|
| C82 | Root domain `sys` is the root node; populated at init; subdomains `sys.os`, `sys.os.kernel`, `sys.hostname`, `sys.memory`, `sys.cpu`, `sys.storage{,.volumes,.mounts}`, `sys.devices{,.disks}`, `sys.net{,.ports}` … generalised; same subtree on every platform; how each leaf is filled is the endpoint's business; the tree is relaxed-fixed; research the full taxonomy | **§7.14 The root taxonomy** — the tree, the five rules (same id/shape, nouns not tools, honest absence `@why`, extensions attach below, relaxed-fixed), the init/dynamic split, the platform source table; R198–R202; D126, D128; research `deleg_c215abca` (task 1) dispatched for the leaf-level taxonomy (Appendix L when it lands) |
| C83 | Restructure and rewrite: clear separation of concerns; four parts (conception · architecture · system end to end · implementation and algorithms) + annexes (constraints, decisions, questions, commentaries, assessments, research assumptions); self-contained per part; nothing omitted | **Edition 2 (v2.0)**: 29 chapters in four parts + Annexes A–K; every v1.2 chapter moved with its text and renumbered; cross-references remapped; contents regenerated; part openers and chapter briefs rewritten; Annex G gains the old→new map; §5, §20, §23, §26–§29 written new |
| C84 | Maximum elaboration of the semantic/fusion/hybrid/LLM parts and of the core functions (top-down, bottom-up, grounding, acquisition, indexing, linguistics, LLMs incl. embedding and reranking; chains, contracts, transactions, sessions; how they fit and what they enable) | **§5 The core ideas** (ten ideas, each with what it makes possible); **§20 the chain end to end** (twelve stages, what each component provides/assumes/enables, seven failure paths); **§23 the agent surface**; **§26 semantics, fusion and the models** (signals, fusion, query analysis, index, tiers and timings, build-time classifier, evaluation); **§27 chains** (slot kinds and resolvers, resolution algorithm, argv synthesis, universal stages, postconditions, dry-run, cost, plan cache, repair, composition, one worked chain); **§28 scheduling**; **§29 implementation notes** (binaries, crates, state layout, IPC, durability) |
| C85 | When uncertain, research further | Research batch `deleg_c215abca` (2 tasks: `sys` taxonomy; NL→chain prior art and gaps) dispatched 2026-12-22; its results fold into Appendix L, §26 and §27 |

## What moved where (Edition 1.2 → Edition 2)

| v1.2 | v2.0 | | v1.2 | v2.0 |
|---|---|---|---|---|
| Part 0 (the project) | §1 | | §16 sessions | §22 |
| §1 status | Annex K | | §17 planes | §10 |
| §2 purpose | §2 | | §18 intent | §15 |
| §3 definitions | Annex A | | §19 toolchains | §11 |
| §4 goals | §3 | | §20 domains/dev | §12 |
| §5 users | §4 | | §21 knowing | §13 |
| §6 FR | Annex B | | §22 contract | §16 |
| §7 NFR | Annex C | | §23 top-down | §14 |
| §8 architecture | §6 | | §24 service | §18 |
| §9 data model | §7 (+§7.14 new) | | §25 security | §19 |
| §10 language | §8 | | §26 performance | Annex I |
| §11 coherence | §9 | | §27 testing | Annex J |
| §12 write path | §24 | | §28 milestones | Annex D |
| §13 recall | §25 | | §29 decisions | Annex E |
| §14 interfaces | §17 | | §30 questions | Annex F |
| §15 workspace | §21 | | §31 traceability | Annex G |
| — | §5, §20, §23, §26–§29 new | | Appendix A | Annex H |

## New IDs

R198–R203 (root taxonomy rules and init population), D126–D128 (root `sys` unified taxonomy;
four-part document architecture; init snapshot pass), Q94 (leaf list of the taxonomy — pending
research).

## Round-13 research folded (v2.1, C86–C87)

`deleg_c215abca` returned `sys-taxonomy.md` (V293–V299, probe json) and
`nl-chain-core-prior-art.md`. Folded:

- **Annex L** — the `sys` taxonomy leaf by leaf (~90 leaves, ~150 cells, ceiling 200) with macOS and
  Linux sources, fields, cost and permission; the naming map (`sys.hardware.cpu` ↔ `sys.cpu`);
  prior art (CIM 2.56.0, 1,648 classes; Redfish 331 resource schemas; SMBIOS 47 types).
- **§7.14** — the prior-art paragraph, the Annex L pointer, and the correction that `ip -j route`
  exists on current iproute2.
- **§26.13** — calibrated score bands; capability matching = retrieve → rerank → schema check.
- **§27.15** — the round-13 candidate additions: span-sliced `IntentFrame`; `slot.aliases`;
  NIL; `PlanKey`; cost model + critical path; ambiguity taxonomy (7 classes); multi-witness
  verification + no-undeclared-effects; bounded diagnosed repair; PROV-O/OpenLineage export;
  saga-style semantic locks; the option ladder; the eval harness — and the five risks with where
  each is answered.
- R204–R212, D129–D132; Q94 answered.
