---
id: "D291"
type: "dec"
title: "M6.7 decisions: toolchain id grammar `platform[-arch][-distro]-pkgset[-ext[...]]` with canonical arch and `linux-musl`; layers system → package → baseline → extension families (TOML `requires`/`provides`); `toolchain.<id>` cells + `tool.<bin>` cards with per-field provenance/confidence (documented/verified/observed/inferred) and source ranges; grounding parses man roff + `--help` lines deterministically (no model); `ext enable` ensure chain is nix/brew; artifacts + `toolchain lock`/`gc` remove only program-installed items"
status: "agreed"
defined_in: "Annex D"
reason: "M6.7 sign-off (ORD-153, T157)"
refs: ["11.1", "11.2", "11.3", "11.4", "11.5", "11.6", "13.6"]
---

M6.7 closed 2026-12-30: 952 tests; `tests/M6.7-EXIT.md`. `toolchain.use darwin-arm64-brew+nix`
resolves and lists capabilities; `ext[data]` enables the family and installs `mlr` via nix
(ensure chain nix/brew), grounding from its man page with per-field confidence; `toolchain gc`
lists exactly what the program installed (protected roots exclude `/var` so temp dirs can be
cleaned). Carried: `@providers` exposed on `toolchain.<id>@capabilities` rather than the pkg
resolver; ensure limited to nix/brew; man `.TP`/`.IP` not interpreted; system probe on demand;
content hash not a cache key; ext licences unknown.
