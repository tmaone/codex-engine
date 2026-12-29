# ORD-002 — T2: `codex-proto` (values, cells, cell paths, facets, epochs, errors)

status: ready (not yet dispatched) · milestone: M0 · refs: M0-DoR D2 + T2; spec §7.1, §7.2, §7.4,
§17.3; R10 (null-with-reason), R1 (absent ≠ error); §29.2 epoch semantics

## Goal
Implement `crates/codex-proto` — the pure, I/O-free core types of the addressable core: `Value` /
`Node` split (§7.1), `Cell`, the §7.2 cell-path grammar parser, the §7.4 facet set with
null-with-reason (R10), `Epoch`, the §17.3 error taxonomy, and facet-request parsing. No resolvers,
no I/O, no CLI wiring (those are T3/T4).

## Scope (allowed paths)
`crates/codex-proto/**`, `Cargo.toml` (workspace deps needed for this crate), `Cargo.lock`;
append the `## ACK` / `## RESULT` blocks of this file; one line in `plans/NEXT-STEPS.md` ("Done").
Nothing else. Spec/records are read-only for you.

## What to build (per M0-DoR D2 — read it first)
- **Values/nodes (§7.1)**: `Value` crosses a process boundary (Null, Bool, Int, Float, Str, List,
  Map/Table, Path, Bytes?); the in-process `Node`/`Cell` carries path, kind, value, facets. Decide
  the split exactly as §7.1 states it and record any minimal choice you had to make.
- **Cell-path parser (§7.2)** — the path + facet surface only (a strict subset of §8): dotted
  segments, numeric indices, `~`, `@facet`, quoted strings, escapes, `(args)` slot parsed but not
  evaluated. Errors carry a byte span; `E_PARSE` from §17.3.
- **Facets (§7.4)**: all facets of the table (value, type, desc, desc_origin, prev, history, source,
  tier, kind, ext, hash, mtime, size, ops, writable, managed_by, secret, children, truncated,
  epoch, stale, and the job facets) + the extra ones named below the table. A facet that cannot be
  computed is `null` with a reason (R10) — model "why null" explicitly; never fabricate.
- **Epoch**: `u64`, monotonic per state; `@epoch` on a node; no watcher logic here.
- **Errors (§17.3)**: the `E_*` taxonomy (code, message, path?, span?, hint?, candidates?) and a
  typed error enum; the envelope types (`ok/data/epoch/warnings` | `ok/false/error`) belong here or
  in `codex-proto` as you judge — say which in RESULT.
- **Facet requests**: parse `cell@facet`, `@value`, batching (`@type,@desc`) per §7.2/§7.4.
- **Unit tests**: grammar round-trips and failures (escapes, indexes, `~`, facets, spans),
  facet-set completeness against §7.4, null-with-reason, error codes, epoch monotonicity.
- Record the minimal decisions taken where the spec is silent (DoR §5) in `## RESULT`.

## Acceptance
- `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test
  --workspace` green; new deps only from M0-DoR §3 picks (no new crates without asking).
- No `unsafe` (workspace deny); no panics on malformed input (return errors).
- `NEXT-STEPS.md` Done line updated; commit `feat(codex-proto): …` + push; `## RESULT` with commit
  sha, files, commands + outcomes, decisions, next step.

## Environment (at dispatch)
- Host macOS 27.3.1 arm64; rustc/cargo 1.101; GPU busy with the ultra job (do not touch);
  CPUs 0–1 pinned to the job — keep test builds normal (no parallel heavy jobs).
- No VM needed for T2. Lima VMs stopped; colima/dockhand running (do not touch).
- Repo clean at `df25e09` (research fixes: §17.3 pointer, README, dispatch protocol) — pull first.

## ACK

accepted (2026-12-29) — mode: Principal Rust Architect + Principal Database Architect (pure data
model, no I/O). Scope as written: `crates/codex-proto/**`, `Cargo.lock` (root `Cargo.toml`
unchanged; no workspace-level dep needed), this file's `## ACK`/`## RESULT`, one `NEXT-STEPS.md`
Done line. Deps used are M0-DoR §3 picks only (`serde` 1.0.230 with derive, `serde_json` 1.0.157
with `preserve_order`, `thiserror` 2.0.27). No resolvers, no CLI wiring, no I/O, no `unsafe`.
Notes: the DoR's §7.9 pointer is §7.4/§17.3 as the handover warned; the `E_*` list is taken from
§17.3's table + C87-19 additions + the three M0 codes D2 names; the `E_* → ContractErrorClass`
mapping table §17.3 requires is not published in the edition, so a total documented mapping was
written (see RESULT).

