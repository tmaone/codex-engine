# M0 — Results (ORD-008, M0-DoR D8)

**Milestone M0 — Addressable core.** Closed on evidence 2026-12-29, `main` at T7 (`7f2881f`).
Requirements closed by M0: **R1, R2, R3 (files only), R10, R14, R28** (Annex D).
Crate state: `crates/codex-proto`, `crates/codex-graph`, `crates/codex-cli` (bin `codex`), CI
(`.github/workflows/ci.yml`, `ubuntu-24.04`), `fuzz/` (cargo-fuzz target `parse`), `benches/`
(`M0.md` + `results/`), `tests/` (`M0-EXIT.md`, `fixtures/home`, `fixtures/golden`).

## 1. Exit criteria (M0-DoR §7) — sign-off

| # | criterion | status | evidence |
|---|---|---|---|
| 1 | `cargo test` green: unit + integration + golden JSON; parser fuzz target runs 1 h without a panic | **met** | `cargo test --workspace` → 181 tests pass: `codex-proto` 86 unit + 7 proptest (`tests/parser_props.rs`) + 4 regression (`tests/parser_regressions.rs`); `codex-graph` 44 unit + 7 host (`tests/host.rs`); `codex-cli` 3 unit + 19 (`tests/cli.rs`) + 11 golden (`tests/fixtures_golden.rs`), 12 goldens in `tests/fixtures/golden/`; 1-hour fuzz run: `Done 34991427 runs in 3601 second(s)`, 9,717 exec/s, cov 1898, no artifact (`ORD-007` RESULT) |
| 2 | `codex get env.PATH --json` returns valid JSON with value + facets on macOS and ubuntu-26.04 | **met** | goldens `get-env-path.compact.json` / `.pretty.json` + `get-env-path-type-desc.json`; `tests/cli.rs::get_env_path_json_compact_golden`, `host_smoke_get_and_depth_2_tree`; host run `benches/results/macos-get-env-path.json`; same command in the `codex-ubuntu-26.04` VM `benches/results/linux-get-env-path.json`; Linux build in CI |
| 3 | `codex tree fs.~ --depth 2` returns the home tree (≤ 2 levels, truncated marker when capped) | **met** | golden `tree-home-depth2.masked.json` + `fixtures_golden::golden_tree_home_depth2_is_the_fixture_tree` (exact child set, sizes, fixed mtimes, symlinks not followed, depth stops at 2); cap: `tests/cli.rs::tree_caps_a_large_listing_and_marks_it_truncated` (256 of 259, `truncated: true`, `… truncated` line); host + VM runs in `benches/M0.md` |
| 4 | both commands ≤ 80 ms p95 cold on macOS (this host) and ubuntu-26.04 VM (`benches/M0.md`) | **met** | macOS p95 **4.95 ms** (`get`) / **43.83 ms** (`tree`); Ubuntu 26.04 VM p95 **0.62 ms** / **2.63 ms** (budget 80 ms; `benches/results/{macos,linux}-*.json`, method in `benches/M0.md`) |
| 5 | unknown domain / missing facet / parse error → stable error code, exit 1, no panic | **met** | `fixtures_golden::golden_errors_are_stable_stderr_exit_1` with goldens `error-{unknown-domain,no-facet,parse,not-found}.txt` (`E_UNKNOWN_DOMAIN`, `E_NO_FACET`+hint, `E_PARSE`+`at 1:10`, `E_NOT_FOUND`), exit 1, stdout empty; `tests/cli.rs::errors_are_stable_codes_on_stderr_exit_1`; never-panic: proptest `arbitrary_text_never_panics_…` + fuzz (10-min at T5, 1-hour at T7) |
| 6 | `cargo clippy -- -D warnings`, `cargo fmt --check` clean | **met** | CI runs `fmt --check`, `clippy --workspace --all-targets -- -D warnings`, `test`, `build`; locally clean at T1–T8 |
| 7 | README + benches + records written | **met** | `benches/M0.md` (T6) ✅; `tests/M0-EXIT.md` maps §7 + R1/R2/R3/R10/R14/R28 to tests ✅; workspace `README.md` ✅; record folding done by the research session 2026-12-29: §4 → **D219–D225**, T5 notes → **Q120–Q121** (`records/dec`, `records/q`) |

