# ORD-196 — T200: the surfaces on `codex-client` — the domain verbs, `codex mcp`, and `codex-workspace` (the workspace front, its own binary; `codex i` / `--interactive`)

status: queued · milestone: M9.5 (process model, 2-R101 §2 §3.6) · refs: 2-R101 §2 §3.6; D308 (the surfaces), D309 (the domains); ORD-195 (`codex-client`, the engine split)

## Goal

1. **One front library** — `crates/codex-client`: the local graph reader (the M0 read path) and
   the engine RPC client; no surface re-implements either.
2. **The surfaces as thin adapters** — the CLI (`i` interactive one-shots), the REPL/eval (`e`,
   bare `codex`), the script surface (`s`), the job submitter (`j` — submits to the engine),
   `codex mcp` (`m`, stateless bridge): each a small module over `codex-client`; no surface
   imports a daemon-only crate (the ORD-195 guard extended).
3. **The workspace front is its own binary: `codex-workspace`** (`2-R101 §9.3`) — the old `tui`
   surface becomes `crates/codex-workspace` (bin `codex-workspace`), a client of `codex-client`
   (never of the engine crates); `codex i` and `codex --interactive` exec the sibling
   `codex-workspace`; `codex tui` stays a hidden alias; the `codex` (REPL) binary does not link
   `ratatui`. The `i` surface in the help is the workspace. It loads `~/.config/codex/workspace.toml`
   (its UI config) and runs `workspace.codex` at start (2-R101 §10.1); `codex-workspace --init`
   writes the fully-defaulted `workspace.toml`.
4. **Size + cold-start numbers** — after the move: `codex`, `codex-tui`, `codexd` sizes and the
   `codex get` p95 recorded.
5. **Docs**: `docs/implementation/plans/SURFACES-RESULTS.md`, record `D0343`,
   `tests/SURFACES-EXIT.md`, `NEXT-STEPS.md`.

## Scope (allowed paths)

`crates/codex-client/**`, `crates/codex-cli/**`, `crates/codex-tui/**` → `crates/codex-workspace/**` (the crate renamed), `Cargo.toml`, `Cargo.lock`,
`.github/workflows/ci.yml`, `benches/**`, `docs/implementation/plans/SURFACES-RESULTS.md`, record
`D0343`, `tests/SURFACES-EXIT.md`, `docs/implementation/plans/NEXT-STEPS.md`.

## Acceptance

1. The five surfaces run over `codex-client`; the CLI guard still passes (no daemon-only crates,
   no ratatui in `codex`).
2. `codex-workspace` starts the workspace front; `codex i` and `codex --interactive` exec it; `codex tui` still works as a hidden alias; the `codex` binary no longer links ratatui.
3. Numbers: sizes of `codex`, `codex-workspace`, `codexd`; `codex get` p95.
4. `cargo fmt --check`, `clippy --workspace --all-targets -- -D warnings`, `cargo test
   --workspace --no-fail-fast` green; exit doc; record D0343; `## ACK` / `## RESULT`; commit +
   push `main`.

Executor: **development** session (sequential, `main`); persona per `AGENTS.md`.

## ACK

Executor: development session (sprint 3), 2027-01-01. Goal: the surfaces over one front library
(`codex-client`) and the workspace front as its own binary (`codex-workspace`), with
`~/.config/codex/workspace.toml` and `workspace.codex`. Out of scope: the verb move into
`codex-daemon` and the full dependency guard (ORD-200), the REPL's startup files (ORD-198), the
libexec packaging, `data/`, the GPU job.

## RESULT

Delivered.

1. **`codex-client` is the front library**: the local graph reader (`graph::{host,get,tree}`,
   `display`), the shared view model (`theme` with a plain `Color`, `palette`, `themes_data`,
   `fonts`, `session`, `planes`, `views`, `jobs` read model over `jobs.toml`/`job-state.json`) and
   `state::config_root()`. The CLI's reads and the four UI-touching verbs use it.
2. **`crates/codex-tui` → `crates/codex-workspace`** (bin `codex-workspace`); `codex i`,
   `codex --interactive` and the hidden alias `codex tui` exec the sibling with argument
   passthrough (`$CODEX_WORKSPACE`; missing → typed `E_WORKSPACE_DOWN` + build hint); the `codex`
   binary links no `ratatui`/`crossterm`/`codex-tui`/`codex-workspace` (guard test + CI step).
   The help surface is `i, tui [options]` (canonical `i`).
3. **`workspace.toml`**: one schema (`codex_workspace::config::SCHEMA`, 8 tables / 13 keys),
   `--init [--force]` writes the fully-defaulted file (a comment per key), `--show-config` prints
   the effective values, errors name the key, a flag beats the file and the file beats the
   defaults, and every key drives the app. **`workspace.codex`** runs at start through the `codex`
   language front (live and harness starts; `--no-startup`; `--verbose`; a failure stops the start
   with its exit code).
4. **Numbers** (release, M1): `codex` 81,324,192 → 80,252,672 B; `codex-workspace` 6,631,760 B;
   `codexd` 3,567,440 → 3,567,456 B; `codex get` worst single-cell median 60.8 ms (p95 ≤ 72.5 ms;
   PASS ≤ 80 ms).
5. **Gates**: `cargo fmt --all -- --check` clean; `cargo clippy --workspace --all-targets -- -D
   warnings` clean; `cargo test --workspace --no-fail-fast` **1376 passed, 0 failed, 3 ignored**;
   `python3 tools/docs/build.py` records 920. D343 written; exit doc `tests/SURFACES-EXIT.md`;
   results `docs/implementation/plans/SURFACES-RESULTS.md`; `benches/RELEASE.md` § T200;
   NEXT-STEPS § T200. Commit on `main` (not pushed — the researcher pushes).
6. **Not met / carried (corrected after the first pass)** — acceptance row 1 is **partial**: the
   daemon-verb crates (`codex-netnode`, `codex-models`+`ort`, `codex-index`, `codex-jobs`,
   `codex-cron`, `codex-vfs`, `codex-mcp`) remain in `codex-cli`'s normal dependency tree because
   the verb modules still live there; moving them needs `crates/codex-daemon`, outside this
   order's allowed paths → **ORD-200** (with `tools/guard/cli-deps.sh`). The guard lands the
   exclusions this order can hold (no terminal UI in `codex`, no engine runtime in
   `codex-workspace`) and fails on any new leak. Also carried: `codex-workspace` → `codex-graph` →
   `codex-models` (`domain` only; split in ORD-200), the REPL's
   `init.codex`/`startup.codex` (ORD-198), the libexec layout (ORD-200), and 2-R101 §5's order
   table (research doc, not in scope).
