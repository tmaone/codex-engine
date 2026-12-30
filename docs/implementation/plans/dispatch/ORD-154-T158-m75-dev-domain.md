# ORD-154 — T158: M7.5 — Dev domain

status: queued → dispatch after M6.7 verified · milestone: M7.5 (v0.10) · refs: Annex D M7.5 row;
R148–R160; spec §12.0–§12.10 (tree §12.1, subdomains §12.2, defaults/tiers §12.3, languages
§12.4, filetypes §12.5, databases §12.6, containers §12.7, editors §12.8, extensions §12.9),
§11 (toolchains), §15 (intent/capability routing); deliverable `tests/M7.5-EXIT.md`

## Goal
**The dev domain**: `dev` registered with its subdomains and TOML toolset trees, OS development
baselines, `dev.lang.<id>` toolchain rows, `dev.files.<type>` views over the `fs` node, the
`dev.db` default set (first SQL query installs it), `dev.lsp`, `dev.edit` (user vs agent),
extension families, `container` as a root domain, and intent/capability routing through `dev.*`.
CPU-only, no network, no model needed.

## Scope (allowed paths)
`crates/codex-dev/**` (new: dev tree + toolset TOMLs, subdomain resolvers, dev.lang rows,
dev.files views, dev.db, dev.lsp, dev.edit, container root domain resolver), seeds under
`seed/` if a tree asset is a compiled seed, `crates/codex-cli/src/{dev_cmd.rs, cli.rs, main.rs}`
(and `container_cmd.rs` if separate), `crates/codex-toolchain` / `crates/codex-graph` /
`crates/codex-pkg` only where a seam is needed, `crates/codex-cli/tests/*`, `README.md`,
this order, `plans/NEXT-STEPS.md`, `tests/M7.5-EXIT.md`. No `unsafe`; no `unwrap`/`expect` in
library code; no literal secret-shaped strings; no network; tests in temp `HOME` /
`CODEX_CONFIG_HOME` / `CODEX_STATE_DIR`; never install real packages in tests (ensure is
simulated or stubbed).

## What to build

### 1. Domain tree and subdomains (§12.1–§12.2, R148–R149)
- `dev` is a registered root domain with subdomains: `dev.lang.<id>`, `dev.build`, `dev.db`,
  `dev.web`, `dev.data`, `dev.docs`, `dev.shell`, `dev.edit`, `dev.files.<type>`, `dev.lsp`,
  `dev.pkg`.
- Tree: domain → subdomain → toolset → extension; toolsets are **TOML data** with `default`
  and `optional` lists (same shape as an extension family), compiled into the crate like the
  M6.7 families.
- **First-need rule (R150)**: OS development baseline first (`xcode-select` /
  `build-essential` / `@c-development` / `base-devel` / `build-base` / `devel_basis`), then the
  whole default toolset of the subdomain; optionals are never auto-installed.
- **Tiers (R151)**: core (cc, make, python3, shell, git, pkgconf via the OS baseline),
  preferred (rust, go, node/ts, sql clients), optional (java, c#, ruby, php, swift, kotlin,
  dart, r, julia, …).
- **Coverage rule (R157)**: default sets ≥ 60 % of the declared population, catalogue +
  optionals ≥ 90 %; defaults are CLI < 100 MB, permissive licence, no daemon/login.

### 2. Languages (§12.4, R152–R153, R155)
- `dev.lang.<id>` carries a fixed toolchain row (compiler, build, package manager, lint,
  format, LSP, version manager) and the default package manager per ecosystem (uv, pnpm,
  cargo, go, …).
- **PEP 668**: detect `EXTERNALLY-MANAGED`, never delete it; answer `uv venv` / `uv run` or
  `python3 -m venv`.
- `dev.lsp` records installed servers and their commands; first-party/third-party and licence
  per language.

### 3. Subdomain defaults (§12.9, R154) and filetype views (§12.5, R158)
- `dev.web`: html/css tooling, nginx as the de-facto server; `dev.shell`: shellcheck/shfmt;
  `dev.docs`: markdown tools; `dev.data`: jupyter tooling.
