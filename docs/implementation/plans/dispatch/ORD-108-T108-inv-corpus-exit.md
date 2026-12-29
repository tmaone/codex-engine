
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
