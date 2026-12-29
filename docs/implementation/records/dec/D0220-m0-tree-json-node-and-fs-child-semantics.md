---
id: "D220"
type: "dec"
title: "M0 `tree --json` node shape and `fs.~` child semantics: 256-child cap, depth default 1, lstat only, symlinks not followed"
status: "agreed"
defined_in: "§7.2"
reason: "M0-RESULTS.md §4 (ORD-004, ORD-007)"
refs: ["7.4", "7.5"]
---

Each node is a sorted-key object `cell`, `children` (always an array; `[]` at the depth limit or for leaves), `epoch`, `kind`, `mtime`/`size` only when the resolver has them, `truncated: true` only when capped, at most **256 children per listing** (`CHILD_CAP`) with the resolver's full count kept for the text marker `… truncated (N of M children)`; `--depth` defaults to 1, `0` = the node alone; children are sorted by the canonical cell-path string. `fs.~` children: every directory entry including hidden names, `lstat` only — symlinks are `kind: file` with `@size` = link-target length, `@desc` `symbolic link → <target>` and no children (directories behind a symlink are not listed); an entry that vanishes between readdir and lstat is skipped; non-UTF-8 names are skipped (no cell path). `tree` takes a path only (`parse_path`): a facet in `tree` is `E_PARSE`. Rationale: DoR §5 risk 1 asked these be decided in T4; the cap protects a listing on a 5,000-entry directory (Annex I.2 children target) and is visible in both outputs.
