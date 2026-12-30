# ORD-139 — T139: the upgrade handoff — prepare, drain, hand off, verify, commit/rollback, with a running job's output preserved

status: queued for the development session · milestone: M7.0 · refs: M7.0-DoR D5; spec §18.5
(updates without interruption: prepare with `codex daemon check`; drain — new write jobs get
`RETRY` + `Retry-After: 1`, keep serving reads, wait for the ledger to empty up to the drain
budget (default 60 s, configurable), at the budget checkpoint the running job, never cut a
foreground job; hand off — flush the journal, replace the binary write-through-rename, the new
daemon adopts live jobs by pid + txn id, output goes to journal files not a pipe; verify — 10 s
to ready, 5 s to health, schema epoch not lower, failure rolls back to the previous generation;
commit — two generations kept, rollback flips `current` back and replays the same journal);
§18.2 (`upgrade` is a `codex service` verb); Annex D M7.0 exit: "an upgrade under a running job
loses no output"; ORD-137 (service), ORD-138 (daemon run, socket, daemon.json)

## Goal
`codex service upgrade [--to <binary>] [--drain-timeout <s>] [--json] [--print]` performs the
handoff of a live daemon to a new binary with the §18.5 steps, and a running job's output
survives: no line lost, no duplicate, across either a clean drain (job finishes) or a checkpoint
at the drain budget (the new generation resumes the job from the checkpointed seq). A failing new
binary rolls back and the old daemon keeps serving. The minimal `work` job in this task is a
**scaffolding seam** (M6 owns the real job ledger) — record it as such.

## Scope (allowed paths)
`crates/codex-cli/src/{daemon_cmd.rs, service_cmd.rs, cli.rs, main.rs}`, a `job.rs`/`journal.rs`
module if split (record), `crates/codex-cli/tests/upgrade_cli.rs` (new), this order file, one
line in `plans/NEXT-STEPS.md`, `README.md` (one paragraph). No `unsafe`; no `unwrap`/`expect` in
library code; no network.

## What to build

- **A minimal job/journal seam** (to be superseded by M6): socket ops `{"op":"work","steps":K,
  "step_ms":M}` → `{job_id, pid}`; the daemon runs the job writing K lines
  `{"seq":n,"text":"…"}` (1..=K) to `<state>/journal/<job_id>.jsonl` (fsync per line or batched —
  record), updating `queue_depth`/`workers` in `daemon.json`; `{"op":"work_status","job":id}` →
  `{state: running|done|checkpointed|adopted, seq}`; `{"op":"job_output","job":id,"since":seq}` →
  the lines after seq. Checkpointing a job = flush its journal and append a
  `{"checkpoint":true,"seq":S}` record; the new generation resumes at S+1 (adopt by `job_id` +
  the handoff record; a foreground job — the only kind here — is never cut, it is checkpointed
  only at the drain budget).
- **`codex daemon check`** (referenced by §18.5 prepare): a one-shot verb that opens the store,
  reports the schema epoch and version as JSON, exits 0 (or an error that names what is wrong).
  `upgrade` runs `<new binary> daemon check` first; a non-zero exit = `E_UPGRADE_CHECK`, nothing
  touched.
