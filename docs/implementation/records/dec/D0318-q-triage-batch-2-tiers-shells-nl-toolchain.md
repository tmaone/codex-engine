---
id: "D318"
type: "dec"
title: "Open-question triage batch 2 (tiers, shells, NL, toolchain policy) \u2014 Q16, Q17, Q18, Q49, Q54, Q56, Q57, Q58, Q59, Q60, Q61, Q84 closed on the researcher's recommendations under the owner's delegation of 2026-12-31"
status: "agreed"
defined_in: "Annex F — Open questions"
reason: "Owner delegation 2026-12-31 (open questions decided by the researcher); Q-TRIAGE.md batch 2"
refs: ["F"]
---

Owner delegation (2026-12-31): the owner trusts the researcher's judgement for the open
questions and leaves them to be decided as they become evident; preference-based amendments
can follow later. Each answer follows the spec's stated default and the shipped
implementation; the full sheet is `docs/implementation/plans/Q-TRIAGE.md`.

- **Q16** — Which shell-compatibility level is the v1 promise? → **fish, zsh, bash, and POSIX sh (`dash`) via the bash adapter; csh/ksh/tcsh listed, not adapted.**
- **Q17** — Which tier is the default on a machine that could run either? → **`personal`.**
- **Q18** — Does `machine` mode ship in v1 or after `personal` is usable? → **after `personal` is usable (not v1).**
- **Q49** — Is `?` the only escape into the planner? → **yes, for now.**
- **Q54** — Does NL need a model at all? → **no — the deterministic subset handles the intent grammar; a model is optional.**
- **Q56** — When install is not permitted, does the plan stop or offer the nearest capability? → **offer the nearest capability, stop the install step, report both.**
- **Q57** — Is a small model ever required for the intent endpoint? → **no.**
- **Q58** — Should the baseline toolchain install itself on first run? → **no — report only; install on explicit `ensure`.**
- **Q59** — Which small model, if any, ships as the optional parser? → **none ships in the binary; the M3.5 roster picks the candidate (Qwen3.5-4B class).**
- **Q60** — Are the extension families a fixed set? → **yes for v1.**
- **Q61** — Is the toolchain per workspace or per session? → **per workspace.**
- **Q84** — Is the intent plan literally a contract? → **yes — the plan is the typed contract (envelope, steps, re-validation).**

Closes Q16, Q17, Q18, Q49, Q54, Q56, Q57, Q58, Q59, Q60, Q61, Q84 (Annex F 'Decides' column updated to point here).
