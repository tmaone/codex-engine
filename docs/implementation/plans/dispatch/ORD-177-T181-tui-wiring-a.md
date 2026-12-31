# ORD-177 — T181: The workspace wired to the graph (TUI wiring A) — live sessions, recording, the session store

status: queued · milestone: TUI wiring (carried from M5.5/M5.7) · refs: `M5.5-RESULTS.md` carried ("graph-backed loaders for live sessions; live lazygit run; NFR measurements on a real terminal session"); `M5.7-RESULTS.md` carried ("live TUI recording into the journal; sqlite/derived session store (`session.<id>` cells, rg full text); interactive sampling loop"); §21 (the workspace), §22 (the journal); deliverable `tests/TUI-WIRING-A-EXIT.md`

CLI paths: from ORD-171 the CLI is domains + surfaces — use the new paths in all new code,
help text and tests (`codex graph …`, `codex act …`, `codex machine <packages|tools|devenv|containers|providers> …`,
`codex config …`, `codex net …`, `codex daemon …`, `codex trust …`; surfaces `i/e/s/j/m`). Old
spellings survive only as hidden compatibility aliases and must not appear in new text.

## Goal
The workspace stops running on canned data:

1. **Graph-backed session loaders**: the TUI's sessions view/`session list` read live sessions
   from the store (below) and the journal on disk; a running TUI session appears in the list
   while it runs.
2. **Live recording into the journal**: the TUI loop writes journal records (steps, the 8 KiB
   card, footer on exit) through `codex-journal` as the user works — not only in the fixture
   path; a SIGKILL still leaves the readable prefix.
3. **The session store**: a sqlite (or derived) store under the state dir — `session.<id>` cells
   readable through the graph (a `session` resolver or the `ctx`/`session` domain as the spec
   says) with the session's records; `codex j session find "<q>"` searches it (full text);
   `session reindex` rebuilds it from the journals (droppable + rebuildable, protocol 39).
4. **The interactive sampling loop** in the running terminal app: the three metric widgets
   sample live at their cadences (cpu/mem 1 Hz, disk io 5 s) inside the TUI loop; idle loop
   still ≤ 1 wake/s (the M5.5 acceptance holds).
