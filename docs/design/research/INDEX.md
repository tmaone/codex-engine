# Research — index of the dives (2-R1 … )

The reports are copied here from the pre-reorg `docs/2-research/` (plus the new rounds). Each is a working record of a research round; the normative outcomes live in the spec and the records.

| # | Report | Title |
|---|---|---|
| 1 | `2-R1-tier-rss.md` | 2-R1 — Tier RSS, measured: 0.8B/2B/4B Q4 and the embedder on an M1 (`R-IMPL-1`) |
| 2 | `2-R2-grammar-coverage.md` | 2-R2 — Grammar coverage: Contract JSON Schema → GBNF/LLGuidance (`R-IMPL-2`) |
| 3 | `2-R3-engine-choice.md` | 2-R3 — Engine choice: `ort` vs llama.cpp bindings vs `mistral.rs` for the in-process `ModelRuntime` (`R-IMPL-3 |
| 4 | `2-R4-constrained-decoding-failures.md` | 2-R4 — Constrained-decoding failure modes and the repair ladder (`R-IMPL-4`) |
| 5 | `2-R5-eval-set-construction.md` | 2-R5 — Eval-set construction: size, mix, labels, contamination (`R-IMPL-5`) |
| 6 | `2-R6-learning-lift.md` | 2-R6 — Learning lift: does a case/recipe/bandit layer improve accept rate, and at what signal volume? (`R-IMPL |
| 7 | `2-R7-deletion-propagation.md` | 2-R7 — Deletion propagation: every derived artifact, the forget procedure and its receipts (`R-IMPL-7`) |
| 8 | `2-R8-poisoning.md` | 2-R8 — Poisoning: untrusted tool output into a learned signal, and the minimum corroboration rule (`R-IMPL-8`) |
| 9 | `2-R9-lora-on-device.md` | 2-R9 — LoRA on-device: adapter size, eval gain, training cost, deletion path (`R-IMPL-9`) |
| 10 | `2-R10-write-gate-durability.md` | 2-R10 — Write-gate durability on APFS/ext4/xfs and NFS/FUSE semantics (`R-IMPL-10`) |
| 11 | `2-R11-platform-divergence.md` | 2-R11 — Platform divergence audit: macOS 27.3 vs Ubuntu 26.04 vs Alpine 3.24 (`R-IMPL-11`) |
| 12 | `2-R12-card-grounding-corpus.md` | 2-R12 — Card/grounding corpus: auto-build rate and failure taxonomy (`R-IMPL-12`) |
| 13 | `2-R13-tui-relay-corpus.md` | 2-R13 — TUI relay sanitizer corpus: adversarial ESC/OSC/bidi samples and SIGWINCH behaviour (`R-IMPL-13`) |
| 14 | `2-R14-licence-distribution-audit.md` | 2-R14 — Licence and distribution audit of model assets, and manifest signature policy (`R-IMPL-14`) |
| 15 | `2-R15-program-surface-inventory.md` | 2-R15 — The host program surface: standard directories, cryptexes, prefixes and counts (`R-PROG-1`) |
| 16 | `2-R16-program-origin-provenance.md` | 2-R16 — Program origin, version and date attribution (`R-PROG-2`) |
| 17 | `2-R17-documentation-sources-and-help-forms.md` | 2-R17 — Documentation sources and the full help-form space (`R-PROG-3`) |
| 18 | `2-R18-manpage-help-parsing.md` | 2-R18 — Parsing man pages and help text into structure (`R-PROG-4`) |
| 19 | `2-R19-argument-and-option-model.md` | 2-R19 — The argument and option model: arity, kind, parsing, and the ProgramSpec argument fields (`R-PROG-5`) |
| 20 | `2-R20-subcommand-surfaces.md` | 2-R20 — Subcommand surfaces: shape, discovery, depth, and wrappers (`R-PROG-6`) |
| 21 | `2-R21-llm-spec-extraction.md` | 2-R21 — Extracting a typed program spec from documentation with a local LLM (`R-PROG-7`) |
| 22 | `2-R22-dataset-and-licensing.md` | 2-R22 — The per-OS program-surface dataset: shape, size, licensing, harvesting (`R-PROG-8`) |
| 23 | `2-R23-on-host-extraction-budget.md` | 2-R23 — Running the extraction on a host: budget, batching, refresh, degradation (`R-PROG-9`) |
| 24 | `2-R24-harvest-safety-and-trust.md` | 2-R24 — Harvest safety and trust: running untrusted programs, and reading untrusted text (`R-PROG-10`) |
| 25 | `2-R25-model-eval-on-program-surface-dataset.md` | 2-R25 — Model evaluation on the program-surface dataset (`R-PROG-7`, benchmark) |
| 26 | `2-R26-program-surface-150-eval.md` | 2-R26 — 150-document model evaluation on the program surface: preamble ablation, cross-model arm, grammar/sche |
| 27 | `2-R27-llm-2b-characterisation.md` | 2-R27 — Qwen3.5-2B on the program-surface extraction task: performance characterisation, requirements, failure |
| 28 | `2-R28-source-yield-census.md` | 2-R28 — Source-yield census: what each documentation source contributes per card field |
| 29 | `2-R29-cross-family-consensus.md` | 2-R29 — Cross-family option consensus: is it a confidence signal? (hook `C-consensus`, step C) |
| 30 | `2-R30-description-extractive-vs-synth.md` | 2-R30 — The description field three ways: extractive floor, 2B synth, extract+compress (hook `D-description`,  |
| 31 | `2-R31-confidence-calibration.md` | 2-R31 — Confidence calibration: is the ordinal bucket enough, or does a numeric score beat it? |
| 32 | `2-R32-adapter-go-no-go.md` | 2-R32 — Per-field LoRA adapter go/no-go: options field on Qwen3.5-2B (hook `E-adapter`) |
| 33 | `2-R33-inference-grammar-engine.md` | 2-R33 — Inference engine × grammar engine matrix (Step H) |
| 34 | `2-R34-graph-prototype.md` | 2-R34 — Graph prototype: deterministic card materialisation, operation overlay and query battery |
| 35 | `2-R35-runtime-slot-fill.md` | 2-R35 — Runtime intent → slot filling on the ProgramGraph (step F2) |
| 36 | `2-R36-model-screen.md` | 2-R36 — Sub-4B model screen: verification, measurement on the 150-doc harness, and the D171 ultra-light test ( |
| 37 | `2-R37-engine-knobs.md` | 2-R37 — Engine knobs: broad `llama-cpp-2` build and runtime sweep (step K) |
| 38 | `2-R38-runtime-adapter.md` | 2-R38 — Runtime adapter trial: 2B LoRA for intent → {program, operation, args} (hooks `H-runtime-adapter` / `H |
| 39 | `2-R39-label-map.md` | 2-R39 — Curated short-label map (`R-IMPL-39`) |
| 40 | `2-R40-full-card-builder.md` | 2-R40 — Full deterministic card builder at corpus scale (`R-IMPL-40`) |
| 41 | `2-R41-operational-surface.md` | 2-R41 — Operational surface: configuration files and environment variables on the ProgramCard (`R-IMPL-41`) |
| 42 | `2-R42-ultra-tier.md` | 2-R42 — Ultra tier as a linguistic oracle: Qwen4-35B-A3B GSQ-RCO IQ2_S on the 16 GB M1 |
| 43 | `2-R43-lingual-study.md` | 2-R43 — The lingual vendoring study: floors and caps, today's adequacy, the system-level index, the test cases |
| 44 | `2-R44-lingual-pilot.md` | 2-R44 — Lingual vendoring pilot: defect fixes, the anchored produce, the 2B ablation |
| 45 | `2-R45-documentation-corpus.md` | 2-R45 — The documentation corpus: inventory, fetch, parse, doc nodes |
| 46 | `2-R46-software-leverage.md` | 2-R46 — Software leverage: what already exists that we can ingest or run at build time |
| 47 | `2-R47-embedding-study.md` | 2-R47 — Embedding layer for retrieval over everything (part 1: models, tiers, benchmark design; part 2: the me |
| 48 | `2-R48-development-landscape.md` | 2-R48 — The development landscape: per-family dev frames, harvest, cards, docs, graph |
| 49 | `2-R49-os-services-landscape.md` | 2-R49 — Baseline doc erratum (symlinked man pages) and the OS-services landscape |
| 50 | `2-R50-package-manager-landscape.md` | 2-R50 — The package-manager landscape: manager programs, config surfaces, databases, installed metadata, repos |
| 51 | `2-R51-capability-matrix.md` | 2-R51 — The capability matrix probe: capability classes, per-family satisfaction, gap installability |
| 52 | `2-R52-vm-pipeline-ubuntu.md` | 2-R52 — VM snapshot pipeline pilot (Ubuntu 26.04): native Lima VM replaces the container snapshot |
| 53 | `2-R53-vm-fedora.md` | 2-R53 — VM snapshot pipeline, Fedora 45: native Lima VM replaces the container snapshot |
| 54 | `2-R54-vm-debian.md` | 2-R54 — VM snapshot pipeline, Debian 13 (trixie): native Lima VM replaces the container snapshot |
| 55 | `2-R55-vm-arch.md` | 2-R55 — VM snapshot pipeline, Arch Linux ARM (aarch64, rolling): built cloud image + native Lima VM replaces t |
| 56 | `2-R56-vm-opensuse.md` | 2-R56 — VM snapshot pipeline, openSUSE Tumbleweed (aarch64, rolling): native Lima VM replaces the container sn |
| 57 | `2-R57-vm-alpine.md` | 2-R57 — VM snapshot pipeline, Alpine Linux 3.24 (aarch64, apk/OpenRC): native Lima VM replaces the container s |
| 58 | `2-R58-vm-gentoo.md` | 2-R58 — VM snapshot pipeline, Gentoo (aarch64, portage/emerge + OpenRC, built image): native Lima VM replaces  |
| 59 | `2-R59-vm-nixos.md` | 2-R59 — NixOS 26.11 native Lima VM (built image, `nix` owner branch) |
| 60 | `2-R60-cutover-audit.md` | 2-R60 — Cutover audit: VM-sourced snapshots, canonical family ids, rebuilt stores, retired container layer |
| 61 | `2-R61a-vm-development-ubuntu-debian.md` | 2-R61a — The development landscape reproduced from the VMs: ubuntu-26.04 + debian-13 (batch 1 of 3) |
| 61 | `2-R61b-vm-development-fedora-arch-opensuse.md` | 2-R61b — The development landscape reproduced from the VMs: fedora-45, arch, opensuse-tumbleweed (batch 2 of 3 |
| 61 | `2-R61c-vm-development-alpine-gentoo-nixos.md` | 2-R61c — The development landscape reproduced from the VMs: alpine-3.24, gentoo, nixos-26.11 (batch 3 of 3) |
| 62 | `2-R62-packages-vm.md` | 2-R62 — Package-manager landscape rebuilt from the 8 VM snapshots (VM-sourced; container layer retired) |
| 63 | `2-R63-claim-ledger.md` | 2-R63 — Claim ledger core and migration of the six existing stores (protocol 28) |
| 64 | `2-R64-system-spectrum-taxonomy.md` | 2-R64 — Full-spectrum system taxonomy: classes, enumerators, counterparts (`R-IMPL-64`) |
| 65 | `2-R65a-surface-probe-ubuntu-macos.md` | 2-R65a — the system-surface exhaustiveness probe: pilot on ubuntu-26.04 + the macOS host (`R-IMPL-65a`) |
| 65 | `2-R65b-surface-probe-7vms.md` | 2-R65b — the system-surface exhaustiveness probe: the other 7 VMs (debian, fedora, arch, opensuse, gentoo, alp |
| 65 | `2-R65c-surface-probe-macos-root.md` | 2-R65c — macOS root run closes the root-gated residue (protocol 33) |
| 66 | `2-R66a-t7-adapters-phase0.md` | 2-R66a — External T7 adapter framework + phase-0 sources (protocol 28 §7) |
| 66 | `2-R66b-t7-adapters-completion-specs.md` | 2-R66b — T7 phase-1 adapters: completion specs as option metadata (carapace-bin, withfig/autocomplete) |
| 66 | `2-R66c-t7-adapters-phase3.md` | 2-R66c — T7 phase 3 adapters: package ownership, AppStream descriptions, system schema DBs |
| 66 | `2-R66d-t7-adapters-phase4.md` | 2-R66d — T7 phase 4 adapters: NL2Bash, navi cheats, cheat cheatsheets, UnixMan Corpus |
| 67 | `2-R67-lingual-gate-calibration.md` | 2-R67 — Lingual gate `ling-gate-v1` (G-L1…G-L7), store skeleton, calibration |
| 68 | `2-R68-lingual-produce-pilot.md` | 2-R68 — Lingual produce pilot: P-*-v1 prompts on a stratified sample with 2B, 4B and ultra; the produce plan |
| 69 | `2-R69-lingual-short-span-kinds.md` | 2-R69 — Short-span lingual kinds: declared knob fields + P-knob-v2, block anchors for env/config, the short-an |
| 70 | `2-R70-ultra-card-produce-driver.md` | 2-R70 — Resumable ultra produce driver for `card.description`: 3,539 eligible cards, llama-server management,  |
| 71 | `2-R71-lingual-extraction-design.md` | 2-R71 — The lingual extraction design pass: context plan (§4b), mappable-field inventory (§4c), textual sectio |
| 72 | `2-R72-knowledge-distillation-retrieval.md` | 2-R72 — Knowledge distillation, distillation for retrieval, knowledge retrieval: three-line research pass and  |
| 73 | `2-R73-capability-accounting.md` | 2-R73 — Capability accounting across all landscapes: protocol 34 v0.1 + the package-manager operation matrix |
| 74 | `2-R74-subcommand-cards.md` | 2-R74 — Sub-command cards: schema v1.2, builder, both stores, ledger (protocol 23 §2.16) |
| 75 | `2-R75-capability-census.md` | 2-R75 — Capability census across the landscapes: programs + system (protocol 34 §4–§5) |
| 76 | `2-R76-capture-failure-scrub.md` | 2-R76 — Capture-failure scrub: the `timeout … dumped core` text out of the card stores, both stores rebuilt, l |
| 78 | `2-R78-capability-census-dev-engine.md` | 2-R78 — Capability census for the development and engine landscapes (protocol 34 §4–§5) |
| 79 | `2-R79-runtime-capability-query.md` | 2-R79 — Runtime capability query (protocol 34 at the runtime) |
| 80 | `2-R80-capability-lexicon.md` | 2-R80 — Capability query gap fixes + evidence-derived paraphrase lexicon |
| 82 | `2-R82-seed-universe-and-q-decisions.md` | 2-R82 — Seed universe protocol + owner decisions on Q104 / Q105 / Q109 (+ Q110 leaning) |
| 83 | `2-R83-q103-promotion-and-decisions.md` | 2-R83 — Q103 promotion plan and the owner decisions (Q103, Q105, Q106, Q108, Q110) |
| 84 | `2-R84-seed-pack-v0.md` | 2-R84 — Seed pack v0 prototype: manifest, packer, reader, validator, measured on the capability-lingual pack |
| 85 | `2-R85-capability-definitions.md` | 2-R85 — Capability definitions for implementation: L3 configured-state semantics, the routine binding contract |
| 86 | `2-R86-q103-promotion-run.md` | 2-R86 — Q103 promotion run (protocol 28 §15 executed: P103-1 confident, P103-2 ambiguous adjudicated, closures |
| 87 | `2-R87-learned-compositions.md` | 2-R87 — Learned semantic compositions: memory, cues and what actually works (`R-CONCEPT-1`) |
| 88 | `2-R88-prompt-synthesis.md` | 2-R88 — Prompt synthesis engine: what the evidence says about assembling prompts (`R-PROMPT-1`) |
| 89 | `2-R89-seed-universe-study.md` | 2-R89 — Seed universe: format, signing, partition, transport, retention (Q111–Q118) |
| 90 | `2-R90-atomic-claim-checker.md` | 2-R90 — Atomic-claim support checking (G-L8): local checker, thresholds, gate design (CR-004) |
| 91 | `2-R91-ledger-scale-check.md` | 2-R91 — Ledger scale check (Q107 / B9): what the data weighs today |
| 92 | `2-R92-storage-and-index-architecture.md` | 2-R92 — Storage and index architecture for the graph: survey, candidate mini-evaluations, recommendation |
| 93 | `2-R93-seed-content.md` | 2-R93 — What the seed carries: pre-built, host-captured, shared; sizes and assumptions |
| 94 | `2-R94-b4b5b6-desk.md` | 2-R94 — B4/B5/B6 desk round: ingestion leftovers, deep-research follow-ups, landscape gaps |
| 95 | `2-R95-language-layer-capture.md` | 2-R95 — Language layer capture: results on six Linux families, peculiarities, normalized sets |
| 96 | `2-R96-codex-network.md` | 2-R96 — The codex network: paired nodes, transports, shares and federation — the research behind SR-14 |
| 97 | `2-R97-ipfs-stack-and-landscape.md` | 2-R97 — The IPFS stack and the modern p2p landscape vs the codex network: touch points, adoption, what to avoi |
| 98 | `2-R98-model-classes-dynamic-quants.md` | 2-R98 — Model classes, dynamic quants and MoE/engram offload: the evidence behind SR-16 |
| 99 | `2-R99-secrets-vault-config-palette.md` | 2-R99 — Secrets vault & config command palette: research for codex |
| 100 | `2-R100-macos-filesystem-transports.md` | 2-R100 — User-space filesystem transports on macOS for the codex mount: FSKit, FUSE-T, macFUSE, NFS, File Provider |
| 101 | `2-R101-process-model-and-binary-decomposition.md` | 2-R101 — Process model and binary decomposition: the engine (`codexd`), the surfaces, the helpers |
| 102 | `2-R102-modern-plan9-transparency-landscape.md` | 2-R102 — Modern Plan-9-style transparency: resource namespaces, capability RPC, remote execution, distributed inference, the cross-OS file view (fan-out 2027-01-01) |
| 103 | `2-R103-model-tuning-and-embedder-landscape.md` | 2-R103 — Process model tuning (llama.cpp/MLX/ORT knobs, 2026 auto-tuners, the contract) and the 2026 embedder/reranker landscape with licences |
