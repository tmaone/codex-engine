---
id: "R15"
type: "req"
title: "Installed shells are enumerated from `/etc/shells` and `$PATH`; the active login shell is "
status: "folded"
defined_in: "§B.1"
priority: "P0"
status_cell: "binding T5"
refs: ["A", "D", "G.1"]
---

Installed shells are enumerated from `/etc/shells` and `$PATH`; the active login shell is resolved from `$SHELL`, then `dscl . -read /Users/$USER UserShell` on macOS, then `getent passwd $USER` on Linux (V37). `pkg.managers` lists the managers whose metadata is readable; `pkg.default` is the first of {nix, brew, apt} present