## RESULT

done (2026-12-29). Code commit `fb4be34` — `feat(codex-proto): values, cells, cell paths, facets,
epoch, errors (T2)`; this `RESULT` + the `NEXT-STEPS.md` line land in the docs commit that follows
on the same branch (`m0/t2-codex-proto`), which notes that sha.

**Files** — `crates/codex-proto/Cargo.toml`, `Cargo.lock`; new source `crates/codex-proto/src/`:
`lib.rs` (re-exports, module map, decisions), `value.rs`, `path.rs`, `facet.rs`, `cell.rs`,
`epoch.rs`, `error.rs`, `envelope.rs`, `span.rs`; `docs/implementation/plans/dispatch/
ORD-002-T2-codex-proto.md` (this block), `docs/implementation/plans/NEXT-STEPS.md` (Done line).

**Commands + outcomes** (host macOS arm64, cargo 1.101.0):
- `cargo fmt --all -- --check` → clean (exit 0).
- `cargo clippy --workspace --all-targets -- -D warnings` → clean (exit 0).
- `cargo test --workspace` → 85 tests pass in `codex-proto` (lib), 0 failed; other crates 0 tests.
- `cargo build --workspace` → ok.
- `python3 tools/docs/build.py` → `records 772 sections 491` (unchanged counts); `check.py` → the
  known `Q01` false positive only (exit 1 baseline, identical to before the edit).

**What landed**
- **Values (§7.1 / C87-21)** — `DataValue`: Null, Bool, Int(i64), Float(f64), Str, Bytes(Arc<[u8]>),
  Path, List, Map (insertion-ordered), Table (typed `Column`s + rows), Ref(CellPath),
  Error(NodeError) plus Size{bytes, base SI/IEC}, Duration(i128 ns), Percent(f64),
  Date(TimeWindow), Regex{pattern, flags}, Range{lo, hi, inclusive}. Natural JSON with `$`-tagged
  unambiguous extras (`$bytes`, `$path`, `$ref`, `$error`, `$size`, `$duration`, `$percent`,
  `$date`, `$regex`, `$range`, `$table`, `$float`, `$map`); lossless serde round-trip incl.
  insertion order; Int vs Float distinguished by the JSON number.
- **Cell (§7.1, D2)** — `Cell { path, kind, value, facets }`, `CellKind` = the §7.4 `@kind`
  closed set (10 kinds).
- **Cell-path parser (§7.2 + §8.2 postfix + C87-21)** — `parse_expr`, `parse_path`,
  `parse_facet_request`; AST `CellExpr`/`CellPath`/`Segment`/`FacetSel`/`Action`/`CallArgs`/
  `Literal`; dotted segments, quoted strings with escapes (`\" \\ \n \r \t \0 \u{…}`), bracket
  postfix `[N]`/`[*]`/`[lo..hi]` (half-open), `~` home segment, `?` optional segments and trailing
  `?`, `@facet` (ident or quoted, `@a,@b` batching), `~action` from the closed set
  (`verify|on_fail|dry_run|undo`, R285/§S.1), `(args)` / `.(args)` call slots parsed not evaluated
  (positional values, lists, maps, cell paths, `--switch[=value]`). Every failure is
  `E_PARSE` with a byte span + 1-based `line:col`; canonical `Display` round-trips (fixed point).
- **Facets (§7.4)** — `Facet::ALL` = 52: the table (21: value, type, desc, desc_origin, prev,
  history, source, tier, kind, ext, hash, mtime, size, ops, writable, managed_by, secret,
  children, truncated, epoch, stale), the job facets (5: schedule, last_run, next_run, status,
  last_result), the extras named below the table (manager, adapter, semantic, semantic_scope,
  corpus_fetched_at, stale_after, ephemeral, desc_origin/truncated/status shared), and the v0.2
  additions §7.4 lists (layer, layers, shadowed, derived_conf, allowed, component, component_src,
  coverage, incomplete, scope, by, recent, switches, switches_origin, switches_conf, positional,
  help, libs, support). Each with a static `FacetSpec` (name, type, group, section, meaning);
  job facets restricted to `CellKind::Job`.
