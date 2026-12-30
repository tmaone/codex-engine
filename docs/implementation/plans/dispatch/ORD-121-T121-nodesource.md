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

Accepted and implemented on branch `main` (development session, sequential). Persona: Principal
Rust Architect (node record, adapter walk, atomic/deterministic output, no `unsafe`, no
`unwrap`/`expect` in library code) + Principal AI Architect (secret classification, lexical text
caps, generated descriptions and ops).

## RESULT

Added the T121 node sources to `crates/codex-index`: `node.rs`, `value_util.rs` (shared value
helpers), `config_source.rs`, `fn_source.rs`, `simple.rs`, tests `tests/nodes.rs` (13 tests) and
two node unit tests; `Cargo.toml` gained `codex-formats`, `codex-lang`, `codex-redact`, `blake3`
(`Cargo.lock` updated). No `codex-cli` change; no `unsafe`; no `unwrap`/`expect` in library code;
no literal secret-shaped strings in tests (the planted secret is assembled at runtime).

### Node record (`node.rs`)

`IndexNode` has exactly the ordered fields: `cell_path`, `tier`, `kind`, `value_preview`,
`value_type`, `source`, `hash`, `desc`, `desc_origin`, `ops`, `secret`, `value_text` (derives
`Debug, Clone, PartialEq, Eq, Serialize, Deserialize`). `NodeSource { fn nodes(&self) -> Vec<IndexNode> }`
is implemented by `ConfigFileSource`, `FnSource`, `EnvSource`, `BinSource`, `FsRootSource`.

**Caps and hash decisions:**
- `VALUE_PREVIEW_MAX_CHARS = 120` Unicode scalar values; longer text is 119 chars + `…`.
- `VALUE_TEXT_MAX_BYTES = 4096` bytes, truncated on a UTF-8 boundary, no marker.
- `VALUE_TEXT_BIG_THRESHOLD = 65_536` bytes (64 KiB): a value whose canonical bytes exceed it has
  `value_text = ""` (the M3 embedding threshold applied early; binary values likewise get `""`).
- `secret` nodes: `value_preview = "••••••"` (`codex_redact::MASK`), `value_text = ""`.
- **`hash` = full 64-char lowercase hex blake3** of the canonical value bytes: compact canonical
  JSON of `DataValue::to_json()` with every object's keys sorted (formatting/indentation of the
  source file never matters; the same TOML/JSON value hashes equal). The §25.1 card shows the
  first 16 hex via `card_hash_prefix`; the index record carries the full fast-field value.
