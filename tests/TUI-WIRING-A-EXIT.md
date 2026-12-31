# TUI wiring A — exit (T181 / ORD-177)

The workspace wired to the graph: live sessions, journal recording, the derived session store,
the metric sampling loop and the wired interactive default.

## What was built

| # | Piece | Where |
|---|---|---|
| 1 | **Derived session store** — `<session-root>/store/<id>.json` (card + record texts + footer flag); `write_session`, `write_from_path`, `write_from_writer`, `rebuild`, `load`, `find` (full text; journal fallback). | `crates/codex-journal/src/store.rs`, `lib.rs` |
| 2 | **Running sessions listed** — `catalog::list` merges catalog lines with the card slots of sessions not yet closed. `SessionWriter::card()` / `records()` accessors. `session find` → store full text; `session reindex` → catalog + store; `close`/`append` update the store. | `crates/codex-journal/src/{catalog.rs, writer.rs}`, `crates/codex-cli/src/session_cmd.rs` |
| 3 | **Session cells** — `SessionResolver` (`session` domain, 9th provided / 17 known) answers `session."<id>"` with `@started`, `@ended`, `@cwd`, `@project`, `@steps`, `@tags`, `@topics`, `@outcome`, `@path`, `@size`, `@status`; nine §22.1 section facets added to the closed vocabulary (proto count test names them in `SECTION_FACETS`). | `crates/codex-graph/src/{session.rs, graph.rs, lib.rs, Cargo.toml}`, `crates/codex-proto/src/facet.rs` |
| 4 | **Live loop** — `Live::start` opens a `SessionWriter`; `submit` → `prompt` record; `command` → `eval` + `output`/`error`; store updated per record; `close` → footer + catalog line + store document. `interactive::run_live` runs the terminal loop with `Live`; Ctrl+C at the prompt quits cleanly (a host pane still gets Ctrl+C). | `crates/codex-tui/src/{live.rs, interactive.rs, app.rs, lib.rs}` |
| 5 | **Sampling loop** — three metric widgets (cpu, mem, disk io) attached in `wire`, sampled in `tick` at their own intervals (1 s / 1 s / 5 s); idle deadline stays 1 s. | `crates/codex-tui/src/live.rs` |
| 6 | **Wired interactive default** — `codex tui` runs `run_live` with cwd, session root and `Graph::host()`: graph pane body from the graph's `fs` children, bars `dir`/`loc`/`clock`/`state`/`fg`/`tree`, views from the live store. `--snapshot` unchanged. Documented harness `codex tui --harness "<script>"` (`keys:`, `tick:`, `cmd:`, `quit`). | `crates/codex-cli/src/{tui_cmd.rs, cli.rs, main.rs, eval_cmd.rs}` |
| 7 | **Docs** — `plans/TUI-WIRING-A-RESULTS.md`, record D315, this doc, NEXT-STEPS, order ACK/RESULT. | `docs/implementation/…` |

## Acceptance

