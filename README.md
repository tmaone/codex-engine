# Codex Engine

A local, per-machine runtime that turns a machine's live configuration surface — environment
variables, `$PATH` binaries, configuration files of every common format, installed shells, package
manager state, scheduled routines — into **one lazily materialised, typed, addressable graph**, and
serves that graph from a single state to two clients: an interactive terminal front end (TUI/REPL)
and an MCP server for AI agents.

The bet: an agent that needs to change a shell path should **resolve** a named cell, **recall** a
ranked set of annotated candidates when the name is unknown, and **mutate** a specific block of a
real file with a validated, reversible write — instead of searching, grepping, reading, guessing and
writing back on every prompt, on every machine. Rust, single daemon per machine, small surface.

> **Status: specification only — no Rust code yet; the harvest/eval harness is live.** The design is at **v3.7.1** (Edition 3.7.1: §33 the knowledge root, §34 capability accounting and the system landscape — Annexes T/U/V — the claim ledger (2,614,915 claims) with 17 T7 adapters, the lingual vendor gate v1.2 and context plan, the capability record with levels L0–L3, the 51-class system surface, the VM snapshot pipeline, sub-command cards, the five-domain capability census (the development and engine landscapes built) and the deterministic runtime capability query with its paraphrase lexicon: 194 records, hit@1 91.7 %) and open for review. The program-surface baseline dataset (9 families, aarch64) is harvested under `data/programs/`.
> `codex-engine` is a working name: it is free on crates.io, `codex` is not (Q5).

## Repository layout

| Path | What it is |
|---|---|
| `docs/` | everything that produces and supports the specification: `1-specification/` (the spec editions, analysis, requirements, background research), `2-research/` (research reports `2-R*`, dataset reports `2-12`, data), `3-implementation/` (research roadmaps, protocols `22`–`34`) |
| `harvest/` | the dataset acquisition harness (families, macOS sweep, subcommand pass, census, consensus) — see `harvest/README.md` |
| `eval/` | the model measurement harness (60-doc, 150-doc, description, confidence) — see `eval/README.md` |
| `schemas/` | the data contracts (`program-card.schema.json`, worked example) — see `schemas/README.md` |
| `data/` | harvested data and cards — **git-ignored** (see `data/README.md`); LFS/DVC later |

## Start here

