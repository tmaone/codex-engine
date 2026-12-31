---
id: "D315"
type: "dec"
title: "T181 (ORD-177) TUI wiring A — live sessions in the catalog merge, journal recording and close footer from the interactive loop, derived session store (droppable, rebuildable) with full-text find, session domain resolver and nine §22.1 section facets, live metric sampling loop, documented harness"
status: "agreed"
defined_in: "21 The workspace; 22 Sessions: the journal; 22.1 identity session.<id>; 22.7 catalog and derived store; 7.4 facets; 7.5 domains"
reason: "ORD-177 (T181) delivered; tests/TUI-WIRING-A-EXIT.md"
refs: ["21.10", "22.1", "22.3", "22.5", "22.7", "7.2", "7.4", "7.5", "21.14"]
---

ORD-177 delivered; `tests/TUI-WIRING-A-EXIT.md`; `docs/implementation/plans/TUI-WIRING-A-RESULTS.md`.

- **Session store.** `codex_journal::store` writes `<session-root>/store/<id>.json` (card +
  record texts + footer flag + bytes) — a derived cache, droppable and rebuildable
  (`store::rebuild`, called by `session reindex` after `catalog::reindex`); `store::find` is
  full text over card fields and record texts (journal fallback when the store is absent).
  No sqlite dependency: JSON documents, protocol 39's derived-store rule.
- **Running sessions listed.** `catalog::list` merges the catalog lines with the card slots of
  sessions not yet in the catalog (a running session has its card from open), so `session list`
  and the sessions view show it while it runs.
- **Session cells.** `codex-graph::SessionResolver` (`session` domain, 9th provided of 17 known)
  resolves `session."<id>"` with `@started`, `@ended`, `@cwd`, `@project`, `@steps`, `@tags`,
  `@topics`, `@outcome`, `@path`, `@size`, `@status`; the nine new names are §22.1 section
  facets in `codex-proto`. The cell path quotes the ULID (the grammar forbids a leading digit).
- **Live loop.** `codex_tui::live::Live` opens a `SessionWriter`; prompt submits are `prompt`
  records, `:commands` are `eval` + `output`/`error`; close writes the footer, the catalog line
  and the store document; `write_from_writer` updates the store per record. Ctrl+C at the prompt
  quits (records the footer); a host pane still receives Ctrl+C (R47).
- **Sampling loop.** `interactive::run_live` attaches cpu, mem and disk io widgets and samples
  each at its own interval inside the 1 s tick; the idle deadline stays 1 s.
- **Live default.** `codex tui` interactive runs `run_live` with the cwd, the session root and
  `Graph::host()`: graph pane body from the graph's `fs` children, bars `dir`/`loc`/`clock`/
  `state`/`fg`/`tree`, views from the live store. `--snapshot` unchanged.
- **Harness.** `codex tui --harness "<script>"` (`keys:<text>; tick:<ms>; cmd:<line>; quit`)
  runs the same state machine headlessly and prints the final frame.
