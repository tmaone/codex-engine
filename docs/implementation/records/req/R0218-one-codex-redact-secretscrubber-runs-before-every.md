---
id: "R218"
type: "req"
title: "One `codex-redact` `SecretScrubber` runs before every index chunk, journal record, snapsho"
status: "folded"
defined_in: "§B.6"
priority: "P0"
status_cell: "C87-5"
refs: []
---

One `codex-redact` `SecretScrubber` runs before every index chunk, journal record, snapshot and audit line; `@secret` handles are delivered by fd, never argv; state/cache roots are 0700 and files 0600 (§19.5, §29.2)
