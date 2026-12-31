# SR-13 — Nix across the board: sign-off (2026-12-31)

**Status:** closed · **Order:** ORD-161 (T165) · **Tests:** 1040 passing · **Exit:**
`tests/SR13-EXIT.md` · **Decisions:** D299 · **SR-13:** agreed → folded (implementation note)

## What landed
- `codex-formats/src/nix.rs`: `NixAdapter` over `tree-sitter-nix` 0.3.0 — read-only
  (`Caps { writable: false }`), value view + CST spans; tolerant-outer parse (11/13 clean,
  2 error-tolerant, 0 refused on the fixture corpus).
- `codex-graph/src/nix.rs`: `config."<file>.nix".<path>` (domain `config`), `sys.nix.*` host
  family (domain `sys`) with NixOS / nix-darwin / home-manager fixtures, nix profile `bin` paths.
- `codex-pkg/src/nix.rs`: the §13.8 option parse step (`pkg.nix.option.*`, `codex pkg options
  --module <file> --ingest`); `codex-index` `Format::Nix`.
- Tests: 8 + 7 + 4 (acceptance); 1040 passed / 0 failed; fmt + clippy clean.

## Carried
No `.nix` write adapter / nix evaluator (V33); heuristic option type normalisation (defaults
and examples as source text); host probe roots (family `package-manager` here); `sys`/`config`
now provided domains; reader wiring limited to the config index tier.

## Next
ORD-162 (T166): M5.5 — the workspace (first TUI order).
