# ORD-007 — T7: fixtures + integration / golden tests (+ M0 exit checklist)

status: queued for the development session · milestone: M0 · refs: M0-DoR D7 + T7 and §7
(exit criteria); R1, R2, R3 (files only), R10, R14, R28

## Goal
The M0 test corpus and the evidence for the exit checklist.

## Scope (allowed paths)
`crates/**/tests/**`, `crates/**/fixtures/**`, `tests/**` (repo fixtures), this order file, one
line in `plans/NEXT-STEPS.md`.

## What to do
- Fixture tree (files, dirs, symlinks, an opaque config file that must NOT be parsed — R3).
- Integration tests: `codex get env.PATH --json`, `codex get env.PATH@type`, `codex tree fs.~ --depth 2`,
  unknown domain (R1: domain exists, absent), missing facet, parse error → stable code + exit 1;
  golden JSON files checked in.
- Map each exit-criterion row of M0-DoR §7 to the test/command that proves it.
- No new production code unless a test exposes a genuine bug (record it).

## Acceptance
fmt / clippy -D warnings / test workspace green; append `## ACK` / `## RESULT`; commit + push `main`.

Executor: the **development** session (formerly implementation), working sequentially in the main checkout on branch `main`; persona per repo `AGENTS.md` (name your principal mode(s) first line); commit + push `main`. Kanban is the ledger only; the researcher verifies and folds.

Env: host macOS arm64, cargo 1.101; ultra GPU job running (do not touch); Lima VMs stopped except when this order says otherwise; colima/dockhand running (do not touch); repo main includes T2 merged (`a6edc8e`) and this order.

## ACK
accepted — 2026-12-29, development session (mode: implement + verify). Scope as written:
`crates/**/tests/**`, `tests/**`, this order file, one line in `plans/NEXT-STEPS.md`; no
production code changed. ACK recorded with RESULT in the same commit.

## RESULT
commit `5901284` on `main` (`test(m0): fixture tree, golden outputs, exit-checklist map (T7,
ORD-007)`); this RESULT rides in the docs commit after it. **No production code changed.**

**Delivered**
- `tests/fixtures/home/` — the fixture HOME: `notes.txt` (11 B), `.env` (35 B, fake opaque file —
  R3), `settings.toml` (37 B, opaque), `a b.txt` (12 B, needs quoting), `docs/readme.md` (15 B),
  `docs/deep/leaf.txt` (5 B, depth 3), symlinks `link-to-notes.txt → notes.txt` and
  `docs-link → docs`, plus `tests/fixtures/README.md` describing it. `tests/fixtures/.gitignore`
  re-includes `home/.env` past the root `.gitignore` secrets rule (the file is fake and must
  stay tracked; verified with `git status` — it is in the commit).
- `tests/fixtures/golden/` — 12 checked-in goldens: `get-env-path.compact.json`,
  `get-env-path.pretty.json`, `get-env-path-type.txt`, `get-env-path-type-desc.json`,
  `get-pkg-absent.json`, `tree-env-depth1.json`, `tree-home-depth2.masked.json`,
  `get-dotenv-desc.json` (absolute path masked as `<home>`), `error-{unknown-domain,no-facet,
  parse,not-found}.txt`.
