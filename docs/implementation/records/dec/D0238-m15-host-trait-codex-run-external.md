---
id: "D238"
type: "dec"
title: "M1.5 codex run and the Host trait: argv-only external calls (bin.<name>, never a shell), 8 MiB stdout cap, non-zero exit → Error with status + stderr tail, L1 line streams, cmd &&/||, redirects < > >> with /nix/store refusal, --dry-run plan lines, args binding, shebang blanked"
status: "agreed"
defined_in: "§8.7"
reason: "M1.5-RESULTS.md (ORD-115)"
refs: ["8.7", "8.6", "17.3"]
---

`codex run <script.codex> [args…]` (T115) strips a leading shebang, binds `args` (`List<Str>`), evaluates with the stdlib + registry and prints the final value in canonical text (or `--json`); an uncaught error prints `CODE: message` + span on stderr and exits 1 (`E_BUDGET` included). `codex-lang` defines a `Host` trait so the evaluator stays pure: `run_external(bin, argv, stdin) -> {status, stdout, stderr}` and (T116) `write_cell(addr, op, &DataValue) -> Result<WriteOutcome, EvalError>`; the CLI implements it with `std::process::Command` — argv vector only, never a shell, no globbing, env passed through, stdin closed unless piped, 8 MiB stdout cap (`E_TOO_LARGE`), stderr tail kept for the error message. `bin.<name>` resolves by PATH lookup; args are rendered from Str/Int/Float/Size/Duration/Path-ish/flag atoms (List<Str> repeated; Bool refused); non-zero exit → `EvalValue::Error` with status + stderr tail. Cmd statements evaluate: exit 0 → `true`; `&&`/`||` short-circuit on status; `!` negates. A line stream piped into `bin.*` is fed on stdin; stdout comes back as lines. Redirects `<`, `>`, `>>` create files 0600 (tilde-expanded) and refuse `/nix/store` (the full gate-routed redirect is T116's `set` work). `--dry-run` prints `dry-run: bin.<name> argv=[…] cwd=… stdin=…` and redirect plan lines, executes nothing, and substitutes placeholders (an empty `List` in stream context, `true` in status context) so the script finishes — a dry-run script that consumes external output therefore cannot complete (OPEN-ITEMS).