| # | Acceptance | Verdict | Evidence |
|---|---|---|---|
| 1 | A TUI test session (pty or the documented harness) writes journal records; `session list` shows it while running; after exit the footer is present; SIGKILL leaves a readable prefix | **PASS** | `tui_wiring_a.rs::pty_tui_session_is_listed_while_running_and_sigkill_leaves_a_readable_prefix`: a real `codex tui` in a PTY writes its journal at open (`session list` shows it `open` with its id while it runs); typing `pty step one` + Enter lands a `prompt` record; Ctrl+C exits 0 and `session check` reads `footer present` / `closed`, `session show --json` carries the record. A second session killed mid-run (`kill -9`) is `incomplete` with `footer absent` and a contiguous record prefix (`seq` 1..n) that keeps `before the kill`. `tui_wiring_a.rs::harness_session_records_journal_footer_views_and_store` also drives the documented harness and checks the footer. |
| 2 | The session store answers `codex graph get session.<id>…` (or the documented cell path) and `codex j session find "<term>"`; `session reindex` rebuilds an equal store from the journals | **PASS** | `harness_session_records_journal_footer_views_and_store`: `codex graph get session."<id>"@started,@steps,@path,@outcome,@cwd --json` carries the facets (`steps ≥ 4`, `outcome ok`, path ends `.session`, cwd ends `/work`); `codex j find zzqqxx` finds the session through the error record's text (not in the card); a missing term prints `no session matches`; dropping `sessions/store` and running `session reindex` prints `catalog rebuilt: 1 sessions · store rebuilt: 1 documents` and the store snapshot is byte-equal to before. `codex-tui/tests/tui_wiring.rs::harness_records_prompt_and_command_steps_into_the_journal_and_the_store` checks the records (`prompt`, `eval`, `output`), the live store document and the catalog on close. |
| 3 | The three metric widgets sample live in the TUI loop (values change without input); idle wake count ≤ 1/s unchanged | **PASS** | `codex-tui/tests/tui_wiring.rs::live_metrics_sample_at_their_cadences_without_input_and_idle_wakes_stay_one_per_second`: cpu, mem and disk io widgets attached; a tick samples cpu/mem/disk at t0, cpu/mem again at +1 s (disk not: 5 s interval), disk again at +5 s; the cpu ring value changes between ticks with no input; after one paint `next_deadline` is `1 s` and `next_wait ≤ 1 s`. |
| 4 | `codex tui` starts with the live loaders (no fixture flag needed); the M5.5/M5.7 tests pass (or are updated with the reason recorded) | **PASS** | the interactive branch of `tui_cmd::run` calls `interactive::run_live` with `live_bindings()` (cwd, session root, `Graph::host()`); `m55_tui.rs`, `m55b.rs`, `m57_session.rs`, `codex-tui/tests/{workspace.rs, m55b.rs, m57.rs, m59.rs, pty.rs}` pass unchanged; snapshot mode still sets its deterministic `dir`/`clock`/`state`. |
| 5 | Interactive default: the graph pane shows real cells (non-empty body), the bars show live `dir`/`clock`/`state` values (no placeholders, no dashes), the prompt takes input; snapshot mode keeps its deterministic values | **PASS** | `tui_wiring_a.rs::interactive_default_wires_the_graph_pane_bar_values_and_prompt_input`: the harness screen shows the `graph` and `prompt` panes, the real cell `note.txt` in the graph pane, the echoed `› hello` line, the live `state` (`idle`), a live clock (no `--:--`); `tui --snapshot 90x24` still renders `/Users/mds/codex-engine`, `--:--` and `● idle`. `harness_session…` also asserts the live `dir`/`tree` segments (`work`, `entries`). |
| 6 | `cargo fmt --check`, `clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace --no-fail-fast` green; exit doc; record D0315; `## ACK` / `## RESULT`; commit + push `main` | **PASS** | `cargo fmt --all -- --check` clean; `cargo clippy --workspace --all-targets -- -D warnings` clean; `cargo test --workspace --no-fail-fast` **1226 passed, 0 failed** (prior 1221 + 2 `codex-tui/tests/tui_wiring.rs` + 3 `codex-cli/tests/tui_wiring_a.rs`); this doc; D315; `## RESULT`; commit on `main` (push left to the researcher). |

## Notes

- No sqlite dependency: the store is a derived JSON cache (protocol 39 — droppable, rebuildable
  from the journals); `session reindex` rebuilds catalog + store.
- Cells: `session."<id>"` (quoted — the ULID begins with a digit); `session` is the container.
- `codex j <verb>` is the `session` surface (`codex j find`, `codex j list`, `codex j session
  find` as the order spells it resolves the same way through the surface prefix).
- `codex tui --harness "<script>"` is the documented headless driver:
  `keys:<text>` (with `\n`, `\t`, `\e`, `\b`), `tick:<ms>`, `cmd:<line>`, `quit`.
- Still carried: lazygit handover, real-terminal NFR measurements (M5.5), env card probing (C).
