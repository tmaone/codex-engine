# ORD-003 — T3: `codex-graph` (env / fs / bin resolvers, mounts, epochs)

status: queued for the development session · milestone: M0 · refs: M0-DoR D3 + T3; spec
§7.1, §7.2 (domains, subpaths), §7.4 (facets), §17.3; R1 (a domain with no provider exists — reports
`absent`, never an error), R14 (skeletons only)

## Goal
The resolution layer between `codex-proto` and the CLI: `Resolver` trait, `Mount` (domain → provider
or absence), `Epoch` counter; resolvers for `env`, `fs`, `bin`.

## Scope (allowed paths)
`crates/codex-graph/**`, `crates/codex-proto/**` (only if a type is missing), root `Cargo.toml`/`Cargo.lock`
(add the crate dep), this order file, one line in `plans/NEXT-STEPS.md`. No CLI code (T4), no harness.

## What to build
- `Resolver` trait (`resolve(path) -> Cell`, `children(path)`, facets), `Mount`, `Epoch`.
- **env**: process environment, `$PATH` split (`,`/`:` platform separator), `/etc/shells`, `$SHELL`,
  `$PWD` — skeletons per **R14**: no file parsed, no package manager touched, no `--help` run.
- **fs**: files/dirs; `~` = home; stat facts (`@kind`, `@mtime`, `@size`); `@hash` only on request
  (blake3); children listing; symlink handling stated; never read a file's contents to answer a stat.
- **bin**: `$PATH` executables by name (file list + stat), first hit wins on duplicates, dedupe by
  final path.
- A domain with no provider exists and reports absence per R1 (kind/status null with reason).
- **Tests**: unit per resolver on fixture env/tree; host integration (env.PATH, fs.~, bin); epoch
  behaviour; absence semantics.

## Acceptance
`cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`
green; no `unsafe`; no panics on bad input; deps only from M0-DoR §3. Append `## ACK` and `## RESULT`
(commit sha, commands + outcomes, decisions, next step) to this file; commit + push `main`.

Executor: the **development** session (formerly implementation), working sequentially in the main checkout on branch `main`; persona per repo `AGENTS.md` (name your principal mode(s) first line); commit + push `main`. Kanban is the ledger only; the researcher verifies and folds.

Env: host macOS arm64, cargo 1.101; ultra GPU job running (do not touch); Lima VMs stopped except when this order says otherwise; colima/dockhand running (do not touch); repo main includes T2 merged (`a6edc8e`) and this order.
