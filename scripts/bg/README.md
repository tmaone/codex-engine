# scripts/bg — background task registry (global rule, PLAN-two-sprints.md §4.7)

Every long-running background job of the project is registered in `tasks.json` and started
detached, so a Hermes restart/update, reboot, logout or crash never loses its work.

## Use

```sh
python3 scripts/bg/bg.py list                 # every registered task + alive
python3 scripts/bg/bg.py status [name]        # pid, alive, done/total, last log line, ETA
python3 scripts/bg/bg.py start <name>         # detached start (no-op if alive or complete)
python3 scripts/bg/bg.py ensure <name>        # start if dead and incomplete  <- after any restart
python3 scripts/bg/bg.py stop <name>          # SIGTERM the driver process
```

`start` spawns the task command in a **new session / process group** (`start_new_session=True`):
killing the parent (Hermes) does not touch it. The command in `tasks.json` is a retry loop —
it re-runs the driver until the record count reaches `total`, then exits; a non-zero exit
(SIGTERM, crash, HTTP error) retries after 60 s.

## Requirements for a registered task

- **Checkpointed and resumable** whenever it runs > 30 min: on start it skips what the record
  file / state file already contains. Jobs longer than half a day must resume from the
  checkpoint in one command.
- **Repeatable** for multi-hour jobs without resumable state: same inputs → same outputs,
  idempotent appends.
- Declared in `tasks.json`: `round`, `description`, `command`, `log`, `state_path`,
  `records_path`, `total`, `resumable`, `needs` (GPU / port / store), `est`.

## After a Hermes restart or reboot

```sh
python3 scripts/bg/bg.py list
python3 scripts/bg/bg.py ensure cards-full
```

The GPU lease (one GPU-heavy job at a time) is documented per task in `needs`.

## Current tasks

| name | round | state |
|---|---|---|
| `cards-full` | 2-R70 / A1 | ultra card-description produce, 3,539 eligible cards, resumable from `data/lingual/releases/2026-12-26.3/records/card.description.jsonl` |
