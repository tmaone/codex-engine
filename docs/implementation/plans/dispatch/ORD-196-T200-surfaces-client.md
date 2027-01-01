# ORD-196 — T200: the surfaces on `codex-client` — the domain verbs, `codex mcp`, and `codex desk` (the workspace terminal, inside the `codex` binary)

status: queued · milestone: M9.5 (process model, 2-R101 §2 §3.6) · refs: 2-R101 §2 §3.6; D308 (the surfaces), D309 (the domains); ORD-195 (`codex-client`, the engine split)

## Goal

1. **One front library** — `crates/codex-client`: the local graph reader (the M0 read path) and
   the engine RPC client; no surface re-implements either.
2. **The surfaces as thin adapters** — the CLI (`i` interactive one-shots), the REPL/eval (`e`,
   bare `codex`), the script surface (`s`), the job submitter (`j` — submits to the engine),
   `codex mcp` (`m`, stateless bridge): each a small module over `codex-client`; no surface
   imports a daemon-only crate (the ORD-195 guard extended).
3. **The workspace terminal is `codex desk`** — the old `tui` surface is renamed **`desk`** and
   is a subcommand of the `codex` binary (the `ratatui` crate is linked into the front — it is a
   surface, not a separate install; the `tui` name stays as a hidden alias for a while). No
   `codex-tui` binary is installed (`2-R101 §8.2`).
4. **Size + cold-start numbers** — after the move: `codex`, `codex-tui`, `codexd` sizes and the
   `codex get` p95 recorded.
5. **Docs**: `docs/implementation/plans/SURFACES-RESULTS.md`, record `D0343`,
   `tests/SURFACES-EXIT.md`, `NEXT-STEPS.md`.

## Scope (allowed paths)

`crates/codex-client/**`, `crates/codex-cli/**`, `crates/codex-tui/**` (the desk modules), `Cargo.toml`, `Cargo.lock`,
`.github/workflows/ci.yml`, `benches/**`, `docs/implementation/plans/SURFACES-RESULTS.md`, record
`D0343`, `tests/SURFACES-EXIT.md`, `docs/implementation/plans/NEXT-STEPS.md`.

## Acceptance

1. The five surfaces run over `codex-client`; the CLI guard still passes (no daemon-only crates,
   no ratatui in `codex`).
2. `codex desk` starts the workspace terminal inside the `codex` binary; `codex tui` still works as a hidden alias.
3. Numbers: sizes of `codex` (with the desk) and `codexd`; `codex get` p95.
4. `cargo fmt --check`, `clippy --workspace --all-targets -- -D warnings`, `cargo test
   --workspace --no-fail-fast` green; exit doc; record D0343; `## ACK` / `## RESULT`; commit +
   push `main`.

Executor: **development** session (sequential, `main`); persona per `AGENTS.md`.

## ACK

## RESULT
