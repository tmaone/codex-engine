# M2 — Discovery (lexical + fuzzy): Definition of Ready

**Milestone:** M2 (Annex D) · **Weeks:** 3 · **Closes:** R20 (descriptions indexed as text), R25 (two of three tiers — fuzzy + lexical; semantic M3),
R27 (cards), P8 redaction for the index · **Depends on:** M1.5 sign-off `5e2ef29`; spec §25.1–25.4,
§25.8, §19.5, §29.1–29.2, §J.2, Annex I (`recall` rows) · **Order chain:** ORD-119 … ORD-125
(T119–T125) + D-fold.

## 1. Outcome

Two of the three retrieval tiers are real and measurable: **fuzzy** (nucleo over a sorted path
dictionary) and **lexical** (tantivy BM25F over path/key/value/desc), both returning the §25.1
**card** through one `codex recall` CLI; every chunk passes the shared **`codex-redact`
SecretScrubber** before indexing (planted secrets absent — P8); the **250-query evaluation set**
(100 fuzzy, 80 lexical, 70 semantic — the semantic subset waits for M3) is versioned under
`eval/recall/` and the two enabled routes clear their pre-stated gates; Annex I latency targets
met; `tests/M2-EXIT.md` maps the exit criteria. Semantic tier, vectors, RRF and rerank are M3.

## 2. Decisions fixed before the build

- **D1 crates** — `codex-redact` (the single secret scrubber, §19.5, §29.1) and `codex-index`
  (cards, path dictionary, tantivy schema/index, the query router for fuzzy+lexical). No new
  binaries: `codex index rebuild|status` and `codex recall` are subcommands of the one `codex`
  binary (§29.1).
- **D2 redaction contract** — `SecretScrubber` API (`scrub(&str) -> (String, bool)` or equivalent,
  a `contains_secret` check, `is_secret_path(&Path) -> Option<&'static str>`); classification by
  key name (`*_KEY`, `*_TOKEN`, `*_SECRET`, `PASSWORD`, `PRIVATE_KEY`, `AUTH`) and by value shape
  (PEM blocks, `sk-…`, `ghp_…`, `AKIA…`, long base64/hex runs); denylist paths (`.netrc`,
  `.pgpass`, `*.pem`, `*.key`, `id_*`, `.aws/credentials`, `.docker/config.json`, `kubeconfig`,
  `*.kdbx`); matches → `<REDACTED:secret>`, the chunk is marked non-embeddable (M3 reads that
  flag); a masked preview is `••••••` (card `value_preview` for `@secret` cells); a secret's
  embedding is never produced.
- **D3 card** — the §25.1 `Card` struct in `codex-index` (serde JSON): `rank`, `match` ∈
  `fuzzy|lexical|semantic|hybrid`, `cell_path`, `tier`, `kind`, `value_preview`, `value_type`,
  `source`, `hash`, `desc`, `desc_origin`, `ops`, `hint`, `stale`, `epoch`, plus `more` when a
  file is collapsed (>3 hits → one card with `more: n`); `hint` is a string, never executed.
- **D4 path dictionary** — `paths.dict` (newline-delimited cell paths, sorted) rebuilt
  incrementally from the node source; nucleo (`nucleo-matcher` crate) over the dictionary;
  query-shape detection per §25.3 (contains `.`, `/`, `[` → fuzzy first).
- **D5 tantivy schema** — `tantivy` 0.27: `path` tokenised plus a `path_segments` field, `key`,
  `value_text`, `desc`, `source_comment`, `package_desc`; fast fields `tier`, `kind`, `domain`,
  `epoch`, `hash`; boosts key-name > path-segment > value > desc; BM25F; every chunk scrubbed
  before tokenisation.
- **D6 node enumeration (M2 scope)** — a `NodeSource` in `codex-index` that yields `IndexNode
  { cell_path, tier, kind, value_preview, value_type, source, hash, desc, ops, secret }`:
  (a) the graph's M0 resolvers (`env`, `bin`; `fs` only as configured roots, not the whole
  disk); (b) config files parsed through `codex-formats` adapters (fish, TOML, JSON) — the
  §J.2 fixture corpus plus the host's `~/.config/fish/config.fish` and other host config files
  found by a bounded walk; (c) `fn.user.*` registry nodes (T113) as `tier`/`kind` per §8.13;
  `desc` generated from the cell shape; `hash` = blake3 of the canonical value bytes; `ops`
  from the adapter caps. Unknown domains are absent (not errors).
