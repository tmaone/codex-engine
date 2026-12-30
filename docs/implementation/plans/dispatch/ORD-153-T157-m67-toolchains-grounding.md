# ORD-153 — T157: M6.7 — Toolchains and grounding

status: queued → dispatch after M6.5 verified · milestone: M6.7 · refs: Annex D M6.7 row (v0.8);
R119–R131; spec §11.1–§11.6 (toolchain model §11.1–§11.3, grounding pipeline + tool cards §11.4,
learning layer §11.5, artifacts/gc/lock §11.6), §13.6 (catalogue/ranking), §14.6 (capability
index); deliverable `tests/M6.7-EXIT.md`

## Goal
**Toolchains and grounding**: named toolchain layers (system, package, curated baseline,
extension families), toolchain ids and locks, capability providers across layers, the grounding
pipeline that turns man/help/completions into per-field-confidence `tool.<bin>` cards with
deterministic extraction first, the learning layer (seed + on-demand), the artifact registry
and `toolchain gc`. CPU-only, no model required.

## Scope (allowed paths)
`crates/codex-toolchain/**` (new: toolchain model + id grammar + lock, baselines, extension
families, capability providers, artifact registry + gc, learning layer, grounding pipeline +
`tool.<bin>` cards), `crates/codex-cli/src/{toolchain_cmd.rs, cli.rs, main.rs}`,
`crates/codex-cli/tests/*`, `crates/codex-ground` / `crates/codex-graph` / `crates/codex-pkg`
only where a seam is needed (catalogue seeds, capability resolver), `README.md`, this order,
`plans/NEXT-STEPS.md`, `tests/M6.7-EXIT.md`. No `unsafe`; no `unwrap`/`expect` in library code;
no literal secret-shaped strings; no network; tests in temp `HOME`/`CODEX_CONFIG_HOME` and a
temp cache.

## What to build

### 1. Toolchain model and id (§11.1–§11.2, R119–R121, R131)
- Named layers: **system**, **package**, **baseline** (a curated floor drawn from the tool
  catalogue, R122), **extension families** (TOML, `requires`/`provides`, R122).
- `toolchain.<id>` cells with facets `@layers`, `@pkg`, `@tools`, `@capabilities`, `@ext`,
  `@lock`.
- Id grammar `platform[-arch][-distro]-pkgset[-ext[...]]` (canonical arch; `linux-musl`;
  docker containers are nested toolchains, not a distro).
- The id is stored as an event, not recomputed; `@lock` holds resolved versions separately.
- The toolchain is per uid, stored with the workspace; a session records the id and lock it ran
  under.

### 2. Capabilities across layers, extensions and ensure (§11.3, R123–R124)
- `capability.<v>.<o>@providers` and `@toolchains` aggregate providers across the toolchain's
  layers (reuse the M8.0 capability data and the M6.5 capability registry shape).
- Enabling an extension (`ext[data]`) runs its ensure steps (consent, install through the
  package manager / nix — the M6.5 ensure chain), updates the lock; disabling **does not
  uninstall** (gc is explicit).
- `codex toolchain use <id>` / `codex toolchain list|show|ext|lock|gc`.

### 3. Grounding pipeline and tool cards (§11.4, R125–R126, R129–R130)
- Pipeline: discover → acquire → probe → extract → assert → annotate; a `tool.<bin>` card with
  the fixed fields (path, version, usage, switches/options, env, exit codes, examples, …).
- Per-field **provenance and confidence**: `documented`, `verified`, `observed`, `inferred`;
  deterministic extraction first — `man`, `--help`, shell completions, tldr, example sections
  — before anything else; **no model needed to plan**.
- A tool card has **confidence per field**; every field names its source (document + span/range).
- System cards carry the baseline they were measured on (BSD / GNU / BusyBox); a step is not
  reused across baselines; simulate modes and rootless managers are recorded.
- Optional model bounds (R129): a model may parse a sentence or propose a field; its output is a
  source range sliced from the document; it never composes a command. Not required by default.

### 4. Learning layer (§11.5, R128)
- The system layer is probed at first start; everything else is grown on demand.
- Cards are invalidated by version or mtime change and re-probed; the cache/key carries the
  content hash so a stale card never answers.

### 5. Artifacts, lock and gc (§11.6, R127)
- Artifact records for everything the program installs or generates (nix profile entries,
  downloaded assets, generated cards); `codex toolchain lock` freezes the resolved versions;
  `codex toolchain gc` lists and removes **exactly** what this program installed — never
  system-package-owned or user-owned files.

## Acceptance (Annex D M6.7)
1. `toolchain.use darwin-arm64-brew+nix` resolves and lists capabilities;
2. enabling `ext[data]` installs `mlr` via nix and grounds it from its man page (a fixture/man
   page in tests; the live path may be skipped when nix is absent);
3. a tool card has confidence per field;
4. `toolchain gc` lists exactly what this program installed;
5. no model needed to plan;
6. `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
   `cargo test --workspace --no-fail-fast` green (prior suite unchanged, 938 at M6.5);
   `tests/M6.7-EXIT.md` (tables + smoke); `## ACK` / `## RESULT`; commit + push `main`.

Executor: **development** session (sequential, `main`); persona per `AGENTS.md`.

T157 (M6.7, ORD-153) acknowledged — development session, sequential on `main`; persona: Principal
Rust Architect + Principal AI Architect (capability/grounding design).

- **Goal**: named toolchain layers (system, package, baseline, extension families) with the id
  grammar and `toolchain.<id>` cells, capability providers across layers, the grounding pipeline
  into `tool.<bin>` cards with per-field confidence and source spans, card invalidation, artifact
  records, lock and `toolchain gc` — CPU-only, deterministic first, no model required to plan.
