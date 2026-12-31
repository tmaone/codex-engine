---
id: "D322"
type: "dec"
title: "Open-question triage batch 6 (planes, env, consent, elevation) \u2014 Q43, Q44, Q46, Q47, Q51, Q53, Q55, Q63, Q68, Q96, Q97, Q98, Q99, Q100, Q101, Q102 closed on the researcher's recommendations under the owner's delegation of 2026-12-31"
status: "agreed"
defined_in: "Annex F — Open questions"
reason: "Owner delegation 2026-12-31 (open questions decided by the researcher); Q-TRIAGE.md batch 6"
refs: ["F"]
---

Owner delegation (2026-12-31): the owner trusts the researcher's judgement for the open
questions and leaves them to be decided as they become evident; preference-based amendments
can follow later. Each answer follows the spec's stated default and the shipped
implementation; the full sheet is `docs/implementation/plans/Q-TRIAGE.md`.

- **Q43** — Which plane does the view open on? → **`user-shell`.**
- **Q44** — Does the multi-context view generalise to non-env settings, or is env the first instance? → **the model is generic (planes); env is the first instance.**
- **Q46** — May the view edit `user-login` (launchctl domain) without a per-write confirmation? → **no — confirmation required (or a grant).**
- **Q47** — Is the `strings` scan for env names on by default? → **off; opt-in.**
- **Q51** — May the planner install a tool without a per-install confirmation? → **no — confirmation or a grant.**
- **Q53** — Are confirmed plans immutable (re-validated by CAS, never edited)? → **yes.**
- **Q55** — Is the dry-run text the undo journal's source? → **yes — the staged plan is the journal's source.**
- **Q63** — Default scope: user or system? → **user (matches `daemon.mode` default `user`).**
- **Q68** — Should the daemon segment show other users' jobs? → **no.**
- **Q96** — Is contextual elevation triggered by the session focus, by the argument kinds, or both? → **by the argument kinds.**
- **Q97** — Is a shadowing confirmation per session or persisted per user? → **per session.**
- **Q98** — Does a load-time ambiguity block the verb (hard error) or warn and defer to the call? → **warn and defer.**
- **Q99** — Is `@clear` allowed on a `pkg`/`job` call that needs `PATH`? → **no — refuse.**
- **Q100** — How does the runtime refuse? (the 2B never uses the error branch) → **structural refusal (capability/schema gate), never a model-emitted error.**
- **Q101** — Should the resolver refuse a low-confidence behaviour? → **no — return ranked candidates with confidence.**
- **Q102** — Is there a third, cross-program behaviour vocabulary above the `(name, label)` ops? → **no in v1.**

Closes Q43, Q44, Q46, Q47, Q51, Q53, Q55, Q63, Q68, Q96, Q97, Q98, Q99, Q100, Q101, Q102 (Annex F 'Decides' column updated to point here).
