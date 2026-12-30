# ORD-140 — T140: client resume across a restart (the journal cursor) and the motion tokens with the reduced mode

status: queued for the development session · milestone: M7.0 · refs: M7.0-DoR D6/D7; spec §18.5
("Clients ride the restart out on their retry loop (≤ 30 s) with the `session.resume(id, since)`
cursor"; "Client state is never in the daemon's memory … the session's `since` cursor live in the
client and in the journal (§22); on reconnect the client sends `session.resume(id, since=last_seq)`
and the daemon replays the gap"), §22 (journal: steps with seq), §21.19 (motion: durations,
`motion = minimal` keeps only spinners, reduced stops animation), §21.7.2 (rates: percent 4 Hz,
spinner 10 Hz, wait 1 Hz); Annex D M7.0 exit: "a session survives the restart"; ORD-138
(daemon, segment), ORD-139 (handoff, journals)

## Goal
A **session** is a journaled stream with a monotonic `seq`; a client holds `since` and after a
daemon restart asks `session.resume(id, since)` — the gap replays with no line lost and no
duplicate, and the seq continues. And the **motion tokens** are a named token set (durations,
cadence, easing) that the segment renderer uses, with `motion = reduced` producing no animation
(snapshot).

## Scope (allowed paths)
`crates/codex-cli/src/{daemon_cmd.rs, segment.rs, cli.rs, main.rs}`, `crates/codex-proto/**` if
the motion tokens live there (record), `crates/codex-cli/tests/{resume_cli.rs, segment.rs}`,
this order file, one line in `plans/NEXT-STEPS.md`, `README.md` (short). No `unsafe`; no
`unwrap`/`expect` in library code; no network.

## What to build

- **The session stream** (scaffolding consistent with T139's journal — the M6 session/journal
  replaces the storage, not the protocol): `<state>/journal/session-<id>.jsonl` (0600, append,
  fsync per record) with records `{seq (1..), ts, kind, text?…}`; `seq` monotonic per session
  across restarts (the new generation reads the last seq from the file).
  Socket ops:
  - `{"op":"session.open","id":?}` → `{"ok":true,"id":"sess-<pid>-<n>","seq":N}` (existing id
    reopens at its last seq);
  - `{"op":"session.append","id":…,"kind":"step|output|note","text":…}` → `{"ok":true,"seq":N+1}`
    (a primary step) — the session line is the durability unit;
  - `{"op":"session.resume","id":…,"since":S}` → `{"ok":true,"id":…,"since":S,"seq":N,
    "records":[{seq> S}…],"gap":N-S}` — the replay of the gap; a client that missed nothing gets
    `records: []`; a `since` beyond the last seq → `E_VALIDATION` (record);
  - `{"op":"session.list"}` → `[{id, seq, last_ts}]`.
  A session open before the restart is resumable after it (the new daemon reads the journal
  file); the client's retry loop (ping/status → reconnect) is the client's business — this task
  gives the protocol and a CLI that plays the client.
- **CLI client surface**: `codex daemon sessions [--json]` (list);
  `codex daemon journal <session> [--since N] [--follow?] [--json]` — reads the journal file(s)
  directly (works with the daemon down) and prints the records after `since`; a `--resume` test
  mode is not needed — the test uses a small scripted client over the socket (in-process
  `UnixStream`, like T138/T139 tests).
- **Motion tokens** (`codex-proto` or a `motion.rs` module in the CLI — record): a closed token
  table, plain names: `motion.instant 0 ms`, `motion.fast 120 ms`, `motion.base 200 ms`,
  `motion.slow 320 ms`; cadence tokens `rate.progress = 250 ms (4 Hz)`, `rate.spinner = 100 ms
  (10 Hz)`, `rate.wait = 1000 ms (1 Hz)`; easing names (e.g. `linear`, `ease-out`) — the table is
  data with a `motion` mode (`full | minimal | reduced`): `full` uses all; `minimal` keeps only
  spinners (§21.19); `reduced` → **no animation** (`active = false`, durations 0). The segment
  renderer (T138) consumes the tokens: `motion_active` and the spinner cadence come from the
  token table; the reduced snapshot is stable (no animation fields flip) — record.
- **Tests** (`resume_cli.rs`, `segment.rs`): open → append 3 → status seq 3; upgrade/restart the
  daemon (use the T139 path or a SIGTERM + respawn; record) → resume(since 3) returns `records: []`
  and seq 3; append 2 more → seq 5; a *fresh* client with since 1 gets records 2..5 (no loss, no
  duplicates, seq continuous across the restart); the journal file on disk has 5 records with seq
  1..5; `codex daemon journal <id> --since 2` prints 3..5 with the daemon stopped; `session.list`
  shape; `since` beyond last → `E_VALIDATION`; reopened id continues the seq; token table
  snapshots (full/minimal/reduced) and the segment rendering with the reduced mode (the T139
  snapshot still passes; the new snapshot added).

## Acceptance
`cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`
green (787 prior tests unchanged); no `unsafe`; no literal secret-shaped strings; `## ACK` /
`## RESULT` (session record shape, seq rule across restarts, motion token table location and
values, reconnect path); commit + push `main`.

Executor: the **development** session (sequential, `main`); persona per `AGENTS.md`.
Env: host macOS arm64, cargo 1.101; repo `main` at `3e88116` (T139) — 787 tests green;
daemon run/lock/daemon.json/socket; work jobs/journal; upgrade handoff with rollback; segment
renderer with motion modes; CI runs ubuntu + macOS + docs.

## ACK