Requirement → test map: `tests/M0-EXIT.md` § "Requirements closed by M0 → evidence".

## 2. Commits (code + docs per task)

| task | code | docs (RESULT + next-steps) |
|---|---|---|
| T1 workspace + CI | `3957a03` | in the same commit |
| T2 `codex-proto` | `fb4be34` (merged `a6edc8e`) | `b6c16a2` |
| T3 `codex-graph` | `fa8f6bf` | `947ab8a` |
| T4 `codex-cli` | `a7318f2` | `cd82af2` |
| T5 parser + fuzz | `67562ef` | `2e636f7` |
| T6 benches + lazy `bin` index | `b2b36fe` + `cabbfd0` | `adc34ce` |
| T7 fixtures + golden + exit map | `5901284` | `7f2881f` |

## 3. Deliverables (M0-DoR §1) — status

| # | deliverable | status | note |
|---|---|---|---|
| D1 | workspace, CI, `codex` bin | done | 3 crates; edition 2024, `rust-version = "1.101"`, workspace lints `unsafe_code` deny, `unreachable_pub`, clippy `all` warn / `dbg_macro`/`todo`/`unimplemented` deny |
| D2 | `codex-proto` values/cells/facets/epoch/errors + parser | done | 20 facets (§7.4), `FacetEntry::{Value, Null(NullReason)}`, `CodexError` codes (§17.3), `Cell.kind: Option<CellKind>` for absent/optional |
| D3 | `codex-graph` resolvers + mounts + epochs | done | 16-domain registry: `env`, `fs`, `bin` provided; 13 absent (R1). `bin` index is lazy (`OnceLock`); resolvers never read file content (hash only on request), never spawn |
| D4 | `codex-cli` `get`/`tree` | done | `get <cell>[@facet,…] [--json [--pretty]]`, `tree <cell> [--depth N] [--json [--pretty]]`, `--version`, `--help` |
| D5 | grammar parser subset + fuzz | done | hand-written RD parser kept; proptest + regressions; `fuzz/` target `parse` with 22-seed corpus |
| D6 | benches + cold-start harness | done | `benches/m0_bench.sh`, `pcts.py`, `M0.md`; hyperfine 2.0.0 host / 1.19.0 VM |
| D7 | fixtures + tests | done | `tests/fixtures/home` + 12 goldens + 11 tests + `tests/M0-EXIT.md` |
| D8 | results + records | done | this file; records folded 2026-12-29: §4 → D219–D225, open notes → Q120–Q121 |

## 4. Decisions taken where the spec was silent (DoR §5) — record-ready

Each paragraph is written to be folded as a record (status `agreed`, date 2026-12-29). Folded by
the research session 2026-12-29 as **D219–D225**; the two open notes below as **Q120–Q121** (status
`open`). Rationale is in the same paragraph.

**M0-D1 · `get --json` envelope.** `codex get <cell> --json` prints one JSON object with sorted
keys `cell`, `epoch`, `facets`, `kind`, `type`, `value`: `cell` is the cell path as written,
`kind` the `@kind` string or `null` (absent domain), `type` the cell's type label, `epoch` the
graph epoch, `value` the value in the §7.1 wire JSON (a path is `{"$path": "…"}`, a list of
paths a list of those), `facets` holds **only the requested facets** (default `@value`), each as
its value or `null`. A null facet is `null` and its R10 reason is added as `facets.desc` unless
`desc` was itself requested; an absent cell's reason (`absent: domain … (R1)`) rides there too.
Text mode prints the value (lists one item per line; a null facet `null (reason)`; several
facets `@name: value` lines). `--pretty` is 2-space `serde_json::to_string_pretty`. Rationale:
§7.1 defines the value JSON but no envelope; the four T4 fields (`cell`, `kind`, `value`,
`epoch`) plus `type` and `facets` are what D4 names; sorted keys make output byte-comparable.

