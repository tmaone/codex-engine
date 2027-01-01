# DEV-SPRINT — the development sessions (naming, rotation, supersession)

The implementation track runs in **named Hermes sessions** in the codex-engine workspace. One
session is one *sprint*: it carries the context of the orders it executed, and when it can no
longer run (context or turn budget exhausted) the next sprint takes over.

## The register

| sprint | session id | title | state |
|---|---|---|---|
| 1 | `local-d62f67b85455e0b4569fb10daf926799447b008e863da23be2f11bef65d47f03` | `development — sprint 1 (superseded)` | superseded — context budget exhausted during ORD-184 (the session ACKed it and stopped) |
| 2 | `local-913c974f626ca3d4294de5a926e36e6156f22e70b4f4aff357092d76afb477e5` | `development — sprint 2 (superseded)` | superseded — T190–T199 part 1 delivered; its pass at the ORD-195 carry (T204) stopped after measuring (no code) — the seam is a fresh-sprint job |

| 3 | `local-9dcf3aba35eb9d8d7b00e631995053822651f6c17631d728f98de97b0645cc67` | `development — sprint 3` | current — opened 2026-12-31 with ORD-196 (T200) |

## The convention

1. **One name, one sprint.** Titles are `development — sprint N` (the em dash; `hermes sessions
   rename <session_id> <title>`). The workspace is `codex-engine` (a session created with
   `-c <name> --create-if-missing` does not record a cwd — bind it after creation, see below).
2. **A sprint that cannot run more is superseded, not deleted.** When a session hits its budget
   (context or 150 turns) and the order is not finished, rename it to
   `development — sprint N (superseded)` and open `development — sprint N+1`. Never resume a
   superseded sprint for new work; resume it only to finish its own unfinished order when it still
   has room (the continuation prompt), otherwise carry the remaining steps into the next sprint's
   bootstrap.
3. **Resume by id.** `hermes chat --resume <session_id> --query-file <order> --oneshot` (a renamed
   title no longer matches `-c <name>`). The sprint-2 session id is the one to use for the
   following orders.
4. **Bootstrap a new sprint** with the prompt below (role, the ground rules, the working contract,
   the order). Keep the prompt durable (this file, not the scratch dir).
5. **Bind the workspace** after creating a session with `-c … --create-if-missing` (its `cwd` is
   empty, so `hermes sessions list` shows `—`): call `update_cwd` through the persistence API —
   see the helper in `references/scorecard-q-triage.md` (the `bind_sprint2_workspace.py` pattern):
   `p.sessions.update_cwd(sid, "/Users/mds/codex-engine", git_branch="main",
   git_repo_root="/Users/mds/codex-engine", replace_git_meta=True)` with
   `open_persistence(profile_scope(home=get_hermes_home()))` from the hermes venv python.

## Housekeeping between orders (the target directory)

`target/` is pure build output and grows without bound: every rebuild of a unit gets a new hash
directory under `target/debug/build/<crate>/<hash>/out` (old ones are never removed) and
`target/debug/incremental` keeps incremental caches — 102 GiB on 2026-12-31 (76 GiB in `build/`,
40 GiB in `incremental/`) with only 15 GiB free on the data volume.

After each order returns and its sign-off commit is pushed, **before the next dispatch**:

    python3 tools/prune_target.py            # report (target total, biggest subdirs)
    python3 tools/prune_target.py --clean    # cargo clean; the next order rebuilds from scratch

or, to keep the deps warm, `python3 tools/prune_target.py --stale` (drops only the incremental
caches). Never prune while a build is in flight (an order running in the dev session).

## Bootstrap prompt (new sprint)

```
You are the development session for the codex-engine repository at /Users/mds/codex-engine
(branch `main`). You implement one dispatch order per run, sequentially, on `main`.

Read first: `AGENTS.md` (repo root); `docs/implementation/AGENTS.md` (docs/records, standing
conventions: decide by default; no first pass is the final pass; complement, don't just satisfy);
the order file (the contract: allowed paths, acceptance rows, record id, exit doc, ACK/RESULT).

Work: spec via `python3 tools/docs/get.py §<addr>` / `search.py`; stay in the allowed paths;
blocked work is recorded honestly, never faked; verify with `cargo fmt --all -- --check`,
`cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace --no-fail-fast`,
`python3 tools/docs/build.py`; write the results doc, the record, the exit doc, ACK/RESULT and a
NEXT-STEPS entry; commit on `main` with explicit staged paths; do NOT push (the researcher
pushes); never touch `data/`, secrets, the GPU job, or another order's files. CLI paths are the
domain/surface arrangement (`codex graph|act|machine|config|net|daemon|trust|models …`; surfaces
`i/e/s/j/m`).

## The order for this run
<path to docs/implementation/plans/dispatch/ORD-NNN-*.md>
```
