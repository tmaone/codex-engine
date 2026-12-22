# Part IV — Implementation and algorithms

*Chapters 24–29: the write gate · discovery and recall · semantics, fusion and the models · chains · scheduling · implementation notes*

**What this part answers.** how each mechanism actually works, in the order a build needs it: the write path's steps and commit sequence, the recall pipeline, the semantic and model layer, chain synthesis and slot resolution, the scheduler and arbitration, and the implementation facts (crates, state layout, IPC, durability).

**Boundary.** Algorithm and implementation only; the reasons for the design are Part II, the ideas Part I.

**Commentary.** Chapters 26 and 27 are the deepest of the edition (they carry the round-12 and round-13 research); 27.14, 28.5 and 26.10 are the places where the design is still a proposal.

---


## 24. Subsystem: write path

> **In brief** — *Concept:* the write path: the operations, the gate, anchored plans, validation, the exact commit sequence, history and rollback, coalescing, and refusals · *Basis:* C12 on anchors; the fsync probes (fsync vs F_FULLFSYNC) · *Stance:* no byte reaches disk unvalidated; a snapshot precedes every commit; the ack means durable · *Implementation:* write to temp, fsync, rename, then record the snapshot and the intent (D20) · *Edges:* managed files (nix store, Homebrew kegs, cfprefsd, apt units) are refused with a reason

This is the only subsystem that can destroy user data, and the only one the source called
"complexity" (T3). It is specified as an ordered gate: each step either produces the next artifact
or refuses with a reason.

### 24.1 Operations

| Op | Meaning | Example | Refusals specific to it |
|---|---|---|---|
| `set path = value` | replace the value at the cell | `set shell.fish.config.paths = [...]` | value fails the node's declared type |
| `set path += value` | append to a list value (or add a key to a map) | `set shell.fish.config.paths += "/opt/homebrew/bin"` | value not a list/map; key already present (map: use `=`); duplicate element (warning, no write) |
| `set path -= value` | remove from a list / delete a key | `set shell.fish.config.paths -= "/usr/local/bin"` | element absent (warning, no write) |
| `rollback path` | re-apply the previous value (`-n` steps) | `rollback shell.fish.config.paths` | no history; file changed since (conflict) |

Not in v1: creating a new file (`fs.x = …` → `E_NOT_WRITABLE` with hint: `codex new`), renaming,
chmod/chown (hint: `bin.chmod` through `exec`), writing to binary plists, deleting files.

### 24.2 The gate

```
1 resolve      cell path → node, source file, adapter, anchor            or E_NOT_FOUND
2 recognize    op supported by the adapter for this node kind            or E_UNSUPPORTED_FORMAT
3 authorize    grant covers root + op + value size (+ confirm if asked)   or E_GRANT_DENIED
4 plan         adapter.plan → Patch{anchor, base_hash, replacement, warnings}  or E_ANCHOR_GONE
5 validate     adapter.validate(old, new, patch) — see 11.4             or E_VALIDATION
6 overlay      value visible to reads immediately; state = Dirty          (ack returns here)
7 commit       §24.5, serialised per file, coalesced
8 publish      snapshot, history, epoch++, index delta, audit line
```

Steps 1–5 are synchronous and must fit in the ≤ 5 ms ack (NFR3) for config files under 1 MB. A
file above the parse cap (default 4 MB, configurable) is refused with `E_TOO_LARGE`; the cap is a
performance boundary, not a correctness one.

### 24.3 Plans are anchored, not positional

A `Patch` is:

```
Patch {
  file:        PathBuf,
  base_hash:   Blake3,            // of the whole file at plan time
  anchor:      Anchor,            // structural: (kind, selector), e.g. ("variable_assignment", "PATH")
  replace:     ByteRange,         // derived at commit from a fresh parse, then verified
  replacement: String,            // the exact bytes to splice, including indentation
  warnings:    Vec<Warning>,      // multiple writers, ambiguity, deprecated form
  result_hash: Blake3,            // computed during validation
}
```

Why anchored: a queued patch must survive another patch to a different key of the same file, and
must fail cleanly (not write at a stale offset) when a third party edited above it. Offsets are a
*derived* property of (anchor, current content) — never stored across an await.

**Multiple writers.** `PATH` in fish is frequently set by `fish_add_path` lines, a `set -gx PATH`
and possibly `conf.d/` files. The planner returns all anchors it finds, picks the one that is
effective last, and emits a `multi_writer` warning naming the others. It does not silently pick
one. Where the value is genuinely ambiguous, `E_AMBIGUOUS` with candidates is the answer.

**Creating a missing key.** Defined once, per format, so that no adapter invents a house style:
JSON/TOML — insert as the last member of the enclosing object/table, copying the indentation and
separator style of its last member; fish — append a `set -gx NAME value` line after the last
top-level statement; INI/dotenv — append `key = value` at end of section/file, with the file's
existing `=` spacing; YAML — refused in v1 (§7.3).

### 24.4 Validation before any byte reaches disk

`validate(old_bytes, new_bytes, patch)` must pass all of:

