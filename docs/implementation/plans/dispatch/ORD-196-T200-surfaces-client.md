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

## RESULT