- **Null-with-reason (R10)** — `FacetEntry::{Value, Null(NullReason)}`; `FacetMap` sparse;
  `NullReason::{new, not_applicable, not_computed, unavailable, not_applicable_to_facet}`;
  `Cell::set_null_facet` records the reason and mirrors it into `@desc` (origin `generated`) when
  no authored `@desc` exists; serialises as JSON `null`; never an error, never a fabricated value.
- **Epoch (§9.2 rule 1, D2)** — `Epoch(u64)` + `EpochClock` (`bump`/`try_bump`/`observe`,
  monotonic, saturates at `u64::MAX`); `@epoch` facet value is Int.
- **Errors (§17.3 + C87-19)** — `ErrorCode` 37 codes (20 table + 14 round-14 additions + M0's
  `E_UNKNOWN_DOMAIN`, `E_NOT_MOUNTED`, `E_NO_FACET`; no phantom `E_LOCKED`/`E_GRANT`), stable
  `E_*` wire strings, `ALL`; `ContractErrorClass` (9, §16.9) with a total `class()` and
  `is_retryable()`; `ErrorPayload` `{code, message, path?, span?, hint?, candidates?}` (empty
  optional fields omitted on the wire); typed `CodexError` (Parse, NotFound, Ambiguous,
  UnknownDomain, NotMounted, NoFacet) with `code()/class()/is_retryable()/to_payload()`.
- **Envelope (§17.3)** — in `codex-proto` (`envelope` module): `Envelope::{Ok(Success{data, epoch,
  warnings}), Err(Failure{error})}` serialising exactly `{ok:true,data,epoch,warnings}` /
  `{ok:false,error}`; inconsistent JSON rejected, not panicked.

**Minimal decisions where the spec is silent (DoR §5)**
1. Split: `DataValue` only (C87-21's wire half); `EvalValue` (Opaque/Routine/Stream/Closure)
   deferred to `codex-lang` (M1.5) — M0 has no evaluator.
2. `Node` liveness (§7.1 `ValueSlot`, `NodeState`, `source`) deferred to `codex-graph` T3; T2
   ships `Cell` as D2 names it.
3. `Epoch` is the `u64` counter (D2, §9.2 rule 1); the round-14 generational pair `{t0, user}`
   wraps it in the daemon and is not in M0.
4. Envelope lives in `codex-proto` (shared by every later crate; §16.2 places `Contract<S>` here).
5. `ErrorCode → ContractErrorClass` mapping and `is_retryable()` are total and documented in
   `error.rs`; §17.3 requires them but publishes no table (retryable: Busy, Timeout, Unavailable,
   Conflict, StaleCursor, KeyringLocked). `Cancelled` has no code.
6. `Map` is an in-crate insertion-ordered map (IndexMap behaviour); `serde_json` `preserve_order`
   keeps JSON key order on the way in, so no new direct crate beyond the §3 picks (indexmap only
   arrives transitively inside serde_json's own feature).
7. `Span { start, end, line, col }` (byte offsets + 1-based line/col in one value) is what the
   payload's `span?` carries; `warnings` is `Vec<String>` (§17.3 fixes the field, not its shape).
8. `~` after a dot is the home segment (`fs.~`); `~ident` after a segment is an action from the
   R285 closed set — `bin.rg.env~refresh` (§10.5/§7.2 prose) is therefore an `E_PARSE` today; an
   id starting with a digit (a ULID) is quoted: `txn."01JGABC"~undo`. `?` after a segment is
   segment-optional; a trailing `?` on the expr is allowed once.
9. Parser leniency: whitespace skipped between tokens (never inside quotes); comma-batched facets
   accepted alongside repeated `@`; `null` accepted as an argument literal; negative indices and
   range bounds parse as `i64` (their meaning is a resolution question); path-surface strings do
   not interpolate; `[lo..hi]` is half-open.
10. Metadata shapes the edition leaves open: `Table` columns are `{name, type}`; `TimeWindow`
    bounds are Unix epoch ms (inclusive); `Facet` groups/sections are this crate's grouping;
    `FacetMap` serialises bare facet names (no `@`) and a null entry as JSON `null`.

**Next step** — M0 T3 (`codex-graph`): `Resolver`/`Mount` on these types, `EpochClock` per graph,
`env`/`fs`/`bin` resolvers (R14 skeletons), `E_UNKNOWN_DOMAIN`/`E_NOT_MOUNTED`/`E_NO_FACET` at
bind time; then T4 CLI `get`/`tree` over `Envelope` + `FacetRequest`.
