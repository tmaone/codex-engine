# ORD-121 — T121: the node source — index nodes from the graph, config files (fish/TOML/JSON via `codex-formats`), `fn.user.*`, with hashes, descs, ops

status: queued for the development session · milestone: M2 · refs: M2-DoR D6; spec §25.1 (card
fields), §25.2 (chunk text, `@secret` excluded, >64 KB not embedded), §19.5 (redaction), §7.3
(adapters, `Caps`), §8.13 (`fn.user.*`); ORD-119 (`codex-redact`), ORD-120 (`codex-index` part 1)

## Goal
The enumerator the index is built from: `codex-index` library code (no CLI yet) that produces
`IndexNode` records — `cell_path`, `tier`, `kind`, `value_preview` (masked when secret),
`value_type`, `source` (file:line:col or origin), `hash` (blake3 of the canonical value bytes),
`desc` (generated), `ops`, `secret`, plus a capped `value_text` for lexical indexing — from
(a) config files parsed with the `codex-formats` adapters (fish, TOML, JSON), (b) the `fn.user.*`
registry (`codex-lang`'s `fn_store`), and (c) the graph's simple domains (`env`, `bin`, an `fs`
root) through a small source trait. No tantivy yet (T122).

## Scope (allowed paths)
`crates/codex-index/**`, `crates/codex-cli/**` only if the graph/env plumbing needs a tiny
pub(crate) exposure (prefer none), this order file, one line in `plans/NEXT-STEPS.md`.
Dependencies: `codex-formats`, `codex-proto`, `codex-redact`, `codex-lang` (for `fn_store`; check
the dependency direction — if `codex-index → codex-lang` is undesirable, put the `fn.user.*`
source behind a trait and implement it in the CLI later; decide and say so), `blake3` (workspace).

## What to build

- **`node.rs`** — `pub struct IndexNode { cell_path: String, tier: u8, kind: String,
  value_preview: String, value_type: String, source: String, hash: String, desc: String,
  desc_origin: String, ops: Vec<String>, secret: bool, value_text: String }` and the trait
  `NodeSource { fn nodes(&self) -> Vec<IndexNode> }`. `value_preview` capped (e.g. 120 chars),
  `value_text` capped (e.g. 4 KB — record the numbers; the 64 KB rule is for embedding in M3),
  `value_text` is `""` for secret nodes and for binary/big values. `hash` = blake3 of the
  canonical value bytes (hex, short or full — match the 16-hex form the card example shows: record
  what the card's `hash` is; the `hash` fast field can carry the full 64-hex and the card show 16).
  `secret` nodes: `value_preview = "••••••"` (from `codex-redact`), `value_text = ""`.
- **`config_source.rs`** — `ConfigFileSource::new(files: Vec<PathBuf>) -> Self` (and a
  `from_roots(roots)` convenience bounded walk is optional; tests pass explicit files): for each
  file, sniff/choose the adapter through `codex-formats` (fish/TOML/JSON), parse, walk the parsed
  value tree to leaf cells: `config."<abs-or-tilde-path>".<dotted path>` (the cells the adapters
  expose; fish uses the adapter's global-scope value view: `config."…/config.fish".PATH`,
  `.functions.greet`, etc.), `tier` by ownership (record the mapping: `/etc` → system tier,
  `~/.config` → user tier, project — else user), `kind` from the adapter (`"key"`, `"block"`, …),
  `value_type` (`List<Path>`, `Int`, `Str`, … — the adapter's value type or inferred), `source =
  "<path>:<line>:<col>"` of the anchor, `ops` from the adapter `Caps` (`set`, `append`/`remove`
  for lists, `rollback`), `desc_origin = "generated"`, `desc` a short generated phrase (e.g.
  `"PATH assignment; 3 entries"`), and **every value passed through `SecretScrubber`**: a cell
  whose key matches `is_secret_key` or whose value matches `looks_like_secret_value` (or whose
  path is in `is_secret_path`) is a `secret` node (masked preview, no text), otherwise the text is
  the scrubbed value (a secret inside a larger value is replaced in place and the node stays
  indexable). A file that fails to parse is skipped with a diagnostic collected in the result (not
  a crash); an unknown extension is skipped.
- **`fn_source.rs`** — the `fn.user.*` registry as nodes: `cell_path = "fn.user.<path>"`, `kind =
  "routine"`, `desc` = `@desc`, `source` = `@source`, `value_preview` = the signature
  (`fn files.markdowns(dir: ExistingPath = ...)`), `value_type = "Fn"`, `ops = ["call"]` (record
  the exact hint/ops), `tier` per fn_store. This needs `fn_store`'s registry loader (path given).
- **`simple.rs`** — `EnvSource::from_map(&[(String, String)])` → `env.<KEY>` nodes (`tier = 2`,
  `kind = "env"`, `value_type = "Str"` or `List<...>` for `PATH`-like; `ops = ["set"]`, secret by
  `is_secret_key`); `BinSource` from a list of binary names → `bin.<name>` nodes (`tier = 0`,
  `kind = "binary"`, `value_preview` = version if known else empty, `ops = []`); an `FsRootSource`
  bounded to a root directory: `fs."<path>"` entries for the immediate children (name, kind dir/file,
  size) — keep it shallow (depth 1) and small, it is a demo source in M2 (record it).
- **Tests** (`crates/codex-index/tests/nodes.rs`): fish fixture from `tests/fixtures/write/` (with
  comments and a `fish_add_path` line), a TOML fixture with nested keys, a JSON fixture; assert
  the expected `cell_path` set, tiers, kinds, `source` line:col values, hashes stable and
  distinct, `desc` non-empty, `ops` sensible; a planted secret key (`OPENAI_API_KEY` with a
  `sk-…`-shaped value assembled at runtime — **no literal secret-shaped strings**, see ORD-119
  note) → `secret = true`, preview `••••••`, `value_text` empty; a value containing an embedded
  secret is scrubbed in `value_text`; the `fn.user.*` source over a temp registry dir; env/bin/fs
  simple sources; a corrupt file skipped with a diagnostic.

## Acceptance
`cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`
green (590 prior tests unchanged); no `unsafe`; `## ACK` / `## RESULT` (decisions: caps, hash form,
tier mapping, value types, fn-source dependency choice, FsRootSource scope, desc templates);
commit + push `main`.

Executor: the **development** session (sequential, `main`); persona per `AGENTS.md`.
Env: host macOS arm64, cargo 1.101; repo `main` at `9d11739` (T120 + SR-14 fold) — 590 tests
green; `codex-index` has `card.rs`/`dict.rs`/`fuzzy.rs`/`query.rs`; `codex-formats` has the
fish/TOML/JSON adapters; `codex-lang` has `fn_store`; CI runs ubuntu + macOS + docs.

## ACK