| Check | Rule | Failure |
|---|---|---|
| W1 reparse | the adapter parses `new_bytes` with zero errors | `E_VALIDATION`, with the span |
| W2 semantic | `resolve(new_doc, target) == requested value` (type-strict; `"4"` ≠ `4`) | `E_VALIDATION` |
| W3 untouched region | token-level diff of everything outside `replace` is empty; reparse gives the same node shapes there | `E_VALIDATION` — this is the guard against "the writer reformatted my file" (V56) |
| W4 line endings | per-line endings preserved; mixed endings stay mixed (the reference implementation's behaviour, V54) | refuse rather than normalise |
| W5 BOM / encoding | a leading BOM is preserved; non-UTF-8 is refused, not transcoded | `E_ENCODING` |
| W6 size | result ≤ parse cap, file ≤ 4 MB | `E_TOO_LARGE` |
| W7 mode | the target is a regular file, not a device/fifo/socket, nlink ≤ 1 unless the user confirms (hardlink: writing would break the link) | `E_UNSAFE_PATH` |

### 24.5 Commit: the exact sequence

1. **Take the file lock** for this path (`flock` on the target fd; non-blocking retry for 250 ms).
2. **Re-read and hash.** If `!= base_hash` → `E_CONFLICT` (§9.4).
3. **Create the temp file in the same directory**: name `.codex.<pid>.<rand>.tmp`, mode `0600`.
4. **Copy metadata from the original to the temp** — before the rename, because the rename
   replaces the inode and everything not copied is lost. This is not optional ceremony: an
   un-copied `com.apple.quarantine` or ACL disappears silently (V36).
   - macOS: `fcopyfile(orig_fd, tmp_fd, NULL, COPYFILE_METADATA | COPYFILE_XATTR | COPYFILE_ACL)`.
   - Linux: `fchmod`, `fchown` (if permitted), then `listxattr`/`getxattr`/`setxattr` for all
     namespaces the process may write; `system.posix_acl_access` is copied as an xattr when readable.
   - Then `fchmod` again to the original mode, so a `0600` creation mode never wins.
5. **Write the new bytes**, `fsync` the temp fd.
6. **Snapshot the pre-commit bytes** to `state/snapshots/<blake3>.zst` (deduplicated by hash,
   LRU-capped) — taken here because step 8 may need to restore from it.
7. **`rename(tmp, target)`** — atomic within the directory; then `fsync` the directory (a rename is
   not durable until the directory entry is).
8. **Verify**: re-read, hash, compare to `result_hash`; on mismatch `E_VERIFY` and restore the
   snapshot through this same sequence (a second pass, not a special case).
9. **Publish**: record the history entry `{epoch, old_hash, new_hash, agent, ts, op}`;
   `epoch += 1`; add `(path, new_hash)` to `own_writes`; invalidate the node and its ancestors'
   cached facets; enqueue the index delta (re-embed just this node, ~ms, §25.6); append to the
   audit log; emit a change event.

A crash between step 7 and step 9 leaves the file correct and the history short one entry — the
next read re-hashes and the node is consistent either way. Accepted for v1 (Q9: no journal).

**Coalescing.** Writes to the same file within a 25 ms window are folded into one plan-commit
sequence where the ops compose (list append + list append), and never where they conflict (set +
set). The maximum delay from ack to commit is bounded at 250 ms (NFR3) so "async in the filesystem
sense, but sort of immediately" (T4) has a number.

### 24.6 History and rollback

- `@history` is per cell: `[{epoch, value, agent, ts}]`, ring depth 8 in memory, older entries
  read from the snapshot log on demand.
- `rollback path` computes a patch that sets the cell back to the previous value — a *re-application
  intent*, planned against current content (D20). If the previous value no longer fits the file's
  current shape, it fails with `E_CONFLICT` rather than writing.
- `rollback --file path@hash` restores whole-file bytes from a snapshot, itself through steps 4–9
  so that the restore is as safe as any other write. It is a **three-way** restore (v1.1, from
  C81): the base is the snapshot, the current file is compared with it, and edits made by anyone
  else since our write are kept — a revert of *our* change, not a wipe of the file. If the three
  versions conflict on the same hunk, the rollback stops with `E_CONFLICT` and shows the hunk.
- Rollback does not undo *side effects* (a `brew` install, an `exec`). It is stated in the CLI help
  because the word "rollback" carries an expectation the graph cannot meet for commands.

### 24.7 Coalescing, ordering, and what the ack means

The reply to `mutate` is:

```json
{"ok": true, "status": "accepted", "patch_id": "p_7f3", "path": "shell.fish.config.paths",
 "new_value_preview": ["./local/bin", "/opt/homebrew/bin"], "commit_by": 1734700000,
 "warnings": []}
```

`status` ∈ `accepted` (acked, not yet on disk) · `committed` (on disk and verified) · `unchanged`
(target already had this value; no write) · `conflict` · `rejected`. `mutate` waits up to 1 s for
`committed` before returning `accepted`, so the common case reports the stronger state without a
second call.

### 24.8 Refusals, and what the caller is told instead

| Condition | Code | Hint the caller gets |
|---|---|---|
| Target resolves into `/nix/store` (symlinked dotfile) | `E_MANAGED` | "managed by home-manager: the value comes from <flake path>; edit the module, or `set --detach` to break the link (next activation will move your file to *.backup)" (V33) |
| Target is a macOS preferences domain | `E_MANAGED` | "owned by cfprefsd; use `defaults write <domain> <key> -<type> <value>`" (V34) |
| `/usr/bin/...`, SIP-protected | `E_FORBIDDEN` | "protected by SIP; not writable even as root" (V35) |
| Under `/etc`, `/Library`, `/usr/local/etc` and not ours | `E_NEEDS_ELEVATION` | exact `sudo codex-elevated set …` command line (D17) |
| Homebrew keg file (`/opt/homebrew/...`, `@managed_by=brew`) | `E_MANAGED` | "package-owned; the owning config is <path>; this file will be replaced on upgrade" |
| T0 file whose owner is `root` and mode `0444` | `E_NOT_WRITABLE` | the owner/mode and the elevation hint |
| File has a pre-existing parse error in the adapter | `E_PARSE` | span + "refusing to edit a file that does not parse; quoting this range would lose text" (V56) |
| Format has no writable adapter (YAML, binary plist, CSV) | `E_UNSUPPORTED_FORMAT` | the format and the read-only status |
| Path escapes its root after symlink resolution | `E_UNSAFE_PATH` | the resolved target and the root (V45) |
| Value fails the node's declared type | `E_VALIDATION` | expected type and the declaring schema |
| Node is `@secret` | `E_SECRET_MASKED` | "value is a credential; plaintext read/write requires an explicit `--reveal` in the TUI" |
| Target is a hard link (nlink > 1) | `E_UNSAFE_PATH` | "nlink=2; replacing breaks the link; pass `--break-link` to proceed" |
| Another process holds the lock | `E_BUSY` | retry after n ms |
| Value would exceed cap | `E_TOO_LARGE` | the cap and the actual size |


## 25. Subsystem: discovery (recall)

> **In brief** — *Concept:* discovery: what a card is, the retrieval stages, the query shapes the router recognises, index layout and versioning, our own vector store, maintenance and evaluation · *Basis:* T6 ('no compromises'); V21; D9 (seeds cover our material only) · *Stance:* one recall operation fuses fuzzy, lexical and semantic results, annotated and self-sufficient · *Implementation:* an embedded index (tantivy-style lexical + vector namespace per model); embedding budget stated · *Edges:* not yet reviewed; the freshness rule for package descriptions is explicit (D9)

### 25.1 What a card is

Every hit on both surfaces is the same structure, complete enough that the reader does not need a
second discovery call (R27, T8's "pick and choose"):

```json
{
  "rank": 1,
  "match": "semantic",            
  "cell_path": "shell.fish.config.paths",
  "tier": 2, "kind": "block",
  "value_preview": "[./local/bin, /opt/homebrew/bin]",
  "value_type": "List<Path>",
  "source": "~/.config/fish/config.fish:12",
  "hash": "5c1d0e8a7f0b1234",
  "desc": "PATH assignment (set -gx); 2 entries; effective after conf.d",
  "desc_origin": "generated",
  "ops": ["set", "append", "remove", "rollback"],
  "hint": "set shell.fish.config.paths += \"/opt/homebrew/bin\"",
  "stale": false, "epoch": 8412
}
```

`match` ∈ `fuzzy` · `lexical` · `semantic` · `hybrid` (i.e. found by more than one). `hint` is a
*string for a human or a model to read*, not an instruction the engine will execute — the agent
surface takes structured arguments (this is the prompt-injection boundary, §19.3).

### 25.2 Retrieval stages

```
intent ─┬─▶ fuzzy      nucleo over the path dictionary            (O(paths), no index)
        ├─▶ lexical    tantivy BM25F over path/key/value/desc    (inverted index)
        └─▶ semantic   query embed → vector scan                 (sidecar, see 12.5)
                          └─▶ RRF fuse (k=60) ─▶ [optional cross-encoder rerank] ─▶ top-k cards
```

- **Fuzzy first when the query looks like a path** (contains a dot, a slash or a bracket):
  nucleo over the dictionary of all known cell paths, which is a plain sorted `Vec<String>` rebuilt
  incrementally. At 300k paths a scan is single-digit ms (V23's claims apply to skim, not fzf, and
  we benchmark our own). This is the tier that answers "I know roughly what it's called".
- **Lexical** with `tantivy` 0.27 (V21). Schema: `path` (as a tokenised field with the segments
  also indexed separately), `key`, `value_text`, `desc`, `source_comment`, `package_desc`, plus
  `tier`, `kind`, `domain`, `epoch`, `hash` as fast fields. Boosts: key-name match > path-segment
  match > value match > desc match. BM25 wins where the user knows a word from the file ("nf"),
  and it also carries exact-flag lookups (`--cask`, `-prune`).
- **Semantic** with one dense model (R30): `jina-embeddings-v2-base-code` via fastembed (V22 —
  available there; the newer 0.5b variant is not), 768-dim, quantised to 162 MB on disk. Chunks are
  per node: `path + " " + desc + " " + value_text` truncated to 512 tokens; config files that have
  no parseable nodes get file-level chunks of ~40 lines. Large files, binaries, `@secret` values
  and anything > 64 KB are not embedded.
- **Fusion** by rank, not by score (V46): `score = Σ 1/(k + rank_i)`, `k = 60` by default,
  per-source weights in config. Qdrant's default of 2 and Weaviate's `alpha` blending are noted
  (V46 adjacent) — both are knobs, not a reason to deviate from RRF in the first version.
- **Rerank** (optional, off by default): a cross-encoder over the top 25 (`bge-reranker-base` is
  1.1 GB fp32 — the reason it is optional and lazy, V22). The decision to turn it on belongs to a
  measurement (§25.7), not to taste.
- **Dedupe and group** by cell path, then by file; a file that contributes more than 3 hits is
  collapsed to one card with `more: 4`.

### 25.3 Query shapes the router recognises

| Shape | Example | Route |
|---|---|---|
| literal path | `shell.fish.config.paths` | resolve, no search |
| path prefix / partial | `shell.fish.config` | fuzzy over dictionary, filtered by prefix |
| name-ish query | `worker_processes` | lexical + fuzzy |
| natural language | "where does my PATH get set" | semantic + lexical, RRF |
| package intent | "terminal file manager" | `pkg.search` over manager metadata + corpus, then semantic if enabled |
| flag lookup | "sort by numeric reverse" | authored command/flag corpus (seed, D9) |

### 25.4 Index layout and versioning

```
~/.cache/codex/index/
  meta.json                 schema_version, chunker_version, embed_model{id,dim,quant}, built_at
  tantivy/                  tantivy index directory
  vec/<model_id>-<dim>-<quant>.bin   mmap: header + count + [id:u32, code] records
  paths.dict                newline-delimited cell paths, sorted
  seed.tidx.zst             optional packed seed (D10): our authored corpus only
```

- A vector namespace is keyed by `(model_id, dim, quant, chunker_version)`; a change builds a
  second namespace and swaps `meta.json` atomically when the rebuild completes (blue-green, V55).
  Queries read `meta.json` once per call and refuse to embed with a different model than the index
  was built with (`E_INDEX_VERSION`), which is the half-migrated-geometry guard.
- Rebuild triggers: schema change, model change, chunker change, or `codex index rebuild`. A full
  rebuild is a background job and reports progress through `status()`.
- Deletion: tombstone by `hash`; compaction when tombstones > 20%.

### 25.5 The vector store is ours (V21)

tantivy has no vector field (V21), so the dense half is a sidecar file we own, mmapped:

- **Default: 1-bit binary codes.** 768 bits = 96 bytes per vector; 300k nodes ≈ 28.8 MB. A query
  scans every code in a single pass by Hamming distance and keeps the top 256.
- **Rescore tier.** Those 256 are rescored against int8 vectors (768 B each, 230 MB at 300k), which
  is what keeps ordering at rank boundaries from being decided by a 1-bit approximation. Practical
  choice for v1: store int8 (230 MB) + 1-bit (29 MB) = 259 MB at 300k nodes, rescore the top 256
  from int8. If NFR6's 250 MB binds, drop the int8 tier and rescore only the top 64 — or hold no
  int8 at all and accept Hamming-only ordering, with the recall loss measured.
- **Sizing sanity (V48, V49):** 768-dim f32 is 3,072 B/vector — 921 MB at 300k, which is why f32 is
  not stored. Exact scan measured on an M1: 10k 0.93 ms, 100k 10.5 ms, 200k 20.9 ms (f32). With
  1-bit the byte volume falls 32×, so an exact scan stays in single-digit ms at these sizes — the
  reason there is **no ANN/HNSW in v1** (D13). ANN is added when the corpus or the latency demands
  it, with the measured number as the trigger.

### 25.6 Index maintenance and the embedding budget

Embedding throughput on CPU for a 161 M-parameter encoder is on the order of tens of chunks per
second — which makes "embed everything" untrue at first run. Three consequences, all specified:

1. **Priority order for vectors**: tier-2 config files and `bin.*`/flag corpus first, then package
   metadata, then T0 files, then the rest. `@semantic = true|false` on a node, and
   `semantic_coverage` in `status()`.
2. **Delta only**: `notify` → re-hash → if changed, re-chunk that node and re-embed it (~one node,
   tens of ms); queued behind an idle gate so a burst of writes does not thrash.
3. **Seed** (D9/D10): the shipped seed contains only material we author or may redistribute — the
   command/flag semantics table, format schemas, our own descriptions. It is *not* a corpus of
   Homebrew or nixpkgs descriptions, for three independent reasons: Homebrew 7.x no longer keeps
   `formula.jws.json` on disk (V28 — only `formula_names.txt`), nixpkgs has no local description
   store at all (V32), and redistributing 50k descriptions into a binary has a licence question
   nobody in the conversation answered. The "15 MB seed with 50k packages" from Turn 7 is therefore
   withdrawn.

**What the round-12 research settled (v1.2).** The stack is configurable in three points (V285):
≈ 200 MB (bge-small / arctic-xs / jina-code **int8** only), ≈ 700 MB (jina-code int8 + Qwen3.5-0.8B
Q4 + a lazy jina-turbo reranker), ≈ 1.5 GB (EmbeddingGemma-300M Q8 + bge-reranker-v2-m3 int8 +
0.8 B Q4). Three corrections to the earlier numbers: jina-code's 162 MB is the **int8** file —
fastembed-rs registers the 641 MB fp32 one, so NFR6's 200 MB budget holds only for a custom
quantised entry (V278); fastembed-rs 8.0.0 lacks Qwen3-Embedding, Qwen3-Reranker and
EmbeddingGemma-2, and the Python package dropped its zero-shot classifier (V279), so the models we
pick get their own ONNX entries; and `embeddinggemma-300m` is a 2025 model — **EmbeddingGemma-2**
(2026-09-14, Apache-2.0, 270 M, 8 K context, 78.68 code MTEB) is the successor (V280). Licences
improved in 2026: Gemma 4 and Qwen3.5 are Apache-2.0, so a fine-tune on those bases may ship
(V281); Llama 3.2's community licence and the CC-BY-NC rerankers may not.

Timings on the M1/16 GB host, 1,000 chunks warm: MiniLM 8.5 s, bge-small 13.4 s, nomic-Q 16–20 s,
jina-code 44.8 s, embeddinggemma-300M 47.7 s, Qwen3-Embedding-0.6B-Q 166–187 s (V282) — which is
why **seed embeddings are a build-time job** (300 k nodes at 0.6 B would be ~14 h at runtime).
Reranking costs 9.1 ms/pair for jina-turbo and 76 ms/pair for bge-v2-m3-int8: a shortlist only,
≤ 20 (V283). And the weak link — zero-shot classification into a ~200-label taxonomy — is weak
everywhere it was measured: 0.61–0.62 macro-F1 at ≤ 77 labels for the best zero-shot method
(BTZSC, ICLR 2026) and 7 % for a small instruct model on BANKING77; a LoRA fine-tune lifts an
0.8 B model to 74–78 % on the same tasks in ~42 min on 4 GB (V284). Build-time classification is
therefore a **fine-tuned or embedding-kNN classifier over our own labelled seed**, with a
capable build model (Qwen3.5-9B Q4, or hosted at ≈ $1–4 per 10k items) producing the labels and
the taxonomy, not a runtime prompt.

### 25.7 Package descriptions: an explicit, freshness-stamped acquisition (D9)

The consequence of V28/V32 for `pkg.search` (R18) must be faced rather than designed around:

| Manager | Names | Descriptions | Source |
|---|---|---|---|
| Homebrew | local, free (`formula_names.txt`, `cask_names.txt`) | not local in 7.x; `brew search --desc` is a subprocess (use `--formula --cask`, not `--formulas`, V29); a JSON API endpoint exists | cache dir + opt-in fetch |
| apt | local (`/var/lib/apt/lists/*_Packages`, possibly `.lz4`, V30) | **local**, includes Description | direct parse |
| Nix | profile manifest (V31) | **not local**; `nix search` evaluates a flake and fills an eval cache; `packages.json.br` is remote (V32) | opt-in fetch, or eval cache if the user already ran `nix search` |
| Corpus | — | man one-liners, `--help` first lines | lazy, per binary |

Design: `pkg.describe` is a separate, explicit operation with three modes — `local` (default:
whatever is on disk), `cache` (use a previously fetched corpus, timestamped), `fetch` (network, one
documented source per manager, records `@corpus_fetched_at`, refuses in a sandboxed config). A
`pkg.search` result card carries `@source` of the description: `apt:list`, `brew:cache`,
`corpus:fetched 2026-12-18`, or `none`. Searches never silently spawn a package manager.

### 25.8 Evaluation, so "no compromises" (T6) is measurable

- A 250-query set, versioned in the repo: 100 "I know the name" (fuzzy), 80 "I know a word in the
  file" (lexical), 70 "I know what I want" (semantic), each with the expected cell path(s). Built
  from the fixture corpus (§J), so it is reproducible on any machine.
- Metrics: recall@5, recall@10, MRR, and median latency per route. Gates: hybrid must beat
  BM25-only by a margin stated *before* the model is shipped (proposed: +8 points recall@10 on the
  semantic subset); a route that does not clear its gate is not enabled by default.
- Hybrid weighting is tuned on this set only, and the numbers are recorded with the index version.


## 26. Semantics, fusion and the models

> **In brief** — *Concept:* the retrieval algorithm: three signals and their failure modes, what is embedded, rank fusion and rerank, query understanding, the index, the model tiers and timings, the build-time classifier, measurement, and what the model may never do · *Basis:* round-12 model research (V278–V285) and round-13 prior art · *Stance:* fusion of lexical, fuzzy and dense; rerank a shortlist; the model supplies labels and vectors, the resolver decides · *Implementation:* BM25 via tantivy with code-aware tokens; 1-bit codes + int8 rescore; namespaced vectors; seed embeddings at build time · *Edges:* the evaluation set does not exist yet; the synonym table is a seed

The discovery stack is where the project's "natural language" claim is either earned or lost. This
chapter sets out the algorithm of recall and the role of every signal in it: what is indexed,
how a query is expanded, how lexical, fuzzy and dense results are fused, when a reranker is worth
its milliseconds, which models are candidates and at what size, how the index is built and rebuilt,
and how the whole thing is measured. The concept is §5.4–5.8; the data model §7; the contract that
consumes results §16.

### 26.1 The problem, stated precisely

A query is a short, underspecified description of something the user or agent believes exists:
`the thing that shows disk usage`, `temp dir`, `last week's csv`, `dupes`, `~/Dowloads`. A record
is one of four kinds: a **cell** (path + value), a **tool** (a binary card), a **package** (a
catalogue entry), a **chain** (a saved plan). They differ in what a good match means — a cell
matches on address segments and description, a tool on name, summary, capabilities and options, a
package on name and description, a chain on its intent sentence — and in what a miss costs
(resolving a wrong cell is cheap; running the wrong tool is not). Recall therefore ranks within
kind and returns kind-tagged cards; it never mixes a file with a package in one undifferentiated
list.

### 26.2 Three signals, three failure modes

- **Lexical (BM25)** over names, paths, summaries and cards. Strong on identifiers, flags and
  rare words (`fclones`, `--one-file-system`, `TMPDIR`); blind to synonymy (`dedupe` ≠
  `duplicate finder`) and to paraphrase.
- **Fuzzy** — trigram similarity and bounded edit distance over identifier-shaped tokens. Strong
  on typos and truncation (`Dowloads`, `jdupe`); useless for meaning; fast enough to run over
  all candidate names as a prefilter.
- **Dense (embeddings)** over the descriptive text. Strong on paraphrase and intent (`remove
  duplicate files` ≈ `dedupe`); weak on exact strings, identifiers and numbers; needs an index
  and a model.

Fusion is not optional in a system where the same user writes `fclones` one minute and "find
duplicate files" the next: each signal covers the others' blind spots.

### 26.3 What gets embedded, and how it is cut

The unit is a **card** — the smallest self-sufficient thing — not a file. For cells: address
segments + `@desc` + facet values. For tools: name, summary, capability labels, the option
summary (not the whole man page). For packages: name, description, categories. For chains: the
canonical sentence + node verbs. Text is cut at ~64–128 tokens with a small overlap when a record
exceeds the model's window; long records produce several chunks under one card id, and a hit on
any chunk returns the card once (deduplicated by id, best score kept). Chunk provenance is
stored so the card can show *which part* matched (`matched: "options: -n, --no-clobber"`).

### 26.4 Fusion: reciprocal ranks, then a rerank

Two families of fusion exist and the design uses both in order:

1. **Rank fusion** — Reciprocal Rank Fusion, `score(d) = Σ w_s / (k + rank_s(d))` with `k = 60`
   (Cormack et al., 2009), weights per signal (lexical 1.0, fuzzy 0.4, dense 0.8 by default,
   tuned per kind). RRF is chosen over score normalisation because BM25, edit distance and cosine
   live on incomparable scales and RRF is robust to that without a calibration set. Ties break on
   provenance and recency, never alphabetically.
2. **Cross-encoder rerank** — the top 20–30 fused candidates are re-scored by a reranker against
   the original query, when one is loaded. It is the only component that sees query and candidate
   *together*, and it is also the only one that costs tens of milliseconds per pair (9.1 ms/pair
   for jina-turbo, 76 ms/pair for bge-reranker-v2-m3 int8 — shortlist only, §26.8).

A third element sits before both: **query analysis** (§26.5) decides which signals are worth
running (an identifier-shaped query with a flag token skips the dense pass and goes straight to
lexical + fuzzy; a sentence runs all three).

### 26.5 Query understanding before retrieval

A short, typed pre-pass classifies the string and rewrites it for each signal:

- **shape**: an address (`env.TMPDIR@planes`), a path (`~/Downloads/x.csv`), a flag (`-n`), an
  identifier (`fclones`), a sentence (`remove duplicate files`), a glob (`*.csv`), a
  natural-language date phrase (`last week`). Each shape routes to its resolver first; recall is
  the fallback, not the first move.
- **expansion**: plural/stem (`dupes` → `dupe`, `duplicate`), case folding, separators
  (`one_file` ≡ `one-file` ≡ `one file`), and a small synonym table seeded with the capability
  taxonomy (`dedupe` → `duplicate`, `free space` → `disk usage`) — expanded terms get a lower
  weight, not equal weight.
- **date and number phrases** are parsed to absolute ranges/values and echoed in the dry-run
  ("recent" → `mtime >= 2026-12-15`), never silently widened.

The parser is a small grammar and table; the model is not involved. When the shape is not
classified — a novel sentence — the dense pass carries the query and the optional parser model
may produce a structured intent (§15.2).

### 26.6 The index: one store, three kinds

- **Lexical**: tantivy per corpus (cells, tools, packages, chains), fields weighted (name 3.0,
  summary 1.5, body 1.0), a tokenizer that does not split `snake_case`, `kebab-case`, `camelCase`,
  path segments or `--flags` (split *and* keep the whole token — both are indexed).
- **Dense**: vectors in a sidecar keyed by `(model_id, dim, quant, chunker)` (D14) — a model change
  never mutates an index in place. Default v1: exact scan over the corpus with 1-bit codes for the
  first pass and int8 rescoring of the top candidates (V49: 100k f32 scan 10.5 ms; 500k chunks or
  p95 > 100 ms → HNSW, D13).
- **Build & rebuild**: the index is blue-green — build new namespace, validate a probe set against
  it, swap, delete old. Queries carry the model id they were embedded with; a mismatch refuses
  and triggers a re-embed rather than serving incomparable distances.
- **Seeds**: the seed corpus (types, packages, tool cards for the baseline) is embedded at build
  time — not at first run — because CPU embedding is slow at the sizes that matter (1,000 chunks:
  8.5 s MiniLM, 44.8 s jina-code fp32, 166–187 s Qwen3-Embedding-0.6B, V282). A runtime delta
  embeds only what changed.

### 26.7 What an embedding may never see

Secrets are excluded before embedding, not redacted after: an embedding is a fingerprint that
survives redaction (D16). Cell text under a secret facet is not chunked; package descriptions and
man pages are public; paths are embedded by basename and depth, not by full literal content where
a path may carry a token. The index is local, the vectors are not exported, and `recall` refuses
to search anything the caller has no grant to read.

### 26.8 The models, sized and timed

The stack is one embedder (always), one reranker (optional, lazy), and one parser (optional, for
sentences outside the grammar). Candidates from round-12 research (V278–V285):

| Tier | Embedder | Reranker | Parser | Approx. RAM | What it buys |
|---|---|---|---|---|---|
| **minimal** | bge-small-en-v1.5 / arctic-xs / jina-code **int8** (32–162 MB) | — | — | ≈200 MB | lexical+dense fusion on card text; fuzzy; grammar-only sentences |
| **balanced** | jina-code int8 (162 MB) | jina-turbo (lazy, 80 MB) | Qwen3.5-0.8B Q4 (≈0.5 GB) | ≈700 MB | code-aware, reranked shortlist, novel sentences |
| **generous** | EmbeddingGemma-300M Q8 | bge-reranker-v2-m3 int8 | Qwen3.5-0.8B Q4 | ≈1.5 GB | better multilingual and code, stronger rerank |

Notes that constrain the choice. jina-code's 162 MB is the *int8* file; fastembed-rs registers
the 641 MB fp32 one, so the minimal tier fits NFR6 only with our own ONNX entry (V278).
fastembed-rs 8.0.0 lacks Qwen3-Embedding, Qwen3-Reranker and EmbeddingGemma-2, and the Python
package dropped its zero-shot classifier (V279) — chosen models get their own ONNX entries and
their own preprocessing. EmbeddingGemma-2 (2026-09-14, Apache-2.0, 270 M, 8 K context, 78.68
code MTEB) is the current best small embedder candidate; Gemma 4 and Qwen3.5 are Apache-2.0,
so a fine-tuned classifier on those bases may ship; Llama 3.2's community licence and CC-BY-NC
rerankers may not (V281). Models load lazily and unload when idle (D10); the embedder is loaded
first and stays.

### 26.9 Building the semantic layer — the build-time pipeline

The expensive work happens once per release, not per query:

1. **Labels.** A capability taxonomy (~200 categories, two levels) and a tagging of a seed set
   of descriptions by a capable build model (Qwen3.5-9B Q4 locally or a hosted model at ≈
   $1–4 per 10k items, V286), reviewed by hand to a few thousand clean examples.
2. **Classifier.** Zero-shot classification of 200 labels is weak — 0.61–0.62 macro-F1 at best
   for the strongest method and 7 % for a small instruct model (V284). So the build trains a
   classifier: a LoRA on an 0.8 B base (74–78 % in 42 min on 4 GB, V284) or an embedding kNN over
   the labelled seed — the cheaper option to try first, with the fine-tune as the upgrade.
3. **Seed pass.** Every catalogue record and tool card gets labels, embeddings and a one-line
   summary; the result ships as data (D119, §13.1).
4. **Evaluation set.** 200–500 real queries per kind with judged answers, kept in the repo; every
   model or weight change is scored on it before shipping (§26.10).

### 26.10 Measuring it

Recall@5 and nDCG@10 per kind, and — more important — the **end-to-end rate**: the share of
natural-language requests that reach a correct, verified chain without an extra question.
Failure cases are kept as tests (a query that returned `du` instead of `dust` stays in the set).
Latency is budgeted per stage (query analysis 1 ms, lexical 5 ms, dense scan 10–20 ms, rerank
≤ 30 ms), and the whole recall is under the 50 ms target of §I.

### 26.11 Where it fails, and what the design does about it

- **The synonym gap** (user says "big files", card says "disk usage"): the capability taxonomy
  seeds the synonym table; a miss is reported with nearest cards, not an empty result.
- **The identifier/word split** (`dupes` vs `fdupes`): fuzzy and the whole-token rule.
- **Model drift** (embedder changed): namespaced namespaces, blue-green swap, probe set.
- **Too many candidates** (>500 cards): pagination with a stable cursor; the top 20 are reranked,
  the rest keep RRF order.
- **A stale index**: `@stale` on the index; recall says how old; a rebuild is queued, not waited
  for.

### 26.13 Calibration, and matching capabilities before a step exists

Two additions from the round-13 prior-art pass (§27.15). First, **score bands are documented and
calibrated**: the fused score is not shown raw; `recall` reports `strong ≥ 0.8`, `plausible
0.5–0.8`, `weak < 0.5`, with the boundaries set on the evaluation set (§26.10) and revisited when
the weights change — so a caller can tell "this is the thing" from "this is the nearest thing".
Second, **capability matching is the same pipeline as recall**: candidate capability labels are
retrieved (lexical + dense), reranked, and only then schema-checked (`capability.*@providers`,
option arity) before a node exists. No step is created from a label that has not passed the
schema check (the round-13 list's item 15), which is the rule against a capability surface
becoming an attack surface: a description grants nothing, declared effects only.

### 26.12 What the model is never asked to do

Not choose the command; not write argv; not decide a write; not rank on its own without the
fusion of the other signals; not see a secret; not be required (every path above degrades to
lexical + fuzzy + grammar when no model is loaded). These are P8 restated as an algorithm: the
model supplies *labels and vectors*, the resolver supplies the *decision*.


## 27. Chains: synthesis, resolution and execution

> **In brief** — *Concept:* chains from both directions: slot kinds and their resolvers, the resolution algorithm, deterministic argv synthesis, universal stages, postconditions, dry-run, cost, saved chains and the plan cache, repair, composition · *Basis:* §14, §15, §16 and the round-13 research on planning and provenance · *Stance:* one chain structure with two front doors; no shell string is ever assembled · *Implementation:* each slot kind has one resolver; the synthesizer is table-driven from the tool card · *Edges:* cost model uncalibrated; plan cache key untested; parallel prefix leases (§27.14)

A **chain** is the project's unit of doing: a directed acyclic graph of nodes where every node is
a typed operation on values the graph already resolved, carrying what must be true before it runs,
what must be true after, how to preview it, and how to undo it. The contract (§16) is its wire
form, the intent (§15) its sentence, the transaction (§15.9) its record. This chapter is the
algorithm: how a chain is built from either direction, how slots resolve, how argv is composed,
how cost is estimated, how chains are cached, repaired and composed.

### 27.1 The shape

```
Chain := { id, skeleton?, params[], nodes[], edges[], postconditions[], rollback?, budget }
Node  := { id, kind, when?, op, args{name: SlotValue}, timeout, retries, on_fail,
           depends_on[], evidence[], postcondition?, undo?, dry_run? }
SlotValue := resolved(v, prov) | literal(v) | ref(node.cell) | unbound(candidates[])
```

Node kinds are those of §16.3: `cell` (a read), `tool` (a binary invocation), `expr` (§8), `contract`
(nested chain), `condition`, `iterate`, `parallel`, `sequence`, `wait`, `assert`, `report`, `ask`.
Every chain is closed by three nodes the synthesizer always adds: an **enumerate** (bounded,
counted), an **act**, and a **verify** whose postcondition is the chain's claim (§27.7).

### 27.2 The two directions meet in one structure

**Bottom-up** starts from the typed call the user or agent writes:
`fs.move(glob="~/Downloads/**", types=["public.image"], mtime=">=2026-12-15", dest="~/Pictures/archive")`.
Arguments are typed at the call site; each maps to a slot already resolved (or unbound and
offered). The call is a chain with the verb's default body.

**Top-down** starts from the sentence: `move my recent photos I have downloaded to my photos
archive`. The understanding stage (§15.2) produces an intent record; the skeleton stage produces
`move {selector: ?recent, ?downloaded, ?photos} → {dest: ?my photos archive}`; the resolution stage
fills the slots from the graph. The *result* is the same chain, with `prov` on each slot recording
whether the value came from the sentence, the graph, a default or a choice.

That identity is the design's centre of gravity (§5.9): one chain structure, two front doors, and
a plan that can be rendered as a sentence, a typed call, a table or argv.

### 27.3 Slots and their resolvers

| Kind | Resolves against | Evidence shown | Example |
|---|---|---|---|
| `enum` | the verb table / option enum of the capability | the verb's description | `move`, `copy`, `link` |
| `path` | `fs` cells, `ctx.history`, aliases, mounts | exists? type? size? last touched | `~/Pictures/archive` |
| `glob` | the same + the pattern grammar | the expansion count | `~/Downloads/**/*.jpg` (14 matches) |
| `type` | the merged type records (§13.2), by magic first | MIME/UTI, magic match | `public.image` |
| `date` | the date grammar + today's date | the absolute range | `recent` → ≥ 2026-12-15 |
| `number` / `math` | literal, `expr`, or a cell | the value and unit | `-newermt`, `--max-size 50M` |
| `tool` | capability providers: present binaries → catalogue | present/installable, size, licence | `fclones` vs `rmlint` |
| `lang` | `dev.lang.*`, `dev.build` | interpreter + version | `python3` 3.14.2 |
| `filter` | a predicate over the enumerated set | what it keeps/drops | `mtime`, `size > 1M`, `ext in` |
| `env` | planes (§10) | plane and value | `TMPDIR@user-shell` |
| `arg` / `switch` | the tool card's option schema | the option's summary | `--no-clobber`, `-n` |
| `chain` | the chain library, by intent | what it does and its parameters | `chain.photo-import` |
| `condition` | a predicate the graph can evaluate | the truth now | `sys.power.source == ac` |

Each kind has one resolver with a fixed contract: `(slot, context) → candidates[]` where a
candidate is `{value, label, prov, score, why}`. The **context** is the partial chain, the graph
epoch, the caller's grants and the session's working directory.

### 27.4 Resolution: from candidates to a value

1. **Generate** the candidate set by kind (bounded: ≤ 50 for paths, ≤ 20 for tools, ≤ 200 for
   types).
2. **Filter** by hard constraints: deny sets (never `/bin`, `/usr/bin`, `/etc` for a destination),
   path containment for the grant, type compatibility with the slot, platform availability.
3. **Rank** by `match × provenance × context × fit` (§14.6): a value from the sentence (match
   1.0) outranks a same-named value inferred from context; an installed tool outranks an
   installable one; a path under the current directory outranks one elsewhere.
4. **Decide** by the singleton rule (D115): exactly one candidate after *parse ∧ type ∧ safety ∧
   domain*, with non-`inferred` provenance and a read-only effect, resolves silently; otherwise the
   slot stays `open` and the candidate list is returned (ghost/popup for a person, `alternatives[]`
   for an agent, §16.12). `unresolved` (zero candidates) names the closest misses and why they
   were excluded.
5. **Record** the decision on the slot with provenance, so the plan can be audited: "dest =
   `~/Pictures/archive`, from the sentence; did not exist, proposed; count 14, from glob".

The algorithm never loops: one pass, one candidate set per slot, no re-generation on user
hesitation (a second pass is the user's edit).

### 27.5 Synthesis: from slots to argv

For a `tool` node the synthesizer builds argv deterministically from the tool card:

- **Positional arguments** from the slot ordering the card declares (`mv SRC… DEST`), with `--`
  inserted before any operand that begins with `-`.
- **Switches** from the option schema: `switch(args.no_clobber) → "-n"`, `option(args.max_size) →
  "--max-size=50M"`; an option's arity and syntax come from the card (`[=`-joined vs separate
  token) and are recorded with the card's version.
- **Mode mapping**: the node's `mode: dry-run` sets the tool's dry-run form where the card has one
  (`mv -n`, `rsync --dry-run`, `brew install -n`, `nix build --dry-run`); where it has none the
  node is not run in dry-run mode — the daemon computes the authoritative diff instead (a
  `plan` routine for the capability).
- **Environment**: the tool's `env` slot defaults to the planes' values for the toolchain, plus
  `LC_ALL=C` for parsing-sensitive calls, never a secret (secrets are handles).
- **Binary choice**: the provider picking rule — native system tool if present, the modern
  baseline tool if the capability prefers it, else the catalogue candidate the user chose.

No shell string is ever assembled. When a capability *is* a pipeline (e.g. `json.format` →
`jq`), the chain has one node per stage; the synthesizer does not glue them with `|`.

### 27.6 Universal stages and the shape of a synthesized chain

Every synthesized chain gets the same skeleton around the verb's body:

```
enumerate  (selector, type, filters)      -> count, list (bounded; evidence sample)
ensure?    (capability → provider)        -> only when a provider must be installed
act        (for each item | parallel)     -> per-item results, undo record
verify     (postcondition over results)   -> ok | failed | uncertain
report     (summary, counts, evidence)     -> the card the user/agent reads
```

`iterate` wraps `act` when the verb applies per item; `parallel` overlaps independent branches;
`wait` is for the cases needing settling time (a mount, a service restart). Bounds are explicit:
`max_items` (default 1000, error `E_TOO_MANY` with a narrowing suggestion), `max_bytes`, and a
timeout per node with a chain budget.

### 27.7 Postconditions, and `uncertain`

A postcondition is a predicate over cells and results, evaluated by a routine after the node —
not by trusting the exit code. For `move`: `dst.count == before + n`, `src.count == 0`, and on
macOS a spot-check of the Photos library count where the import path was used. Three outcomes are
recorded: `ok` (the predicate held), `failed` (it did not — with the measured value), `uncertain`
(it could not be evaluated — no counter, unreadable path). `uncertain` is never retried blindly
and never reported as success; the report says which check could not be made.

### 27.8 Dry-run, two forms

The dry-run of a chain is both (a) the argv each tool node *would* receive, with the tool's own
dry-run flag applied when it exists, and (b) the **authoritative change list** computed by the
daemon from the plan: paths created, modified, deleted, services touched, packages added, bytes
moved. Where the two disagree — a tool's dry-run omits an effect — the authoritative list is what
confirmation shows and what `satisfiable` is checked against.

### 27.9 Cost, before running

Each node carries an estimate: `tool` nodes from the tool's benchmark table and the result count
(`mv` 14 files ≈ 20 ms; `fclones` over 2 GB ≈ 6 s), `ensure` from the catalogue's download size and
the measured install time, `iterate` as count × per-item estimate, `parallel` by critical path.
The chain's cost is the critical path plus the slowest branch; the dry-run shows it ("≈ 8 s, 41 MB
download"). Estimates are calibrated from the session journal's actual durations per
(message) tool and size class.

### 27.10 Saved chains, parameters, the cache

A chain can be **named and kept**: `chain.<id>` with typed parameters (the slots that were
chosen), its intent sentence, the version of the cards it was synthesized against, and the
evidence of when it last verified. This is the recipe/macro layer: `chain.photo-import()` runs the
walk-A chain on a new folder; `chain.repo-clean()` prunes merged branches. Two rules: a saved chain
re-validates its cards on use (a binary upgrade invalidates the argv form, not the chain), and a
**plan cache** keys on `(intent sentence normalised, graph epoch, card versions)` so an identical
request inside the same epoch returns the same plan without re-synthesis — and a different epoch
forces a fresh check rather than a stale reuse.

### 27.11 When the plan cannot be executed

- **Fallback branches** (`on_fail`) are first-class: a node may carry an alternative sub-chain
  that runs when it fails, and the report says which branch ran.
- **Repair** is bounded: a failed postcondition with a known cause (a destination missing, a
  permission refused) is offered a single amendment as a *new* plan, never patched in place.
- **No silent retry** on a node whose effect is not idempotent; retries apply to transport-like
  failures only (`E_TIMEOUT`, `E_LOCKED`).

### 27.12 Composition: nesting, iteration, inception

`contract` nodes let a chain contain a saved chain (with its own id, parameters and result); a
saved chain may itself contain another — inception is just recursion with a depth limit (3) and
a cycle check on chain ids. This is what lets a user build "shoot my export chain, then the
publish chain" without writing either, and what lets an agent propose a plan composed of chains
it has seen succeed before.

### 27.13 One worked chain, written out

```
chain photo-import-2026-12-22  (intent: "move my recent photos I have downloaded to my photos archive")
  enumerate  kind=cell  args: dir=~/Downloads depth=1, type=public.image,
                              mtime>=2026-12-15, source∈{wherefroms,quarantine,downloads}
             out: items[14], bytes=3.2G        prov: graph (fs + type records)
  act        kind=tool  tool=/bin/mv  argv=["--", "<item>", "~/Pictures/archive/"]
             iterate over items; on_fail: fallback branch (copy then remove)
             postcondition: dst.count == before+n ∧ src.count == 0
             undo: move-back per item; dry_run: mv -n into staging
  verify     kind=assert  expr: fs.count(~/Pictures/archive) == 15
  report     summary: "14 photos (3.2 GB) moved; verified", evidence ≤ 20 items / 4 KB
  modes: dry-run → apply;  budget: 60 s;  cost est: ≈ 0.3 s
```

### 27.15 What the round-13 prior art adds

The round-13 pass (`nl-chain-core-prior-art.md`, 2026-12-22) surveyed semantic parsing, entity
linking, hybrid retrieval, option extraction, provenance, recipes, LLM planning and agent-tool
security. Eighteen candidate additions were listed; twelve are adopted here as requirements or
design notes, six stay as research:

1. **A typed `IntentFrame` with span provenance** — the model returns *spans* into the sentence,
   the text is sliced by the parser; a slot value is always traceable to characters (adopted,
   R207).
2. **`slot.aliases` per cell and entity, with provenance** — synonyms stay type-checked; alias
   before fuzzy before embedding in the order exact → normalised → alias → prefix → fuzzy →
   embedding → ask (R208).
3. **NIL is first-class** — an unresolved slot is a value, not an exception; no argmax on ties
   (already D115, restated).
4. **`PlanKey` for the plan cache** — structural key (intent, normalised slots, card versions) +
   graph anchor; a cache hit is valid only when the anchor matches; otherwise re-ground (R209).
5. **Per-step cost model with a critical path and a budget** — `Cost{io_bytes, io_files,
   spawn_ms, install_bytes, tokens, risk}`, checked before confirmation; the estimate is a range,
   and `assumed[]` is structured with a handle to change it (§27.9 extended).
6. **An ambiguity taxonomy with a policy per class** — referential, lexical, scope, temporal,
   tool-choice, value, intent; each class says whether to ask, to pick the unique safe candidate,
   or to refuse (R210).
7. **Multi-witness verification** — a postcondition is necessary, not sufficient; a second
   witness (hash, count, the file's own reader) is required where the action is destructive, and
   "no undeclared effects" is checked against the declared effect set (R211).
8. **Bounded diagnosed repair** — a failure is classified, then one of: branch, compensate, or
   replan once; after `uncertain`, probe state before any retry (§27.11, refined).
9. **Provenance export** — PROV-O mapping and OpenLineage `RunEvent` facets per transaction, so a
   txn can be exported as lineage (R212; the record already carries the fields).
10. **Saga-like semantic locks on declared effects** — no 2PC; precedence and commutative-effect
    rules decide whether two branches can run together (§28.2 extended).
11. **An option ladder that stores the source per field** — card → completion spec → `--help` →
    man → observation → model span, and the version of the source recorded (the tool card already
    does this; the ladder names the order).
12. **An evaluation harness with counterfactual and anchor variants** — exact-valid plan rate,
    execution success, postcondition pass, clarification rate, cost; a query set with altered
    state to check that reuse re-grounds.

Left as research: the ontology alignment to schema.org Action and SosA (optional profile), the
recipe library's distribution format, model-side plan search (ReWOO/ToT class), deferred
capability search with untrusted descriptions, the refinement-type encoding of postconditions, and
the contract of a hosted reference evaluator.

The top risks the pass names, and where each is answered: *schema-valid ≠ value-right* (span
slicing, card validation, no inferred sole fill — §27.4); *unsound reuse* (`PlanKey` + anchor —
item 4); *weak oracle* (multi-witness — item 7); *grounding recall and drift* (alias-first, NIL,
blue-green index — §26.6); *capability surface as attack surface* (declared effects, descriptions
grant nothing, deny sets, consent for non-compensable steps — §19).

### 27.14 Open edges

The cost model is a v2.0 proposal (no calibration data yet). The plan cache's invalidation key
must be tested against a card-changing upgrade. Saved chains as a distributable artifact (signed,
versioned, sharing) is sketched in §12 but not specified. Parallel branches touching the same
directory need the lease semantics of §28 to be stated per path prefix, not only per file. These
are the questions a round-14 review should press.


## 28. Scheduling, arbitration and jobs

> **In brief** — *Concept:* the scheduler: queues and priority classes, leases over path prefixes, job states and retries, restart adoption, deadlines and scheduled contracts · *Basis:* §16.6–16.7 and the round-8 service research · *Stance:* fair between sessions, strict across classes with aging; never clobber a write set · *Implementation:* a lease table in memory, writes in state.db before a node starts · *Edges:* aging threshold and concurrency defaults are proposals

### 28.1 Two queues, three classes

The daemon runs a **foreground queue** per client session and a **background queue**; every job
carries a priority class: `interactive` (a person is waiting), `normal` (an agent or a saved
chain), `maintenance` (index refresh, seed delta, cache pruning, artifact gc). Scheduling is
weighted fair queuing between sessions inside a class, strict priority across classes with aging
(a maintenance job that waits more than 60 s is promoted once). Concurrency is bounded: one write
lease per path, up to N CPU-bound tool jobs (N = cores − 1), unbounded cheap reads.

### 28.2 Leases

A write-set lease is `(token, paths[], prefix?, ttl, holder contract, node)`. It is acquired
before a write node runs, renewed while it runs, released on end or expiry. Conflict → the
contract is `queued (blocked by <holder>)` with `lease_remaining`; the daemon segment shows it
(§21.7.2). Leases are per path *prefix* for directory operations (a rename of a directory leases
its subtree), which is what makes parallel branches safe (§27.14).

### 28.3 Job states, retries, cancellation

`queued → running → (ok | failed | uncertain | cancelled | deferred)`. Retries only for the
transport classes (`E_TIMEOUT`, `E_LOCKED`, `E_UNAVAILABLE`), with exponential backoff and the
chain's budget; a node with a non-idempotent effect is never retried without an explicit
`idempotency_key`. Cancel is cooperative: a running node is asked to stop, then killed only after
its grace period; the undo of a partially-run node is recorded.

### 28.4 Restart, adoption, deadlines

The daemon writes a job record before starting a node (intent, argv hash, txn id, pid). On restart
it adopts jobs whose pid is alive and whose txn id matches, marks the rest `deferred`, and resumes
chains by re-evaluating the pending nodes' preconditions. A contract with `deadline` is cancelled
at expiry, not half-run. A `schedule` field defers a contract to a time or a condition (`on:
sys.power.source == ac`), which is the cron surface used by saved chains (§27.10).

---


## 29. Implementation notes

> **In brief** — *Concept:* the implementation decisions a first build must not make by accident: binaries, crates, the state layout, IPC, durability, testing hooks · *Basis:* §6, §24, §22.5 and the probes of rounds 5–12 · *Stance:* thin clients, one daemon, one writer per file, state under the user's directories · *Implementation:* Rust on tokio; length-prefixed JSON frames over a unix socket; SQLite WAL; JSONL journals · *Edges:* crate names are indicative; the state layout is the one referenced by §22 and §24

The design is implementable in Rust on tokio; this chapter fixes the parts that a first
implementation could otherwise decide by accident.

### 29.1 Binaries and crates

| Binary | Role |
|---|---|
| `codex` | the CLI / REPL front end; also one-shot reads that need no daemon |
| `coded` | the daemon: graph, gate, scheduler, indexes, journals, broker |
| `codex-tui` | the workspace (§21); a client of the daemon |
| `codex-mcp` | the MCP bridge over stdio (may be a mode of `codex`) |
| `codex-elevated` | the allowlisted sudo helper (§19.7) |

Crates: `codex-core` (values, cells, facets, epochs), `codex-lang` (parser, AST, evaluator),
`codex-fs` (adapters, gate, snapshots), `codex-graph` (resolvers, domains), `codex-recall`
(indexes, fusion, models), `codex-ground` (tool cards, catalogues, seeds), `codex-contract`
(envelope, nodes, arbitration), `codex-journal`, `codex-tui`, `codex-ipc` (frames, handles).

### 29.2 State layout

```
~/.local/state/codex/            (macOS: ~/Library/Application Support/codex)
  state.db  (sqlite: jobs, txns, subscriptions, leases recovery)
  index/    (tantivy dirs, vectors namespaces, versioned)
  cards/    (tool cards, jsonl per toolchain)
  seeds/    (types, catalogues, taxonomy — the build artifacts)
  models/   (downloaded ONNX per manifest)
  snapshots/ (content-addressed)
  journal/  (sessions/*.jsonl)
  run/      (socket, pid, lock)
```

### 29.3 IPC

Length-prefixed JSON frames over a unix socket (`~/.local/state/codex/run/codexd.sock`, mode 0600),
with a binary side-channel for large sets via shared buffers or chunked frames (`StreamHandle`
pages). One request per connection multiplexed by id; subscriptions are server-pushed frames
(paced at ≤ 10 Hz). Protocol version checked at handshake (`protocol: 1`).

### 29.4 Durability

Every commit: temp file with copied mode/owner/xattrs → fsync (`F_FULLFSYNC` on macOS for the
journal and snapshot index) → rename → verify by re-read → record. SQLite WAL for `state.db`;
journals are JSONL with an 8 KiB preamble card and a digest footer per record; torn tails are
recovered by truncation (§22.5).

### 29.5 Testing hooks

Every resolver, adapter and card parser is a pure function with a fixture; the scheduler, the
lease table and the arbitration are tested on a virtual clock; the TUI is tested on a snapshot
renderer with a fixed-width font metrics table (§J).


---

# Annexes

*A–K: glossary · requirements · milestones · decisions · questions · traceability · verification · budgets · testing · status*

**What this part answers.** the ledger: every term, requirement, milestone, decision, open question, traceability link, verification that changed a fact, budget, test strategy and the document's own status — the constraints and references kept out of the main parts so that each part stays self-contained.

**Boundary.** The annexes are cited by letter (Annex A, Annex E) and their sections as §A.1, §E.3.

**Commentary.** Annex E and Annex F are the first place a reviewer should look: decisions D1–D125 and open questions Q1–Q93, each with its reason and its reversal condition.

---


## Annex B — Functional requirements

> **In brief** — *Concept:* the functional requirements: R1–R185, each with priority, the comment it came from and the section that answers it · *Basis:* every review round contributes rows; the register is the wording source · *Stance:* requirements are cited by ID in review; each row traces to a turn or a comment · *Implementation:* the table mirrors `docs/1-specification/01-analysis/requirements-register.md` · *Edges:* rows are added, rarely removed; superseded rows say so

Restated in testable form; the register carries the raw wording and the source turn. Priority in
brackets.

### Capture, tiers and endpoints

| ID | The specification commits to | Status |
|---|---|---|
| R1 [P0] | Seven domains mount as roots: `env`, `fs`, `bin`, `config`, `shell`, `pkg`, `fn` (plus `jobs`, R23). Each has a resolver; a domain with no provider on this machine exists and reports `@status = "absent"` rather than failing | binding T2/T3/T6 |
| R13 [P0] | Every node carries `@tier` ∈ {0,1,2}. T1 content is *additive*: a Homebrew binary appears as `bin.pkg.brew.<name>` and as a `$PATH` entry, both present, distinguished by tier and `@manager` | binding T5 |
| R14 [P0] | At daemon start only skeletons are built: directory listings of the mount roots, `$PATH` entries, `/etc/shells`, `$SHELL`, process env. No file content is parsed, no package manager is spawned | binding T5 + NFR1 |
| R15 [P0] | Installed shells are enumerated from `/etc/shells` and `$PATH`; the active login shell is resolved from `$SHELL`, then `dscl . -read /Users/$USER UserShell` on macOS, then `getent passwd $USER` on Linux (V37). `pkg.managers` lists the managers whose metadata is readable; `pkg.default` is the first of {nix, brew, apt} present | binding T5 |
| R16 [P0] | A plist, a JSON/TOML/YAML/INI/ENV file, a binary, and a shell are all capturable; shells are *embeddable* in the sense that their adapter exposes their functions, variables and rc order as nodes | binding T5 |
| R22 [P1] | Nix is a first-class manager, not a fallback: `pkg.nix` exposes profile elements (`nix profile list --json`, both profile paths of V31), the store root, and the ephemeral-run capability (R29) | binding T6 |

### Addressing, typing, evaluation

| ID | The specification commits to | Status |
|---|---|---|
| R2 [P0] | Any node is reachable by a cell path (§7.2). The address is stable within an epoch and is the same string in the TUI, the CLI, the MCP tool and the error message | binding T2 |
| R3 [P0] | Files are opaque until a field or element is requested; the first such request parses the whole document once and caches the parse under the file's content hash. A CSV supports `[i]`, `.col`, `[i].col`; a JSON file keeps key order as written | binding T2 |
| R10 [P0] | Nodes expose the facets of §7.4. A facet that cannot be computed for a kind returns null with `@desc` saying why, never an error that hides the value | binding T4 |
| R11 [P1] | When no authored description exists, `@desc` is generated from (domain, kind, type, source comments, adapter) — e.g. "config value: integer, 1–128, NGINX worker process count" — and marked `@desc_origin = "generated"`. Authored descriptions override and are marked `"authored"` | binding T4 |
| R4 [P0] | A node may be a routine and evaluate with arguments: `fn.math.add a b`, `dir.sort folder --by name`. Evaluation is a pure function of its arguments plus the epoch | binding T3 |
| R5 [P0] | A binary found in `$PATH` is addressable, invokable and wrappable: `bin.sort` evaluates with argv mapping and returns stdout as a value (lines by default, table where a codec exists) | binding T3/T5 |
| R29 [P2] | If a routine is missing and Nix is present, the resolver *may* offer ephemeral execution (`nix run nixpkgs#<tool> -- …`), marked `@ephemeral = true` and never cached as installed | adopted (V27, V31) |

### Mutation and history

| ID | The specification commits to | Status |
|---|---|---|
| R6 [P0] | A write resolves the specific block — a `set -gx PATH` statement, a `function` body, a TOML key, a plist key — replaces only that byte range, and leaves comments, whitespace and ordering untouched | binding T3 |
| R8 [P0] | Reads are synchronous. A write is acknowledged before it is on disk (≤ 5 ms) and commits within a bounded delay (§24.7). After acknowledgement the writing client reads its own write | binding T4 |
| R9 [P1] | `@prev` returns the previous value of a cell (a ring of depth 8 in memory, spilled to the history file); `rollback` restores a value. Rollback is *re-application*, not byte reversion (D20) | binding T4 |
| R12 [P1] | Adding a binary to `$PATH` makes it addressable with no code. Adding a format means adding one adapter implementing the trait in §7.3; nothing else changes | binding T4 |
| R28 [P0] | The expression surface is the cell-path grammar plus the language of §8. (v0.1's "fixed verb set, no control flow" is superseded by R31 / D23) | binding T4, adopted shape |

### Discovery

| ID | The specification commits to | Status |
|---|---|---|
| R18 [P1] | `pkg.search "terminal file manager"` searches what is locally present — package names from manager metadata, descriptions when acquired, and the captured corpus (man one-liners, `--help` text) — and says which sources answered | binding T5 |
| R20 [P1] | Descriptions, doc comments and package summaries are indexed as text, in the user's language, retrievable by either client | binding T5 |
| R25 [P1] | Semantic retrieval is hybrid: fuzzy (nucleo) + BM25 (tantivy) + dense vectors (jina code family) fused by rank, optionally reranked (§25) | binding T6 |
| R27 [P0] | Both surfaces get the same cards: rank, match kind, cell path, tier, value preview, type, source location, description, available ops, invocation hint (§25.1) | binding T8 |
| R30 [P1] | The dense model is a jina code model, quantised, loaded lazily and unloaded when idle | binding T8 |

### Presentation

| ID | The specification commits to | Status |
|---|---|---|
| R17 [P1] | Completion and ghost hints over live cell paths and facet names; one view of system and package definitions | binding T5 |
| R19 [P0] | The agent surface covers resolve, children, recall, mutate, exec (§17.2) with structured output | binding T5 |
| R21 [P1] | Per-agent identity, grants and audit; one shared graph | binding T5 + spec |
| R23 [P2] | Jobs are nodes: cron schedule in six fields, `@last_run`, `@next_run`, `@status`, `@last_result`; body is a verb sequence | binding T6 (crate: V24) |
| R24 [P1] | TUI: viewport, inspector following the typed path, jobs/IO pane, status bar (host, shell, path, command, job, IO dispatch count, load) | binding T6 |
| R26 [P1] | Modern utilities are routable, not replaced: standard verbs map to `eza`/`bat`/`fd`/`rg`/`dust`/`duf`/`zoxide`/`atuin` when present, via a persistent provider table; `bin.sys.*` remains the raw binary | binding T6 |

### Added in v0.2 (review round 1)

| ID | The specification commits to | Source |
|---|---|---|
| R31 [P0] | The language is a first-class part of the product: expressions, `let`, `fn`, `if`, `for`, `while`, `match`, blocks, closures, imports (§8). User functions are nodes (`fn.user.*`), stored as source, visible to recall | C3 |
| R32 [P1] | Postfix application and `|>` are the same call: `v.name`, `v.name(args)` and `v |> name args` are interchangeable; composition order is whatever the author writes (§8.4) | C9 |
| R33 [P0] | Every callable exposes a typed switch schema (`@switches` + `@help`): name, type, arity, default, help string. Arguments are type-checked at call time. Tools with no recipe are usable without the user or agent ever reading `--help` (§8.6) | C10 |
| R34 [P0] | Math, units (size, duration, percent) and regex are first-class values with operators and builtins; regex is a value type with named captures (§7.11) | C11 |
| R35 [P0] | Every configuration value exposes its precedence stack: `@layers`, `@layer`, and sets derived from declarations such as `/etc/shells`. A write names the layer it targets (user by default) (§7.8) | C6 |
| R36 [P0] | Per-component consolidation: `comp.<name>` gathers binaries, configs, functions, completions, caches, man pages, plists and variables of one component, from wherever they live; `@component` on every member node (§7.9) | C7 (core idea) |
| R37 [P0] | Session context is first class: `ctx.cwd`, `ctx.aliases` (imports), `ctx.history`; relative paths resolve deterministically through them (§7.10) | C8 |
| R38 [P1] | Read coverage is a registry, not a list: JSON, JSONL, YAML, TOML, XML, plist (XML+binary), INI, dotenv, CSV/TSV at v0.2; an adapter can be added without touching the model. Write coverage stays as §7.3 | C12 |
| R39 [P2] | Domains are a registry and extensible: `dev.*` (toolchains, compilers) and `lib.*` (libraries, `@libs`) are the named phase-2 domains (§7.12) | C13 |
| R40 [P1] | One daemon per machine; sessions per user inside it; identity verified from the socket; no cross-user visibility (§6.2, §4.3) | C4 |
| R41 [P1] | Two model tiers — `full` (best available jina, unbounded) and `lite` (≤ 300 MB RAM): both indexed, selectable per user, the lite one the default on constrained machines (§I.5) | C14 |
| R42 [P2] | Shell compatibility by declared levels L0–L3 (§8.7): L0 typed invocation and value pipelines, L1 text pipelines, L2 redirection/globs, L3 POSIX-ish cases. Not a compliance claim | C3 |
| R43 [P1] | Each component surface carries a `surface_kind` (config, data, cache, state, history, completions, functions, man, plist, env); membership is not inferred from one directory | C15 + C7 |
| R44 [P0] | Three roles for every class-level tool — data, display, host; nothing is sidelined for lacking JSON, exclusion is a recorded decision (§7.7) | C16 |
| R45 [P0] | Host pane, relay mode: the program runs on its own pty with its own dimensions, rendered into a pane; keys, mouse and paste forwarded, resize propagated, exit status reported (§21.5) | C17 |
| R46 [P0] | Full-screen handover: terminal state (modes, alternate screen, cursor, mouse, title) restored after the tool exits or is killed — RAII guard plus signal paths (§21.5) | C17 |
| R47 [P0] | Zero-config multiplexing: `Tab` next pane, `Ctrl+arrows` / `Alt+hjkl` focus by direction, resize; typing and `Ctrl+C` pass through by default; no prefix key required (§21.3) | C18 |
| R48 [P1] | Contextual micro-panes from declarative triggers; built-in rules for new listeners, mount IO, copies, searches, git state, diffs; never take focus (§21.6) | C19 |
| R49 [P1] | Two bars — top: environment, bottom: activity — drawn from a segment registry where each segment declares source, refresh class and cost; layouts by width (§21.7) | C20 |
| R50 [P0] | One find modal: a single query across bins → configs → paths/files in three sections, `Tab` cycles sections, arrows browse, `Enter` dots and narrows, preview pane; `Ctrl+F` (§21.9) | C21 |
| R51 [P1] | Inline typed value editing from the modal — current value, type, allowed options, documentation — staged through the write gate, same calls the agent uses (§21.9) | C21 |
| R52 [P1] | Themes: semantic tokens, built-in palettes with attribution, user TOML themes, live switch, truecolor → 256 → 16 degradation (§21.8) | C22 |
| R53 [P1] | Operations carry progress: job rows and sheets (Finder-like) with byte/item totals or counters, cancel, completion toasts with undo (§21.11) | C22 |
| R54 [P1] | Quiet when idle: refresh classes per source, animation only while something runs, downgraded ticks, no focus stealing (§21.10) | C22 |
| R55 [P2] | Per-pane capability policy: pass through what the terminal can take (mouse, paste, focus, title, hyperlinks, clipboard), refuse what it cannot (graphics) and offer handover (§21.5) | C17 |
| R56 [P2] | Bars and triggers are user data: segments and rules are TOML, driven by cells or `codex-lang` (§21.6, §21.7) | C20 |
| R57 [P0] | Session journal: every REPL and agent interaction recorded as an ordered journal of steps — prompts, evals, calls, plans, refusals, commits, host runs, notes — intermediate steps kept (§22.1–16.2) | C24 |
| R58 [P0] | One append-only file per session: fixed 8 KiB preamble (card) + one JSON record per line + footer index and digest; human-readable and grep-able (§22.3) | C25 |
| R59 [P0] | The card is self-sufficient: identity, dates, actors, cwd/project, counts, outcome, tags, topics, entities, mutations, summaries, outline with offsets, digests (§22.4) | C26 |
| R60 [P0] | Preamble-first query: filter cards (date, actor, location, tags, topics, counts, text), then load only the chosen sessions — never the contents to filter (§22.7) | C26 |
| R61 [P0] | Sessions are the fourth find section; `session.` namespaces; a session opens from the modal (§21.9, §22) | C27 |
| R62 [P1] | Derived `catalog.jsonl` appended at close; a SQLite/tantivy index is a rebuildable cache, never the source of truth (§22.3, §22.7) | C25 |
| R63 [P0] | Durability: async batched flush (≤ 250 ms or 64 KiB), fsync at commits and close, torn-tail recovery, `codex session check` verifies the digest (§22.5) | C25 |
| R64 [P0] | Redaction: `@secret` never written, shared scrubber for token-shaped strings, capture levels `full`/`meta`/`off`, `--private` sessions, export re-scrubs (§22.6) | C24 |
| R65 [P1] | Namespace-prefix completion in prompt and modal: `bi`→`bin.`, `pa`→`path.`, `confi`→`config.`, `ses`→`session.`, and the modal filters its rows to that context (§21.9) | C27 |
| R66 [P1] | `session.*` cells with facets (started, ended, steps, tags, topics, outcome, path) — the language, recall and the bars address sessions like anything else (§22.1) | C24 |
| R67 [P1] | Bars revised: bottom-left `state` → `dir` → `tree` → `dirsize` → `git`; bottom-right `procs` `queue` `fs` `pkg` `kernel` `session` `clock`; top `project` `shell` `toolchain` `host` + `alerts`; each segment declares `bar`, `zone`, `priority` (§21.7) | C28 |
| R68 [P1] | Tree segment: directory/file/link counts with distinct glyphs, one level from the graph's cached listing; recursive size on demand (§21.7) | C28 |
| R69 [P1] | Glyph policy: monochrome Unicode/ASCII only — no icon fonts, no emoji — with an `ascii` profile that substitutes every glyph (§21.13) | C30 |
| R70 [P1] | Border tokens (`widget`, `focus`, `modal`, `popup`, `notify`, `rule`) with `plain`/`single`/`rounded`/`double` presets; focus = frame weight + title glyph + accent (§21.13) | C31 |
| R71 [P1] | Submission echo: one dim line (`time · cwd · #step · duration · exit`) and output indented two spaces; `compact`/`full`/`off` (§21.15) | C29 |
| R72 [P1] | Metric widgets: attachable docked panes for cpu (total / per core), memory, disk IO, network, gpu, and scoped `procs`; `hist` / `gauge` / `list` views; stays visible until closed (§21.14) | C32 |
| R73 [P2] | `@hist` ring: 120 samples at 1 Hz per series, shared by widget, bars and language; not persisted, not journaled (§21.14.1) | C32 |
| R74 [P2] | Import sessions from other harnesses (Claude Code, Codex CLI, asciinema `.cast`) as read-only with `provenance` (§22.11) | C24 |
| R75 [P2] | `codex session list · show · find · check · gc · export · import` (§22.7) | C25 |
| R76 [P0] | Depth model: layers `bars` › `notify` › `modal` › `popup` › `dock` › `grid`; an open layer puts a scrim over everything below it; the bars are never dimmed or covered (§21.16.1–15.16.2) | C33, C34 |
| R77 [P0] | Scrim recipe: foreground and background blended toward `theme.ui.bg` (α 0.55 modal, 0.35 popup/dock); 16-colour/`NO_COLOR` uses a theme dim set; SGR 2 never used for a scrim; optional `depth.edge` shadow off by default (§21.16.2) | C33 |
| R78 [P1] | Surface gradients: `bar`, `modal.header`, `focus.ring` tokens `{from, to, dir, max}`; chrome rows only; ΔE ≥ 8 and ≤ 40 cells or flat; no dithering; flat under 256 colours/`NO_COLOR` (§21.16.4) | C33 |
| R79 [P0] | Views and tab strip: `work`, `sessions`, `jobs`, `metrics` as tabs; active marked by fill + bold + `●` (never colour alone); `Alt+1…9`, `Ctrl+Tab`, `:work`, click; per-view state kept (§21.16.5) | C33 |
| R80 [P0] | Foreground job scrim: grid dimmed at `depth.job_alpha` (0.35) once a wait passes 100 ms; bars, prompt/echo pane and the job's own pane never dimmed; not modal (`Ctrl+C` still reaches the job) (§21.16.3) | C34 |
| R81 [P0] | Top-left rolling job indicator: root process plus a one-line summary of its children (`◆ build · ch 3 · node 38% · 12s`), 1 s class, only while a job is watched (§21.11) | C35 |
| R82 [P1] | Floating job pane with the attribute strip in the top-left border region; fields drop right-to-left; movable, resizable; `q` closes watching, not the job (§21.11) | C35 |
| R83 [P0] | Pointer: reporting `?1000h?1002h?1006h` only; click fires on release in the same region; one hit list by layer; click focuses/raises, backdrop click = modal action, drag moves/resizes, wheel scrolls (§21.17) | C36 |
| R84 [P0] | Pointer parity: every pointer action has a key equivalent; a hosted pane's events are forwarded while its program reports, else focus-only (§21.17) | C36 |
| R85 [P1] | Border families catalogue (`rounded` default, `round-heavy`, `double`, `plain`, `heavy`, `block`, `dashed`, `ascii`) with per-token defaults; `dashed` for previews and drop targets only (§21.13.1) | C37 |
| R86 [P0] | Glyph tiers `nerd` → `unicode` (default) → `ascii`, one meaning table with three forms; Nerd codepoints generated from the NF table at build time; `:glyphs test` confirms (§21.13, §21.18.2) | C38, C39 |
| R87 [P1] | Rounded default; fine ramps everywhere: `▏▎▍▌▋▊▉█` fills with `░` tracks, braille sparklines and braille spinner (§21.13.2, §21.14) | C38, C41 |
| R88 [P1] | Curated font set: 15 OFL/MIT families + `Symbols Nerd Font Mono`; unpatched faces shipped compressed; `codex fonts install/uninstall` on request only; NFM widths only (§21.18.1) | C39 |
| R89 [P1] | Theme default set: Catppuccin, Tokyo Night, Gruvbox, One Dark, Nord, Solarized (9 variants) plus `theme = terminal` derived via OSC 4/10/11 (§21.18.3) | C40 |
| R90 [P1] | Theme importers for other families; WCAG 2.2 AA clamp at import and derivation; `theme check` reports failing pairs; user TOML wins (§21.18.3) | C40 |
| R91 [P1] | Theme set: 25 curated ids (18 dark / 7 light; 6 classic dark, 5 neon, 4 minimal, 7 pastel-touching) chosen on an aesthetic rubric, MIT/Apache only, stars reported not ranked; `muted` derived to ≥ 4.5:1 (§21.18.3) | C42 |
| R92 [P1] | Glyph grammar: a glyph for every datum with a kind or state — timestamps, echo, logs, jobs, processes, session steps, git, results, trees, notifications — one glyph per meaning everywhere (§21.13.3) | C43 |
| R93 [P1] | Glyph safety: no emoji-presentation codepoints, no text-default pictographs that turn emoji, no ZWJ/VS16/keycaps/flags, one codepoint per glyph, EAW-ambiguous assumed narrow; `blocks` tier replaces braille when absent (§21.13.2) | C43 |
| R94 [P0] | Planes: `system`, `user-login` (GUI/session domain), `user-shell` (rc files), `program`, `daemon`, `agent`, `shell`, `session`, and `bin.<name>` definitions (§10.1) | C44, C45 |
| R95 [P0] | Precedence `system → user-login → user-shell → program → daemon → agent|shell → session`; five states (`inherited`, `added`, `amended`, `superseded`, `unset`) each with a source ref; launchd domain and shell shown as separate rows (§10.1–17.2) | C44 |
| R96 [P0] | Any environment is selectable in the view — system, user, program, daemon, shell, each granted agent, session — to inspect and configure (§10.6) | C45 |
| R97 [P0] | Plane view: sidebar of planes + definitions, grouped tree main pane, state marks and previous plane on each row; `Tab`/↑↓/`Enter` flow (§10.6) | C46, C48 |
| R98 [P1] | Edit modal: centred, before ‖ after columns, `● unchanged` / `~ changed` / `✕ unset`, pick-list when the card has `@values`, validation, staged batch saved through the gate; undo/redo (§10.6) | C46, C48 |
| R99 [P0] | Writes: file plan (shell rc managed block, `environment.d`, codex config, agent profile) or consented API (`launchctl setenv` in the `gui/<uid>` domain, LaunchAgent plist); never `/etc`; effective at next `exec` (§10.4) | C45 |
| R100 [P0] | Env as cells: `env.<NAME>`, `env.<NAME>@<plane>`, `@chain`, `@doc`, `@type`, `@values`, `@secret` (§10.3) | C44 |
| R101 [P0] | Per-binary env definitions as discovery cards: curated seed, man ENVIRONMENT, `--help`, host-verified, runtime-observed, inferred; four tiers with the source on every entry (§10.5) | C47 |
| R102 [P1] | `bin.<name>.env.<VAR>` addressable with doc/default/values; "→ set" stages it into a chosen plane (§10.5) | C47 |
| R103 [P0] | Secrets: `@secret` masked everywhere (view, echo, journal, audit); reveal 10 s and audited; env not recommended as a vault (Keychain/libsecret at spawn) (§10.7) | C44 |
| R104 [P2] | Session plane `:let`/`:unlet`, ephemeral, recorded by name only in the session journal (§10.4, §10.7) | C45 |
| R105 [P0] | Licence policy: the licence is a column, never a filter; every candidate stays in the pool; non-permissive and unknown items are noted with their obligations and a mitigation; only bundled-distribution compatibility is hard (§3.3) | C49 |
| R106 [P0] | NL intent is a §8 verb: `?`, `:ask`, `intent.plan/run`; an intent is a cell (`intent.<id>`) registered before anything runs; not a chat, not the default | C50a |
| R107 [P0] | Pipeline: understand → ground → capabilities → plan → dry-run → confirm → execute → verify → report; feasibility is the first duty ("doable on this host by any means") | C50g |
| R108 [P0] | Grounding dictionary: selectors (recent, downloaded, photos, archive, by day, chunks) answered by the graph before any command; the enumeration is shown in the dry-run; date source and timezone are named; provenance is a disjunction of weak signals | C50b |
| R109 [P0] | Capability registry: verbs independent of tools; candidates carry switches/env/dry-run/undo/verify/licence; three-way resolution present / present-usage-unknown (learn) / absent (ensure) | C50c |
| R110 [P0] | Ensure: present tool → on-demand runner → package manager → cannot; dry-run simulation before install; install is a step with consent and uninstall | C50c |
| R111 [P0] | Typed plan: DAG steps with argv arrays, predicates, `dry_run`, `undo`, `idempotency_key`, `compensable`, `depends_on`, `on_fail`; no implicit shell; anchor + CAS re-validation at run | C50d |
| R112 [P0] | Dry-run is both: tool preview where one exists and the engine's own diff (authoritative); the confirmation shows counts, irreversibles, install cost | C50d |
| R113 [P0] | Undo per step and per plan (reverse DAG); `undo: null` forces confirmation; `compensable:false` named | C50d |
| R114 [P0] | Postconditions evaluated against the graph; verification against authoritative counts (library DB, jq -e + row totals, re-hashes); report states checks and assumptions | C50d |
| R115 [P0] | Ask/assume policy for ambiguity; `on_fail` is a fallback branch; ""if that fails, do that instead"" is a plan shape | C50h |
| R116 [P0] | Agent surface: `intent.plan/run/verify/report`, bounded structured evidence, grants decide; MCP ToolAnnotations published; same schema as the user path | C50e |
| R117 [P1] | Transaction `txn.<id>`: states, links intent/plan/jobs/commits/audit/session, `~undo` | C50h |
| R118 [P1] | The intent verb composes with §8 (`intent.plan("…")`), and the plan is a cell (`intent.<id>.plan`) | C50a |
| R119 [P0] | Toolchain model: named layers — system, package, baseline (curated floor), extension families; a toolchain is a cell `toolchain.<id>` with `@layers`, `@pkg`, `@tools`, `@capabilities`, `@ext`, `@lock` (§11.1) | C51 |
| R120 [P0] | Toolchain id grammar `platform[-arch][-distro]-pkgset[-ext[...]]`; canonical arch; `linux-musl`; docker containers are nested toolchains, not a distro (§11.2) | C51 |
| R121 [P1] | Toolchain id is stored as an event, not recomputed; `@lock` holds resolved versions separately (§11.2) | C51 |
| R122 [P0] | Baseline is a curated floor drawn from the tool catalogue; extensions are TOML families declaring `requires` and `provides` (§11.1, §11.3) | C51b |
| R123 [P1] | Capability providers across layers: `capability.<v>.<o>@providers` and `@toolchains` (§11.3) | C51b |
| R124 [P1] | Enabling an extension runs ensure steps, consent and lock; disabling does not uninstall (§11.3) | C51b |
| R125 [P0] | Grounding pipeline: discover → acquire → probe → extract → assert → annotate; a `tool.<bin>` card with the fixed fields (§11.4) | C52 |
| R126 [P0] | Per-field provenance and confidence (`documented`, `verified`, `observed`, `inferred`); deterministic extraction first (man, `--help`, completions, tldr, examples) (§11.4) | C52 |
| R127 [P1] | Artifact records + `toolchain gc` + `toolchain lock`: only program-installed artifacts are removed (§11.6) | C52b |
| R128 [P0] | Learning layer: system layer probed at first start; everything else grown on demand; cards invalidated by version/mtime and re-probed (§11.5) | C52c |
| R129 [P0] | Model is optional and bounded: parse sentence or propose a field; output is a source range sliced from the document; never composes a command (§11.5) | C52d |
| R130 [P1] | System cards carry the baseline they were measured on (BSD/GNU/BusyBox); a step is not reused across baselines; simulate modes and rootless managers recorded (§11.1, §11.3) | C51 |
| R131 [P1] | The toolchain is per uid and stored with the workspace; a session records the id and lock it ran under (§11.2, §11.6) | C51 |
| R132 [P0] | Attach to the native service manager: launchd on macOS, systemd on Linux, OpenRC on Alpine/Gentoo, foreground fallback; one binary (`codex daemon run`) and one verb set (`codex service …`) (§18.1–20.2) | C53 |
| R133 [P0] | Operations install/load/start/status/stop/unload/uninstall/restart/upgrade mapped per manager with exact commands; `--print` shows them before running (§18.2) | C53b |
| R134 [P1] | Modern manager interfaces only (`bootstrap`/`bootout`, `systemctl --user`, `rc-update`); stop is a signal, unload removes; plist change = bootout+bootstrap (§18.2) | C53b |
| R135 [P0] | Supervision: `KeepAlive.SuccessfulExit=false` + throttle, `Restart=on-failure` + `WatchdogSec`, `supervise-daemon`; config/toolchain/index changes never restart the daemon (§18.4) | C53b |
| R136 [P1] | User scope default (LaunchAgent, systemd user unit, ~/.local state); system scope opt-in (`--system`); only the unit is written outside user dirs (§18.3) | C53c |
| R137 [P0] | Update protocol: prepare → drain (60 s default, quiesce with RETRY, checkpoint) → hand off (manager-owned socket or SCM_RIGHTS; notify-reload; write-through-rename) → verify (10 s ready, 5 s health) → commit/rollback, two generations kept (§18.5) | C53c |
| R138 [P0] | Client state never lives in daemon memory; reconnect via `session.resume(id, since)`; staged plans re-validated by plan anchor; client retry ≤ 30 s; one-line client notice (§18.5) | C53c |
| R139 [P0] | Updates never shadow the package manager: package-managed installs update through it; self-update only for self-installed generations; artifacts recorded (§18.5) | C53d |
| R140 [P1] | Job adoption after handoff by pid + txn id (output to journal files, not pipes); artifact accounting incl. old generations, units, caches; `uninstall --purge` (§18.5–20.6) | C53c |
| R141 [P1] | `codex service status --json` object; status line as §21.7.2 | C53b |
| R142 [P0] | Daemon segment in the top bar centre: one line, priority-ordered states over this client's work (blocked, foreground, background, acquiring, queued, others busy, idle) (§21.7.2) | C54 |
| R143 [P1] | Daemon segment counts only our jobs; others appear as `queued (n other)`/`busy` when they delay us; glyph, colour roles, collapse at widths; click/d opens daemon view (§21.7.2) | C54 |
| R144 [P1] | Daemon segment rates: percent 4 Hz, spinner 10 Hz, wait 1 Hz, events otherwise; nothing redraws when idle (§21.7.2) | C54 |
| R145 [P0] | Motion system: what may animate (progress, user-caused transitions, new data); nothing animates at rest; tokens 0/80/120/200/300/600 ms; tick 100 ms (§21.19) | C55 |
| R146 [P1] | Differential rendering mandatory; governor freezes animation on slipped frames; WCAG 2.3.1 flash limits; no full-bar pulses (§21.19) | C55 |
| R147 [P1] | `motion = full | minimal | reduced` with automatic reduced under TERM=dumb/NO_COLOR/non-tty; animations deterministic on a virtual clock in tests (§21.19) | C55 |
| R148 [P0] | `dev` is a registered domain with subdomains (`dev.lang.<id>`, `dev.build`, `dev.db`, `dev.web`, `dev.data`, `dev.docs`, `dev.shell`, `dev.edit`, `dev.files.<type>`, `dev.lsp`, `dev.pkg`) (§12.1–20.2) | C56 |
| R149 [P0] | Domain tree: domain → subdomain → toolset → extension; toolsets are TOML data with `default` and `optional` lists, same shape as an extension family (§12.1) | C56c |
| R150 [P0] | First-need rule: OS development baseline first (xcode-select / build-essential / @c-development / base-devel / build-base / devel_basis), then the whole default toolset of the subdomain; optionals never unprompted (§12.3) | C56 |
| R151 [P0] | Tiers: core (cc, make, python3, shell, git, pkgconf via the OS baseline), preferred (rust, go, node/ts, sql clients), optional (java, c#, ruby, php, swift, kotlin, dart, r, julia, …) (§12.3) | C56 |
| R152 [P1] | Language subdomains carry a fixed toolchain row (compiler, build, package manager, lint, format, LSP, version manager) and the default package manager per ecosystem (uv, pnpm, cargo, go, …) (§12.4) | C56 |
| R153 [P1] | PEP 668: detect `EXTERNALLY-MANAGED`, never delete; answer `uv venv`/`uv run` or `python3 -m venv` (§12.4) | C56 |
| R154 [P1] | `dev.web` default set: html/css tooling, nginx as the de-facto server; `dev.shell`: shellcheck/shfmt; `dev.docs`: markdown tools; `dev.data`: jupyter tooling (§12.9) | C56b |
| R155 [P1] | `dev.lsp` records installed servers and their commands; first-party/third-party and licence per language (§12.4) | C56e |
| R156 [P1] | `dev.edit.user` (editors) vs `dev.edit.agent` (non-interactive transforms with dry-run + undo); agent path never requires an editor (§12.8) | C57c |
| R157 [P0] | Coverage rule: default sets ≥ 60% of the declared population, catalogue + optionals ≥ 90%; defaults are CLI < 100 MB, permissive, no daemon/login (§12.3, §12.9) | C56c |
| R158 [P0] | `fs` owns bytes; `dev.files.<type>` owns structure as a view over the fs node, offered only when its toolset is enabled; five-line boundary rule (§12.5) | C57 |
| R159 [P0] | `container` is a root domain: runtimes, images, ps, compose, build, limits; its operations go through the write gate (§12.7) | C57b |
| R160 [P1] | `dev.db` first query installs the whole default set (sqlite3, postgres client, duckdb); mysql/redis/mongo are optionals (§12.6) | C57d |
| R161 [P0] | File-type universe: IANA, shared-mime-info, macOS UTIs, libmagic, mime.types tables, mime-db, linguist merged into one `type.<mime>` record with provenance per field (§13.2) | C58 |
| R162 [P0] | Mergebility: union of extension tables with collisions kept; gaps covered by our own rules (Dockerfile by filename, `.db-wal` by magic `377f0682`, Parquet by magic `PAR1`) (§13.2–21.3) | C58 |
| R163 [P0] | Recognition order magic → UTI/OS type → extension → unknown; each match records its source and confidence; disagreement reported; unknown stays `application/octet-stream` + observed magic (§13.3) | C58 |
| R164 [P1] | `type."<path>"` cell `{mime, uti, language, confidence, by}`; `type.<mime>` joins to language, `dev.files.<type>` view, tools and capabilities (§13.4) | C58 |
| R165 [P0] | Package catalogues ingested per manager: Homebrew formula/cask JSON, nixpkgs meta, Debian Packages/Sources, Arch sync db + AUR, Alpine APKINDEX, Fedora repodata, openSUSE, Gentoo → `pkg.<mgr>.catalog.<name>` with fixed fields (§13.5) | C59b |
| R166 [P0] | Each catalogue record carries provenance, manager, version, summary, description, homepage, licence[], deps[], main_program, files?, deprecated, popularity{}, categories[], tags[] (§13.5) | C59b |
| R167 [P0] | Popularity as a dated, sourced field, normalised within its ecosystem; caveats recorded (brew counts operations, popcon lags, pkgstats opt-in, nix none) (§13.6) | C59c |
| R168 [P0] | Candidate ranking for a capability: fit 0.45, popularity 0.20, maintenance 0.15, licence 0.10, size 0.10; pros/cons shown in the plan; the user need not know the tool exists (§13.6) | C59c |
| R169 [P1] | Classification: each catalogue package annotated with intent categories from the capability vocabulary, specialisation path, evidence kept (§13.7) | C59c |
| R170 [P0] | Nix as declarative resource when present: meta (description, longDescription, licence, mainProgram, outputs, position), `nix eval` sweep as a background job (14.5 s warm), nix-index lazily, options (NixOS/HM/darwin) as config knowledge with a module parser step (§13.8) | C60 |
| R171 [P0] | Nix counter-offer: once, consented, reversible (Determinate receipt + uninstall), footprint stated (256 MB base, +342 MB/nixpkgs tree), recorded as artifact; decline leaves all else working (§13.8) | C60 |
| R172 [P0] | Execution contract between frontends and the daemon: envelope with fixed fields (`id`, `idem_key`, `from`, `on_behalf_of`, `session`, `mode`, `priority`, `deadline`, `wait`, `nodes`, `postconditions`, `rollback`, `satisfiable`, `report`, `secrets`, `annotations`) (§16.2) | C61 |
| R173 [P0] | Modes: `dry-run` · `check` · `apply` × `silent` · `report` · `verbose`; `wait`: `return` · `stream` · `detach`; `schedule` for later (§16.2, §16.5) | C61d |
| R174 [P1] | The client resolves and previews; the daemon arbitrates, executes and records (§16.1) | C61 |
| R175 [P0] | Arbitration: priority classes, write-set leases with TTL, conflict → `queued (blocked by id)`, dedupe on `idem_key`, re-validation (stale), cancellation; presentation fields `blocking_key`, `holder`, `lease_remaining`, `queue_position` (§16.6) | C61b |
| R176 [P0] | Node kinds: `cell`, `tool`, `expr`, `contract` (nested), `condition`, `iterate`, `parallel`, `sequence`, `wait`, `assert`, `report`, `ask`; shared attributes (`id`, `when`, `timeout`, `retries`, `on_fail`, `depends_on`, `evidence`, `postcondition`, `undo`) (§16.3) | C61c |
| R177 [P0] | Result chain: same shape as contract, per-node `state` incl. `uncertain`, `out`, `evidence`, `attempts`, `duration_ms`, `error`, `postcondition`, `undo`, `stdout` when verbose; `child_chains`; streamed when `wait:stream` (§16.8) | C61c |
| R178 [P1] | Nix: upstream NixOS installer (receipted nix-installer preferred, scripted = manual undo); existing install detected, never touched; home-manager/nix-darwin options ingested with `writes[]` (file/default/command/plist) when present; nix-darwin owns Nix when `nix.enable` (§13.8) | C62 |
| R179 [P0] | Top-down grounding: sentence → chain skeleton with slots; kinds (`enum`, `path`, `glob`, `type`, `date`, `filter`, `number/math`, `tool`, `lang`, `chain`, `condition`, `env`, `arg/switch`, `choice`) (§14.2–23.3) | C63 |
| R180 [P0] | Constraints: specificity per op, deny sets for paths (`/bin`, `/usr/bin`, `/etc`, …), inheritance union from the graph (`TERM`, `ENV`, proxies), uniqueness over parse ∧ type ∧ safety ∧ domain with provenance ≠ inferred and read-only effect (§14.4) | C63 |
| R181 [P0] | Slot UI: ghost text (Enter never accepts it), popup with ≤5 candidates and counter, nested slots, dry-run preview, `Esc` steps back, `?` escape hatch, `Ctrl+E` raw (§14.5) | C63 |
| R182 [P1] | Candidate index from the graph (fs, ctx.history, type.*, capability providers, catalogues, planes, tool cards); pure and cached; ranked `match × provenance × context × fit` (§14.6) | C63 |
| R183 [P1] | Never resolve a denied path, never fill from a catalogue without showing the ensure step, never pick silently between two, never treat grammar as a slot (§14.4, §14.8) | C63 |
| R184 [P0] | `net` root domain: interfaces, links, routes, dns, listeners, conns, proc, proxy, firewall, neigh/dhcp, wifi, host, addr.public (opt-in), probe, reconfig writes; privileges declared; partial cells marked (§14.7, §7.5) | C64 |
| R185 [P1] | Linux sources without JSON (`ip route` text, `ss`, `nmcli`); macOS: lsof primary (netstat has no TCP table on 27.3), `airport -I` absent, SPAirPortDataType off the prompt path (§14.7) | C64 |
| R186 [P0] | Intermediate response: `resolved[]`, `alternatives[]`, `open_slots[]`, `partial`, `next[]`, stable per graph epoch; nothing executed; no open slot filled by the daemon (§16.12) | C66 |
| R187 [P0] | Detached dispatch: `wait: detach` returns `contract_id`; jobs belong to the daemon; exit/reconnect never kills or re-sends; `contract.watch(id, since)` resumes (§16.12) | C65 |
| R188 [P1] | Flag parsing at index time: one-off background pass over installed binaries per toolchain; re-index on install; cards reused (§11.4) | C70 |
| R189 [P1] | Build-time seeding may use capable models (8–12 GB budget) and container images of the main distro families to read their indexes natively (§13.1) | C73 |
| R190 [P1] | Seeds carry curated default sets and extension families; runtime refresh is a delta (§13.1) | C73 |
| R191 [P0] | `sys` root domain: os, kernel, hw (cpu/mem/gpu), displays, storage, volumes, usb, pci, fonts, extensions/kexts, power, thermals, nvram, locale/tz; same shape on both platforms; expensive sources cached with TTL and `@stale` (§7.13) | C75 |
| R192 [P1] | `config.defaults.<domain>.<key>` on macOS: read `defaults export`, write `defaults write`, managed domains read-only, provenance `defaults` vs `file` (§7.13, §10.4) | C72 |
| R193 [P0] | Agent token and grants persist across daemon restart, upgrade, lost connection and client restart; handshake is not repeated on reconnect; re-auth only on unknown/expired/revoked token (§19.2) | C77 |
| R194 [P1] | Three-way rollback: revert our change across the file and keep edits made by others since; conflict on the same hunk → `E_CONFLICT` with the hunk shown (§24.6) | C81 |
| R195 [P0] | nixpkgs is the base catalogue: full attr seed per pinned rev, per-platform mask, refresh on rev change; native overlay for gaps; Repology id as a join hint, not a key (§13.8) | Q93 |
| R196 [P1] | Model stack in three tiers (200 MB / 700 MB / 1.5 GB), models as own ONNX entries where fastembed lacks them; seed embeddings are build-time (§25.6) | V278–V285 |
| R197 [P1] | Build-time classification via fine-tune or embedding-kNN over a labelled seed, not zero-shot (§13.7) | V284 |
| R198 [P0] | `sys` is the root domain; the tree is one taxonomy across macOS and Linux — same id, same shape, platform-only cells marked, missing attributes `unknown` with `@why` (§7.14) | C82 |
| R199 [P0] | `sys` is populated at initialisation: an identity/static snapshot pass, then watchers/pollers for the dynamic half (power, thermals, load, mounts, interfaces) (§7.14) | C82 |
| R200 [P1] | Names are the nouns of the machine, not of the tools; platform extras live in `@extra`; `sys.capabilities` and other derived cells are declared (§7.14 rule 2, 6) | C82 |
| R201 [P1] | Extensions attach below a `sys` branch; renaming or moving a published id is a breaking change with a decision (§7.14 rule 4, 5) | C82 |
| R202 [P1] | The document is organised in four parts (conception, architecture, system end to end, implementation and algorithms) plus Annexes A–K; nothing is dropped in the edition move (§8 of Annex G) | C83 |
| R203 [P1] | Core-function elaboration: the core-ideas chapter (§5), the twelve-stage chain walk (§20.1), the semantics/fusion/model pipeline (§26), chain synthesis and resolution algorithms (§27), the scheduler (§28), implementation notes (§29) | C84 |
| R204 [P1] | The `sys` leaf list is Annex L (~90 leaves, ~150 cells, ceiling 200); §7.14 names are the published ids, the mapping is in L.5 (§7.14, Annex L) | Q94 |
| R205 [P1] | `recall` reports calibrated score bands (strong ≥0.8, plausible 0.5–0.8, weak <0.5); capability labels are retrieved, reranked and schema-checked before a node exists (§26.13) | C86 |
| R206 [P0] | The parser slices slot values from spans; a value is traceable to characters (§27.15 item 1) | C86 |
| R207 [P0] | A `PlanKey` (intent, normalised slots, card versions) + graph anchor gates a cache hit; mismatch re-grounds (§27.15 item 4) | C86 |
| R208 [P1] | Ambiguity taxonomy with a policy per class (referential, lexical, scope, temporal, tool-choice, value, intent) (§27.15 item 6) | C86 |
| R209 [P0] | Multi-witness verification for destructive actions and a no-undeclared-effects check (§27.15 item 7) | C86 |
| R210 [P1] | Provenance export: PROV-O mapping and OpenLineage RunEvent facets per transaction (§27.15 item 9) | C86 |
| R211 [P1] | Cost model per step with critical path and a pre-confirm budget; `assumed[]` structured (§27.15 item 5) | C86 |
| R212 [P1] | Slot aliases with provenance, order exact → normalised → alias → prefix → fuzzy → embedding → ask (§26, §27.4) | C86 |


## Annex C — Non-functional requirements

> **In brief** — *Concept:* the non-functional requirements in prose: the qualities the system must have beyond function · *Basis:* probes from the research annexes; the numeric budgets live in §I · *Stance:* each NFR is measurable and cites the bench that would show it · *Implementation:* NFR1–NFR64, the newest from the grounding, plane, motion and contract rounds · *Edges:* this chapter has not been reviewed; its numbers are inherited from host measurements

Budgets are stated with the point at which they are measured, because a latency number without a
measurement point is decoration.

| ID | Requirement | Target | Measured at |
|---|---|---|---|
| NFR1 | Cold start | daemon: skeleton answering `resolve env.PATH` in ≤ 80 ms p50 · CLI one-shot `get env.PATH` ≤ 25 ms wall | process start → first response |
| NFR2 | Read latency | cached `@value` ≤ 1 ms p50 · first parse of a 50-line config ≤ 5 ms | inside daemon, after warm-up |
| NFR3 | Write latency | ack ≤ 5 ms p99 · disk commit ≤ 250 ms p99 (typical 30–60 ms) | ack = tool reply; commit = rename complete |
| NFR4 | Offline | every feature works with no network except the opt-in package-description fetch (D9), which is off by default in a sandboxed config | air-gapped run of the test suite |
| NFR5 | Footprint at idle | private RSS ≤ 60 MB (index pages mapped, not resident); no model session held when idle > 30 s | 5 min after last query |
| NFR6 | Disk | model ≤ 200 MB (jina code q ≈ 162 MB, V22); reranker optional and separate (≈ 1.1 GB fp32 — hence optional); index ≤ 250 MB at 300k nodes | `du` of the cache dir |
| NFR7 | Privacy | no config value, env value or path leaves the machine unless the user enables the description fetch; secrets never enter the index, the audit log or a preview (V56, §19.5) | grep of index/audit artefacts for planted secrets |
| NFR8 | Portability | macOS arm64/x86_64, Linux x86_64/aarch64; one static binary per platform; no Python/JVM/Node at runtime | CI matrix |
| NFR9 | Distribution | single binary; subcommands `daemon`, `mcp`, `tui`; no config file required to start | fresh-machine run |
| NFR10 | Safety | no write that corrupts a file, no write we could not parse, no blind overwrite, refusal instead of guessing | property tests P1–P5 (§J) |
| NFR11 | Bounded work | every enumeration has a depth and entry cap (default depth 6, 5,000 entries per directory) and reports truncation; no unbounded recursive scan of `$HOME` | code review + a synthetic 1M-entry tree |
| NFR12 | Determinism | same query + same epoch → same answer bytes; wildcard fan-out ordered by path; recall ordered by fused rank then path | repeat-run equality test |
| NFR13 | Endpoint-side composition (C5) | a value op over a 100k-item set costs no per-item round trip: filter/sort/take on 100k rows at the endpoint ≤ 100 ms p50, after one stream; pages of 500 | endpoint bench against a 100k listing |
| NFR14 | Lite model (C14) | `lite` tier RSS ≤ 300 MB and disk ≤ 300 MB; `full` tier is uncapped by policy but must still load lazily | RSS after first query, per tier |
| NFR15 | Session isolation (C4) | a session of uid A cannot read, list, recall or mutate any path of uid B: 0 leaks over the adversarial suite | test: two uids, planted file in B's home |
| NFR16 | Supported configurations | the matrix of §I.4 is what CI runs; a configuration not in the matrix is "works if it works", not supported | CI matrix |
| NFR17 | Workspace responsiveness (C18, C22) | input → echo ≤ 16 ms p95 while a host pane streams; full redraw of 200×50 ≤ 4 ms; idle: no frame loop, ≤ 1% CPU, tick wakes only | test rig with a synthetic 60 Hz pty producer | 
| NFR18 | Host pane overhead (C17) | keystroke → child write ≤ 2 ms p95; pty parse + render ≤ 8 ms p95 per frame; startup overhead over running the tool in a bare terminal ≤ 150 ms; emulator model ≤ 4 MB per pane at 2,000 lines of scrollback | bench, 80×24 and 200×50 panes |
| NFR19 | Bar budget (C20) | a bar refresh ≤ 2 ms p95 amortised, no segment blocks the UI thread > 50 ms; every segment's worst-case cost stated in its registry entry | bench at 1 s tick with the default segments, 10k-file repo |
| NFR20 | Find modal (C21) | keystroke → first results ≤ 30 ms p95 over 300k index entries; no typing stall on a cold index (results stream per section) | bench with the 300k fixture |
| NFR21 | Colour fidelity (C22) | every screen is usable with 16 colours (meaning never carried by colour alone); truecolor → 256 → 16 degradation is automatic | golden tests at the three depths |
| NFR22 | Restore after handover (C17) | the terminal is left in a valid state after any exit path: normal exit, child killed, our process panicked, our process received SIGTERM | scripted kill at each stage, then `stty sane` check and a fresh TUI start |
| NFR23 | Journal append (C24) | step → memory ≤ 200 µs p95; batch flush ≤ 250 ms after a step; no fsync on the interactive path except at commit and close | bench with a 1 kHz step generator |
| NFR24 | Journal crash (C25) | at most the last batch (≤ 250 ms of non-commit steps) lost; the readable prefix is always valid JSONL; recovery is deterministic | SIGKILL at random points; `session check` reports one truncation |
| NFR25 | Journal query (C26) | card read ≤ 1 ms per file; 10k cards filtered ≤ 100 ms warm; a 1k-step session loads ≤ 90 ms | fixture of 10k sessions |
| NFR26 | Journal size (C25) | card ≤ 8 KiB fixed; a 1k-step session ≤ 1 MB of JSONL typical | size of the fixture sessions |
| NFR27 | Metric sampling (C32) | ≤ 1% CPU at 1 Hz for the default set; zero samples when no widget or segment reads the series | idle vs widget-open measurement |
| NFR28 | Bars after C28 | bar redraw with the new segments stays ≤ 2 ms p95 amortised (extends NFR19) | bench with the default layout |
| NFR29 | Session memory (C24) | a closed session is evicted by LRU; working set capped at 200 MB by default | 10 sessions loaded, then a new query |
| NFR30 | Depth compositing (C33) | with a scrim and gradients on, a 200×60 truecolour frame stays ≤ 4 ms p95; gradient ramps recomputed on resize/theme change, not per frame | frame-time bench, full screen |
| NFR31 | Pointer (C36) | hit-test ≤ 50 µs over the hit list; a click's focus change is visible in the next frame; never enables `?1003h` any-motion reporting | input bench + escape-sequence capture |
| NFR32 | Fonts (C39) | embedded font payload ≤ 16 MB compressed; no font bytes are written unless `fonts install` runs; tier resolution ≤ 5 ms at startup | binary size check; strace-style write audit |
| NFR33 | Theme query (C36, C40) | the OSC 4/10/11 probe is non-blocking with a ≤ 150 ms fence, skipped on a non-TTY; the UI never waits on it to draw | startup trace on kitty/iTerm2/tmux/Terminal.app |
| NFR34 | Plane view (C46) | opening the view with 200 variables ≤ 50 ms; resolving one variable's chain ≤ 1 ms; a staged edit reflected in the tree in the next frame | bench on a 200-var environment |
| NFR35 | Env discovery (C47) | card lookup ≤ 20 ms warm; no `strings` scan or man parse at startup; a `strings` scan is capped (default 32 MB) and opt-in | cold-start trace; card index benchmark |
| NFR36 | Env secrets (C44) | no secret value appears in the session journal, the audit log, the echo or any log line; reveal ≤ 10 s | grep of a session that used a secret; audit inspection |
| NFR37 | Env writes (C45) | `launchctl` is called only after explicit consent; no write ever targets `/etc`; a failed write leaves the previous value and says so | audit log review; fault injection |
| NFR38 | Intent planning (C50) | `intent.plan` for ≤ 10k enumerated items, without any model call, ≤ 500 ms p95; the model, if used, only parses text | bench on a 10k-file fixture |
| NFR39 | Intent evidence (C50e) | an agent-visible enumeration is ≤ 20 items and ≤ 4 KB by default, pageable via `intent.<id>.items`; no file contents in evidence | token count of a plan response |
| NFR40 | Intent verification (C50d) | count/predicate checks over the enumerated set ≤ 100 ms; a failing postcondition stops the DAG before the next step | bench with 10k items |
| NFR41 | Capability probe (C50c) | `command -v` + `--version` + `man -w` per candidate ≤ 100 ms; an on-demand runner is budgeted ≤ 2 s cold, else install | probe timing; runner measurement |
| NFR42 | Intent consent (C50d) | no `ensure` install and no destructive step without confirmation (a human or an agent grant); `stale` plans never run | audit log; fault injection |
| NFR43 | Toolchain (C51) | id resolution ≤ 5 ms; capability→providers lookup ≤ 20 ms warm | bench on a 100-capability registry |
| NFR44 | Grounding a tool (C52) | probe (version + `--help` + man + completions) ≤ 500 ms p95 per tool; asserting the card ≤ 50 ms; no network unless install | bench on 20 tools |
| NFR45 | First start (C52c) | system-layer probing runs in the background, ≤ 2 s for the baseline set, never blocks the prompt | startup trace |
| NFR46 | Optional model (C52d) | never on the startup path; ≤ 2 GB resident; only invoked when the grammar parser fails or a field is missing; the graph is correct without it | run with model disabled; schema validation |
| NFR47 | Service install/status (C53) | `codex service status` ≤ 200 ms (one manager query, cached); `install --print` ≤ 50 ms | bench |
| NFR48 | Daemon handoff (C53c) | drain ≤ 60 s default; ready ≤ 10 s; health ≤ 5 s; client reconnect ≤ 30 s; job output never lost (journal file) | fault injection at each step |
| NFR49 | Daemon segment (C54) | 4 Hz percent, 10 Hz spinner, 1 Hz wait; ≤ 1 redraw/frame diff; zero redraws when idle | frame counter; CPU sample |
| NFR50 | Motion (C55) | every animation completes within its token (≤ 600 ms); reduced mode produces identical information; no flash > 3 Hz | snapshot tests on a virtual clock |
| NFR51 | Rendering (C55) | a diff frame ≤ 4 KB; full repaint only on resize; governor degrades animation if frame budget > 16 ms | probe measurement (61 B one-cell diff) |
| NFR52 | Update safety (C53c) | no interrupted job, no lost staged plan, rollback ≤ 30 s | chaos test killing the new generation |
| NFR53 | Subdomain toolset (C56a) | a default toolset plan is produced ≤ 200 ms from the TOML seed; install commands shown with size before consent | seed parse + install dry-run timing |
| NFR54 | Dev detection (C56a) | OS baseline presence detected in ≤ 50 ms (`xcode-select -p`, `cc --version`, `dpkg -s`); cached per toolchain id | bench |
| NFR55 | Dev cells (C56c) | `dev.lang.<id>.version` ≤ 20 ms warm (cached from the tool card §11.4); `dev.files` views parse ≤ 100 ms per MB | bench |
| NFR56 | Toolset install (C56) | consent screen lists every package, size and licence; install is one job; timeout 600 s per tool | audit log |
| NFR57 | Type recognition (C58) | `type."<path>"` ≤ 5 ms warm, ≤ 30 ms cold (magic first 4 KB only); `lsregister -dump` parsed once per session (4.3 s), never per file | bench on 1,000 files |
| NFR58 | Seed size (C58) | compiled type seed ≤ 2 MB; catalogue schema + seeds ≤ 5 MB; full Homebrew/nixpkgs dumps live in cache, evictable | build artifact size |
| NFR59 | Catalogue refresh (C59) | per-manager refresh ≤ 60 s p95 (Homebrew formula.json 32.9 MB, nixpkgs sweep 15 s); background job, incremental | bench |
| NFR60 | Nix sweep (C60) | full meta sweep ≤ 30 s warm, ≤ 15 MB memory for the record dump; never on the prompt path | bench |
| NFR61 | Contract validation (C61) | schema validation ≤ 5 ms per 100 nodes; a contract is rejected before queueing if invalid | bench |
| NFR62 | Arbitration (C61b) | conflict check ≤ 1 ms per node against active write sets; queue position visible ≤ 100 ms | bench |
| NFR63 | Slot suggestion (C63) | candidate list for a slot ≤ 30 ms p95 from cache, ≤ 200 ms cold; popup ≤ 5 candidates | bench on 100k-entry fs fixture |
| NFR64 | Result delivery (C61) | streamed events at ≤ 10 Hz; full chain in the txn ≤ 1 MB; evidence ≤ 4 KB per node by default | bench |


## Annex D — Milestones

> **In brief** — *Concept:* the order in which the system is built: milestones from the source's phases to the newest (M8.5), each with its acceptance condition · *Basis:* the source's phased plan; the review rounds' additions · *Stance:* each milestone closes a set of requirement IDs and has a way to see it working · *Implementation:* milestone acceptance is stated as observable behaviour, not as code written · *Edges:* M5.7 onwards are the feature rounds' milestones; M8.5 (contract and top-down) is the newest

Weeks are relative, assume one experienced Rust developer, and are proposals — the exit criterion
is the real gate, the week is the estimate.

| M | Name | Work | Exit criterion | Weeks | Requirements closed |
|---|---|---|---|---|---|
| M0 | Addressable core | `codex-proto`, `codex-graph`, resolvers for `env`/`fs`/`bin`, CLI `get`/`tree` | `codex get env.PATH --json` and `codex tree fs.~ --depth 2` on macOS and Linux in ≤ 80 ms cold; grammar parser fuzzed | 2 | R1, R2, R3 (files only), R10, R14, R28 |
| M1 | Write path | fish/JSON/TOML adapters, planner with anchors, committer (metadata copy, CAS), snapshots, `@prev`, rollback, `--dry-run` | P1–P6, P10 pass on the fixture corpus; bench numbers in `benches/`; a fish `PATH` edit preserves every comment | 3 | R6, R8, R9, R12 (file side) |
| M2 | Discovery (lexical + fuzzy) | tantivy schema + index, path dictionary + nucleo, `recall` CLI, redaction pass, card shape | 250-query set: lexical ≥ its gate, fuzzy ≥ its gate; planted secrets absent (P8) | 3 | R18 (names), R25 (two of three tiers), R27 |
| M3 | Semantic tier | embedder runtime (jina v2 base code, lazy load/unload), 1-bit sidecar + int8 rescore, RRF, `E_INDEX_VERSION` gate, blue-green rebuild | hybrid beats BM25-only by the pre-stated margin on the semantic subset; hybrid p50 ≤ 90 ms warm; idle RSS ≤ 60 MB | 3 | R20, R25, R30 |
| M4 | Agent surface | `rmcp` stdio bridge, grants, audit, `dry_run`+confirm tokens, subscriptions, `status` | Hermes Agent can resolve, recall and mutate a fish path end-to-end with one call each; a write outside the grant is refused with `E_GRANT_DENIED` | 2 | R19, R21, G2 |
| M5 | Machine coverage | zsh/bash adapters, `pkg` (brew/apt/nix) with metadata ingestion, shells + endpoints, provider table, TUI 3-pane | `shell.default`/`pkg.default` correct on this Mac and a Debian box; `pkg.search` answers with a named source; TUI usable for a real edit session | 4 | R13, R15, R16, R17, R22, R24, R26 |
| M6 | Routines and polish | jobs as nodes, cron, reranker behind a flag, seed build, `codex-elevated` | a job fires, updates `@last_run`, and its result is in the audit log; seed builds reproducibly in CI | 3 | R23, R29 |
| **M5.5** (v0.3) | Workspace | pane tree + layers + key map + focus/resize; **host pane relay** (`portable-pty` + emulator model rendered in a pane) with handover fallback; micro-pane engine + 5 built-in triggers; two bars from the segment registry; find modal (3 sections, dot narrowing, preview); theme tokens + 2 built-ins; job rows + sheet | `lazygit` runs in a pane, resizes, exits clean, restores; `Ctrl+F` finds `rg` → dots → edits `[ripgrep]` config inline and commits through the gate; a new listener spawns its ports micro-pane within 1 s; idle ≤ 1% CPU; NFR17–NFR21 pass | 5 | R44–R56 |
| **M5.7** (v0.4) | Journal, bars, glyphs, metrics | session writer (steps, 8 KiB card, footer), catalog, preamble query, find 4th section, echo, glyph/border tokens, `@hist` rings + 3 metric widgets | a 200-step session replays from its card alone; `Ctrl+F` finds it from `fish`; a SIGKILL mid-session leaves a readable prefix; the cpu widget at 1 Hz costs < 1%; the ASCII profile renders every screen | 4 | R57–R75 |
| **M5.5b** (v0.5) | Depth, pointer, fonts, themes | layer compositor with scrim; gradients; view strip; mouse reporting + hit list; glyph tiers + `:glyphs test`; font set + `fonts install`; six themes + `theme = terminal` | a modal visibly dims the grid but not the bars; foreground job dims the grid for >100 ms; click raises a floating job pane; every tab reachable by Alt+digit; `:glyphs test` switches tier; `theme = terminal` matches an iTerm2/kitty session; WCAG check passes | 3 | R76–R90 |
| **M5.9** (v0.6) | Planes, glyph grammar, themes 25 | plane model + view (sidebar/tree/edit modal), env cells with chains, write mechanisms with consent, per-binary env discovery cards, glyph grammar + safety bans, 25-theme set + derived muted | `env.TMPDIR@chain` shows the 4-row chain incl. user-login vs user-shell; editing a program-plane value stages and saves through the gate; an agent's env is one sidebar row; `bin.rg.env` resolves with its tier; `:glyphs test` catches Menlo's missing braille; `theme check` passes for all 25 | 4 | R91–R104 |
| **M6.5** (v0.7) | Intent compiler | intent parser + grounding dictionary; capability registry + ensure; typed plan + dry-run + undo; verification + report; `intent.plan/run` for agents; txn record; licence policy | the photo and csv intents produce plans whose dry-run names every enumerated item set; a missing `jq` becomes an `ensure` step; a Photos import verifies against the library count; an agent gets a plan in one call with ≤ 20 items of evidence; undo reverses the DAG | 5 | R105–R118 |
| **M6.7** (v0.8) | Toolchains and grounding | toolchain grammar + id + lock; baseline + extension families; capability providers; grounding pipeline (man/help/completions → tool card); learning layer (seed + on-demand); artifact registry + gc | `toolchain.use darwin-arm64-brew+nix` resolves and lists capabilities; enabling `ext[data]` installs `mlr` via nix and grounds it from its man page; a tool card has confidence per field; `toolchain gc` lists exactly what this program installed; no model needed to plan | 5 | R119–R131 |
| **M7.0** (v0.9) | Service attachment and motion | `codex service` verb set for launchd/systemd/OpenRC + foreground; unit templates; install scopes; supervision; update handoff with drain/verify/rollback; client resume; daemon segment; motion tokens + reduced mode | install on a macOS host and a systemd VM; upgrade under a running job with no lost output; session survives the restart; daemon segment shows only own work; reduced motion snapshot matches | 5 | R132–R147 |
| **M7.5** (v0.10) | Dev domain | dev/container registered; subdomain seeds (default + optional); OS baselines; dev.lang toolchain rows; dev.files views; dev.db default set; dev.lsp; extension families; intent/capability routing through dev.* | a first SQL query installs the dev.db default set; `dev.files.md."README.md".headings` resolves; `container.docker.ps` lists containers; `ext[data]` enables dev.data + dev.db; no model needed | 5 | R148–R160 |
| **M8.0** (v0.11) | Knowledge seeds: type universe + catalogues | merged type record from IANA/mime-db/linguist + host sources; recognition cell; catalogue ingest for brew/nix/debian/arch/alpine; popularity + ranking; classification; Nix sweep + option knowledge; Nix counter-offer | `type."x.ts"` reports two candidates; a dupe-finder query returns ranked candidates with pros/cons; Homebrew catalogue answers without network after refresh; nix meta sweep job finishes in < 30 s; declining Nix leaves everything working | 5 | R161–R171 |
| **M8.5** (v0.12) | Contract and top-down resolution | envelope + nodes + result chain; arbitration with leases; slot resolver with constraints; TUI ghost/popup; net.* cells | a contract with nested conditional/iterate/parallel runs and returns the chain; a blocked contract shows holder and lease; an ambiguous slot shows 2/5 candidates and Enter never accepts ghost; `/usr/bin` never offered; `net.listeners` marked partial unprivileged | 5 | R172–R185 |
| **M1.5** (v0.2, review round 1) | Language core | `codex-lang` parser + evaluator, `let`/`fn`/`if`/`for`/`match`, functions as nodes, `fn.user.*`, `codex run`, L0–L1 | a 20-line script sorts a listing by size, filters with a regex, writes a value through the gate; `fn.user.*` visible to recall | 3 | R31, R32, R34, R42 |
| **M2.5** (v0.2) | Layers, components, context, switches | `@layers` + pair table, `comp.*` recipes, `ctx.*` (cwd/aliases/history), `@switches` derivation for the top 30 binaries | `comp.fish` reports its six surfaces on this machine; `shell.default@layers` names zsh and fish; `bin.rg(..., glob=…)` refuses a wrong type before spawn | 4 | R33, R35, R36, R37 |

Why this order, in one paragraph: the write path (M1) is ordered early even though its visible
payoff is smaller than discovery, because it is the only subsystem that can destroy data *and*
because it constrains the node model (anchors, base hashes, provenance, per-node history) that
M2–M4 would otherwise hard-code without it. The agent surface (M4) comes after discovery's two
cheap tiers because an agent with no recall is back to guessing names; the semantic tier (M3) comes
before it because "pick and choose" is the stated requirement. **What would change the order:** if
the first user of the system is a human exploring (not an agent editing), M4 can move behind M5 and
M1 can wait; the node model only needs `base_hash` from M0 regardless.


## Annex F — Open questions

> **In brief** — *Concept:* the open questions, Q1–Q92: each with the candidates considered and what would settle it · *Basis:* every round; the unresolved comments · *Stance:* an open question is written with its options, so answering it is a pick, not a debate · *Implementation:* Q41 (second configuration view) is the oldest open item in the UI area · *Edges:* the forced defaults in §1.11 are suggestions, not decisions

Each carries a default so the document is usable while the question is open. "Decides" is who can
close it.

| ID | Question | Default in v0.1 | Decides |
|---|---|---|---|
| Q1 | Captured binary or native implementation? (raised T3, never answered) | both, chosen per item (D6) | user |
| Q2 | Is the invented surface acceptable, or should it stay path-only and embed an engine? | path + verbs; Rhai later (D2) | user |
| Q3 | Which formats are in v0.1? (asked twice in T4, never answered) | wave 1: fish, JSON, TOML, plist (read), CSV (read), dotenv, INI; wave 2: zsh/bash, YAML (read) | user |
| Q4 | On-the-fly vs lazy capture of package descriptions (his own hedge, T5) | two-stage; descriptions are an explicit fetch (D9) | user |
| Q5 | Naming. `codex` is taken on crates.io (Typst's Unicode-notation crate) and `openai/codex` exists; `codex-engine` is free | working name `codex-engine`, no rename now; settle before any public release | user |
| Q6 | Auto-generated `@desc` as default, or authored only? | generated, marked `@desc_origin = "generated"`, authored overrides | user |
| Q7 | Does an agent write need confirmation each time, or is a write-scoped grant enough? | grant = write inside roots; confirm only outside roots / `--detach` | user |
| Q8 | Reranker: on, off, or optional? (it costs 1.1 GB, V22) | optional, off by default, behind a flag and a measured gate | user + measurement |
| Q9 | Journal pending writes for crash durability? | no journal in v1; flush on idle and on shutdown | user |
| Q10 | Expose `exec` at all in v1? (widest surface) | yes, per-grant allowlist, argv only (D15) | user |
| Q11 | Job body syntax | verb sequences, no control flow (D2) | user |
| Q12 | TUI at v0.1 or REPL first? | REPL/CLI first; TUI at M5 | user |
| Q13 | What is the cap on `semantic_coverage` before recall answers "semantic not ready"? | 60% of tier-2 nodes, configurable | implementer |
| Q14 | Does the daemon ever index `/etc` by default, or only on request? | read lazily, embed only on request (privacy of system config is lower, but volume is high) | user |
| Q15 | How many components get an authored recipe in the seed, and chosen by what? | top ~150 by install popularity of the manager in use, plus every shell, editor and terminal multiplexer; the long tail is served by convention (§7.9) | user |
| Q16 | Which shell-compatibility level is the v1 promise? | L1 (§8.7); L2 is a roadmap item, L3 is explicitly not promised | user |
| Q17 | Which tier is the default on a machine that could run either? | `full` if the machine has ≥ 16 GB RAM and the model was already cached, else `lite`; always the user's explicit choice in `config.toml` | user |
| Q18 | Does `machine` mode (§6.2) ship in v1 or after `personal` is usable? | `personal` first (it is the whole product for one user); `machine` mode's socket, worker and broker paths are built at M6 but not the default | user |
| Q19 | Which pane-focus keys can be promised across terminals? Some terminals consume the chords before the program sees them: macOS Mission Control owns `Ctrl+arrows`, Terminal.app's Option is not Meta by default, kitty defaults `macos_option_as_alt = no`, VS Code catches `Ctrl+F`/`Ctrl+P` | `Alt+hjkl` is primary, `Ctrl+arrows` an alias delivered only when the probe sees it; a startup probe offers the `Ctrl+b` prefix preset when it does not; `Ctrl+g` lock is always available; a `tmux` preset ships for muscle memory | user |
| Q20 | Which tools are hosted as programs and which get native panes? | host: interactive tools whose value *is* their UI (`lazygit`, `yazi`, `broot`, `htop`, `btop`, `ncdu`, `fresh`, `tig`, `gitui`, `hunk`); native: anything that is a projection of cells (listings, tables, diffs of pending writes, recall cards) | user |
| Q21 | Are micro-panes on by default? | on, with three at most, never focused, dismiss-on-completion and a suppress list per rule (D34); if the first review round finds it noisy, switch to opt-in per rule family | user |
| Q22 | What fits in the default bars at 80 columns? | top: cwd (truncated), git branch + dirt counters, time; bottom: state, jobs, load. Everything else is width-gated (§21.7) | user |
| Q23 | How much scrollback does a relay pane keep? | 2,000 lines per pane by default (`--host-scrollback`), halved when more than four host panes are open; alt-screen programs have no scrollback by definition | implementer |
| Q24 | Do graphics protocols (sixel, kitty, iTerm inline images) ever run in relay, or only in handover? | handover only in v1; the relay refuses and offers the handover — pass-through would need the emulator to own cell-cursor placement of graphics, which is the one thing a relay cannot fake | user |
| Q25 | Where do session files live by default? | the user's state dir, date-partitioned; project-local `.codex/sessions/` only on request | user |
| Q26 | Do agent steps capture full arguments and results by default? | full for the user's own sessions; for a third-party agent, `meta` unless its grant includes `sessions.read` | user |
| Q27 | What is the retention default? | 90 days or 1 GB (whichever first) then compress; pinned sessions kept; `session gc` shows what would go | user |
| Q28 | One file per workspace session with user and agent steps interleaved, or separate files per actor? | one file, steps carry the actor — the order *is* the record | user |
| Q29 | Compress archived sessions with zstd by default? | no by default (grep-able); opt-in per config; compress on archive after retention age | user |
| Q30 | Which border preset is the default? | `single` widgets, heavy focus, `double` for modals, `rounded` popups; ASCII profile maps to plain | answer in v0.5: `rounded` is the default family (C38); sharp families remain selectable |
| Q31 | Are session cards embedded into the recall index (semantic)? | no — sessions have their own card filter; embedding them into the machine index makes "find a config" ambiguous | user |
| Q32 | Are metric samples recorded in the session journal? | no — rings are memory; a session records that a widget existed, not its samples | user |
| Q33 | Is the echo on by default, and in which form? | on, `compact` | user |
| Q34 | Which glyph tier is the default on a terminal that declares nothing? | `unicode`; `nerd` only after `:glyphs test` or an explicit setting | user |
| Q35 | Which six families are the default theme set? | the research's six (Catppuccin, Tokyo Night, Gruvbox, One Dark, Nord, Solarized); the 60–70% claim is a planning assumption, not measured | user |
| Q36 | May the program install fonts into the user's font directory? | on request only (`codex fonts install`), never silently; `uninstall` reverses it | user |
| Q37 | Does the `nerd` tier use the whole icon font or only the icons in the meaning table? | only the table's icons (about 25 glyphs); the rest of the font is there but unused | user |
| Q38 | Do gradients apply to text foregrounds (a wordmark, a title)? | no — chrome surfaces only; text stays one token | user |
| Q39 | Is the pointer on by default? | yes on a TTY (`mouse = "auto"`), off on a non-TTY; `off` is one setting | user |
| Q40 | Is `depth.edge` (the soft shadow) on in the default theme? | no; a theme may turn it on | user |
| Q41 | Is the second view announced in C44 the natural-language view of the next round? | deferred: recorded, not invented | user |
| Q42 | Is the 25-theme list as shipped approved (including `tron-legacy` with its CC BY-NC-SA provenance note)? | yes, pending review of the list | user |
| Q43 | Which plane does the view open on? | `program` when it has entries, else `user-shell`; the sidebar remembers the last choice | user |
| Q44 | Does the multi-context view generalise to non-env settings (switches, options), or is env the first instance? | the model generalises; the view ships env-only and grows a tab per domain later | user |
| Q45 | Is a session `:let` recorded in the journal? | by name only (`:let FOO`), never the value | user |
| Q46 | May the view edit `user-login` (launchctl domain) without a per-write confirmation? | no — consent per write; a "session-only" switch avoids it | user |
| Q47 | Is the `strings` scan for env names on by default? | no, opt-in (it is noise, and it reads binaries) | user |
| Q48 | Which theme when the terminal palette cannot be read? | `vesper` (top of the rubric), not a guess at the terminal | user |
| Q49 | Is `?` the only escape into the planner? | yes: `?`, `:ask`, palette, `intent.plan`; a line that parses as grammar is never sent to NL | user |
| Q50 | What is the default "recent" window? | 7 days, printed in the dry-run and one key to change | user |
| Q51 | May the planner install a tool without a per-install confirmation? | no; the install is a step, always confirmed (or granted to the agent) | user |
| Q52 | Is the agent's evidence page size 20 items? | yes, `intent.<id>.items(n, after)` | user |
| Q53 | Are confirmed plans immutable (re-validated by CAS, never edited)? | yes; a changed graph makes the plan `stale` | user |
| Q54 | Does NL need a model at all? | no for the enumeration/plan construction; a model parses the sentence when the grammar parser cannot | user |
| Q55 | Is the dry-run text the undo journal's source? | yes, recorded at confirmation | user |
| Q56 | When install is not permitted, does the plan stop or offer the nearest capability? | offers the nearest capability and reports `cannot` for the rest | user |
| Q57 | Is a small model ever required for the intent endpoint? | no — optional 1.7B-class parser only, off by default | user |
| Q58 | Should the baseline toolchain install itself on first run? | not silently: one consent for the curated set, or opt-in per tool | user |
| Q59 | Which small model, if any, ships as the optional parser? | model-agnostic via llama.cpp with JSON schema; sized ≤ 2 GB; a 1.7B class measured adequate | user |
| Q60 | Are the extension families a fixed set? | fixed shortlist (core, data, text, media, archive, net, sec, dev, docs, ai) + user-defined TOML | user |
| Q61 | Is the toolchain per workspace or per session? | per workspace, `:toolchain use <id>` for a session override | user |
| Q62 | When does `gc` remove an artifact? | when no enabled extension requires it and it has not been used for 30 days | user |
| Q63 | Default scope: user or system? | user; `--system` opt-in | user |
| Q64 | Drain budget? | 60 s default, per-job remaining known; defer if exceeded | user |
| Q65 | Generation count kept? | two (current + previous); gc removes the third | user |
| Q66 | Is `SO_REUSEPORT` used? | no: manager-owned socket or SCM_RIGHTS | user |
| Q67 | Motion default? | `full`; `minimal` and `reduced` available; auto-reduced on dumb terminals | user |
| Q68 | Should the daemon segment show other users' jobs? | only as `(n other)`/`busy` when they delay us | user |
| Q69 | Should the status line animate when idle? | no | user |
| Q70 | Is the default set installed whole on first query, or only the named tool? | whole set (consent shown), optionals never | user |
| Q71 | What is the threshold for "default" tools? | CLI < 100 MB, permissive, no daemon/login | user |
| Q72 | Are languages tiered as in §12.3? | core / preferred / optional as written | user |
| Q73 | Should `dev.files` views exist without their toolset? | no: fs stays, view appears with the toolset | user |
| Q74 | Is container a root domain? | yes | user |
| Q75 | Where do default toolsets live for seeding? | TOML seeds per subdomain shipped with releases (§12.1) | user |
| Q76 | Is Terraform default or optional? | optional; `tofu` is the default (BUSL-1.1 noted) | user |
| Q77 | Embed mime-db and linguist, parse shared-mime-info at runtime? | yes (licence-driven) | user |
| Q78 | Is `type.<mime>` the join node to views and tools? | yes | user |
| Q79 | Which popularity sources count? | brew analytics, popcon, pkgstats, npm/pypi/crates downloads, stars; each with source and date | user |
| Q80 | Are ranking weights fixed? | defaults as D106, tunable per capability | user |
| Q81 | Should Nix be installed by default? | no — offered once, consented, reversible | user |
| Q82 | Are catalogue dumps cached or shipped? | cached, evictable; only seeds ship | user |
| Q83 | Do we parse NixOS option modules for config paths? | yes, lazily for the module in question | user |
| Q84 | Is the intent plan literally a contract? | yes — one envelope | user |
| Q85 | Who arbitrates conflicts? | only the daemon; leases on write sets | user |
| Q86 | Does a running node get preempted? | no; drained; queued nodes may be preempted | user |
| Q87 | Is `uncertain` distinct from `failed`? | yes | user |
| Q88 | How many candidates in the popup? | ≤ 5 visible, counter shown | user |
| Q89 | Does Enter accept ghost text? | no | user |
| Q90 | Are denied paths ever shown? | no | user |
| Q91 | Are `net.port.listen` results partial without root? | yes, marked partial | user |
| Q92 | Is `net.addr.public` cached? | no — opt-in probe only | user |
| Q93 | Should Nix be the universal package substrate (nixpkgs as the base catalogue and acquisition route, native managers as fallback) rather than harvesting each distribution's catalogue? | research deleg_5c74fba2; lands in §13.8 | the research comparison (coverage, cost, native-only remainder) | **answered 2026-12-22 — nix-primary with native fallback (D124)** |
| Q94 | What is the exact leaf list of the `sys` taxonomy (150–250 cells), with source, field, cost and permission per platform? | research deleg_c215abca (task 1); lands as Appendix L | the research outline, then a review pass | **answered — Annex L** |


## Annex G — Traceability

> **In brief** — *Concept:* the traceability ledger: requirement → section, turn → what it contributed, sections that exist with no requirement behind them · *Basis:* the register; the turn-by-turn analysis · *Stance:* nothing is stated without a source — a turn, a comment or an explicit (spec) mark · *Implementation:* the third table (§G.3) lists the spec-originated sections honestly · *Edges:* the (spec) sections are the ones to challenge first in review

### G.1 Requirement → section

| Requirement | Section(s) |
|---|---|
| R1, R13, R14, R15, R16, R22 | §B capture, §7.5 domains, §25.7 package sources |
| R2, R3, R10, R11 | §7.1 values, §7.2 grammar, §7.4 facets |
| R4, R5, R29 | §7.6 routines and binaries |
| R6, R8, R9 | §24 write path (whole), §24.6 history |
| R12 | §7.3 adapters, §6.1 dependency rules |
| R17, R24, R26 | §17.7 TUI, §7.7 provider table |
| R18, R20, R25, R27, R30 | §25 discovery (whole), §25.7, §25.8 |
| R19, R21 | §17.2 MCP tools, §19.2 grants |
| R23 | §17.2 `jobs`, §B presentation |
| R28 | §7.2 grammar, §8 |
| R31, R32 | §8.1–10.4 language and postfix composition |
| R33 | §8.6 switch schemas |
| R34 | §7.11 units, math, regex |
| R35 | §7.8 layers and precedence |
| R36 | §7.9 components |
| R37 | §7.10 context |
| R38 | §7.3 adapter contract (registry), §7.3 format table |
| R39 | §7.12 domain registry |
| R40 | §6.2 process model, §4.3, §19.9 |
| R41 | §I.5 model tiers, NFR14 |
| R42 | §8.7 shell levels |
| R43 | §7.9 surface kinds, cli annex §3 |
| R44 | §7.7 roles, §21.5 |
| R45, R46 | §21.5 hosting modes |
| R47 | §21.3 key map |
| R48 | §21.6 micro-panes |
| R49 | §21.7 status bars |
| R50, R51 | §21.9 find modal, inline edit |
| R52 | §21.8 themes |
| R53 | §21.11 progress and operations |
| R54 | §21.10 physics |
| R55 | §21.5 capability policy |
| R56 | §21.6, §21.7 user data |
| R57, R66 | §22.1–16.2, §22.10 |
| R58, R59 | §22.3–16.4 |
| R60, R62 | §22.7 |
| R61, R65 | §21.9 |
| R63 | §22.5 |
| R64 | §22.6, §19.5 |
| R67, R68 | §21.7 |
| R69, R70 | §21.13 |
| R71 | §21.15 |
| R72, R73 | §21.14, §21.14.1 |
| R74, R75 | §22.11, §22.7 |
| R76, R77 | §21.16.1–15.16.2 |
| R78 | §21.16.4 |
| R79 | §21.16.5 |
| R80 | §21.16.3, §21.11 |
| R81, R82 | §21.11 |
| R83, R84 | §21.17 |
| R85 | §21.13.1 |
| R86, R87 | §21.13.2, §21.18.2 |
| R88 | §21.18.1 |
| R89, R90 | §21.18.3 |
| R91 | §21.18.3 |
| R92, R93 | §21.13.2–15.13.3 |
| R94, R95, R100 | §10.1–17.3 |
| R96, R97, R98 | §10.6 |
| R99 | §10.4 |
| R101, R102 | §10.5 |
| R103, R104 | §10.7, §10.4 |
| R105 | §3.3 |
| R106, R118 | §15.1 |
| R107, R115 | §15.2, §15.7 |
| R108 | §15.3 |
| R109, R110 | §15.4 |
| R111, R112, R113 | §15.5 |
| R114 | §15.6 |
| R116 | §15.8 |
| R117 | §15.9 |
| R119, R120, R121 | §11.1–19.2 |
| R122, R123, R124 | §11.3 |
| R125, R126, R130 | §11.4 |
| R128, R129 | §11.5 |
| R127, R131 | §11.6 |
| R132–R134 | §18.1–20.2 |
| R136, R139 | §18.3 |
| R135 | §18.4 |
| R137, R138, R140 | §18.5 |
| R141 | §18.6 |
| R142–R144 | §21.7.2 |
| R145–R147 | §21.19 |
| R148–R149 | §12.1–20.2 |
| R150–R151 | §12.3 |
| R152–R153, R155 | §12.4 |
| R158 | §12.5 |
| R160 | §12.6 |
| R159 | §12.7 |
| R156 | §12.8 |
| R161–R164 | §13.2–21.4 |
| R165–R166, R169 | §13.5, §13.7 |
| R167–R168 | §13.6 |
| R170–R171 | §13.8 |
| R172–R174 | §16.1–22.2, §16.5 |
| R175 | §16.6 |
| R176–R177 | §16.3, §16.8 |
| R178 | §13.8 |
| R179–R180, R183 | §14.2–23.4, §14.8 |
| R181–R182 | §14.5–23.6 |
| R184–R185 | §14.7 |
| R154, R157 | §12.9 |
| D29, D30 | §7.7 provider defaults, §8.6 schema sources, cli annex §4 |
| NFR1–NFR3, NFR11, NFR12 | §I budgets, §9.2 rules |
| NFR4, NFR7 | §19.5 secrets, §25.7 fetch modes |
| NFR5, NFR6 | §I.3 footprint |
| NFR8, NFR9 | §6.2 process model, §D CI |
| NFR10 | §24.4 validation, §J invariants |
| NFR13 | §4.2 placement rule, §I.2 bench |
| NFR14 | §I.5 lite tier |
| NFR15 | §19.9 multi-user sessions |
| NFR16 | §I.4 support matrix |

### G.2 Turn → what it contributed

| Turn | Contributed |
|---|---|
| T1 | Taste profile (checkable, zero-cost, small surface); no requirement |
| T2 | G1, R1, R2, R3, language = Rust, ecosystem-first criterion |
| T3 | R4, R5, R6, R7, the two-branch question (Q1), the `functions.*`/`dir.*` naming |
| T4 | R8, R9, R10, R11, R12, R28; the `@facet`/`|>`/`set`/`rollback` shape (adopted) |
| T5 | R13–R21, "the most important aspect" (agents), per-user/per-agent consolidation |
| T6 | R22–R26, graph agreement, no-compromise search |
| T7 | NFR6/NFR7, D10, the refusal of multi-GB models |
| T8 | R27, R30, the jina preference |

### G.3 Sections with no requirement behind them (spec-originated)

§9 coherence, §24.3 anchors, §24.4 validation, §24.5 commit sequence, §24.8 refusals, §17.3 error
taxonomy, §17.4 pagination, §19 security (except R21), §J testing, §D milestones, and (v0.2)
§7.8–9.12's mechanics (the layer-pair table, the recipe format, the switch-schema types), §8.3,
§8.8, §19.9. These are the gap list: the parts the conversation did not address and that a system
of this kind cannot do without.


## Appendix H — Where verification changed the design

Full evidence in `../02-research/verification-log.md`. Fifteen claims were corrected; five changed a
decision:

1. **Homebrew keeps only names locally** (V28) and **nixpkgs has no local descriptions at all**
   (V32) → the "50k-description seed" is withdrawn; descriptions become an explicit, timestamped
   fetch (D9, §25.7).
2. **`brew search --formulas` is not a valid flag** (V29) → the example command is fixed to
   `--formula --cask`, and the cache is preferred over a subprocess.
3. **The reranker is 1.1 GB fp32, jina base code is 162 MB quantised** (V22) → the earlier "450 MB
   total" budget was wrong; the reranker is optional (D11, NFR6).
4. **tantivy has no vector field** (V21) → the vector store is our own sidecar, with 1-bit codes
   and an exact scan (D13, §25.5).
5. **MCP's stable revision is stateless 2026-07-28** (V40–V44) → tools take handles as arguments,
   confirmation is a bound one-shot token, subscriptions go through `subscriptions/listen`, and
   `ttlMs`/`cacheScope` are mandatory (D18).

Round 3's verification corrected a description rather than a decision: what looked like a Plan 9
title bar is acme's tag line and the histogram window is `stats(8)` (V67) — the spec's Plan 9 hint
was reworded accordingly. Rows V72–V78 record the session-format and metric facts (§22, §21.14) and
the host probes they rest on (`../02-research/data/metric-widget-probes.json`).

Also corrected without changing a decision: Nim's YRC has no Lean proof (V2); "Nushell 0.117 made
cell paths first-class" is false (V8 — the model predates it); the nu crates are not practical to
embed (V16); `serde_yaml` is archived (V18); fastembed has no `jina-code-embeddings-0.5b` and no
binary quantisation (V22); nucleo's 6× is against skim, not fzf (V23); `tui-textarea` is
unmaintained (V26); `atomic-write-file` does not carry xattrs (V27, V36); JDK 27's structured
concurrency is a preview (V7); `codex` is taken on crates.io and GitHub (V58).

---

*End of v0.3. Review comments against IDs (R-, NFR-, D-, Q-) are the intended input for iteration 4.*


## Annex I — Performance budgets

> **In brief** — *Concept:* what is eager, lazy and background; targets by operation; footprint arithmetic; supported configurations; model tiers · *Basis:* host probes (process counts, walk speeds, embedding costs, frame costs) · *Stance:* no number is quoted without its measurement; the machine's idle cost is zero redraws · *Implementation:* targets are per operation; the default target set is stated for the supported configurations · *Edges:* not yet reviewed; §I.5's model tiers are the oldest part

### I.1 What is eager, what is lazy, what is background

| Phase | Work | Budget |
|---|---|---|
| **Boot (eager)** | read env, `$PATH` entries, directory listings of mount roots, `/etc/shells`, `$SHELL` | ≤ 50 ms; never parse a file, never spawn a manager |
| **On touch (lazy)** | adapter parse of one file; a facet that needs the parse; `--help`/man one-liner for one binary | single-digit ms to ~50 ms |
| **Background** | package metadata scan; index build; embedding of the priority queue; stat-cache refresh | must not block a read; yields to foreground |

The transcript's shortest summary of this is "lazy load lots of things … captured by default upon
program initiation" (T3/T5) — the resolution is: the *skeleton* is default and eager, the *content*
is not.

### I.2 Targets by operation

| Operation | p50 | p99 | Notes |
|---|---|---|---|
| daemon cold → first `resolve env.PATH` | ≤ 80 ms | ≤ 250 ms | includes process start and skeleton |
| CLI `get env.PATH` | ≤ 25 ms | ≤ 60 ms | process start → exit |
| cached `@value` inside daemon | ≤ 1 ms | ≤ 5 ms | no parse |
| first parse, 50-line fish/TOML | ≤ 5 ms | ≤ 15 ms | adapter + AST |
| `children` of a 5,000-entry dir | ≤ 20 ms | ≤ 60 ms | listing only, no stat spam |
| mutate ack | ≤ 5 ms | ≤ 15 ms | validation included |
| commit (ack → verified) | 30–60 ms | ≤ 250 ms | coalescing window 25 ms |
| `recall` fuzzy-only | ≤ 5 ms | ≤ 15 ms | 300k paths |
| `recall` lexical | ≤ 15 ms | ≤ 40 ms | tantivy |
| `recall` hybrid (warm model) | ≤ 90 ms | ≤ 200 ms | one query embed + scan + RRF |
| `recall` hybrid (cold model) | — | ≤ 2.5 s | first load of the ONNX session |
| rerank 25 docs | ≤ 120 ms | ≤ 300 ms | optional, off by default |
| index build, 300k nodes | background, hours | — | why §25.6 prioritises |

These are **targets to be demonstrated**, not measurements: the first milestone carries a
`benches/` harness and the numbers are replaced by readings at M1 (criterion, M1 mac + an x86
Linux box). Where a target is missed, the target is amended with the measurement next to it, not
quietly relaxed.

### I.3 Footprint arithmetic

| Item | Size | Basis |
|---|---|---|
| 1-bit vector tier, 300k × 768 | 28.8 MB | 96 B/vector (V48) |
| int8 archive tier (optional), same | 230 MB | 768 B/vector |
| tantivy index, 300k short docs | ~60–120 MB | measured at M2 |
| path dictionary, 300k paths | ~15 MB | 50 B/path |
| embedding model (jina code q) | ≈ 162 MB on disk | V22 |
| reranker (optional) | ≈ 1.1 GB fp32 | V22 |
| idle private RSS | ≤ 60 MB | mmapped index pages excluded |
| snapshot store | ≤ 200 MB, LRU | configurable |

### I.4 Supported configurations and the default target set (C2)

The note's point: the defaults must exist as *declared targets* — "any system + nix should be the
default option" — while what a given machine has is what we actually work with. Both halves are
written down so neither is a surprise.

**The default target set** (what "the default option" means when nothing is detected):

| Axis | Default target | Fallback when absent |
|---|---|---|
| OS | macOS (arm64) · Linux (x86_64) | other architectures: build-time supported, untested, `@support = "untested"` |
| Package manager | **Nix** (`any system + nix`) | what is present, in order: nix → brew → apt; none present → `pkg.*` still exists, every manager `@status = "absent"` |
| Shell | fish as the *shell adapter* exemplar; `shell.default` always the machine's real one | zsh → bash → whatever `/etc/shells` lists |
| Format set | plist, JSON, JSONL, YAML, TOML, XML, INI, dotenv, CSV/TSV | an unknown format is `Opaque` + text, never an error |

**The support matrix** — CI runs exactly these; anything else is "works if it works" (NFR16):

| Row | macOS 26/27 arm64 | macOS x86_64 | Linux x86_64 | Linux aarch64 |
|---|---|---|---|---|
| nix | supported (reference) | supported | supported (reference) | supported |
| brew | supported | supported | supported (Linuxbrew) | supported |
| apt | — | — | supported | supported |
| no manager | works (degrades) | works | works | works |

So there are two layers of defaults — the *target* (nix, macOS/Linux, fish exemplar) and the
*fallback chain* (detect and degrade) — and a machine logs which one it got in one place: `status()`
reports `support = {os, arch, pkg_manager, mode}`, and every capability query answers against what
was detected. A test for this is cheap and non-negotiable: with `pkg.managers` all absent, every
read path still answers and every `pkg.*` cell is a typed absence rather than an exception.

### I.5 Model tiers (C14)

The note wants the best available model *and* a fallback that a 200–300 MB machine budget can
carry. Both are policy, and the policy is a tier:

| Tier | Model | RAM target | Disk | When |
|---|---|---|---|---|
| `full` | the latest/best jina embedding model available at build time (v0.2 baseline: `jina-embeddings-v2-base-code`, 768d; upgraded as jina releases) | uncapped by policy; must still load lazily and unload idle | as published | default on a workstation |
| `lite` | the quantised 161M encoder at int8/1-bit (`jina-embeddings-v2-base-code` q, 768d) plus the 1-bit index | **≤ 300 MB RSS** | ≤ 300 MB | default on a laptop under memory pressure, and the CI target |

- A tier is a *named pair* `(model_id, dim, quant)` in the index namespace (D14) — switching tiers
  does not corrupt the other index, and `status()` reports which is loaded and how much it costs.
- `lite` is a hard gate, not an aspiration: if it exceeds 300 MB, the model does not ship as lite
  (it falls back to the next smaller jina encoder, or to BM25-only with `@semantic = "unavailable"`).
- The `full` tier exists so the "no compromises" statement (T6) has a place to live without
  contradicting T7's refusal of an 8 GB model: no compromise *inside the declared budget*, and the
  budget is a tier the user picks.
- Reranker stays optional in both tiers (§I.3's 1.1 GB line is why).


## Annex J — Testing

> **In brief** — *Concept:* how the invariants are proved: the invariant list, the fixture corpus, fuzzing and conformance tests · *Basis:* the verification log's format work; the adapter contract of §7.3 · *Stance:* every adapter has fixtures; every invariant has a test that would notice its violation · *Implementation:* a fixture corpus per format, differential fuzzing against the real tool, conformance for the language · *Edges:* not yet reviewed

The write path is tested as a set of invariants over properties, because example-based tests will
not find the case where a comment shifts by one byte. Every invariant below is a `proptest`
property over the fixture corpus plus generated mutants.

### J.1 Invariants

| # | Invariant | Test |
|---|---|---|
| P1 | A write whose value equals the current value produces a byte-identical file, and reports `unchanged` | property + every fixture |
| P2 | After any `set`, re-parsing yields exactly the requested value at the cell (type-strict) | property |
| P3 | No byte outside the patch range differs; a reparse gives the same node shapes outside it | property, token-level diff |
| P4 | `rollback` after `set` restores the prior value and leaves a file that still parses | property |
| P5 | Two concurrent `set`s to two keys of one file both land; neither overwrites the other's key | interleaving test with a barrier |
| P6 | An external edit between plan and commit yields `E_CONFLICT`, file unchanged (or one re-plan, per §9.4) | injected race |
| P7 | Paths with `..`, an absolute path, a symlink out of the root, a device node, a hardlink are each refused with `E_UNSAFE_PATH`/`E_MANAGED` and no file is opened for write | table of adversarial paths |
| P8 | A planted secret (AWS key, PEM block, `sk-…`, `ghp_…`) appears in no index file, no audit line, no preview; a grep of the cache/state directories returns zero hits | fixture + filesystem grep |
| P9 | `recall` with a fixed index and epoch returns identical ordering across runs and across threads | repeat-run equality |
| P10 | `set x v` twice equals `set x v` once (idempotent commit; second is `unchanged`) | property |

### J.2 Fixture corpus

Real files, checked in with their licences: fish/zsh/bash rc files (fish functions, `fish_add_path`
chains, abbrs, multi-line strings, comments inside blocks), TOML (dotted keys, arrays of tables,
inline tables), JSON (nested, unicode, escapes), JSONC (must be refused), plist XML and binary,
INI with repeated sections, dotenv with quotes and `export`, YAML with anchors. Plus generated
edge cases: CRLF, mixed endings, BOM, no trailing newline, 1 MB file, 10,000-line file, a key
appearing twice, a file with a syntax error at byte 400, a 300-byte single line, and paths with
spaces, `@`, `"` and non-ASCII in the name.

The corpus is the evaluation set's source (§25.8) — the same files answer "does the parser handle
it" and "does recall find it", which keeps the two honest about each other.

### J.3 Fuzzing and conformance

- `cargo-fuzz` targets: the cell-path grammar (must never panic on arbitrary bytes), each adapter's
  `parse`, each adapter's `plan`+`validate` (must never produce bytes that fail validation), the
  MCP JSON layer.
- Conformance per adapter: for every fixture, `parse → plan(no-op) → validate` succeeds and the
  bytes are identical (P1). A fixture whose adapter cannot round-trip is either fixed or marked
  `read_only`, never silently skipped.
- Platform behaviour is tested where it can be: cfprefsd and the Nix store cases are simulated with
  a temp tree and a read-only bind file; macOS-only tests are gated on `cfg(target_os)` and run in
  CI on both platforms (V33, V34).


## Annex K — Status and how to read this document

> **In brief** — *Concept:* the document's own contract: version, provenance marks, ID scheme, how to review, which chapters are reviewed · *Basis:* review rounds C1–C64 and the verification log V1–V250 · *Stance:* cumulative versions; a new file per round, never an edit in place · *Implementation:* numbering and table checks are run by a script at build time; the register holds the wording of every requirement · *Edges:* the review frontier is §C, §9–§25 and §19–§J

This is **v2.1, Edition 2.1**: the whole of Editions 1–1.2 re-cut into the four parts the project
asks for — **I Conception** (what and why, the core ideas), **II Architecture** (the design and
its choices), **III The system end to end** (one request, the workspace, the journal, the agent),
**IV Implementation and algorithms** (the write gate, recall, semantics and models, chains,
scheduling, implementation notes) — with the ledgers in Annexes A–K. Nothing from v1.2 is
dropped: every chapter moved with its text, and a chapter's number changed to its place in the
new order (Annex G maps old to new). New in this edition: **§7.14 the root taxonomy** (`sys` is
the root domain), **§5 the core ideas**, **§20 the chain end to end**, **§23 the agent surface**,
**§26 semantics, fusion and the models**, **§27 chains**, **§28 scheduling**, **§29 implementation
notes**. Unreviewed chapters: §C, §9, §25, §I, §J (Annex K). Read §1, §5, §20, then Annex E and F.

Round 1's to round 10's change tables are in v0.2–v0.11 §K and `CHANGELOG.md`; they are not
repeated here.

**Research by default.** From round 3 on, every round is answered with a fan-out research pass —
independent surveys plus verification against primary sources or host probes — usually two or
three passes — and the result is an annex in `../02-research/` before the specification is revised.
It is not requested per round.

Three provenance marks are used throughout, and nothing in the document is unmarked:

| Mark | Meaning |
|---|---|
| **(binding Tn)** | the user asserted or chose this in turn *n* of the source; it holds unless he changes it |
| **(adopted)** | proposed by the exporting assistant, never objected to, carried forward by this spec; reversible at review |
| **(spec)** | added here — because the source did not address it, or because verification showed the source's version would not work (see Appendix H) |

Requirement IDs (`R`, `NFR`), goal IDs (`G`, `NG`), decisions (`D`) and open questions (`Q`) are
defined in the register and reused verbatim. Verification-log rows are cited as `Vn`.

The most useful form of review comment is *against an ID* ("R6: this should also cover `env -u`",
"Q3: drop YAML from wave 1"). Item-level objection is cheaper to act on than paragraph-level
rewriting.

### Companion documents

| Path | What it is |
|---|---|
| `../00-source/codex-ai-specification.rtf` | the original export, byte-for-byte |
| `../00-source/codex-ai-specification.transcript.md` | the same text split into 8 numbered turns |
| `../01-analysis/turn-by-turn-analysis.md` | per turn: what was said, what was replied, what became binding, what stayed open |
| `../01-analysis/requirements-register.md` | G / NG / R / NFR / D / Q with source turn, status and priority |
| `../02-research/verification-log.md` | 66 claims checked against primary sources (V1–V66), with the ones that changed the design |
| `../02-research/modern-cli-landscape.md` | the "modern CLI class" survey asked for in C15, and the provider defaults derived from it |
| `../02-research/tui-paradigms.md` | the TUI research asked for in C23: hosting, bars, keys, find modal, micro-panes, themes — with sources |
| `../02-research/session-journal.md` | the round-3 research: how harnesses store transcripts, file-format engineering, crash safety — with sources |
| `../02-research/visual-language.md` | the round-3 research: Plan 9/rio, border systems, glyph vocabulary, prompt echo, focus without hue |
| `../02-research/metric-widgets.md` | the round-3 research: metric sources on macOS/Linux, measured costs, crates, ring buffers, widget prior art |
| `../02-research/depth-and-mouse.md` | the round-4 research: SGR dim support, scrim recipes, gradient arithmetic, tab indicators, mouse protocols |
| `../02-research/fonts-and-themes.md` | the round-4 research: Nerd Fonts, the font shortlist with licences and sizes, theme adoption, OSC palette queries |
| `../02-research/configuration-planes.md` | the round-5 research: env planes on macOS/Linux (measured), prior art, secrets, edit safety |
| `../02-research/themes-and-glyphs.md` | the round-5 research: 69 palettes scored, the 25-theme set, the glyph inventory with 13-font coverage |
| `../02-research/nl-intent-planning.md` | the round-6 research: NL→ops prior art, DAGs and transactions, dry-run/trash/rollback, provisioning, verification, token cost |
| `../02-research/example-intents.md` | the round-6 research: photos, download provenance, dedupe tools, csv→json, verification — measured on this host |
| `../02-research/toolchain-baselines.md` | the round-7 research: BSD/GNU/BusyBox divergence, distro families, manager capabilities, the toolchain grammar |
| `../02-research/cli-grounding-sources.md` | the round-7 research: man parsing, `--help`/completions/carapace/tldr, tool-card schema, small-model measurements |
| `../02-research/daemon-service-managers.md` | the round-8 research: launchd/systemd/OpenRC operations, upgrade handoff, client continuity, packaging |
| `../02-research/terminal-motion-status.md` | the round-8 research: perceived-performance thresholds, terminal motion mechanics, effect vocabulary, daemon-segment spec |
| `../02-research/dev-domain-toolchains.md` | the round-9 research: language toolchains, LSP licences, OS dev baselines with measured sizes |
| `../02-research/dev-filetype-tooling.md` | the round-9 research: filetype × parse/lint/fmt/LSP, default/optional sets, fs-vs-dev.files rules |
| `../02-research/domain-tool-catalog.md` | the round-9 research: seven domains × default tools, licences, coverage estimate, survey shares |
| `../02-research/filetype-universes.md` | the round-10 research: IANA, shared-mime-info, UTIs, libmagic, mime-db, linguist — counts, licences, collisions |
| `../02-research/package-catalogues.md` | the round-10 research: manager endpoints, sizes, fields, popularity signals, ranking formula |
| `../02-research/nix-knowledge-resource.md` | the round-10 research: derivation structure, nixpkgs sweep cost, options as config knowledge, install/uninstall |
| `../02-research/execution-contract-prior-art.md` | the round-11 research: workflow schemas, envelopes, result formats, locks and queues |
| `../02-research/slot-filling-prior-art.md` | the round-11 research: completion engines, ghost text, clarification policy, slot grammar, safety |
| `../02-research/network-and-macos-nix.md` | the round-11 research: `net.*` cells and commands, network permissions, macOS Nix stack and option documents |
| `../03-inspiration/plan9-rio-desktop.jpg` | the Plan 9 rio screenshot that prompted C31, with notes in `../03-inspiration/README.md` |
| `../01-analysis/review-round-1.md` | every round-1 comment, verbatim in short, and where it landed |
| `../01-analysis/review-round-2.md` | the round-2 comments (C16–C23) and where they landed |

### What changed in v0.12 (review round 11)

Round 11 asked for the execution contract between frontends and the daemon, top-down grounding
with slot filling, a `net` domain and a correction to the Nix stance. Two chapters were added.

| # | Comment | Change |
|---|---|---|
| C61 | frontends compose the contract; composite: chained/nested/conditional/timed/measured/constrained/silent/verbose/dry-run; daemon parses, prioritises, resolves conflicts, executes, returns the result chain | **new §16**: envelope, modes, nodes, arbitration, result chain, error classes, prior art; R172–R177; D109–D113 |
| C61d | curate and complement the lists | added `idem_key`, `wait`, `report`, `secrets`, `annotations`, `schedule`, `limit`, `uncertain`, presentation fields for blocked jobs; §16.10 |
| C62 | upstream Nix installer, not Determinate; home-manager and nix-darwin on macOS | §13.8 rewritten: receipted upstream installer preferred, scripted = manual undo, existing install detected; option documents ingested with `writes[]`; R178; D108 revised |
| C63 | top-down grounding; specificity, exclusions, unions from the graph; slots filled or suggested in the TUI | **new §14.1–23.6, §14.8**: skeleton, slot kinds, constraints, uniqueness rule, ghost text/popup/keys; R179–R183; D114–D116 |
| C64 | a `net` root domain, researched | §14.7 and §7.5: measured `net.*` cells, tools, privileges, exemptions; R184–R185; D117 |

Structural note: inserting two chapters shifted §22–§29 of v0.11 to §24–§31. New rows:
R172–R185, NFR61–NFR64, D109–D117 (and D108 revised), Q84–Q92, milestone M8.5. The research
corrected the draft on the Nix installer (the receipted installer is upstream NixOS/nix-installer,
not Determinate), on `ip -j route`, on macOS `netstat` having no TCP table, and on the ghost-text
accept key — all fixed in §13.8, §14.5 and §14.7.

---

### Annex G.4 — Where each v1.2 chapter went (Edition 2)

| v1.2 | v2.0 | v1.2 | v2.0 | v1.2 | v2.0 |
|---|---|---|---|---|---|
| Part 0 | §1 | §12 | §24 | §23 | §14 |
| §1 | Annex K | §13 | §25 | §24 | §18 |
| §2 | §2 | §14 | §17 | §25 | §19 |
| §3 | Annex A | §15 | §21 | §26 | Annex I |
| §4 | §3 | §16 | §22 | §27 | Annex J |
| §5 | §4 | §17 | §10 | §28 | Annex D |
| §6 | Annex B | §18 | §15 | §29 | Annex E |
| §7 | Annex C | §19 | §11 | §30 | Annex F |
| §8 | §6 | §20 | §12 | §31 | Annex G |
| §9 | §7 | §21 | §13 | Appendix A | Annex H |
| §10 | §8 | §22 | §16 | new | §5, §20, §23, §26–§29 |
| §11 | §9 | | | | |

---

## Annex L — The `sys` taxonomy, leaf by leaf (round 13 research)

*The leaf list behind §7.14: about 90 leaves expanding to ~150 cells, with the macOS and Linux source, fields, cost and permission for each. §7.14's shorter names are the published ids; the mapping is in L.5.*

Probes 2026-12-22. macOS 27.3 (26C62), M1 `Macmini9,1`, 16 GB; Linux in a `debian:trixie`
container (pulled, probed, removed; kernel = host). Raw: `data/sys-taxonomy-probe.json`,
`data/system_profiler-types-probe.json`. `system_profiler` timings are from the round-12 annex
`macos-prefs-and-sys-attributes.md` (V287–V289).

### L.1 Prior art

| Model | Version / date | Size | Shape that transfers |
|---|---|---|---|
| DMTF CIM Schema | **2.56.0**, 2026-01-21 (dmtf.org/standards/cim/schemas) | **1,648 class declarations** (eclipse-fennec/common.models #79, 2026-11-22) | Entity-per-class: `CIM_ComputerSystem`, `CIM_Processor`, `CIM_Memory`/`CIM_PhysicalMemory`, `CIM_StorageVolume`, `CIM_LogicalDevice`, `CIM_NetworkPort`, `CIM_ThermalZone`, `CIM_Battery`, `CIM_Chassis`, `CIM_BIOSElement`, `CIM_DiskDrive`, `CIM_TemperatureSensor`, `CIM_Fan`, `CIM_PowerSupply`. Sensors are **their own classes**, never fields on `Processor`. |
| DMTF Redfish | DSP0266 **1.25.0**, 2026-09-14 | `/schemas/v1` index fetched 2026-12-22: **7,167 JSON files, 331 unique resource schemas** | Collections under `/redfish/v1`: `Systems`, `Chassis`, `Managers`, `Storage`, `Thermal`, `Power`, `TelemetryService`, `Fabrics`; sub-collections `Systems/{id}/Processors`, `/Memory`, `/EthernetInterfaces`, `/Storage`, `/Bios`, `/SecureBoot`. One JSON schema per resource plus `@odata.id` links — the collection-and-link shape our cells need. `Thermal`/`Power` migrate to `ThermalSubsystem`/`PowerSubsystem` (release UNVERIFIED). |
| SNIA SMI-S | **1.8.0 rev 5**, 2020-03-23 (ISO/IEC 24775) | six books, ~40 profiles | CIM profiles for storage only (Array, Block Services, Disk Drive Lite, Server); no new grain. |
| SMBIOS / DMI | DSP0134 **3.10.0**, 2026-09-07 | **47 defined structures, types 0–46** (+126, 127); smbios-lib README 2026-02-13 | Typed records: 0 BIOS, 1 System, 2 Baseboard, 3 Chassis, 4 Processor, 7 Cache, 8 Port Connector, 9 Slots, 10 On Board Devices, 16 Memory Array, 17 Memory Device, 22 Portable Battery, 27 Cooling Device, 28 Temperature Probe, 39 Power Supply, 43 TPM, 45 Firmware Inventory. `dmidecode --type N|keyword` (`--list-types`; bios/system/baseboard/chassis/processor/memory/cache/connector/slot). Types 1/3/16/17 give vendor, chassis, DIMMs; serial/UUID **root-only**. |
| Windows WMI/CIM | `root\cimv2` Win32_ classes (count UNVERIFIED) | — | One flat namespace: `Win32_ComputerSystem` (manufacturer, model, TotalPhysicalMemory, UUID), `Win32_BIOS`, `Win32_BaseBoard`, `Win32_Processor`, `Win32_PhysicalMemory`, `Win32_DiskDrive`, `Win32_LogicalDisk`, `Win32_NetworkAdapter`, `Win32_VideoController`, `Win32_Battery`, `Win32_USBController`. `Win32_<Thing>` is exactly `<subdomain>.<collection>.<id>`. |

### L.2 Linux ground truth (measured in `debian:trixie`)

- `/sys/class`: `block drm graphics hwmon net tty input leds backlight firmware power_supply thermal
  pci_bus scsi_host scsi_device scsi_disk scsi_generic dmi tpm hidraw watchdog rtc`; `sound`,
  `bluetooth`, `video4linux`, `mmc_host` exist only with the driver module. `/sys/bus`: `pci usb
  scsi platform i2c spi serio hid cpu memory node nvmem acpi amba clocksource edac gpio mmc
  pci_express pnp virtio xen`. `/sys/devices/system`: `cpu memory node clocksource container edac`.
  `/proc`: `meminfo cpuinfo mdstat swaps loadavg uptime partitions mounts`; `device-tree` only on
  aarch64 (`/sys/firmware/devicetree/base`: `model`, `compatible`, `serial-number`). `/etc/os-release`.
- JSON, verified by execution: `lsblk -J` (`-J -O`; 7 ms), `lscpu -J` (7 ms; `-J -e` adds rows),
  `ip -j link|addr|neigh|route` (**`ip -j route show default` returns a JSON array, rc 0**),
  `lshw -json`, `smartctl --scan --json` (`-j` per device), `udevadm info --json=short|pretty`
  and `--export-db --json=short` (**systemd ≥ 255**, 2023-12-06), `sensors -j`,
  `fwupdmgr get-devices --json`, `nvidia-smi --query-gpu=… --format=csv,noheader` (CSV; JSON
  UNVERIFIED).
- Text only: `lsusb`/`-t`/`-v`, `lspci -mm|-nnk`, `iw`, `nmcli -t`, `ethtool <dev>` (`--json` only
  on a **subset**; base-command JSON since ethtool **6.10**, 2024-08-09; `ethtool --json` with no
  subcommand errors on 6.14), `upower -e|-d`, `dmidecode` (3.6, root), `udevadm info --export-db`
  (udev rules), `loginctl`. In a container `power_supply`/`thermal_zone`/`hwmon` are absent and
  `sensors -j` prints a plain "No sensors found!" line.

### L.3 macOS ground truth (measured on host)

- `system_profiler -listDataTypes`: **51** types, 0.16 s. Costs: Fonts 23.45 s, full 28.77 s /
  8.86 MB, AirPort 7.4 s cold, Applications 2.17 s, Extensions 0.58 s, Storage 0.49 s, most ≤ 0.26 s.
- `sysctl -a`: **1,794 keys** — `net` 624, `vm` 411, `kern` 329, `hw` 148, `vfs` 95, `security` 72,
  `debug` 57, `user` 20. `hw.memsize` 17179869184, `hw.ncpu` 8, `hw.model` `Macmini9,1`,
  `machdep.cpu.brand_string` `Apple M1`, `hw.perflevel0/1.physicalcpu` 4/4, `kern.osversion` 26C62.
  No CPU-frequency sysctl found on Apple Silicon.
- `ioreg -r -c IOPlatformExpertDevice -d 1` (0.02 s): `IOPlatformSerialNumber`,
  `IOPlatformUUID`, `model`, `target-type` (`J274`), `platform-name`. `AppleSmartBattery`
  0.018 s (zeroed on a desktop); `ioreg -a` = plist; `ioreg -l` = 4.31 MB.
- Measured: `pmset -g batt` 12 ms (AC only), `-g therm` 12 ms (empty notes), `fdesetup status`
  44 ms (Off), `csrutil status` 7 ms (enabled), `spctl --status` 7 ms (assessments enabled),
  `profiles status -type enrollment` 166 ms (DEP No, MDM No), `tmutil destinationinfo` 17 ms
  (1 local), `networksetup -listallhardwareports` 47 ms, `diskutil list -plist` 61 ms / 34.6 KB,
  `nvram -p` 6 ms / 22 vars, `scutil --get` 10 ms (HostName unset), `launchctl list` 8 ms /
  **553** rows, `pkgutil --pkgs` 24 ms / **35** packages, `ifconfig -a` 7 ms / 22 interfaces,
  `sw_vers` 10 ms. Root-only: `systemsetup -get*`, `powermetrics`, `wdutil info`,
  `socketfilterfw`. No `airport` binary (use `networksetup -getairportnetwork` / CoreWLAN —
  UNVERIFIED).

### L.4 The leaf list

Annotation `[macOS source | Linux source | cost | perm | TTL]`. TTL: **S** static/24 h, **H** 1 h,
**M** 1 min, **D** 30 s. `<id>` = natural key (disk serial/by-id, interface name, MAC for USB, PCI
`domain:bus:slot.fn`). `net.*` stays owned by §23.7; `sys` keeps only the port inventory.

```
sys
├── identity                                                        S
│   ├─ hostname, model, serial, uuid, arch, chassis, vendor
│   │    [scutil --get LocalHostName; ioreg IOPlatformExpertDevice | hostnamectl; DMI 1/3; /proc/device-tree/model | 20 ms | user; serial root on Linux | S]
├── os                                                              H
│   ├─ name, version, build, kernel   [sw_vers; uname -r/-v | os-release; uname -r | 10 ms | user | H]
│   ├─ boot.time, uptime_s, boot.mode, host.id
│   │    [sysctl kern.boottime; SPSoftwareDataType boot_mode; IOPlatformUUID | /proc/stat btime; /proc/uptime; EFI dir; /etc/machine-id | 5–200 ms | user | D/S]
├── hardware                                                        S
│   ├─ cpu.model, cores {physical,logical,performance,efficiency}, cache {l1d,l2,l3}, freq_mhz
│   │    [sysctl machdep.cpu.brand_string, hw.ncpu, hw.perflevel0/1.physicalcpu, hw.l1dcachesize, hw.l2cachesize | lscpu -J; /sys/devices/system/cpu/cpu*/topology | 5–7 ms | user | S]
│   ├─ memory.total_bytes, memory.dimms.<id> {size,type,speed,vendor,part}
│   │    [hw.memsize; DIMMs: — soldered | /proc/meminfo MemTotal; DMI 17 (root) | 1–20 ms | user / root | S]
│   ├─ gpu.<id> {model,vendor,vram_bytes,cores} [SPDisplaysDataType -json | lspci -nnk; /sys/class/drm/*/device/*; nvidia-smi --query-gpu --format=csv,noheader | 0.24 s / 10–100 ms | user | S]
│   ├─ audio.<id> {name,kind} [SPAudioDataType -json | /sys/class/sound/*; aplay -l | 0.2 s | user | S]
│   ├─ board {vendor,model}, accelerator {ane} [SPHardwareDataType; — | DMI 2; /dev/nvidia* | 20 ms | user | S]
├── firmware                                                        S
│   ├─ boot.mode, secure_boot, version  [SPSoftwareDataType secure_vm/boot_mode; nvram -p | EFI dir; mokutil --sb-state; efivars (root); DMI 0 | 20 ms | user/root | S]
│   └─ tpm {present,version}  [— Secure Enclave | /sys/class/tpm/tpm0; DMI 43 | 5 ms | user | S]
├── storage                                                         M
│   ├─ disks.<id> {model,serial,size_bytes,kind,bus} [diskutil info -plist; SPStorageDataType -json | lsblk -J -O -b; /sys/block/*/device/{model,serial} | 60/7 ms | user | S]
│   ├─ disks.<id>.smart {ok,temp_c,power_on_h} [smartctl -j (root); internal APFS → unknown | smartctl --scan --json; -j | 0.5–2 s | root | H]
│   ├─ volumes.<id> {name,size,free_bytes,fs,uuid,encrypted} [diskutil list -plist; df -kP | lsblk -J (FSTYPE,UUID); df -Pk | 60/7 ms | user | M]
│   ├─ mounts.<id> {source,target,fs,options}, pools  [df -kP; diskutil apfs list -plist | /proc/mounts; findmnt -J; zpool list (text; -j UNVERIFIED) | 5–50 ms | user | M/H]
├── devices                                                         S + hotplug watcher
│   ├─ usb.<id> {name,vid_pid,serial,speed,class} [SPUSBDataType -json (empty on this mini); ioreg -rc IOUSBHostDevice | /sys/bus/usb/devices/*; lsusb | 0.2 s / 5 ms | user | S]
│   ├─ pci.<id> {vendor,device,class,driver} [SPPCIDataType -json; ioreg -rc IOPCIDevice | lspci -mm|-nnk; /sys/bus/pci/devices/* | 0.1 s / 10 ms | user | S]
│   ├─ bluetooth.<id> {name,address,connected} [SPBluetoothDataType -json | /sys/class/bluetooth/*; bluetoothctl devices | 0.1 s | user | S]
│   ├─ input.<id> {kind,name} [ioreg -rc IOHIDDevice | /sys/class/input; /proc/bus/input/devices | 10 ms | user | S]
│   ├─ cameras.<id>  [SPCameraDataType -json | /sys/class/video4linux/*; v4l2-ctl --list-devices | 0.2 s | user | S]
│   ├─ printers.<id> {name,state} [SPPrintersDataType -json; lpstat -p | lpstat -p; cups printers.conf (root) | 0.2 s | user | S]
│   └─ thunderbolt.<id>  [SPThunderboltDataType -json | /sys/bus/thunderbolt/devices | 0.9 s / 5 ms | user | S]
├── net.ports.<id> {hardware_port,mac,device} [networksetup -listallhardwareports; ifconfig -a | /sys/class/net/*/{address,type,operstate}; ethtool <dev> | 47/5 ms | user | S]   # addresses/routes/wifi/DNS → net.* §23.7
├── displays.<id> {name,resolution,refresh_hz,scale,vendor,builtin,main} [SPDisplaysDataType -json | /sys/class/drm/card*-*/{status,modes,edid}; xrandr (X), wlr-randr (Wayland) | 0.24 s / 10 ms | user | H]
├── power                                                           D
│   ├─ source, battery {percent,state,time_to_empty_min,cycles,capacity_pct} [pmset -g batt; ioreg AppleSmartBattery | /sys/class/power_supply/BAT*/{capacity,status,cycle_count,energy_full*,time_to_empty_now}; upower -d | 12–15 ms / 5 ms | user | D]
│   ├─ settings {sleep_s,display_sleep_s,lowpowermode} [pmset -g custom | logind; /etc/systemd/sleep.conf (mostly unknown) | 12 ms | user | H]
│   └─ thermals {pressure, zones.<id>.{name,temp_c,critical_c}} [notifyutil -g com.apple.system.thermalpressurelevel; pmset -g therm; powermetrics (root) | /sys/class/thermal/thermal_zone*/{type,temp}; /sys/class/hwmon/*/temp*_input; sensors -j | 12/5 ms | user (root mac) | D]
├── locale                                                          H
│   ├─ language, region, keyboard [defaults read -g AppleLocale AppleLanguages; SPInternationalDataType -json | locale; localectl; /etc/default/keyboard | 20 ms | user | H]
│   └─ time {tz,ntp} [readlink /etc/localtime; systemsetup -gettimezone (root) | timedatectl | 10 ms | user | H]
├── users                                                           H
│   └─ current, sessions {count,list} [id -un; who | logname; who; loginctl list-sessions | 10 ms | user | M]
├── security                                                        S
│   ├─ sip, gatekeeper  [csrutil status; spctl --status | — n/a | 7 ms | user | S]
│   ├─ firewall, disk_encryption  [socketfilterfw --getglobalstate (admin?); fdesetup status | ufw status; nft -j; lsblk -J type crypt; cryptsetup status | 10–50 ms | user/root | S]
│   └─ mdm {enrolled,dep} [profiles status -type enrollment | — n/a | 166 ms | user | S]
└── software                                                        H
    ├─ extensions.<id> {version,path} [SPExtensionsDataType -json; kmutil showloaded | lsmod; modinfo; /sys/module | 0.58 s / 5 ms | user | H]
    ├─ packages {count,name.version}, apps.<id> {version} [pkgutil --pkgs (35); SPApplicationsDataType -json (2.17 s, 374) | dpkg-query -W / rpm -qa; flatpak/snap | 25 ms–2.2 s | user | H]
    ├─ services {count} [launchctl list (553) | systemctl list-units --type=service | 8 ms | user | H]
    └─ fonts {count,families} [SPFontsDataType -json 23.45 s (2,537) background only; CoreText for count | fc-list | 23 s / 1 s | user | S]
```

**No cross-platform equivalent** (cell exists, one side is `unknown` with reason): macOS-only
`sip`, `gatekeeper`, `mdm`; Linux-only `hardware.board`, `memory.dimms.*`, `cpu.freq_mhz`,
`secure_boot.efi`, `tpm`, unprivileged serial/UUID; `identity.vendor` is a constant on macOS.
macOS lacks DIMMs, frequency and TPM; Linux lacks SIP/Gatekeeper/MDM and often any thermal zone.

### L.5 Depth and naming

- **Size**: ~90 leaves, ~150 cells once collections expand (`disks`, `volumes`, `usb`, `pci`,
  `displays`, `gpu`, `net.ports`); ceiling **200 cells**. Beyond that it is an inventory dump;
  `sys.capabilities` compresses the union.
- **Grouping** by object: `sys.hardware.cpu.freq_mhz`, not `sys.cpu.freq_mhz` — the parent is the
  thing, the child its attribute; a node is never both. `hardware` = static capability, `power` =
  live state, `software` = installed code, `security` = posture, `devices` = buses, `net` = ports.
- **Naming**: collections plural, leaves singular; natural-key ids in the path, never indices;
  unit suffixes (`size_bytes`, `freq_mhz`, `temp_c`, `uptime_s`, `percent`); closed lowercase enum
  tokens (`ac`, `battery`, `unknown`); no vendor words (`gpu`, not `metal`).

### L.6 Sources and JSON availability

| Source | Platform | JSON? | Cost · perm |
|---|---|---|---|
| `system_profiler <Type> -json`; `diskutil … -plist` | mac | **JSON / plist** | 0.1–23.5 s · user |
| `ioreg -r -c <class> -d 1` / `-a` | mac | text / **plist** | 0.02 s · user |
| `sysctl -n`, `scutil --get`, `pmset -g`, `nvram -p`, `sw_vers`, `uname`, `df -kP` | mac | text | 5–20 ms · user |
| `fdesetup`, `csrutil`, `spctl`, `profiles`, `tmutil`, `pkgutil`, `launchctl`, `networksetup` | mac | text | 7–170 ms · user |
| `systemsetup -get*`, `powermetrics`, `wdutil`, `socketfilterfw` | mac | text | — · root |
| sysfs (`/sys/class|bus|devices`), `/proc/*`, `os-release` | linux | text, one value/file | < 5 ms · user (some root) |
| `lsblk -J`, `lscpu -J`, `findmnt -J`, `ip -j link|addr|neigh|route` | linux | **JSON** (route verified) | 5–7 ms · user |
| `udevadm info --json=short`, `--export-db --json=` | linux | **JSON**, systemd ≥ 255 | 10–50 ms · user |
| `lshw -json`, `sensors -j`, `fwupdmgr get-devices --json` | linux | **JSON** | 0.1–1 s · user |
| `smartctl --scan --json`, `-j` | linux | **JSON** | 0.5–2 s · root |
| `nvidia-smi --query-gpu --format=csv,noheader` | linux | CSV (JSON UNVERIFIED) | 0.2 s · user |
| `lsusb`, `lspci -mm|-nnk`, `iw`, `nmcli -t`, `ethtool` | linux | text; ethtool `--json` subset (base ≥ 6.10) | 10 ms · user |
| `upower -e|-d`, `dmidecode` | linux | text | 20 ms · user / root |

### L.7 Static vs dynamic; crates

- **Initial population (S)**: `identity.*`, `os.*` (version, build, host.id), `hardware.*`,
  `firmware.*`, `security.*`, `locale.*`, `software.packages/extensions/fonts`, `devices`
  inventory, `storage.disks` identity, `net.ports`. Read once at init; re-read on an install/dock.
- **Watcher (dynamic)**: `power.*` (30 s poll or IOKit power-source notification),
  `storage.mounts`/`volumes.free_bytes` (DiskArbitration; udev + `/proc/mounts` on Linux),
  `devices.usb|bluetooth|thunderbolt` (IOKit notification; udev netlink `monitor`),
  `displays.*` (reconfigure), `net.*` §23.7, `os.uptime` (computed on read). Each dynamic leaf is
  an event or a short poll; a read returns cache + age (`@stale`).
- **Crates (crates.io API, 2026-12-22)**: `sysinfo` **0.40.5** (2026-11-30) — cpu, memory, disks,
  networks, component temperatures; covers `hardware.cpu/memory`, not a facts collector.
  `starship-battery` **0.12.0** (2026-12-19) — batteries. `iokit` **0.7.0** (2026-12-10) — IOKit
  bindings. `nvml-wrapper` **0.13.0** (2026-08-31) — NVIDIA. `procfs` **0.18.0** (2025-08-30) —
  `/proc`. `udev` **0.9.3** (2025-01-23) — libudev. `psutil` **5.4.0** (2025-07-25) — process
  overview. `pci` **0.0.1** (2015) is an abandoned placeholder and `usb` **0.3.0** (2025-03-02)
  constants only → PCI/USB needs `ioreg`/sysfs or `lspci`/`lsusb`. **No crate**: fonts, printers,
  cameras, extensions, displays, locale, SIP/Gatekeeper/FileVault, services, packages — subprocess
  + parser.

### L.8 Rules for unification

1. One cell id, one shape on both platforms; `<id>` is a natural key, never an index.
2. Missing source → `unknown` with a reason token (`no-tpm`, `root-required`, `soldered`), never 0,
   never omitted. `sys.*` is read-only.
3. Collection members share one field set across platforms; extras go in a `vendor` sub-record.
4. Cost is declared per source (trivial < 50 ms, cheap < 1 s, slow > 1 s); slow sources (Fonts
   23 s, Applications 2.2 s) are background-only and cached.
5. Prefer `-j`/`-J`/`--json`; otherwise parse one command's stable text, never localized headers.
6. `net.*` (§23.7) owns addresses/routes/wifi; `sys.net.ports` is inventory only. `sys.capabilities`
   is derived, not sourced.

**Mapping to spec §7's published tree.** The names above are the research form; where v2.0 §7
publishes a shorter path, §7 wins: `sys.hardware.cpu|memory|gpu|audio` → `sys.cpu`, `sys.memory`,
`sys.gpu`, `sys.audio`; `sys.identity.{hostname,model,serial,uuid,chassis}` → `sys.hostname`,
`sys.serial`, `sys.chassis`, `sys.firmware`, `sys.board`; `sys.firmware.*` → `sys.firmware`;
`sys.power.thermals` → `sys.thermals`; `sys.net.ports` → `sys.net.ports`; `sys.displays`,
`sys.fonts`, `sys.locale`, `sys.time`, `sys.users`, `sys.security`, `sys.software`,
`sys.capabilities` unchanged.