| Document | What it is |
|---|---|
| **[docs/1-specification/codex-engine-spec-v3.7.1.md](docs/1-specification/codex-engine-spec-v3.7.1.md)** | the specification, **Edition 3.7.1** — I Conception (§1–§5) · II Architecture (§6–§19) · III The system end to end (§20–§23) · IV Implementation and algorithms (§24–§34) · Annexes A–V. Read §1, §5, §20, then Annexes E, F, T, U and V |
| [docs/3-implementation/20-codex-engine-implementation-research.md](docs/3-implementation/20-codex-engine-implementation-research.md) | the implementation research roadmap (`codex-engine-implementation-research`) — from the spec into code, research agenda `R-IMPL-1…14`, intermediate rounds `20-11…` |
| [docs/2-research/2-10-implementation-research-report.md](docs/2-research/2-10-implementation-research-report.md) | the consolidated implementation-research report — all 14 research items `R-IMPL-1…14`, cross-item synthesis, annexes |
| [docs/1-specification/02-research/learning-and-model-runtime.md](docs/1-specification/02-research/learning-and-model-runtime.md) | round-15 research — local LLM runtimes, constrained decoding, asset stores, learning and deletion governance |
| [docs/1-specification/01-analysis/review-round-14.md](docs/1-specification/01-analysis/review-round-14.md) | the round-14 five-lens audit — all 62 lens findings and C87-1…C87-37 absorbed; full record in Annex M |
| [docs/1-specification/01-analysis/review-round-13.md](docs/1-specification/01-analysis/review-round-13.md) | the round-13 asks (C82–C85) — root taxonomy, four-part restructure, core elaboration; the old→new chapter map |
| [docs/1-specification/01-analysis/review-round-12.md](docs/1-specification/01-analysis/review-round-12.md) | the round-12 answers (C65–C81) to D1–D20 — intermediate response, `sys`, defaults, build-time seeding, Nix substrate question |
| [docs/1-specification/01-analysis/review-round-11.md](docs/1-specification/01-analysis/review-round-11.md) | the round-11 comments (C61–C64) — execution contract, top-down grounding, `net` |
| [docs/1-specification/codex-engine-spec-v0.12.md](docs/1-specification/codex-engine-spec-v0.12.md) | the last numbered iteration before the Edition 1 restructure |
| [docs/1-specification/01-analysis/review-round-10.md](docs/1-specification/01-analysis/review-round-10.md) | the round-10 comments (C58–C60) — file-type universe, package catalogues, Nix as resource |
| [docs/1-specification/01-analysis/review-round-9.md](docs/1-specification/01-analysis/review-round-9.md) | the round-9 comments (C56–C57) — the `dev` domain, toolsets, `container`, filetype views |
| [docs/1-specification/01-analysis/review-round-8.md](docs/1-specification/01-analysis/review-round-8.md) | the round-8 comments (C53–C55) — service attachment, updates, daemon segment, motion |
| [docs/1-specification/01-analysis/review-round-7.md](docs/1-specification/01-analysis/review-round-7.md) | the round-7 comments (C51–C52) — toolchains and the grounding layer |
| [docs/1-specification/01-analysis/review-round-6.md](docs/1-specification/01-analysis/review-round-6.md) | the round-6 comments (C49–C50) — licence policy and the NL intent endpoint |
| [docs/1-specification/01-analysis/review-round-5.md](docs/1-specification/01-analysis/review-round-5.md) | the round-5 comments (C42–C48) — configuration planes, 25 themes, glyph grammar |
| [docs/1-specification/01-analysis/review-round-4.md](docs/1-specification/01-analysis/review-round-4.md) | the round-4 comments (C33–C41) — depth, pointer, fonts, themes |
| [docs/1-specification/01-analysis/review-round-3.md](docs/1-specification/01-analysis/review-round-3.md) | the round-3 comments (C24–C32) — the session journal, bars, glyphs, borders, metric widgets |
| [docs/1-specification/01-analysis/review-round-2.md](docs/1-specification/01-analysis/review-round-2.md) | the 8 workspace comments (C16–C23) that produced v0.3: panes, hosting, bars, find modal |
| [docs/1-specification/01-analysis/review-round-1.md](docs/1-specification/01-analysis/review-round-1.md) | the 15 review comments that produced v0.2, where each landed, and the positions that can be overturned |
| [docs/1-specification/01-analysis/requirements-register.md](docs/1-specification/01-analysis/requirements-register.md) | every goal, requirement, decision and open question by ID (G / NG / R / NFR / D / Q) with source turn, status and priority |
| [docs/1-specification/02-research/verification-log.md](docs/1-specification/02-research/verification-log.md) | external claims checked against primary sources (V1–V66) |
| [docs/1-specification/02-research/tui-paradigms.md](docs/1-specification/02-research/tui-paradigms.md) | the TUI research behind §15: hosting, bars, keys, find modal, micro-panes, themes |
| [docs/1-specification/02-research/modern-cli-landscape.md](docs/1-specification/02-research/modern-cli-landscape.md) | the survey behind the provider defaults: the modern CLI class, a rubric, and 59 API-validated repositories |
| [docs/1-specification/01-analysis/turn-by-turn-analysis.md](docs/1-specification/01-analysis/turn-by-turn-analysis.md) | how the 8-turn source conversation became requirements |
| [docs/1-specification/00-source/](docs/1-specification/00-source/) | the original export (RTF) and its verbatim turn-by-turn transcript |
| [docs/1-specification/codex-engine-spec-v0.1.md](docs/1-specification/codex-engine-spec-v0.1.md) | the previous iteration, kept for diffing |

The full index, with reading order and how to comment, is
[docs/README.md](docs/README.md) (the three-stage map) and
[docs/1-specification/README.md](docs/1-specification/README.md) (the specification set, in reading
order).

## How the specification is written

Three provenance marks appear on every claim, and nothing is unmarked:

- **(binding Tn)** — asserted by the user in turn *n* of the source conversation; holds unless changed.
- **(adopted)** — proposed in the source and never objected to; carried forward, reversible at review.
- **(spec)** — added during synthesis, because the source did not address it or verification showed
  the source's version would not work (listed in Appendix A).

Review comments are most useful **against an ID** (`R6: this should also cover env -u`,
`D21: reject, one process only`, `Q16: close at L1`). See [CONTRIBUTING.md](CONTRIBUTING.md).