**M0-D2 · `tree --json` node and `fs.~` child semantics.** Each node is a sorted-key object
`cell`, `children` (always an array; `[]` at the depth limit or for leaves), `epoch`, `kind`,
`mtime`/`size` only when the resolver has them, `truncated: true` only when capped, at most
**256 children per listing** (`CHILD_CAP`) with the resolver's full count kept for the text
marker `… truncated (N of M children)`; `--depth` defaults to 1, `0` = the node alone; children
are sorted by the canonical cell-path string. `fs.~` children: every directory entry including
hidden names, `lstat` only — symlinks are `kind: file` with `@size` = link-target length,
`@desc` `symbolic link → <target>` and no children (directories behind a symlink are not
listed); an entry that vanishes between readdir and lstat is skipped; non-UTF-8 names are
skipped (no cell path). `tree` takes a path only (`parse_path`): a facet in `tree` is
`E_PARSE`. Rationale: DoR §5 risk 1 asked these be decided in T4; the cap protects a listing on
a 5,000-entry directory (Annex I.2 children target) and is visible in both outputs.

**M0-D3 · Cold-start measurement method.** Cold means a **fresh process per sample** executed
directly by hyperfine (no shell), 20 measured runs after 3 warmup runs; the OS page cache is
warm after warmup and process spawn is included; caches were not dropped (needs root on macOS;
Lima has no simple knob). p50/p95 are linear interpolation between closest ranks over the 20
sorted samples, computed from hyperfine's JSON export (`--export-json`), not from hyperfine's
summary. Budget reading: Annex I.2 "daemon cold → first `resolve env.PATH` ≤ 80 ms p50" is the
target quoted by the M0 exit criterion; this bench measures the CLI process end-to-end
(`benches/M0.md`). Host not idle (ultra job load ~6) → numbers pessimistic; the VM was idle.
A same-tree 1000-file fixture is reported beside the two budget commands because the two hosts'
`$HOME`s differ (739 vs 160 lines at depth 2). Rationale: DoR §5 risk 3 (warm/cold cache);
reproducible with `benches/m0_bench.sh` + `pcts.py`.

**M0-D4 · Grammar-subset boundary and parser shape.** M0 parses the §7.2 path grammar with
`~` after `.` (home), numeric indices incl. negative, `[lo..hi]` half-open ranges, `[*]`,
`(args)` call slots and the `.(args)` shorthand, quoted keys and facet selectors (`@"a:b"`),
string escapes `\" \\ \n \r \t \0 \u{…}`, literal arguments (numbers, strings, `true`/`false`/
`null`, list, map, cell path), `~action[(args)]` postfixes over the closed R285 action set
`{verify, on_fail, dry_run, undo}`, and `?`. **Not parsed in M0** (M1.5 `codex-lang`):
statements, pipelines `|>`, comparisons, `{…}` interpolation, fenced/raw strings, glob literals
`'…'`, env-overlay `ENV_IDENT[=expr]`, bare env reads, glyph aliases. **Choice:** hand-written
recursive-descent parser (fused lexer; no `logos`/`winnow`) because the surface is
context-sensitive (`~`, `-`, `@`), every node/error needs an exact `Span` with `line:col`, and
no new dependency is needed. **Bounds:** nesting depth ≤ 64 (deeper → `E_PARSE`, not stack
overflow); float literals must be finite (`1e999` → `E_PARSE`); a bracket postfix accepts
`(args)`/`?` (`z[*](x)?`) as a superset of §8.2's postfix list because the AST/writer already
allowed it. `?` after a bare path segment is the **segment's** `?` (§7.2 `cellpath := root {
"." segment [ "?" ] }`); an expression-level `?` is only distinguishable after a facet/action
or on a root. Rationale: DoR §5 risk 4 (no second grammar — same AST for M1.5).

**M0-D5 · Absent domain, optional miss, skeleton facets.** A domain with no provider resolves
to a cell with `kind: null`, `value: null` and `facets.desc` = `absent: domain `<name>` has no
provider on this machine (R1)`; any subpath under it resolves the same way (never
`E_NOT_FOUND`) — R1. An optional segment (`fs.~.missing?`) resolves to a null cell with a
reason rather than an error. A facet that cannot be computed is `null` with its reason under
`desc` (R10) — e.g. `@hash` on an env var is `not computed: an environment variable has no
file bytes`; `@hash` is computed (blake3, first 16 hex chars) only on request, never in the
skeleton. The `env` resolver exposes `@source = "daemon"`, `@stale_after = 3`, `@tier = 2`,
`@hash = null`; `$PATH` is `List[Path]` split on the platform separator; `/etc/shells` is read
line-wise skipping `#` comments and blanks for `login_shells()`. The `bin` resolver scans
`$PATH` plus `/opt/homebrew/bin` and `/usr/local/bin` when absent (§7.5), canonical-dedupes
directories, first hit wins, indexes `+x` regular files (symlinks followed) and **executes
nothing**; the index is built lazily on first `bin.*` use (it cost ~20 ms at cold start
otherwise, `ORD-006`). Rationale: R1, R10, R14 and §7.5.

