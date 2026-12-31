# ORD-180 — T184: Convergence D — the language verbs, the slot UI, the public-address probe, the intent facets

status: queued · milestone: convergence D (carried from CLI-SURFACES, M6.5, M8.5) · refs: `CLI-SURFACES-RESULTS.md` carried; `M6.5-RESULTS.md` carried; `M8.5-RESULTS.md` carried; §14.5 (the slot UI), §15 (intent), §8 (builtins), §10.4 (`net.addr`), R106, R116, R118, R181, Q89 (closed — Enter never accepts ghost text)

CLI paths: from ORD-171 the CLI is domains + surfaces — use the new paths in all new code,
help text and tests (`codex graph …`, `codex act …`, `codex machine …`, `codex config …`,
`codex net …`, `codex daemon …`, `codex trust …`; surfaces `i/e/s/j/m`). Old spellings survive
only as hidden compatibility aliases and must not appear in new text.

## Goal

Close the carried seams in the language, the workspace and the network probe:

1. **`codex-lang` §8 intent verbs** (R106, R118; carried from M6.5 and convergence A): `intent.plan("<sentence>")`,
   `intent.run(<id>|plan)`, `intent.verify(<id>)` as language builtins on the stdlib table
   (`codex-lang::stdlib`, named args like every other builtin), lowering to the same intent
   engine the CLI uses (`codex act …`): a plan is a cell `intent.<id>` (registered before anything
   runs); `run` goes through the write gate/grant like the CLI (`--yes` equivalent: a grant);
   `verify` returns the verification report. An unbound/failed plan is a typed `E_*` value, never
   a panic; the session records the intent cell.
2. **A graph-read builtin for `eval`** (carried from CLI-SURFACES: "`eval` is an
   expression/program surface only: no graph-read builtin"): one builtin that reads a cell through
   the host's graph (`get(<cell path or string>)`, returning the value/typed absence), so an
   `eval` program can read `env.PATH` / `bin.eza.version` without shelling out. One name, one
   meaning, named args per the stdlib table; the CLI `eval` path and `codex run` share it.
3. **The slot UI in the TUI** (§14.5, R181, Q89): ghost text for a single strong candidate
   (**Enter never accepts the ghost** — Enter takes what was typed; Tab accepts, → accepts to the
   next component boundary; `Ctrl+E` inserts the raw value), and the popup (≤ 5 visible rows with a
   `n/5` counter, candidate kind + source `installed|installable|from cell|inherited` + evidence
   text, arrows move, Tab cycles, Enter accepts, `Ctrl+Space` reopens, Esc steps back popup → ghost
   → bare slot). Rendered in the prompt pane through the existing widgets; headless-testable via
   `--harness` / the TUI test harness. A slot with no candidates shows no ghost and no popup.
4. **`net.addr.public`** (carried from M8.5: "null — opt-in probe, no network in this window"): an
   opt-in probe (config `net.public_probe = true`, default off) that fills `net.addr.public` with
   the external address, **cached** with a short TTL and marked cached in the cell's provenance;
   probe failure or off → `null` with a reason, never an error; no probe is made unless opted in.
   No new verb required (the cell fills on read when opted in; `codex net addr` reports it).
5. **`intent.<id>` facets in `codex-proto`** (carried from M6.5: the `Facet` enum has no intent
   variants): section facets for the intent cell's fields as §15 defines them (`@goal`, `@plan`,
   `@status` — the names the spec's §15 uses; `@desc`/`@status` already exist, so add only the
   missing ones and keep the §7.4 completeness test green with the section-facet list from ORD-175).
   `codex graph get intent.<id>@goal --json` resolves through the graph facet dispatch.

## Scope (allowed paths)

`crates/codex-lang/**` (stdlib, eval, host seam), `crates/codex-intent/**` (the seam the builtins
call), `crates/codex-cli/src/{eval_cmd.rs, intent_cmd.rs, net_cmd.rs, run.rs}`, `crates/codex-proto/**`
(facets), `crates/codex-graph/**` (intent facets, `net.addr.public`), `crates/codex-tui/**` (slot
UI), `crates/codex-tui/tests/**`, `crates/codex-cli/tests/**`, `docs/implementation/plans/CONVERGENCE-D-RESULTS.md`,
record `D0327`, `tests/CONVERGENCE-D-EXIT.md`, `docs/implementation/plans/NEXT-STEPS.md`.

## Acceptance

1. `codex eval 'intent.plan("install ripgrep")'` (or the documented spelling) returns the plan
   cell id and registers `intent.<id>`; `intent.run(<id>)` without a grant is refused with the
   typed grant error, with the grant it executes through the gate; `intent.verify(<id>)` returns
   the report; a malformed sentence is a typed error value, not a panic. `codex eval 'get("env.PATH")'`
   (or the chosen name) returns the cell value; an absent cell is the typed absence, not a crash.
2. TUI slot UI: with one strong candidate the ghost is shown and **Enter does not accept it**
   (Enter submits the typed text), Tab accepts; with ≥ 2 candidates the popup opens (≤ 5 rows,
   `n/5` counter, kind/source/evidence), arrows move, Enter accepts, Esc steps back; `Ctrl+E`
   inserts the raw value. Headless harness test pins both behaviours (ghost + Enter-never; popup
   navigation).
3. `net.addr.public`: default off → `null` with a reason and no probe; opted in → the address is
   filled and marked cached; a probe failure is `null` + reason; TTL expiry re-probes.
4. `codex graph get intent.<id>@goal --json` (and the other new facet names) resolve; the proto
   facet test (section-facet list) stays green.
5. `cargo fmt --check`, `clippy --workspace --all-targets -- -D warnings`, `cargo test
   --workspace --no-fail-fast` green (prior suite unchanged); exit doc; record D0327; `## ACK` /
   `## RESULT`; commit + push `main`.

Executor: **development** session (sequential, `main`); persona per `AGENTS.md`.

## ACK

## RESULT
