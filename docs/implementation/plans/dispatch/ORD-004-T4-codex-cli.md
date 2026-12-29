# ORD-004 — T4: `codex-cli` — `codex get` / `codex tree` (`--json`, `--depth`), stable errors

status: queued for the development session · milestone: M0 · refs: M0-DoR D4 + T4; spec
§17.3 (envelope + error catalogue), §7.2, §7.4; R10

## Goal
The `codex` binary's M0 verbs: `get` and `tree`, wired over `codex-graph`/`codex-proto`.

## Scope (allowed paths)
`crates/codex-cli/**`, root `Cargo.toml`/`Cargo.lock`, this order file, one line in `plans/NEXT-STEPS.md`.

## What to build (M0-DoR D4; minimal choices per DoR §5, recorded in RESULT)
- `codex get <cell> [--json]`: default facet `@value`, or `<cell>@facet` / `@type,@desc` batching;
  `--json` = one JSON object, **keys sorted**: `cell`, `kind`, `value`, `type`, `epoch`, `facets`
  (requested facets only; `null` + reason when uncomputable per R10). Text mode: the value.
- `codex tree <cell> [--depth N] [--json]`: default depth 1; children name + kind (+ `@size`/`@mtime`
  when stat is cheap); `@truncated` marker when capped; sorted output; `fs.~ --depth 2` works.
- Errors per §17.3: stable code (`E_PARSE`, `E_NOT_FOUND`, `E_NO_FACET`, `E_UNKNOWN_DOMAIN`, …) on
  stderr, exit 1; `--version`; `--help`; never a panic.
- Golden JSON tests (pretty + compact) and CLI integration tests (assert_cmd or std::process).

## Acceptance
fmt / clippy -D warnings / test workspace green; `./target/debug/codex get env.PATH --json` and
`codex tree fs.~ --depth 2` run on this host; append `## ACK` / `## RESULT`; commit + push `main`.

Executor: the **development** session (formerly implementation), working sequentially in the main checkout on branch `main`; persona per repo `AGENTS.md` (name your principal mode(s) first line); commit + push `main`. Kanban is the ledger only; the researcher verifies and folds.

Env: host macOS arm64, cargo 1.101; ultra GPU job running (do not touch); Lima VMs stopped except when this order says otherwise; colima/dockhand running (do not touch); repo main includes T2 merged (`a6edc8e`) and this order.

## ACK
accepted — 2026-12-29, development session (mode: implement + verify). Scope as written:
`crates/codex-cli/**`, root `Cargo.toml`/`Cargo.lock`, this file, one line in `plans/NEXT-STEPS.md`.
ACK recorded together with RESULT in the same commit.

## RESULT
commit `a7318f2` (on `main`; this RESULT rides in the docs commit after it).

**Files** (`crates/codex-cli/`)
- `Cargo.toml` — deps: `clap = "4.6"` (derive), `codex-graph`, `codex-proto`, `serde_json = "1"`; dev:
  `blake3 = "1.8"`, `tempfile = "3"` (all M0-DoR §3).
- `src/main.rs` — clap parse, dispatch, one write to stdout, `CODE: message` to stderr, exit 1.
- `src/cli.rs` — `codex get <cell> [--json [--pretty]]`, `codex tree <cell> [--depth N] [--json [--pretty]]`
  (clap `version`/`help`; `--version` → `codex 0.0.1`).
- `src/get.rs` — `parse_facet_request` + `Graph::host()`; default facet `@value`; `@type,@desc` batching.
- `src/tree.rs` — `parse_path` + `Graph::children` recursively to `--depth` (default 1, 0 = cell only).
- `src/render.rs` — text value rendering, `null (reason)`, sorted-key JSON finish, error rendering
  (unit tests included).
- `tests/cli.rs` — 19 integration tests (`std::process` on `CARGO_BIN_EXE_codex`, fixture HOME/PATH):
  golden JSON compact **and** pretty for `get env.PATH --json` and `tree env --json`; golden
  `get pkg --json` (absent); text mode; `@type`, `@type,@desc`; R10 null facet (`@hash` on an env
  var); hash on request (`fs.~."a.txt"@hash`); error codes `E_UNKNOWN_DOMAIN`, `E_NOT_FOUND`
  (+ candidate), `E_NO_FACET` (+ hint, path), `E_PARSE` (+ `at 1:5`), tree errors; `fs.~ --depth 1/2`
  text + JSON fixture tree; depth 0; file-only tree; 256-child cap + `truncated` marker (259 files);
  `bin.<name>` from a fixture PATH; `--version`/`--help`; host smoke (`get env.PATH --json`,
  `tree fs.~ --depth 2`).