**M0-D6 · Error surface.** Errors are CodexError codes per §17.3 on **stderr** as
`CODE: message` followed by optional `  at line:col` (parse span), `  hint: …` (nearest facet,
`did you mean @desc?`), `  candidates: …` (edit distance ≤ 2, up to 5), `  path: …` when the
message does not name the cell; **stdout is empty and exit code is 1**. `E_PARSE`,
`E_UNKNOWN_DOMAIN`, `E_NOT_FOUND`, `E_NO_FACET`, `E_NOT_MOUNTED`, `E_AMBIGUOUS` exist in the
proto type; M0 produces the first four. clap's own usage errors (unknown flag, missing
subcommand) keep clap's exit code 2 — they are not typed errors; `--help`/`--version` exit 0
(`codex 0.0.1`). Rationale: §17.3 catalogue; one code per failure, stable wording pinned by
stderr goldens.

**M0-D7 · Frozen test goldens (masks).** `tests/fixtures/golden/tree-home-depth2.masked.json`
masks every `mtime` as `<mtime>` (file mtimes are pinned to 1700000000 in the temp copy and
asserted separately; symlink mtimes cannot be set with std) and a directory's `size` as
`<dir-size>` (APFS vs ext4). `get-dotenv-desc.json` masks the temp home path as `<home>`. File
sizes and all other bytes are exact. The fixture `.env` is a fake file re-included past the
repo `.gitignore` via `tests/fixtures/.gitignore`. Rationale: goldens must pass on macOS and
`ubuntu-24.04` CI.

## 5. What was NOT done / next (M1 preview)

Out of M0 by scope (M0-DoR §2): daemon, IPC, watchers/coherence, write path, `codex-lang`
evaluator, discovery/index, TUI, package/config resolvers, history/`@prev`, `@ops` execution,
MCP, multicall verbs beyond `get`/`tree`, secret scrubbing. The side sprint (S1–S7, language
capture) stays deferred (GPU lease busy). No GPU work was done and the ultra job was not
touched.

**M1 — Write path (Annex D, 3 weeks, closes R6, R8, R9, R12 file side).** Work: fish/JSON/TOML
adapters, planner with anchors, committer (metadata copy, CAS), snapshots, `@prev`, rollback,
`--dry-run`. Exit criterion: INV1–INV6, INV10 pass on the fixture corpus; bench numbers in
`benches/`; a fish `PATH` edit preserves every comment. M0 gives it: the §7.2/§8 AST to
extend, the `Cell`/facet model with `FacetMap`, the `Resolver` trait and `Graph` registry, the
error envelope, the fixture home, the golden pattern, the hyperfine harness, and the
`Span`-carrying parser. The M1 planning order (DoR, dispatch) is the research session's next
step; nothing in crates/ assumes a particular write design beyond §29.4 (temp file + rename,
durability) named in the DoR.

## 6. Open questions / notes for the research session

1. **`?` ambiguity (§7.2)** — `expr := cellpath { facet } [ "?" ]` and `cellpath := root {
   "." segment [ "?" ] }` share the token: `env.PATH?` parses as the last segment's `?`, so an
   expression-level `?` on a bare path is inexpressible in the canonical writer (it only
   round-trips after a facet/action or on a root). Needs a rule or a clarification record;
   `codex-proto`'s proptest excludes that one shape.
