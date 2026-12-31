---
id: "D324"
type: "dec"
title: "Open-question triage batch 8 (network, contracts, taxonomy, scale) \u2014 Q66, Q85, Q86, Q87, Q90, Q91, Q92, Q93, Q94, Q95, Q107, Q119 closed on the researcher's recommendations under the owner's delegation of 2026-12-31"
status: "agreed"
defined_in: "Annex F — Open questions"
reason: "Owner delegation 2026-12-31 (open questions decided by the researcher); Q-TRIAGE.md batch 8"
refs: ["F"]
---

Owner delegation (2026-12-31): the owner trusts the researcher's judgement for the open
questions and leaves them to be decided as they become evident; preference-based amendments
can follow later. Each answer follows the spec's stated default and the shipped
implementation; the full sheet is `docs/implementation/plans/Q-TRIAGE.md`.

- **Q66** — Is `SO_REUSEPORT` used? → **no — a single socket owner.**
- **Q85** — Who arbitrates conflicts? → **the daemon arbiter (leases, ORD-176).**
- **Q86** — Does a running node get preempted? → **no preemption; leases expire.**
- **Q87** — Is `uncertain` distinct from `failed`? → **yes.**
- **Q90** — Are denied paths ever shown? → **no — the denial is shown, not the path.**
- **Q91** — Are `net.port.listen` results partial without root? → **yes, marked partial.**
- **Q92** — Is `net.addr.public` cached? → **yes, short TTL, marked cached.**
- **Q93** — Should Nix be the universal package substrate (nixpkgs base + native fallback)? → **yes — as designed and shipped (SR-13, M8.0).**
- **Q94** — What is the exact leaf list of the `sys` taxonomy? → **generated from the seed type universe, not hand-fixed.**
- **Q95** — Should `files("md")` sniff content types eagerly, or only when inconclusive? → **only when the extension is inconclusive.**
- **Q107** — How does the ledger scale at ≈ 94k options × ~4 predicates × tiers? → **derived and lazy; measure before scaling (a spike, not a design change).**
- **Q119** — How does a routine capture an arbitrary binary — recipe or generic proxy? → **generic proxy fallback, recipe override where one exists.**

Closes Q66, Q85, Q86, Q87, Q90, Q91, Q92, Q93, Q94, Q95, Q107, Q119 (Annex F 'Decides' column updated to point here).