**Commands + outcomes** (macOS arm64, cargo 1.101.0)
- `cargo fmt --all -- --check` → clean; `cargo clippy --workspace --all-targets -- -D warnings` → clean
- `cargo test --workspace` → codex-cli 3 unit + 19 integration, codex-graph 44 + 7, codex-proto 86; 0 failed
- host acceptance: `./target/debug/codex get env.PATH --json` → one sorted-key JSON object (value =
  `[{"$path":…},…]`); `./target/debug/codex tree fs.~ --depth 2` → 479 lines, header
  `fs.~  directory  size=…  mtime=…`.

**Decisions (M0-DoR D4 / §5 minimal choices)**
1. **`get --json` shape** — one object, keys sorted: `cell`, `epoch`, `facets`, `kind`, `type`,
   `value`. `value` is the cell's value in the proto wire JSON (§7.1 `DataValue::to_json`: a path is
   `{"$path": "…"}`, `Type` tag preserved); `kind` is the `@kind` string or `null` (absent domain);
   `type` is `Cell::type_label()`; `epoch` is the graph epoch; `facets` holds **only the requested
   facets** (default `@value`), each as its value or `null`.
2. **R10 null facets** — a requested null facet renders `"<name>": null`; the reason is added as
   `facets.desc` when `desc` was not itself requested (and also when the cell has no kind, e.g. an
   absent domain, so `get pkg --json` carries the absence reason). When `@desc` is requested its own
   value is printed (the null entry keeps its reason in the graph; the CLI does not add a second key).
3. **Sorted keys and `preserve_order`** — the workspace enables `serde_json/preserve_order` (proto §7.1
   value map keeps insertion order), so `serde_json::Map` is insertion-ordered; the CLI builds every
   output object through a `BTreeMap`, which makes sorted order structural, not accidental.
4. **`--pretty`** — added (with `--json`) so both compact and pretty JSON are golden-tested; default
   output compact, one trailing newline. Pretty is `serde_json::to_string_pretty` (2-space indent).
5. **Text mode** — `get`: the value, scalars as written, a list one item per line, a null facet as
   `null (reason)`; one facet → just its value; several facets → `@name: value` lines. `tree`: root
   line = the cell path as written; children indented two spaces per level; label = display key
   (quoted when §7.2 requires, e.g. `"a.txt"`); line = `name  kind  size=…  mtime=…` with
   `size`/`mtime` only when the resolver computed them; a capped listing ends with
   `… truncated (256 of N children)`.
6. **`tree --json` shape** — per node, sorted keys: `cell`, `children` (always present, `[]` at depth
   0 or for leaves), `epoch`, `kind`, `mtime` + `size` when the cell has them, `truncated: true`
   only when the listing was capped. `mtime` is Unix seconds (T3 `@mtime`).
7. **Cap** — 256 children per listing (`CHILD_CAP`), applied per node after the resolver's sorted
   listing; the resolver itself is uncapped (T3); JSON carries `truncated`, text the `… truncated`
   line. Hidden entries are included (fs resolver includes them; no `--all` in M0).
8. **`tree` argument** — `parse_path` only: a facet or leading `@` in `codex tree` is `E_PARSE` (use
   `get` for facets). `tree` of a non-container (file, env var) prints that node and no children.
9. **Errors** — `CODE: message` on stderr, then optional `  at line:col` (parse span), `  hint: …`,
   `  candidates: …`, `  path: …` (only when the message does not already name it); stdout empty;
   exit 1. clap's own usage errors (`--nope`, missing subcommand) keep clap's exit code 2 — they are
   not one of our typed errors; `--help`/`--version` exit 0.
10. **Candidate form** — printed as the resolver produced them: `fs` returns sibling cell paths
    (`fs.~."a.txt"`), `env`/`bin` return bare names (`PATH`) — a T3 inconsistency to normalise in a
    later record/fix (not visible to `get` other than in this stderr line).
11. `crates/codex-cli` is a binary crate; items are `pub(crate)` (workspace lint `unreachable_pub`).

**Next step**: T5 (grammar parser + fuzz) / T6 (benches: `codex get env.PATH --json`,
`codex tree fs.~ --depth 2` cold p50/p95 on macOS and the ubuntu-26.04 VM) / T7 (fixtures + golden
files) / D8 records — the CLI output shapes above are what T7's golden files should pin.
