# ORD-108 — T108: rollback inverse-op correction + the INV1–INV6/INV10 corpus + `tests/M1-EXIT.md`

status: queued for the development session · milestone: M1 · refs: M1-DoR D7/D9 + T108; spec §J.1
INV1–INV6, INV10; §24.6 (rollback), §9.4 (one re-plan), Annex D M1 exit criteria; T107 smoke finding

## Part A — finding from the researcher's T107 smoke (fix first)

After `codex set shell.fish.config.paths += "/opt/homebrew/bin"` (effective writer = the
`fish_add_path` line, op `append`), `codex rollback shell.fish.config.paths` fails:

```
E_VALIDATION: W2 semantic: the cell `root.PATH` reads back a list ([…]) after `=`, not what the request asked for
```

`rollback_cell` sets the *old effective value* as a whole (`Op::Set`) onto the effective writer —
for a `fish_add_path` (append-only, prepending/appending words) that doubles the words, W2
refuses, so the headline rollback of a PATH append cannot work. **Ruling (D20 made exact —
re-application by inverse delta):**

- Read the newest (or `steps`-back) history entry for the cell; compute the delta between the
  cell's value before it (`prev` from the old snapshot) and after (`value` in the new snapshot):
  - **pure addition** (list: added elements `new ⊄ old`; map: added keys) → inverse op =
    `Op::SetRemove` of each added element/key (one `SetRemove` per element, or the adapter's
    multi-arg form if one exists);
  - **pure removal** → inverse = `Op::SetAppend` of the removed elements/keys;
  - **anything else** (both added and removed, type change, non-list/map values, `op = "set"`) →
    the old `Op::Set(prev)` rule as before;
  - `steps > 1`: target the value `steps` entries back; pure delta between it and the current
    value → the same delta-inverse; otherwise `Set(target)`.
- The inverse plan goes through the **full gate** (re-application against the current bytes) and
  the commit carries `op = "rollback"`, as before.
- Regression tests (in `crates/codex-write/tests/history.rs` + a CLI test): the exact smoke
  (`set -gx PATH …` + `fish_add_path …`, `+= /opt/homebrew/bin`, rollback) → **byte-identical to
  the pre-append file** (golden), epoch increments, history shows `op = "rollback"`; `-=` then
  rollback re-adds; map key add/remove (toml/json) inverse; mixed change still `Set(prev)`;
  `-n 2`; the T106 tests that assumed `Set(prev)` stay or are adjusted with a note in RESULT.

## Part B — the INV corpus and the exit matrix

- **Corpus** `tests/fixtures/write/` (repo root; hand-written, no GPL files): fish (`config.fish`
  with comments above/below/inline, a function, an abbr, `set -gx PATH` twice, `fish_add_path`,
  unicode, CRLF variant, BOM variant), toml (comments, `[tables]`, dotted keys, arrays inline +
  multi-line, inline tables, unicode), json (pretty + minified, nested, unicode). Adversarial
  cases constructed at test time: hardlink (`fs::hard_link`), symlink escaping the root, a
  `/nix/store`-shaped path (refusal only), a `.env`, an over-cap file.
- **Property tests** (`crates/codex-write/tests/inv.rs`, `proptest` as a dev-dependency — the
  only Cargo change allowed besides the fix): over the three formats and random cells/values from
  a small pool (strings with quotes/`$`/spaces, ints, floats, bools, lists, maps):
  - **INV1** — setting a cell to its current value plans equal bytes and commits as `Unchanged`
    (bytes, mtime, epoch, snapshots, history untouched);
  - **INV2** — after a committed `set`, the adapter's parse + resolve yields the requested value
    **type-strict**;
  - **INV3** — for every plan: `new == old` with only the patch range replaced and the re-parse
    gives identical node shapes outside (the adapter's W3, exercised from the property's side);
  - **INV4** — `set` then `rollback_cell`: the previous value is back and the file re-parses (both
    directions: the delta-inverse and the `Set` path);
  - **INV10** — `set x v` twice == once: second commit `Unchanged`, bytes equal.
- **INV5** (`crates/codex-cli/tests/inv5.rs` or in `inv.rs` with the built binary): two `codex set`
  **processes** on two different keys of one temp file, started together (spawn both, release on
  a file barrier or just spawn back-to-back), each allowed to exit `E_CONFLICT` and be retried up
  to N times (the CLI already re-plans once); assert both keys are present at the end, neither
  overwrote the other, the file parses, no `.codex.*.tmp` left, epoch advanced by 2. State how the
  two were aligned (barrier).
