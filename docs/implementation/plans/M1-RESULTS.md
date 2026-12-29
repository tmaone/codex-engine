# M1 — Write path: results and research sign-off

**Milestone:** M1 (Annex D) · **Closed:** 2026-12-30 · **Sign-off:** researcher ·
**Orders:** ORD-101 … ORD-109 (development session, on `main`) ·
**Records folded:** D226–D232, Q122–Q123 · **Tests:** 388 green (macOS host and
`codex-ubuntu-26.04` VM) · **DoR:** `M1-DoR.md`

## 1. Verdict

M1 is met: a real `codex set` / `codex rollback` writes a fish `PATH` (or a TOML/JSON cell)
through the anchored gate and the §24.5 commit sequence without touching a byte outside the patch,
rollback restores the previous value byte-identically (inverse delta), the fixture corpus proves
INV1–INV6 and INV10, and the numbers clear NFR3 at config sizes on both hosts. One measured
limitation is recorded rather than hidden: gate time for configs larger than ~60 KB exceeds the
5 ms budget (tree-sitter passes) — OPEN-ITEMS.

## 2. Exit criteria (Annex D M1) → evidence

| # | criterion | evidence | state |
|---|---|---|---|
| 1 | INV1–INV6 and INV10 pass on the fixture corpus | `codex-write` `tests/inv.rs` (INV1, INV2/3/4/10 over `tests/fixtures/write/` × cell × candidate, INV4 delta byte goldens, INV6 library race, proptest 24 generated files), `codex-cli` `tests/inv5.rs` (two `codex set` processes on two keys, bounded retries, both land, epoch +2, no temp); 388 tests; also 388 green on the Linux VM | ✅ |
| 2 | bench numbers in `benches/` | `benches/M1.md` + harness (`m1_bench.sh`, `m1_prep.sh`, `m1_summary.py`) + raw JSON `benches/results/m1-{macos,linux}-*.json`; `bench_gate` example | ✅ (with the stress-size note) |
| 3 | a fish `PATH` edit preserves every comment | `fish_adapter.rs` golden (T103), CLI goldens (T107), the researcher's temp-HOME smoke (append → comment lines untouched), T108 rollback round-trip **byte-identical** | ✅ |
| 4 | fmt/clippy/test green; docs check clean | `cargo fmt --all -- --check` clean; `cargo clippy --workspace --all-targets -- -D warnings` clean; `cargo test --workspace` 388 passed / 0 failed (macOS + VM); `tools/docs/check.py` only the known `Q01` false positive | ✅ |
| 5 | requirements closed by M1 | below | ✅ |

### Numbers that matter (NFR3)

| measure | budget | host (macOS, GPU job running, load 5.5–7.7) | VM (ubuntu-26.04) |
|---|---|---|---|
| in-process `plan_write` (gate) p50, config size | ≤ 5 ms | fish 619 B **0.52 ms**; toml 496 B 0.13 ms; json 306 B 0.06 ms | 0.39 / 0.08 / 0.02 ms |
| durable `codex set` commit p50 / p99 (CLI, one process) | ≤ 50 / ≤ 250 ms | fish 41.4 / 52.5 ms; toml 38.6 / 52.3; json 40.1 / 47.0 | 0.70–1.20 / 1.13–1.61 ms |
| `codex rollback <cell>` p50 | — | 24.3 ms | 1.6 ms |
| `codex rollback --file …@…` p50 | — | 38.5 ms | 0.77 ms |

**Recorded miss (measured, not hidden):** gate p50 for **stress sizes** is over the 5 ms budget —
fish 89 KB 251 ms, fish 939 KB 2.00 s, toml 63 KB 187 ms, json 83 KB 179 ms (same shape on the
VM). Cause measured: two full tree-sitter passes per fish plan (parse old + re-parse validate) and
no per-plan AST cache; §24.2 words the budget "for config files under 1 MB", so this is a real
open item for a later pass (one-pass validation / cached parse), not a reason to move the budget
(OPEN-ITEMS, `benches/M1.md` §"Stress sizes").

## 3. What was built (deliverables D1–D9)

