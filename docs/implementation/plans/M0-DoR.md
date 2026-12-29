# M0 — Definition of Ready (R6), 2026-12-29

Milestone M0 from Annex D: **Addressable core** — `codex-proto`, `codex-graph`, resolvers for
`env` / `fs` / `bin`, CLI `get` / `tree`. Exit criterion (Annex D): *`codex get env.PATH --json`
and `codex tree fs.~ --depth 2` on macOS and Linux in ≤ 80 ms cold; grammar parser fuzzed.*
Requirements closed: **R1, R2, R3 (files only), R10, R14, R28**. Estimate 2 weeks, one developer.

## 1. Scope — what M0 delivers

| # | Deliverable | Contents |
|---|---|---|
| D1 | **Cargo workspace** at repo root (`Cargo.toml` workspace, `crates/`), CI (fmt, clippy `-D warnings`, test, bench smoke) | `crates/codex-proto`, `crates/codex-graph`, `crates/codex-cli`; bin `codex` (single binary, multicall comes later) |
| D2 | **`codex-proto`** — values, cells, facets, epochs, errors | `Value` enum (Null, Bool, Int, Float, Str, List, Map/Table, Path, Bytes?), `Cell` (path, kind, value, facets), the **cell-path parser** (§7.2: domain, subpaths, `~`, `@facet`, escapes, numeric indices, `*` glob only if §7.2 lists it), facet set of §7.4 (value, type, desc+origin, prev, history, source, tier, kind, ext, hash, mtime, size, ops, writable, managed_by, secret, children, truncated, epoch, stale — computed ones may be `null` with `@desc` saying why, R10), `Epoch` u64, error type with stable codes (`E_PARSE`, `E_UNKNOWN_DOMAIN`, `E_NOT_FOUND`, `E_NOT_MOUNTED`, `E_NO_FACET`, … see §17.3 for the canonical list), `Facet` request parsing |
| D3 | **`codex-graph`** — resolvers for `env`, `fs`, `bin` + mounts/epochs | `Resolver` trait (`resolve(path) -> Cell`, `children(path)`, `facets`), `Mount` (domain → provider or absence), `Epoch` counter; `env` resolver: process env, `$PATH` split, `/etc/shells`, `$SHELL`, `$PWD` — **skeletons only at start** (R14: directory listings of mount roots, `$PATH` entries, `/etc/shells`, `$SHELL`, env; no file parsed, no package manager touched); `fs` resolver: files/dirs, `~` home, stat data, optional hash on request; `bin` resolver: PATH executables (file list + stat; no `--help`); a domain with no provider exists and reports `@managed_by: none` / kind null (R1) |
| D4 | **`codex-cli`** — `codex get <cell> [--json]`, `codex tree <cell> [--depth N] [--json]` | `get`: resolves a cell, prints `@value` by default or the named facet (`env.PATH@source`), `--json` = one JSON object (cell path, kind, value, type, epoch, facets requested); `tree`: children listing (names + kind + size/mtime when cheap), `--depth` (default 1, `fs.~ --depth 2`), truncated marker when capped (`@truncated`); errors → stable code on stderr, exit 1; `--version`; help text; output stable enough to test (sorted keys) |
| D5 | **Grammar parser (subset) fuzzed** | the cell-path / expression grammar of §7.2 + §8 that M0 needs (`get`, `tree` arguments, cell paths, facet selectors, quoted strings) as a parser crate-internal (logos lexer + winnow or hand-written), with a `cargo fuzz` target and a corpus; **no evaluator** (M1.5/Ops) — only the parser and the AST → path/facet resolution |
| D6 | **Benches + cold-start harness** | `hyperfine` (or criterion) script for `codex get env.PATH --json` and `codex tree fs.~ --depth 2`: cold = new process; p50/p95 over 20 runs; report in `benches/M0.md`; target (Annex I.2): **≤ 80 ms p95 cold** on macOS (this host) and Linux (ubuntu-26.04 VM) |
| D7 | **Fixtures + tests** | fixture tree (small dir with files/dirs/symlinks, a `.env`-like file *not* parsed — R3 says files opaque until asked); integration tests: `codex get env.PATH --json`, `codex get env.PATH@type`, `codex tree fs.~ --depth 2`, unknown domain, missing facet, `--json` schema golden files; parser property tests + fuzz target; unit tests per resolver |
| D8 | **Records** | M0 DoR (this), README of the workspace, ADR-style notes for the crate boundaries; spec references (R1/R2/R3/R10/R14/R28) linked to tests |

## 2. Out of scope for M0

Daemon, IPC, watchers/coherence (§9 beyond the initial epoch), write path (M1), `codex-lang`
evaluator (M1.5), discovery/index (M2), TUI (M5.5), package/cfg resolvers (M5), history/prev,
`@ops` execution, MCP, the multicall dispatch table for other verbs (only `get`/`tree`), secret
scrubbing (values returned raw here; `@secret` is computed false unless a rule exists).

