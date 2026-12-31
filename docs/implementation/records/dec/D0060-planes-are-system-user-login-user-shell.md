---
id: "D60"
type: "dec"
title: "Planes are `system`, `user-login`, `user-shell`, `program`, `daemon`, `agent`, `shell`, `s"
status: "agreed"
defined_in: "§E.1"
status_cell: "agreed (design round)"
reason: "C45; measured: `launchctl getenv TMPDIR` ≠ shell `TMPDIR`"
reversal: "If one user plane is preferred visually, group them under one header with two rows"
refs: ["M.7"]
---

Planes are `system`, `user-login`, `user-shell`, `program`, `daemon`, `agent`, `shell`, `session`, plus `bin.<name>` definitions — the GUI session and the shell are **two** planes
