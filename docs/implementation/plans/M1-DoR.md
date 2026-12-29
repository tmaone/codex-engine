# M1 — Write path: Definition of Ready

**Milestone:** M1 (Annex D) · **Weeks:** 3 · **Closes:** R6, R8, R9, R12 (file side) ·
**Depends on:** M0 (`a6edc8e`…`5901284`), spec §24.1–24.9, §7.3, §29.1–29.2, §J.1 INV1–INV6/INV10.
**Order chain:** ORD-101 … ORD-109 (T101–T109) + D-fold.

## 1. Outcome

A cell under a writable format can be **changed safely**: adapter plans an anchored patch; `codex-write`
validates it (W1–W7) and commits it (sidecar lock, CAS, temp file + metadata copy, durability,
content-addressed snapshots); `--dry-run` shows the plan without touching disk; `rollback` re-applies
the previous value (and `rollback --file path@hash` restores via three-way merge). Fixture corpus proves
INV1–INV6 and INV10; `benches/M1.md` carries the numbers; a fish `PATH` edit preserves every comment.

## 2. Deliverables

- **D1 `codex-formats` core (T101)** — the §7.3 `Adapter` trait (`id`, `sniff`, `parse`, `plan`,
  `validate`, `capabilities`) and the shared write types: `Op` (§24.1: `Set`, `SetAppend`,
  `SetRemove`, `Rollback`), `Document` (value + CST handle), `Patch` (§24.3: `file`, `base_hash`
  blake3, `anchor` structural `(kind, selector)`, `replace: Range<usize>` derived at commit,
  `replacement: String` exact bytes incl. indentation, `warnings`, `result_hash`), `Warning`
  (`MultiWriter`, …), `Caps { writable, comment_preserving, block_granular, needs_cst }`, error
  mapping onto `codex-proto` `CodexError` (`E_UNSUPPORTED_FORMAT`, `E_VALIDATION`, `E_ANCHOR_GONE`,
  `E_PARSE`, `E_AMBIGUOUS`, `E_UNSUPPORTED_OP`, `E_TOO_LARGE`).
- **D2 JSON adapter (T101)** — `serde_json` with `preserve_order`; key anchors (dotted path of object
  keys / array index); `set` = replace member value, `+=` on array = append element, `-=` = remove
  element; missing-key creation rule defined once here; a JSONC file (comments) is refused
  `E_UNSUPPORTED_FORMAT`, not "fixed"; byte-exact splice of the value, formatting/indent of the rest
  untouched (W3 holds on minified and pretty inputs).
- **D3 TOML adapter (T102)** — `toml_edit 0.25.x`; key/table anchors (`[table]`, dotted keys, arrays
  of tables ≤ v1 scope); set/+=/-= on key values and arrays; missing-key rule; known
  non-preservations (§7.3 V19: dotted-key order, missing trailing newline) detected and reported,
  refuse when W3 would be violated.
- **D4 fish adapter (T103)** — comment- and whitespace-preserving CST; block anchors for
  `variable_assignment` (`set -gx PATH …`, `set -g PATH`), `fish_add_path` line, `function`,
  `abbr`; multiple writers: planner returns all anchors, picks the effective last, emits
  `MultiWriter { others }`, and `E_AMBIGUOUS` with candidates where genuinely ambiguous (§24.3);
  set/+=/-= on list-ish values with exact quoting; creation rule for a missing statement;
  **research gate** at T103: tree-sitter + `tree-sitter-fish 3.6.0` vs. a hand CST for the M1
  statement forms — decide from a short measured spike, record the decision; no reformatting of
  untouched bytes is acceptable under either.
- **D5 gate pipeline & validation (T104)** — steps 1–5 of §24.2 in-process for the CLI: resolve →
  recognize → plan → validate W1–W7 (§24.4: W1 reparse, W2 semantic type-strict, W3 untouched-region
  token diff, W4 per-line endings, W5 BOM/UTF-8, W6 size cap default 4 MB, W7 regular file /
  `nlink ≤ 1` / not device-fifo-socket) → `--dry-run` rendering of the plan; refusal table §24.8 for
  the fs-reachable conditions (`E_PARSE` pre-existing, `E_UNSUPPORTED_FORMAT`, `E_UNSAFE_PATH`
  nlink>1 or escaping symlink, `E_FORBIDDEN` SIP `/usr/bin`, `E_MANAGED` `/nix/store` and Homebrew
  keg, `E_NEEDS_ELEVATION` `/etc`, `/Library`, `/usr/local/etc`, `E_TOO_LARGE`, `E_BUSY`,
  `E_CONFLICT`, `E_ANCHOR_GONE`, `E_SECRET_MASKED` as a stub check).
