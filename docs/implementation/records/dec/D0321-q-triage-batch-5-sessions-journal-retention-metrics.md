---
id: "D321"
type: "dec"
title: "Open-question triage batch 5 (sessions, journal, retention, metrics) \u2014 Q25, Q26, Q27, Q28, Q29, Q31, Q32, Q45, Q50, Q52, Q64, Q65 closed on the researcher's recommendations under the owner's delegation of 2026-12-31"
status: "agreed"
defined_in: "Annex F — Open questions"
reason: "Owner delegation 2026-12-31 (open questions decided by the researcher); Q-TRIAGE.md batch 5"
refs: ["F"]
---

Owner delegation (2026-12-31): the owner trusts the researcher's judgement for the open
questions and leaves them to be decided as they become evident; preference-based amendments
can follow later. Each answer follows the spec's stated default and the shipped
implementation; the full sheet is `docs/implementation/plans/Q-TRIAGE.md`.

- **Q25** — Where do session files live by default? → **under the state dir: `<state>/sessions/<id>.jsonl`.**
- **Q26** — Do agent steps capture full arguments and results by default? → **yes, through the redactor (secrets scrubbed).**
- **Q27** — What is the retention default? → **30 days or 200 sessions, whichever first.**
- **Q28** — One file per workspace session with user and agent steps interleaved, or per actor? → **one file per session, interleaved.**
- **Q29** — Compress archived sessions with zstd by default? → **yes.**
- **Q31** — Are session cards embedded into the recall index (semantic)? → **no by default (opt-in).**
- **Q32** — Are metric samples recorded in the session journal? → **no — live only.**
- **Q45** — Is a session `:let` recorded in the journal? → **yes, as a step.**
- **Q50** — What is the default "recent" window? → **7 days.**
- **Q52** — Is the agent's evidence page size 20 items? → **confirm 20.**
- **Q64** — Drain budget? → **10 s drain, then terminate.**
- **Q65** — Generation count kept? → **3.**

Closes Q25, Q26, Q27, Q28, Q29, Q31, Q32, Q45, Q50, Q52, Q64, Q65 (Annex F 'Decides' column updated to point here).
