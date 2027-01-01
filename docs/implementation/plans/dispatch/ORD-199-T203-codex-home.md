# ORD-199 — T203: the codex home — one self-contained root (`~/.codex`, `CODEX_HOME`), `codex home path|size|prune|migrate`

status: queued · milestone: M9.6 (D346, spec §6.3 rewritten) · refs: D346, §6.3; 2-R101 §10 (config/startup files, now under the home)

**Scope note:** one resolver for every kind of state — `CODEX_HOME` (`~/.codex` default) with the
subtrees of §6.3; the legacy XDG paths are read only by `codex home migrate`. The socket/runtime
stays in the OS temp dir (104-byte `sun_path`); the project `.codex/` stays project-local.

## Goal

1. **One resolver** — a `codex-home` resolver (in `codex-proto` or a small crate) used by every
   crate that reads state: `CODEX_HOME` (env) → `~/.codex`; `CODEX_STATE_DIR` stays an alias for a
   deprecation window (warn once). Subtrees: `config.toml`, `workspace.toml`, `init.codex`,
   `workspace.codex`, `providers.toml`, `agents/`, `fn/`, `prompts/`, `routines/`, `domains/`,
   `profiles/`, `seeds/`, `models/`, `embeddings/`, `index/`, `graph/`, `claims/`, `captures/`,
   `shares/`, `state/` (daemon.json, leases, audit, sessions, jobs, history), `cache/`, `logs/`.
   Root `0700`.
2. **Every default path moves** — sessions (`state/sessions`), the netnode state (`state/`,
   `shares/`), the graph/ctx state, the config (`config.toml` at the root), the models cache, the
   index, the audit, the embeddings; no `~/.config/codex`, `~/.local/state/codex`,
   `~/.local/share/codex`, `~/Library/Caches/codex` default remains. A compatibility read of the
   legacy path only where the new one is absent (warn once, naming `codex home migrate`).
3. **`codex home` verbs** (the existing `attach|status|detach` keep their place): `codex home
   path` prints the root; `codex home size [--json]` the per-subtree usage; `codex home prune
   [--deep]` removes `cache/`, `logs/`, and with `--deep` `index/` (the rebuildable set; never
   `models/` or the irreplaceable trees); `codex home migrate [--prune]` copies the legacy XDG
   trees in, verifies, and leaves the old tree unless `--prune`.
4. **The socket** stays in the OS temp dir (mountd already there); the lock files with it.
5. **Docs**: `docs/implementation/plans/CODEX-HOME-RESULTS.md`, record `D0347`,
   `tests/CODEX-HOME-EXIT.md`, `NEXT-STEPS.md`; §6.3 is already rewritten (D346).

## Scope (allowed paths)

`crates/codex-home/**` (new if a crate is warranted) or `crates/codex-proto/**`,
`crates/codex-netnode/**`, `crates/codex-cli/**`, `crates/codex-graph/**`,
`crates/codex-models/**`, `crates/codex-index/**`, `crates/codex-jobs/**`, `crates/codex-cron/**`,
`crates/codex-secrets/**`, `crates/codex-daemon/**` (if present), `crates/codex-cli/tests/**`,
`docs/implementation/plans/CODEX-HOME-RESULTS.md`, record `D0347`, `tests/CODEX-HOME-EXIT.md`,
`docs/implementation/plans/NEXT-STEPS.md`.

## Acceptance

1. A fresh `HOME` gives `~/.codex` as the root; `CODEX_HOME=/x` moves everything; `CODEX_STATE_DIR`
   still works as an alias (warn once); no file is created under `~/.config/codex`,
   `~/.local/state/codex`, `~/.local/share/codex`, `~/Library/Caches/codex` by default.
2. `codex home path`, `size [--json]`, `prune [--deep]`, `migrate [--prune]` behave as specified; `migrate` copies a legacy
   tree, verifies, and leaves the old one unless `--prune`.
3. The runtime dir is canonical (`/run/codex/`, `/var/run/codex/`; per-user `$XDG_RUNTIME_DIR/codex/` or `$TMPDIR/codex/`; never `/tmp`); the path length is checked against `sun_path`; the root is `0700`.
4. All tests hermetic (temp `HOME`); `cargo fmt --check`, `clippy --workspace --all-targets -- -D
   warnings`, `cargo test --workspace --no-fail-fast` green; exit doc; record D0347; `## ACK` /
   `## RESULT`; commit + push `main`.

