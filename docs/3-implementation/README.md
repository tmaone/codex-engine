# 3 — implementation (`3-implementation/`): the research roadmap and the build rounds

Notation: **20** is the implementation domain (the numbers inside file names stay `20-…` as the
roadmap's own notation). `20-codex-engine-implementation-research.md` is the master
roadmap. Intermediate rounds are `20-11`, `20-12`, `20-13`, … — each is one focused work package
that researches, specifies in more detail, builds and reviews one component before the next
begins. A round closes only when its exit criteria and its review pass; the next round's inputs
are the spec (v2.6+), the previous round's artifacts, and the open research items it inherits.

This folder is stage 3 of `docs/`: the specification is `docs/1-specification/` (background
research in `docs/1-specification/02-research/`, reviews in `docs/1-specification/04-review/`) and
the research this roadmap commissions is the separate set in `docs/2-research/`.

## Research notation (implementation research)

The roadmap's §6 research agenda is executed as **implementation research** — the
`codex-engine-implementation-research` phase that precedes round `20-11`:

| Node | Meaning |
|---|---|
| `20-implementation-research` | the roadmap itself: `20-codex-engine-implementation-research.md` — assessment, architecture, rounds, research agenda, risks |
| `2-R1` … `2-R14` | one implementation-research report per agenda item `R-IMPL-1` … `R-IMPL-14`, under `../2-research/` |
| `2-10` | the consolidated implementation-research report: `2-10-implementation-research-report.md` — every item, the cross-item synthesis and the annexes |
| `../2-research/data/` | raw fan-out evidence (per-item provider results, host probes) — cited by the reports |
| `../2-research/PROGRESS.md` | the fan-out progress and search-quality log |
| `../2-research/verification-log.md` | implementation-research claim verdicts (`IR-V<n>` rows) |

Item numbering: `2-R<n>` maps 1:1 to `R-IMPL-<n>`; the file slug names the topic, e.g.
`../2-research/2-R2-grammar-coverage.md`. When a round's own research question in §5 is distinct from
the agenda it is folded into the agenda item named in that §5 row (the mapping is in the
consolidated report, §1.4).

## Files

| File | Scope |
|---|---|
| `20-codex-engine-implementation-research.md` | master roadmap: assessment, architecture, rounds `20-11…`, research agenda `R-IMPL-1…14`, risks |
| `22-program-surface-dataset-protocol.md` | dataset protocol (snapshots, program dirs, docs, subcommands) |
| `23-program-card-expression-protocol.md` | ProgramCard expression protocol: fields, derivation DAG, stages 0–6, graph sketch |
| `24-program-graph-protocol.md` | ProgramGraph protocol (v0.1): node/edge types, operation overlay (D168–D170), resolver, exact + semantic query surface; prototype in `probes/graph/` |
| `25-configuration-state-protocol.md` | configuration-state protocol (v0.1): declared / observed / effective planes, layers and precedence, system configuration landscape, evidence tiers T1–T6, capture pass |
| `26-lingual-vendor-protocol.md` | lingual vendoring protocol (v0.1): asset record, 17 kinds with floors and caps, anchored-prompt family, gate G-L1…G-L7, releases, store layout `data/lingual/`, coverage queries, system-level subjects; companion to `2-R43` |
| `27-documentation-corpus-protocol.md` | documentation corpus protocol (draft v0.1): levels program/system/development, sources and fetch-when-missing rule, the doc record, graph `doc` node + edges, coverage and the missing level, lingual treatment, execution plan; companion to `2-R28`/`2-R43` and amended into 22/24/26 |
| `28-knowledge-root-protocol.md` | knowledge root (v0.1): subject × claim × source, six subject classes, tiers T1–T9, the predicate × tier authority matrix, admission rules, the licence ledger, the adapter contract |
| `29-routine-protocol.md` | routine protocol (v0.1): named chain macros with a function contract, three authors, card-grounded steps, outputs as attributes + subgraph + grounded statement |
| `30-artifact-protocol.md` | artifact protocol (v0.1): things an execution encountered, used or changed — path, dir, url, config, plugin, service, archive, repo, socket; credentials locator + hash only |
| `31-capability-normalization-protocol.md` | capability & normalization (v0.1): a capability is a function, not a name or a version; as-shipped / by equivalent / gap → package / no equivalent |
| `32-vm-snapshot-pipeline-protocol.md` | VM snapshot pipeline (v0.1): one native Lima VM per family, pinned cloud image + sha256, capture booted, verify fails on any loss, trim, container retirement |
| `33-system-surface-exhaustiveness-protocol.md` | system surface (v0.1): the 51 classes in 20 groups, discovery modes, the exhaustiveness proof (census, diff, negatives, mode), cross-OS correspondence as claims |
| `34-capability-accounting-protocol.md` | capability accounting (v0.1 + built instances): the capability record, the level facet L0–L3, per-landscape derivation, the census, the operation matrix, routine binding |
| `35-seed-universe-protocol.md` | seed universe: seed pack format, the family/host/`all`/superpack set, install-time fetch and verification |
| `36-learned-compositions-protocol.md` | learned compositions (v0.1, folded in v3.8 as §31.13): the `comp` record, captured context signature, seven dispositions (no learned allow), labels/witnesses, lifecycle, consultation block k ≤ 3, evaluation |
| `37-prompt-synthesis-protocol.md` | prompt synthesis (v0.1, folded in v3.10 as §35): PromptPlan record, ten blocks, precedence, six modes, budgets, contracts, security, versions, gate, ladder, user-visible |
| `38-user-layer-protocol.md` | the user layer and profiles (v0.1, folded in v3.12 as §36): profile manifest, kinds, lineage, export/import through the write gate, secrets as references, `user` root domains |
| `2-10-implementation-research-report.md` | consolidated research report: roadmap items, one section per `2-R<n>`, annexes |
| `../2-research/2-R<n>-<slug>.md` | per-item report: research question, elaboration, background, fan-out findings, try-outs and evaluation, observations, suggestions, conclusion, sources |
| `../2-research/data/` | raw probes and provider output |
| `../2-research/verification-log.md` | `IR-V` verdict rows |
| `20-11-*.md` … | implementation rounds (created as they start) |

The specification is `docs/1-specification/codex-engine-spec-v3.7.md`; field research is
`docs/1-specification/02-research/`; reviews are `docs/1-specification/04-review/`.