- `fs` owns bytes; `dev.files.<type>` owns structure as a **view over the fs node**, offered
  only when its toolset is enabled (five-line boundary rule). Acceptance: 
  `dev.files.md."README.md".headings` resolves.

### 4. Databases (§12.6, R160)
- `dev.db` **first query installs the whole default set** (sqlite3, postgres client, duckdb);
  mysql/redis/mongo are optionals; the install goes through the ensure chain (simulated in
  tests).

### 5. Editors (§12.8, R156)
- `dev.edit.user` (editors) vs `dev.edit.agent` (non-interactive transforms with dry-run +
  undo); the agent path never requires an editor.

### 6. Containers (§12.7, R159)
- `container` is a **root domain**: runtimes, images, `ps`, compose, build, limits; operations
  go through the write gate. Acceptance: `container.docker.ps` lists containers (fixture/stub
  when Docker is absent).

### 7. Extensions and routing (§12.9, R148–R149)
- Extension families: `ext[data]` enables `dev.data` + `dev.db` (via the M6.7 family
  mechanism); disabling does not uninstall.
- Intent/capability routing through `dev.*` (M6.5 capabilities resolve through the dev domain's
  toolchains).

## Acceptance (Annex D M7.5)
1. a first SQL query installs the `dev.db` default set (simulated ensure in tests);
2. `dev.files.md."README.md".headings` resolves;
3. `container.docker.ps` lists containers (stub/fixture when Docker is absent);
4. `ext[data]` enables `dev.data` + `dev.db`;
5. no model needed;
6. `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
   `cargo test --workspace --no-fail-fast` green (prior suite unchanged, 952 at M6.7);
   `tests/M7.5-EXIT.md` (tables + smoke); `## ACK` / `## RESULT`; commit + push `main`.

Executor: **development** session (sequential, `main`); persona per `AGENTS.md`.

T158 (M7.5, ORD-154) acknowledged — development session, sequential on `main`; persona: Principal
Rust Architect + Principal AI Developer.

- **Goal**: the `dev` root domain with its subdomains and TOML toolset trees, `dev.lang.<id>`
  rows (with PEP 668 and LSP/licence), `dev.files.<type>` views over the `fs` node, `dev.db`
  (first query installs the default set), `dev.lsp`, `dev.edit` (user vs agent), extension family
  mapping, and `container` as its own root domain with the write gate.
- **In scope**: `crates/codex-dev/**` (new), `crates/codex-cli/src/{dev_cmd.rs, cli.rs, main.rs}`,
  `crates/codex-cli/tests/*`, `tests/M7.5-EXIT.md`, `README.md`, this order,
  `plans/NEXT-STEPS.md`.
- **Out of scope**: real package installs (ensure is stubbed with `nix`; `--simulate` records
  argv), a real Docker daemon (the `docker` stub), any network, any model, rewriting the M6.7
  toolchain family TOMLs.

## RESULT

T158 landed. `codex-dev` (1,473 src lines + 2 toolset TOMLs: 9 subdomains, 18 languages),
CLI `codex dev …` + `codex container …`, 9 unit tests + 5 CLI acceptance tests; `dev` and
`container` resolvers mounted in the host graph.

### What landed

