---
id: "D24"
type: "dec"
title: "Precedence layers (`os_default`, `declaration`, `package`, `admin`, `user`, `env`) with a "
status: "agreed"
defined_in: "§E.1"
status_cell: "agreed (design round)"
reason: "C6 asked for one global rule (`/etc`→`~/.config`, `/Library/LaunchDaemons`→`~/Library/LaunchAgents`, …) and for declared sets like `/etc/shells` to be first class"
reversal: "If a domain's real merge (shell rc order) cannot be expressed as a layer stack, that domain gets an explicit `@derived` note and no merge claim"
refs: ["M.7"]
---

Precedence layers (`os_default`, `declaration`, `package`, `admin`, `user`, `env`) with a single layer-pair table shared by every resolver; declarations constrain but never supply; writes name their layer
