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

## ACK
