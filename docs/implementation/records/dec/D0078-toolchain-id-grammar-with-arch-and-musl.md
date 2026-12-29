---
id: "D78"
type: "dec"
title: "Toolchain id grammar with arch and musl: `platform[-arch][-distro]-pkgset[-ext[...]]`; doc"
status: "open"
defined_in: "§E.1"
status_cell: "pending"
reason: "C51; measured: brew prefix, nix system, rustup triple"
reversal: "If arch should be implicit, the lock can carry it — but the id stays explicit for cache safety"
refs: []
---

Toolchain id grammar with arch and musl: `platform[-arch][-distro]-pkgset[-ext[...]]`; docker is nested, not a distro; platform+arch in the id because prefixes, ABIs and nix system strings vary by both