- **D6 committer (T105)** — §24.5 steps 1–9: sidecar lock file
  `state/run/locks/<blake3(canonical path)>.lock` (`flock`, 250 ms retry, `E_BUSY`); re-read + hash
  CAS (`E_CONFLICT`, §9.4; one re-plan allowed); temp `.<.codex.pid.rand>.tmp` in the same directory
  (`O_RDWR|O_CREAT|O_EXCL|O_NOFOLLOW|O_CLOEXEC`, 0600) with stale-tmp sweep; **metadata copy**
  (Linux: fchown → fchmod → `user.*` xattrs → `system.posix_acl_access` last; macOS: immutable flags
  → `COPYFILE_STAT|COPYFILE_ACL`, xattrs skipping `com.apple.provenance|decmpfs|macl`); durability
  (`F_BARRIERFSYNC` on macOS, `fdatasync` on Linux); snapshots of old and new
  bytes content-addressed in `state/snapshots/`; atomic rename; epoch bump; state root per §29.2
  (`$XDG_STATE_HOME/codex` default, macOS `~/Library/Application Support/codex`, 0700/0600, tests
  override the root). **Safe syscalls only: `rustix` (no `unsafe` in workspace code).**
- **D7 history, `@prev`, rollback (T106)** — `@history` per cell `{epoch, value, agent, ts}`; `@prev`
  ring depth 8 (in-memory + on-disk history file); `rollback <path>` = re-application intent (D20)
  planned against current content, `E_CONFLICT` if the old value no longer fits; `rollback --file
  path@hash` = three-way `merge3(ancestor = post-commit snapshot, ours = pre-commit snapshot,
  theirs = disk now)` followed by full W1–W7 + commit; hunk conflict → `E_CONFLICT`; rollback does
  not undo side effects (stated in CLI help).
- **D8 CLI surface (T107)** — `codex set <cell> = <value>` / `+=` / `-=` (`--dry-run`, `--json`),
  `codex rollback <cell> [-n N]`, `codex rollback --file <path>@<hash>` (`--dry-run`, `--json`);
  error codes on stderr (`CODE: message`, hint lines), stdout empty, exit 1; `--json` result object
  `{status: committed|unchanged|dry-run, cell, old_hash, new_hash, epoch, warnings[]}`; goldens.
- **D9 tests, exit matrix, benches (T108–T109)** — fixture corpus under `tests/fixtures/write/`
  (fish config with comments above/below, `fish_add_path`, `set -gx PATH` twice, a function, an
  abbr, unicode, CRLF file, BOM file, JSON minified+pretty, TOML with comments and dotted keys,
  read-only file, hardlink, symlink out of root, `/nix/store`-shaped path, oversized file > 4 MB);
  INV1, INV2, INV3, INV4, INV10 property tests (proptest); INV5 two-process interleaving with a
  barrier on two keys of one file; INV6 injected external edit → `E_CONFLICT` + file unchanged;
  "fish `PATH` edit preserves every comment" golden; `tests/M1-EXIT.md` maps every INV to its test;
  `benches/M1.md` + harness: **plan+validate ≤ 5 ms p50** (configs < 1 MB), **durable commit ≤ 50 ms
  p50 / ≤ 250 ms p99** (NFR3 round-14), snapshot + rollback timings, hyperfine raw JSON in
  `benches/results/`.

## 3. Out of scope (M1)

Daemon, IPC, `state.db`, grants/`authorize`, Dirty overlay / async coalescing / Read-Your-Writes
(§24.2 steps 3 and 6–8 beyond the single-process synchronous path), §24B Resource/API gate, zsh/bash/
YAML/plist adapters, `codex-lang` evaluator, `codex-elevated`, index/recall, audit hash chain (§19.6),
secret redaction pipeline, creating new files (`fs.x = …` → `E_NOT_WRITABLE`), rename/chmod/chown,
binary plists, whole-file `@write`. The two OPEN-ITEMS spec notes (Q120/Q121) stay open.

