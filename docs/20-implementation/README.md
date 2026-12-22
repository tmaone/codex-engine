# 20 — implementation (`codex-engine-implementation`)

Notation: **20** is the implementation domain. `20-codex-engine-implementation-research.md` is the master
roadmap. Intermediate rounds are `20-11`, `20-12`, `20-13`, … — each is one focused work package
that researches, specifies in more detail, builds and reviews one component before the next
begins. A round closes only when its exit criteria and its review pass; the next round's inputs
are the spec (v2.6+), the previous round's artifacts, and the open research items it inherits.

## Research notation (implementation research)

The roadmap's §6 research agenda is executed as **implementation research** — the
`codex-engine-implementation-research` phase that precedes round `20-11`:

| Node | Meaning |
|---|---|
| `20-implementation-research` | the roadmap itself: `20-codex-engine-implementation-research.md` — assessment, architecture, rounds, research agenda, risks |
| `20-R1` … `20-R14` | one implementation-research report per agenda item `R-IMPL-1` … `R-IMPL-14`, under `research/` |
| `20-10` | the consolidated implementation-research report: `20-10-implementation-research-report.md` — every item, the cross-item synthesis and the annexes |
| `research/data/` | raw fan-out evidence (per-item provider results, host probes) — cited by the reports |
| `research/PROGRESS.md` | the fan-out progress and search-quality log |
| `research/verification-log.md` | implementation-research claim verdicts (`IR-V<n>` rows) |

Item numbering: `20-R<n>` maps 1:1 to `R-IMPL-<n>`; the file slug names the topic, e.g.
`research/20-R2-grammar-coverage.md`. When a round's own research question in §5 is distinct from
the agenda it is folded into the agenda item named in that §5 row (the mapping is in the
consolidated report, §1.4).

## Files

| File | Scope |
|---|---|
| `20-codex-engine-implementation-research.md` | master roadmap: assessment, architecture, rounds `20-11…`, research agenda `R-IMPL-1…14`, risks |
| `20-10-implementation-research-report.md` | consolidated research report: roadmap items, one section per `20-R<n>`, annexes |
| `research/20-R<n>-<slug>.md` | per-item report: research question, elaboration, background, fan-out findings, try-outs and evaluation, observations, suggestions, conclusion, sources |
| `research/data/` | raw probes and provider output |
| `research/verification-log.md` | `IR-V` verdict rows |
| `20-11-*.md` … | implementation rounds (created as they start) |

The specification is `docs/10-specification/codex-engine-spec-v2.6.md`; field research is
`docs/02-research/`; reviews are `docs/04-review/`.
