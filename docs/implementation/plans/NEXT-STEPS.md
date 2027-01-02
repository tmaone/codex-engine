# Next steps — final revision, then implementation (2026-12-28)

Owner: the standard set of specifications is complete (spec **v3.13**, 36 chapters; protocols 20–38;
SR-01…SR-10 folded). Before implementation: a final revision pass to find what is under-defined,
research it, and produce the definition of ready for M0.

**Standing rules (owner, 2026-12-28).**
- Under-defined / semi-defined item → a **standard deep research** first; if still thin → a **second-wave
  deep fan-out** (multi-provider); then an educated decision, folded.
- Before adopting a component: **search for the best existing library** (rich features, actively
  developed; stale efforts only if unavoidable) — a library survey precedes the choice; no constraints
  on the pick, but it must deliver the function.

## Phase R — the final revision (no code yet)
| # | Step | Deliverable | Effort |
|---|---|---|---|
| R1 | **Consistency audit** — run `check_spec` (4 pre-existing subsection flags 22.12, 23.7, 28.5, 9.13 to fix), id/ref cross-checks (R#, D#, Q#, NFR), anchor sanity | a clean `check_spec`; an audit note | 0.5 d |
| R2 | **Open-items register** — pull every open decision from §31.13.8, §35.11, §36.9, protocol 38 §9, protocol status lines (25, 29–35 drafts), CROSS CRs, B-items (B1–B9) into one `OPEN-ITEMS.md` with owner + decision needed | `OPEN-ITEMS.md` | 0.5 d |
| R3 | **Semantics gap list** — per chapter, what is named but not defined (`verbs`; `ls --style` presets; `user` resolver edge cases; profile import conflicts; prompt budgets; `ctx.loc` combined states; `routine` triggers disabled) | gap list = the research queue | 1 d |
| R4 | **Research queue (stage 1 — deep, single provider-fusion)** per gap; **stage 2 — second-wave fan-out** (multi-provider, count 20) if thin | `2-R89…` reports | as needed |
| R5 | **Library survey** — candidate crates/CLIs with fit, licence, activity (last release/commit), alternatives: ratatui + ecosystem, portable-pty, alacritty_terminal, nucleo, tantivy, tree-sitter, rusqlite, tokio, llguidance, llama-cpp-2 (pinned 0.1.161), ort, rmcp, etc. | `DEPENDENCIES.md` (dependency register) | 1 d |
| R6 | **Definition of Ready for M0** — fixtures, benches, test corpus, exit criteria confirmed | DoR checklist | 0.5 d |

## Phase I — implementation kickoff (Annex D order)
- **M0 — addressable core**: `crates/` workspace (codex-proto, codex-graph, codex-cli; `env`/`fs`/`bin`
  resolvers; `codex get`/`codex tree`; grammar parser fuzzed; ≤ 80 ms cold on macOS + Linux).
- Then **M1 write path**, **M1.5 language core**, **M2 discovery** … per Annex D.
- **In parallel (CPU, no GPU)**: A1 continues on the GPU lease (ultra cards); A8 no-GPU data-quality
  items; A13/A15 (Q103 migrator, claim display id); A11 seed builder once stores are quiet; R1–R6.
- **Not until A1 ends**: A2, A3, A4, A5, A7, A14 (GPU).

## Order
1. R1 → R2 → R3 (serial, cheap) → the gap list drives R4.
2. R5 in parallel with R4.
3. R6 → M0 (first crate commits), CI + benches.
4. Re-check `PLAN-two-sprints.md` §5 at each fold.


## Done (2026-12-28)
R1 audit (AUDIT-v3.13.md, revised), R2/R3 (OPEN-ITEMS + AUDIT + DEPENDENCIES), R5 library survey, CR-007 seed study (2-R89), M1–M7 docs reorg (REORG-REPORT.md). Next: owner decisions on the reorg findings (R247/R248, D170, Annex F statuses), then the research queue R4 (CR-004 etc.) and M0.

R6 M0 Definition of Ready written (`M0-DoR.md`, 2026-12-29). Side sprint for the language-layer convergence (`SIDE-SPRINT-language-capture.md`, S1–S7) deferred to GPU/CPU headroom; VMs stopped.

M0 **T1** done (2026-12-29): Cargo workspace at repo root (`Cargo.toml`, resolver 3, edition 2024, workspace lints), `crates/codex-proto`, `crates/codex-graph`, `crates/codex-cli` (bin `codex`) stubs, `rustfmt.toml`, CI (`.github/workflows/ci.yml`: fmt, clippy `-D warnings`, test, build). Next: M0 T2 (`codex-proto`, D2).

M0 **T2** done (2026-12-29): `crates/codex-proto` filled (M0-DoR D2): `DataValue` (the §7.1 C87-21 wire value, units, Table, lossless JSON), `Cell`/`CellKind`, the §7.2 cell-path + facet parser (`parse_expr`/`parse_path`/`parse_facet_request`, spans + `line:col`, `E_PARSE`), the §7.4 facet set (52) with `FacetEntry::Null(NullReason)` (R10, `@desc` says why), `Epoch`/`EpochClock`, the §17.3 `ErrorCode` taxonomy (37) with `ContractErrorClass` + `is_retryable()`, `CodexError`, `ErrorPayload` and the `Envelope` (85 unit tests; fmt/clippy/test green; ORD-002 RESULT has the decisions). Next: M0 T3 (`codex-graph`, D3).

M0 **T3** done (2026-12-29): `crates/codex-graph` filled (M0-DoR D3): `Resolver` trait, `Mount` (provider / absent, R1), `Graph` with the 16-domain registry and `EpochClock` stamping, and the `env` (process env, `$PATH` split, `/etc/shells`, `$SHELL`, `$PWD`), `fs` (lstat facts, `~`, deferred blake3 `@hash`) and `bin` (`$PATH` index, first hit wins) resolvers — skeletons only (R14); `Cell.kind` is now `Option<CellKind>` (`Cell::new_absent`) for absent domains and optional misses; 44 unit + 7 host integration tests; fmt/clippy/test green; ORD-003 RESULT has the decisions. Next: M0 T4 (`codex-cli`, D4).

M0 **T4** done (2026-12-29): `crates/codex-cli` filled (M0-DoR D4): clap 4.6 `codex get <cell>[@facet,…] [--json [--pretty]]` (default `@value`; sorted-key JSON `cell/epoch/facets/kind/type/value`, requested facets only, R10 reason in `facets.desc`) and `codex tree <cell> [--depth N] [--json [--pretty]]` (default depth 1, sorted children, size/mtime when cheap, 256-child cap + `truncated` marker); stable `CODE: message` errors on stderr exit 1; golden JSON (compact + pretty) and 19 CLI integration tests; fmt/clippy/test green; ORD-004 RESULT has the decisions. Next: M0 T5/T6/T7 or D8.

M0 **T5** done (2026-12-30): parser surface complete + fuzzed (M0-DoR D5): hand-written RD parser kept, subset/AST documented in `codex-proto` docs; bounded recursion (64 levels), bracket postfix `(args)?`, finite-only float literals (two fuzz-found canonical-form bugs fixed); proptest round-trip/span/never-panic properties + regression tests; `fuzz/` cargo-fuzz target `parse` with 22 seed corpus files; 10-minute libFuzzer run clean (9,905,086 runs, 16,481 exec/s; 1-hour run at T7/D8); fmt/clippy/test green; ORD-005 RESULT has the decisions. Next: M0 T6 benches / T7 fixtures / D8.

M0 **T6** done (2026-12-29): cold-start bench (M0-DoR D6, Annex I.2) in `benches/M0.md` — hyperfine 20 runs + 3 warmup, fresh process per run, p50/p95 from `benches/results/*.json`: **p95 ≤ 80 ms holds on both hosts** (macOS `get env.PATH --json` 4.95 ms, `tree fs.~ --depth 2` 43.83 ms; Ubuntu 26.04 VM 0.62 ms / 2.63 ms). Measurement exposed one waste: the `bin` `$PATH` index was built eagerly in `Graph::host()` → now lazy (`OnceLock`, `crates/codex-graph/src/bin.rs`), host p50 `get env.PATH` 27.4 → 3.5 ms; VM started for the bench and stopped. ORD-006 RESULT has the notes. Next: M0 T7 fixtures/golden or D8 records.

M0 **T7** done (2026-12-29): fixtures + golden tests + exit checklist (M0-DoR D7): `tests/fixtures/home` (files, nested dirs, symlinks not followed, opaque `.env` + `settings.toml` — R3, spaced name), 12 goldens in `tests/fixtures/golden/`, 11 tests in `crates/codex-cli/tests/fixtures_golden.rs` (pinned mtimes; tree golden masks mtime + dir size), `tests/M0-EXIT.md` maps M0-DoR §7 rows and R1/R2/R3/R10/R14/R28 to tests; **1-hour fuzz exit run clean** (34,991,427 runs, 9,717 exec/s, no artifact); fmt/clippy/test green (181 tests); ORD-007 RESULT has the notes. Exit checklist complete except row 7 (README/records = D8). Next: ORD-008 (D8 records).

M0 **D8** done (2026-12-29): `docs/implementation/plans/M0-RESULTS.md` written — exit-criteria sign-off (M0-DoR §7 rows 1–6 met, row 7 met except record folding), commit map T1–T7, deliverable status, seven record-ready decisions for spec-silent points (M0-D1…D7), M1 write-path preview, eleven open questions/notes, `check.py` report (only the known `Q01` false positive; no record/spec edited). **M0 complete**; the research session folds records and orders M1 (write path).

M1 **T101** done (2026-12-29): `crates/codex-formats` core + the JSON adapter (M1-DoR D1, D2): §7.3 `Adapter` trait, `Op`/`Anchor`/`ByteRange`/`Warning`/`Patch`/`Caps`/`Confidence`, `Document` with the CST-lite (`Node{kind,span,key,name,children}`), `resolve_range`, `JsonAdapter` (`set`/`+=`/`-=`/rollback, the missing-key rule, JSONC refused with line:col, W1–W6 `validate`, 4 MB cap); `CodexError::Coded(ErrorPayload)` added in `codex-proto` (ORD-101 `## Answer`); 226 tests green; ORD-101 `## RESULT` has the decisions. Next: T102 TOML adapter (or the researcher's fold).

M1 **T102** done (2026-12-29): `TomlAdapter` (`toml_edit 0.25`, `id = "toml"`) — CST-lite with spans, `set`/`+=`/`-=` with anchored byte-exact splices, quote-style re-render rule, missing-key/missing-table rule, V19 refusals (`E_VALIDATION` + hint), shared `resolve.rs` + `validate_common` (W1–W6; TOML may introduce its first line break), datetime mapping as string scalars, sniff/capabilities per §7.3; 31 new tests, **257 green**; ORD-102 `## RESULT` has the decisions (incl. `toml_edit` has no `preserve_order` feature in 0.25 — ordering is intrinsic). Next: T103 fish adapter (or the researcher's fold).

M1 **T103** done (2026-12-29): `FishAdapter` (`tree-sitter 0.27` + `tree-sitter-fish 3.6.0`, `id = "fish"`) — global-scope value view (set/fish_add_path lists, function blocks, abbr expansions), structural anchors recomputed on re-parse (set argv, fish_add_path args, function block, abbr statement, EOF creation line), `+=`/`-=` word ops keeping spacing, quoting rule, `set -gx NAME …` creation rule, multi-writer warnings + `E_AMBIGUOUS` for `set -e`/non-literal writers, tolerant-outer parse (spike: 1445 files, 1428 clean, 17 ERROR/MISSING; 1444 parse, 1 refused), shared W1–W6; 26 new tests, **283 green**; ORD-103 `## RESULT` has the decisions. Next: T104 `codex-write` (or the researcher's fold).

M1 **T104** done (2026-12-29): new crate `codex-write` — the planning half of the gate (`plan_write` read-only: resolve/containment/W7, §24.8 refusal table as pure `Refusals::classify`, adapter registry with extension + unique-Strong sniff, `adapter.plan`, splice + `adapter.validate` + request-level W2 type-strict read-back, hash checks, dry-run text + sorted-key JSON goldens); 33 new tests, **316 green**; ORD-104 `## RESULT` has the decisions. Next: T105 the commit (lock, temp file, durability, snapshots, E_BUSY/E_CONFLICT).

M1 **T105** done (2026-12-29): `codex-write` committer (`commit_plan`): state dir (`StateDir`, `CODEX_STATE_DIR`, 0700 dirs / 0600 files), sidecar lock (`state/run/locks/<blake3(dev‖ino‖nfc(name))>.lock`, never unlinked, E_BUSY), CAS re-read, temp + metadata (macOS fcopyfile/xattrs/mtime now; Linux fchown/fchmod/xattrs ACL last), F_BARRIERFSYNC/fdatasync, content-addressed snapshots, renameat + F_FULLFSYNC, verify (`overwritten_by_other`), epoch + history jsonl; 18 new tests, **334 green**; ORD-105 `## RESULT` has the decisions and the step-9 deferrals. Next: T106.

M1 **T106** done (2026-12-29): `codex-write` history + rollback — `history.rs` (`history`, `prev`, `ring_history`, `commits_for`; per-cell entries from log + snapshots, touched-only, ring depth 8), `rollback.rs` (`rollback_cell` re-application via the gate, `rollback_file` three-way diff3 with `diffy` 0.5, hunk-conflict hint ≤ 14 lines, structural corruption `E_VALIDATION` with span), `commit.rs` factored to `CommitRequest`/`commit_request`; 16 new tests, **350 green**; ORD-106 `## RESULT` has the decisions. Next: T107 CLI wiring.

M1 **T107** done (2026-12-29): CLI write verbs — `codex set <addr> (=|+=|-=) <value> [--dry-run] [--json] [--break-link]`, `codex rollback <addr> [-n N]` and `rollback --file <path>@<hash>`, the address resolver (`config."<file>".<path>`, `shell.fish.{config,confd,functions}` views with the `paths`→`PATH` alias), the §7.2 literal value parser, the one re-plan rule, text/JSON/dry-run goldens, §17.3 error surface, `codex-write` additions (`rollback_cell_intent`, `rollback_file_preview`, nix-shape pre-check); 23 new tests, **373 green**; ORD-107 `## RESULT` has the decisions. M1 write path complete as ordered.

M1 **T108** done (2026-12-29): rollback inverse-delta (D20 exact: pure list/map add → `SetRemove`/`SetAppend` inverse, mixed → `Set`; fish_add_path smoke byte-identical; gate INV1 no-op override) + INV corpus (`tests/fixtures/write/`, `codex-write/tests/inv.rs` INV1–INV4/INV10 fixtures + proptest + INV6, `codex-cli/tests/inv5.rs` two-process INV5) + `tests/M1-EXIT.md` (benches row pending T109); 15 new tests, **388 green**; ORD-108 `## RESULT` has the decisions. Next: T109 benches + `benches/M1.md`.

M1 **T109** done (2026-12-30): `benches/M1.md` + `m1_bench.sh`/`m1_prep.sh`/`m1_summary.py` + `bench_gate` example + raw JSON (macOS + Linux VM); gate config sizes 0.06–0.52 ms p50 (budget 5 ms ✓), commit p50 38.6–41.4 ms / p99 ≤ 52.5 ms host, 0.7–1.2 ms VM (budget 50/250 ✓), stress sizes (>60 KB) miss and documented; codex-formats fish O(n²) fixes (89 KB 1.86 s → 0.29 s); Linux `cargo test --workspace` 388 green; VM stopped. ORD-109 `## RESULT` has the decisions. Next: researcher verifies/folds; follow-up for `codex_proto::Map` index.

M1.5 **T110** done (2026-12-30): new crate `codex-lang` — §8.2 + v3.9 lexer/parser, AST with a `Span` on every node, `E_PARSE`/`E_ENCODING`/`E_TOO_LARGE` via `codex_proto::CodexError`, canonical ASCII writer with round-trip, `parse_lang` fuzz target; 26 new tests, **414 green**, fmt/clippy clean; 12 fuzz crash artifacts found (11 behind regression seeds, `948f62ce…` handed to T110b parser hardening); curated seeds live in `crates/codex-lang/tests/seeds/parse_lang/`, generated fuzz `corpus/` is ignored. ORD-110 `## RESULT` has the decisions. Next: T110b parser hardening (fence/closing-line continuation) or the researcher's fold.

M1.5 **T110b** done (2026-12-30): all 25 `parse_lang` fuzz artifacts triaged and fixed — 25 named regression tests in `crates/codex-lang/tests/fuzz_regressions.rs` + curated seeds `seed-09…33`; parser/writer hardening for command-argument boundaries, fenced-string continuations, cell-path targets, redirect-sensitive grouping and depth-bound-safe canonical output; 25 new tests, **439 green**, fmt/clippy clean; last 600 s fuzz attempt ran ~267 s / 4.08M execs / 15.3k exec/s / cov 4044 / ft 23045 before `crash-69225199…` (fixed + seed-33); clean 10-minute confirmation still pending the next fuzz pass. ORD-110b `## RESULT` has the per-artifact table and corpus-hygiene note. Next: next fuzz pass for the clean 10-minute run or the researcher's fold.

M1.5 **T110c** done (2026-12-30): call arguments are full expressions (§8.2 ruling; CI counterexample `set env.FOO = f(-true |> f(0))` parses/round-trips/idempotent, named test + proptest regression); flags only as whole call arguments and only name-like lexemes; prefix ranges take operand precedence; expression statements with `>`/`<` nested are grouped; two 600 s fuzz attempts fixed `crash-9f83dfc9…` (seed-34) and `crash-391d817c…` (seed-35), no third run, clean 10-minute confirmation still outstanding; **442 green**, fmt/clippy clean. ORD-110c `## RESULT` has the decision and fuzz numbers. Next: next fuzz pass for the clean 10-minute run or the researcher's fold.

M1.5 **T110d** done (2026-12-30): INV5 Linux flake fixed by construction — `ensure_dir` tolerates concurrent creators (stat→create→re-stat, AlreadyExists/NotFound retried, 0700 real-dir check) and every state writer (history open, epoch, snapshots, temp rename, lock open) ensures its own parent immediately before use; step-9 post-rename failure semantics documented as self-repairable (`E_VALIDATION`/`E_DIR_NOT_WRITABLE`, retry refused at step 2 with `E_CONFLICT`, history line derivable from snapshots); INV5 harness now pipes stdout+stderr, prints both children on failure and keeps only `E_CONFLICT`/`E_BUSY` retriable; new `writers_recreate_removed_state_directories` unit test; **300/300 VM runs + 50/50 host runs clean**, **443 green**, fmt/clippy clean. ORD-110d `## RESULT` has the details. Next: CI verification / researcher's fold.

M1.5 **T111** done (2026-12-30): value layer in `codex-lang` — `EvalValue` (`Null Bool Int Float Str Size Duration Percent Regex List Map CellPath Error Opaque`) with unit display, `Display`/`to_text`, lossless native `DataValue` bridge; §8.3 truthiness/equality/order (type-strict, Int↔Float widening, NaN never equal/ordered, `E_TYPE` cross-type), §8.14 unit arithmetic table + refusals naming both units, vector broadcast/pairwise (`E_SHAPE` lengths), string interpolation, regex `~=`/`!~` (evaluation-time compile, invalid pattern `E_VALIDATION` + span), `in` on Str/List/Map, error-as-value left-to-right propagation + short-circuit, `Scope` trait; `regex = "1"` (MIT/Apache-2.0); 22 new tests incl. proptests, workspace **465 green**, fmt/clippy clean. ORD-111 `## RESULT` has every decision. Next: T112 statements/control flow or the researcher's fold.

M1.5 **T112** done (2026-12-30): evaluator statements/control flow/closures/pipelines + `EvalBudget` (INV11) in `crates/codex-lang/src/{eval.rs,budget.rs}` — `let`/shadowing, `fn` defaults/recursion/capture-by-value, `if/else if/else`, `for` over List/Map keys, `while`, `match` literal/bind/`_`/guard, blocks-as-values, lambdas, local assignment, pipelines `|>`/`->`, postfix Map fields/closure calls (builtins deferred to T114), eager `&`/`|` vs short-circuit `&&`/`||`, error-as-value propagation; budget defaults 10M steps / depth 64 / 32 MiB cumulative heap / no deadline, deadline every 256 steps, E_BUDGET on steps/depth/heap/deadline; 19 new eval tests (run 10× green), workspace **484 green**, fmt/clippy clean, no new dep. ORD-112 `## RESULT` has all decisions incl. the depth-64 deviation. Next: T113/T114 builtins/fn registry or researcher's fold.

M1.5 **T113** done (2026-12-30): graph-mounted functions (`fn.user.*`) — dotted `fn`/`export fn` paths with typed params and `#:` doc comments; `fn_store.rs` root resolution/config tree, atomic 0600/0700 export (canonical definition, `export` omitted), recursive registry load with skipped-file diagnostics and sorted-last duplicate handling, reserved roots and self-mount `E_VALIDATION`, `FnNode` records (id/`@desc`/`@switches`/`@source`/`@kind`/embedding); evaluator T2/T3 resolution (`files.markdowns(x)` lexical-first then mounted, explicit `fn.files.markdowns(x)`, session mounts, caller-read snapshot isolation, mounted recursion depth budget); `codex fn list [--json]` table/JSON with warning stderr + exit 0 on bad files; 17 new tests, workspace **501 green**, fmt/clippy clean. ORD-113 `## RESULT` has every decision. Next: T114 builtins or researcher's fold.

M1.5 **T114** done (2026-12-30): pure stdlib L0–L1 in `crates/codex-lang/src/stdlib.rs` — one builtin table for `f(x, …)`/`x |> f(…)`/`x.f(…)` with named args (`by = …`, `sep = …`) parsed/AST/written; list vocabulary (`len first last is_empty append prepend remove_at insert_at reverse flatten zip enumerate take drop sort unique/uniq group map filter any all find count index_of intersect diff union fold reduce sum avg min max join` + slice `[a..b]`), strings/regex (`split lines replace match/re_match upper lower trim starts_with ends_with contains glob`), `parse/render` JSON (`serde_json`) and TOML (`toml_edit 0.25`), read-only trio `exists/read/which`; resolution lexical/Map-field → mounted `fn.*` → builtin → `E_NOT_FOUND`; builtins charge `EvalBudget` heap/steps; `E_ENCODING` added; 14 new tests, workspace **515 green**, fmt/clippy clean. ORD-114 `## RESULT` has all decisions (match naming, split/replace, empty-list rules, set ops, slice bounds, by-closure arity, parse/toml reuse). Next: T115 external commands or researcher's fold.

M1.5 **T115** done (2026-12-30): `codex run <script.codex> [args…]` in `crates/codex-cli/src/{run.rs,cli.rs,main.rs}` + `Host` trait (`crates/codex-lang/src/host.rs`) + evaluator external calls/cmd statements/L1 streams/redirects; shebang blanked preserving spans; `args` List<Str>; text/`--json` print rules; `bin.<name>` argv-only via `std::process::Command` (no shell), Bool refused, List<Str> repeated; 8 MiB stdout/stderr caps (`E_TOO_LARGE`), non-zero → `E_VALIDATION` status+stderr tail, missing binary `E_NOT_FOUND`; status-context `&&`/`||`/`!` and `cmd_stmt` Bool; L1 `List<Str>` lines stdin/stdout; `<`/`>`/`>>` redirects with 0600 create + codex-write refusal reuse (`/nix/store` → `E_MANAGED`) + state-dir refusal; `--dry-run` plan lines + zero-status placeholder; error-code catalogue additions; 16 new tests (5 fake-host, 9 CLI, 2 run unit), workspace **531 green**, fmt/clippy clean. ORD-115 `## RESULT` has all decisions. Next: T116 `set`/writes or researcher's fold.

M1.5 **T116** done (2026-12-30): `set <addr> (=|+=|-=) expr` through the gate: parser quoted address segments (`config."<file>".path`), `Host::write_cell(addr, AssignOp, &DataValue)` + `WriteOutcome` export, evaluator value-first/DataValue conversion/statement yields null, `Ctx::set_source` source-slice + structural fallback address extraction; `write.rs` refactored to `set_cell`/`SetOutcome` (same `should_replan` one-retry, `commit_options`, no CLI behavior change), `run.rs` CliHost maps `CodexError` codes incl. `E_PARSE`/`E_UNSUPPORTED`/`E_CONFLICT` and prints `render_plan` lines under `--dry-run` without committing; bare `set x` → `E_VALIDATION`; each left out; 7 new tests (3 fake-host, 4 CLI rollback/refusal/dry-run), workspace **538 green**, fmt/clippy clean. ORD-116 `## RESULT` has all decisions. Next: T117 / researcher's fold.

M1.5 **T117** done (2026-12-30): `examples/m15-exit.codex` (21 lines: `bin.ls -l` regex parse into `{name,size}`, `parse.json` size, `sort(by=)`, `/\.log$/` filter, `set shell.fish.config.paths += largest.name`, prints filtered names) + `crates/codex-cli/tests/exit_script.rs` (temp HOME, comments intact, epoch/snapshot, rollback restores exactly); `crates/codex-lang/tests/inv11.rs` 9 tests (depth/steps/list-string-map heap/20 ms deadline/deep nesting E_PARSE/reasonable exit logic/determinism, 0.04 s); fuzz `parse_lang` 3 attempts (42 s, 73 s, 1 825 s; crash c385f17e + crash 91c7d47d + timeout a4786b2c all fixed with seeds 36–38 and 3 regression tests; cap reached, **no single clean 1 h run**, cumulative 1 940 s reported honestly); `parse` 601 s clean (8 808 091 execs, exit 0); roundtrip proptest 4096 cases green (3.23 s); `tests/M1.5-EXIT.md` full Annex D/INV11/R31/R32/R34/R42/decisions/gaps table; workspace **551 green**, fmt/clippy clean. ORD-117 `## RESULT` has all decisions. Next: T118 benches / researcher's M1.5-RESULTS sign-off.

M1.5 **T118** done (2026-12-30): `benches/M1.5.md` + `crates/codex-lang/examples/m15_bench.rs` + `benches/m15_bench.sh`/`m15_prep.sh` + `benches/results/m15-macos-*`; host-only baseline (Apple M1, macOS 27.3.1, rustc 1.101.0, release, load 8.45 during run): in-process parse **57.83 µs** p50 / parse+evaluate **463.88 µs** p50 (p95 524.71 / p99 595.46); CLI tiny spawn floor **2.82 ms** p50 (p95 3.45 / p99 3.53); exit script **with write** **65.06 ms** p50 (p95 77.19 / p99 82.73; `--dry-run` unusable for exit script because T115 host returns empty `bin.ls` placeholder); RSS 5.7 MiB, step rate 39.45 M steps/s, release binary 5 777 888 B; no spec budget, baseline for M2/M3; `tests/M1.5-EXIT.md` T118 row updated; workspace **551 green**, fmt/clippy clean. ORD-118 `## RESULT` has all numbers/method/limits. Next: researcher's M1.5-RESULTS sign-off / M2.

M1.5 **sign-off** (2026-12-30): `docs/implementation/plans/M1.5-RESULTS.md` — exit criteria 1/4/5 met, 2 partial (`codex get fn.user.<name>` → M2), 3 partial (no clean 1 h `parse_lang` run; 3 fixes, seeds 36–38); 551 tests; D233–D242 folded; Q124 open; `benches/M1.5.md` baseline (parse 57.8 µs, parse+eval 464 µs, spawn floor 2.82 ms, exit script 65 ms p50). Next: M2 (discovery + graph; SR-13 nix reader lands there).

M2 **T119** done (2026-12-30): new `codex-redact` crate (`SecretScrubber`, `ScrubOutcome`, `REDACTED`/`MASK`): key-name token/camelCase classification, value shapes (PEM/Bearer/sk-/GitHub/AKIA/Slack/JWT/32+hex/32+base64 with digit+letter check; 64-hex in text is secret — hash fast-field exemption), §19.5 path denylist with reasons, `<REDACTED:secret>` scrubbing (idempotent, unicode-safe, 1 MB adversarial linear), six-bullet mask; 10 P8 tests incl. planted fish/JSON/TOML secrets; workspace **561 green**, fmt/clippy clean, no `unsafe`, no `unwrap`/`expect` in library code. ORD-119 `## RESULT` has final patterns/thresholds/false positives. Next: T120 index scrubber use.

M2 **T120** done (2026-12-30): new `codex-index` crate (part 1, no tantivy): §25.1 `Card`/`MatchKind` serde (JSON `match`, `more` omitted when None, `hint` never executed), `PathDictionary` sorted `Vec<String>` with binary-search prefix, atomic 0600 temp+rename write, strict sorted read → `E_VALIDATION` (`UNSORTED_ERROR_CODE`), `fuzzy_match` over `nucleo-matcher 0.3.1` (`Config::DEFAULT` ignore_case/normalize; needle folded+normalized; exact literal → score `u32::MAX`; path-like prefix filter; empty query → none; tie shorter then lexicographic), `classify` §25.3 table (LiteralPath/PathPrefix/NameIsh/NaturalLanguage/FlagLookup; PackageIntent exists, never produced in M2); 29 new tests; workspace **590 green**, fmt/clippy clean, no `unsafe`/`unwrap`/`expect` in library code. ORD-120 `## RESULT` has all decisions. Next: T121 NodeSource.

M2 **T121** done (2026-12-30): `codex-index` node sources: `IndexNode`/`NodeSource`, `ConfigFileSource` (fish/TOML/JSON via `codex-formats`, leaf cells `config."<path>".<key>`, fish `.functions.*`/`.abbreviations.*`, `<file>:<line>:<col>`, diagnostics for corrupt files, P8 scrubbing/secret nodes), `FnSource` (direct `codex-lang` registry, `fn <name>(… = ...)` preview, ops `["call"]`), `EnvSource`/`BinSource`/shallow `FsRootSource`; caps 120-char preview / 4 KiB text / 64 KiB big-empty, full 64-hex canonical-JSON blake3 hash, tiers 0 `/etc` / 1 git worktree / 2 user; 15 new tests; workspace **605 green**, fmt/clippy clean, no `unsafe`/`unwrap`/`expect`. ORD-121 `## RESULT` has all decisions. Next: T122 tantivy schema/index.

M2 **T122** done (2026-12-30): tantivy 0.27 lexical index in `codex-index`: schema (`path`, `path_segments`, `key`, `value_text` not stored, `desc`, `source_comment`, `package_desc`; fast `tier`/`kind`/`domain`/`epoch`/`hash` full 64-hex; stored card fields incl. `hash_short` 16-hex; boosts key 4.0 > path_segments 3.0 > path 2.0 > value 1.0 > desc 0.5), `IndexLayout` cache resolution + `meta.json` (schema/chunker 1, `embed_model: null`, `built_at`, 4-key `counts`, `tantivy_version` 0.27.0) + `E_INDEX_VERSION`, blue-green `build_index` (`index.build-<pid>` → swap → `index.old-<pid>`; failed build leaves old intact; P8 re-scrub, secret omits value_text), minimal `lexical_search` seam, CLI `codex index rebuild|status [--json]` with bounded host collection (fish 64, fn 1024, env 512, PATH dirs 32, bins 512, total 4096); 12 new tests; workspace **617 green**, fmt/clippy clean, no `unsafe`/`unwrap`/`expect`. ORD-122 `## RESULT` has all decisions. Next: T123 recall engine + CLI.

M2 **T123** done (2026-12-30): recall engine in `codex-index` (`recall`, `RecallOptions` default limit 10, `RecallRoute {Auto,Fuzzy,Lexical}`, `RecallResult {cards,route_used,total}`, `RouteTaken`, `card_for_path`, `hint_for`, 80-char preview cap): schema bumped to **2** with raw `cell_path_exact` field; routing literal/fuzzy/lexical/NameIsh merge with tie rule (rank, score, shorter path, lex), 16-hex hashes, per-domain hints, `more = group-1` collapse for >3 per source file (5→`more:4`), pre-collapse `total`, shell-view fish alias fallback; CLI `codex recall <query> [--json] [--limit N] [--route auto|fuzzy|lexical]` (semantic → `E_VALIDATION`, no results → stderr `no matches`); 17 new tests; workspace **634 green**, fmt/clippy clean, no `unsafe`/`unwrap`/`expect`. ORD-123 `## RESULT` has all decisions. Next: T124 evaluation set.

M2 **T124** done (2026-12-30, gates honestly FAIL on two fuzzy rows): `eval/recall/` corpus **30 files / 29 parsed / 796 cells** baseline (armed 34/32/807 with 7 planted secret nodes + 1 embedded, 8 baseline secret-shaped cells), `queries.jsonl` **250 = 100 fuzzy + 80 lexical + 70 semantic** (expected validated; semantic not evaluated M3), `run.sh` (temp copy → plants runtime-only secrets → release example → gates, exits non-zero), `crates/codex-index/examples/recall_eval.rs`, `crates/codex-index/tests/p8_index.rs` (2 tests); gate table: fuzzy recall@10 **0.9000 FAIL** (10 transposition/separator typos unreachable by T120 nucleo subsequence matcher), recall@5 0.9000 PASS, MRR 0.9000 PASS; lexical 0.9750 / 0.9625 / 0.9365 PASS; fuzzy 300k latency p50 **17.5851 ms FAIL** / p95 **23.5287 ms FAIL** (full-scan ~19 ms; path-prefix 0.02 ms); lexical p50 0.9752 / p95 2.4400 ms PASS (fixture-scale only); P8 PASS (`ok=true`, armed 807 docs/24 files); index build 223.90 ms armed; schema v2, tantivy 0.27.0; `benches/M2.md` + `benches/results/m2-recall-eval.json`; **636 green**, fmt/clippy clean, docs check Q01 baseline; query set/thresholds not tuned; fuzzy implementation misses recorded for T120/M3 follow-up. ORD-124 `## RESULT` has all numbers/reasons. Next: researcher's fold / resolve M2 fuzzy recall+latency gaps.

M2 **T124b** done (2026-12-30, all gates PASS): `fuzzy_match` gained an OSA Damerau edit pass (≤2, separator folding `- _ . /`, last two non-quoted segments, length window ±2, char-mask reject; combined rule: nucleo scores unchanged min 16, edit-only band dist 0→3 / 1→2 / 2→1 inserted only when no subsequence score) and `PathDictionary` a lazy `OnceLock<Arc<FuzzyIndex>>` prefilter (64-bit lower/separator-folded masks, 64 `u32` character postings, last-two-segment length buckets; cap 20,000, min query chars 3, over-cap/short/non-ASCII full-scan fallback; 300k: build 214.746 ms, dict 23.7 MiB + prefilter 66.8 MiB = 90.5 MiB, postings 7,625,004, segments 600,000). Frozen query set/corpus unchanged: fuzzy forced_fuzzy recall@5/@10/MRR **1.0000 / 1.0000 / 1.0000** (all 10 T124 misses now rank 1), lexical 0.9750 / 0.9625 / 0.9365; 300k aggregate (wrker_processes 0.002 p50, backup 0.222, path-prefix 0.020) mean 0.117 / p50 0.020 / p95 0.450 ms; short `ab` full-scan fallback p50 19.221 / p95 42.930 ms separately reported; lexical p50 0.9685 / p95 2.2780 ms (fixture-scale only); P8 PASS; `run.sh` exits 0 `overall: PASS`; `benches/M2.md` `## T124b` + regenerated JSON; **640 green**, fmt/clippy clean, docs check Q01 baseline; no query/corpus/gate changes. ORD-124b `## RESULT` has all numbers. Next: researcher's fold / M2 sign-off.

M2 **T125** done (2026-12-30): `tests/M2-EXIT.md` (Table A criteria 1–5, Table B R18/R25/R27/P8 with named tests, temp-HOME smoke block, known limits, discrepancy notes: R18 record is pkg.search vs M2-DoR "names", R25 two-of-three tiers partial, docs baseline Q01/records 804 base vs 805 working tree from concurrent SR-15, JSON timing regen `84c0441`); README one short Discovery commands (M2) section; all evidence references verified; workspace **640** tests unchanged; order ACK/RESULT written. ORD-125 `## RESULT` has the mapping/notes. Next: M2 sign-off.

M4 **T126** done (2026-12-30): `codex-mcp` lib + `codex mcp [--read-only] [--agent <id>]` stdio bridge, rmcp 3.17.1 (`ProtocolVersion::V_2026_07_28`, `serve_directly`, no handshake/session, `_meta`) over `rmcp::transport::stdio`; seven §17.2 tools listed with schemas/annotations (`resolve`/`children`/`status` live; `recall`/`mutate`/`exec`/`jobs` E_UNSUPPORTED with T127/T129/T130/T130 wording); resolve fish config depth expansion (facets `@value/@type/@value_type/@meta/@origin/@prev/@history`), children paginated cursor `{version,path,last_key,dev,ino,mtime_ns,listing_hash}` with E_STALE_CURSOR, status index meta/placeholders, ttlMs/cacheScope fields, temp-HOME tests; **659 passed** (640 prior + 19 new), fmt/clippy clean, docs check Q01 baseline; one manifest line in codex-cli/Cargo.toml required to link codex-mcp; ORD-126 `## RESULT` has all choices/numbers. Next: researcher verification / T127 recall.

M4 **T127** done (2026-12-30): MCP `recall` tool live over `codex-index::recall`; `{intent, scope?, limit?=8 (cap 50, clamped with text note), mode?="auto"|"fuzzy"|"lexical"|"semantic"}`; semantic → `E_VALIDATION` until M3; returns `structuredContent {cards[], route_used[], total, index{schema_version,built_at}, ttlMs:5000, cacheScope:"private"}` + table text mirror/footer, never bare string; scope boundary-aware card filter (all-filtered → `cards:[], total:0`); missing index `E_NOT_FOUND` hint `run \`codex index rebuild\``, schema mismatch `E_INDEX_VERSION`; no reader caching (layout per call, for_home explicit cache root wins); **666 passed** (659 prior + 7 new), fmt/clippy clean, docs Q01 baseline; ORD-127 `## RESULT` has rules/wording. Next: researcher verification / T128 grants.

M2 **sign-off** (2026-12-30): `docs/implementation/plans/M2-RESULTS.md` — 640 tests; exit checklist `tests/M2-EXIT.md`; gates PASS (fuzzy 1.0000/1.0000/1.0000; lexical 0.9750/0.9625/0.9365; 300k fuzzy p50 0.0204 ms; P8 ok) after one recorded miss round (T124 → T124b); D243–D250 folded; R25 partial (semantic M3); R18 label corrected to R20. Next: M3 (semantic tier). Network M9.0 (SR-14, SR-15) in Annex D, not ordered.

M4 **T128** done (2026-12-30): agent identity and grants — `agents.rs` (`codex/agent_token` `_meta`, constant-time token compare over `~/.config/codex/agents/*.toml`, `--agent` pin, unknown-agent default deny with file-to-create hint, `confirm` default `always`, exec/network fields), `fn_resolver.rs` (`fn.*` visible without roots), per-identity `tools/list` filtering (`--read-only` and `write=false` remove `mutate`; `exec.allow` governs `exec`), `call_as`/`call_with_identity` audited eval; `audit.rs` (0600 `state/audit.jsonl`, BLAKE3 `prev_hash` chain over canonical JSON without `prev_hash`, 16 MiB rotation keep 5, `audit.head` sidecar for last-line tamper); CLI `codex audit [--since|--path|--json|--verify]` and `codex agents init|list`; **680 passed** (666 prior + 14), fmt/clippy clean, no literal secrets; ORD-128 `## RESULT` has the rules/counts. Next: T129 mutate through the gate / confirm flow.

M4 **T129** done (2026-12-30): `mutate` is live through the codex-write gate (`codex-mcp/src/mutate.rs`): set/append/remove/rollback, cross-file config root containment (symlink-safe), confirm policies (`never|outside_roots|always`), dry-run plan with no target write, one-shot state-backed `confirm_token` (`<state>/confirm/<hex>.json` 0600, TTL 600 s, bound to agent/path/base/patch, consumed by rename to `.used`), `E_NEEDS_CONFIRM` structured payload, `expect_hash` optimistic concurrency (cell value-hash base, resolve `@meta.hash` now same value), one re-plan on gate `E_CONFLICT`, audit `result=ok|dry_run|error` + base/new hashes + `confirm_token=` warnings, CLI stdio round trip and `codex audit --verify`; **686 passed** (680 prior + 6 new), fmt/clippy clean, no `unsafe`/`unwrap`/`expect` in new library code; ORD-129 `## RESULT` has base/patch hash definitions, token mechanism, shapes and rollback semantics. Next: T130 exec tool / jobs surface.

M4 **T130** done (2026-12-30): `exec` is live through `crates/codex-mcp/src/exec.rs` — argv-only `std::process::Command` (never a shell), grant `exec.allow`/`write`/`--read-only` filtering, absolute-path allowlist rule (exact absolute entry) and `..`/relative-separator refusal, PATH resolution, `stdin_path` symlink-safe root containment (`E_GRANT_DENIED`/`E_NOT_FOUND`), `min(arg, grant) timeout_ms` with kill + `E_TIMEOUT` `{timed_out,status:null,stdout,stderr_tail}`, stdout `max_output` cap → `E_TOO_LARGE` (`partial_bytes`/`limit_bytes`), non-zero exit **`E_EXEC_FAILED`** with status/stdout/4 KiB `stderr_tail`, success `{status,stdout,stderr_tail,binary,argv,duration_ms,ttlMs:0,cacheScope:"private"}`; `jobs list` from graph children (normally `[]`, `jobs run` → `E_UNSUPPORTED "jobs run arrives in M6"`); status final fields (graph epoch, index lag, null semantic/model, queue_depth 0); `write = false` now removes both `mutate` and `exec` per §17.2; **693 passed** (686 prior + 7 new), fmt/clippy clean, no `unsafe`/literal secrets; ORD-130 `## RESULT` records codes/tail size/path rule/epoch/binaries. Next: M4 close or M5 as ordered.

M4 **T131** done (2026-12-30): MCP resources + subscriptions (`crates/codex-mcp/src/resources.rs`, protocol handler) — `resources/list` (virtual `codex://node/` root, readable root URIs, `fn`), `resources/templates/list` (`codex://node/{path}`), `resources/read` percent-decoded node JSON + `@facet` under T128 read grant, with `ttlMs`/`cacheScope` on both result and JSON body; `subscriptions/listen` with `resourceSubscriptions` over rmcp's 2026-07-28 stream using **compare-on-poll** (250 ms default, no `notify` dep), pre-ack baselines, changed-only `notifications/resources/updated`, 30 s TTL final result, cancellation/EOF close, 16 active URI cap (`E_VALIDATION`); resource reads audited `op="resources/read"` path=decoded cell path; **700 passed** (693 prior + 7 new), fmt/clippy clean, no `unsafe`/secrets; ORD-131 `## RESULT` records mechanism, shape, TTL/cap rule, templates, audit. Next: T132 exit harness / M4 close.

M4 **T132** done (2026-12-30): M4 closed — `crates/codex-cli/tests/m4_exit.rs` (raw JSON-RPC client over real `codex mcp` stdio in temp HOME/CODEX_*: seven tools+annotations, resolve EDITOR, recall PATH card, resources/read EDITOR, PATH mutate dry-run→commit→subscription update→resolve, CLI rollback byte-for-byte, confirm-token one-shot round trip with a `confirm=always` agent, outside-root `E_NEEDS_CONFIRM` + hard `E_GRANT_DENIED` with nothing changed, allowlisted `git --version` + denied `rm`, audit verify) and `tests/M4-EXIT.md` (Table A criteria, Table B R19/R21/G2, smoke block, known limits); README agent-surface section; **701 passed** (700 prior + 1 new), fmt/clippy clean, docs build in sync (Q01 baseline), no `unsafe`/secrets; ORD-132 `## RESULT` records client choice and rollback assertion. Next: M5 (machine coverage) or M3 as ordered.

M4 **sign-off** (2026-12-30): `docs/implementation/plans/M4-RESULTS.md` — 701 tests; `tests/M4-EXIT.md`; D251–D257 folded; R19, R21, G2 closed; M0–M4 chain of Ring 1 complete (**M8.5 remains** in Ring 1); next M2.5 (ordered), M7.0, then M3 when the GPU is free.

M2.5 **T133** done (2026-12-30): `@layers` and the §7.8 layer machinery in `codex-graph` — closed `Layer` vocabulary (serde snake_case, `os_default(0) < package(2) < admin(3) < user(4) < env(5)`, `declaration` outside/never winning), `LayerEntry`/`layers_of`, the one 8-row `PAIR_TABLE` with `siblings`/`siblings_with` (XDG + `SYSTEM_CONFIG_DIRS`), `Host` seam + `Host::process`, `shell.default`/`shell.os_default`/`shell.valid` (dscl/getent/`/etc/shells`/`$SHELL`/`/bin/zsh`), `env.PATH@layers` (os_default/package/admin/fish user/env, process PATH `@value`, `@desc_origin = derived`); **712 passed** (701 prior + 11 new), fmt/clippy clean, docs Q01 baseline; ORD-133 `## RESULT` records seam, sources, JSON shape (`facets.layers`, not `@layers`), shadowed rule. Next: T134 or as ordered.

M2.5 **T134** done (2026-12-30): component recipes as TOML data (`crates/codex-graph/recipes/{fish,eza}.toml`, embedded; user overrides/extensions under the codex config root `comp/<name>.toml`), `comp.<name>` built by `CompResolver`/`Recipes` — `comp.fish` reports six surfaces on this host (`cache`, `completions`, `config`, `functions`, `man`, `state`; present-only, missing declared paths set `@incomplete`), `comp.fish.config@layers` through T133's layer API (package/admin/user, user wins), `@component`/`@component_src` via the graph-wide `MembershipIndex` (recipe + convention fallback for eza/config; config-cell membership), `comp.<name>.bins` deduped PATH candidates; **720 passed** (712 prior + 8 new), fmt/clippy clean, docs Q01 baseline; ORD-134 `## RESULT` records recipe paths, prefix rule, six surfaces, omission rule, user recipe path, convention yes/no, `get comp.fish` shape and `@ext` surface_kind carrier. Next: as ordered.

M2.5 **T135** done (2026-12-30): session context `ctx.*` — `<state>/session.json` (0700 dir, 0600 atomic write, persisted across processes; history cap 200 newest-first `{path,ts,via}` with `via ∈ cd|pushd|import|get`), `ctx.cwd/loc/prev/stack/aliases/imports/history` with `@scope session|user`, `@by` uid, `@count` carried on `Facet::Children` and mapped in `get.rs`; verbs `cd`/`pushd`/`popd`/`import`/`context`; §7.10 relative resolution helper (alias → loc-relative → unique prefix → `E_AMBIGUOUS` hint, history never binds); user aliases read from `<config_home>/config.toml` `[aliases]` strings (also `[aliases.<name>] path`); Round-14 scripts stay rooted (`E_UNBOUND_IDENT` at the CLI boundary for ctx/alias names, prior `E_NOT_FOUND` retained); **740 passed** (720 prior + 20 new), fmt/clippy clean, docs Q01 baseline; ORD-135 `## RESULT` records shapes/hook/cap. Next: as ordered.

M2.5 **T136** done (2026-12-30, M2.5 closed): `@switches` derivation (`crates/codex-graph/src/switches.rs` + `seeds/rg.help.txt`) from captured help/man only; top-30 recorded constant, **27 effective** here (26 parsed + `rg` authored seed; `awk`/`kill`/`printf` absent from corpus), cache `<cache>/switches.json` schema 1 0600/0700 atomic; `bin.<name>.switches.<key>`, `@switches`, `@help`; `codex switches derive|list [--json]`; typed named-call validation in `codex-lang` before spawn (`E_TYPE` naming switch+expected type, `E_VALIDATION` for unknown long switch, no table unchanged, argv conversion `--glob=*.rs`/`--no-hidden`), proven by fake Host `calls.is_empty()` and marker-writing fake `rg`; `tests/M2.5-EXIT.md` (criteria 1–4, R33/R35/R36/R37, smoke, known limits); **757 passed** (740 prior + 17 new), fmt/clippy clean, docs Q01 baseline; ORD-136 `## RESULT` records list/table/cache/codes/probe. Next: M5 or as ordered.

M2.5 **sign-off** (2026-12-30): `docs/implementation/plans/M2.5-RESULTS.md` — 757 tests; `tests/M2.5-EXIT.md`; D271–D275 folded; R33, R35, R36, R37 closed. Next: M7.0 (ORD-137); M3 when the GPU is free; M3.5 (SR-16 model domain) after M3.

M7.0 **T137** done (2026-12-30): `codex service` — inline shipped unit templates (`crates/codex-cli/src/service_cmd.rs`: launchd `dev.codex.engine.agent.plist` with Label/ProgramArguments `[<current_exe>, daemon, run]`/RunAtLoad/KeepAlive.SuccessfulExit=false/logs under state/EnvironmentVariables, systemd `codex.service` ExecStart/Restart=on-failure/WantedBy=default.target, OpenRC `/etc/init.d/codex` + `/etc/conf.d/codex` print-only); verbs `unit` + `install|load|start|status|stop|unload|uninstall|restart|upgrade` with `--print` exact plan, `--json`, `--system` refusal `E_GRANT_DENIED` (M6), `--manager launchd|systemd|openrc|none`; `Manager` trait over enum + `Runner` live gate `CODEX_SERVICE_LIVE=1`; `install` writes one unit 0600, launchd bootstrap/bootout/kickstart(-k)/kill SIGTERM, systemd `--user daemon-reload`/enable/disable/start/stop/restart/show, status JSON `{installed,loaded,running,pid,unit,manager}` with parsers for `launchctl print`/`systemctl show` samples; socket `$XDG_RUNTIME_DIR/codex/daemon.sock` Linux / `~/Library/Runtime/codex/daemon.sock` macOS, state from `codex-write`; **769 passed** (757 prior + 10 CLI + 2 unit), fmt/clippy clean, docs Q01 baseline; ORD-137 `## RESULT` records templates, binary/state/socket rule, seam/gate, refusal/status. Next: T138 `daemon run`.

M7.0 **T138** done (2026-12-30): `codex daemon run` — signal-hook (`signal-hook = "0.3"`) SIGTERM/SIGINT graceful exit 0 (socket/lock cleaned, `daemon.json` `running:false`) and SIGHUP config reload with `reloads`; `daemon.lock` 0600 single instance (`E_CONFLICT` naming pid + lock), atomic 0600 `daemon.json` (`pid,version,started_at,uptime_s,state_dir,socket,epoch,workers:0,queue_depth:0,last_restart,mode:"foreground",running,reloads`), 0600 appending `logs/daemon.log`; Unix socket 0600 line-delimited `ping`/`status` (`E_PARSE`/`E_NOT_FOUND`, short timeouts, 50 ms idle); stale socket removed only when ping fails; default socket `CODEX_SOCKET` else Linux `$XDG_RUNTIME_DIR/codex/daemon.sock` / macOS `~/Library/Runtime/codex/daemon.sock` (never `$TMPDIR`, `sun_path`-checked); `service status --json` merges manager probe + `daemon.json` + live socket (`live,pid,uptime_s,version,socket,workers,queue_depth,last_restart,reloads,segment`, missing null); pure `segment.rs` §21.7.2 renderer (`SegmentOwn/SegmentMotion/SegmentInput/SegmentOutput`, seven priorities, exact glyphs/texts, <100/70 width rules, full/minimal/reduced motion) + `codex daemon segment --json --cols --motion --state`; **781 passed** (769 prior + 12: 2 daemon CLI, 5 segment CLI, 3 segment unit, 2 daemon unit), fmt/clippy clean, docs Q01 baseline; ORD-138 `## RESULT` records paths/codes/signals/state/segment rules. Next: T139 upgrade handoff.

M7.0 **T139** done (2026-12-30): upgrade handoff — `codex service upgrade [--to] [--drain-timeout] [--json] [--print]` with prepare (`daemon check` → `E_UPGRADE_CHECK`, nothing touched), drain (`E_RETRY`/`retry_after_s: 1` for new work, reads served, clean or checkpoint at budget), handoff (`handoff.json`, direct spawn `<to> daemon run --adopt`, old daemon exits via `handoff_exit`), verify (≤10 s socket status, ≤5 s `daemon check` health, schema epoch ≥ old), commit (generation n+1, two generation records, `handoff.json` removed) and rollback (`E_UPGRADE_ROLLED_BACK`, `rolled_back: true`, previous binary respawned with same journal); minimal `work`/`work_status`/`job_output` journal seam in `daemon_cmd.rs` marked M6 scaffolding (fsync per line, meta sidecar, checkpoint record); `codex daemon check`; **787 passed** (781 prior + 6 `upgrade_cli`; old stub test updated), fmt/clippy clean, docs Q01 baseline; ORD-139 `## RESULT` records shapes, codes, spawn path and rollback retention. Next: T140 client resume/motion tokens.

M7.0 **T140** done (2026-12-30): session resume + motion tokens — `<state>/journal/session-<id>.jsonl` (0600, fsync per record, `{seq,ts,kind,text?}`, seq read from disk across restarts) with socket `session.open|append|resume|list` (`resume` replays `seq > since`, gap `N-S`, `E_VALIDATION` beyond last seq; `session.list` raw `[{id,seq,last_ts}]`); CLI `codex daemon sessions [--json]` and `codex daemon journal <id> [--since] [--json]` read disk directly (daemon down); closed motion token table in `codex_proto::motion` (`motion.instant/fast/base/slow`, `rate.progress/spinner/wait`, `linear`/`ease-out`; full/minimal/reduced projection, reduced durations 0/active false) consumed by the segment renderer for `motion_active` and spinner cadence; SIGTERM+respawn resume test + offline journal test + token/reduced snapshots; **790 passed** (787 prior + 3 tests), fmt/clippy clean, docs Q01 baseline; ORD-140 `## RESULT` records shapes, seq rule, token location/values and reconnect path. Next: M7.0 exit/T141 checks.

M7.0 **T141** done (2026-12-30): closing task — motion tokens corrected to §21.19 (`instant 0/fast 80/quick 120/base 200/slow 300/hold 600/tick 100`; percent 4 Hz / wait 1 Hz derived; ease-out; virtual clock note; segment uses tick spinner + instant/base state change; T140 snapshots adjusted); real live checks passed on macOS launchd `dev.codex.engine.agent` (install→healthy→stop parked→start→uninstall; `tests/m7_live_check.sh`, cleanup trap) and in Lima VM `codex-ubuntu-26.04` systemd user scope (release build; unit print==installed; install→healthy→socket status→uninstall; VM stopped); `tests/M7-EXIT.md` (118 lines) maps Annex D exit criteria + R132–R147 with partials; Linux unused-var warning fixed; **790 passed** (adjusted snapshots, 0 failed), fmt/clippy clean, docs Q01 baseline; ORD-141 `## RESULT` records outputs and limits. M7.0 closed (pending push).

M7.0 **sign-off** (2026-12-30): `docs/implementation/plans/M7.0-RESULTS.md` — 790 tests; `tests/M7-EXIT.md`; D276–D280 folded; live launchd + systemd 259 VM checks passed. Next: M3 (GPU held by cards-full, 988 cards remaining); M3-DoR to write; M5/M8.0 re-consideration asked.

M3-DoR **written** (2026-12-30): `docs/implementation/plans/M3-DoR.md` — D1–D7, tasks T142–T146, the three Annex D gates. **Dispatch of T142 held until cards-full ends** (owner rule: order M3 when the GPU is free); cards-full alive, 988 cards remaining at write time. Owner ask (undelivered clarify, repeated in chat): carry on with M3-DoR only (default), or CPU-only T142 now with the gates deferred, or M8.0 in the wait.

## Lease-window schedule (owner-ratified, 2026-12-30)

Owner: "then after m8, schedule to follow, m6, m8.5, m6.5, m6.7, m7.5, m5, m9. until that time
the gpu lease will have progressed considerably." (Earlier: "go for the m8, and also schedule
afterwards the milestones that actually are not affected by gpu lease or the text that the
extraction processes. if they need the maps of the text and in general they may be incomplete
because we havent dealt with the batch extraction leave them for after the lease.")

**Order (fixed):** M8.0 (running, ORD-142…147) → **M6 → M8.5 → M6.5 → M6.7 → M7.5 → M5 → M9.0**
→ then, the GPU lease having progressed considerably: **M3 → M3.5**.

| # | milestone | GPU | extraction text | why here |
|---|---|---|---|---|
| 1 | **M6** Routines and polish — jobs as nodes, cron, seed build, `codex-elevated` | no | no | the job substrate the later plans and sweeps run on; its "reranker behind a flag" slice is the one model-dependent piece and stays behind the flag until M3.5 |
| 2 | **M8.5** Contract and top-down resolution — envelope + nodes + result chain, arbitration with leases, slot resolver, `net.*` cells | no | no | the resolution core M6.5/M6.7 plans are built on; its TUI ghost/popup slice lands with the TUI family, `net.listeners` partial is spec-noted |
| 3 | **M6.5** Intent compiler — intent parser + grounding dictionary, capability registry + ensure, typed plan + dry-run + undo, verification, txn record | no | no | dictionary/grammar parser; any LLM-assisted path goes through the model registry and is flag-off until M3.5 |
| 4 | **M6.7** Toolchains and grounding — toolchain grammar/id/lock, families, provider table, grounding pipeline, learning layer, artifact registry | no | no | spec says explicitly "no model needed to plan"; grounds from the captured man/help/completions corpus |
| 5 | **M7.5** Dev domain — dev/container registered, subdomains, language/filetype/db defaults, lsp, extension families | no | no | spec says "no model needed"; builds on M6.7's extension families |
| 6 | **M5** Machine coverage — zsh/bash adapters, `pkg` (brew/apt/nix) with metadata ingestion, shells + endpoints, provider table | no | no | closes the remaining M2.5 carry-overs; its TUI 3-pane row is not built here (TUI family is out of this window) |
| 7 | **M9.0** The codex network — codex-net, DRISL, federation, node domain, share, workspace sets, model serving, FSKit | no | no | Ring 4; model serving is protocol only until a model is served (M3.5) |
| — | *after, lease progressed* **M3** Semantic tier | **yes** | **yes** | gates need the GPU free; embeds the card descriptions |
| — | *after* **M3.5** Model domain (SR-16) | **yes** | **yes** | roster gates, coding gate, tuner, characterisation pipeline need the models/GPU |

**Out of this window:** the TUI family (M5.5, M5.5b, M5.7, M5.9), the TUI slices of M5/M8.5
(3-pane, ghost/popup) and every `@desc`-dependent surface — scheduled after M3/M3.5 (not yet
ordered). M5's exit in this window covers the adapters, `pkg`, shells/endpoints and the provider
table; the 3-pane criterion is moved with the TUI family (recorded in M5's DoR when written).

Fresh do-overs: the owner's re-consideration is answered for M5 and M8.0 by this schedule.

**CI red (2026-12-30, owner)**: the `ci` runs on 52784978455 and 52773738708 fail two tests — macOS `m4_exit` (recall for agent `hermes`: limit 8 taken before the agent-grant/scope filter, so on the GA runner no in-root card survives) and ubuntu `run_set_cli` (`contains("at 1:1")` passes only by substring accident when the column is 1:10x). ORD-148 written; runs **after ORD-142 (T147) and before ORD-143 (T148)**; also adds `--no-fail-fast` to the CI test step so all failures surface.

- T147 (ORD-142): `codex-ground` type-universe seed (merged `type.*` records, recognition with probe seam, `seed@*`, `codex type`, deterministic `harvest/seed/build_types.py --check` in CI) — done; next ORD-148 CI fixes before ORD-143.

- ORD-148 (CI red): recall scope/agent grant now applied before the limit cut (`recall_filtered`, starvation regression); exact span-line assertions in run_cli/run_set_cli; CI `--no-fail-fast`; 808 tests; push waiting on remote-write guard.

- ORD-143 (T148): `codex-pkg` catalogues (brew/nix/debian/arch/alpine), `pkg` cells, atomic store, refresh job + lock, deterministic `seed/pkg` (887 KB, `--check` in CI); 829 tests; live brew refresh 16,841 records; push pending.

- ORD-149 (CI round 2): scrubber long-base64 rejects `/` path runs unless `+`/`=` (runner-shaped TMPDIR reproduction 13 failing -> 276 passed/0); generic text/UTI/OS yields to Dockerfile filename rule; service socket XDG/fallback tests; 833 tests; push pending.

- ORD-144 (T149): popularity (brew analytics 90d when present; within-ecosystem log normalisation), transparent ranking weights/pros/cons, 51-entry capability vocabulary + deterministic classifier, `codex pkg candidates|classify` and `capability.<cat>@candidates`; seed brew curated with dupe providers; 847 tests; push pending.

- ORD-145 (T150): Nix meta sweep (`codex pkg sweep` <30s warm, `<cache>/nix/meta.json`, `@last_run`), option parser (`codex pkg options`), counter-offer (`codex pkg counter-offer`), `pkg.nix.option.*` cells; 854 tests; push pending.

- ORD-146 (T151): pkg search (offline TF over name/summary/description/categories/tags, ranked with reused ranker, source manager named in hits, pkg.default per host), pkg.default cell; 862 tests; push pending.

- ORD-147 (T152): M8.0 closing — tests/M8.0-EXIT.md (862 tests), benches/M8.0.md (brew 22.8s, nix sweep 2.8s, search 3ms warm, seed shas), seed reproducibility (--check PASS); push pending.

M8.0 **sign-off** (2026-12-30): `docs/implementation/plans/M8.0-RESULTS.md` — 862 tests; `tests/M8.0-EXIT.md`; D282–D286 folded; live checks passed. Next: **M6** (routines and polish: jobs as nodes, cron, seed build, `codex-elevated`) — no GPU, no extraction text; then **M8.5** (contract and top-down resolution), **M6.5** (intent compiler), **M6.7** (toolchains and grounding), **M7.5** (dev domain), **M5** (zsh/bash adapters + `pkg` without TUI), **M9.0** (codex network Ring 4); then the GPU lease having progressed: **M3** (semantic tier) → **M3.5** (model domain, SR-16). The TUI family (M5.5–M5.9) and TUI slices of M5/M8.5 follow M3/M3.5.

- ORD-148 (T153): M6 — `codex-jobs` (`jobs.<name>` domain + facets, `jobs.toml`/`jobs.d`, restart adoption), `codex-cron` (5-field + macros, runs inside `codex daemon run`), `codex-elevated` (allowlist in `elevated.toml`), seed build job (`codex seed check|install`), `job.run` audit records; companion `is_runtime_env_key` (`__CF*` out of `env.*`) and platform-aware pkg tests.

M6 **closed** (2026-12-30): `docs/implementation/plans/M6-RESULTS.md` — 889 tests; `tests/M6-EXIT.md`; `benches/M6.md`; D287–D288. Next: **M8.5** (ORD-151, T155 — contract and top-down resolution).

- ORD-151 (T155): M8.5 — `codex-contract` (envelope states, node kinds, executor, result chain, lease arbitration), `codex-slots` (kinds, deny sets, ranking, `2/5` counter, `plan`), `codex-net` (`net.*` cells + parsers); CLI `contract run|check|dry-run|status`, `slot resolve`, `plan`.

M8.5 **closed** (2026-12-30): `docs/implementation/plans/M8.5-RESULTS.md` — 932 tests; `tests/M8.5-EXIT.md`; D289. Next: **M6.5** (order to be written).

- ORD-152 (T156): M6.5 — intent compiler: `codex-intent` (six fields, grounding, capabilities with the licence column and `ensure`, typed plan DAG, dry-run naming every enumerated set, execution through the M8.5 contract executor, verification against the Photos library count, `txn.<id>`, undo), CLI `intent plan|run|verify|report|undo|list`, MCP `intent.plan/run/verify/report` (bounded to 20 items).

M6.5 **closed** (2026-12-30): `tests/M6.5-EXIT.md`; D-note in the order RESULT. Next: **M6.7** per the lease-window order.

- ORD-153 (T157): M6.7 — toolchains and grounding: `codex-toolchain` (id grammar, named layers + TOML extension families, capability providers across layers, the man/--help grounding pipeline into `tool.<bin>` cards with per-field confidence + source spans, proposal slicing, card cache, artifacts + lock + gc), CLI `toolchain list|show|use|ext|lock|gc|ground|cards`, resolvers `toolchain` and `tool` mounted.

M6.7 **closed** (2026-12-30): `tests/M6.7-EXIT.md`; D-note in the order RESULT.

- ORD-154 (T158): M7.5 — dev domain: `codex-dev` (subdomain toolsets as TOML data, `dev.lang.<id>` rows + PEP 668 + `dev.lsp`, `dev.files.<type>` views over `fs`, `dev.db` first-query ensure, `dev.edit` user/agent, ext → subdomain mapping, `container` root domain with the write gate), CLI `dev tree|lang|lsp|edit|db|files` and `container ps|images|version|limits|run`, `dev`/`container` resolvers mounted.

M7.5 **closed** (2026-12-30): `tests/M7.5-EXIT.md`; D-note in the order RESULT.

- ORD-155 (T159): M5 — machine coverage: shell rc engine (`codex-formats` `bash.rs`/`zsh.rs`: parse, byte-exact splice, resolve, validate; zsh/bash facades; load orders; ENV surfaces), `shell.installed`/`shell.endpoints`/`shell.config.*`, the provider table (`provider.rs` + `providers.toml`, `provider.<op>`, `codex provider list|which`), `pkg.default` + `pkg.search.<term>` with named sources, `pkg.nix.profile` elements, `CODEX_DEFAULT_MANAGER` override; 980 tests.

M5 **closed** (2026-12-30): `tests/M5-EXIT.md`; carried item: zsh/bash adapters as `Adapter` trait impls once `document.rs` is in scope.

- ORD-156 (T160): M9.0-A — codex network foundation: `codex-netnode` (Ed25519 identity, roster CRDT event log + conflict rules, signed invites + short code, DRISL/CID, DRISL-framed op protocol over loopback, signed capability catalog, per-node grants default-deny, hash-chained audit with roster epoch), `node` domain seam in `codex-graph`, `codex net …` CLI; 991 tests. Part B (T161): dispatch, namespace overlays, model serving, `codex-share`. Part C (T162): FUSE/FSKit mounts, workspace sets, libp2p federation, full acceptance.

- ORD-157 (T161): M9.0-B — dispatch/model/shares: `codex dispatch <peer|local>` (script language, overlay, `run` allowlist, bundle run), ops DISPATCH/EVAL/RUN_EXTERNAL/PLAN/COMMIT/ROLLBACK/SUBSCRIBE/JOB_*/BLOB_*/BUNDLE_*/SHARE_*/MODEL_* (31 implemented), model serving stub with `models.serve` bounds and `net model infer` via `models.<slot>.default` binding, `share.rs` (128 KiB BLAKE3 block list, per-share key, conflict copies, tombstones, mirrors) and `net share …`/`net bundle …` CLI; audit split in/out chains; 999 tests. Next (T162, M9.0-C): FUSE/FSKit mounts, workspace sets/home attach, libp2p federation, iroh transport, full acceptance battery.

- ORD-150 (T154): config palette + secrets vault — `codex config get|set|list|defaults|edit|reset|schema` (10 sections, typed, provenance, defaults omitted unless `--all`, byte-identical repeats), new crate `codex-secrets` (`~/.codex/.secrets` JSON v1, Argon2id → HKDF → AES-256-GCM DEK wraps: password / BIP39 12-word recovery / auto-unlock key, XChaCha20-Poly1305 entries, 0600/0700 perms), `codex secret …` CLI (init/set/get/list/rm/recover/rotate-password/unlock/forget/export/import age|sops|json), daemon-held DEK (unlock chain store → tty → `CODEX_SECRET_PASSWORD` → locked, `vault.status`/`vault.get` socket ops, zeroize on stop), public `codex_secrets::keychain` helper; record D296; 1007 tests; `tests/CONFIG-SECRETS-EXIT.md`.

- ORD-159 (T163): M9.0-C **partial** — keychain node keys (`codex_secrets::keychain`, `dev.codex.engine.net.<node>`, file fallback), roster verbs `net remove|reauth|leave` + gate denies non-members (`refresh_log`), workspace sets (`share.kind = workspace`, `paths`, `require_replicas`) + `codex home attach` (per-file BLAKE3 verification, recorded), mount plan per platform (FSKit → FUSE-T / fuse3; no driver → address layer still works); **iroh transport carried**; record D297; 1011 tests; `tests/M9.0-C-EXIT.md`.
- ORD-159b (T163b): iroh transport delivered — `Link`/`Connection`/`Listener` stream abstraction keeps the protocol sync; `IrohTransport` on iroh 1.7.0 (endpoint key = node key, so endpoint id = node id; ticket `iroh:{node,endpoint}`; `Minimal` local-only / `N0` production); `net serve --transport iroh [--no-relay]`, `net join --peer iroh:…`, `net status` transport+ticket; `tests/m90c_iroh.rs` exchanges CAPS+GET over iroh (2 processes, loopback direct); M9.0-C row 1 PASS; D297 follow-up; carried: live mount with a driver, attach-from-mirror, relayed path, libp2p; pre-existing `upgrade_cli` flake at `aeaa9bd` (ORD-167).
- ORD-160 (T164): M9.0-D — federation (signed peering records `Op::Peering`/`PeeringRevoke`, `net peer add|list|revoke`, per-direction expose/ask enforced both sides, audit with peering CID + epoch), libp2p 0.57.1 transport (TCP+Noise+yamux, libp2p-stream `/codex/1`, ticket `libp2p:<multiaddr>`, direct loopback only), M9.0 acceptance battery `tests/M9.0-EXIT.md`, adversarial sweep (DRISL depth guard, roster equivocation check, manifest hardening, grant fuzz); D298; **1021 tests**; carried: relay/DCUtR/AutoNAT/rendezvous, over-quota (M3.5), Linux VM row, live mount.
- ORD-161 (T165): SR-13 implemented — tree-sitter-nix 0.3.0 read-only reader (`NixAdapter`, tolerant-outer 11/13), `config."<file>.nix"` view (ConfigViewResolver + Format::Nix index tier), `sys.nix.*` host family + bin via nix profiles, `pkg.nix.option.<path>.<field>` from mkOption modules (`codex pkg options --module --ingest`); D299; `tests/SR13-EXIT.md`; carried: no nix writer/evaluator, heuristic type normalisation.

- ORD-162 (T166): M5.5 terminal workspace delivered — `codex-tui` (layout/keys/bars/micro-pane engine: ports.new_listener, proc.exit, search.progress, git.state, diff.pending; find modal 4 sections with nucleo + gate-committed inline edits; prompt ghost/popup, Enter never accepts ghost; themes catppuccin-mocha/gruvbox-dark/terminal/mono with AA lint; jobs sheet; idle deadline), `pty` relay (portable-pty + vt100, handover detection), `codex tui` headless modes; **1062 tests**; `tests/M5.5-EXIT.md`; D0300. Carried: graph-backed find/bar loaders, live PTY in the loop, NFR17–20 p95 benches, 7 of 12 micro-pane rules.

- ORD-163 (T167): M5.7 journal/bars/glyphs/metrics delivered — new `codex-journal` crate (8 KiB fixed card slot rewritten in place, append-only JSONL records with BLAKE3 `prev_hash` chain, close footer `{end, records, digest}`, reader tolerates torn tail / corrupt line / unknown kind / seq gaps, `reopen` for resume, catalog list/find/reindex, bounded deterministic preamble, echo renderer with the single scrubber, `journal-fixture` bin for SIGKILL tests), `codex-tui` glyph/border tokens (§21.13 tiers + border families), `@hist` rings (120 samples, braille sparkline / blocks fallback / hairline gauge), 3 metric widgets (cpu, mem, disk io; sampled only while open — cpu/mem 1 Hz, disk io 5 s; ~1 µs per cpu sample, ~1.1 ms/s full set), find 4th section (sessions), session echo view, ASCII profile across every screen; `codex session new|append|close|list|find|show|check|reindex|preamble|export`; `codex tui --widgets --ascii`; `tests/M5.7-EXIT.md`; D0301. Carried: disk io at 5 s not 1 Hz (sysinfo IO counters ~5–12 ms per refresh on macOS; spec nominal 96 µs is lower), journal not yet wired as the TUI's live recorder (write path is the CLI/writer), no sqlite/derived store yet, SIGKILL test uses the shipped fixture binary.

- ORD-164 (T168): M5.5b depth/pointer/fonts/themes delivered — layer compositor with scrim (bars never scrimmed, modal 0.55, dock/popup 0.35, foreground-job scrim after 100 ms at depth.job_alpha 0.35 excluding prompt/host panes), gradients ({from,to,dir,max}, ΔE<8 flat, degrade truecolor→256→flat), view strip (work/sessions/jobs/metrics/planes; Alt+1…9, Ctrl+Shift+Tab, :view, click), mouse (reporting exactly ?1000h?1002h?1006h, SGR parse, hit list, click-on-release, raise on click, backdrop click), glyph tiers nerd→unicode→ascii with `:glyphs test` (table, tier switch, CPR width probe, final answer), font set (15 families + Symbols Nerd Font Mono, candidates with licences; `codex fonts install` offers and needs --yes; stub installer for tests), six curated themes (nord, tokyo-night-night, rose-pine, solarized-dark added; palettes from the bench) + `theme = terminal` (OSC 10/11/4 derivation, WCAG clamp, muted derived), `codex theme list|check`; `codex tui --view --glyph-tier --glyphs-test`; `tests/M5.5b-EXIT.md`; D0302. Carried: the spec's 25-theme curated set is only six in this slice (order said six; R91/D59 name 25; tron-legacy has no bench palette), nerd icon codepoints are the Font Awesome block (generated-from-NF table not built), no real font payload/installer (offer + stub only), gradients are modelled and drawn on the top-bar token but not yet wired to every chrome row, wheel scrolling is a no-op, modal inner focus from a click is not wired, `Ctrl+Tab` stays pane cycling (views use Ctrl+Shift+Tab).

- ORD-165 (T169): M5.9 planes/env cells/glyph grammar/25 themes delivered — codex-graph `planes.rs` (PlaneSet, chain with ●/+/~/←/✕ marks, user-login vs user-shell rows) and `env_card.rs` (12 curated cards, tiers documented›verified›observed›inferred, JSON load_dir, bin.<cmd>.env cells); codex-tui `planview.rs` (3-pane view: sidebar + grouped tree + chain/edit modal, secrets masked, staging + Ctrl+S through the write gate with outside-root refusal + Ctrl+Y consent), `viewport.rs` (3-pane rects, collapse under 80 cols), `grammar.rs` (§21.13.2 table, safety bans, audit, CPR missing-glyph findings — Menlo braille → blocks fallback), `cursor.rs` (§21.20 location cursor: graph dots ▦ / fs slashes ▸, prefixes, tree block, parse/resolve), glyph state marks aligned to ✓ ! ✕ ● ◇, GlyphTest.record_width(s); 25 curated themes (bench palettes + tron-legacy fan palette CC BY-NC-SA) — theme check passes for all 25; CLI `codex env` (chain, @plane, --planes, bin cards, set through gate, fixture) + `codex get env.X@chain` + `codex tui --planes/--cards`. `tests/M5.9-EXIT.md`; D0303; suite 1106. Carried: @chain/@doc/@values facets not in the codex-proto facet vocabulary (served by `codex env`/`env.X@chain` route instead; adding them to proto is out of this order's scope); no real host probing for cards (curated seed + JSON dir; `man`/`--help`/runtime observation carried); card cells carry doc/values in @desc (no @doc/@values facets); unset via the write gate (Op::SetRemove on keys) not wired; location cursor modelled + tested but not yet wired into the prompt/bars; sibling planes (launchd/daemon) read-only rows come from fixtures, no live plane capture; `agent:<id>` env files not read from disk.

- ORD-166 (T170) convergence A delivered — `codex-formats/src/shell_adapter.rs`: `impl Adapter for ZshAdapter/BashAdapter` (parse/plan/validate over the shell document; anchors shell_statement, shell_statement_remove, shell_append_line), `EnvAdapter` for `/etc/environment` + `environment.d/*.conf` (anchors env_value, env_append_line, env_line), `adapter_for_path`, `is_env_surface`, shared write path `plan_adapter_write` → `commit_adapter_write` (root containment + consent, CAS, atomic rename); `codex-proto` 10 intent facets (text, actors, goal, objects, constraints, success, plan, state, report, confidence); `codex-intent` intent facets set on the intent cell + field cells, `Capability.chain` (present → on-demand → package-manager → cannot), on-demand runners (nix run, uvx, npx) as the install path with the plan ensure step naming the runner, `lease.rs` (write-set keys, TTL 120s, fencing token, `acquire_plan_lease`/`release_lease`/`LeaseBlock`), `Engine::run` acquires/releases and records `lease` + `blocked_by` (E_BUSY); `codex-lang` `intent.plan|run|verify` builtins + `Host::{write_grant, intent_call}`, `Ctx::intent_call/write_granted`; CLI: zsh/bash views in `addr.rs` (`shell.zsh.config.*`, `shell.bash.config.*`, `shell.config.zsh.*`), adapter path in `write.rs::set_cell`, `--allow-outside-state` on `codex set`, CliHost intent_call/write_grant. Tests: codex-intent/tests/convergence_a.rs (5), codex-lang/tests/intent_builtins.rs (3), codex-cli/tests/convergence_a.rs (5); suite 1119. D0304; `tests/CONVERGENCE-A-EXIT.md`. Carried: codex-write `select::all()` (out of scope) still registers json/toml/fish only — zsh/bash/env writes go through `codex_formats::plan_adapter_write`/`commit_adapter_write` rather than the gate's registry, so they carry no `.codex-state` commit history/rollback entry; fish keeps the gate path; the lease table is process-wide (`LEASE_TABLE`) not persisted across processes; `intent.run` in a program executes through the contract executor with the real host graph.

## T173 release hardening (2026-12-31)

- Cold start inside the Annex I budget: `codex get` 58.7 ms median (was 292 ms; lazy `NetResolver`).
  `benches/RELEASE.md`, `benches/startup_bench.py`, `CODEX_STARTUP_TIMING=1`.
- Release: `.github/workflows/release.yml` gates + 4 targets + draft release; `install.sh`;
  `codex --version` = `Cargo.toml` version.
- Fuzzers: `crates/codex-fuzz` (5 seeded, 5 s-capped targets in `cargo test`).
- Docs site refreshed (`site/index.html`); side-sprint S1 darwin capture done (53/88 present).
- Exit: `tests/RELEASE-HARDENING-EXIT.md`; record D307.

## T174 CLI surfaces (2026-12-31)

- `codex eval`/`e` (expression, stdin, REPL, `-f`), `codex script`/`s`, hidden `run`, path-as-command,
  bare-`codex` default mode (`CODEX_CLI_MODE` > `cli.mode` > `repl`), `[cli] mode` palette section,
  aliases `i e s j m`. Exit: `tests/CLI-SURFACES-EXIT.md`; record D308; spec §17.6.

## T175 CLI domains and help (2026-12-31)

- Domains `graph act machine config net daemon trust` + surfaces `tui eval script session mcp`;
  registry-driven help (`codex help`, `help <domain>`, `help all`, leaf footers), old top-level
  names as hidden aliases, colour spec, 96-column screen. Exit: `tests/CLI-HELP-EXIT.md`; record
  D309; spec §17.6 rewritten.

## T176 the daemon domain (2026-12-31)

- Unit names `dev.codex.engine.daemon` / `codex-daemon.service` / `codex-daemon`; the everyday
  four; system scope runs as the installing user (`UserName`/`User=`, state stays the user's,
  elevation only for the unit write and the system manager call); `daemon.mode` user|system.
  Exit `tests/DAEMON-DOMAIN-EXIT.md`; record D310; spec §18.2 rewritten.

## T143 the semantic index sidecar (2026-12-31)

- `codex_index::semantic`: vectors.bin (48 sign bytes + 384 int8 per unit) + vectors.meta.json
  under `semantic/<contract_hash>`; Hamming → int8 rescore; E_INDEX_VERSION gate; shadow flip via
  `refs/semantic` + rollback; `codex graph index semantic-build|semantic-status|semantic-rollback`.
  Exit `tests/M3-T143-EXIT.md`; record D311; M3-T143-RESULTS.md. Next: T144 (RRF/hybrid router),
  T145 (rebuild over the full corpus + eval/latency gates).

## T144 hybrid recall and the router (2026-12-31)

- `codex_index::hybrid`: RRF k=60 fusion (lexical 1.0, dense 0.8) with provenance; router class
  table (natural_language/package_intent → hybrid, path/name/flag → lexical); `--mode auto|lexical|
  hybrid|semantic`; `degraded: semantic` recorded on any dense failure; `graph recall` JSON object
  with `--mode`, legacy array without. Exit `tests/M3-T144-EXIT.md`; record D312;
  M3-T144-RESULTS.md. T145: node-unit sidecar + eval/latency gates.

## T179 convergence C (2026-12-31)

- Gate adapter registry: zsh/bash/env adapters in `codex-write::select::all()` — `graph set` on a
  shell rc / ENV surface plans and commits through the gate (history, rollback, CAS re-plan).
  On-demand runners executed by `act run` (`Goal::Install`, `RunOptions{allow_runners}`, `--yes`,
  `--dry-run`; `E_GRANT_DENIED` without the grant; `E_EXEC` step failure). Section facets
  `@chain`/`@doc`/`@values`/`@capabilities`/`@providers` in codex-proto and the graph dispatch
  (null + reason for a cell without the facet); `config env unset` through the gate; `dash` through
  the bash adapter (`shell.installed.<name>`). Exit `tests/CONVERGENCE-C-EXIT.md`; record D313;
  CONVERGENCE-C-RESULTS.md. Remains carried: env card man/`--help`/runtime probing.

## T180 daemon arbiter (2026-12-31)

- Cross-process leases: the lease table lives in the daemon (`leases.json`, persisted monotonic
  fencing token) behind the socket ops `lease.acquire` / `lease.renew` / `lease.release` /
  `lease.list`; `Engine::run` consults the arbiter (`E_BUSY` + `blocked_by` naming holder and
  pid/host; unreachable → process-local fallback recorded `lease_source: "local"`);
  `codex daemon status --json` lists live leases. Exit `tests/DAEMON-ARBITER-EXIT.md`; record
  D314; DAEMON-ARBITER-RESULTS.md. Carried: a renewal heartbeat for runs longer than the TTL.

## T181 TUI wiring A (2026-12-31)

- The workspace wired to the graph: live session recording from the interactive loop (prompt /
  eval / output records, footer on quit, readable prefix on SIGKILL), running sessions listed via
  the catalog merge, derived session store (`store/<id>.json`, full-text `session find`,
  `session reindex` rebuilds), `session."<id>"` cells in `codex-graph` (nine §22.1 facets),
  live metric sampling loop (cpu/mem 1 s, disk io 5 s; idle wake 1 s), wired interactive default
  (graph pane body, live bars, prompt input, live views) and the documented harness
  `codex tui --harness "<script>"`. Exit `tests/TUI-WIRING-A-EXIT.md`; record D315;
  TUI-WIRING-A-RESULTS.md. `codex j session <verb>` resolves like `codex j <verb>`.
  Carried: lazygit handover, real-terminal NFR measurements.

## T182 TUI wiring B (2026-12-31)

- Workspace finished: `:git` runs lazygit in the native pane through the PTY relay (absent →
  message); wheel scroll and modal click focus (`modal:find:<section>:<row>`, `modal:jobs:<row>`);
  gradients at the three §21.16.4 chrome spots (depth-aware, flat pairs paint nothing); nerd tier
  offered by `config fonts install --nerd-tier` (external fetch with consent, no payload — blocker
  recorded); location cursor in prompt and bars (both notations); plane edit `Ctrl+U` unset →
  gate `Op::SetRemove` with the `before` word, fish cells `root.<VAR>`. Real-terminal NFR numbers
  in `benches/TUI-NFR.md` (idle CPU 0.59–0.79 %, input median 0.09–0.12 ms, frame avg ≈3 ms at
  120×40; `codex tui --bench-frames N`). Exit `tests/TUI-WIRING-B-EXIT.md`; record D316.

## T184 Convergence D (2026-12-31)

- Language/workspace/net seams closed: `codex eval --grant` grants `intent.run` (default read-only
  host; `Engine::run_with(allow_runners = grant)`); `get(cell)` graph-read builtin
  (`Host::read_cell`) returning value / `null` typed absence; TUI slot UI wired to the graph
  (`Live::refresh_slots`: `bin` command + path candidates; ghost with Enter-never, popup ≤5 with
  `n/5` counter and evidence, `Up`/`Down`/`Tab`/`BackTab`/`Ctrl+Space`/`Esc`/`Right`/`Ctrl+E`);
  `net.addr.public` opt-in probe in `codex-net` (`net.public_probe = true`, plain HTTP, cached
  TTL 300 s, provenance `probe`/`cached`, failures null + reason); intent facets re-verified from
  T170. Exit `tests/CONVERGENCE-D-EXIT.md`; record D327.

## T185 Convergence E (2026-12-31)

- Dev/package seams closed: `dev.files` resolves against the graph root (home) with path forms
  `dev.files."<path>"[.<field>]` and `dev.files.types.<mime>`; `dev.lsp.installed` rows with
  resolved path/reason; `codex machine devenv baseline --plan` rows (report-only by decision D328,
  `--yes` refused); `pkg.search.<term>` adds the manager CLI search rows cached with a TTL and a
  typed `E_NOT_FOUND` when no manager is on PATH and the catalogue has no hit; providers carry
  `resolved`/`reason` in `@capabilities`; `env.<NAME>@doc/@values` fall back to the deterministic
  `--help` probe cached with a BLAKE3 content hash; `bin.<cmd>.env[.<NAME>]` serves the card.
  Exit `tests/CONVERGENCE-E-EXIT.md`; record D328.

## T186 M3.5 part 1 (2026-12-31)

- The `models` root domain CPU half: roster seed (4 adopted + the D265 candidate) +
  `codex-graph::ModelsResolver`; `codex models list|enlist|unlist|bind|unbind|status|tune|why`;
  profiles minimal/standard/full; the five binding cells, `models.effective`, `models.coverage`,
  `E_MODEL_NOT_ENLISTED`/`E_MODEL_UNAVAILABLE`, node targets (not served locally); the tuner
  (85 % RAM budget, §30.7 knobs, MoE placement, engram, version + audit, overrides, why);
  `models/` folder with the generated roster table. Exit `tests/M3.5-EXIT.md`; record D329.
- Pending part 2 (GPU-bound): `eval/coding/` gate, `codex models bench`, `tune --measure`.

## T187 M9.1 part A (2026-12-31) — partial

- Landed: libp2p traversal composed + non-local multiaddrs accepted; node key in the credential
  store with one-step migration + typed E_KEYRING_LOCKED; net remove/reauth verified.
- Carried (D330): iroh relayed path offline test (local iroh-relay server), roster gossip without
  net sync, remote node.<alias>.graph.get/tree, two-network N9 peering.

## T187 M9.1 part A continuation (2026-12-31) — carried three landed, all six PASS

- iroh relayed path exercised offline (local relay server, custom RelayMode, relay-vs-direct
  selected path asserted, E_UNAVAILABLE/E_TIMEOUT); roster anti-entropy over HELLO (no net sync);
  remote node.<alias>.graph.get/tree under graph.read with E_GRANT_DENIED and mapped errors; N9
  2+2 peering verified (`m90d_federation`). 1257 tests; D330 updated; exit rows all PASS.
- Carried onward: the full host resolvers (machine/models/dev) are not mounted server-side for
  `node.<alias>.graph.*` (the base host graph `env`/`fs`/`bin` is).


## T188 M9.1 part B (2026-12-31) — M9 complete

- Shares: XChaCha20-Poly1305 per-block sealing replacing the keyed-BLAKE3 construction;
  ciphertext-only mirror role (`codex net mirror attach|list`, key withheld from a mirror,
  mirror `SHARE_PUT` refused, `share.mirror` = read-only capability); block-delta push (each
  wanted block once) and pull (`reused_blocks`), join seeds the blob store.
- Home: `codex home attach|status|detach` — restore + mount view (FSKit → FUSE-T → fuse3, typed
  `E_MOUNT_NO_DRIVER` gap), status with replicas/policy/conflicts, detach keeps files.
- Model serving: `codex models serve <id>@<variant> [--class]`; streaming (`STREAM` + `VALUE`),
  schema/grammar gate (`E_GRAMMAR`), quota (`max_concurrent`, `max_requests`/`window_secs`,
  `E_QUOTA`), `net model infer|embed|rerank` through `models.effective`, local fallback
  (`coverage degraded`), audit op names conformed to §30.17 (`model.infer` …).
- Exit `tests/M9-EXIT.md` (Annex D nine rows; Linux row CI-only, `ci.yml` `rust · ubuntu-24.04`);
  bench `benches/M9.md`; record D331; results `M9.1-B-RESULTS.md`.
- Carried: DRISL float-text gap (embedding vectors cross as text; schema synth emits integers),
  inference still the stub (embed is the real path), live mount needs a driver host, audit fsync
  dominates remote RTT.

## T189 release packaging (2026-12-31) — release candidate 0.1.0-rc.1

- Version `0.1.0-rc.1` across the workspace (every crate inherits; `codex-secrets` moved off its
  own `0.1.0`); `codex --version` agrees; CHANGELOG entry; README Install section (Homebrew tap
  `tmaone/homebrew-codex`, `install.sh`, source) + status badge; `docs/README.md` Releases.
- Packaging: `packaging/homebrew/codex.rb` (+ `pin-sha256.sh` for the digests),
  `packaging/linux/codex-daemon.service` (systemd user unit), repo-root `install.sh` both legs
  (sha256 required, Linux unit placement, `CODEX_RELEASE_BASE`/`CODEX_SOURCE_BASE`/`CODEX_TARGET`),
  `packaging/tests/{install_local,audit_formula}.sh` (4 install legs + 7 formula/unit checks),
  `packaging/README.md`. Cold start re-measured 51.3 ms median; record D332; exit doc
  `tests/RELEASE-PACKAGING-EXIT.md`.
- Carried: `brew audit --strict` runs only once the tap + published asset exist; formula digests
  are placeholders until `pin-sha256.sh`; the tarball does not carry the unit (release.yml out of
  scope — install.sh fetches it); `site/` out of scope; Linux numbers from CI on the tag.
- Next: the researcher pushes `v0.1.0-rc.1`, pins the tap, publishes the draft release.

## T190 M3.5 part 2a — the eval harnesses (2026-12-31)

- `eval/coding/` — the codex-proficiency gate (D270): `GATE.md` thresholds frozen before any
  measure, 8 committed tasks, deterministic scorer over the five dimensions (tool calls/typed
  args, framework, chains, code+terminal quality against tests, safety), scripted `stub` (1.00,
  pass) and `stub-bad` (0.75/0.75/0.75/0.50/0.50, fail) answerers, `run.py`, 14 scorer tests.
- `eval/models/` — the characterisation pipeline docs + `characterisation.schema.json`;
  `codex models bench <id> [--suite|--combo|--list] [--json]` (`crates/codex-models/src/bench.rs`)
  writes `state/models/bench/<id>.json` + a `bench` audit line, combos minimal/standard/full; a
  real model with no weights is `E_MODEL_UNAVAILABLE`.
- Folder: `models/findings.md` §6, `models/benchmarks.md` §9 (dated stub rows), `models.md`
  harness links + true CLI examples; `tests/M3.5-EXIT.md` rows 5–6 updated; exit
  `tests/M3.5-EVAL-EXIT.md`; record D333.
- Pending part 2: the first real measure (gate on 4B/35B, speed/quality/weights-hash probes,
  `tune --measure`), the transcript runner (`run.py --model <id> --transcripts <file>`).

## T191 convergence F — the platform seams (2026-12-31) — six seams closed, one gap recorded

- **Lease heartbeat** — `codex daemon lease --key <k> [--ttl <s>] [--no-renew] -- <cmd>`
  (holder `lease:<pid>`, renew every `ttl/3`, release at exit); test ttl 4 s, `sleep 8`: the
  renewal moves `expires_at` and blocks the next caller; `--no-renew` control expires and is
  granted. `daemon lease` help row.
- **`service upgrade --system`** — T176 refusal lifted: same handoff, system-scope `ServiceContext`;
  `scope` + `unit` in `--print` and the result; generation-1 handoff test.
- **`codex elevated install|status|remove`** — helper `libexec/codex-elevated` 0755 + sudoers
  0440 by `sudo -n install`; `CODEX_ELEVATED_ROOT` fixture seam; `--yes`; idempotent; `E_NOT_FOUND`
  when absent; `crates/codex-elevated/src/main.rs`.
- **SOPS interop — a recorded gap.** `sops` 3.13.3 installed; `lastmodified` → RFC3339 (sops
  rejected `"0"`). Asserted in `tests/sops_interop.rs`: our `age` stanza is not upstream's
  (recipient `scrypt`, `enc` an `ENC[...]` token not age armor; value AAD `path:<name>`; our
  `mac`), and our `decrypt` rejects a `sops --encrypt --age` file. Fix: age x25519 recipient +
  upstream stanza/mac/AAD — see `tests/CONVERGENCE-F-EXIT.md` row 4 and D334 item 4.
- **Linux keyring** — `keyring` 3.6 zbus backend in `keychain.rs` (`linux` cfg), file seam
  fallback, `E_KEYRING_LOCKED`; `cargo check --target x86_64-unknown-linux-gnu` clean;
  `tests/keyring_linux.rs` for the CI Linux leg.
- **Audit batching** — client append O(1) (`append_detached`), server buffered + 50 ms group-commit
  fsync; `benches/M9.md` before/after: read 1.468 → 1.450 ms, write 1.504 → 1.501 ms (no measurable
  change; per-request fsync 8.8 ms rejected; append 512.8 → 113.2 µs at 500 records).
- Records: D334; exit `tests/CONVERGENCE-F-EXIT.md`; results `CONVERGENCE-F-RESULTS.md`.
  Commit on `main`, not pushed (left to the researcher).

## T192 hardening — fuzz the network parsers, DRISL floats, the pty flake (2026-12-31)

- **Fuzz targets** — `crates/codex-fuzz/tests/network.rs`: DRISL decode (canonical re-encode
  invariant), invite/ticket parse, share manifest parse, dispatch script parse; `Budget::from_env`
  (`CODEX_FUZZ_ITERATIONS`/`CODEX_FUZZ_SECONDS`); recorded run 200 000 cases per target, no panic.
- **Findings fixed in the parser** — negative ints below `i64::MIN` wrapped to a positive `Int`;
  non-shortest integer arguments were accepted. Both refused now, regression tests in `drisl.rs`.
- **DRISL restricted floats (D335)** — `RestrictedFloat` (finite; NaN/±Inf refused), shortest
  binary16/32/64 encode, decoder refuses non-shortest widths and −0.0; golden vectors; JSON floats
  stay numbers (`MODEL_EMBED` vectors, `number` schema synthesis).
- **pty flake** — `tui_wiring_a.rs` SIGKILL leg polls `session show --json` for the record before
  the kill; other waits raised to 60 s / 30 s / 20 s.
- Records: D335; exit `tests/HARDENING-EXIT.md`; results `HARDENING-RESULTS.md`. Commit on `main`,
  not pushed (left to the researcher).

## T193 M3.5 part 2b prep — the transcript runner, the pipeline, the grown task set (2026-12-31)

- **Runner** — `codex models run <id> --task <t> [--transcript <file>] [--json]`
  (`crates/codex-models/src/gate.rs`): composes the prompt (task, graph subset, allowed paths,
  tool vocabulary), answers through the stub (`stub` / `stub-bad`), writes transcript JSONL;
  a real model id → `E_MODEL_UNAVAILABLE`.
- **Pipeline** — `codex models gate <id> [--transcripts <file>] [--json]`: runner → transcript →
  `eval/coding/run.py` (Python scorer = oracle) → thresholds checked against `GATE.md` →
  `state/eval/coding/<id>.json` + `state/eval/audit.jsonl`; exit 1 on gate fail.
- **Task set 8 → 16** — facets (`@providers`, `@capabilities`), alignment, rollback chains,
  confirm (`--yes`), path escape, two `from_graph` values; `patch` / `fault` in the task (one source
  of truth for stub.py and the Rust runner); stub 1.00, stub-bad 0.6875 fail.
- Records: D336; exit `tests/M3.5-EVAL-EXIT.md` § Part 2b prep; results
  `M3.5-EVAL-RESULTS.md` § Part 2b prep. Commit on `main`, not pushed.
- Carried: the first real measure (4B/35B weights, GPU lease); no generation path in the runner.

## T194 FUSE-T mount helper — the live mount (2026-12-31)

- **`crates/codex-vfs`** (new, transport-neutral, no FUSE types): `Volume` trait (`getattr`,
  `readdir`, `read`, `write`, `flush`, `create`, `unlink`, `mkdir`, `rmdir`, `rename`,
  `truncate`, `statfs`, `read_only`), `VfsError` with POSIX errno and `Unsupported`
  (`E_UNSUPPORTED`); `ShareSource` serves a netnode share over the op protocol (reads
  `SHARE_GET` + `BLOB_GET`, writes `SHARE_PUT` then `BLOB_PUT` of the wanted blocks) through the
  grant gate and this node's outbound audit; AppleDouble `._*` files stay in a local shadow map.
- **`crates/codex-mount-fuse`** (new, thin adapter): `csrc/fuset_adapter.c` (libfuse 2.9 /
  `FUSE_USE_VERSION 26`, `backend=nfs`, `subtype=codex-<driver>`, `ro` when read-only),
  `src/main.rs` `codex_fs_*` callbacks, `build.rs` probe for `fuse/fuse.h` + `libfuse-t.dylib`;
  absent → stub printing `E_MOUNT_NO_DRIVER`. The workspace's only `unsafe_code = "allow"`.
- **`codex mount` live** — `codex mount <alias>[:<prefix>] --mountpoint <dir> [--share <name>]
  [--ro]` spawns the helper in the background (log `state/mounts/<alias>.log`), polls
  `/sbin/mount` (canonicalised), records the pid; `codex mount status [--json]` reports driver
  `fuse-t` here and `mounted_now`; `codex unmount` TERM → KILL → `umount`; `codex home attach`
  mounts through the same path and `detach` unmounts (an earlier view is unmounted when an
  attachment is replaced).
- **Live test** — `crates/codex-cli/tests/mount_live.rs` (runs here, skips without FUSE-T): round
  trip both ways, the grant-denied write (lost write + `SHARE_PUT deny` audit + dropped buffer),
  status, clean unmount.
- Records: D337; exit `tests/MOUNT-EXIT.md`; results `MOUNT-FUSET-RESULTS.md`; 2-R100 §10 note.
  Commit on `main`, not pushed.
- Carried: FSKit (Phase 3, ORD-193); Linux fuse3 shim; `xattr` not carried; ORD-191
  (`codex-mountd` + RPC + conformance) queued.

## T195 mount core — `codex-mountd`, the local RPC, capabilities, the conformance suite (2027-01-01)

- **`crates/codex-mountd`** (new, lib + bin): the per-user daemon owning the volume set — `mount` /
  `unmount` / `list` / `stop` on a control socket, one framed RPC endpoint per volume
  (`/tmp/codex-mountd-<hash>/<id>.sock`), restore on start from `<state>/mountd/volumes.json`
  (same ids), `serve|status|stop`.
- **`codex-vfs`**: `caps` (the capability model: xattr, symlinks, locks, notifications,
  case_sensitive, rename_dirs), `rpc` (length-delimited JSON frames, versioned, the full op set
  and the typed error codes), `remote::RemoteVolume` (the client library), `mem::MemVolume` (the
  CI transport), `home::HomeSource` (a workspace set confined to its declared roots),
  `control` (the mountd control protocol + runtime paths), `conformance` (the suite runner and
  the gate refusal leg).
- **`codex-mount-fuse` is a pure RPC client**: `--socket` required, `--capabilities --json`,
  `getxattr` forwarded to the volume; the probe and the stub are unchanged.
- **`codex mount`**: `ensure_mountd` / `open_volume` / `close_volume`, `--socket` in the plan,
  `status --json` reports `capabilities` and `mountd {pid, running, volumes}`; `home attach`
  mounts the `home` source through mountd; `unmount`/`detach` close the volume.
- **Conformance suite** run against: memory, memory over RPC, `share` over mountd+RPC, `home`
  over mountd+RPC, and the FUSE-T adapter through the mountpoint (`PosixVolume`). 5 + 3 + 2 new
  tests; the live mount test now runs over the RPC.
- **Fixes**: netnode `apply_manifest` now assembles a pending entry whose blocks are already in
  the blob store (empty files, identical content); `ShareSource::rmdir` counts pending children.
- **Recorded defect (follow-up)**: the node's blob store is keyed by the plaintext block id,
  so two confidential shares on one node with identical content collide (`E_INVALID` on the
  second share's assembly). Fix: key the blob path by the share key (or a share-scoped id) in
  `codex-netnode`.
- **FUSE-T NFS front-end** flattens `-ENOTSUP` to `EACCES` (typed at the adapter/RPC boundary,
  refusal on the POSIX side).
- Records: D338; exit `tests/MOUNT-CORE-EXIT.md`; results `MOUNT-CORE-RESULTS.md`. Commit on
  `main`, not pushed.
- Closed T194's carry: ORD-191 done; carried: key-scoped blob ids (above), FSKit (ORD-193), 9p
  (ORD-194), ORD-192 sources.

## T196 mountable sources — `graph`, `sessions`, `seed`, `models`, `claims`, `MountSpec` (2027-01-01)

- **Sources in `codex-vfs`**: `graph` (the control filesystem: `<name>@value|@type|@kind|@desc`
  files, percent-encoded segments), `sessions`, `seed`, `models`, `claims` (a `RoTree` snapshot
  each: bytes or a backing file read on demand; every mutation `EROFS`); `Capabilities::source()`
  (= `share()`: no xattr/symlinks/locks/notifications, case-sensitive, no dir renames).
- **The write path is the gate**: a `--rw` write to a `@value` file is `codex set <cell> =
  <value>` through `plan_write` + `commit_plan` (history agent `codex-mountd[<audit_tag>]`); the
  writable view is the `config` domain (`config."<file>".<path>` *is* the set address); `EINVAL`
  on a bad literal, `EACCES` on a gate refusal, `EROFS` on a facet / a non-set cell / a read-only
  volume, the gate's `E_NOT_FOUND` for a new fish key.
- **`MountSpec`** `{source, alias, prefix, read_only, grant, mountpoint?, audit_tag}` in
  `<state>/mountd/specs.json`; `codex mount --source <name> [--domain <d>] [--root <dir>]
  [--rw]`; `fsname`/`volname` carry the source (`codex:graph`); `mount status --json` lists
  `source`, `prefix`, `read_only`, `capabilities` per volume and per mount.
- **`addr.rs` + `literal.rs` moved from `codex-cli` to `codex-vfs`** (CLI shims re-export): one
  address resolver, one literal parser for `codex set` and the mount write path.
- **Conformance**: `conformance::run_read_only` (read-only leg) green over all four read-only
  sources and the graph view; the live tests `mount_sources.rs` (2) skip without FUSE-T.
- **Carried**: the `mounts.<alias>` graph domain needs `codex-graph` (outside the order's paths);
  the runtime dir is still `/tmp/codex-mountd-<hash>` (the spec's canonical runtime dir, commit
  6883986, is a later order); the FUSE-T NFS front-end pads reads to the cached size after a
  shorter write; fish key creation stays the gate's `E_NOT_FOUND` (M1); in a parallel
  `cargo test --workspace` the T195 mount tests (`mount_live`, `mount_conformance`) can leave a
  `codex-mountd` daemon behind (two seen after the suite, none from standalone runs — a cleanup
  race in their `stop_mountd`, pre-dating T196).
- Records: D339; exit `tests/MOUNT-SOURCES-EXIT.md`; results `MOUNT-SOURCES-RESULTS.md`. Commit
  on `main`, not pushed.
- Closed T195's carry: ORD-192 done; carried: above, key-scoped blob ids (T195), FSKit (ORD-193),
  9p (ORD-194), the adapter bake-off, ORD-195+.

## T197 the macOS adapter bake-off — four adapters, one core (2027-01-01)

- **Adapters** (`codex mount --driver <name>`): `fuse-t` (FUSE-T 1.2.9 nfs), `fuse-t-fskit`
  (FUSE-T's FSKit backend, `--backend fskit`), `fuser-nfs` (`fuser` 0.21 experimental-macos-nfs,
  no third party; the new crate `codex-mount-fuser` built `--features nfs`, binary
  `codex-mount-fuser-nfs`, macOS 27+), `macfuse` (`fuser` 0.21 on macFUSE 5.5's FSKit backend,
  same crate default build).
- **Measured order**: `candidates("macos")` = `fuse-t`, `fuser-nfs`, `fuse-t-fskit`, `macfuse`.
  `fuser-nfs` was fastest on 9 of 10 bench rows (numbers in `benches/M9.md` § T197); `fuse-t`
  stays the default until the installer ships `codex-mount-fuser-nfs` (carried).
- **Capability model**: new `statfs` field (false where the transport synthesizes it:
  `fuse-t-fskit` and `fuser-nfs`); `Capabilities::{fuse_t_fskit, fuser, fuser_nfs}`;
  conformance checks `statfs_synthesized` when absent; documented so a new transport records its
  gaps rather than hiding them.
- **Probe**: `macfuse` requires macFUSE's FSKit extension **enabled**
  (`systemextensionsctl list` → `io.macfuse … activated enabled`), not just installed — on this
  host the extension is off, so `macfuse` was not measured (the adapter builds and unit-tests;
  its live conformance + bench rows are carried until the extension is enabled in System Settings).
- **Transport facts recorded (measured)**: `fuse-t-fskit` does not forward `statfs`, keeps a
  refused create in the kernel's cached view (create answers `ENOENT`, peer never receives it)
  and caches `stat` after the first lookup; `fuser-nfs` answers `statfs` from the client (no
  xattrs, invalidate-only notifications); `fuse-t` forwards `statfs`.
- **Licences**: FUSE-T free non-commercial (not bundled); macFUSE BSD-style (not bundled);
  `fuser` MIT (linked).
- Records: D340; exit `tests/MOUNT-ADAPTERS-EXIT.md`; results `MOUNT-ADAPTERS-RESULTS.md`;
  `benches/M9.md` § T197; 2-R100 §14.4 row updated. Commit on `main`, not pushed.
- Closed T196's carry: ORD-193 done; carried: installer ships `codex-mount-fuser-nfs`; `macfuse`
  live leg (extension enable); bake-off repeat; key-scoped blob ids (T195); FSKit module (parked);
  9p (ORD-194); ORD-195+.

## T198 the 9P2000.L export adapter — the codex namespace over 9P (2027-01-01)

- **Crate** `crates/codex-9p`: `proto` (9P2000.L wire codec), `server` (9P2000.L over any
  `codex-vfs` `Volume`, per-connection fid + inode tables, `serve_unix` / `serve_tcp`),
  `client` (pure-Rust `P9Client` + `P9Volume`, a `Volume` over the client), `main` (`codex-9p
  --socket <volume RPC endpoint> --listen <unix socket> [--tcp addr] [--msize n]`). The binary
  connects as a `RemoteVolume` to the `codex-mountd` volume endpoint, so the gate, the conflict
  rule and the audit are the core's. Linux: `mount -t 9p -o trans=unix,version=9p2000.L,
  uname=<user>,access=any,port=<socket> codex <dir>` (documented, not run here).
- **Served set**: `Tversion` (9P2000.L, msize clamp), `Tauth` refused, `Tattach`, `Twalk`,
  `Tlopen`, `Tlcreate`, `Tread`, `Twrite`, `Tclunk` (flush), `Tremove`, `Tgetattr`, `Tsetattr`
  (size), `Treaddir`, `Tmkdir`, `Trenameat` (+ `Trename`), `Tunlinkat` (`AT_REMOVEDIR`),
  `Tfsync`, `Tflush`, `Tstatfs`, `Txattrwalk`, `Txattrcreate`; unsupported ops answer
  `EOPNOTSUPP` (95), unknown type `ENOSYS`, unknown fid `EBADF`. Linux errno mapping
  (`linux_errno`: `ENOTEMPTY` 66→39, `ENOTSUP` 45→95).
- **Tests**: `crates/codex-9p/tests/conformance.rs` (4: the conformance suite through a
  `P9Volume`, a full client pass, the wire exchange, a read-only volume → `EROFS`);
  `crates/codex-cli/tests/mount_conformance.rs::the_nine_p_export_refuses_a_grant_denied_write…
  (share volume through 9P and the `codex-9p` binary: write → gate → revoke →
  `Err(PermissionDenied)` + `SHARE_PUT deny` in the audit); `crates/codex-9p/tests/v9fs_mount.rs`
  (`#[ignore]`, Linux only; CI step best-effort on `ubuntu-24.04`).
- **Suite**: 1351 passed, 0 failed, 3 ignored (222 rows). Clippy clean, fmt clean.
- **Host hygiene**: the T195-era `stop_mountd` cleanup race recurred once after each parallel
  workspace suite (one leaked daemon): `stop_mountd` in `mount_live.rs` and `mount_sources.rs`
  now carry the `pgrep -f "codex-mountd serve --state-dir <state>"` fallback that
  `mount_conformance.rs` got in T197 (the three copies now match); the daemon still survived
  once after the second suite, so the race is not fully explained — stopped by pid, the
  `/tmp/codex-mountd-*` runtime dir trashed, carried.
- Records: D341; exit `tests/MOUNT-9P-EXIT.md`; results `MOUNT-9P-RESULTS.md`; 2-R100 §14.4
  row updated. Commit on `main`, not pushed.
- Closed T197's carry: ORD-194 done; carried: the CI `v9fs` mount leg verified on a Linux
  runner; `9pfuse` (plan9port) over FUSE-T/macFUSE on macOS not exercised; §37.7's 9P sentence
  fold at the next spec rebuild; `Tlock`/`Tgetlock` (capability: locks false); installer ships
  `codex-mount-fuser-nfs`; `macfuse` live leg; bake-off repeat; key-scoped blob ids (T195);
  FSKit module (parked); ORD-195+.

## T199 the engine split, first cut — `codexd`, `codex-daemon`, `codex-client`, the handshake (2027-01-01)

- **Delivered (ORD-195, first cut)**: `crates/codex-daemon` (bin `codexd`) — the engine runtime
  moved out of `codex-cli/src/daemon_cmd.rs`: `engine::run_daemon`, the control socket server
  (`respond`: ping, status, hello, lease.*, vault.*, work*, job_output, drain, handoff_exit,
  session.*), the lease arbiter, the work/journal seam, the session journal stream, the vault
  slot, the cron thread, the single-instance lock, `spawn_detached`. `codexd run [--socket]
  [--state-dir] [--adopt] [--detach]`, `codexd status [--json]`, `codexd --version`.
  `crates/codex-client`: `protocol` (PROTOCOL_VERSION/MIN/MAX = 1, `hello_request`, `Hello`),
  `Client` (handshake in `connect`, `call`, `call_line`, `ping`; reconnect+re-handshake once),
  `ClientError` (`Down` → `E_DAEMON_DOWN` + `codex daemon run` hint, `Protocol` →
  `E_PROTOCOL_MISMATCH` naming both versions + `codex daemon upgrade` hint), `state` (the shared
  state-file contract: `DaemonState`, job/handoff types, session readers, daemon log, state root
  and socket rules, time helpers — 640 lines, one copy).
- **CLI**: `codex daemon run` execs `codexd run` (same args; `$CODEXD` or `codexd` beside `codex`;
  missing → `E_DAEMON_DOWN` + hint); `codex daemon lease` / `vault.get` go through
  `codex_client::Client`; `render_cli_error` passes `E_DAEMON_DOWN`/`E_PROTOCOL_MISMATCH`/
  `E_DAEMON_IO` through with the hint. `service_cmd::spawn_upgrade_daemon` spawns
  `codexd run --adopt` when the recorded binary is the engine (else `daemon run --adopt`); the
  daemon's recorded `binary` and the upgrade's `prev_binary` are the `codexd` path.
- **Engine fix found by the handshake**: `handle_client` read with a timeout on a connection
  accepted from a nonblocking listener (Rust's `accept` copies O_NONBLOCK) → the second read
  returned `WouldBlock` at once, one request per connection. Now `set_nonblocking(false)` before
  the timeout; a connection serves requests until idle for `CLIENT_TIMEOUT`.
- **Numbers** (release, M1, 2027-01-01; before = e640e2c built from f44481f, docs-only diff):
  `codex` 81,604,224 → 81,324,192 B; `codexd` 3,567,440 B; `codex get` worst single-cell median
  61.5 → 61.6 ms (p95 ≤ 72.3 ms; PASS ≤ 80 ms). Flat by construction: the dep tree is unchanged.
- **Tests**: +12 (codex-client 7 handshake + 2 state unit; codex-daemon 2 engine_handshake;
  codex-cli 3 engine_split); `upgrade_cli` `prev_binary` and the rollback restart now expect the
  engine binary. Suite 1363 passed, 0 failed, 3 ignored; clippy clean; fmt clean.
- **Carried — the rest of ORD-195 (next order, T199-B / ORD-196)**:
  1. the 18 daemon-verb modules (≈13.4k lines: net, models, mount, home, jobs, cron, index,
     recall, embed, tui, theme, fonts, session, contract, secret, service, env-tui) move to
     `codex-daemon`; CLI verbs forward over `codex-client`, typed `E_DAEMON_DOWN` with no engine;
  2. the CI dependency guard (`cargo tree -p codex-cli --edges normal` free of iroh, libp2p, ort,
     tantivy, ratatui, codex-netnode, codex-models, codex-index, codex-jobs, codex-cron,
     codex-tui) — today the tree still has iroh ×9, libp2p ×56, ort ×1, ratatui ×8 + the six
     crates; switch the guard on with item 1;
  3. the 53 daemon-verb CLI test fixtures (of 64) start an engine (or forward to a test engine);
  4. mount adapters as `codexd` hidden subcommands; `codex-mount-fuse` no longer installed;
     `codex-elevated` stays a separate binary (no setuid engine/front);
  5. the engine hosts netnode serve, models serve, the mount daemon, the index, the audit;
  6. the unit command: unchanged (`<bin> daemon run`, now execs `codexd run`); ORD-197 switches
     the unit to the libexec `codexd` path;
  7. the size/cold-start movement (records).
- Records: D342; exit `tests/ENGINE-SPLIT-EXIT.md`; results `ENGINE-SPLIT-RESULTS.md`; 2-R101 §5
  ORD-195 row updated (partly done + carried). Commit on `main`, not pushed.

## T200 the surfaces on `codex-client` — the workspace front as its own binary, the UI config, the startup program (2027-01-01)

- **One front library.** `codex-client` gained the local graph reader (`graph::host/get/tree`,
  `display`) and the shared view model (`theme` with a plain `Color`, `palette`, `themes_data`,
  `fonts`, `session`, `planes`, `views`, `jobs` read model over `jobs.toml`/`job-state.json`), and
  `state::config_root()`. The CLI's `get`/`tree` and `theme`/`fonts`/`session`/`env` verbs read
  `codex_client::*`; no surface module imports the workspace crate or `ratatui`.
- **The workspace is its own binary.** `crates/codex-tui` → `crates/codex-workspace` (bin
  `codex-workspace`): `codex i`, `codex --interactive` and hidden `codex tui` exec the sibling
  (`$CODEX_WORKSPACE`; missing → typed `E_WORKSPACE_DOWN` + build hint). `codex-cli` dropped
  `codex-tui` and `signal-hook`; `cargo tree -p codex-cli -e normal` has no ratatui/crossterm/
  codex-tui/codex-workspace.
- **`workspace.toml`** (`~/.config/codex/workspace.toml`): one schema (`codex_workspace::config`),
  `--init [--force]` writes it fully defaulted, `--show-config` prints the effective values; the
  keys drive layout, panes, bars, widgets, view, theme (name/glyphs/depth/motion), keymap preset and
  prompt ghost; unknown/mistyped keys are errors naming the key. **`workspace.codex`** runs at start
  through the `codex` language front (`--no-startup`, `--verbose`).
- **Guard + tests**: `crates/codex-cli/tests/surface_guard.rs` (4), `surface_front.rs` (2),
  `codex-workspace/tests/config_and_startup.rs` (3); `tui_wiring_a.rs` moved to the workspace crate;
  CI runs the two `cargo tree` guard checks. Help: the surface is `i, tui [options]` (canonical `i`);
  `cli_help.rs`/`surfaces.rs` updated.
- **Carried to ORD-200**: the daemon-verb crates still in `codex-cli`'s tree (the verb move + the
  full `tools/guard/cli-deps.sh`); `codex-workspace` → `codex-graph` → `codex-models` (`domain`
  only; split `domain` out or feature-gate `ort`).
- Records: D343; exit `tests/SURFACES-EXIT.md`; results `SURFACES-RESULTS.md`. Commit on `main`,
  not pushed.

## T201 the engine's autonomy — unit runs `codexd`, system-first install, locked-keychain boot, roles, SIGHUP/idle, auto-spawn, clean SIGTERM (2027-01-01)

- **The unit runs the engine.** `daemon unit` renders `codexd run` (`$CODEXD` → sibling `codexd` →
  compat `<codex> daemon run`); systemd `Restart=always`; launchd `RunAtLoad` + `KeepAlive`.
  Unit JSON carries `engine` + `engine_args`.
- **System-first install.** `daemon install` with no flag/env/config proposes the system scope and
  falls back to the user scope on refusal (`E_NEEDS_ELEVATION`/`E_GRANT_DENIED`/`E_FORBIDDEN`), with
  a note; `--user`/`--system` override; `daemon.mode` gains `auto` (default) as the proposal's
  spelling. `elevated config unavailable` is now `E_NEEDS_ELEVATION`.
- **Locked keystore at boot.** the engine starts anyway, reports `keystore: locked`, unlocks lazily
  on the first client call (1 s throttle); `status` carries `keystore` + `roles` (node, models,
  mounts, scheduler, arbiter, index, idle; `hosted: false` where ORD-200 will host it).
- **Autonomy.** SIGHUP re-reads `[daemon]` (`idle_stop_s`, `models_idle_unload_s` = 30 s);
  `idle_stop_s` exits 0 when idle with no lease/job; clean SIGTERM unmounts the tracked volumes
  (`mount.attach`/`detach`/`list`) and persists the lease table; auto-spawn (`codexd run --detach`,
  30→400 ms backoff, ≤ 2.5 s) on first client miss; **decision**: no OS socket activation (D344 §7).
- Tests: `crates/codex-cli/tests/engine_autonomy.rs` (9) + updated `service_cli.rs`/`convergence_f.rs`.
- Records: D344; exit `tests/ENGINE-AUTONOMY-EXIT.md`; results `ENGINE-AUTONOMY-RESULTS.md`.
- **Carried**: socket activation + libexec `codexd` path; the node/models/mounts/index roles in
  `codexd`; the daemon-verb crates + full `tools/guard/cli-deps.sh` — all ORD-200.

## T202 the REPL ergonomics — pythonic root forms, env, startup, commands, history, exit codes (2027-01-01)

- **The root invocation** (`crates/codex-cli/src/repl_cmd.rs`, routed from `main.rs::prepare`):
  bare `codex` (TTY) → REPL; `codex <file> [args…]`; `codex -`; `codex -e/--eval '<expr>'`;
  `codex --check [file]` (0 / 1 + `E_PARSE` + `at line:col`); `--inspect` (stays interactive in the
  same session; `-i` its hidden alias — 2-R101 §9.4 dropped `-c` and Python's `-i`); `-q`,
  `--no-startup`, `--workspace <dir>`, `--prompt <str>`, `--no-color`, `--json` (kept), `-V`, `-h`.
  Args after `--` (and after the file) bind `codex.args` and `args` (`run::session_ctx`).
- **Env**: `CODEX_PATH` (search path for a bare program name and `:load`), `CODEX_STARTUP`,
  `CODEX_HISTORY`, `CODEX_COLOR` (`auto|always|never` in `help::color_enabled`), `CODEX_HOME`
  (history home; new). Root page + `codex e --help` document them.
- **Startup**: `~/.config/codex/init.codex` else `startup.codex` (one only, silent, REPL-only);
  `--no-startup` skips (and ignores `CODEX_STARTUP`); a broken one is a typed error, exit 1.
- **REPL** (`Session` on one persistent `Ctx`): `:help`, `:type <expr>`, `:load <file>`, `:quit`
  (aliases `help`, `exit`, `quit`); history write-through, consecutive duplicates collapsed, cap
  1000; banner (`-q` hides); prompt from `--prompt` (`''` empties). `codex e` on a TTY is the same
  loop and takes the four flags.
- **Exit codes**: 0 ok; 1 program/startup/read error; 2 usage; 130 SIGINT (default disposition —
  dies by SIGINT, 128+2; no handler).
- Tests: `crates/codex-cli/tests/repl_ergonomics.rs` (14, pty-driven where the TTY matters) + 3 unit
  tests in `repl_cmd.rs`; `cli_help.rs` root page re-pinned.
- Records: D345; exit `tests/REPL-ERGONOMICS-EXIT.md`; results `REPL-ERGONOMICS-RESULTS.md`.
- **Carried**: line editing (readline), a caught SIGINT that clears the line, a type pass for
  `--check`; ORD-200's verb move / libexec layout unchanged.

## T206 the models root — configurable `models.dir`, `models paths|relocate|verify|prune|fetch` (2027-01-01)

- **One resolver** (`crates/codex-models/src/root.rs`): `CODEX_MODELS_DIR` > `CODEX_MODEL_DIR`
  (alias) > `[models] dir` in `config.toml` (`~/` expanded) > default `$CODEX_HOME/models` (else
  `<state root>/models`, the state-dir default until ORD-199). `codex-models::dir` has one
  candidate: the resolved root. `models.dir` is a palette key (in `config defaults`), written by
  `config_cmd::set_models_dir`.
- **`codex models paths [--json]`**: weights (path, source, exists), embedder (found), state,
  default, config file.
- **`codex models relocate <dir> [--copy|--move] [--yes] [--fallback]`**: enumerate the artefacts
  (state entries and dot entries excluded), copy, re-hash every file, write
  `<dir>/.codex-models.json` (`{path, bytes, sha256}`), write `models.dir`; a different file at the
  target or a hash mismatch aborts before the config change (`E_MODEL_VERIFY`); `--move --yes`
  prunes the old root's verified files (no duplicates); `--fallback` clears `models.dir` if the
  target is unreadable.
- **`codex models verify [--json]`** (exit 1 on missing/changed, `E_MODEL_VERIFY` for no manifest),
  **`prune --yes`** (stale default-root copy only, only when the configured root verifies),
  **`fetch <id> [--from <dir>]`** (local restore by id, verified; no network downloader in this
  build).
- Tests: `crates/codex-cli/tests/models_root.rs` (12) + `root.rs` 3, `relocate.rs` 5 unit tests;
  `cli_help.rs` root page re-pinned; `help.rs` 5 Cmd entries + the models domain line.
- Records: D351; exit `tests/MODELS-ROOT-EXIT.md`; results `MODELS-ROOT-RESULTS.md`.
- **Host**: `models.dir = /Volumes/ext/models` in `~/.config/codex/config.toml`;
  `~/.cache/codex/models` trashed; `data/{models,adapters,adapt-rt}` kept (guardrail + probes).
- **Carried**: the §30.4 network downloader; `blobs/`+`snapshots/`+`assets.db`; a manifest for the
  host root; ORD-199's `codex home`.

## T145 the semantic evaluation and the gate — measured, gate FAILS on G3 (2027-01-01, ORD-179)

- **Measured on the reference host** (M1 16 GB, GPU lease free, release build, commit `7bcf7d7`):
  the finished `cards-full` release as the corpus — 3,539 cards, card id = the `data/cards`
  `card_id` shared by the lexical node and the dense unit (`crates/codex-index/src/cards.rs`), so
  the fusion overlap is real (177/218 queries with both lists, `dense_unresolved 0`).
- **Sidecar**: 3,539 units, real bge-small-en-v1.5, 371.5 s (105.0 ms/unit), namespace
  `d4e556f5…`, self-check 8/8. **Frozen gate** (`7bcf7d7`): `eval/semantic/GATE.md` +
  `subset.json` (218 queries: 68 capability + 150 tldr intents) + `build_subset.py` + `run.sh`;
  harness `crates/codex-index/examples/semantic_eval.rs`.
- **G1 PASS** +21.66 pp recall@5 (0.2163 → 0.4328; recall@1 +18.19, @10 +19.95, nDCG@10 +20.07,
  MRR +21.62). **G2 PASS** hybrid p50 20.91 ms (p95 36.43, max 43.10; cold 796 ms).
  **G3 FAIL** 223.8 MB vs 60 MB after the idle unload observed at 302 s (warm 633.3 MB).
- **The gate FAILS.** The unload rule fires (`loaded=false`, `idle_unloads=1`) but ONNX Runtime
  retains the session pool in the process (probe `eval/semantic/ort-rss-probe.md`: CPU-only
  session 14.5 → 208.7 → 209.3 MB after the drop, second session +4 MB; default devices incl.
  CoreML 571.7 → 532.1 MB). Nothing in GATE.md moved.
- **Follow-up (crates/codex-models, next order)**: pin the CPU EP (D1/§30.5; the session takes
  ort's default devices incl. CoreML NPU/GPU — CPU-only cut 573 → 209 MB loaded); an idle unload
  that releases memory (ORT 2.0.0-rc.15 keeps its pool: a worker process stopped when idle, or an
  ORT API that releases it); then re-measure G3 against the unchanged GATE.md.
- Records: D326; exit `tests/M3-EXIT.md` (Table A: A1 PASS, A2 PASS, A3 **FAIL**, A4 PASS; Table
  B: R20 PASS, R25 PASS, R30 PARTIAL); results `M3-RESULTS.md`; numbers `benches/M3.md` +
  `benches/results/m3-semantic-{eval,idle-rss}.json`; next is T146 sign-off.

## T203 the codex home — one root `~/.codex` (`CODEX_HOME`) (2027-01-01, ORD-199)

- **`codex_proto::home` is the one resolver**: `CODEX_HOME` → `~/.codex` (0700); the §6.3
  subtrees (`agents fn prompts routines domains profiles seeds models embeddings index graph
  claims captures shares state cache logs` + the netnode's `net`); retention classes; legacy
  trees + legacy variable window (one-time warning naming `codex home migrate`); runtime dir
  `$XDG_RUNTIME_DIR/codex` → `$TMPDIR/codex` → `/run/codex` · `/var/run/codex` → home fallback,
  never `/tmp`, `sun_path`-checked.
- **`codex home` grew** `path [--json]`, `size [--json]`, `prune [--deep] [--dry-run] [--json]`,
  `migrate [--prune] [--json]` (copy → BLAKE3-verify → leave the old tree; conflicts fail and
  prune nothing); `attach|status|detach` unchanged.
- **Every default moved**: config root `<home>`, state `<home>/state` (sessions
  `state/sessions`), models `<home>/models`, index `<home>/index`, logs `<home>/logs`, daemon log
  there; readers in codex-cli, codex-index, codex-models, codex-graph, codex-jobs, codex-daemon,
  codex-netnode and (for acceptance 1) the resolver lines of codex-client, codex-write,
  codex-lang, codex-intent, codex-mcp, codex-pkg, codex-toolchain (+ codex-dev), codex-workspace.
  Legacy env variables still resolve (explicit overrides, not defaults) with the deprecation
  warning.
- **D347**; results `CODEX-HOME-RESULTS.md`; exit `tests/CODEX-HOME-EXIT.md` (A1–A4 PASS); new
  tests `crates/codex-cli/tests/codex_home.rs` + `codex-proto` home unit tests.
- **Carried**: `codex-graph::layers` XDG source-layer table; mountd/vfs volume runtime dir;
  `codex-mcp::Session::for_home`; the deprecation window closes when the legacy variables are
  dropped (a later order).

## T204 the CLI verb seam — `codex <verb>` execs `codexd <verb>`, the guard blocks heavy crates (2027-01-01, ORD-200)

- **Seam**: `codex <engine verb> <args…>` → `exec codexd <verb> <args…>` (inherited stdio; `$CODEXD`
  / sibling lookup; `E_DAEMON_DOWN` + build hint). `codexd <verb>` runs one-shot without a daemon.
- **Engine verbs** (`crates/codex-daemon/src/verbs/`, `VERBS` 16): net, models, index, switches,
  embed, recall, job, seed, cron, mount, unmount, dispatch, mcp, audit, agents, home (attach |
  status | detach); plus hidden `get|tree` for the `node` / `jobs` roots and the mount adapters
  `mount-fuse`, `mount-fuser`, `mount-fuser-nfs`, `9p`. One clap tree in `codex-client::cli`.
- **Front keeps**: repl/eval/script/session, config, help, version, home path|size|prune|migrate,
  env, secret, contract, daemon/service control, set/rollback, local get/tree/graph ls, `codex i`.
- **Guard**: `tools/guard/cli-deps.sh` (codex-cli normal tree 521 crates, ok) in CI after
  `surface.sh`; the 7 heavy deps are dev-dependencies of codex-cli (integration tests only).
- **Model domain split** (D0349 §6, scope extension): `crates/codex-model-domain` (pure tables, no
  ORT) is what `codex-graph` depends on; `codex-models` re-exports it as `domain`.
- **Mount adapters**: `codex-mount-fuse`, `codex-mount-fuser`, `codex-9p` are libraries now; no
  `codex-mount-*` / `codex-9p` binaries; `codex-daemon/build.rs` carries the FUSE-T rpath.
- **D0349**; results `CLI-VERB-SEAM-RESULTS.md`; exit `tests/CLI-VERB-SEAM-EXIT.md`; numbers
  `benches/RELEASE.md` § T204.
- **Carried**: the `nfs` feature of codex-mount-fuser is unified into the engine (macfuse non-nfs
  variant not separately buildable — a runtime backend switch or a second crate); `cargo test -p
  codex-cli` alone needs `cargo build -p codex-daemon` first (the workspace run builds both);
  `codex-graph::layers` and the mountd/vfs volume runtime dir unchanged.

## T205 the `macfuse` row re-measured — extension enabled (2027-01-01, ORD-201)

- **Host state verified**: macFUSE 5.5's FSKit extension is enabled — `~/Library/Group
  Containers/group.com.apple.fskit.settings/enabledModules.plist` lists
  `io.macfuse.app.fsmodule.macfuse{,-local}`; `MFMount()` launches the `…-local` module; the mount
  appears as `macfuse://<uuid> … (macfuse, …, fskit)`. `systemextensionsctl list` on macOS 27
  lists FSKit modules never (only network extensions) — the T197 probe is obsolete.
- **Row measured** (uncommitted scaffold: `codex-mount-fuser` without `nfs` in codex-daemon; test
  probe reads the plist; `ADAPTERS=[macfuse]`; `Capabilities::fuser().statfs=false`): mount
  1116 ms, traverse 922 ms, small 772 ms (1.06 MB/s), big 1547 ms (21.7 MB/s), create 6541 ms,
  append 5987 ms, stat 107 ms, rename 3030 ms, unlink 1651 ms, unmount 195 ms, find 143/135 ms.
- **Capability**: macfuse statfs is synthesized `{files 2, used 0, 1024 B, 64 GiB}` — the declared
  `Capabilities::fuser()` (`statfs: true`) is wrong; conformance passes when it is false, fails
  at the statfs check when true. Matrix filled; verdict: order unchanged, no D0350, `fuse-t`
  default.
- **Carried (decision needed)**: after T204 the `macfuse` transport is built nowhere —
  `codex-daemon` depends on `codex-mount-fuser` with `features=["nfs"]` and one workspace build
  cannot carry both fuser transports. Choose: bring back a separate `codex-mount-fuser` binary
  (built without `nfs`, spawned by the daemon for driver `macfuse`) or retire the row from
  `candidates("macos")`. Also: `Capabilities::fuser()` statfs → false (or `fuser_macfuse()`),
  and the probe → `enabledModules.plist`.
- Docs: `MOUNT-ADAPTERS-RESULTS.md` § T205, `tests/MOUNT-ADAPTERS-EXIT.md` row 1 update,
  `benches/M9.md` § T197 (+ T205 note + matrix).

## T207 U1 — the NFSv4.1 default (both OS) + the transport matrix bench (2027-01-01, ORD-203)

- **Driver order** (`crates/codex-daemon/src/verbs/mount.rs::candidates`): macOS `nfs` → `macfuse`
  → `fuse-t-fskit` → `fuse-t`; Linux `nfs` → `fuse3`. `--driver` overrides, `fuser-nfs` is the
  alias of `nfs`; `codex mount status --json` on this host → `"driver": "nfs"`.
- **Two crates, two fuser versions**: `codex-mount-fuser` (`fuser` 0.21, macFUSE FSKit, adapter
  `macfuse`, `codexd mount-fuser`); new `codex-mount-fuser-nfs` (`fuser` 0.23
  experimental-macos-nfs, adapter `nfs`, `codexd mount-fuser-nfs`/`codexd nfs`) — T205's seam
  blocker resolved (Cargo feature unification no longer collides). `codex-vfs::caps`: `fuser()`
  statfs false (measured T205), `adapter("nfs")` → `fuser_nfs()`.
- **Conformance**: all four adapters pass through the mount (`t207-conf1.log`, 1 passed, 24.47 s).
- **Bench** (`benches/M9.md` § T207): `nfs` fastest on 5 of 11 rows (traverse 14 ms, append
  2879 ms, unlink 1420 ms, unmount 76 ms, find 11/2 ms), slower big read (13.4 vs 21.5 MB/s) and
  mount (1189 vs 571 ms); capability matrix measured for all four.
- **Carried**: Linux NFSv4.1 leg not built (no Linux NFSv4.1 server in the tree; `fuser` is
  macOS-only, `embednfs` 0.4.1 targets the macOS client; `nfs` probe false on Linux, `run()`
  refuses on non-macOS); 9P2000.L not a `codex mount` driver; virtiofs VM-only; bench repeat.
- Docs: `NFS-DEFAULT-RESULTS.md`, `tests/NFS-DEFAULT-EXIT.md`, D0352, `benches/M9.md` § T207.

## T208 U2 — the `srv` registry (Plan 9 `/srv`) (2027-01-01, ORD-204)

- **The table** (`crates/codex-netnode/src/srv.rs`): `cpu` (placeholder, ORD-207), `models`,
  `jobs`, `graph`, `recall`, `audit`, `shares` — `{ name, endpoint, idl, grants, status }`, the
  IDL a Varlink-shaped document (`interface srv.<name>`, types, methods, errors) over the ops
  that serve the entry.
- **Views**: the graph domain `srv` (`SrvResolver`; `srv` in `KNOWN_DOMAINS`, 19) →
  `codex get srv/models`, `codex get srv/models.idl`, `codex tree srv`; the control FS
  (`codex-vfs` `GraphSource`) `/srv` + `/srv/<name>` files (IDL + status, read-only even
  `--rw`); RPC `SRV_LIST` / `SRV_DESCRIBE` under `srv.read`; remote `node.<alias>.srv[.<name>]`.
- **CLI**: `codex srv list [--json]`, `codex srv describe <name> [--json]` (engine verb,
  `codex-daemon/src/verbs/srv.rs`); help domain `srv`; `codex get srv/models` handed to the
  engine read path (`ENGINE_ROOTS` += `srv`), the front's `get` also accepts `srv/<name>`.
- **Touched beyond the order's list**: `crates/codex-graph/src/graph.rs` (`KNOWN_DOMAINS`),
  `crates/codex-daemon/**` (verb seam + read path), `crates/codex-client/src/graph.rs`.
- **Carried**: `srv/cpu` placeholder until ORD-207; one capability (`srv.read`) for the
  registry; remote `srv` resolves the entry record, not the entry's methods.
- Docs: `SRV-REGISTRY-RESULTS.md`, `tests/SRV-REGISTRY-EXIT.md`, D0353.

## T209 U3 — job digest, action cache, placement (2027-01-01, ORD-205)

- **Digest** (`crates/codex-jobs/src/action.rs`): `D = "d1:" + BLAKE3(canonical work)` over
  `{args, bundle, deterministic, inputs, toolchain}` (sorted, no node identity, no capability);
  `bundle = b1:<16 hex>`; job id `j-<12 hex>` of `D`.
- **Surface**: `codex jobs submit|status|result|cancel|cache list|clear` (engine verb,
  `codex-daemon/src/verbs/jobs.rs`); the work runs on the local node (script host, JSON result).
- **Action cache**: `<state>/jobs/action-cache.json`, key `(D, capability_class)` →
  `{needs, result, provenance {node, capability, toolchain, time}}`; reuse `exact|class|any`
  (default `class`); only deterministic results cached.
- **Placement**: needs `model:<id>|cap:<x>|arch:<x>` (arch canonicalised arm64→aarch64); the
  local node first, then the mounted peers (`CAPS`/`MODEL_CAPS`); GPU needs refused
  `E_PLACEMENT` (recorded, not scheduled); mismatch `E_PLACEMENT` with the candidates.
- **Result as a cell**: ledger `<state>/jobs/ledger.json` served by the `jobs` domain
  (`JobResolver::with_actions`): `jobs.<id>.result`, `.state`, `.digest`, `.provenance`, ….
- **Carried**: remote dispatch (`JOB_START` on the placed peer); a peer's `arch`; cancel on a
  synchronous run; `srv/jobs` not listing the verbs yet.
- Docs: `JOB-DIGEST-RESULTS.md`, `tests/JOB-DIGEST-EXIT.md`, D0354.

## T210 U3b — the answer store (2027-01-01, ORD-206)

- **Store** (`crates/codex-models/src/answers.rs`): key `(kind, digest(normalised request),
  pins)`; kinds `model.infer|model.embed|model.rerank|judgment.capability|eval.result|job.result`;
  entry `{answer, provenance{node, capability_class, runtime, model_hash, clock}, determinism,
  confidence, state}`; tiers LRU (64) → `<answers>/cache/` → `<answers>/pinned/` + `ledger.json`
  (LFU promotion at 3 uses); share snapshot `<answers>/share/answers.json`.
- **Consult-before-compute** (`crates/codex-netnode/src/answers.rs`): `infer`/`embed`/`rerank`/
  `judge` consult the store; wired into the netnode `MODEL_*` replies and the daemon local model
  path; reuse `exact|class|any` (default `class`); stochastic reuses only pinned; seeded keyed.
- **Surface**: `codex answers get|pin|unpin|list|prune|share|judge` (engine verb); control FS
  read-only `answers/<key>` view (vfs graph).
- **Carried**: streaming `MODEL_INFER` not keyed; `share --from <alias>` wired, not CLI-tested;
  `eval.result`/`job.result` have no producer; no weight hash in the model pin.
- Docs: `ANSWER-STORE-RESULTS.md`, `tests/ANSWER-STORE-EXIT.md`, D0355.

## T211 U4 — `srv/cpu`: a remote session on a peer (2027-01-01, ORD-207)

- **Session** (`crates/codex-netnode/src/session.rs`, `crates/codex-jobs/src/session.rs`): a PTY
  child under a lease, id `s-<8 hex>`, ledger record (`cpu.run`, no digest, not cached), the
  transcript as `jobs.<id>.result`.
- **Ops**: `SESSION_OPEN|INPUT|POLL|CLOSE|LIST` under `cpu.run`; the cwd evaluated against the
  grant's roots; the lease sweep ends expired sessions.
- **Surface**: `codex cpu <node> [--cwd <dir>] [--lease <secs>] [-- <command…>]`, `codex cpu list
  <node>`; `srv/cpu` live.
- **Carried**: sessions in process (restart forgets them); no resize; SIGINT not trapped (lease
  ends it).
- Docs: `SRV-CPU-RESULTS.md`, `tests/SRV-CPU-EXIT.md`, D0356.

## T212 U5 — capability handoff: a scoped srv handle to a third peer (2027-01-01, ORD-208)

- **Delegation** (`crates/codex-netnode/src/grants.rs`): `delegate`/`revoke`/`load_delegations`;
  a materialized `Grant` (`via`, `chain`, `expires`) + a delegation record (`d-<8 hex>`).
- **Scope**: capability covered by the delegator's grant, roots under its roots (none = inherited);
  widening → `E_GRANT_DENIED`; revocation at once with a cascade; lease expiry = grant expiry.
- **Audit**: `AuditRecord.chain` committed to the hash when non-empty.
- **Ops/CLI**: `DELEGATE|REVOKE|DELEGATIONS`; `codex srv share|revoke|grants`.
- **Carried**: chain is audit metadata (no forwarded hop); `srv.share` not root-confined; no
  depth/count caps.
- Docs: `HANDOFF-RESULTS.md`, `tests/HANDOFF-EXIT.md`, D0357.

## T213 process model tuning: host facts in, the best knob set out (2027-01-01, ORD-209)

- **Tuner** (`crates/codex-model-domain/src/tune.rs`): `host_fingerprint`, `gguf_facts`,
  `probe_engine`, `Knobs`/`args`, feasibility + `fallbacks_for`, `measure`, `pareto`, `Profile`
  cache + `fallback_chain`/`start_with_fallbacks`, `apply_profile`.
- **CLI**: `codex models tune <id> [--quick|--full] [--model-file] [--engine] [--bench] [--apply]`;
  `codex models profiles list|show`.
- **Host profile**: `docs/implementation/plans/benches/HOST-PROFILE.{md,json}` (llama-bench on
  embeddinggemma-300m: fastest 1055.6 tok/s ctx 4096 CPU, max-context 665.8 tok/s ctx 8192 Metal).
- **Carried**: no built-in engine launch for serve (profile recorded, failed-start fallback is
  the helper); MoE offload savings not in the estimate.
- Docs: `MODEL-TUNING-RESULTS.md`, `tests/MODEL-TUNING-EXIT.md`, D0358.

## T214 M3.5 part 2: the measured runs (2027-01-01, ORD-210)

- **Engine-backed gate runner** (`crates/codex-models/src/gate.rs`): `engine_prompt` (world +
  protocol, never the oracle), `reply_steps` (JSONL / JSON array), `run_task_engine` (llama-cli);
  `codex models run <id> --task <T> --engine <bin> --model-file <gguf>`.
- **Gate verdict — qwen3.5-2b Q4_K_M on llama.cpp 1.2.0 b13368: FAIL** (overall 0.375 vs 0.90;
  every dimension below its frozen threshold; 81 findings; 14/16 transcripts had 0 steps — the
  reasoning model spent the budget thinking).
- **Bench**: 14 probes recorded (5 pass, 9 skip; inference probes not wired).
- **Tuner `--measure`**: 180.5 tok/s ctx 4096 flash off (spread 0.03), 179.2 tok/s ctx 8192
  flash on (spread 0.04).
- Numbers: `benches/M3.5.md` + `M3.5-*.json`; docs `M3.5-PART2-RESULTS.md`,
  `tests/M35-PART2-EXIT.md`, D0359. Carried: bench inference probes, vacuous zero-step passes,
  the 4B model unmeasured.

## T215 Qwen4-35B-A3B assessment (2027-01-01, ORD-211) — BLOCKED

- **Blocked at load**: `/Volumes/ext/models/qwen4-35b/Qwen4-35B-A3B-GSQ-RCO-IQ2_S-00001-of-00002.gguf`
  is split 1 of 2; the `00002` shard is absent (nothing under `/Volumes/ext`, nothing in the HF
  cache); the ngram companion is itself split index 1. llama.cpp 1.2.0 b13368 fails at
  `gguf_init_from_file`; `--n-cpu-moe`/CPU-only fails identically. No number measured.
- **Licence**: Apache-2.0 (GGUF `general.license`; roster). Header: qwen4exp, 41 blocks, 4/2
  heads, embd 2048, IQ2_S (`file_type_28`), part-1 hash `m1:9d099f7fdfe91150`.
- **Recommendation**: keep `qwen4-35b-a3b` as `candidate`; do not adopt. Owner asks: bring
  `…-00002-of-00002.gguf`; raise `iogpu.wired_limit_mb` (13824) for a full-GPU run.
- **Comparison measured**: Qwen3.5-4B — 87.3 tok/s ctx 4096 flash off (spread 0.00), 85.9 ctx
  8192 (0.01); gate subset T01/T08/T12 zero-step → 0.0875 over 16. Qwen3.5-2B — 180.5/179.2
  tok/s, gate 0.375 FAIL.
- Docs: `QWEN4-35B-RESULTS.md`, `models/qwen4-35b/NOTES.md`, `tests/QWEN4-35B-EXIT.md`, D0360.

## T216 embedders, thorough (2027-01-01, ORD-212)

- **Frozen set**: `eval/embed/` — 531 docs / 212 queries (6 subsets, graded), `MANIFEST.json`
  sha256 `da247478…aeb` / `64751d6d…2da`; harness `measure.py` (llama-server embeddings, dense +
  hybrid BM25 RRF, per subset, latency, cost, MRL + prefix + chunk levers).
- **Five models measured** (Apple M1, llama.cpp 1.2.0 b13368): dense R@10 / hybrid nDCG@10 —
  bge-small incumbent .4739/.7708; **Qwen3-Embedding 0.6B .6199/.8141**; EmbeddingGemma 2 270M
  .5499/.8085; EmbeddingGemma 300M .5127/.8115; Jina v5 nano .2804/.5847 (CC-BY-NC, measure-only).
- **Ceiling**: dense R@10 .6199 (Qwen3-Embedding 0.6B); hybrid R@10 .8051 (EmbeddingGemma 2),
  nDCG .8141 (Qwen3). Incumbent below by 14.6 pp dense / 3.9 pp hybrid R@10.
- **Pick**: Qwen3-Embedding 0.6B (Apache-2.0); fallback EmbeddingGemma 2 270M (Apache-2.0).
  Licences read from cards: `eval/embed/LICENCES.md` (Harrier-OSS-v1-27B, gte-Qwen3-8B, KaLM 12B
  = 404 on HF). Carried: ceiling of 5 models only; deterministic queries flatter hybrid; no
  quantisation/context levers; ONNX-only locals unrunnable here.
- Docs: `EMBEDDERS-RESULTS.md`, `tests/EMBEDDERS-EXIT.md`, D0361, `benches/M3.5.md` §5.

## T218 rerankers + the two-stage stack (2027-01-01, ORD-214) — and the same-sitting extensions

- **Harness** `eval/rerank/` (`rerank_eval.py`, README, `LICENCES.md`, `results/`): top-50 stage-1
  lists from the frozen set (Qwen3-Embedding 0.6B dense; incumbent bge-small dense; hybrid
  BM25+RRF60), best chunk ≤512 chars, `POST /v1/rerank` 50 docs/request, 4 concurrent,
  llama-server 1.2.0 b13368 `--reranking`.
- **Qwen3-Reranker 0.6B (Apache-2.0) measured**: on the Qwen3-Embedding 0.6B list nDCG@10
  .5801 → **.6235** (+4.3 pp), MRR .6883 → **.7767** (+8.8 pp), R@10 .6199 → .6312; on the
  incumbent list nDCG .4451 → .5697 (+12.5 pp). Latency p50 25.5–26.9 s/query for 50 docs at 4
  concurrent (~1.8 docs/s) — a quality tier, not interactive.
- **Negative result**: ms-marco-MiniLM-L6-v2 through llama.cpp rank pooling degraded every list
  (hybrid nDCG .8148 → .2858, 1.34 s/query) — BERT classifier heads need another serving path.
- **Pick**: Qwen3-Reranker 0.6B (Apache-2.0); **fallback gte-reranker-modernbert-base**
  (Apache-2.0, 150 MB) to measure next. Measure-only: Jina Reranker v3 (CC-BY-NC-4.0, not run).
- **Wave-2 embedders (ORD-212 follow-up, same sitting)**: bge-m3 .6009/.5446 dense, .8053/.8258
  hybrid; gte-Qwen2-1.5B .6204/.5575, .8079/.8292; mxbai-large-v1 .5541/.5052, .7832/.7914;
  arctic-l-v2.0 .5333/.4946, .7909/.8047; granite-97m-r2 .5421/.5104, .7852/.8046; harrier-0.6b
  .4189/.3711, .7814/.7782; Qwen3-Embedding 4B (results file). Failures recorded with causes:
  e5-large & nomic-v2-moe 512-token GGUF max at 1024-char chunks; kalm-mini & voyage-4-nano
  400 on the pooling path.
- **Qwen4-35B-A3B (T215 follow-up)**: unblocked — the `-00002-of-00002` file is the shared
  n-gram table (ISTA card); llama.cpp v1.3.0 full build in `~/.hermes/tools/llama.cpp-v1.3.0/build-full`;
  tuner 52.2 tok/s @4096 / 51.7 @8192; coding gate FAIL **0.65** (16 tasks, 84 findings);
  bench refused (candidate gates pending). Keep candidate.
- **Deep research sweep** `EVAL-LANDSCAPE-2027.md`: 2–4B & 35B-MoE field (gemma-4-E2B/E4B
  apache-2.0; Qwen3.5-9B; Qwen3.6-35B-A3B; Qwen4-35B-A3B 1M ctx), 2027 embedder/reranker
  entrants (pplx-embed-v2-late-9b MIT; gte-reranker-modernbert-base; Nemotron-3.5-Rerank; zerank-2),
  and the enlistment ledger §5.
- **Next**: rerun e5/nomic at --chunk-chars 384 --ctx 512; probe kalm/voyage pooling; Qwen3-Reranker
  4B/8B and gte-reranker-modernbert-base fetches; roster enlistment order for the watchlist;
  hybrid-list rerank.
- Docs: `RERANKERS-RESULTS.md`, `tests/RERANKERS-EXIT.md`, D0363, `benches/M3.5.md`.

## T221 embedder deep-dive (2027-01-01, ORD-217, owner order) + Inkling-2-Mini (owner request)

- **Owner order OD-216**: top embedder class through the MTEB-inspired board on the frozen set —
  harness `eval/embed/deep/` (`deep_eval.py`, `robust_queries.py`, `slice_eval.py`,
  `queries-multilingual.jsonl`, `MANIFEST.json`), results in `EMBEDDER-DEEPDIVE-RESULTS.md`,
  record D0368.
- **Headline**: voyage-4-nano best balanced permissive embedder (extended retrieval R@10 .6705,
  nDCG@10 .6085, nDCG@100 .6760, MAP@100 .4741; STS AUC .871; Cohen's d 1.63); e5-large/Nomic
  v2 MoE highest raw at 384-char chunks; embeddings are **not interoperable** across models
  (cross R@10 .03–.11 except bge-m3→e5 .549); best-chunk retrieval beats doc pooling; code/table
  docs easiest, long docs hardest; MRL truncation cheap.
- **Inkling-2-Mini (owner request)**: Thinking Machines, Apache-2.0, 26.4B/3.4B active looped MoE,
  1M ctx; ISTA GSQ-RCO single-file GGUFs (IQ3_S 11.43 GB; recommended 99.2% of base). Measured:
  tuner 11.2 tok/s @4K / 10.5 @8K; coding gate **FAIL 0.55** (16 tasks, 94 findings); keep
  candidate; not on par with Qwen4-35B-A3B measured (0.65). Full record in `EVAL-LANDSCAPE-2027.md` §7,
  `benches/M3.5.md` §9.
- **Owner follow-ups queued**:
  1. Inkling variants from other labs (smaller/faster: unsloth UD-IQ1_S 7.76 GB, ISTA IQ2_S 8.98 GB,
     Q2_K_XL 9.79 GB, Xylolabs IQ2_XXS; lmstudio MLX 4/6/8-bit; thinkingmachines Inkling-2-Small
     594B/17B active — not runnable here) — test speed/quality of a smaller variant.
  2. Engine comparison on Qwen4-35B-A3B and Inkling-2-Mini with **Strata LLM** (stratallm.org, Zig
     engine, Metal/CUDA, MoE experts streamed from RAM) and **Splash** (incoai/splash, Apple
     Silicon, MoE experts streamed from SSD/RAM, `brew install incoai/tap/splash`), with
     performance-knob tuning and thinking modes — after the embedder deep dive.
- **Inkling smaller variant measured**: unsloth UD-IQ1_S (7.76 GB, file_type 24): tuner 15.4 tok/s
  (gpu_layers 0, all-CPU fastest point; -ngl 99 smoke rc 0) vs IQ3_S 11.2 → +37% faster; same-5-task
  gate subset 0.1625 vs IQ3_S 0.2000 (loses quality). Keep IQ3_S as operating point; UD-IQ1_S as the
  speed option. Inkling-2-Small = 594B/17B active (~594 GB) → not runnable on this host.

## T217 (ORD-213) — MODEL_CAPS probes (2027-01-02)

- Delivered: `crates/codex-models/src/caps.rs` (`ModelCaps`/`CapValue` with per-cap provenance,
  `save`/`load`/`list_ids`/`verify_hash`), `codex models caps <id> [--json]`, placement union
  (ORD-205) of measured model ids, probe `eval/caps/probe_caps.py`, records under
  `<state>/models/caps/<id>.json` (default `~/.local/state/codex/models/caps`), docs
  `MODEL-CAPS-RESULTS.md`, record D0362, exit `tests/MODEL-CAPS-EXIT.md`.
- Measured (host `h1:be394b0367d90825`, llama.cpp 1.3.0-dev f1abd29): qwen3.5-2b ctx 32768, pp512
  548.11 / tg128 38.89 t/s, RSS 1498.7 MB, grammar ✓ json_schema ✓ tools ✓ (0.375), gate 0.375 FAIL;
  qwen3.5-4b ctx 32768, pp512 213.59 / tg128 19.04, RSS 3035.9 MB, gate 0.0875 FAIL; qwen4-35b-a3b
  (candidate) ctx 16384, pp512 168.63 / tg128 17.31, RSS 12226.4 MB, gate 0.65 FAIL.
- Finding: the tuner's frontier `mean_tok_s` is prompt processing (`llama-bench -p 8 -n 0`); caps now
  keep `pp_tok_s`/`tg_tok_s` (`-p 512`/`-n 128`) separately from `tuner_pp8_tok_s`. Grammar probes
  need line-separated GBNF and `--reasoning off` (reasoning preamble exhausts short windows).
- Carried: ctx above the ladder cap, thinking-on structured output, server RSS, non-default variants.

## T219 (ORD-215) — engine floors and the G3 re-baseline run (2027-01-02)

- Delivered: `eval/semantic/GATE.md` dated re-baseline section (G3a ≤ measured floor + 64 MiB;
  G3b unload releases ≥ 60 % of warm; G1/G2 and T145 miss untouched); `eval/semantic/engine-floors.md`
  + `benches/results/engine-floors.json`; probe `crates/codex-index/examples/mem_probe.rs` +
  `eval/semantic/floor_probe.sh` + `eval/semantic/llama_floor.sh`; adopted lever CPU-only EP
  pinning (`OrtConfig.cpu_only` default true) with test `ort_default_config_pins_the_cpu_execution_provider`;
  `ENGINE-FLOOR-RESULTS.md`; record D0365; `tests/ENGINE-FLOOR-EXIT.md`.
- Floors: ORT auto 531.9 MB after drop vs CPU-pinned 209.3 MB (arena off 209.0 / threads1 209.2 /
  spin off 209.3 — no floor change, rejected); llama.cpp bge-small f16 server 174.2 warm →
  0 MB after stop; sidecar-with-idle-exit not measured (option).
- Re-measured run (CPU-pinned): G1 +21.66 pp PASS; G2 p50 9.20 ms PASS (was 20.91); G3a PASS
  (267.3 ≤ 273.3 MB, margin 6.0 MB); **G3b FAIL** (0.06 MB = 0.02 % released < 60 %) — the
  re-baselined gate FAILS on G3b, recorded as a miss, thresholds unchanged. The ORT CPU pool is
  retained in-process; ≥ 60 % release needs a process boundary (llama.cpp server; sidecar option).
- Raw files: `benches/results/m3-semantic-{eval,idle-rss}-rebaseline.json`; T145 raw files
  preserved via `CODEX_M3_OUT`.

## T220 (ORD-216) — evaluation completion wave, PARTIAL (2027-01-02)

- **Done this sitting**: roster enlistment — `crates/codex-model-domain/data/roster.json`
  `2027-01-02.1` (38 models: 5 kept, `inkling-2-mini` candidate measured, 32 `enlisted` with the
  card as provenance); engine check — `EVAL-ENGINES-RESULTS.md`: Splash 1.9.3 installs but
  **refuses on M1** (`apple_gpu_family_9_required`, M3+ needed); Strata LLM Terminal 0.1.101
  installs (signed install.sh, `~/.local/bin/strata`) and serves Inkling-2-Mini IQ3_S headless
  (`--no-tui --yes --tune skip --context 4096`) at **≈7.6 t/s marginal decode / ≈5.1 t/s
  end-to-end** (128-token completion 24.99 s) — on par with llama.cpp llama-bench tg128 7.49 t/s
  (pp512 69.04) on the same IQ3_S file; a 15-token request reads ≈1.5 t/s (~8 s fixed overhead);
  the tuner's 11.2 is prompt processing; engine RSS 11.5–27.6 MB, VSZ 517 GB (mmap);
  `strata scan` says Qwen4-35B-A3B "ready to start" (not served). Record D0367, exit
  `tests/EVAL-COMPLETION-EXIT.md` (Table B lists the open rows).
- **OPEN**: 8 unmeasured embedders (Qwen3-Embedding 8B, pplx-embed-v2-late-9b, granite-small-r2,
  Qwen3-VL-Embedding-8B, EmbeddingGemma-biomed, Param2-1.4B, WeMM-0.9B, Bilge-1B); 8 unmeasured
  rerankers (gte-reranker-modernbert-base, zerank-2, Qwen3-Reranker 4B/8B, Nemotron-3.5-Rerank
  1B/8B, mxbai-rerank base/large v2, hs-rerank-1); LLM wave-3 (gemma-4-E2B/E4B-it, Qwen3.5-9B,
  LFM2.5-1.2B, SmolLM3-3B, MiniCPM4-0.5B/4.1-8B, Nemotron-3-Nano-4B); 35B peers (Qwen3.6-35B-A3B,
  gemma-4-26B-A4B, Nemotron-3-Nano-30B-A3B, Qwen3.6-27B); Strata on Qwen4 (serve/speed/memory/
  gate/thinking/8K/tuning) and gate subset on Strata for Inkling; Inkling variants ISTA IQ2_S,
  Q2_K_XL, Xylolabs IQ2_XXS, lmstudio MLX. All were entered `enlisted` in the roster; no numbers
  were invented.

## T220 continuation A — the vector half (ORD-216, 2027-01-02)

- **Done**: embedders 6/8 measured (`EMBEDDERS-RESULTS.md` §The unmeasured eight, D0370):
  granite-small-r2 0.5631/0.8077, EmbeddingGemma-biomed 0.4705/0.7952, Bilge-1B 0.3534/0.6870,
  WeMM-Omni-0.9B 0.5135/0.8052, Qwen3-Embedding-8B Q4 0.5750/0.8331 (84 min corpus, 289 ms/query,
  RSS 5.8 GB), Qwen3-VL-Embedding-8B Q4 0.5607/0.8092 — none beats voyage-4-nano (0.6085/0.8362);
  pplx-embed-v2-late-9b (no GGUF for late-9b; no `pplx` arch in llama.cpp) and Param2-1.4B (no
  GGUF; custom modeling code) recorded. Rerankers: **gte-reranker-modernbert-base measured and
  becomes the pick** (qwen3 0.6371 vs 0.6235, bge 0.6042 vs 0.5697, 5.96 s vs 25.5 s p50, Apache-2.0
  Q8 161 MB, RSS 286 MB); mxbai-base-v2 degraded (0.0663/0.0639; prompt template class).
  Harness fixes: `rerank_eval.py` missing `import os`; empty-chunk vec-index remap (doc D0296, old
  index 1710 → 2790-chunk list). Record D0370; commit `8cc9042` + follow-up.
- **Open**: rerank queue still running (`eval/rerank/run_unmeasured.sh`): mxbai-large-v2,
  Nemotron-3.5-Rerank 1B (openmdw-1.1), Qwen3-Reranker 4B, zerank-2, Nemotron-3.5-Rerank 8B rank,
  Qwen3-Reranker 8B (GGUFs fetched in `/Volumes/ext/models/reranker-eval/`); hs-rerank-1 ONNX
  path (install onnxruntime + a harness; not built). Part B (LLM wave-3, 35B peers, Strata on
  Qwen4, Inkling variants) waits.
