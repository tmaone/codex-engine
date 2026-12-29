# Dispatch ledger

Kanban ledger: board **`codex-engine`** (`hermes kanban --board codex-engine list`), default
workdir `/Users/mds/codex-engine`. Orders are the contract (files in git); the board is the state
ledger only (no worker assignments — the development session executes). One row per order.

| order | title | milestone | status | commit | kanban |
|---|---|---|---|---|---|
| [ORD-001](ORD-001-T1-workspace.md) | T1 — Cargo workspace + CI | M0 | done | `3957a03` | — (pre-board) |
| [ORD-002](ORD-002-T2-codex-proto.md) | T2 — `codex-proto` (values, cells, paths, facets, errors) | M0 | **done — verified, merged** (worker run; transcript `transcripts/T2-worker.md`) | `fb4be34` code · `a6edc8e` merge | `t_5f576a27` ✓ |
| [ORD-003](ORD-003-T3-codex-graph.md) | T3 — `codex-graph` (env/fs/bin resolvers, mounts, epochs) | M0 | **done — verified** (development) | `fa8f6bf` code · `947ab8a` docs | `t_263ca722` ✓ |
| [ORD-004](ORD-004-T4-codex-cli.md) | T4 — `codex-cli` (`get`/`tree`) | M0 | **done — verified** (development) | `a7318f2` code · `cd82af2` docs | `t_f12429f7` ✓ |
| [ORD-005](ORD-005-T5-parser-fuzz.md) | T5 — grammar parser + fuzz | M0 | **done — verified** (development) | `67562ef` code · `2e636f7` docs | `t_e7f3621c` ✓ |
| [ORD-006](ORD-006-T6-benches.md) | T6 — benches (macOS + ubuntu VM) | M0 | **done — verified** (development) | `b2b36fe` code · `cabbfd0` benches | `t_148d9890` ✓ |
| [ORD-007](ORD-007-T7-fixtures-tests.md) | T7 — fixtures + golden tests | M0 | **done — verified** (development) | `5901284` code · `7f2881f` docs | `t_89867baa` ✓ |
| [ORD-008](ORD-008-D8-records.md) | D8 — M0 records / exit criteria | M0 | **done — verified & signed off** (development + researcher fold) | `5aaba38` | `t_38a740cc` ✓ |
