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

Mode: **Principal Rust Architect / Principal AI Developer** (per `AGENTS.md`).

- (a) Goal as understood: implement `codex daemon run` (state dir/socket resolution, single-instance
  lock, atomic `daemon.json`, line-delimited Unix socket `ping`/`status`, safe signal handling with
  SIGTERM/SIGINT exit 0 and SIGHUP reload, append log, idle loop), merge daemon fields into
  `codex service status --json`, and add the pure §21.7.2 daemon-segment renderer with
  `codex daemon segment`; all tested without a real manager.
- (b) Out of scope: T139 upgrade handoff, T140 client resume/motion token plumbing, TUI drawing,
  live launchd/systemd integration in CI, and paths outside the order's allowed list.

## RESULT

**Implemented (T138, M7.0).**

- **Signal crate chosen:** `signal-hook = "0.3"` (added to `crates/codex-cli/Cargo.toml`; lockfile
  updated). `signal_hook::iterator::Signals` registers `SIGTERM`, `SIGINT`, `SIGHUP`; a background
  thread forwards signal numbers over `mpsc`, and the loop drains with `recv_timeout(50 ms)`.
- **Default socket path (recorded):** `CODEX_SOCKET` if set, else the §18.3 rule:
  - Linux: `$XDG_RUNTIME_DIR/codex/daemon.sock` when set and within 107 usable bytes; fallback
    `<state>/run/daemon.sock`; then `/tmp/codex-<uid>/daemon.sock` only over the limit.
  - macOS: `~/Library/Runtime/codex/daemon.sock` (never `$TMPDIR`), fallback
    `/tmp/codex-<uid>/daemon.sock` only over 103 bytes.
  - An explicit `--socket` is validated against the `sun_path` limit (103 bytes macOS / 107 bytes
    Linux usable, i.e. 104/108 including the NUL) and rejected with `E_UNSAFE_PATH` when too long.
  - Runtime parent created 0700; socket bound 0600. A stale socket is removed **only** after a
    short-timeout `{"op":"ping"}` gets no live answer; a live ping is `E_CONFLICT` naming the pid
    and socket path. A symlink/directory at the socket path is refused `E_UNSAFE_PATH`.
- **Single-instance lock:** `<state>/daemon.lock` (0600, plain `<pid>\n`, atomic `create_new`).
  A second `daemon run` while that pid is alive exits 1 with
  `E_CONFLICT: daemon already running (pid <pid>, lock <state>/daemon.lock)`; a dead-pid lock is
  stale and replaced. A guard `Drop` removes the lock on every exit path; liveness uses
  `/bin/kill -0`/`/usr/bin/kill -0` (no unsafe).
- **State file:** `<state>/daemon.json` (0600, atomic temp file + sync + rename) with
  `{pid, version, started_at (RFC3339 UTC), uptime_s (derived at write/socket status), state_dir,
  socket, epoch (state epoch, 0 when absent), workers: 0, queue_depth: 0, last_restart: null,
  mode: "foreground", running, reloads}`. Written on start, on every SIGHUP reload, and on
  shutdown. Shutdown keeps the file with `running: false` (not removed); the socket and lock are
  removed. Extras `running`/`reloads` are on the state document for T138 status consumers.
- **Signals:** SIGTERM/SIGINT → log `signal signal=SIGTERM|SIGINT`, drop listener, remove socket,
  rewrite `daemon.json` with `running:false`, log `shutdown pid=… status=0`, drop lock, exit **0**
  (parks under `KeepAlive.SuccessfulExit=false`). SIGHUP → re-read `config.toml` from
  `$CODEX_CONFIG_HOME` else `$XDG_CONFIG_HOME/codex/config.toml` else `~/.config/codex/config.toml`
  (recorded path, `found`, byte count), increment `reloads`, rewrite `daemon.json`, log
  `reload reloads=N config=… found=… bytes=…`; nothing else is mutable yet (T139 owns upgrade
  settings).
- **Socket endpoint:** line-delimited JSON, one request per line, 300 ms read/write timeouts,
  64 KiB request-line cap (`E_TOO_LARGE`): `{"op":"ping"}` → `{"ok":true,"pid":N}` only;
  `{"op":"status"}` → the daemon state object with `uptime_s` recomputed; any other op/missing op
  → `{"ok":false,"error":"E_NOT_FOUND"}`; malformed JSON line →
  `{"ok":false,"error":"E_PARSE"}`; the loop continues after every malformed line. Idle is
  nonblocking `accept` plus 50 ms `recv_timeout` (no busy-spin; no redraw).
