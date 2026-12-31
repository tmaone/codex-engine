# TUI wiring A — results (T181 / ORD-177)

Short record; the acceptance table with evidence is `tests/TUI-WIRING-A-EXIT.md`.

**What landed.** The workspace stops running on canned data:

1. **Graph-backed session loaders** — `codex_journal::catalog::list` now merges the catalog lines
   with the card slots of sessions not yet closed, so a running `codex tui` session (card written
   at open) appears in `session list` and the TUI's sessions view while it runs. `session list` /
   the sessions view read the live store; `session find` is full text over the derived store.
2. **Live recording into the journal** — `codex_tui::live::Live` opens a `SessionWriter` for the
   interactive workspace; every submitted prompt line is a `prompt` record, every `:command` an
   `eval` + `output` (or `error`) record, the card slot is rewritten per record; on quit (Ctrl+C
   at the prompt or Ctrl+Shift+Q) the card is closed with the footer, the catalog line and the
   store document. A SIGKILL leaves the card + contiguous record prefix (no footer).
3. **The session store** — `codex_journal::store`: a derived, droppable cache of
   `<session-root>/store/<id>.json` (card + record texts + footer flag); `rebuild` rewrites it
   from the journals and removes stale documents (`session reindex` rebuilds catalog + store);
   `find` searches card fields and record texts (falls back to journals when the store is
   absent). Sessions are cells: a `session` domain resolver in `codex-graph` (17th known,
   9th provided domain) answers `session."<id>"` with `@started`, `@ended`, `@cwd`, `@project`,
   `@steps`, `@tags`, `@topics`, `@outcome`, `@path`, `@size`, `@status`; those nine facets were
   added to the `codex-proto` closed vocabulary as §22.1 section facets.
4. **The interactive sampling loop** — `interactive::run_live` wires `Live` into the terminal
   loop: the three metric widgets (cpu, mem, disk io) are attached and sampled inside the loop
   at their cadences (cpu/mem 1 s, disk io 5 s, each widget's own interval); the idle deadline
   stays 1 s (one wake per second).
5. **`codex tui` opens the live workspace** — the interactive default calls
   `interactive::run_live` with `Live::start(cwd, Some(session_root()), Some(Graph::host()))`.
   The graph pane body is drawn from the graph's children of the current location (plus the
   prompt echo and the session id), the bars carry live `dir`/`loc`/`clock`/`state`/`fg`/`tree`
   values, the prompt takes input, and `:view sessions|jobs|metrics|planes` open with the live
   store. `--snapshot` keeps its deterministic placeholder values.
6. **The documented harness** — `codex tui --harness "<script>"` (`keys:<text>; tick:<ms>;
   cmd:<line>; quit`) drives the same `handle_key`/`tick`/`submit` paths headlessly, journals,
   and prints the final frame (size from `--snapshot WxH`, default 90×24).

**Files.** `crates/codex-journal/src/store.rs` (new), `catalog.rs` (open-session merge),
`writer.rs` (`card()`, `records()`), `lib.rs`; `crates/codex-proto/src/facet.rs` (nine §22.1
section facets); `crates/codex-graph/src/session.rs` (new `SessionResolver`), `lib.rs`,
`graph.rs` (KNOWN/PROVIDED domains, mount), `Cargo.toml` (codex-journal dep);
`crates/codex-tui/src/live.rs` (new), `interactive.rs` (`run_live`, `run_inner`),
`app.rs` (`command_events`, Ctrl+C at prompt quits), `lib.rs`;
`crates/codex-cli/src/{tui_cmd.rs, session_cmd.rs, cli.rs, main.rs, eval_cmd.rs}`;
tests `crates/codex-tui/tests/tui_wiring.rs` (2) and `crates/codex-cli/tests/tui_wiring_a.rs` (3).

**Carried / notes.** No sqlite dependency was added: the store is a derived JSON cache (protocol
39 — droppable, rebuildable) rather than a sqlite file. The graph pane lists the cwd's `fs`
children plus the echo lines; lazygit handover and real-terminal NFR measurements remain
carried from M5.5. The clock segment is UTC `HH:MM` (from `codex_journal::time`). A session cell
is addressed as `session."<id>"` (the ULID starts with a digit, so the path grammar needs the
quoted form; `session` alone lists the children).

**Sign-off (2026-12-31).** Verified by the researcher: fmt clean, clippy `-D warnings` clean,
`cargo test --workspace --no-fail-fast` **1226 passed / 0 failed** (1221 + 5 net), exit doc rows
1–7 PASS (incl. row 5: the interactive default now shows real graph-pane cells and live
`dir`/`loc`/`clock`/`state` bars). Commit `2595026`. Closed; next is ORD-178 (TUI wiring B).