- `hint` is not an `IndexNode` field (not in the order's record); T123's card builder owns it.

### Config file source (`config_source.rs`)

`ConfigFileSource::new(Vec<PathBuf>)` parses eagerly; `from_roots` (bounded walk: depth ≤ 8,
≤ 4096 files, sorted, only `.fish`/`.toml`/`.json`) is also available. The format is chosen by
extension + `codex-formats` `Adapter::sniff` with the extension hint; an unknown extension is
skipped silently. A read/parse error is collected as `SourceDiagnostic { file, message }`
(`diagnostics()`) and the file is skipped — never a crash.

Cells: `config."<file path as supplied>".<dotted key>` (no canonicalisation or tilde rewriting).
Leaf cells only: maps/tables are recursed; arrays/lists are leaf values (one cell for the list).
Fish uses the adapter's global-scope value view with statement/block anchors:
- variable assignment → `.NAME` (kind `block`);
- function block → `.functions.<name>` (kind `block`, `value_type = "Str"`);
- abbreviation → `.abbreviations.<name>` (kind `block`, `value_type = "Str"`).
TOML/JSON leaf keys → kind `key` (nested dotted keys nested; `[daemon.dotted] dotted.key` is
`daemon.dotted.dotted.key`).

`source = "<file>:<line>:<col>"` anchored at the member/statement start (fish CST offsets are
text-relative; JSON/TOML include the BOM base and are adjusted). `ops`: all three adapters are
writable (no `Caps` accessor is exposed, so derived from the §7.3 capability table): `set`, then
`append`/`remove` for lists only, then `rollback`; for fish function/abbr strings `set`/`rollback`.

**Value types** are inferred recursively from the parsed value (`infer_value_type`): `Null`,
`Bool`, `Int`, `Float`, `Str`, `Bytes`, `Path`, `Map`, `Table`, `Ref`, `Error`, `Size`,
`Duration`, `Percent`, `Date`, `Regex`, `Range`; a `List` is `List<Path>` when all items are
strings/paths and the key is path-like (`path`, `paths`, or ends with `path`/`_path`/`_paths`,
case-insensitive), otherwise `List<T>` when all items share `T`, else `List<Any>` (empty path-like
→ `List<Path>`, otherwise `List<Any>`); nested lists recompute (e.g. `List<List<Int>>`). Fish
variables are adapter lists (`EDITOR` → `List<Str>`, `PATH` → `List<Path>`); function/abbr are
`Str`.

**Tier mapping** (`ownership_tier`): **0 system** = under `/etc`; **1 project** = a path inside a
git worktree (an existing `.git` ancestor; relative paths resolved against cwd first);
**2 user/other** = home/`~`, temporary and other paths. Config and `FsRootSource` use this
mapping; env is 2; `bin` is 0; `fn.user.*` is 2 (the registry has no tier field; §8.13 resolves at
tier 2/3).

**Descriptions** (`desc_origin = "generated"` unless noted):
- config TOML/JSON `config key <dotted>; <value_type>` (+ `; N items` for lists);
- fish variable `<NAME> assignment; N entries` (singular `entry`), function `function <name>`,
  abbreviation `abbreviation <name>`;
- env `environment variable <KEY>` (+ `; N paths`/`; N entries`), bin `binary <name>` (+
  `; version <v>` when known), fs `directory entry <name>; file; N bytes` / `; directory`;
- fn `@desc` (`desc_origin = "authored"` when non-empty, else `generated`).

**Secret rule (P8):** `is_secret_path(file)` denies the whole file (all cells secret); any cell
path segment matching `is_secret_key` makes the cell secret; a value that after scrubbing is
exactly `<REDACTED:secret>` (ignoring outer whitespace) is a secret value; otherwise the scrubbed
text is used in place (an embedded secret is replaced with `<REDACTED:secret>` and the node stays
indexable). This exact-after-scrub whole-value check is needed because T119's
`looks_like_secret_value` is unanchored; recorded. The hash is computed over the actual canonical
value bytes (a content address, never text); `preview`/`text` never contain a planted secret.
Note: the existing TOML fixture's `dotted.key = "kept"` is a secret node because T119 treats the
token `KEY` as a secret key name (`is_secret_key`), verified by test.

**Fixture results:** fish `config.fish` → 7 cells (`EDITOR`, `LANG`, `GREETING`, `PATH`, `LESS`,
`functions.codex-refresh`, `abbreviations.g`; PATH `[/usr/local/bin, /usr/bin, /bin]`, `11:1`);
TOML `config.toml` → 15 leaf cells through `daemon.dotted.dotted.key`; JSON `pretty.json` → 10
leaf cells; TOML/JSON `daemon.port = 8080` hashes equal. Tests cover planted key/whole/embedded
secrets, `.docker/config.json` denylist file, corrupt file diagnostic, unknown extension skip,
caps/big values, tier mapping and `from_roots`.

### `fn.user.*` source (`fn_source.rs`)

**Dependency decision:** direct `codex-index → codex-lang` for `FnRegistry::load`; no dependency
cycle (`codex-lang` does not depend on `codex-index`) and no CLI trait plumbing needed for M2.
`FnSource::new(config_home)` / `load` / `from_registry`; registry diagnostics mapped to
`SourceDiagnostic`. Node: `cell_path = fn.user.<path>`, `tier = 2`, `kind = "routine"`,
`value_preview = fn <name>(<param: Ty = ...>, …)` (defaults shown as ` = ...`; none → `fn name()`),
`value_type = "Fn"`, `source = @source`, `desc = @desc`, `ops = ["call"]`, `secret = false`,
`value_text` = the registry embedding (`name — desc (params: …)`), scrubbed and capped,
`hash = blake3` of canonical `DataValue::Str(signature)` bytes. **Exact hint/ops:** ops is
`["call"]`; `IndexNode` has no `hint` field, so T123 should derive the card hint from the routine
name/signature (e.g. `files.markdowns(…)`) — recorded.

### Simple sources (`simple.rs`)

- `EnvSource::from_map(&[(String, String)])` (plus `from_current_env`): `env.<KEY>`, tier 2,
  kind `env`, `ops = ["set"]`, `source = "env"`; path-like keys split on `:` (empty parts
  dropped) → `List<Path>`, other keys `Str`; secret by `is_secret_key` or whole secret shape;
  embedded secrets scrubbed; hash over canonical `DataValue` (Str or List).
- `BinSource::new` / `from_names` (and `with_versions` / `from_versions`):
  `bin.<name>`, tier 0, kind `binary`, `value_type = "Path"`, `value_preview` = version if known
  else empty, `ops = []`, `source = "bin"`, `value_text` = name, hash over the name.
- `FsRootSource::new(root)` / `from_root`: **demo scope — depth 1 only**, immediate children
  sorted, capped at `FS_ROOT_MAX_ENTRIES = 200`; `fs."<full child path>"`; kind `file`/`directory`,
  `value_type = File`/`Directory`, preview `"<name>; file; N B"` / `"<name>; directory"`,
  `ops = []`, `source = "fs"`, tier by ownership, denylisted child names (e.g. `.netrc`) masked,
  hash over `kind:size`; unreadable root → empty nodes.

### Gates

`cargo fmt --all -- --check` clean; `cargo clippy --workspace --all-targets -- -D warnings`
clean; `cargo test --workspace` **605 passed, 0 failed** (590 prior unchanged + 15 new: 2 node
unit + 13 node-source tests); `python3 tools/docs/check.py` only the known `Q01` baseline.
Committed on `main`; push blocked by the unattended remote-write guard and reported to the user.
