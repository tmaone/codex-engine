# ORD-008 — D8: M0 results, notes and exit-criteria sign-off

status: queued for the development session · milestone: M0 · refs: M0-DoR D8 + §5 risks + §7
exit criteria

## Goal
Close M0 on paper: one results file with the evidence; the research session then folds records.

## Scope (allowed paths)
`docs/implementation/plans/M0-RESULTS.md` (new), this order file, the Done line of `plans/NEXT-STEPS.md`.

## What to write in `M0-RESULTS.md`
- Exit-criteria table from M0-DoR §7: criterion → status → evidence (command + result, commit, bench
  numbers from `benches/M0.md`).
- Decisions taken where the spec was silent (DoR §5): JSON output shape, `fs.~` child semantics,
  cold-cache measurement method, grammar-subset boundary — each as a short record-ready paragraph
  with rationale and date.
- What was NOT done / next (M1 preview), open questions for the research session.
- Run `python3 tools/docs/check.py` (report only; do not edit records/spec — the research session folds).

## Acceptance
`M0-RESULTS.md` written; append `## ACK` / `## RESULT`; commit + push branch; task complete.

Executor: the **development** session (formerly implementation), working sequentially in the main checkout on branch `main`; persona per repo `AGENTS.md` (name your principal mode(s) first line); commit + push `main`. Kanban is the ledger only; the researcher verifies and folds.

Env: host macOS arm64, cargo 1.101; ultra GPU job running (do not touch); Lima VMs stopped except when this order says otherwise; colima/dockhand running (do not touch); repo main includes T2 merged (`a6edc8e`) and this order.

## ACK
accepted — 2026-12-29, development session (mode: implement + verify). Scope as written:
`docs/implementation/plans/M0-RESULTS.md` (new), this order file, the Done line of
`plans/NEXT-STEPS.md`; no code, record or spec file changed. ACK recorded with RESULT in the
same commit.

## RESULT
commit `M0-RESULTS.md` is in this docs commit (`docs(m0): D8 — M0 results, decisions, exit
sign-off (ORD-008)`); `python3 tools/docs/build.py` ran (`built: records 772 sections 491
edition 1117218 chars; unknown ids 1; dup []`), `python3 tools/docs/check.py` reports only the
known `Q01` false positive plus the standing inventory (quoted in `M0-RESULTS.md` §7) — no
record or spec was edited.

**What `M0-RESULTS.md` contains**
- §1 exit-criteria table (M0-DoR §7, 7 rows): rows 1–6 **met** with commands + results + shas
  (181 tests; 1-hour fuzz `34991427 runs in 3601 s`; macOS p95 4.95 / 43.83 ms; VM p95 0.62 /
  2.63 ms; stable-error goldens; fmt/clippy); row 7 met except the record folding, which is the
  research session's step.
- §2 commit map T1–T7; §3 D1–D8 deliverable status.
- §4 seven record-ready decisions for the places the spec was silent (DoR §5), dated
  2026-12-29: **M0-D1** `get --json` envelope; **M0-D2** `tree --json` node + `fs.~` child
  semantics (cap 256, hidden, symlinks not followed, depth default 1); **M0-D3** cold-cache
  measurement method (fresh process, warm page cache, 20 runs, warmup 3, linear-interpolated
  p95 from the JSON export, host load noted); **M0-D4** grammar-subset boundary + hand-written
  RD choice + parser bounds; **M0-D5** absent domain/optional miss/skeleton facets + `bin`
  lazy index + §7.5 dirs; **M0-D6** error surface and exit codes; **M0-D7** golden masks and
  the `.env` fixture.
- §5 what was NOT done (M0-DoR §2 list; side sprint deferred; no GPU) and the **M1 preview**
  (write path: fish/JSON/TOML adapters, planner with anchors, committer metadata copy + CAS,
  snapshots, `@prev`, rollback, `--dry-run`; exit INV1–INV6, INV10 on the fixture corpus, bench
  numbers in `benches/`, a fish `PATH` edit preserves every comment; closes R6, R8, R9, R12 file
  side) plus what M0 hands it.
- §6 eleven open questions/notes for the research session: the `?` ambiguity; R285 action set
  vs §7.2 `~refresh`; bracket postfix `(args)` superset; finite-only floats; `E_NOT_FOUND`
  candidate form inconsistency; M0-DoR "§7.9" → "§17.3" citation fix and the stale root README
  doc links; VM provisioning (apt cargo 1.93.1, no home mount, rustup installed in the VM);
  cold-disk policy if wanted; the lazy `bin` index cost on first `bin.*`; the records to fold
  (the seven M0-D* decisions, T5/T6/T7 notes, possible `built` statuses); D216–D218/protocol 39
  still unfolded (not needed by M0).
- §7 verification run for the file; §8 reproduce.

**State**: M0 is complete on paper — the researcher folds the decisions/notes into records and
then M1 (write path) can be ordered. Nothing left open by the development session.

**Next step**: research session — fold M0-D1…D7 + the notes into records, fix the §7.9 citation
and root README links, then draft the M1 DoR / order.
