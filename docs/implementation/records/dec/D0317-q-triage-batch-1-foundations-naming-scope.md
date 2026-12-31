---
id: "D317"
type: "dec"
title: "Open-question triage batch 1 (foundations, naming, scope) \u2014 Q1, Q3, Q4, Q5, Q6, Q7, Q8, Q9, Q10, Q12, Q13, Q14 closed on the researcher's recommendations under the owner's delegation of 2026-12-31"
status: "agreed"
defined_in: "Annex F — Open questions"
reason: "Owner delegation 2026-12-31 (open questions decided by the researcher); Q-TRIAGE.md batch 1"
refs: ["F"]
---

Owner delegation (2026-12-31): the owner trusts the researcher's judgement for the open
questions and leaves them to be decided as they become evident; preference-based amendments
can follow later. Each answer follows the spec's stated default and the shipped
implementation; the full sheet is `docs/implementation/plans/Q-TRIAGE.md`.

- **Q1** — Captured binary or native implementation? → **native — the product is native Rust; no captured binary ships.**
- **Q3** — Which formats are in v0.1? → **today: adapters fish, zsh, bash, env, JSON, TOML, Nix (read-only). rec: as shipped.**
- **Q4** — On-the-fly vs lazy capture of package descriptions? → **lazy, timestamped fetch (D9: never a shipped corpus).**
- **Q5** — Naming: `codex` is taken on crates.io, `openai/codex` exists; `codex-engine` is free. → **project/repo `codex-engine`, binary `codex`, crates `codex-*` unpublished; settle the crates.io name before the first publish.**
- **Q6** — Auto-generated `@desc` as default, or authored only? → **auto-generated default, authored overrides.**
- **Q7** — Agent write: confirmation each time, or a write-scoped grant enough? → **write-scoped grant (grants + audit; confirm tokens for the high-risk classes).**
- **Q8** — Reranker: on, off, optional? (1.1 GB) → **optional, off by default (behind a flag).**
- **Q9** — Journal pending writes for crash durability? → **yes — an intent record before commit, resolved on next start.**
- **Q10** — Expose `exec` at all in v1? → **no — no raw exec surface in v1.**
- **Q12** — TUI at v0.1 or REPL first? → **closed — both shipped: REPL is the bare-`codex` default, the TUI is `codex tui` / `i`.**
- **Q13** — Cap on `semantic_coverage` before recall answers "semantic not ready"? → **no hard cap — below half coverage hybrid degrades to lexical with `degraded: semantic`.**
- **Q14** — Does the daemon ever index `/etc` by default, or only on request? → **only on request.**

Closes Q1, Q3, Q4, Q5, Q6, Q7, Q8, Q9, Q10, Q12, Q13, Q14 (Annex F 'Decides' column updated to point here).
