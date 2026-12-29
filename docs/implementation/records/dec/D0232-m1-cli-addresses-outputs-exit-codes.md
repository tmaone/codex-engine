---
id: "D232"
type: "dec"
title: "M1 CLI write surface: addresses config.\"<file>\".<path> plus shell.fish views (paths aliases PATH), literal-parser values, text/JSON outputs, one re-plan, exit codes"
status: "agreed"
defined_in: "§24.8"
reason: "M1-RESULTS.md (ORD-107)"
refs: ["7.5", "24.1", "9.4"]
---

`codex set <addr> (=|+=|-=) <value> [--dry-run] [--json] [--break-link]`, `codex rollback <addr> [-n N] [--dry-run] [--json]`, `codex rollback --file <file>@<hash> [--dry-run] [--json]`. **Address forms**: primary `config."<file>"<.path>` (§7.5; `~` expanded, adapter by extension); shell views over XDG-aware fish config: `shell.fish.config.<path>` → `config.fish` with `paths` accepted as the alias of `PATH` (Q123), `shell.fish.confd.<name>.<path>` → `conf.d/<name>.fish`, `shell.fish.functions.<name>` → `functions/<name>.fish`; both a `config."<file>"` address and its shell view produce the same plan file/patch; the gate's `root` is the fish config dir for views and the canonical parent directory for `config."<file>"`; other address forms → `E_PARSE` with a hint showing both. Values are parsed by `codex-proto`'s literal/expression parser (`"str"`, numbers, booleans, `[...]`, `{...}`; bare words need quotes). Text stdout: `committed: <addr> on <file> (epoch N, <old16> -> <new16>)` plus `  warning: …` lines, `unchanged: <addr> on <file> — nothing to write`, `rollback: <addr> restored to <value-summary> (epoch N, …)`, `nothing to revert: <file>`; `--json`: sorted-key `{cell, epoch, file, new_hash, old_hash, op, status}` + warnings (dry-run uses T104's `WritePlan::to_json()` shape); errors are §17.3 `CODE: message` on stderr, stdout empty, exit 1; 0 for committed/unchanged/dry-run; clap usage errors exit 2; `--help` states "rollback re-applies the previous value; it does not undo side effects". One re-plan on `E_CONFLICT` (§9.4).
