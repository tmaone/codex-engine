# Dispatch protocol — research session ⇄ implementation session (codex-engine)

Two Hermes conversations share this repository and nothing else. Durable state lives in files here;
chat is never the source of truth. This file is the day-to-day loop; `../HANDOFF-implementation-session.md`
remains the first-day onboarding prompt.

## Roles

| session | id | owns |
|---|---|---|
| **research** (main) | `local-3afa5a0b44ea38daf8d7221cd968eca7571c4b78921bb1b83322bf85fe270a6b` | spec, records, protocols, plans, research reports, leases/disk/VM state; authors **orders**; verifies and folds results |
| **implementation** | `local-d62f67b85455e0b4569fb10daf926799447b008e863da23be2f11bef65d47f03` | `crates/`, CI, benches, tests; executes **orders**; reports |

The owner (human) is CC on every step and can override or pause anything at any time.

## The loop (one order in flight at a time, sequential)

1. **Order** — research writes `dispatch/ORD-NNN-<slug>.md` (header: status `issued`, refs to M0-DoR
   task + spec §, scope, acceptance, allowed paths, environment block with lease/VM/disk state),
   commits, pushes.
2. **Dispatch** — either:
   - **direct** (preferred, from the research session's terminal):
     `hermes chat --resume local-d62f… --query-file docs/implementation/plans/dispatch/ORD-NNN-<slug>.md --oneshot --run-budget 3600`
     (the implementation session's next turn *is* the order), or
   - **relayed** (fallback): the owner pastes into the implementation conversation:
     `Read and execute docs/implementation/plans/dispatch/ORD-NNN-<slug>.md; update its Status block and commit.`
3. **ACK** — implementation appends a `## ACK` block to the order file: accepted + notes, or
   `status: blocked` + questions. If questions: stop, wait for the research session's answer
   (written under `## Answer` in the same file) or a new order.
4. **Execute** — implementation does the work, runs its checks, commits + pushes, appends
   `## RESULT`: commit sha, files, commands run + outcomes, deviations, next atomic step.
5. **Verify & fold** — research re-runs the cheap checks (`git show --stat`, `cargo test`,
   `check.py`), marks the order `done`, updates `NEXT-STEPS.md` / DoR / records, keeps `INDEX.md`
   below current, commits, pushes. Then the next order.
6. **Status ledger** — `dispatch/INDEX.md` (order, status, milestone, commit).

## Rules

- **Scope is closed.** The order names allowed paths; the implementation session edits only those
  (+ the order file itself). Spec and `records/` are never edited by the implementation session
  unless an order explicitly says so.
- **One order = one verifiable outcome** (a DoR task, a small fix); no open-ended orders.
- **Blockers and questions** are written, not guessed: status `blocked`, question in the order file.
- **Safety.** The research session checks leases/disk/VMs before dispatch (ultra job on Metal,
  8 stopped Lima VMs, colima/dockhand running, `~/.hermes/cache/*` live) and states the facts in the
  order's Environment block. One-shot CLI dispatch auto-bypasses approvals — that is why scope is
  tight and the research session verifies before folding. Implementation must not stop jobs, move
  caches, start/stop VMs or touch `data/`.
- **Environment facts** at dispatch: the ultra job (`llama-server`, `produce_cards_full`) holds the
  GPU — CPU-only work is fine; `codex-ubuntu-26.04` VM is stopped and may be started only when an
  order's task calls for the Linux bench (and stopped after).
- **No chat-only knowledge.** If it matters, it is in a file in this repo.

## Files

- `dispatch/INDEX.md` — ledger of orders.
- `dispatch/ORD-NNN-<slug>.md` — one per order: status, scope, refs, acceptance, environment,
  ACK, RESULT.
- `../M0-DoR.md`, `../NEXT-STEPS.md`, `../OPEN-ITEMS.md` — the plan the orders come from.
