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

> **Status: implementation started (M0).** The specification is the consolidated **v3.13 + SR-11**
> edition (`docs/implementation/spec/edition.md`, 36 chapters, 491 section chunks, 772 records).
> M0 — "Addressable core" — has begun: Cargo workspace (`crates/codex-proto`, `crates/codex-graph`,
> `crates/codex-cli`) + CI, defined by `docs/implementation/plans/M0-DoR.md`. The harvest/eval
> harness is live; `data/` is git-ignored.
> `codex-engine` is a working name: it is free on crates.io, `codex` is not (Q5).

## Repository layout

| Path | What it is |
|---|---|
| `docs/implementation/` | the **normative** source: spec (`spec/edition.md` + `spec/sections/`), records (`records/{req,dec,q,nfr,sr}`), protocols `20`–`39`, plans, index — query with `tools/docs/` |
| `docs/design/` | generated for humans: six area tours (`00-overview` … `05-operations-and-engineering`), annexes, and `research/` (95 reports `2-R*`, `INDEX.md`) |
| `docs/archive/` | frozen pre-reorg tree: older spec editions (v0.1 … v3.7.1), review rounds, source conversation — provenance only |
| `crates/` | the Cargo workspace (M0 onward): `codex-proto`, `codex-graph`, `codex-cli` |
| `harvest/` | the dataset acquisition harness (families, macOS sweep, subcommand pass, census, consensus) — see `harvest/README.md` |
| `eval/` | the model measurement harness (60-doc, 150-doc, description, confidence) — see `eval/README.md` |
| `schemas/` | the data contracts (`program-card.schema.json`, worked example) — see `schemas/README.md` |
| `tools/` | doc tooling (`tools/docs/{search,get,check,build,build_design}.py`) — see `tools/docs/README.md` |
| `data/` | harvested data and cards — **git-ignored** (see `data/README.md`) |

## Start here

| Document | What it is |
|---|---|
| **[docs/implementation/index/INDEX.md](docs/implementation/index/INDEX.md)** | the one-screen index: chapters, section chunks, record counts; start every doc query here |
| **[docs/implementation/spec/edition.md](docs/implementation/spec/edition.md)** | the specification, consolidated edition of **v3.13 + SR-11** — 36 chapters and annexes |
| [docs/implementation/plans/M0-DoR.md](docs/implementation/plans/M0-DoR.md) | the M0 Definition of Ready — scope, crates, dependencies, exit criteria |
| [docs/implementation/plans/NEXT-STEPS.md](docs/implementation/plans/NEXT-STEPS.md) | the ordered plan and current state |
| [docs/implementation/plans/DEPENDENCIES.md](docs/implementation/plans/DEPENDENCIES.md) · [OPEN-ITEMS.md](docs/implementation/plans/OPEN-ITEMS.md) · [SIDE-SPRINT-language-capture.md](docs/implementation/plans/SIDE-SPRINT-language-capture.md) | library picks, open items, the deferred language-layer convergence |
| [docs/implementation/protocols/](docs/implementation/protocols/) | protocols 20–39 (dataset, capability, seed, runtime…) |
| [docs/design/research/INDEX.md](docs/design/research/INDEX.md) | 95 research reports `2-R1…2-R95` — incl. `2-R92` storage & index, `2-R93` seed content, `2-R95` language layer |
| [docs/implementation/README.md](docs/implementation/README.md) · [docs/design/README.md](docs/design/README.md) | guided tours of the two document areas |
| [docs/archive/](docs/archive/) | the pre-reorg tree, frozen (old editions, analysis rounds, source transcript) |

```bash
python3 tools/docs/search.py "<terms>"      # ranked hits over records + spec chunks
python3 tools/docs/get.py §7.2              # a section (or §7, R42, D141, SR-11)
python3 tools/docs/get.py R1                # a requirement record
python3 tools/docs/check.py                 # coverage: undefined ids, duplicates
```

## How the specification is written

Provenance marks in the text — **(binding Tn)** asserted by the owner in turn *n* of the source
conversation, **(adopted)** proposed and not objected to, **(spec)** added during synthesis — still
apply. The truth for a rule is its record (status) plus the section text; the latest edition
supersedes older ones, and nothing is lost (`docs/archive/` keeps every prior edition).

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
crates/                   Cargo workspace (M0 onward): codex-proto, codex-graph, codex-cli
docs/
  implementation/         normative: spec/ (edition.md, sections/), records/ (req, dec, q, nfr, sr),
                          protocols/ (20–39), plans/, index/
  design/                 generated for humans: 00-overview … 05-operations-and-engineering,
                          annexes/, research/ (2-R1 … 2-R95 + INDEX.md)
  archive/                frozen pre-reorg tree (old editions, analysis, source transcript)
harvest/ eval/ schemas/   harnesses and data contracts
tools/                    doc tooling (tools/docs/{search,get,check,build,build_design}.py)
data/                     harvested data and cards — git-ignored
```

## Contributing and commits

Conventions — commit format, how a specification iteration is made, what never changes in place —
are in [CONTRIBUTING.md](CONTRIBUTING.md). Changes to the design are versioned **files**, not edits
to a released one; the latest edition supersedes, and prior editions live in `docs/archive/`.

## Licence

Dual-licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT licence ([LICENSE-MIT](LICENSE-MIT))

at your option. Contributions are accepted under the same terms.

---

*This repository contains documentation and harness code. It names third-party tools and cites
their licences in the course of research; no third-party code is included.*
