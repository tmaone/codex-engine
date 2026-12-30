# ORD-122 — T122: the tantivy index — schema, build, blue-green layout, `codex index rebuild|status`

status: queued for the development session · milestone: M2 · refs: M2-DoR D5/D7; spec §25.2
(lexical stage, schema, boosts), §25.4 (index layout, `meta.json`, blue-green swap,
`E_INDEX_VERSION`), §19.5 (scrub before tokenisation), §29.2 (state/cache layout); ORD-119/120/121

## Goal
The lexical index itself: a `tantivy` 0.27 schema over the `IndexNode`s (every chunk already
redacted), a build that writes `~/.cache/codex/index/` (`meta.json`, `tantivy/`, `paths.dict`)
through a **blue-green atomic swap**, the `IndexLayout` (path resolution, meta read, schema-version
refusal), and the two CLI verbs `codex index rebuild` and `codex index status`. Searching (`codex
recall`) is T123 — this task exposes a minimal `lexical_search` seam the tests can use to prove
redaction and that the index answers terms.

## Scope (allowed paths)
`crates/codex-index/**`, `crates/codex-cli/src/{index_cmd.rs, cli.rs, main.rs}`,
`crates/codex-cli/tests/index_cli.rs`, this order file, one line in `plans/NEXT-STEPS.md`.
Dependency: `tantivy = "0.27"` in `codex-index` (workspace); no other new crate unless needed and
justified.

## What to build

- **Schema** (`schema.rs`): indexed text fields `path`, `path_segments` (the path split on `.`
  and `/` — its own field, tokenised per segment), `key`, `value_text`, `desc`, `source_comment`,
  `package_desc` (empty in M2); fast fields `tier` (u64), `kind` (string), `domain` (string),
  `epoch` (u64), `hash` (string, full 64-hex); stored fields to assemble a card without the source:
  `cell_path`, `tier`, `kind`, `value_preview`, `value_type`, `source`, `hash` (short 16 as the
  card shows), `desc`, `desc_origin`, `ops` (JSON array), `secret` (bool), `epoch`, `domain`,
  `key`. `value_text` is **not stored** (only indexed) — and for a `secret` node it is never
  indexed at all. **Boosts** via a weighted boolean query (record the weights): key-name > path
  segment > path > value > desc, e.g. 4.0 / 3.0 / 2.0 / 1.0 / 0.5 — pick, record, and keep the
  seam for T123.
- **`layout.rs` — `IndexLayout`**: root resolution `CODEX_CACHE_DIR` → `$XDG_CACHE_HOME/codex` →
  `~/.cache/codex`, subdir `index/`; `meta.json` struct `{ schema_version, chunker_version,
  embed_model: null, built_at, counts { nodes, secret_nodes, domains, dict_len }, tantivy_version }`
  (record the exact keys); `read_meta`, `check_schema` → `E_INDEX_VERSION` with both versions in
  the message; `paths.dict` path.
