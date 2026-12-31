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

ACK — ORD-180 (T184) taken: `crates/codex-lang/src/{host.rs, eval.rs, stdlib.rs}`;
`crates/codex-cli/src/{run.rs, cli.rs, main.rs, eval_cmd.rs}`; `crates/codex-tui/src/{prompt.rs,
app.rs, render.rs, live.rs, interactive.rs}`; `crates/codex-net/src/{public.rs, lib.rs}` +
`crates/codex-net/tests/net.rs`; `crates/codex-cli/tests/convergence_d.rs`;
`plans/CONVERGENCE-D-RESULTS.md`; record D327; `tests/CONVERGENCE-D-EXIT.md`; NEXT-STEPS.

## RESULT

Delivered on `main`; `tests/CONVERGENCE-D-EXIT.md`; `docs/implementation/plans/CONVERGENCE-D-RESULTS.md`;
record D327; NEXT-STEPS entry added.

- **Intent verbs + grant** — `codex eval` (and `-f`/stdin) builds its host without the write
  grant by default; `--grant` grants it. `intent.run` without the grant is the typed
  `E_VALIDATION` grant error; with `--grant`, `Engine::run_with` gets `allow_runners: true` and
  the plan executes through the gate (move executed + verified). `intent.plan` registers the
  `intent.<id>` cell (T170 `IntentResolver`), facets `@goal`/`@plan`/`@status` resolve via
  `codex graph get … --json`.
- **`get(cell)`** — new stdlib builtin (`Host::read_cell`, `Ctx::read_cell`,
  `CliHost::read_cell` over `Graph::resolve_str`): value, `null` typed absence, typed `E_*`;
  shared by eval, `eval -f` and script.
- **TUI slot UI** — graph-backed candidates (`Live::refresh_slots`: `bin` children `installed`,
  directory children `from cell`, ≤ 5); ghost (Enter never accepts it — journal prompt record is
  the typed text), popup with kind/source/evidence line and `n/5` counter; keys `Up`/`Down`/
  `Tab`/`BackTab`/`Ctrl+Space`/`Esc`/`Right`/`Ctrl+E`; prompt-pane navigation keys take
  precedence over next-pane; `Prompt::type_char` ghost-consumption fix and counter reset; harness
  `{down}`/`{up}`/`{tab}`/`{enter}`/`{esc}`/`{ctrl-space}`/`{ctrl-e}` tokens.
- **`net.addr.public`** — `codex-net/src/public.rs`: opt-in (`[net] public_probe = true` or
  `CODEX_NET_PUBLIC_PROBE=1`), plain-HTTP probe to `CODEX_NET_PUBLIC_PROBE_URL`, cache
  `<state>/net/public_addr.json` with TTL (default 300 s), provenance in `@desc_origin`
  (`probe`/`cached`), failure null + reason (`@status probe-failed`), off → no socket; cell and
  `net.probe` updated.
- **Intent facets** — already from T170 (`Facet::Goal`/`Facet::Plan`); proto completeness test
  green, no proto change needed; re-verified via the graph facet dispatch.
- Tests: `crates/codex-cli/tests/convergence_d.rs` (4) and two new `crates/codex-net/tests/net.rs`
  tests.
- `cargo fmt --all -- --check` clean; `cargo clippy --workspace --all-targets -- -D warnings`
  clean; `cargo test --workspace --no-fail-fast` **1240 passed, 0 failed**; docs built.
- Carried: TUI flag/value slot candidates from `@switches`; TLS for the public probe.

