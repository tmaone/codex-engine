# ORD-166 — T170: Convergence A — adapters as `Adapter` impls, ENV writes, `codex-lang` intent builtins, on-demand runners, leases in `intent.run`

status: queued · milestone: convergence bundle A (carried items from M5 and M6.5) · refs:
`tests/M5-EXIT.md` + `M5-RESULTS.md` carried list; `tests/M6.5-EXIT.md` + `M6.5-RESULTS.md`
carried list; spec §7.3 (adapter contract), §8 (verbs), §15.1 (`intent.<id>` facets), §15.4
(ensure chain: on-demand runners), §28.2 (leases); deliverable `tests/CONVERGENCE-A-EXIT.md`

## Goal
Close the carried seams that block composition, so the language and the write gate see the same
things the CLI does:
1. **zsh/bash adapters as `codex_formats::Adapter` impls** — wired into the shared write path
   (the M5 adapters are standalone contract types today; `Document`/`Cst` is `pub(crate)` in
   `document.rs`), so `set`/`remove` on shell rc files goes through the same adapter the gate
   validates.
2. **ENV config surfaces write** (M5 carried: read-only today) — `/etc/environment` and
   `environment.d/*.conf` through the gate with consent (outside-roots confirmation), typed
   `NAME=VALUE` statements.
3. **`codex-lang` §8 `intent.plan/run/verify` builtins** (M6.5 carried: `codex-lang` was out of
   scope) callable from programs.
4. **Intent facet variants** in `codex-proto` (`intent.<id>@goal` … instead of value fields
   only) — keep the existing value-field path working.
5. **On-demand runners in the ensure chain** (`nix run`, `uvx`, `npx`) as the layer between
   "present" and "package manager" (§15.4 chain: present → on-demand → package manager →
   cannot); recorded in the plan step with the runner named.
6. **Leases inside `intent.run`** — compile the plan's write-set into the M8.5 contract arbiter
   lease (TTL, fencing token) so two concurrent intents touching the same paths serialize.

## Scope (allowed paths)
`crates/codex-formats/**` (Adapter impls for zsh/bash; ENV surfaces), `crates/codex-graph/**`,
`crates/codex-lang/**` (builtins + evaluator wiring), `crates/codex-proto/**` (Facet variants),
`crates/codex-intent/**` (runner layer, leases), `crates/codex-cli/src/{*.rs}` + tests
`crates/codex-cli/tests/*`, `README.md`, this order, `plans/NEXT-STEPS.md`,
`tests/CONVERGENCE-A-EXIT.md`. No `unsafe`; no `unwrap`/`expect` in library code; no literal
secret-shaped strings; temp fixtures only; never edit real rc files or `/etc/environment`.

## Acceptance
1. `set shell.config.zsh.…` / `config."~/.zshrc".PATH` goes through the shared Adapter write
   path (one code path with fish), byte-exact round-trip on a fixture; `validate` runs (W1/W3).
2. `config."/etc/environment".…` write refuses without outside-roots consent and succeeds with
   it (temp fixture path).
3. a `codex-lang` program calls `intent.plan("…")` and gets the plan cell; `intent.run` behind
   the write grant.
4. `codex get 'intent.<id>@goal'` resolves through the new facet (existing `intent.<id>.goal`
   still works).
5. ensure chain: with `nix run`/`uvx`/`npx` available and the package manager absent, the plan
   carries an on-demand step naming the runner; the order of the chain is recorded.
6. two intents writing the same path serialize on the arbiter lease (`blocked_by`/holder).
7. `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
   `cargo test --workspace --no-fail-fast` green (prior suite unchanged); exit doc;
   `## ACK` / `## RESULT`; commit + push `main`.

Executor: **development** session (sequential, `main`); persona per `AGENTS.md`.

## ACK