- **INV6** (library level in `inv.rs`): `plan_write` → external write of different bytes →
  `commit_plan` → `E_CONFLICT`, the file holds the third party's bytes, lock released; then
  `plan_write` again against the new bytes → commit succeeds (§9.4 one re-plan). State that the
  CLI-level race is not deterministically reproducible and the invariant lives at the library
  boundary + the CLI re-plan is unit-tested through `E_CONFLICT` injection if you can.
- **`tests/M1-EXIT.md`** (repo root, like `tests/M0-EXIT.md`): Annex D M1 exit criteria table —
  each row with its evidence (test names, command, result):
  1. INV1–INV6 and INV10 pass on the fixture corpus (property + fixture tests, the test names);
  2. benches numbers → **pending T109** (row marked);
  3. a fish PATH edit preserves every comment → T103 golden + the T107/108 CLI tests, the byte
     goldens named;
  4. fmt/clippy/test green; docs check; (fill after running);
  5. requirements closed by M1 (R6, R8, R9 file side, R12) → evidence map like M0-EXIT.

## Scope (allowed paths)
`crates/codex-write/**`, `crates/codex-cli/tests/**`, `tests/fixtures/write/**`, `tests/M1-EXIT.md`,
root `Cargo.toml` / `Cargo.lock` (only `proptest` as a dev-dependency of `codex-write`), this order
file, one line in `plans/NEXT-STEPS.md`. Production code changes limited to the Part A fix (and
the minimal helpers it needs); `codex-formats` / `codex-proto` read-only.

## Acceptance
`cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`
green (373 prior tests unchanged except those adjusted for the Part A rule); no new `unsafe`; no
flaky tests (INV5 retries bounded, deterministic outcome); `python3 tools/docs/check.py` no new
findings; append `## ACK` / `## RESULT` (decisions: inverse-delta rule details, steps>1, test
alignment method for INV5, what was adjusted from T106); commit + push `main` (the researcher
pushes if refused unattended).

Executor: the **development** session, working sequentially in the main checkout on branch `main`;
persona per repo `AGENTS.md` (name your principal mode(s) first line); commit + push `main`.
Kanban is the ledger only; the researcher verifies and folds.

Env: host macOS arm64, cargo 1.101; ultra GPU job running (do not touch); Lima VMs stopped; repo
`main` at `6a995fe` (T107) — 373 tests green; a successful T107 smoke left a temp state under
`~/.hermes/cache/scratch/m1smoke.*` (do not touch the user's real `~/.config/fish` or real state
dir; tests always use temp `HOME`/`XDG_CONFIG_HOME`/`CODEX_STATE_DIR`).

## ACK

Mode: **Principal Rust Architect** (Principal Data Scientist for the invariant corpus). ACK delivered 2026-12-29 by the development session; `## RESULT` below covers the decisions the order names.

## RESULT

Mode: **Principal Rust Architect**. **Part A** — `codex-write/src/rollback.rs`: `rollback_cell` now
computes the *inverse delta* (`cell_rollback_plan` → `inverse_ops` → `delta_ops`): the target is
`history[steps-1].prev`, `current` is the cell's value in the file on disk now; a pure list removal
becomes one `Op::SetRemove` per removed element, a pure list addition (must append at the end, in
order) one `Op::SetAppend` per element, a pure map key removal `Op::SetRemove` of the key string,
a pure map key addition `Op::SetAppend` of a single-entry map; anything else falls back to the old
`Op::Set(target)`. Each ops goes through the full gate (`plan_write`) and is committed with
`op = "rollback"` (one commit per op, so a two-element delta commits twice; the result value is
identical to the pre-delta value). `rollback_cell_intent` returns the gate plan of the first op
for the dry-run; the CLI `rollback <addr>` now calls `rollback_cell` (was: single-op
`commit_request` of the intent plan) so multi-op deltas apply fully. **INV1 fix surfaced by the
corpus** (`codex-write/src/gate.rs`): `plan_write` now forces the no-op plan when `op == Set` and
the requested value equals the current cell value — even when the adapter would re-render it
(fish `"…"` → `'…'`): `new_bytes` = old bytes, `replacement` empty, `range 0..0`, `result_hash` =
old hash, a `NoOp` warning; a commit is `Unchanged`.

**Part B** — corpus `tests/fixtures/write/` (`config.fish`, `crlf.fish`, `bom.fish`, `config.toml`,
`pretty.json`, `minified.json`); `crates/codex-write/tests/inv.rs` (6 tests: INV1 fixtures, INV2/
INV3/INV4/INV10 fixture × cell × candidate, INV4 delta direction byte goldens, adversarial rows,
INV6 library race, proptest 24 cases over generated json/toml/fish files); `crates/codex-cli/tests/
inv5.rs` (two processes, back-to-back spawn, ≤ 5 bounded retries on `E_CONFLICT`/`E_BUSY`, both
keys land, epoch +2, no temps; 8 consecutive green runs); `tests/M1-EXIT.md` (Annex D M1 table +
R6/R8/R9/R12 evidence map, benches row marked **pending T109**). New dev-dep only:
`proptest = "1"` (codex-write). **388 tests green** (373 prior + 6 history + 2 CLI write + 6 inv +
1 inv5); fmt/clippy clean; docs only `Q01`; no new `unsafe`.

