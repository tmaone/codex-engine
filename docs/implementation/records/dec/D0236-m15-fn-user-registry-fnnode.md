---
id: "D236"
type: "dec"
title: "M1.5 fn.user.* mounts: dotted FnPath, typed params, #: doc comments, reserved roots, config-root resolution, FnNode record, codex fn list [--json]"
status: "agreed"
defined_in: "§8.13"
reason: "M1.5-RESULTS.md (ORD-113)"
refs: ["8.13", "8.5", "8.10"]
---

`fn a.b` keeps the full path (`Vec<String>`) and never binds `a` as a plain identifier; parameter type annotations (`name: Type`, balanced `{}`/`[]`/`()`) are parsed and kept by the canonical writer; unannotated params are `Any`. Doc comment syntax is `#: <text>` on consecutive lines directly above the `fn` → `@desc`. Registry root: `CODEX_CONFIG_HOME` → `$XDG_CONFIG_HOME/codex` → `~/.config/codex`; a mounted function's file is `<root>/fn/<path>.codex` (mount path as directories), written atomically (temp+rename, 0700/0600), canonical definition, re-export replaces; reserved builtin roots (`fs pkg config env shell proc net sys graph recall`) are refused; corrupt files are skipped with diagnostics; duplicates resolve by sorted path order. Call resolution: lexical/Map field closure → mounted `fn.a.b` → `E_NOT_FOUND` naming the path; `fn.a.b(x)` always addresses the registry. `FnNode`: id `fn.user.<path>`, `@desc`, `@switches`, `@source`, `@kind = "routine"`, recall embedding text. `codex fn list [--json]` in the CLI. `codex get fn.user.<name>` and recall indexing are the M2 hand-off.
