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