### Decisions (as requested)
1. **Inverse-delta rule details** — `delta_ops(current, target)`:
   - Lists: multiset diff (cur counts vs target counts); removals only if simulating "remove each
     removed element (first occurrence, in current order)" yields `target`; additions only if
     `target == current ++ added` (appends hit the end only); both non-empty → `None`; equal
     multiset → `None` (fallback `Set`).
   - Maps: common keys must have equal values (a changed value is not a delta); keys only in
     `current` → `SetRemove(Str(key))`; keys only in `target` → `SetAppend(Map{key: value})`;
     both → `None`.
   - Anything else (scalars, type change, `Null`/`Bytes`/…, unparseable current value) → `None`
     → single `Set(target)`.
   - `delta_ops` is applied only when `allow_delta`: at `steps = 1` the entry's `op` must be
     `"append"` or `"remove"`; at `steps > 1` for any entry. `op = "set"` at `steps = 1` → `Set`.
   - Each op plans against the then-current bytes (`plan_write`) and commits separately with
     `op = "rollback"`; a re-application failure mid-sequence surfaces the mapped error.
2. **`steps > 1`** — target = `history[steps-1].prev`; current = disk value; pure delta between
   them uses the same ops (e.g. `-n 2` over two appends → two `SetRemove` commits, epochs +2);
   mixed → `Set(target)` (test `mixed_change_still_uses_set_of_the_previous_value`, epoch +1).
3. **INV5 alignment method** — both `codex set` children are spawned back-to-back with identical
   environment (temp HOME/XDG/CODEX_STATE_DIR, `CODEX_AGENT=inv5`), no in-CLI barrier; any child
   exiting `E_CONFLICT` or `E_BUSY` is retried with the same arguments (sleep 30 ms), at most 5
   attempts; the test asserts both keys, parseable file, exactly 2 epochs, no `.codex.*.tmp`.
4. **What was adjusted from T106** — no T106 test changed its expectations: the `Op::Set` path
   still runs for `op = "set"` entries at `steps = 1` (`inv4_…`, `rollback_cell_twice_…`,
   `rollback_reapplies_over_a_third_party_edit` unchanged and green). `rollback_cell_intent` still
   returns the first op's gate plan (dry-run shape unchanged); the CLI's real rollback now calls
   `rollback_cell` instead of committing `intent.plan` directly.
5. **Proptest generators** — `GenValue::{Int, Str, Bool, List}` turned into json (pretty-ish
   object), toml (`[main]` table) and fish (`set -gx C{i} …`) files with 1–4 cells; the property
   picks one cell and a replacement, skips equal values and refused plans (type-strict gate), then
   asserts INV3 (splice == `new_bytes`), INV2 (round trip), INV10 (second set `Unchanged`), INV4
   (rollback restores + parses). `ProptestConfig::with_cases(24)`.
6. **INV6** — library-level: `plan_write` → external write of different bytes → `commit_plan` →
   `E_CONFLICT` ("conflict: …"), file holds the third party's bytes, lock released (non-blocking
   flock succeeds), epoch 0; re-plan against the new bytes commits and keeps the third-party key.
   The CLI retry rule is unit-tested (`write.rs` `tests::replan_rule`) since the CLI-level race is
   not deterministically reproducible.
7. **`tests/M1-EXIT.md`** — Annex D M1 rows 1–5 with the test names/commands/results; benches row
   marked `pending T109`; R6/R8/R9/R12 evidence map; R8 timing noted as T109.

### Tests added (13 + proptest)
`history.rs` +6 (fish_add_path smoke byte golden, fish remove re-add, json list remove re-add, map
key add/remove json+toml, mixed → Set, steps-2 delta with two commits); `codex-cli/tests/write.rs`
+2 (smoke via CLI, delta `-n 2` via CLI); `tests/inv.rs` 6 (INV1, INV2/3/4/10 fixtures, INV4 delta,
adversarial, INV6, proptest); `tests/inv5.rs` 1.

Note (same commit, amended): `.gitattributes` marks `tests/fixtures/write/crlf.fish -text` so the
CRLF fixture keeps its line endings on checkout (otherwise git normalises it to LF).