## 4. Dependencies to add (all from DEPENDENCIES.md picks unless marked research-gate)

`toml_edit 0.25.x` (write-preserving TOML), `serde_json` with `preserve_order` (already),
`blake3` (already in graph), `rustix 1.1.x` (flock/openat/fchmod/xattr/renameat/fsync — safe
bindings, no unsafe), `diffy 0.5.2` **or** a small 3-way merge (research gate at T106; must handle
hunk conflicts + reparse), `tree-sitter` + `tree-sitter-fish 3.6.0` **or** hand CST (research gate
at T103), `proptest` (already), `hyperfine` (bench host tool). CI must stay green on ubuntu-24.04
(Linux metadata path) and macOS. **No crate outside the §29.1 crate names for production code**:
`codex-formats`, `codex-write`, `codex-cli` (+ `codex-proto` types as needed).

## 5. Risks & decisions that require the order to record a decision

1. **fish CST** — tree-sitter-fish community grammar (`V38`, 3.6.0) vs hand CST for M1 forms; the
   spike is inside T103; decision + measured bytes preserved.
2. **Create-missing-key rule per format** (§24.3 tail) — must be read from the spec and implemented
   identically for each adapter; the rule is a single documented function per adapter.
3. **`PATH` multiple writers in fish** (`fish_add_path` + `set -gx PATH` + `conf.d/`) — effective
   last anchor + `MultiWriter` warning + `E_AMBIGUOUS` (never silently pick).
4. **Metadata copy** — macOS `fcopyfile(COPYFILE_STAT|COPYFILE_ACL)` availability via rustix/libc
   wrapper; Linux xattr ordering; immutable-flag refusal (`E_FORBIDDEN` + `chflags` hint).
5. **Three-way rollback** — `diffy` merge3 vs own: must produce `E_CONFLICT` with the hunk shown and
   the merged bytes must pass W1.
6. **State root in tests** — env override (`CODEX_STATE_DIR`) so tests never touch the real
   `~/Library/Application Support/codex`.
7. **Concurrency** — INV5 with two real `codex set` processes on one file (not threads only);
   INV6 race injection by touching the file between validate and commit (test hook, not production
   flag).
8. **Perf budget** — hyperfine on this host and (optional, if quick) the ubuntu VM: plan+validate
   p50 ≤ 5 ms for < 1 MB configs; commit p50 ≤ 50 ms / p99 ≤ 250 ms.

## 6. Exit criteria (binary, from Annex D)

1. INV1–INV6 and INV10 pass on the fixture corpus (property + fixture tests), each mapped in
   `tests/M1-EXIT.md`.
2. `benches/M1.md` carries the numbers (plan+validate, commit, snapshots, rollback) with raw
   hyperfine JSON.
3. A fish `PATH` edit preserves every comment (golden byte test, `fish_add_path` and `set -gx PATH`
   forms, multi-writer warning).
4. `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test
   --workspace` green; `python3 tools/docs/check.py` no new findings.
5. `codex set … --dry-run` writes nothing (file mtime unchanged) and prints the plan; refusals carry
   §24.8 codes.

## 7. Tasks (kanban `codex-engine`, order chain ORD-101…109)

| task | order | scope | weeks |
|---|---|---|---|
| T101 | ORD-101 | `codex-formats` core + JSON adapter + tests | 0.5 |
| T102 | ORD-102 | TOML adapter (toml_edit) | 0.5 |
| T103 | ORD-103 | fish adapter + CST research-gate + comment-preservation tests | 1 |
| T104 | ORD-104 | gate pipeline + W1–W7 validation + refusals §24.8 + dry-run | 0.5 |
| T105 | ORD-105 | committer §24.5 (lock, CAS, temp, metadata, durability, snapshots) | 1 |
| T106 | ORD-106 | history, `@prev`, rollback (re-apply + three-way `--file`) | 0.5 |
| T107 | ORD-107 | CLI verbs `set` / `rollback` + goldens | 0.5 |
| T108 | ORD-108 | INV1–INV6/INV10 corpus + `tests/M1-EXIT.md` | 0.5 |
| T109 | ORD-109 | benches/M1 + harness | 0.5 |

Total ≈ 3.5 dev-weeks against the 3-week Annex D estimate; the two research gates (fish CST,
three-way merge) are the buffer.
