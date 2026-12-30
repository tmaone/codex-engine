---
id: "D285"
type: "dec"
title: "Nix meta sweep job (nix eval on aarch64-darwin flake → <cache>/nix/meta.json, ~2.8 s for 114,838 attrs from nix search; references/closureSize skipped; @last_run cell; lock nix-meta-sweep), OptionParser (nixos/home-manager/darwin option JSON → pkg.nix.option.<path> with type, default, example, description?, option_source; no file-path mapping; module parse M6.7), counter-offer (pkg.nix.catalog.<attr> evidence; codex pkg counter-offer; declining changes nothing)"
status: "agreed"
defined_in: "§13.8, §13.5, §13.6"
reason: "M8.0-RESULTS.md (ORD-145)"
refs: ["13.8", "13.5", "13.6"]
---

Sweep uses nix search (tradeoff: count 114k vs research 26k; sweep time 2.8 s vs 14.5 s warm; fields from nix search only, meta fields missing recorded); @last_run cell updated; option parser from nixos/home-manager/darwin option JSON (missing → recorded); counter-offer query lists Nix attr; declining changes nothing.