- `crates/codex-dev/`:
  - `model.rs` — `Toolset` (`default`/`optional`, `default_coverage`, `full_coverage`), `Tier`
    (core/preferred/optional), `LangRow` (`row()` = compiler/build/package_manager/lint/format/
    lsp/version_manager; `lsp_provider`, `lsp_licence`), `DevModel::builtin` over
    `toolsets/subdomains.toml` + `toolsets/languages.toml`, `SUBDOMOMAIN_FAMILY` (data→{data,db},
    net→web, dev→{shell,edit}, docs→docs, media→media), `enabled_subdomains`, `view_offered`,
    `lsp_servers`, `edit_view`/`agent_transforms`, `os_dev_baseline` (darwin/debian/fedora/arch/
    alpine/suse), `pep668_answer`, `tree_json`.
  - `views.rs` — `dev.files.<type>`: md (headings outside fences, links, words, code_blocks,
    frontmatter), json (keys, valid, size), toml (tables, valid, size), csv (columns, rows);
    `VIEW_TYPES`, `view_fields`, `view(root, type, file, field)`; bounded lists (≤ 200); errors
    name the fields.
  - `db.rs` — `DbState`/`DbToolState`/`DbOutcome`, `dev_state_dir`, `load_state`/`save_state`,
    `ensure_argv` (nix → `nix profile install nixpkgs#<tool>`, brew → `brew install <tool>`),
    `ensure_default_set`, `query` (first query ensures and records state, then runs
    `sqlite3 :memory: <sql>`), `db_view`.
  - `container.rs` — `RUNTIMES` (docker, podman), `READ_FIELDS`, `WRITE_OPS`, `default_runtime`,
    `version`, `ps` (tab-separated `{{.ID}}	{{.Image}}	{{.Status}}	{{.Names}}` parsed into
    objects), `running`, `images`, `limits` (partial view), `compose`, `build`.
  - `resolver.rs` — `DevResolver` (domain `dev`: tree, enabled, lang.<id>[.field|.pep668], lsp,
    edit, db, files.<type>.<file>.<field>, subdomains) and `ContainerResolver` (domain
    `container`: runtime, version, ps, images, running, limits, compose, build; write ops →
    `GrantDenied`).
- `crates/codex-cli`: `dev_cmd.rs` (316 lines: handlers for `dev` and `container`);
  `cli.rs` (`DevCommand`, `DevDbCommand`, `ContainerCommand`); `main.rs` mounts both resolvers;
  `Cargo.toml` adds `codex-dev`.
- Tests: `crates/codex-dev/tests/dev.rs` (9: coverage rule, tiers, language rows, PEP 668,
  markdown/json/csv views, ext mapping, edit view, OS baseline), `crates/codex-cli/tests/m75_cli.rs`
  (5: first-query install, `dev.files.md."README.md".headings`, container ps + write gate,
  ext[data] enables data+db, determinism/no-model).
- `tests/M7.5-EXIT.md` (Table A acceptance, Table B R148–R160, smoke, limits).

### Verification

- Acceptance 1–5 pass (Table A); `tests/M7.5-EXIT.md` written.
- `cargo fmt --all -- --check` clean; `cargo clippy --workspace --all-targets -- -D warnings` clean;
  `cargo test --workspace --no-fail-fast` → exit 0, **966 tests passed, 0 failed** (952 at M6.7 +
  9 `codex-dev` unit tests + 5 CLI acceptance tests in `m75_cli.rs`).

### Errors fixed on the way

- `SUBDOMOMAIN_FAMILY` pairs were written (subdomain, family) with the wrong order for `db`/`web`/
  `shell`/`edit` — corrected to (subdomain, family) and asserted by the unit test.
- borrow of `sub` while moving it in `DevResolver::children`; `Value::map` misuse in the lsp text
  printer; `join(&Vec<Value>)` → `join(&JsonValue::Array(..))`; clippy single-match and redundant
  closure.

### Limits / carried items

- The subdomain ensure chain is wired for `dev.db` only (the acceptance path); other subdomains
  report their toolsets and the `ensure_argv` helper is shared.
- `os_dev_baseline` is tabled and reported, not executed.
- `container` reads shell out to `docker`/`podman` on PATH (stub in tests); `limits` is a static
  partial view; `compose`/`build` are read-only command shapes; build/run are write-gated.
- `dev.files` views resolve against the process cwd; `md.links` scans inline links only;
  `csv.rows` counts non-empty lines.
- `dev.lsp.installed` is a PATH probe (null for file-named servers such as `LanguageServer.jl`).
- PEP 668 inspects the compiler prefix on PATH; no interpreter → `{"managed": false}`.
- Coverage is over the declared population; the < 100 MB / permissive / no-daemon rule is curated
  data, not measured.