- **Handoff (`codex service upgrade`)**:
  1. **Prepare**: `--to <binary>` (default: the current binary's neighbours? record: default =
     the running binary unless `--to`), executable check, `daemon check`, record the previous
     binary + generation in `<state>/upgrade.json` (`{generation, prev_binary, new_binary,
     started_at, drain_timeout_s}`); binary replacement convention: write-through-rename (§18.5;
     generations directory not required in M7.0 — record what is kept: the prev path + generation
     counter; the manager's own package update path is respected).
  2. **Drain**: the daemon enters draining: new `work` requests get `{"ok":false,
     "code":"E_RETRY","retry_after_s":1}`; reads (`ping`, `status`, `work_status`,
     `job_output`) keep answering; it waits for `workers == 0` up to `--drain-timeout` (default
     60 s; tests use small values); at the budget it checkpoints the running job (flush +
     checkpoint record, `state: "checkpointed"`) and **never** drops it.
  3. **Hand off**: flush journal; write `<state>/handoff.json` (`{generation, from_pid,
     to_binary, started_at, jobs: [{job_id, seq}], journal_flush_seq}`); release the lock; the
     new binary is started under the same state dir/socket (`<to> daemon run --adopt`) — the
     **supervisor path** (manager respawns: systemd/launchd) is what the exit criterion needs at
     the socket level; record which path `service upgrade` takes (direct spawn is acceptable in
     M7.0 when no manager is running; the manager path lives in the packaged flow). The new
     daemon reads `handoff.json`, bumps the generation, adopts the checkpointed jobs, writes
     `daemon.json`.
  4. **Verify**: wait ≤ 10 s for the new daemon to answer `{"op":"status"}` (the socket is live),
     then ≤ 5 s for `daemon check` health (schema epoch ≥ the old, version as reported); on
     failure: kill the new process if alive, roll back — the previous binary is re-started (by
     the same spawn path), `upgrade.json`/`daemon.json` record `rolled_back: true`, and
     `service upgrade` exits non-zero with `E_UPGRADE_ROLLED_BACK` (record the code); the old
     daemon keeps its job (resumed from its own checkpoint if it had been checkpointed).
  5. **Commit**: `upgrade.json` `{generation: n+1, committed_at}`, `daemon.json` shows
     `last_restart`, two generations kept (the record carries the previous binary path for the
     next rollback); remove `handoff.json`; log the sequence.
- **`--print`** shows the steps/commands and changes nothing; **`--json`** returns
  `{ok, from_pid, to_pid, generation, drained: clean|checkpointed, adopted: [job ids],
  rolled_back: bool, duration_ms}`.
- **Tests** (`upgrade_cli.rs`, temp state/socket, spawned daemons): (a) clean drain: start
  daemon, `work steps=3 step_ms=100`, `upgrade --to <same binary> --drain-timeout 5` → job done,
  the 3 journal lines present exactly once, generation bumped, new pid in `daemon.json`, socket
  answers, `--json` shape; (b) checkpoint at budget: `work steps=60 step_ms=50` (3 s),
  `--drain-timeout 0` (or 1) → handoff `drained: "checkpointed"`, adopted by the new daemon,
  `job_output` returns all 60 lines with `seq` 1..60, no gap, no duplicate; (c) rollback:
  `--to` a temp executable that exits 1 on `daemon check` (or a binary that fails health —
  use a tiny shell wrapper created in the test; no secret shapes) → the upgrade rolls back, the
  job's output is complete, `rolled_back: true`, non-zero exit; (d) `--print` touches nothing;
  (e) `handoff.json` cleaned after commit; (f) the lock/generation invariants across two
  successive upgrades (generation = n+2).

## Acceptance
`cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`
green (781 prior tests unchanged); no `unsafe`; no literal secret-shaped strings; `## ACK` /
`## RESULT` (job/journal shapes, checkpoint format, upgrade.json/handoff.json fields, spawn path
chosen, error codes, what is kept for rollback); commit + push `main`.

Executor: the **development** session (sequential, `main`); persona per `AGENTS.md`.
Env: host macOS arm64, cargo 1.101; repo `main` at `d25d963` (T138) — 781 tests green;
`codex daemon run` has lock/daemon.json/socket(ping,status)/signals; `codex service` verbs exist;
CI runs ubuntu + macOS + docs.

## ACK

Accepted T139 for the development session on `main` at `d25d963` (781 tests green, fmt/clippy
clean). Scope: `daemon_cmd.rs`, `service_cmd.rs`, `cli.rs`, `main.rs`, new
`tests/upgrade_cli.rs`, this order, `NEXT-STEPS.md` (one line), `README.md` (one paragraph). No new
source module split; no `unsafe`; no network; `work`/journal is recorded as M6-scaffolding. One
prior test file line was updated in `tests/service_cli.rs` because its T137 assertion required the
`upgrade: not yet (T139)` stub to fail; renamed `upgrade_print_is_planned_and_system_scope_refuses`
(assert count unchanged, prior 781 preserved; total 787 with six new upgrade tests).

## RESULT

**Scaffolding seam (M7.0, superseded by M6's job ledger).** Kept in `daemon_cmd.rs` (no
`job.rs`/`journal.rs` split). Socket (`<state>` from `CODEX_STATE_DIR`/`--state-dir`, socket from
`CODEX_SOCKET`/`--socket`/§18.3):

- `{"op":"work","steps":K,"step_ms":M}` → `{"ok":true,"job_id":"job-<pid>-<n>","pid":N}`; while
  draining it returns `{"ok":false,"code":"E_RETRY","retry_after_s":1}`. The job writes K lines
  `{"seq":n,"text":"line n"}` (`1..=K`) to `<state>/journal/<job_id>.jsonl` (0600, one append
  write + `sync_data` per line — fsync per line, no batching), plus sidecar
  `<state>/journal/<job_id>.meta.json` (0600: `job_id,steps,step_ms,state,seq`). `daemon.json`
  `workers` counts `running|adopted`; `queue_depth` counts non-`done` (checkpointed included);
  rewritten on start/done/checkpoint/adopt transitions.
- `{"op":"work_status","job":id}` → `{"state":"running|done|checkpointed|adopted","seq":S}`, or
  `{"ok":false,"error":"E_NOT_FOUND"}`. Unknown-to-memory jobs still answer from the meta sidecar
  after a clean handoff.
- `{"op":"job_output","job":id,"since":seq}` → `{"ok":true,"job":id,"state":…,"seq":N,"lines":
  [{"seq":n,"text":"…"}]}` with only lines `seq > since`; checkpoint records are filtered out; the
  same meta/journal fallback applies.
- `{"op":"drain","drain_timeout_s":N}` → `{"ok":true,"drained":"clean|checkpointed","jobs":
  [{"job_id":id,"seq":S}],"journal_flush_seq":F,"from_pid":P,"generation":G}`. Draining keeps
  `ping`/`status`/`work_status`/`job_output` serving. At the budget a running job is never cut:
  stop flag set, thread joined, checkpoint `{"checkpoint":true,"seq":S}` appended + fsynced, meta
  `state:"checkpointed"`, handoff job `{job_id, seq:S}` listed; the new generation resumes `S+1`.
- `{"op":"handoff_exit"}` → `{"ok":true}`, old daemon exits 0 after cleanup (socket, lock,
  `running:false`, logs `handoff`/`shutdown`). `E_PARSE` malformed / `E_NOT_FOUND` unknown remain
  the T138 line-delimited shapes.

**`codex daemon check`.** One-shot, read-only store check (schema epoch from `<state>/epoch`
else 0; symlink/not-dir/invalid-epoch errors name the path/cause): stdout JSON
`{"ok":true,"version":"0.0.1","schema_epoch":E,"epoch":E,"state_dir":"…"}`; exit 0; `--json` is
accepted (output is always JSON). No daemon required.

**`codex service upgrade`.** `--to` defaults to the current/running binary path
(`resolve_binary()`), executable check before any write; runs `<to> daemon check` — non-zero exit,
non-executable target → `E_UPGRADE_CHECK`, **no state files touched** (the live daemon keeps its
job; with `--json` a complete no-op result with `rolled_back:true`, `to_pid:null` is printed for
shape parity). Prepare writes 0600 atomic `<state>/upgrade.json`
`{generation,prev_binary,new_binary,started_at,drain_timeout_s,committed_at:null,rolled_back:
false,generations:[…last up to 2…]}` and logs `upgrade_prepare`. Drain sends the socket `drain`
op with `drain_timeout_s` (clap default 60). Handoff writes 0600 atomic `<state>/handoff.json`
`{generation,from_pid,to_binary,started_at,jobs:[{job_id,seq}],journal_flush_seq}` and logs
`upgrade_handoff`; old daemon exits via `handoff_exit`; waits for socket+lock clear (≤5 s).
**Spawn path chosen:** M7.0 direct spawn `<to> daemon run --adopt` with `CODEX_STATE_DIR`/
`CODEX_SOCKET` set in the child env, stdout/stderr null, no pipe for job output; no manager
required. The manager-supervisor path (systemd/launchd respawn) remains the packaged flow and is
recorded here as not invoked by `service upgrade` in M7.0. New daemon `--adopt` reads handoff,
bumps generation `G+1` (`G` unchanged when `handoff.rolled_back`), sets `last_restart`, adopts
checkpointed jobs, writes `daemon.json` with added `binary`/`generation`/`rolled_back` fields;
jobs resume at `S+1` from `<state>/journal/<job_id>.jsonl`. Verify polls socket `status` ≤10 s
(pid must equal the spawned pid) then `<to> daemon check` ≤5 s (must exit 0, schema epoch ≥ old
epoch); child exit during either window fails fast. Commit updates `upgrade.json`
`{generation:G+1, committed_at, rolled_back:false, generations:[last 2 {generation,binary}]}`,
removes `handoff.json`, logs `upgrade_commit`; `result` JSON is
`{ok,from_pid,to_pid,generation,drained,adopted,rolled_back,duration_ms}`. `--print` reads only
(executable metadata) and prints the ordered plan (text or `{op:"upgrade",print:true,dry_run:true,
to,drain_timeout_s,state_dir,socket,upgrade_path,handoff_path,steps}` JSON); writes nothing.

**Rollback / what is kept.** On spawn or verify failure the new child is terminated (SIGTERM,
SIGKILL fallback), stale lock/socket cleaned, handoff marked `rolled_back:true`, `upgrade.json`
gets `rolled_back:true`, `rolled_back_at`, generation unchanged and `committed_at:null`, then the
previous binary is respawned by the same direct path with `daemon run --adopt` over the **same
journal**; it resumes from checkpoint `S+1`, `daemon.json` carries `rolled_back:true` (and
`generation:G`), handoff is removed after the previous daemon is live, and `service upgrade`
prints a complete `--json` result with `ok:false, rolled_back:true, to_pid:null` while exiting
non-zero with `E_UPGRADE_ROLLED_BACK`. What is kept for the next rollback / two generations:
`upgrade.json.prev_binary`, `new_binary`, generation counter and `generations` entries (last two
`{generation,binary}`), `daemon.json.binary/generation/rolled_back/last_restart`, and all journal
+ meta files under `<state>/journal/`; no `generations/` directory is made (write-through-rename
convention §18.5; target path replacement remains the manager/package flow in M7.0). Logs are
`<state>/logs/daemon.log` 0600 append events `upgrade_prepare|upgrade_drain|upgrade_handoff|
upgrade_commit|upgrade_rollback` plus daemon `drain|checkpoint|adopt|handoff|shutdown`.

**Error codes.** Existing `codex-proto` enum has no new variants: `E_RETRY`/`E_PARSE`/
`E_NOT_FOUND` are socket reply strings; `E_UPGRADE_CHECK` and `E_UPGRADE_ROLLED_BACK` are
carried on `ErrorCode::Validation` messages prefixed with the code and rendered by
`main.rs::render_cli_error` so stderr's first token is `E_UPGRADE_CHECK:` /
`E_UPGRADE_ROLLED_BACK:`. `E_UNAVAILABLE` when no live daemon answers prepare status;
`E_GRANT_DENIED` for `--system` upgrade.

**Tests.** `crates/codex-cli/tests/upgrade_cli.rs` adds 6 tests: clean drain (job done, 3 journal
lines once, generation 1, new pid/last_restart, socket answers, result shape); checkpoint at
`--drain-timeout 0` (60 lines seq 1..60, `since:20` subset, checkpoint record, adopted); failing
target `daemon check` wrapper (E_UPGRADE_CHECK, no files touched, old job completes); failing
health wrapper (`rolled_back:true` in JSON/upgrade.json/daemon.json, generation 0, previous
daemon resumes all 20 lines); `--print` touches nothing; two successive upgrades generation 2 and
two generation records. Workspace: **787 passed / 0 failed** (781 prior + 6 new), `cargo fmt
--all -- --check` clean, `cargo clippy --workspace --all-targets -- -D warnings` clean, docs
build/check Q01 baseline. `git push origin main` is left for the user when the remote-write guard
blocks it.
