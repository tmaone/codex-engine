---
id: "D7"
type: "dec"
title: "Refuse to write through a symlink into a read-only store; hint the owning source; `--detac"
status: "agreed"
defined_in: "§E.0"
status_cell: "agreed (r12)"
reason: "V33: store files are `r--r--r--` on a protect mount and the rename replaces the symlink — home-manager then moves the user's file to `*.backup`"
reversal: "If home-manager (or nix-darwin) exposes a supported edit-the-source API, call it directly"
refs: []
---

Refuse to write through a symlink into a read-only store; hint the owning source; `--detach` is an explicit P2 escape hatch
