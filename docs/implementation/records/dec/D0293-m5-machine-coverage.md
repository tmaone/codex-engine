---
id: "D293"
type: "dec"
title: "M5 decisions: zsh/bash/POSIX-sh shell rc engine with byte-range statements and plan/validate on the shared write model (fish stays the tree-sitter adapter); shells as a load-order domain with `shell.installed`/`shell.endpoints`/`shell.config.{zsh,bash}`; provider table built-in + `providers.toml` (prefer → fallback → native, `provider.<op>` cells, no new facet); `pkg.default`/`pkg.search.<term>`/`pkg.nix.profile` resolve-only; TUI viewport deferred to the TUI family"
status: "agreed"
defined_in: "Annex D"
reason: "M5 sign-off (ORD-155, T159)"
refs: ["7.3", "7.5", "7.7", "7.8", "12.1", "13.5", "13.6"]
---

M5 closed 2026-12-30: 980 tests; `tests/M5-EXIT.md`. zsh/bash rc statements parse with byte
ranges and splice-edit byte-exactly; the shell domain carries the zsh load order (SR-12) and
endpoints; the provider table maps ops to modern utilities when present (routable, not
replaced); `pkg.default` and `pkg.search` answer on macOS and a Debian fixture with a named
source; `pkg.nix.profile` exposes profile elements. Carried: adapters not yet `Adapter` impls;
ENV surfaces read-only; dash via bash adapter; `@resolved` facet absent.
