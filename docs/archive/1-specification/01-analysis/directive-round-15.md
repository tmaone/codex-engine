# Round 15 — model runtime, learning and soft memory tiers (directive, v2.6)

**Date:** 2026-12-22 · **Source:** owner directive (main model, no external review).

The specification absorbs a new core capability: (1) relaxed, soft runtime memory tiers —
`slim` 400–700 MB, `standard` 2.0–2.5 GB, `max` 4–5 GB including a local LLM; `max` may become
the default if the natural-language path warrants it; (2) engine-owned model/asset management —
content-addressed cache, manifests, verification, loading, parameterisation, updates and GC with
no package manager and no external daemon; (3) machine learning as a core subsystem — signals,
preference/case/procedural memory, learned ranking, optional offline LoRA, with consent, audit
and deletion.

Landed in spec v2.6 as §30 (Models and assets), §31 (Learning), §26.8 + Annex I.6 (tiers),
Annex N (record), R235–R248, D134–D140, NFR65–NFR69. Research: `docs/1-specification/02-research/learning-and-model-runtime.md`.
Implementation roadmap: `docs/3-implementation/20-codex-engine-implementation-research.md`.
