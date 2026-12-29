# Dispatch protocol — researcher ⇄ development (codex-engine)

Two Hermes conversations share this repository and nothing else. Durable state lives in files here;
chat is never the source of truth. `../HANDOFF-implementation-session.md` is the development
session's onboarding brief; this file is the day-to-day loop.

## Roles

| session | id | owns |
|---|---|---|
| **researcher** (this session) | `local-3afa5a0b44ea38daf8d7221cd968eca7571c4b78921bb1b83322bf85fe270a6b` | deep research & feasibility, spec, records, protocols, plans; authors orders; **dispatches** them; evaluates every ACK/RESULT and product; verifies by running the checks; merges and **folds** (records, ledger, NEXT-STEPS); leases/disk/VM state |
| **development** (formerly *implementation*) | `local-d62f67b85455e0b4569fb10daf926799447b008e863da23be2f11bef65d47f03` | the code: `crates/`, CI, benches, tests; accepts orders from the researcher (and the owner), works **sequentially** in the main checkout on `main`, in parallel with the researcher; keeps and maintains full scope |
| **owner** | human | CC on everything; can send orders to development directly; veto / pause / override |

The kanban board (`codex-engine`) is the **ledger**: task state, dependency graph, run history,
comments. It is *not* the executor: no task is assigned to a worker profile, so the dispatcher has
nothing to spawn. (The one worker run, T2, is archived — code merged, transcript kept in
`transcripts/T2-worker.md`.)

## The loop (one order in flight at a time, sequential)

1. **Order** — the researcher writes `dispatch/ORD-NNN-<slug>.md` (status `queued`, refs to M0-DoR
   task + spec §, closed scope, acceptance, environment block), commits and pushes `main`.
2. **Dispatch** — the researcher resumes the development session with the order:
   ```fish
   hermes chat --resume local-d62f67b85455e0b4569fb10daf926799447b008e863da23be2f11bef65d47f03 \
     --query-file docs/implementation/plans/dispatch/ORD-NNN-<slug>.md --oneshot --run-budget 3600
   ```
   (run in the background so the researcher can wait and watch; the owner can alternatively paste
   the single line `Read and execute docs/implementation/plans/dispatch/ORD-NNN-<slug>.md` into the
   development chat).
3. **ACK** — development appends `## ACK` to the order file (accepted + mode line; or `blocked` +
   questions), commits.
4. **Execute** — development does the work, runs its checks, commits and pushes `main`, appends
   `## RESULT` (commit sha, files, commands + outcomes, deviations, next step).
5. **Verify & fold** — the researcher re-runs the checks (`cargo fmt --check`, `cargo clippy
   --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `python3 tools/docs/check.py`),
   reviews the diff, updates the kanban task (comment + complete), the `dispatch/INDEX.md` row, the
   records / NEXT-STEPS, commits and pushes. Then the next order.
6. **Status ledger** — `dispatch/INDEX.md` (order, status, commit, kanban id) and the kanban board.

## Rules

- **Scope is closed.** The order names the allowed paths; development edits only those + the order
  file itself. Spec and `records/` are the researcher's: development never edits them unless an
  order explicitly says so.
- **One order = one verifiable outcome** (a DoR task, a small fix); no open-ended orders.
- **Blockers and questions** are written, not guessed: status `blocked`, question in the order file;
  the researcher answers under `## Answer` or mints a record.
- **Lineage stays in the sessions.** The researcher's research and the development chat are the
  durable record; the repo carries the orders, RESULTs and commits. Worker transcripts (the retired
  kanban path) are archived under `transcripts/`.
- **Environment facts** at dispatch: the ultra GPU job holds the Metal GPU (CPU-only work is fine);
  Lima VMs stopped except when an order calls for the Linux bench (`codex-ubuntu-26.04`, stop it
  after); colima/dockhand running; `~/.hermes/cache/*` is live — never move or trash it; `data/`
  is off-limits.
- **Deep research**: when an order needs a fan-out search (library choice, protocol detail), the
  researcher runs it here (`donsetch_search` / `web_search_plus(mode="research")`) or writes the
  allowance into the order for development to run autonomously.
- **Questions are answered, not left in chat.** A question from development (in its session or in
  a `## ACK`) is answered in that order's `## Answer (researcher, date)` section, committed, and
  delivered by resuming the development session with a pointer to it — in the same cycle, never
  queued behind the next order. If the question is noticed mid-turn, the answer is written at once
  and delivered as the next message the moment the turn ends. The researcher checks the
  development session's output at every turn boundary for questions, not just the `## ACK`.
- **Standing pre-approval (owner, 2026-12-29):** after T101 verifies, the researcher
  verifies → folds → dispatches down the roadmap without waiting for per-order confirmation
  (M1 chain ORD-101…109, then M1.5 → M2 → M2.5 → M3 → M4 → M5 → the v0.3–v0.6 rounds → M6 → M6.5 →
  M6.7 → M7.0 → M7.5 → M8.0 → M8.5, each milestone's DoR written at its opening). It stops and asks
  only on: a blocking question in an ACK, a failed verification needing a scope or spec change, a
  spec contradiction (record needed), or anything touching `data/`, the GPU lease, or paths outside
  the order. Ultra-derived text (`card.description`) joins later as a **data fold** — gate G-L1…G-L7
  → lingual store → seed → blue-green reindex — run by the researcher in parallel once the driver
  completes; milestones never wait on it (M2/M3 close on the fixture corpus §25.8).

## Files

- `dispatch/INDEX.md` — ledger of orders (status, commit, kanban id).
- `dispatch/ORD-NNN-<slug>.md` — one per order: status, scope, refs, acceptance, environment,
  ACK, RESULT.
- `dispatch/transcripts/` — archived worker transcripts (T2).
- `../M0-DoR.md`, `../NEXT-STEPS.md`, `../OPEN-ITEMS.md` — the plan the orders come from.

## Kanban (ledger only)

Board `codex-engine` (`hermes kanban --board codex-engine list|show <id>|comment <id> "<text>"|
complete <id>`), default workdir `/Users/mds/codex-engine`. Tasks mirror the orders; dependency
links encode the execution order (T2 → T3 → T4 → T5 → T6 → T7 → D8). Assignee stays empty.
