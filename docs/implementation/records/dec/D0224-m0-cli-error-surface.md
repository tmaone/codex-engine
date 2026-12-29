---
id: "D224"
type: "dec"
title: "M0 CLI error surface: `CODE: message` on stderr, optional at/hint/candidates/path lines, empty stdout, exit 1; clap usage errors keep exit 2"
status: "agreed"
defined_in: "§17.3"
reason: "M0-RESULTS.md §4 (ORD-004, ORD-007)"
refs: ["7.2", "7.4"]
---

Errors are CodexError codes per §17.3 on **stderr** as `CODE: message` followed by optional `  at line:col` (parse span), `  hint: …` (nearest facet, `did you mean @desc?`), `  candidates: …` (edit distance ≤ 2, up to 5), `  path: …` when the message does not name the cell; **stdout is empty and exit code is 1**. `E_PARSE`, `E_UNKNOWN_DOMAIN`, `E_NOT_FOUND`, `E_NO_FACET`, `E_NOT_MOUNTED`, `E_AMBIGUOUS` exist in the proto type; M0 produces the first four. clap's own usage errors (unknown flag, missing subcommand) keep clap's exit code 2 — they are not typed errors; `--help`/`--version` exit 0 (`codex 0.0.1`). Rationale: §17.3 catalogue; one code per failure, stable wording pinned by stderr goldens.