- **Log:** `<state>/logs/daemon.log` (0600, append; logs dir 0700) with RFC3339 timestamped
  `start`, `reload`, `signal`, `shutdown` lines; rotation is not in this task.
- **`codex service status [--json]`:** keeps the T137 manager fields
  (`installed/loaded/running/pid/unit/manager`) and merges daemon facts:
  `live` (socket status reachable), `pid`, `uptime_s`, `version`, `socket`, `workers`,
  `queue_depth`, `last_restart`, `reloads`, `segment` (the rendered idle segment `●` for this
  client). Sources: manager probe (T137 seam, still behind `CODEX_SERVICE_LIVE=1`), `daemon.json`,
  and a short-timeout live socket `status` query (trying the socket recorded in `daemon.json`
  first, then the resolved default). `running` is manager-running OR daemon-running; missing
  daemon pieces are `null`; no daemon never fails the command. `--json` is the same object an
  agent reads; T137 keys remain present.
- **Daemon segment (pure renderer):** `crates/codex-cli/src/segment.rs` defines typed
  `SegmentOwn` (all seven states), `SegmentMotion {Full, Minimal, Reduced}`, `SegmentInput` and
  `SegmentOutput {priority, glyph, text, motion_active}`; `render` is pure/no I/O.
  Exact ladder/formats: 1 `◇` `awaiting confirm`; 2 `◆` `<label> ▸ ch <channel> · <pct>% · <elapsed>`;
  3 `◐` `<label> <pct>% · <jobs> jobs`; 4 `↓` `<label> <step>/<total>`;
  5 `⧗` `queued <pos> · ~<eta>s` or `queued (<pos> other) · ~<eta>s`; 6 `◦`
  `busy (shared queue)` (never counts for others); 7 `●` with `text: ""` (glyph only).
  - **Width rule recorded:** `cols < 70` → dropped: `text = ""`, glyph retained for the
    bottom-bar state glyph, `motion_active = false`; `70 <= cols < 100` → glyph + `<pct>%` when
    the state has a percentage (foreground/background), glyph only otherwise; `cols >= 100` →
    full text.
  - **Motion recorded:** `full` → `motion_active` true for priorities 2–5 (progress/spinner);
    `minimal` → true only for the priority-5 glyph spinner; `reduced` → false everywhere with the
    static glyph/text unchanged. Width `<70` forces false.
  - Input parser accepts externally tagged (`{"own":{"foreground":{…}}}`), internally tagged
    (`{"own":{"kind":"foreground",…}}`) and flat (`{"own":"foreground",…}`) JSON; `cols` defaults
    120, `motion` defaults `full`; `elapsed` accepts `"12s"` or `12`.
- **`codex daemon segment [--json] [--cols N] [--motion full|minimal|reduced] [--state <json>]`:**
  inline JSON (or a file path) via `--state`; default input is idle; JSON is exactly the four
  keys `{priority,glyph,text,motion_active}`; text output is `glyph text` (or just glyph when the
  text is empty).
- **Tests:** `crates/codex-cli/tests/daemon_cli.rs` (2 tests: state/socket/permissions/ping/status,
  malformed + unknown request resilience, single-instance `E_CONFLICT`, `service status --json`
  merged fields; SIGHUP reload + SIGTERM exit 0/socket+lock cleanup/`running:false`),
  `crates/codex-cli/tests/segment.rs` (5 tests: seven exact priorities, width 100/99/70/69,
  motion full/minimal/reduced, others-no-counts/queued-others, text output), plus 3 unit tests in
  `segment.rs` (formats, width/motion, parser forms) and 2 unit tests in `daemon_cmd.rs`
  (RFC3339, socket reply shapes). README daemon section and one NEXT-STEPS line.
- **Verification:** `cargo fmt --all -- --check` clean; `cargo clippy --workspace --all-targets
  -- -D warnings` exit 0; `cargo test --workspace` → **781 passed, 0 failed** (769 prior + 12 new).
  No `unsafe`; no `unwrap`/`expect` in library code; no literal secret-shaped strings.
  Docs build/check: `built: records 852 sections 507 edition 1165329 chars; unknown ids 1; dup []`
  with only the pre-existing `Q01` baseline.
- Commit `feat(daemon): add daemon run, status fields and segment renderer (T138)` created;
  `git push origin main` remains blocked by the unattended remote-write guard and is left for the
  user.