- `crates/codex-cli/tests/fixtures_golden.rs` — 11 integration/golden tests over a temp copy of
  the fixture home with pinned file mtimes (2023-11-14T22:13:20Z) and a fixed environment
  (`PATH=/fixture/bin:/usr/bin:/bin`, `HOME`/`PWD` = copy):
  `golden_get_env_path_json_compact`, `…_pretty`, `golden_get_env_path_type_text`,
  `golden_get_env_path_facets_batch_json`, `golden_tree_env_depth1_json`,
  `golden_absent_domain_is_a_cell_not_an_error` (R1: `pkg` and `pkg.brew.installed.eza` → kind
  null, desc "absent …", exit 0), `golden_errors_are_stable_stderr_exit_1` (4 goldens, exit 1,
  empty stdout, `tree widget` too), `golden_tree_home_depth2_is_the_fixture_tree` (exact child
  set, file sizes, pinned mtimes, symlinks not followed, depth stops at 2, no `truncated`),
  `golden_get_dotenv_desc_is_metadata_not_content`, `opaque_files_are_not_parsed_or_echoed` (R3:
  content markers never appear in 8 `get`/`tree` outputs; `@size` = 35; `@hash` = blake3 of the
  content only when asked), `r2_cell_path_string_is_identical_across_outputs` (R2: `cell` echoes
  the request string; error quotes the path; tree child = parent + segment).
  `CODEX_UPDATE_GOLDEN=1 cargo test -p codex-cli --test fixtures_golden` regenerates the goldens.
- `tests/M0-EXIT.md` — M0-DoR §7 row → test/command/file map (7 rows) + R1/R2/R3/R10/R14/R28 →
  evidence map. Row 7 ("README + benches + records written") is the only one still open: benches
  done (T6), workspace README + ADR notes + record folding are **D8 / ORD-008**.

**Verification**
- `cargo fmt --all -- --check` clean; `cargo clippy --workspace --all-targets -- -D warnings`
  clean; `cargo test --workspace` green: codex-proto 86 + 7 + 4, codex-graph 44 + 7, codex-cli
  3 + 19 + 11 (fixtures_golden) — 181 tests.
- **1-hour fuzz exit run** (`fuzz/` target `parse`, libFuzzer, `-max_total_time=3600`, single
  process, CPU only):
  `env PATH=/opt/homebrew/opt/rustup/bin:$HOME/.cargo/bin:$PATH RUSTUP_TOOLCHAIN=nightly
  cargo fuzz run parse <scratch-corpus> fuzz/corpus/parse -- -max_total_time=3600
  -print_final_stats=1` →
  `Done 34991427 runs in 3601 second(s)`, `average_exec_per_sec 9717`, `new_units_added 24575`,
  `cov 1898`, `ft 10249`, `peak_rss_mb 614`, exit 0, no artifact (`fuzz/artifacts/parse/` empty);
  the generated corpus went to scratch, the repo corpus stays the 22 seeds.

**Decisions / notes for the researcher**
1. **Masked fields in the tree golden** — every `mtime` is `<mtime>` (file mtimes are asserted
   equal to the pinned 1700000000 separately; symlink mtimes cannot be set with std) and a
   directory node's `size` is `<dir-size>` (APFS 96/128/288 vs ext4 4096). File sizes are exact
   in the golden. `get-dotenv-desc.json` masks the temp home path as `<home>`. Nothing else is
   masked; the rest is byte-exact.
2. **`.env` fixture and `.gitignore`** — the root `.gitignore` ignores `.env`; a nested
   `tests/fixtures/.gitignore` with `!home/.env` re-includes the fake fixture file. An
   alternative (rename to `app.env`) was rejected to keep the R3 scenario literal.
3. **Symlink facts in the golden** — symlink `size` is the link target length (9 for
   `notes.txt`, 4 for `docs`) from `lstat`; `docs-link` has no children; `@desc` is
   `symbolic link → docs`.
4. **CI is `ubuntu-24.04`** — the fixture tests use only std (`File::set_times` since 1.75,
   `std::os::unix::fs::symlink`), sort orders come from the resolvers (not readdir), and the
   masked fields are the only FS-dependent ones; expected to pass on Linux, will be confirmed
   by the CI run on push.
5. Error stderr goldens pin the exact wording incl. `at 1:10` for `env.PATH.` and the
   `hint: did you mean @desc?` line for `@descc`.

**Next step**: ORD-008 (D8 records: workspace README, ADR-style crate-boundary notes, record
folding of T5/T7 notes, R1–R28 ↔ test links from `tests/M0-EXIT.md`). The M0 exit checklist is
complete except row 7.
