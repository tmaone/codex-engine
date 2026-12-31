---
id: "D323"
type: "dec"
title: "Open-question triage batch 7 (toolchain, dev, containers, seeds, types) \u2014 Q15, Q62, Q70, Q71, Q72, Q73, Q74, Q75, Q76, Q77, Q78, Q79, Q80, Q81, Q82, Q83 closed on the researcher's recommendations under the owner's delegation of 2026-12-31"
status: "agreed"
defined_in: "Annex F — Open questions"
reason: "Owner delegation 2026-12-31 (open questions decided by the researcher); Q-TRIAGE.md batch 7"
refs: ["F"]
---

Owner delegation (2026-12-31): the owner trusts the researcher's judgement for the open
questions and leaves them to be decided as they become evident; preference-based amendments
can follow later. Each answer follows the spec's stated default and the shipped
implementation; the full sheet is `docs/implementation/plans/Q-TRIAGE.md`.

- **Q15** — How many components get an authored recipe in the seed, chosen by what? → **the curated seed set as shipped; grow by contribution.**
- **Q62** — When does `gc` remove an artifact? → **when unreferenced by any lock/workspace and older than the retention window; never a referenced one.**
- **Q70** — Is the default set installed whole on first query, or only the named tool? → **only the named tool (lazy).**
- **Q71** — What is the threshold for "default" tools? → **the curated default tier, not a numeric cutoff.**
- **Q72** — Are languages tiered as in §12.3? → **yes.**
- **Q73** — Should `dev.files` views exist without their toolset? → **yes — read-only views.**
- **Q74** — Is container a root domain? → **closed — D99: yes as a graph domain; the CLI surface is `codex machine containers`.**
- **Q75** — Where do default toolsets live for seeding? → **in the repo `seeds/` as shipped.**
- **Q76** — Is Terraform default or optional? → **optional.**
- **Q77** — Embed mime-db and linguist, parse shared-mime-info at runtime? → **as shipped (embedded tables + runtime parse).**
- **Q78** — Is `type.<mime>` the join node to views and tools? → **yes.**
- **Q79** — Which popularity sources count? → **the shipped set as ingested in M8.0.**
- **Q80** — Are ranking weights fixed? → **fixed and versioned; no learning in v1.**
- **Q81** — Should Nix be installed by default? → **no — offered (R178), not installed.**
- **Q82** — Are catalogue dumps cached or shipped? → **cached, not shipped.**
- **Q83** — Do we parse NixOS option modules for config paths? → **yes — as shipped (SR-13).**

Closes Q15, Q62, Q70, Q71, Q72, Q73, Q74, Q75, Q76, Q77, Q78, Q79, Q80, Q81, Q82, Q83 (Annex F 'Decides' column updated to point here).