- **In scope**: `crates/codex-toolchain/**` (new), `crates/codex-cli/src/{toolchain_cmd.rs, cli.rs,
  main.rs}`, `crates/codex-cli/tests/*`, `tests/M6.7-EXIT.md`, `README.md`, this order,
  `plans/NEXT-STEPS.md`.
- **Out of scope**: rewriting the M8.0 `codex-pkg` capability resolver (providers are exposed on
  `toolchain.<id>` instead), root package managers (apt/dnf/pacman are modelled, never invoked),
  on-demand runner execution (`nix run`/`uvx`/`npx`), any network, real installs in tests (the
  `nix` is a stub on the test PATH; the man page is a fixture).

## RESULT

T157 landed. `codex-toolchain` (2,326 src lines + 8 family TOMLs), CLI `codex toolchain …`
(`toolchain_cmd.rs` 503 lines), 9 unit tests + 5 CLI acceptance tests; both resolvers
(`toolchain`, `tool`) mounted in the host graph.

### What landed

- `crates/codex-toolchain/`:
  - `id.rs` — `Platform` (darwin, linux, linux-musl, freebsd, wsl), `Arch` (arm64, x86_64, armv7,
    riscv64 with aarch64/amd64/homebrew aliases), `Distro` (debian/fedora/arch/alpine/suse/gentoo/
    nixos with family aliases), `Pkg` (sys, brew, nix, apt, dnf, pacman, apk, zypper, emerge, port)
    with `simulate()` and `rootless()`; `ToolchainId::parse`/`canonical`/`with_ext`/`host`.
  - `model.rs` — layers (`LayerKind`, `Layer`), families (`Family`, `Families::builtin`/`load_dir`),
    `capability_of` curated table, `BASELINE_TOOLS` (17), `SYSTEM_TOOLS` (24), `Provider`,
    `Toolchain` (`providers`, `capabilities`, `available_capabilities`, `tools`, `facets_json`),
    `Lock`/`LockEntry`, `Artifact`/`ArtifactStore`, `gc_plan`/`gc_apply`, `protected_path`,
    `ToolchainStore` (events, artifacts, lock, cards dir, families dir).
  - `ground.rs` — `Confidence` (`documented`/`verified`/`observed`/`inferred`, `is_grounded`),
    `SourceRef{document,start,end}`, `Field`, `OptionField`, `ToolCard` (+ `confidence_map`,
    `dry_run_verified`), `probe_on_path`/`probe_live`/`probe_from_dir`, `sections` (roff `.SH` and
    markdown `#`), `extract` (NAME → summary, SYNOPSIS → synopsis + args, OPTIONS man → documented
    + `--help` → observed, ENVIRONMENT, FILES, EXIT STATUS, EXAMPLES/tldr), `content_hash`
    (blake3 16 hex), `Proposal`/`slice_proposal`, `CardStore` (freshness by mtime+path),
    `host_baseline` (bsd/gnu/busybox), `ground`, `ground_cached`.
  - `resolver.rs` — `ToolchainResolver` (domain `toolchain`), `ToolResolver` (domain `tool`).
  - `families/*.toml` — data, media, archive, sec, net, dev, docs, ai (requires/provides).
- `crates/codex-cli`: `toolchain list|show|use|ext list|ext enable|ext disable|lock|gc|ground|cards`;
  `ext enable` runs the ensure chain (nix → `nix profile install nixpkgs#<tool>`, brew →
  `brew install <tool>`), grounds each tool (fixture dir or live), saves the card, records the
  artifact, advances the id (`-ext[data]`) and records the event; `ext disable` keeps artifacts;
  `gc` plans from artifacts and applies only under non-protected roots.
- Tests: `crates/codex-toolchain/tests/toolchain.rs` (9), `crates/codex-cli/tests/m67_cli.rs` (5).
- `tests/M6.7-EXIT.md` (Table A acceptance, Table B R119–R131, smoke, limits).

### Verification

- Acceptance 1–5 pass (Table A); `tests/M6.7-EXIT.md` written.
- `cargo fmt --all -- --check` clean; `cargo clippy --workspace --all-targets -- -D warnings` clean;
  `cargo test --workspace --no-fail-fast` → exit 0, **952 tests passed, 0 failed** (938 at M6.5 + 9
  `codex-toolchain` unit tests + 5 CLI acceptance tests in `m67_cli.rs`).

### Errors fixed on the way

- gc refused to delete temp files because `protected_path` listed `/var` (macOS tempdirs live under
  `/var/folders/…`): the protected roots are now `/usr /bin /sbin /etc /System /Library
  /Applications /opt/homebrew /nix/store`.
- clippy: `map(..).flatten()` on Option → `and_then`; a four-tuple return type → `ParsedOption`
  alias.
- `Family` shadowed a `&String` in the lock branch (`families.get(family)` → `spec`).

### Limits / carried items

- `capability.<v>.<o>@providers`/`@toolchains` are exposed on `toolchain.<id>@capabilities`
  (providers carry `toolchain`), not by extending the M8.0 `codex-pkg` resolver.
- Ensure runs only `nix` and `brew`; apt/dnf/pacman are modelled (simulate modes, rootless flags)
  but never invoked. No on-demand runner execution.
- Grounding parses man sections and `--help` option lines (roff `.SH`/``/`\-`/`\(xx`);
  `.TP`/`.IP` macros are not interpreted; completions are probed but not parsed into options; the
  tldr fallback needs a fixture/man-less source.
- First-start probe of the system layer is not automated (on-demand `ground`); card invalidation
  is by mtime + path; `content_hash` is carried on the card but not used as a cache lookup key.
- Artifact licences recorded by `ext enable` are `unknown` (family TOMLs do not carry per-tool
  licences).
