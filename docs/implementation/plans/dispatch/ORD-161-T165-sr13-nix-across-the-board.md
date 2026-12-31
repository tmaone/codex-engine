# ORD-161 — T165: SR-13 — Nix across the board (tree-sitter-nix reader, Nix host family, option parse)

status: queued · milestone: SR-13 implementation (spec fold already at §7.3 / §7.5 / §13.8) ·
refs: SR-13 (`records/sr/SR-13-*.md`); spec §7.3 (nix row: tree-sitter-nix 0.3.0, read-only
`Caps { writable: false }`), §7.5 ("Nix hosts" note), §13.8 (option parse step, `pkg.nix.option.*`),
§7.8 (layers), §13.6; deliverable `tests/SR13-EXIT.md`

## Goal
Make the Nix host family real in code, exactly as the folded spec says: adopt **`tree-sitter-nix`
0.3.0** as a read-only structural reader for `.nix` files (`flake.nix`, `default.nix`,
`shell.nix`, `home.nix`, `configuration.nix`, `darwin-configuration.nix`, modules) —
spans, `@source`, cards, M2 chunking, the §13.8 option parse step — and expose the surfaces the
spec already names: `config."<file>.nix"` views, `bin` via nix profiles, `pkg.nix.option.*`
knowledge, and detection of the host family (NixOS, nix-darwin, home-manager, nix-as-package-
manager). **Never write a `.nix` file or `/nix/store`.**

## Scope (allowed paths)
`crates/codex-formats/**` (new `nix.rs` read-only reader over `tree-sitter-nix`), `Cargo.toml`
(`tree-sitter-nix = "0.3"`), `crates/codex-graph/**` (nix config view + host-family detection
where the config/lib layers need it), `crates/codex-pkg/src/nix.rs` (the option parse step,
`pkg.nix.option.*` cells), `crates/codex-cli/src/{*.rs, tests/*}` if a verb is needed,
`docs/implementation/records/sr/SR-13-*.md` (status → folded + a D record with the next free
number), `README.md`, this order, `plans/NEXT-STEPS.md`, `tests/SR13-EXIT.md`. No `unsafe`;
no `unwrap`/`expect` in library code; no literal secret-shaped strings; tests with fixture
`.nix` files in temp dirs, never the real `/etc/nixos` or `~/.config/home-manager`.

## What to build
1. **Reader tier** (`codex-formats`): parse `.nix` sources with `tree-sitter-nix` 0.3.0 (same
   wiring as `tree-sitter-fish 3.6.0`; ABI 15); produce spans + a small structure:
   attribute-set keys, `imports`, `options` declarations, `mkOption` blocks (type/default/
   example), `mkIf`/`mkMerge`, string literals, let-ins — exactly the nodes needed by the
   §13.8 parse step. Caps = `{ writable: false }`; any write attempt is refused with the
   typed refusal. Decide strict vs tolerant-outer by the same rule as fish (T103): parse a
   fixture corpus and record the rate in the RESULT.
2. **Config view**: `config."<file>.nix"` resolves read-only through the same adapter seam as
   the other formats: top-level keys, a key's span/source, nested attr paths
   (`config."/etc/nixos/configuration.nix".services.nginx.enable`); absolute paths or cwd-relative
   like the other config views.
3. **Host family**: detect NixOS (`/etc/NIXOS` or `/nix/var/nix/profiles/system` + os-release
   `ID=nixos`), nix-darwin (`/run/current-system` on macOS + darwin-rebuild), home-manager
   (`~/.local/state/home-manager` or flake `homeConfigurations`), nix-as-package-manager (nix in
   PATH with a profile); expose as cells (e.g. `host.nix.family` / the existing host domain —
   follow §7.5's wording) and `bin` via nix profile paths (§7.3 row).
4. **Option parse step** (§13.8): `pkg.nix.option.<path>.{type,default,example,source}` read
   from the module's `mkOption`s in parsed option modules; fixture for `programs.git.userName`
   and `services.nginx.enable`; `pkg.nix.option.*` cells. The option JSON from nixpkgs may be
   absent on this host — the fixture path must work without nixpkgs' options.json.
5. **Cards/source**: the `.nix` reader feeds `@source` and cards for the parsed files (the
   existing card builder seam; no model needed).
6. Update the SR record status to `folded` (with the fold note as already written in the
   record: §7.3 / §7.5 / §13.8) and write the D record.

## Acceptance
1. `codex get 'config."<fixture>.nix".services.nginx.enable'` resolves; a write is refused
   (read-only tier);
2. `pkg.nix.option.programs.git.userName.type` etc. resolve from the fixture module;
3. host-family cells report the right family for a NixOS fixture and a nix-darwin fixture and
   report absent/none on this host as appropriate;
4. `tree-sitter-nix 0.3.0` is in `Cargo.toml`; parse rate recorded;
5. `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
   `cargo test --workspace --no-fail-fast` green (prior suite unchanged); `tests/SR13-EXIT.md`;
   `## ACK` / `## RESULT`; commit + push `main`.

Executor: **development** session (sequential, `main`); persona per `AGENTS.md`.

## ACK
development (T165)

## RESULT
T165 landed, commit `2ea702f` (committed by the session at the iteration-budget edge; RESULT
written by the researcher from the session summary + `tests/SR13-EXIT.md`).

- `codex-formats/src/nix.rs` — `NixAdapter` over `tree-sitter-nix` 0.3.0 (ABI 15): value view +
  CST-lite spans + `Caps { writable: false }`; `plan`/`validate` refuse. Tolerant-outer parse
  (T103 rule): 13-file fixture → 11 clean, 2 with error nodes, 0 refused.
- `codex-graph/src/nix.rs` — `ConfigViewResolver` (domain `config`): `config."<file>.nix".<path>`
  on demand; `.nix` writes refused by `codex-write`; `NixProbe`/`SysResolver` (domain `sys`):
  `sys.nix.{family,nixos,nix_darwin,home_manager,package_manager,evidence,profile_bins}` with
  hermetic NixOS / nix-darwin / home-manager flake fixtures; `BinResolver::with_profile_bins`.
- `codex-pkg/src/nix.rs` — `parse_option_module(s)` / `ingest_option_records`,
  `codex pkg options --module <file> --ingest`, `pkg.nix.option.<path>.{type,default,example,source,description}`.
- `codex-index/src/config_source.rs` — `Format::Nix` for M2 chunking/`@source`/cards.
- Tests: `codex-formats/tests/nix.rs` (8), `codex-graph/tests/nix.rs` (7),
  `codex-cli/tests/sr13_nix.rs` (4 acceptance); workspace **1040 passed, 0 failed** (1021 + 19);
  fmt + clippy `-D warnings` clean.
- Docs: `tests/SR13-EXIT.md`, record **D0299**, SR-13 status → folded with implementation note.

Carried: no `.nix` write adapter and no nix evaluator (SR-13 ruling 3, V33); option type
normalisation is heuristic and defaults/examples stay source text; the host probe reads
absolute paths under a root (family `package-manager` on this macOS host); `sys` and `config`
are now provided domains; reader not wired beyond the config index tier.
