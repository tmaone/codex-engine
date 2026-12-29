---
id: "D162"
type: "dec"
title: "D162 — the NixOS frame is nixos-system (89 attrs: frame 37 + system 47 + docs 5) → 838 pro"
status: "agreed"
defined_in: "§R"
status_cell: "agreed"
refs: ["32.8"]
---

**D162 — the NixOS frame is `nixos-system`** (89 attrs: frame 37 + system 47 + docs 5) →
**838 programs**, 726 with man, 799 with help; the 481-program image default is kept as
`nixos-minimal` for reference. Residual vs a booted ISO ≈ 10–25 names (wrappers, 4 module-generated
`nixos-*` scripts, NetworkManager/polkit). Note: `nix-env` needs an 8 GiB container (4 GiB OOM-killed).
