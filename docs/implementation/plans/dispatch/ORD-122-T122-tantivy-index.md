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
