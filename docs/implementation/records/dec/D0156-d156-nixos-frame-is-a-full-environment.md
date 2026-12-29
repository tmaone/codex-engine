---
id: "D156"
type: "dec"
title: "D156. NixOS frame is a full environment.systemPackages-sized profile (the module environme"
status: "agreed"
defined_in: "§Q"
status_cell: "agreed"
refs: []
---

**D156.** **NixOS frame** is a full `environment.systemPackages`-sized profile (the module
`environment.corePackages` + `environment.defaultPackages` + the network-interfaces core set +
the NixOS ISO tools: systemd suite, nixos-* tools, w3m, parted, vim, jq …), not the 174-package
image default. The super-slim default (481 programs) is kept as the `nixos-minimal` reference.
