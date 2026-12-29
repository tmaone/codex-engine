---
id: "D124"
type: "dec"
title: "Nix is the base package catalogue and acquisition route (nixpkgs seed per pinned rev, plat"
status: "agreed"
defined_in: "§E.1"
status_cell: "agreed (r12)"
reason: "Q93 research (V268–V277)"
reversal: "If seed size or refresh cost proves prohibitive, ship a top-N subset and fetch the rest"
refs: ["13.1", "13.8", "F"]
---

Nix is the base package catalogue and acquisition route (nixpkgs seed per pinned rev, platform mask at load); native managers are the overlay for casks, unfree binaries, kernels, firmware, systemd units and the fallback when nix is absent or declined. Offered once, reversible
