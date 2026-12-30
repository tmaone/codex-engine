# ORD-138 — T138: `codex daemon run` — supervision, the daemon state file, the socket status endpoint, `service status` fields, and the daemon-segment renderer

status: queued for the development session · milestone: M7.0 · refs: M7.0-DoR D4; spec §18.4 (the
daemon is the stable side), §18.6 (`service status`: unit state, pid, uptime, version, socket
path, worker count, queue depth, last restart; `--json` the same object an agent reads), §21.7.2
(the daemon segment, top bar centre: the seven-state priority table, glyphs, rules — our work
only, others as `busy (shared queue)`, widths <100 / <70, rates), §21.19 (motion: `motion =
minimal` keeps only spinners; reduced stops animation), §18.3 (socket path rule, sun_path);
ORD-137 (service verbs, unit templates, `CODEX_STATE_DIR`/`CODEX_SOCKET` in the units)

## Goal
`codex daemon run` is a supervised foreground loop: it takes a single-instance lock, writes
`state/daemon.json`, listens on the Unix socket with a minimal `{"op":"status"}` endpoint,
handles SIGTERM/SIGINT (exit 0 — parks under `KeepAlive.SuccessfulExit=false`) and SIGHUP
(reload, recorded), logs to `state/logs/daemon.log`. `codex service status [--json]` reports the
§18.6 fields, merging the manager state (T137) with the daemon's own. The **daemon segment** exists
as a pure, tested renderer (the TUI is later): `codex daemon segment [--json]` renders the
§21.7.2 state for this client, snapshot-tested across all seven priorities, the width collapses
and reduced motion.

## Scope (allowed paths)
`crates/codex-cli/src/{daemon_cmd.rs (new), service_cmd.rs, cli.rs, main.rs}`, a
`crates/codex-cli/src/segment.rs` (or a lib module in `codex-proto`/`codex-cli` — record),
`crates/codex-cli/tests/{daemon_cli.rs, segment.rs}` (new), `Cargo.toml`/`Cargo.lock` for
`signal-hook` (or the chosen safe signal crate), this order file, one line in
`plans/NEXT-STEPS.md`, `README.md` (daemon section, short). No `unsafe`; no `unwrap`/`expect` in
library code; no network.

## What to build

- **`codex daemon run [--socket <path>] [--state-dir <path>]`**:
  - paths: state dir via the existing `codex-write` state resolution (`CODEX_STATE_DIR` /
    XDG / platform default; the T137 template exports it), socket from `CODEX_SOCKET` else the
    §18.3 rule (`$XDG_RUNTIME_DIR/codex/daemon.sock` Linux; macOS under the user's Library path,
    never `$TMPDIR`, under the `sun_path` limit — record the resolved default); create the
    runtime dir 0700; remove a stale socket only when no live daemon answers a ping (record).
  - **single instance**: lock file `<state>/daemon.lock` (0600) — a second `daemon run` exits
    non-zero with a message naming the running pid (record the code/message; e.g. `E_CONFLICT`
    with the pid and the lock path); lock released on exit.
  - **state file `<state>/daemon.json`** (0600, atomic): `{pid, version, started_at, uptime_s?
    (derived), state_dir, socket, epoch, workers: 0, queue_depth: 0, last_restart,
    mode: "foreground"}`; rewritten on start, on reload, and on shutdown (record removal or
    `running: false`).
  - **signals** (safe crate, e.g. `signal-hook`): SIGTERM/SIGINT → graceful: close listener, drop
    the state file (or mark stopped), log, exit **0** (parks by design); SIGHUP → re-read
    `config.toml` + settings, bump a recorded `reloads` counter, log (record what is reloaded).
  - **socket endpoint** (minimal, line-delimited JSON, one request per line): `{"op":"ping"}`
    → `{"ok":true,"pid":N}`; `{"op":"status"}` → the daemon.json object + `uptime_s` computed;
    anything else → `{"ok":false,"error":"E_NOT_FOUND"}`-style (record the shape); accept
    connections with a short timeout; a malformed line never crashes the loop.
  - **log** `<state>/logs/daemon.log` (0600, append): start, reload, signal, shutdown lines with
    timestamps; log rotation is not in this task (record).
  - **idle**: the loop does not busy-spin (blocking accept with a poll/select timeout or a
    250 ms sleep); no redraw when idle (the segment is rendered on demand).
- **`codex service status [--json]`** (§18.6): the T137 manager fields **plus** the daemon's:
  `pid`, `uptime_s`, `version`, `socket`, `workers`, `queue_depth`, `last_restart`, `reloads`,
  `segment` (the rendered text). Sources: manager probe (T137 seam), `daemon.json`, a live socket
  `status` when reachable (`live = true|false`); missing pieces are `null` — never a failure to
  print without a daemon. `--json` is the same object an agent reads.
- **The daemon-segment renderer** (pure function, no TUI dependency): input a typed `SegmentInput`
  for **this client** (`own`: awaiting_confirm | foreground{label, channel, pct, elapsed} |
  background{label, pct, jobs} | acquiring{label, step, total} | queued{position, eta_s,
  others_only} | serving_others | idle; `cols` width; `motion`: full|minimal|reduced) → output
  `{priority 1..7, glyph, text, motion_active}` per §21.7.2:
  - priority ladder 1 awaiting confirm `◇` / 2 our foreground `◆ build ▸ ch 3 · 38% · 12s` /
    3 our background `◐ index 42% · 2 jobs` / 4 acquiring `↓ install mlr 2/3` / 5 queued behind
    others `⧗ queued 2 · ~6s` / 6 serving other clients `◦ busy (shared queue)` (no counts for
    others — NFR15) / 7 idle `●`;
  - width: `< 100` cols → glyph + percentage (or glyph only where no percentage); `< 70` →
    dropped (`text = ""`, glyph only for the bottom-bar rule — record the exact rule);
  - motion: `full` progress/spinner per the table; `minimal` keeps only spinners; `reduced` →
    no animation (`motion_active = false`, static glyph) — the snapshot test asserts the reduced
    output;
  - **our work only**: the input carries the calling client's ownership; other clients' load
    never shows counts.
- **`codex daemon segment [--json] [--cols N] [--motion …]`**: reads the daemon state (or takes an
  explicit `--state <json>` for tests) and prints the rendered text for the calling client.
- **Tests** (temp HOME/state/socket; no real manager, no live launchd): spawn `codex daemon run`;
  wait for `daemon.json`; ping + status over the Unix socket; `codex service status --json` shows
  `running:true` fields; a second `daemon run` exits non-zero naming the pid while the first is
  alive; SIGTERM → exit 0, state marked stopped/removed, socket cleaned; SIGHUP bumps `reloads`;
  malformed request line → error reply, loop alive; daemon segment snapshots: all seven
  priorities with the exact glyphs/texts above; width 100/99/70/69 cases; motion full/minimal/
  reduced snapshots; "others show no counts" case (queued others_only vs our queue).

## Acceptance
`cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`
green (769 prior tests unchanged); no `unsafe`; no literal secret-shaped strings; `## ACK` /
`## RESULT` (socket path default, lock/exit codes, state-file shape, signal behaviour, segment
width rule, signal crate chosen); commit + push `main`.

Executor: the **development** session (sequential, `main`); persona per `AGENTS.md`.
Env: host macOS arm64, cargo 1.101; repo `main` at `5da8486` (T137) — 769 tests green;
`codex service` verbs/templates exist; no `daemon` subcommand yet; CI runs ubuntu + macOS + docs.

## ACK
