---
id: "R29"
type: "req"
title: "If a routine is missing and Nix is present, the resolver *may* offer ephemeral execution ("
status: "folded"
defined_in: "§B.2"
priority: "P2"
status_cell: "adopted (V27, V31)"
refs: ["7.4", "B.1", "D", "G.1"]
---

If a routine is missing and Nix is present, the resolver *may* offer ephemeral execution (`nix run nixpkgs#<tool> -- …`), marked `@ephemeral = true` and never cached as installed