## Roadmap

Milestones are proposals; the exit criterion is the gate, not the week (spec §18).

| M | Name | One line |
|---|---|---|
| M0 | Addressable core | `codex get env.PATH --json`, `codex tree fs.~ --depth 2` on macOS and Linux, cold, ≤ 80 ms |
| M1 | Write path | block-anchored, validated, atomic, reversible edits with snapshots, `@prev`, rollback |
| M1.5 | Language core | `codex-lang` parser/evaluator; functions as nodes; `fn.user.*`; L0–L1 |
| M2 | Discovery (lexical + fuzzy) | tantivy index + path dictionary, `recall`, redaction |
| M2.5 | Layers, components, context, switches | `@layers`, `comp.*`, `ctx.*`, `@switches` for the top 30 binaries |
| M3 | Semantic tier | lazy embedder, 1-bit sidecar, hybrid RRF, blue-green rebuild |
| M4 | Agent surface | `rmcp` stdio bridge, grants, audit, confirm tokens |
| M5 | Machine coverage | zsh/bash adapters, brew/apt/nix, shells, TUI 3-pane |
| M5.5 | Workspace | pane tree, hosting (relay + handover), micro-panes, two bars, find modal, themes, job sheets |
| M5.5b | Depth, pointer, fonts, themes | layer compositor + scrim, gradients, view strip, mouse, glyph tiers, font set, six themes + `theme = terminal` |
| M5.9 | Planes, glyph grammar, themes 25 | plane model + view, env cells with chains, env discovery cards, 25-theme set |
| M8.5 | Contract and top-down resolution | envelope, nodes, result chain, arbitration, slot resolver, TUI ghost/popup, net.* cells |
| M8.0 | Knowledge seeds: type universe + catalogues | merged type record, recognition cell, catalogue ingest, popularity/ranking, classification, Nix sweep + option knowledge, Nix counter-offer |
| M7.5 | Dev domain | dev/container domains, subdomain seeds, OS baselines, dev.lang toolchains, dev.files views, dev.db default set, LSP registry |
| M7.0 | Service attachment and motion | `codex service` for launchd/systemd/OpenRC, update handoff, daemon segment, motion system |
| M6.7 | Toolchains and grounding | toolchain grammar + lock, baseline + extensions, grounding pipeline, learning layer, artifact gc |
| M6.5 | Intent compiler | intent parser + grounding, capability ensure, typed plan, dry-run/undo, verification, agent surface |
| M5.7 | Journal and metrics | session steps, 8 KiB card, catalog, preamble query, find section 4, echo, glyph/border tokens, `@hist` rings, metric widgets |
| M6 | Routines and polish | jobs as nodes, cron, reranker flag, seed, `codex-elevated` |

## Repository layout

```
docs/                 three stages — see docs/README.md
  1-specification/                   everything that produces the specification
    00-source/                         the original conversation, verbatim
    01-analysis/                       turn-by-turn analysis, requirements register, review rounds
    02-research/                       background research of the specification (V rows) + data
    03-inspiration/                    the visual hint and notes
    04-review/                         review material, lens audits, tooling, out/
    codex-engine-spec-v*.md            the specification editions (v0.1 … v2.6), at this root
  2-research/                        the research questions we investigated (R-IMPL-1…14)
    2-R1…2-R14-*.md                    one report per research item
    2-10-implementation-research-report.md   the consolidated report
    README.md · PROGRESS.md · verification-log.md · data/
  3-implementation/                  the roadmap and, as they open, the rounds 20-11…
    20-codex-engine-implementation-research.md   the implementation research roadmap
```

Code will appear as a Cargo workspace under `crates/` from M0 (spec §8.1); nothing is built yet.

## Contributing and commits

Conventions — commit format, how a specification iteration is made, what never changes in place —
are in [CONTRIBUTING.md](CONTRIBUTING.md). Changes to the design are versioned **files**, not edits
to a released one: v0.2 stays on disk when v0.3 is written, so it can be diffed.

## Licence

Dual-licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT licence ([LICENSE-MIT](LICENSE-MIT))

at your option. Contributions are accepted under the same terms.

---

*This repository contains documentation only. It names third-party tools and cites their licences in
the course of research; no third-party code is included.*