| D | deliverable | task | state |
|---|---|---|---|
| D1 | `codex-formats` core: §7.3 `Adapter` trait, `Op`/`Anchor`/`Patch`/`Warning`/`Caps`/`Document` (CST-lite), `ErrorCode`/`Coded(ErrorPayload)` | T101 | done |
| D2 | JSON adapter (`serde_json` preserve_order; CST-lite; byte-exact splice; missing-key rule; JSONC refused) | T101 | done |
| D3 | TOML adapter (`toml_edit 0.25`; quote-style retention; missing key/table rule; V19 refusals; datetimes as strings) | T102 | done |
| D4 | fish adapter (`tree-sitter 0.27` + `tree-sitter-fish 3.6.0`, tolerant-outer 1428/1445 clean; set/fish_add_path/function/abbr; multi-writer; quoting; creation) | T103 | done |
| D5 | `codex-write` gate: read-only `plan_write` (resolve/containment/W7, §24.8 refusals, registry, plan+validate incl. request W2, dry-run text/JSON) | T104 | done |
| D6 | committer §24.5 steps 1–9 (lock, CAS, temp+sweep, metadata, durability, snapshots old+new, renameat, verify `overwritten_by_other`, epoch+history) | T105 | done |
| D7 | history/`@prev` (ring 8 + log/snapshots), `rollback_cell` (inverse delta, D20), `rollback_file` (diffy merge3, E_CONFLICT hunk / E_VALIDATION reparse) | T106 + T108 A | done |
| D8 | CLI `codex set` / `codex rollback` (`--dry-run`, `--json`, `--break-link`, one re-plan, addresses, goldens) | T107 | done |
| D9 | INV corpus, proptest, INV5 two-process, `tests/M1-EXIT.md`; `benches/M1.md` + harness + Linux run | T108, T109 | done |

### Commit map

T101 `75e0652` (core + JSON + `Coded`) · T102 `1b785c4` (TOML + shared validate/resolve) ·
T103 `ed00c07` (fish) · T104 `3867829` (gate) · T105 `34bcd5c` (committer) ·
T106 `03fdaa8` (history/rollback) · T107 `6a995fe` (CLI) · T108 `e75f658` (inverse-delta fix,
INV corpus, M1-EXIT) · T109 `efb807c` (benches, fish O(n²) fixes, Linux run).

## 4. Requirements closed by M1 → evidence

- **R6** — anchored replacement only: adapters + gate byte goldens, W3 splice identity, CLI smoke.
- **R8 (file side)** — synchronous plan/validate in-process ≤ 5 ms at config size; durable commit
  ≤ 50 ms p50 / ≤ 250 ms p99 (numbers above); the async/daemon part of R8 is not M1.
- **R9** — `@prev` ring 8 + history file; `rollback` re-applies by inverse delta; `rollback --file`
  three-way; INV4.
- **R12** — adding a format = one adapter implementing §7.3 (JSON → TOML → fish needed nothing
  else); adding a binary to `$PATH` needs no code (M0 graph).

## 5. Findings & corrections made during verification

- **The error-model ruling (T101)**: the order had invented `E_UNSUPPORTED_OP`; the dev was right,
  answered in ORD-101 `## Answer` — `ErrorCode` is the catalogue, `CodexError::Coded(ErrorPayload)`
  added as the one additive proto change (D226).
- **T107 smoke caught `rollback_cell`**: re-applying the old effective `PATH` with `Op::Set` onto
  the append-only `fish_add_path` line doubled the words and failed W2; fixed in T108 by the
  **inverse-delta** rule (D231) — re-smoke: byte-identical original, epoch 2.
- **INV1 bug surfaced by the corpus** (T108): a `Set` to the current value could re-render quoting
  in fish; `plan_write` now forces the no-op plan → `Unchanged`.
- **T109** hit the dev turn's iteration budget after 1 h 20 m with the work done but uncommitted;
  resumed for the bookkeeping; the dev had created a second ORD-108 file — merged back.
- **The `E_CONFLICT_POST_COMMIT` gap** (§24.5 step 8 names a code absent from §17.3) → Q122;
  **`shell.fish.config.paths`** alias vs `PATH` → Q123.
- **Push**: the dev's unattended `git push` is refused; the researcher pushes (all commits are on
  `origin/main`).

## 6. Deferred / open (also in `OPEN-ITEMS.md`)

- Gate time for configs > ~60 KB exceeds 5 ms (measured above) — one-pass validation / cached
  parse, or revisit the §24.2 wording.
- `E_CONFLICT_POST_COMMIT` (Q122); canonical `shell.fish.config` cell naming (Q123).
- Step-9 daemon parts of §24.5 (own_writes, invalidation, index delta, audit, events).
- Snapshot `clonefile`/`FICLONE` and `.zst` fast paths; Linux `system.posix_acl_access` only
  tested where the platform allowed.
- `E_BUSY` retry interval hint is a fixed 60 ms constant; the daemon's coalescing window is M4.
- The Mac prefs/cfprefsd and brew-keg refusal rows are classifier-tested only (no real target
  touched), as the order demanded.

## 7. Next

**M1.5 — language core** (Annex D: parser, AST, evaluator with 32 MiB heap / step / depth limits,
canonical writer; §8 expression-oracle table, INV11, script pass report, 1 h fuzz):
`M1.5-DoR.md` written at its opening, first order ORD-110.