Executor: **development** session (sequential, `main`); persona per `AGENTS.md`.

## ACK

Executor: development session (sequential, `main`), 2027-01-01. Goal: one self-contained codex
home — a single resolver (`CODEX_HOME` → `~/.codex`) with the §6.3 subtrees, every default path
moved off `~/.config/codex`, `~/.local/state/codex`, `~/.local/share/codex`,
`~/Library/Caches/codex`, the legacy XDG trees read only by `codex home migrate`, the runtime dir
canonical (never `/tmp`, `sun_path`-checked) and the root `0700`. Out of scope: the project-local
`.codex/`, `data/`, secrets, the GPU job, other orders' files.

## RESULT

Delivered; D347; results `docs/implementation/plans/CODEX-HOME-RESULTS.md`; exit
`tests/CODEX-HOME-EXIT.md` (A1 PASS, A2 PASS, A3 PASS, A4 PASS).

1. **One resolver** — `crates/codex-proto/src/home.rs`: `resolve` (`CODEX_HOME` → `~/.codex`),
   the 18 §6.3 subtrees + the 5 root files, retention classes, `prune_set` (cache + logs, `--deep`
   adds index), `legacy` + `resolve_kind` (legacy variables honoured with a one-time warning naming
   `codex home migrate`; a legacy tree read only where the new path is absent), `runtime_dir`
   (`$XDG_RUNTIME_DIR/codex` → `$TMPDIR/codex` → `/run/codex` · `/var/run/codex` → home fallback,
   `/tmp` rejected, `sun_path` checked), `ensure_root` (0700).
2. **`codex home path|size|prune|migrate`** (`home_cmd.rs`, `HomeCommand`, help; `attach|status|
   detach` kept): path (root/created 0700, sources of config/state), size (per subtree with
   retention), prune (`--deep`, `--dry-run`; never models/embeddings/irreplaceable), migrate
   (copy → BLAKE3-verify → leave; conflicts fail, nothing pruned; `--prune` removes the legacy
   trees only after full verification).
3. **Every default moved**: config root `<home>`; state `<home>/state`; sessions
   `state/sessions`; history `state/history.codex`; models `<home>/models`; index `<home>/index`;
   logs `<home>/logs`; socket from the runtime rule; daemon log `<home>/logs/daemon.log`. Readers
   in codex-cli, codex-index, codex-models, codex-graph, codex-jobs, codex-daemon, codex-netnode,
   and (for acceptance 1) the resolver lines of codex-client, codex-write, codex-lang,
   codex-intent, codex-mcp, codex-pkg, codex-toolchain (codex-dev follows), codex-workspace.
   `CODEX_STATE_DIR` stays the state-root alias with the deprecation warning; legacy variables
   remain explicit overrides only.
4. **Decisions**: `CODEX_STATE_DIR` = the state subtree alias (its old meaning); netnode keeps
   `<home>/net` (share manifests `net/shares`); logs follow the home state; nine crates outside
   the enumerated paths touched at their resolver lines only (recorded in D347 §4); carry-overs:
   `codex-graph::layers` XDG layer table, mountd/vfs volume runtime dir, `Session::for_home`.
5. **Tests**: `crates/codex-proto/src/home.rs` unit tests (14) and
   `crates/codex-cli/tests/codex_home.rs` (7, hermetic temp `HOME`, legacy env cleared); adjusted
   for the moved defaults: `models_root.rs` fixture, codex-models root/dir unit tests,
   `service_cli` socket path, `surfaces` stderr, `cli_help` root page.
6. **Gates**: `cargo fmt --all -- --check` clean; `cargo clippy --workspace --all-targets -- -D
   warnings` exit 0; `cargo test --workspace --no-fail-fast` green: 239 rows, 1445 passed / 0 failed
   / 3 ignored; `python3 tools/docs/build.py` records 926, `check.py` only the pre-existing `Q01`.
   Commit on `main` with explicit
   paths; push per the sprint rule.
