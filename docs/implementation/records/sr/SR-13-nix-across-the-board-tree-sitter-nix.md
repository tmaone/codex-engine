---
id: "SR-13"
type: "sr"
title: "Nix across the board: nix-managed hosts (NixOS, nix-darwin, home-manager) and nix-managed configuration as a first-class concern; adopt tree-sitter-nix (2026-12-30)"
status: "folded"
---

**Owner's words (summary).** We will be interfacing with — and capturing, and processing —
**nix-based hosts**, nix-based package-managed configurations and setups (as on this host, and
the nix-based Linux counterparts): we should support Nix in general, across the board, given our
architecture and software. Suggestion: **adopt the latest tree-sitter for Nix** in order to
facilitate the adoption, and fold the request into the necessary places.

**Research (2026-12-30).** `nix-community/tree-sitter-nix` — MIT, 247 stars, pushed
2026-12-25 (active), crates.io **`tree-sitter-nix` 0.3.0** (ABI 15), runtime dependency
`tree-sitter-language ^0.1` only → compatible with the workspace's `tree-sitter 0.27` (the same
wiring as `tree-sitter-fish 3.6.0`); `flake.lock` is JSON (already read); nixpkgs option metadata
is §13.8's resource (already specified); nix-format tooling exists in the ecosystem (nixfmt,
`nix eval`, `nix search`).

**Ruling.**

1. **Nix is a first-class host family** spanning both kernel families (§7.5, SR-11): NixOS; macOS
   with nix-darwin; home-manager on either; plus nix-managed configurations on hosts where nix is
   only a package manager. Surfaces already in the spec stay the entry points: `pkg.nix.*`
   (profile elements, store paths, `pkg.nix.<attr>.meta/.outputs/.deps/.position`, §13.8),
   `bin` via nix profiles, `config."<file>.nix"` views, `pkg.nix.option.*` knowledge (§13.8).
2. **Grammar adopted: `tree-sitter-nix` 0.3.0 as a read-only structural reader** (§7.3
   two-tier contract, `Caps { writable: false }`): `.nix` files (`flake.nix`, `default.nix`,
   `shell.nix`, `home.nix`, `configuration.nix`, `darwin-configuration.nix`, modules) parsed for
   spans, `@source`, cards, M2 chunking and the §13.8 option/config parse step. Strict-parse vs
   tolerant-outer is decided by the same measured rule as fish (T103: parse a real corpus first
   and record the rate).
3. **Write policy unchanged**: the store is immutable (V33) and nix sources are the user's code —
   **never write a `.nix` file or the store directly**; changes route through nix tooling
   (`home-manager`, `darwin-rebuild`, `nixos-rebuild`, `nix`), offered later through the
   plan/undo machinery where the design already allows it. `config."<file>.nix"` is read-only in
   the adapter table (no adapter is registered for `.nix`).
4. **Folded at**: §7.3 (nix row: grammar + version + reader tier), §7.5 ("Nix hosts" note), §13.8
   (the parse step named as tree-sitter-nix). Records: this SR; a later D/Q if a corpus probe
   raises a naming or option-mapping question.

**Not in scope of this fold**: any write adapter for nix, a nix-language evaluator in
`codex-lang`, or installing nix (D83 unchanged).

## Implementation (ORD-161, T165, 2026-12-30)

Folded rulings 1–4 are implemented in code; record **D299**, acceptance `tests/SR13-EXIT.md`:
`crates/codex-formats/src/nix.rs` (`NixAdapter`, `tree-sitter-nix` 0.3.0, `Caps { writable: false }`,
tolerant-outer: 11/13 fixture files clean), `crates/codex-graph/src/nix.rs` (`ConfigViewResolver`,
`sys.nix.*` host family, `bin` profile directories), `crates/codex-index/src/config_source.rs`
(`Format::Nix`), `crates/codex-pkg/src/nix.rs` + `domain.rs` (`pkg.nix.option.<path>.<field>`,
`codex pkg options --module <file> --ingest`). No `.nix` write adapter and no evaluator, as ruled.