2. **Action set vs §7.2 examples** — `ActionKind` is the closed R285 set `{verify, on_fail,
   dry_run, undo}`; the §7.2 prose uses `bin.rg.env~refresh`, which the parser rejects as
   unknown action. Either the example is illustrative or the closed set misses an action.
3. **Bracket postfix `(args)`** — `z[*](x)?` accepted after postfix brackets though §8.2's
   postfix list puts `( args )` only after `.segment`; the AST/writer allowed it, so the
   parser accepts the canonical form (superset). Tighten the grammar or record the superset.
4. **`Literal::Float` finite-only** — out-of-range literals are `E_PARSE`; a programmatic
   `Float(NaN/inf)` would not write a re-parseable literal (M1.5 evaluator concern).
5. **`E_NOT_FOUND` candidates form** — `fs` returns sibling **cell paths** (`fs.~."a.txt"`),
   `env`/`bin` return bare names (`PATH`); the CLI prints them as-is. Normalise in one place
   when candidates get a record/§17.3 wording.
6. **Doc citations to fix (not edited — outside this order's scope)** — M0-DoR §D2 and the
   handover cite "§7.9" for error codes; the error catalogue is **§17.3** (§7.9 is Components).
   Root `README.md` still links the removed `docs/1-specification/…` / `docs/3-implementation/…`
   paths (M1–M7 reorg).
7. **VM provisioning** — `codex-ubuntu-26.04` has apt `cargo 1.93.1` and no home mount; the T6
   bench installed rustup + 1.101.0 into `~/.cargo` inside the VM and copied the repo in as a
   tar. Provision 1.101 (or note rustup) for future VM work.
8. **Cache policy for cold measurements** — the M0 bench is warm-page-cache by construction
   (documented). If the Annex I.2 rows want cold-disk numbers, say how (Linux `drop_caches`
   with root; macOS needs a different method) — the harness takes a `label` and can be re-run.
9. **Lazy `bin` index** — first `bin.*` command pays the ~20 ms `$PATH` scan on macOS
   (`get bin.rg` ≈ 28 ms mean); fine for M0 (no budget on `bin.get`), worth an index/cache in
   M2 if a budget lands there.
10. **Records to fold** — the seven M0-D* decisions in §4 as `agreed` records (or D-records);
    T5 notes 1–4, T6 note on the lazy index, T7 note on golden masks; and updating the R1 / R2 /
    R3 / R10 / R14 / R28 statuses if `built` is to be minted (they are `folded` today).
11. **Still open, not blocking M0** — D216–D218 proposed and protocol 39 draft (storage:
    SQLite core, tantivy, DuckDB build-time, no graph DB v1) remain unfolded; M0 touched none
    of it (state is not persisted).

## 7. Verification (run for this file)

- `cargo fmt --all -- --check` → clean
- `cargo clippy --workspace --all-targets -- -D warnings` → clean
- `cargo test --workspace` → 181 passed, 0 failed (counts in §1 row 1)
- `python3 tools/docs/build.py` → `built: records 772 sections 491 edition 1117218 chars;
  unknown ids 1; dup []`
- `python3 tools/docs/check.py` → (report only, **no record or spec file edited here** — the
  research session folds):
  - `records: 772`
  - `ids referenced without record: Q01` — the known false positive (§34.17's "Q01–Q25" label)
  - `duplicate record ids: none`
  - `open questions (101): Q1, Q3, …` and the status summary (`dec/agreed=114; dec/open=97;
    nfr/agreed=93; q/closed=10; q/open=101; req/folded=342; sr/agreed=1; …`) — standing
    inventory, unchanged by M0.

## 8. Reproduce

```sh
cargo test --workspace
bash benches/m0_bench.sh macos target/release/codex benches/results
python3 benches/pcts.py benches/results/*.json
ls tests/fixtures/golden
# fuzz (nightly + cargo-fuzz; see fuzz/README.md):
cargo +nightly fuzz run parse -- -max_total_time=3600
```
