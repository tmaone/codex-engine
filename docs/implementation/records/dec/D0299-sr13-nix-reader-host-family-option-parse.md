---
id: "D299"
type: "dec"
title: "SR-13 implemented: tree-sitter-nix 0.3.0 read-only reader (NixAdapter, Caps { writable: false }, tolerant-outer, 11/13 fixture corpus clean), config.\"<file>.nix\" view through a codex-graph ConfigViewResolver + Format::Nix in the config index tier, nix host family cells sys.nix.* from a pure NixProbe, bin via nix profile directories, and the section 13.8 option parse step (mkOption modules -> pkg.nix.option.<path>.{type,default,example,source})"
status: "agreed"
defined_in: "SR-13"
reason: "SR-13 folded at 7.3 / 7.5 / 13.8; implementation ORD-161 (T165)"
refs: ["7.3", "7.5", "13.8", "7.8", "13.6"]
---

ORD-161 delivered 2026-12-30; `tests/SR13-EXIT.md`.

- `NixAdapter` (codex-formats): tree-sitter-nix 0.3.0, value view + CST-lite, `writable: false`;
  plan/validate refuse E_UNSUPPORTED; `codex-write` selects no adapter for `.nix`
  (E_UNSUPPORTED_FORMAT). Tolerant-outer: a broken file still yields a document; the corpus rate
  is 11/13 clean, 2 error-tolerant, 0 refused.
- `config."<file>.nix".<path>` resolves through ConfigViewResolver (codex-graph domain `config`,
  on-demand parse by extension); `.nix` nodes also join the config index tier (Format::Nix).
- `sys.nix.*` (domain `sys`): family nixos | nix-darwin | home-manager | package-manager | none
  from NixProbe (root/home/PATH/os-release; hermetic fixtures); profile bin directories added to
  the bin scan.
- `pkg.nix.option.<path>.<field>`: field selection over the option record; `codex pkg options
  --module <file> --ingest` parses mkOption modules (codex-formats analyze) into the options
  cache — no nixpkgs options.json needed. Type normalisation is heuristic (`types.str` -> string).
- Carried: no nix write adapter, no evaluator; defaults/examples stay source text; shapes like
  submodule/attrsOf keep source text.
