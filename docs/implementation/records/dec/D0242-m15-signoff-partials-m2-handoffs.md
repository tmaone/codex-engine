---
id: "D242"
type: "dec"
title: "M1.5 sign-off: met with two recorded partials (codex get fn.user.<name> and recall indexing → M2; parser fuzz 1-hour clean run not achieved, 3 fixes, M2 fuzz pass) and the open items carried (each, --dry-run placeholder, Q124, M1 stress-size gate)"
status: "agreed"
defined_in: "Annex D"
reason: "M1.5-RESULTS.md"
refs: ["J.1", "8.13", "17.3"]
---

M1.5 closed 2026-12-30 (researcher sign-off `M1.5-RESULTS.md`; 551 tests green; records D233–D242). Exit criteria 1, 4, 5 met; criterion 2 met except `codex get fn.user.<name>` (registry API, `export fn` and `codex fn list` exist; the `get` view and recall indexing are the M2 index hand-off); criterion 3 met for INV11 and `parse`, partial for `parse_lang` (no clean 1-hour run: 3 attempts, 3 defects fixed and seeded, cumulative 1 940 s, coverage 4 407, corpus 4 905 units). Carried to OPEN-ITEMS: the fuzz clean-hour rerun, `fn.user.*` indexing, `each`, `--dry-run` external placeholder, Q124, and the M1 >60 KB gate-time stress caveat.
