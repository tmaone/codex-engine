---
id: "Q123"
type: "q"
title: "§24.1 uses `shell.fish.config.paths` while the fish adapter's variable cell is `PATH` — what is the canonical shell.fish.config cell naming?"
status: "closed"
decides: "closed — D325 (researcher triage, owner delegation 2026-12-31)"
defined_in: "§7.5"
refs: ["24.1", "7.3"]
---

The §24.1 examples write `set shell.fish.config.paths = [...]` and `rollback shell.fish.config.paths`, but the fish adapter's value view names the variable by its fish name (`PATH`, D228), and §7.5 only says `shell.fish.config.functions.greet` is a view over `config."…/config.fish".functions.greet`. M1's CLI accepts `shell.fish.config.paths` as an alias of `PATH` (D232). Decide: is `paths` a defined view alias (and are other variables/collections aliased the same way), or should the canonical cell be `shell.fish.config.PATH` and §24.1's examples be rewritten?

**Answer.** Closed by D325 — canonical cell `PATH`; `paths` stays a CLI alias; amend the §24.1 examples..