## 3. Dependencies (from DEPENDENCIES.md picks)

| concern | crate | note |
|---|---|---|
| CLI | `clap` 4.6 (derive) | subcommands `get`, `tree`; `--json`; `--depth` |
| serialisation | `serde`, `serde_json` | JSON output |
| lexer/parser | `logos` 0.16 + `winnow` 1.0 (or hand-written RD) | grammar subset of §8/§7.2 |
| errors | `thiserror` 2.0 (+ `anyhow` in the bin, `miette` for CLI) | stable codes |
| OS facts | `sysinfo` 0.40, `nix` 0.32, `mach2` 0.8 | env, stat, PATH |
| hashing | `blake3` 1.8 | `@hash` when requested (lazy) |
| glob/gitignore | `ignore` 0.4, `globset` 0.4 | fs resolver filters if needed for `tree` |
| time | `jiff` 1.1 | `@mtime` formatting |
| tracing | `tracing` + `tracing-subscriber` | `--log-level` |
| test/fuzz | `cargo-fuzz` (libFuzzer), `proptest`, `tempfile` | parser fuzz + property tests |
| bench | `criterion` or `hyperfine` | cold start harness |

Wrapped at our boundary (one adapter module per concern, per DEPENDENCIES rule).

## 4. Ready-to-start checklist (definition of ready)

| check | state |
|---|---|
| Requirements closed by M0 are fixed (R1, R2, R3 files-only, R10, R14, R28) | ✅ §B.1/B.2/B.3 |
| Facet list fixed (§7.4) | ✅ 20 facets; null-with-reason for uncomputable (R10) |
| Cell-path grammar fixed (§7.2), grammar subset scoped for M0 | ✅ (subset: path + facet + string-literal args) |
| Exit criterion measurable and instrumented (≤ 80 ms cold, macOS + Linux) | ✅ Annex I.2 row; harness D6; Linux host = ubuntu-26.04 VM (start for the run) |
| Test corpus exists (fixtures) | ✅ fixture tree in D7 |
| Library picks confirmed (R5 survey) | ✅ DEPENDENCIES.md |
| Crate boundaries agreed (proto/graph/cli) | ✅ §29.1 names; M0 subset |
| Risk list | §5 |
| No open decision blocks M0 | ✅ (D216–D218, protocol 39 are storage; not needed by M0) |

## 5. Risks / unknowns to resolve during M0

1. **`fs.~ --depth 2` semantics** — what counts as a child of `~` (hidden dirs? symlinks? sizes
   lazy?) — default: names + kind for depth 1, size/mtime when stat is cheap; hidden included
   unless `--all`? Decide in T4 and record.
2. **JSON shape** of `get --json` and `tree --json` is not pinned in the spec — D4 fixes a minimal
   shape (cell, kind, value, type, epoch, facets) and records it in the DoR; a record later.
3. **Cold-start budget on Linux** — file system cache warm/cold; measure both (drop caches not
   available in Lima without root tricks; report with page cache warm, note the difference).
4. **Grammar subset vs §8** — M0 must not mint a second grammar; the parser is the §8 parser with
   a restricted entry point (single cell path / facet); M1.5 adds the evaluator on the same AST.
5. **`env` resolver on macOS vs Linux** — environment from the process; `$PATH` separator; `/proc`
   not used in M0 (no process scanning).
6. **`bin` resolver duplicates** — PATH entries pointing to the same inode; dedupe by first hit.

## 6. Order of work (suggested, 2 weeks)

T1 workspace + CI (0.5 d) → T2 `codex-proto` (2 d) → T3 `codex-graph` resolvers (3 d) → T4
`codex-cli` get/tree (2 d) → T5 grammar parser + fuzz (2 d, in parallel from T2) → T6 benches on
macOS + ubuntu VM (1 d) → T7 fixtures/tests/golden (1 d) → D8 records + review (0.5 d).

## 7. Exit criteria (binary)

- [ ] `cargo test` green: unit + integration + golden JSON; parser fuzz target runs 1 h without a panic
- [ ] `codex get env.PATH --json` returns valid JSON with value + facets on macOS and ubuntu-26.04
- [ ] `codex tree fs.~ --depth 2` returns the home tree (≤ 2 levels, truncated marker when capped)
- [ ] both commands **≤ 80 ms p95 cold** on macOS (this host) and ubuntu-26.04 VM (benches/M0.md)
- [ ] unknown domain / missing facet / parse error → stable error code, exit 1, no panic
- [ ] `cargo clippy -- -D warnings`, `cargo fmt --check` clean
- [ ] README + benches + records written
