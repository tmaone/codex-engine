# Dispatch ledger

Kanban mirror: board **`codex-engine`** (`hermes kanban --board codex-engine list`), default
workdir `/Users/mds/codex-engine`, DB `~/.hermes/kanban/boards/codex-engine/kanban.db`.
Orders are the contract (files in git); kanban is the execution board (state, dependencies,
run logs, notifications). One row per order.

| order | title | milestone | status | commit | kanban |
|---|---|---|---|---|---|
| [ORD-001](ORD-001-T1-workspace.md) | T1 — Cargo workspace + CI | M0 | done | `3957a03` | — (pre-board) |
| [ORD-002](ORD-002-T2-codex-proto.md) | T2 — `codex-proto` (values, cells, paths, facets, errors) | M0 | ready | — | `t_5f576a27` |
| ORD-003 | T3 — `codex-graph` (env/fs/bin resolvers) | M0 | issued, waits on T2 (parallel with T5) | — | `t_263ca722` |
| ORD-004 | T4 — `codex-cli` (`get`/`tree`) | M0 | issued, waits on T3 | — | `t_f12429f7` |
| ORD-005 | T5 — grammar parser + fuzz | M0 | issued, waits on T2 (parallel with T3) | — | `t_e7f3621c` |
| ORD-006 | T6 — benches (macOS + ubuntu VM) | M0 | issued, waits on T4 | — | `t_148d9890` |
| ORD-007 | T7 — fixtures + golden tests | M0 | issued, waits on T4 + T5 | — | `t_89867baa` |
| ORD-008 | D8 — M0 records / exit criteria | M0 | issued, waits on T6 + T7 | — | `t_38a740cc` |
