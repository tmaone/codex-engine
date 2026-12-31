# SR13-EXIT — Nix across the board (tree-sitter-nix reader, Nix host family, option parse)

Date: 2026-12-30 · Order: ORD-161 (T165) · Record: **D299** · Spec: §7.3 (nix row), §7.5 (Nix
hosts), §13.8 (option parse step) · Suite: full `cargo test --workspace` run recorded in the
RESULT (prior suite unchanged).

## What shipped

| Area | Where | What |
|---|---|---|
| Reader tier | `crates/codex-formats/src/nix.rs` | `NixAdapter` over **`tree-sitter-nix` 0.3.0** (ABI 15): value view + CST-lite spans + `Caps { writable: false }`; `plan`/`validate` refuse `E_UNSUPPORTED` ("read-only"); `nix::analyze` gives the §13.8 structure (options with type/default/example/description/span, `imports`, `mkIf`/`mkMerge`/`let … in`/string counts, error state). |
| Parse policy | same + `crates/codex-formats/tests/nix.rs` | **tolerant-outer** (the T103 rule, measured): the 13-file fixture corpus parses **11 clean, 2 with error nodes, 0 refused**; the two broken files still yield a document (typed `E_ENCODING` / `E_TOO_LARGE` only). |
| Config view | `crates/codex-graph/src/nix.rs` (`ConfigViewResolver`, domain `config`) | `config."<file>.nix".<path>` resolves on demand through the adapter seam (`.nix` → `NixAdapter`; `.toml`/`.json`/`.fish` still work); nested attr paths (`services.nginx.enable`), lists, children, `E_NOT_FOUND` with candidate keys. `codex-write` explicitly refuses `.nix` (`E_UNSUPPORTED_FORMAT`, "Nix expressions is read-only"). |
| Config index tier | `crates/codex-index/src/config_source.rs` | `Format::Nix` added: `.nix` files under indexed roots feed M2 chunking / `@source` / cards nodes (`config."<file>.nix".…`, `@source` anchor from the CST). |
| Host family | `crates/codex-graph/src/nix.rs` (`NixProbe`, `NixHost`, `SysResolver`, domain `sys`) | NixOS (`/etc/NIXOS`, `/nix/var/nix/profiles/system` + os-release `ID=nixos`), nix-darwin (`/run/current-system` + `darwin-rebuild`), home-manager (`~/.local/state/home-manager` or flake `homeConfigurations`), nix-as-package-manager (`nix` in PATH); cells `sys.nix.{family,nixos,nix_darwin,home_manager,package_manager,evidence,profile_bins}`. |
| `bin` via profiles | `codex-graph` `BinResolver::with_profile_bins` + `profile_bins_for` | `/run/current-system/sw/bin`, `/nix/var/nix/profiles/default/bin`, `~/.nix-profile/bin`, `~/.local/state/nix/profile/bin` appended to the scan when they exist. |
| Option parse step | `crates/codex-pkg/src/nix.rs` (`parse_option_module(s)`, `ingest_option_records`), `domain.rs` (`option_field_cell`), `codex pkg options --module <file> --ingest` | `options.<path> = (lib.)mkOption { type/default/example/description }` → `NixOptionRecord` with `option_source = <file>:<line>`; ingested as `<cache>/nix/options/<path>.json`; cells `pkg.nix.option.<path>.{type,default,example,source,description}` (field selection) beside the whole-record cell. No nixpkgs `options.json` needed. |

## Acceptance

| # | Criterion | Status | Evidence |
|---|---|---|---|
| 1 | `codex get 'config."<fixture>.nix".services.nginx.enable'` resolves; a write is refused (read-only tier) | **PASS** | `crates/codex-cli/tests/sr13_nix.rs::config_nix_resolves_read_only_and_a_write_is_refused` (value `true`, `programs.git.userName` = "Ada Lovelace", list, source-text expression; `codex set` → `E_UNSUPPORTED_FORMAT` + "read-only", file byte-identical); unit: `codex-graph/tests/nix.rs` config view + `codex-formats/tests/nix.rs` `plan` refusal. |
| 2 | `pkg.nix.option.programs.git.userName.type` etc. resolve from the fixture module | **PASS** | `sr13_nix.rs::pkg_nix_option_fields_resolve_from_a_module_fixture` (type `string`, default `""`, example `"Ada Lovelace"`, source `git.nix:3`, nginx.enable type `bool`, whole record cell). |
| 3 | host-family cells: right family for a NixOS fixture and a nix-darwin fixture; absent/none on a host without nix | **PASS** | `codex-graph/tests/nix.rs` (nixos, nix-darwin, home-manager state + flake, package-manager, none = `NixHost::default()`); `sr13_nix.rs::the_host_family_cells_answer` on this host (reports `package-manager`, the nix-installer profile of §13.8). |
| 4 | `tree-sitter-nix 0.3.0` in `Cargo.toml`; parse rate recorded | **PASS** | `crates/codex-formats/Cargo.toml`; rate 11/13 clean (2 error-tolerant), recorded in `codex-formats/tests/nix.rs::parse_rate_on_the_fixture_corpus` and above. |
| 5 | fmt, clippy `-D warnings`, `cargo test --workspace --no-fail-fast` green; `tests/SR13-EXIT.md`; ACK/RESULT; commit | **see RESULT** | Numbers in the order's `## RESULT`. |

## Not done / carried

- **No `.nix` write adapter and no nix evaluator**: unchanged (SR-13 ruling 3; the store is
  immutable, V33). Changes go through nix tooling.
- **Option types are normalised heuristically** (`types.str` → `string`, `types.bool` → `bool`,
  `types.int` → `int`, …; anything else keeps its source text after `types.`); nested
  `types.submodule`/`attrsOf` shapes stay as source text. Defaults and examples are kept as source
  text strings, not evaluated (no nix evaluation).
- **The host probe reads absolute paths under a root** — the live graph probes `/` and `$HOME`;
  fixtures pass their own root/home/PATH. On this macOS host with nix-installer but no darwin
  system the family is `package-manager`.
- **`sys` and `config` are now provided domains** (they were registered absent): `codex get sys`
  and `codex get config` return the resolver roots instead of the absent node.
- The reader is not wired into a live mount plan or `@source` engine beyond the config index tier
  (`Format::Nix` nodes carry the CST span).