5. `codex tui` / `i` opens the workspace with these loaders; no new top-level verbs.
6. **The interactive default is no longer empty** (finding, 2026-12-31): `tui_cmd.rs` today builds
   `App::new()` and runs it with nothing wired — the default two-pane workspace (native `graph`
   pane + prompt pane) has an empty pane body and the bar segments (`state`, `fg`, `loc`, `dir`,
   `clock`, …) are unfilled; only the `--snapshot` path fakes `dir`/`clock`/`state`. Wire the
   interactive path: the graph pane body is drawn from the graph (the current location's cells),
   the bars compute their segments live (`dir` from cwd, `clock`, `state` from the prompt/job
   table), the prompt accepts input, and the views (`:view sessions|jobs|metrics|planes`) open
   with the live store.

## Scope (allowed paths)
`crates/codex-tui/**`, `crates/codex-journal/**`, `crates/codex-graph/**` (the session
resolver/cells), `crates/codex-cli/src/` (`tui_cmd.rs`, `session_cmd.rs`) + tests
`crates/codex-cli/tests/*` (new `tui_wiring_a.rs`), `docs/implementation/plans/TUI-WIRING-A-RESULTS.md`
(short), new record D0315, `tests/TUI-WIRING-A-EXIT.md`, this order, `plans/NEXT-STEPS.md`. No
`unsafe`; no `unwrap`/`expect` in library code; temp HOME/state dirs; sqlite dependency justified
(protocol 39: derived, droppable).

## Acceptance
1. A TUI test session (pty or the documented harness) writes journal records; `session list`
   shows it while running; after exit the footer is present; SIGKILL leaves a readable prefix.
2. The session store answers `codex graph get session.<id>…` (or the documented cell path) and
   `codex j session find "<term>"`; `session reindex` rebuilds an equal store from the journals.
3. The three metric widgets sample live in the TUI loop (values change without input); idle
   wake count ≤ 1/s unchanged.
4. `codex tui` starts with the live loaders (no fixture flag needed); the M5.5/M5.7 tests pass
   (or are updated with the reason recorded).
5. Interactive default: the graph pane shows real cells (non-empty body), the bars show live
   `dir`/`clock`/`state` values (no placeholders, no dashes), the prompt takes input; snapshot
   mode keeps its deterministic values.
6. `cargo fmt --check`, `clippy --workspace --all-targets -- -D warnings`, `cargo test
   --workspace --no-fail-fast` green; exit doc; record D0315; `## ACK` / `## RESULT`; commit +
   push `main`.

Executor: **development** session (sequential, `main`); persona per `AGENTS.md`.

## ACK

ACK — ORD-177 (T181) taken: `crates/codex-journal/src/store.rs` (derived store, full-text find,
rebuild) + `catalog.rs` open-session merge + `writer.rs` accessors; `crates/codex-graph/src/session.rs`
(`session."<id>"` cells) + domains + `codex-proto` §22.1 section facets; `crates/codex-tui/src/live.rs`
(live wiring, harness) + `interactive.rs` `run_live` + `app.rs` (`command_events`, Ctrl+C);
`crates/codex-cli/src/{tui_cmd.rs, session_cmd.rs, cli.rs, main.rs, eval_cmd.rs}`; tests
`crates/codex-tui/tests/tui_wiring.rs` and `crates/codex-cli/tests/tui_wiring_a.rs`;
`plans/TUI-WIRING-A-RESULTS.md`; record D315; `tests/TUI-WIRING-A-EXIT.md`; NEXT-STEPS.

## RESULT

Delivered on `main`; `tests/TUI-WIRING-A-EXIT.md`; `docs/implementation/plans/TUI-WIRING-A-RESULTS.md`;
record D315; NEXT-STEPS entry added.

- **Session store** — `codex_journal::store`: `<session-root>/store/<id>.json` (card + record
  texts + footer flag), `rebuild` (catalog + store via `session reindex`), `find` (full text over
  card fields and record texts; journal fallback), `write_from_writer` per record. `catalog::list`
  merges the card slots of sessions not yet closed — a running session is listed while it runs.
  `session find` reads the store; `close`/`append` update it.
- **Session cells** — `SessionResolver` (`session` domain, 9th provided of 17 known) answers
  `session."<id>"` with `@started`, `@ended`, `@cwd`, `@project`, `@steps`, `@tags`, `@topics`,
  `@outcome`, `@path`, `@size`, `@status`; nine §22.1 section facets added to `codex-proto`'s
  closed vocabulary (`SECTION_FACETS` in the proto test). `codex j session <verb>` resolves like
  `codex j <verb>`.
- **Live loop** — `codex_tui::live::Live` opens a `SessionWriter`; prompt submits are `prompt`
  records, `:commands` are `eval` + `output`/`error`; close writes the card, the footer, the
  catalog line and the store document; Ctrl+C at the prompt quits cleanly (a host pane still gets
  Ctrl+C). `interactive::run_live` runs the terminal loop with `Live`.
- **Sampling loop** — cpu, mem and disk io widgets attached in `wire`, sampled in `tick` at their
  own intervals (1 s / 1 s / 5 s); idle deadline stays 1 s.
- **Wired default** — `codex tui` interactive runs `run_live` with cwd, session root and
  `Graph::host()`: graph pane body from the graph's `fs` children (plus echo lines and the
  session id), bars `dir`/`loc`/`clock`/`state`/`fg`/`tree`, views from the live store;
  `--snapshot` keeps its deterministic values. Documented harness `codex tui --harness "<script>"`
  (`keys:<text>; tick:<ms>; cmd:<line>; quit`).
- Tests: `crates/codex-cli/tests/tui_wiring_a.rs` (3: harness journal/store/cells/reindex/views;
  PTY session listed while running, footer on Ctrl+C exit, SIGKILL readable prefix; interactive
  default wiring vs deterministic snapshot) and `crates/codex-tui/tests/tui_wiring.rs` (2: live
  metric cadences + idle 1 s wake; harness records prompt/eval/output into journal and store).
- `cargo fmt --all -- --check` clean; `cargo clippy --workspace --all-targets -- -D warnings`
  clean; `cargo test --workspace --no-fail-fast` **1226 passed, 0 failed**; docs built.
- Carried: lazygit handover, real-terminal NFR measurements.

