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
