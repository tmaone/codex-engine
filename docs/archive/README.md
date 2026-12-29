# docs/ — Codex Engine: specification → research → implementation

Three stages, three folders, numbered in the order they are consumed. Every document in the
repository lives in exactly one of them.

| Stage | Folder | What it holds | Start here |
|---|---|---|---|
| **1** | `1-specification/` | Everything that produces and supports the specification: the verbatim source conversation, its analysis and requirements register, the **background research** the chapters cite, the inspiration, the review rounds, and the specification editions (`v0.1` … `v3.7.1`) at the folder root | [`1-specification/README.md`](1-specification/README.md) · **[the spec: `1-specification/codex-engine-spec-v3.7.1.md`](1-specification/codex-engine-spec-v3.7.1.md)** |
| **2** | `2-research/` | The **self-contained research set** the roadmap asks for: one report per research question `R-IMPL-1…14` (`2-R1` … `2-R14`), the consolidated report `2-10`, the protocol and report standard, the progress log, the claim log and the raw evidence under `data/` | [`2-research/README.md`](2-research/README.md) · **[`2-research/2-10-implementation-research-report.md`](2-research/2-10-implementation-research-report.md)** |
| **3** | `3-implementation/` | The implementation process: the research roadmap (`20-codex-engine-implementation-research.md`), the protocols (`22` dataset, `23` program cards, `24` program graph, `25` configuration state, `26` lingual vendor, `27` documentation corpus, `28` knowledge root, `29` routines, `30` artifacts, `31` capability normalization, `32` VM snapshot pipeline, `33` system-surface exhaustiveness, `34` capability accounting) and, as they open, the round packages `20-11`, `20-12`, … each of which researches, specifies, builds and reviews one component | [`3-implementation/README.md`](3-implementation/README.md) · **[`3-implementation/20-codex-engine-implementation-research.md`](3-implementation/20-codex-engine-implementation-research.md)** |

## The two research folders

They are different things and are kept apart by the stage number:

- **`1-specification/02-research/`** — *background research of the specification*. One file per
  design round, the chapters' citations and Annexes, the specification's claim log
  (`verification-log.md`, `V` rows) and its probes. It answers "where did this chapter's number
  come from".
- **`2-research/`** — *the research questions we investigated*. The `R-IMPL-n` agenda of the
  implementation roadmap, executed as one report per question, with its own protocol
  (`README.md`), progress log (`PROGRESS.md`), claim log (`verification-log.md`, `IR-V` rows) and
  evidence (`data/`). It answers "what did we find out before writing code".

## Naming

| Pattern | Meaning |
|---|---|
| `1-specification/`, `2-research/`, `3-implementation/` | the stage folders |
| `1-specification/00-source`, `01-analysis`, `02-research`, `03-inspiration`, `04-review` | the specification subtasks, in the order they feed the spec |
| `1-specification/codex-engine-spec-vX.Y.md` | the specification editions, at the specification folder's root |
| `2-research/2-R<n>-<slug>.md` | research report for agenda item `R-IMPL-<n>` — `R-IMPL-n` is the stable ID used inside documents and in the roadmap |
| `2-research/2-10-implementation-research-report.md` | the consolidated research report — every item, the cross-item synthesis, the annexes |
| `3-implementation/20-<name>.md`, `20-1x-*.md` | the implementation roadmap and its round packages (`20-11` … `20-21`) |

## Where to start

- **Reviewing the design** → `1-specification/codex-engine-spec-v3.7.1.md`; the reading order and the
  review conventions are in [`1-specification/README.md`](1-specification/README.md).
- **Planning or starting the build** → [`3-implementation/20-codex-engine-implementation-research.md`](3-implementation/20-codex-engine-implementation-research.md).
- **Checking what was researched before coding** → [`2-research/2-10-implementation-research-report.md`](2-research/2-10-implementation-research-report.md).
- **Checking whether a number is true** → the claim log of the stage that asserts it:
  `1-specification/02-research/verification-log.md` (`V` rows) or `2-research/verification-log.md`
  (`IR-V` rows).

## Status

Specification only — no code yet. The design is at **v3.7.1** (Edition 3.7.1, 2026-12-27); the
implementation-research pass over the roadmap's `R-IMPL-1…14` is complete
(`2-research/2-10-implementation-research-report.md`); round `20-11` is the first build package.
The full per-file index of the specification set, in reading order, is
[`1-specification/README.md`](1-specification/README.md).
