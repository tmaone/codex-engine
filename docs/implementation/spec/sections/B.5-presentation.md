### Presentation

| ID | The specification commits to | Status |
|---|---|---|
| R17 [P1] | Completion and ghost hints over live cell paths and facet names; one view of system and package definitions | binding T5 |
| R19 [P0] | The agent surface covers resolve, children, recall, mutate, exec (§17.2) with structured output | binding T5 |
| R21 [P1] | Per-agent identity, grants and audit; one shared graph | binding T5 + spec |
| R23 [P2] | Jobs are nodes: cron schedule in six fields, `@last_run`, `@next_run`, `@status`, `@last_result`; body is a verb sequence | binding T6 (crate: V24) |
| R24 [P1] | TUI: viewport, inspector following the typed path, jobs/IO pane, status bar (host, shell, path, command, job, IO dispatch count, load) | binding T6 |
| R26 [P1] | Modern utilities are routable, not replaced: standard verbs map to `eza`/`bat`/`fd`/`rg`/`dust`/`duf`/`zoxide`/`atuin` when present, via a persistent provider table; `bin.sys.*` remains the raw binary | binding T6 |