- **D7 index layout** — `~/.cache/codex/index/` (respecting `XDG_CACHE_HOME` when set, and a
  `CODEX_CACHE_DIR` override for tests): `meta.json` (`schema_version`, `chunker_version`,
  `embed_model: null` in M2, `built_at`), `tantivy/`, `paths.dict`. A rebuild builds into a
  temp sibling directory and swaps atomically (blue-green); `codex index rebuild` reports
  counts; `codex index status` prints meta + counts; schema mismatch → `E_INDEX_VERSION`.
- **D8 evaluation** — repo-root `eval/recall/`: `queries.jsonl` (250 entries: 100 fuzzy, 80
  lexical, 70 semantic, each with expected cell path(s), built from the §J.2 corpus), a runner
  (`eval/recall/run.py` or a Rust example — must be reproducible on any machine), metrics
  recall@5, recall@10, MRR, median latency per route; **pre-stated gates** (before measuring):
  fuzzy subset — recall@10 ≥ 0.95, recall@5 ≥ 0.85, MRR ≥ 0.65; lexical subset — recall@10
  ≥ 0.90, recall@5 ≥ 0.80, MRR ≥ 0.60; Annex I latency — fuzzy p50 ≤ 5 ms / p95 ≤ 15 ms at
  300k paths (the fixture corpus is smaller; the 300k-path figure is reported by a synthetic
  dictionary bench), lexical p50 ≤ 15 ms / p95 ≤ 40 ms; the semantic subset is recorded as
  "route not enabled (M3)". The numbers are written into `benches/M2.md` with the index version.

## 3. Tasks (kanban `codex-engine`, ORD-119 … ORD-125)

| task | order | scope | weeks |
|---|---|---|---|
| T119 | ORD-119 | `codex-redact` crate: SecretScrubber, classification, denylist, masking, planted-secret tests (P8 core) | 0.5 |
| T120 | ORD-120 | `codex-index` crate: `Card`, `paths.dict`, nucleo fuzzy matcher, query-shape detection | 0.5 |
| T121 | ORD-121 | `NodeSource`: env/bin/fs roots, config files via `codex-formats` (fixture corpus + host), `fn.user.*`; hashes, descs, ops | 0.5 |
| T122 | ORD-122 | tantivy schema + index build/update + blue-green layout + `codex index rebuild|status` | 0.5 |
| T123 | ORD-123 | recall engine: fuzzy + lexical routes, dedupe/group (`more`), card assembly, `codex recall` CLI (`--json`, `--limit`, `--route`) | 0.5 |
| T124 | ORD-124 | 250-query set + `eval/recall/` runner; gates; planted secrets absent (P8); latency; `benches/M2.md` | 0.5 |
| T125 | ORD-125 | `tests/M2-EXIT.md`, exit checklist, docs, D-fold hand-off | 0.25 |

## 4. Out of scope (M2)

Semantic tier, embeddings, vector store, RRF fusion, reranker (`codex-models`, M3);
`codex-mcp`/grants/daemon (M4); the TUI find modal (§21.9); `pkg` catalogues and
`package_desc` population (M5 — the field exists, stays empty); the seed (`seed.tidx.zst`, M6);
`@layers`/`comp.*` (M2.5); `codex get fn.user.<name>` recall index integration beyond the
registry nodes above.

## 5. Exit criteria (binary)

1. `codex recall` returns §25.1 cards on the fixture corpus for both routes; fuzzy fires first on
   path-like queries; dedupe/group with `more` works.
2. 250-query set: fuzzy clears its gate, lexical clears its gate (numbers in `benches/M2.md`,
   eval under `eval/recall/`); the semantic subset is marked not-enabled (M3).
3. Planted secrets (value shapes + denylist files) are absent from the index, the dictionary and
   every card (`tests/` P8 test + an index-dump check); masked previews only.
4. Annex I latency rows met or the miss recorded with numbers (`benches/M2.md`).
5. `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
   `cargo test --workspace` green; docs check clean; `tests/M2-EXIT.md` maps 1–4.

## 6. Risks

- **R1 fixture corpus coverage** — the 250-query set must be built from §J.2 files; if a query's
  expected path does not exist in the corpus, the query is rewritten, not the expectation.
- **R2 tantivy 0.27 API** — pin it; the schema is versioned (`schema_version`) so a rebuild is
  detectable.
- **R3 latency at 300k paths** — the dictionary scan is O(paths); bench it with a synthetic
  300k-path dictionary rather than guessing from the fixture corpus.
- **R4 redaction false negatives** — the P8 test must include the shapes named in §19.5 and the
  denylist; a miss is a blocker, not a warning.