- **`build.rs` — `build_index(layout, nodes) -> IndexStats`**: writes into a sibling temp dir
  `index.build-<pid>` (removing a stale one first), creates the tantivy dir + schema, adds one
  document per node (all text scrubbed — `IndexNode.value_text` is already scrubbed/empty, but the
  builder re-asserts: a `secret` node contributes no `value_text` term), writes `paths.dict`
  (sorted, from the nodes' `cell_path`s via `PathDictionary`), writes `meta.json`, then the
  **blue-green swap**: rename current `index/` → `index.old-<pid>` (if it exists), rename
  `index.build-<pid>` → `index/`, remove the old (best effort); a failure before the swap leaves
  the previous index intact (test it). `counts` filled. Record whether the build is streaming
  (bounded memory) — a few thousand nodes, plain `Vec` is fine.
- **`lexical.rs` — a minimal `lexical_search(layout, query, limit) -> Vec<Card>` seam** (the full
  router/CLI is T123): `QueryParser` on the indexed fields with the weights above, reader from
  `layout`, top-k by tantivy score, card assembled from the stored fields with `rank` assigned and
  `match = Lexical`; a schema mismatch returns `E_INDEX_VERSION`; an absent index returns
  `E_NOT_FOUND` with a hint to run `codex index rebuild`. (No fuzzy here, no grouping.)
- **CLI** (`index_cmd.rs`): `codex index rebuild [--json]` — collect host nodes in M2 (bounded:
  `~/.config/fish/config.fish` and `~/.config/fish/conf.d/*.fish` if present, `$XDG_CONFIG_HOME` /
  `~/.config/codex/fn` registry through `FnSource`, the process `env` through `EnvSource`, `bin`
  names from `PATH` through `BinSource`, bounded caps recorded; anything absent is skipped, never
  an error), build, print a one-line summary (`indexed N nodes (S secret) → <cache>/index`,
  plus per-domain counts) or the JSON stats with `--json`; `codex index status [--json]` — meta
  (built_at, schema_version, counts, dict length) or `E_NOT_FOUND` + the rebuild hint when no
  index exists. Follow the CLI's existing error/exit conventions (`CODE: message`, exit 1).
- **Tests**: `crates/codex-index/tests/index.rs` — build over the fixture nodes (reuse the T121
  fixtures), assert counts, meta, dict = sorted paths, a lexical search for a value word finds the
  cell, a search for a planted secret (assembled at runtime) returns **zero hits** and the secret
  string is absent from every stored field, schema mismatch → `E_INDEX_VERSION`, absent index →
  `E_NOT_FOUND`, failed build leaves the old index intact (simulate by a mid-build error or a
  read-only target), swap replaces the old dir. `crates/codex-cli/tests/index_cli.rs` with temp
  HOME/XDG/`CODEX_CACHE_DIR`: `codex index rebuild --json` then `codex index status --json`
  round-trip; status before rebuild → `E_NOT_FOUND`, exit 1.

## Acceptance
`cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`
green (605 prior tests unchanged); no `unsafe`; no literal secret-shaped strings in tests;
`## ACK` / `## RESULT` (schema fields + boosts, meta keys, swap method, host node list + caps,
search seam signature, `chunker_version` value in M2); commit + push `main`.

Executor: the **development** session (sequential, `main`); persona per `AGENTS.md`.
Env: host macOS arm64, cargo 1.101; repo `main` at `d8e416b` (T121) — 605 tests green;
`codex-index` has card/dict/fuzzy/query/node/config_source/fn_source/simple; CI runs ubuntu +
macOS + docs.

## ACK

Accepted and implemented on branch `main` (development session, sequential). Persona: Principal
Rust Architect (tantivy schema, blue-green build, typed errors, no `unsafe`/`unwrap`/`expect` in
library code) + Principal Database Architect (index layout, `meta.json`, schema-version guard) +
Principal AI Developer (lexical seam and CLI surfaces).

## RESULT

Added `crates/codex-index/src/{schema.rs,layout.rs,build.rs,lexical.rs}`, tests
`crates/codex-index/tests/index.rs`; CLI `crates/codex-cli/src/index_cmd.rs`, `cli.rs`/`main.rs`
wiring and `crates/codex-cli/tests/index_cli.rs`. `codex-index` gained `tantivy = "0.27"`
(lock resolves 0.27.0); `codex-cli` gained the path dependency on `codex-index` (needed to wire
the verbs; `Cargo.toml`/`Cargo.lock` changed for that). No `unsafe`; no `unwrap`/`expect` in
library code; no literal secret-shaped strings in tests (runtime-assembled planted secret).

### Schema (`schema.rs`)

Tantivy 0.27 schema, `SCHEMA_VERSION = 1`, `CHUNKER_VERSION = 1`:
- **Indexed text fields:** `path`, `path_segments` (split on `.`, `/` and brackets, joined by
  spaces so tantivy tokenises per segment), `key` (also stored), `value_text` (**not stored**;
  never added for a secret node), `desc` (also stored), `source_comment` (empty in M2),
  `package_desc` (empty in M2). All use tantivy's default lowercase tokenizer.
- **Fast fields:** `tier` (u64, also stored), `kind` (string, also stored), `domain` (string,
  also stored), `epoch` (u64, also stored; M2 value **0** on every document — no epoch
  orchestration yet), `hash` (fast string, full 64-hex, raw tokenizer, **not scrubbed as text**
  because T119 treats a 64-hex run in text as a secret shape).
- **Stored fields to assemble a card:** `cell_path`, `tier`, `kind`, `value_preview`,
  `value_type`, `source`, `hash_short` (**the 16-hex card hash**; see naming decision),
  `desc`, `desc_origin`, `ops` (JSON array string, parsed back into `Vec<String>`), `secret`
  (bool), `epoch`, `domain`, `key`.
- **Hash naming decision:** one tantivy field cannot be both fast-full-64 and stored-short-16.
  The fast field is named `hash` (full 64-hex, as required for dedupe/content addressing); the
  stored card projection is `hash_short` (first 16 hex via `card_hash_prefix`). The card's
  `hash` is the 16-hex value. `schema_matches`/`fields_of` verify the indexed field names and
  text options on open.
- **Boosts** (QueryParser `set_field_boost`, weighted boolean query): `key` **4.0** >
  `path_segments` **3.0** > `path` **2.0** > `value_text` **1.0** > `desc` **0.5**;
  `source_comment` 0.25 and `package_desc` 0.25 (empty in M2).
- Helper mapping: `domain` = first cell-path segment; `key` = last dot-separated segment
  (quotes/bracket suffix stripped, final path component for a quoted fs path); `path_segments`
  = split on `.`/`/`/`[`/`]`.

### Layout and meta (`layout.rs`)

`IndexLayout`: cache root resolution `CODEX_CACHE_DIR` → `$XDG_CACHE_HOME/codex` →
`~/.cache/codex`, index subdir `index/`. Constructors `at_cache_root` / `new` / `at_index_root` /
`from_env` (`Option`) / `require_from_env` (`Result`); paths `cache_root`, `index_root`/`root`,
`meta_path`, `tantivy_dir`, `dict_path`, `build_dir(pid) = <cache>/index.build-<pid>`,
`old_dir(pid) = <cache>/index.old-<pid>`.
- **`meta.json` exact keys/order:** `schema_version` (u32, 1), `chunker_version` (u32, **1**),
  `embed_model` (`null` in M2; `Option<EmbedModel>`), `built_at` (UTC RFC 3339
  `YYYY-MM-DDTHH:MM:SSZ`, computed without a new dependency), `counts { nodes, secret_nodes,
  domains, dict_len }`, `tantivy_version` (`"0.27.0"`, parsed from tantivy's version string).
- `read_meta` — missing `index/meta.json` → `E_NOT_FOUND` (`CodexError::Coded` with message and
  `hint: run `codex index rebuild``); malformed JSON → `E_VALIDATION`.
- `check_schema(&meta)` — mismatch → `E_INDEX_VERSION` with **both** versions in the message and
  the rebuild hint; `load_meta_checked()` = read + check. `not_found()` is the shared missing-index
  error.
- New cache/build/index/tantivy dirs are created **0700**; an existing writable dir is tightened
  to 0700, while a read-only cache root is left read-only so a build fails rather than silently
  relaxing it. `meta.json` is written atomically as a sibling temp file **0600** + fsync + rename;
  `paths.dict` uses `PathDictionary::write` (temp 0600 + rename).

### Build (`build.rs`)

**Signature:** `pub fn build_index<N: AsRef<[IndexNode]>>(layout: &IndexLayout, nodes: N) ->
Result<IndexStats, CodexError>`; `IndexStats` is an alias of `IndexCounts` (the same 4-key
shape as `meta.counts`). **Memory/streaming decision:** the input is a slice (not streamed);
each document is written one at a time with a 50 MB tantivy writer arena (`WRITER_MEMORY_BUDGET`),
adequate for a few thousand nodes.
1. Ensure cache root; remove stale `<cache>/index.build-<pid>`; create build dir 0700.
2. Create `build/tantivy/` + schema; open writer; add one document per node. **P8 re-assert:**
   every text field (`cell_path`, `path_segments`, derived `key`/`domain`, `kind`, `desc`,
   `value_preview`, `value_type`, `source`, `desc_origin`, each op in `ops`) is passed through
   `SecretScrubber` again; a `secret` node contributes **no** `value_text` field at all; `hash`
   is the only non-text fast field left unscrubbed. Commit and wait for merge threads.
3. Write `paths.dict` from `PathDictionary::from_paths(nodes' cell_paths)` (sorted, deduped,
   trailing newline).
4. Fill `counts` (`nodes`, `secret_nodes`, `domains` = distinct domains, `dict_len`), write
   `meta.json` (0600 atomic).
5. **Blue-green swap:** remove stale `index.old-<pid>`; if `index/` exists rename `index/` →
   `index.old-<pid>`; rename `index.build-<pid>` → `index/`; remove `index.old-<pid>` best
   effort. If the second rename fails, rename the old tree back and return the error; any
   failure before the swap removes the partial build dir and leaves the previous index intact.

### Search seam (`lexical.rs`)

**Signature:** `pub fn lexical_search(layout: &IndexLayout, query: &str, limit: usize) ->
Result<Vec<Card>, CodexError>`.
- Checks `load_meta_checked()` first: absent index → `E_NOT_FOUND` + rebuild hint; schema
  mismatch (meta or opened tantivy schema) → `E_INDEX_VERSION` naming both versions.
- Empty/whitespace query or `limit == 0` returns empty (after index checks).
- `QueryParser` over all seven indexed fields with the recorded boosts; a grammar-rejected query
  (e.g. `--cask`) is retried as a quoted phrase; if still unparsable → `E_PARSE`.
- `TopDocs::with_limit(limit).order_by_score()`; cards assembled from stored fields, `rank`
  1-based by tantivy score, `match = lexical`, `hash` = stored 16-hex, `ops` parsed from its JSON
  array, `tier`/`epoch` from stored numeric fields, `hint = ""`, `stale = false`, `more = None`.
  No fuzzy/grouping (T123).

### CLI (`codex index rebuild|status`)

`cli.rs` adds `Command::Index`/`IndexCommand::{Rebuild,Status}` (`--json` on both); `main.rs`
dispatches to `index_cmd`.
- **Host collection in M2** (`collect_host_nodes`, all best-effort; absent sources skipped, never
  errors; skipped config/fn diagnostics print `warning: skipped <path>: <message>` on stderr):
  - fish config: `$XDG_CONFIG_HOME/fish` else `~/.config/fish`, `config.fish` +
    sorted `conf.d/*.fish`, at most **64** files;
  - `fn.user.*`: `config_home_from_env()` (`CODEX_CONFIG_HOME` → `$XDG_CONFIG_HOME/codex` →
    `~/.config/codex`) through `FnSource`, at most **1024** fn nodes;
  - process env through `EnvSource::from_map`, sorted by key, at most **512** vars
    (non-UTF-8 entries skipped);
  - binaries from `PATH`: at most **32** PATH directories scanned, executable regular files only,
    sorted unique names, at most **512**; no `FsRootSource`/fs nodes in the CLI host set;
  - all nodes sorted by `cell_path` and capped at **4096** total.
- **`codex index rebuild [--json]`:** builds; text prints
  `indexed N nodes (S secret) → <cache>/index` then `domains: bin=… config=… env=… fn=…`;
  `--json` prints the four-key `IndexStats` object (`nodes`, `secret_nodes`, `domains`,
  `dict_len`). Exit 0; errors follow `CODE: message` + exit 1.
- **`codex index status [--json]`:** missing index → `E_NOT_FOUND` plus
  `hint: run `codex index rebuild`` (exit 1). `--json` prints `meta.json` exactly; text prints
  `built_at`, `schema_version`, `chunker_version`, `tantivy_version`, `embed_model`, `nodes`,
  `secret_nodes`, `domains`, `dict_len`.

### Tests / gates

12 new tests: schema 2, layout 2, `tests/index.rs` 5 (build/meta/dict/counts; lexical cards for
value/key/fish/8080; planted secret absent from search and every stored field; absent/schema
mismatch `E_NOT_FOUND`/`E_INDEX_VERSION`; read-only failed build leaves the old index intact and
a second build replaces it), `codex-cli/tests/index_cli.rs` 3 (status before rebuild; rebuild
`--json` → status `--json` round-trip; text surfaces). `cargo test --workspace` **617 passed, 0
failed** (605 prior unchanged + 12 new); `cargo fmt --all -- --check` clean; `cargo clippy
--workspace --all-targets -- -D warnings` clean; `python3 tools/docs/check.py` only the known
`Q01` baseline. Committed on `main`; push blocked by the unattended remote-write guard and
reported to the user.
