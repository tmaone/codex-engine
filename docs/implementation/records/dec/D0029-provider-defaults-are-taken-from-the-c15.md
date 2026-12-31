---
id: "D29"
type: "dec"
title: "Provider defaults are taken from the C15 survey: `fd`, `rg --json`, `eza`, `gdu -o`, `duf "
status: "agreed"
defined_in: "§E.1"
status_cell: "agreed (design round)"
reason: "Survey: schema-native tools are the only ones safe to wrap as facts; but display-only tools are the ones users love, and round 2 rejected demoting them (§21)"
reversal: "If a tool adopted as a default loses its schema mode, or a better schema-native alternative appears"
refs: ["7.7", "G.1"]
---

Provider defaults are taken from the C15 survey: `fd`, `rg --json`, `eza`, `gdu -o`, `duf --json`, `procs --json`, `lsof -J`, `bat`, `delta --no-git-config`, `glow`, `atuin`, `zoxide`; **revised in v0.3 (C16):** the "output class" no longer decides inclusion — every class-level tool gets one or more of three roles, *data* (schema/contract), *display* (rendered by our panes) or *host* (run as a real TUI in a host pane, §21.5). Nothing is excluded for lacking JSON; exclusion is an explicit recorded decision; TUIs are still never spawned for a value
