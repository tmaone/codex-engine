---
id: "R14"
type: "req"
title: "At daemon start only skeletons are built: directory listings of the mount roots, `$PATH` e"
status: "folded"
defined_in: "§B.1"
priority: "P0"
status_cell: "binding T5 + NFR1"
refs: ["D", "G.1", "M.6"]
---

At daemon start only skeletons are built: directory listings of the mount roots, `$PATH` entries, `/etc/shells`, `$SHELL`, process env. No file content is parsed, no package manager is spawned
