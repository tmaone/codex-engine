# 24 — ProgramGraph: graph protocol (v0.1)

| Field | Value |
|---|---|
| **Status** | working paper for the owner's confirmation; design + a working prototype on a 476-card sample (step F1); no model run (`NFR81`) |
| **Feeds** | spec §32 (program surface), §32.4 `ProgramSpec` cells, Annex R (`D169` per-snapshot card, `D170` host-transparent resolution), protocol `23` (§3 DAG, §4 stage 6, §5 graph), `2-R28` (sources), `2-R29` (consensus, implementation classes), `2-R31` (confidence), `2-R33` (pinned engine) |
| **Basis** | protocol `23` v1.0; `2-R28` (source yields), `2-R29` (implementation classes, 209/1,014 shared names split), `2-R31` (numeric confidence + profile lookup — implemented), P3 close-out (`bge-small-en-v1.5` int8 ONNX, CPU EP: 442 MiB peak, 5.4 ms/short doc — the embedder used here) |
| **Artifacts** | `probes/graph/` (code, README with the reproduce commands); store git-ignored under `data/graph/` (`cards/`, `graph.db`, `battery.json`, `coverage.json`); numbers in `docs/2-research/2-R34-graph-prototype.md` |
| **Not in this step** | model-filled fields (`description_synth`, prose option descriptions), per-field derivation records / `record_id` DAG (protocol 23 §3.3), subcommand nodes, incremental (record-level) rebuild, TUI surfaces, Rust `crates/` implementation |

## 1. What the graph is

The graph is the queryable form of the ProgramCards. It has **two layers and one query surface**:

1. **The per-host binding layer** — one subgraph per `(snapshot, program)`, materialised from that
   card's accepted records: program, option, value, positional, doc, reference (protocol 23 §5).
   Per-snapshot cards are authoritative for their host (`D169`).
2. **The canonical overlay** — `operation` nodes keyed by `(program name, option label)` that point
   at the per-host option nodes with `resolves_to`; one operation per behaviour, one binding per
   host. The overlay is derived **per (name, label)**, never by a cross-family majority and never
   across implementation classes (`D169`; `2-R29`: 20.6 % of shared names are different programs,
   a 9-family majority is the GNU/Linux view).
3. **The query surface** — exact graph/cell queries, the resolver that turns a behaviour into a
   host's argv fragment or a host-specific error (`D170`), and a semantic index whose hits resolve
   back to a node (and from there to a card record and its source spans).

Invariants (each is a rule the materialiser enforces, not a convention):

- **I1 — one card per (snapshot, program).** No field is merged across families into a binding.
- **I2 — cross-family agreement is an annotation.** `cons_k`/`fam_n` enter the confidence score
  only (`2-R29` §8.1, §8.2: consensus never adds an option to a card).
- **I3 — the label is the join key.** An operation exists only where the same label occurs on
  ≥2 hosts for the same name; a host whose card spells the behaviour differently does **not**
  resolve it. A missing behaviour is an explicit error, never a silent substitution (`D170`).
- **I4 — classes are labels, not merges.** `in_class` records the implementation class derived
  from owner/package evidence (`2-R29` §2: busybox, uutils, bsd, gnu, gawk, mawk, else unknown);
  class is carried on every `resolves_to` edge so a caller can refuse to cross classes if it wants.
- **I5 — every edge carries method + confidence + record id**; a low-confidence edge is visible,
  not hidden.
- **I6 — semantic hits are references.** A semantic result is a node id + score; the caller reads
  the node, the card record and its spans. The index never produces an answer on its own.

## 2. Node types

Node ids are stable strings: `type:noun[@scope][/part]`. The scope is the host (`@macos-27.3`),
so a per-host node never collides with another host's.

| Type | Key | Identity | Carries | Derived from (card field, method) |
|---|---|---|---|---|
| `host` | `host:<family-key>` | one snapshot | snapshot name, family | dataset manifest (`parsed`) |
| `program` | `bin:<name>@<family-key>` | (name, host) | snapshot, kind (binary/alias/multicall), owner, real_path, paths, synopsis text, coverage bits, card_id | `program` record + `coverage` (`parsed`) |
| `option` | `bin:<name>@<host>/option/<label>` | (name, host, label) | forms[] (form, style, attachment, literal_value), setting, arity, description, value spec, origin, label_basis, confidence object | `options[]` item (`parsed`; label `deduced`) |
| `value` | `…/option/<label>/value` | option + value | value name, kind (16-kind enum), enum_values | `options[].value` (`deduced`, kind-map) |
| `positional` | `…/positional/<order>` | program + order | name, kind, required, arity | `positionals[]` (`deduced`, low confidence) |
| `doc` | `doc:<sha256>` | content hash of the source file | kind (man/help/completions/whatis/pkgdesc/meta), file path, sha256 | `provenance.sources[]` (`parsed`) |
| `reference` | `ref:<name>(<sec>)` | unresolved SEE ALSO target | name, section, resolved=false | `references[]` with `resolved:false` (`parsed`) |
| `operation` | `op:<name>/<label>` | (name, label) across hosts | label, program, resolved host list | derived from option labels of the same name on ≥2 hosts (`deduced`) |
| `class` | `class:<bsd|gnu|uutils|busybox|gawk|mawk|unknown>` | implementation class | — | owner / real_path / doc_dir evidence (`deduced`; `unknown` is a value, not a guess) |
| `kind` | `kind:<file|dir|path|data|text|enum|regexp|number|time|…>` | value-kind vocabulary | — | `inputs[].kind`, `outputs[].kind`, `options[].value.kind` (`deduced`) |
| `capability` | `cap:<stdout|fs-read|fs-write|net|process|device|ipc|none>` | effect / host-capability vocabulary | — | `outcome.effects[].kind` (`inferred`, confidence 0.3 today) |
| `config` | `config:<path>` | the configuration path template as documented (`/etc/paths`, `/etc/paths.d/*`, `~/.ssh/config`, `~/.ssh/`) | kind (file/dir/glob), role (config/state/cache/data/runtime/other), format, access (read/write/read-write), description | `config_files[]` items (`parsed` from man FILES; role/format `inferred` by rule) — one shared node per path, first writer keeps the props, per-program facts ride on the edge (2-R41) |
| `envvar` | `envvar:<NAME>` | the variable name (`SSH_AUTH_SOCK`) | kind (path/string/bool/number/enum/list/other), default, values, required, description | `env_vars[]` items (`parsed` from man ENVIRONMENT, `extracted` from help, `inferred` from inline mentions) — one shared node per name, per-program facts on the edge (2-R41) |

A `host-capability` in the sense of “can this host do X” is **not** a stored node attribute: it is
answered by resolving operations across the installed hosts (§5.5). A stored `capability` node
holds only the effect vocabulary a program *requires* (`requires` edge). If a later round needs
per-host capability facts (filesystem supports xattrs, kernel has zstd, …) they get their own
node type `hostcap:<host>/<name>` and a `provides` edge from the host — deliberately not invented
here because nothing in the dataset measures it.

## 3. Edge types and their derivation

Every edge: `src`, `dst`, `type`, `label`, `method`, `confidence` (numeric when the rule is
scored), `record_id` (sha256 of the tuple that produced it — the idempotency key, §9),
`props` (JSON). “Deterministic?” answers whether the edge is a pure function of the card records.

| Edge | From → to | Card fields | Rule | Deterministic? | Confidence |
|---|---|---|---|---|---|
| `in_host` | program → host | `program.snapshot` | one edge per card | yes | 1.0 |
| `in_class` | program → class | `program.owner`, `program.real_path`, `coverage.docdir` | owner/real_path evidence: busybox, cargo/coreutils (uutils), bsdtar/libarchive/com.apple (bsd), coreutils/util-linux/findutils/gnu (gnu), gawk, mawk, else `unknown` (`2-R29` §2) | yes | 1.0 (0.2 when `unknown`) |
| `has_option` | program → option | `options[]` | one per accepted option item | yes | option score (`2-R31`) |
| `takes_value` | option → value | `options[].arity`, `.value` | one per option with a value spec; label `<kind>:<name>` | yes (kind is `deduced`) | option score |
| `has_positional` | program → positional | `positionals[]` | additive to 23 §5 (positional nodes need an owner edge) | yes | 0.3 (operand parse is approximate) |
| `equivalent_to` | option → option | two options of the same `(name, label)` on different hosts | star: canonical host (alphabetically first host key) → every other host's option; `props.rule = same-(name,label)-across-hosts`. Intra-card alias forms (`--sort=general-numeric`) are kept as forms of one option, not as separate nodes, so no intra-card edge is produced by the deterministic builder (D168 grouping is a view over forms) | yes | 1.0 (a label match; meaning equivalence is the label map's claim, not this edge's) |
| `resolves_to` | operation → option | `options[].label`, host, forms, arity, setting, value kind | one per host holding the label; `props` carries host, class, forms, arity, setting, value_kind | yes | 1.0 |
| `sees_also` | program → program, or program → reference | `references[]` | resolved when the target program has a directory in the same snapshot; otherwise `ref:<name>(<sec>)` stub, kept (never dropped) | yes | 1.0 (the edge); target resolution is a snapshot fact |
| `documented_by` | program → doc; option → doc | `provenance.sources[]` (program: option/synopsis/reference sources; option: first man source) | deduplicated per (from, doc) | yes | 1.0 |
| `provides` | program → kind | `outputs[].kind` | unique per (program, kind) | yes (outputs are `deduced`) | 0.3 |
| `consumes` | program → kind | `inputs[].kind` | unique per (program, kind) | yes | 0.3 |
| `requires` | program → capability | `outcome.effects[].kind` | unique per (program, effect kind) | yes, but the effects themselves are `inferred` in this prototype | 0.3 |
| `reads_config` | program → config | `config_files[]` item | one per (program, path) in the card; `label` = path, `props` = kind, role, format, access, description, evidence | yes (item extraction is deterministic; role/format are rule-inferred) | item `confidence_detail.score`: 0.9 man FILES, 0.6 help, 0.3 inline |
| `reads_env` | program → envvar | `env_vars[]` item | one per (program, name) in the card; `label` = name, `props` = kind, default, required, related_option, description, evidence | yes (item is deterministic; kind/default are rule-inferred) | item `confidence_detail.score`: 0.9 man ENVIRONMENT, 0.6 help ENVIRONMENT block, 0.3 inline mention |

Additive edges (not in 23 §5, kept because the model needs them): `in_host`, `in_class`,
`has_positional`. They are one-line rules in the same materialiser.

**Non-edges (deliberately absent).** No edge joins two options across implementation classes on
the strength of documentation consensus; no edge is created from a single host's label to another
host's option; no model-derived field contributes an edge in this prototype (`description_synth`
is `pending`, so it materialises nothing — 23 §4.7).

## 4. Keys and stability

- `label` is the only join key across hosts. It comes from `label-map-v1` (`probes/graph/labels.py`):
  a long form gives the label directly (dashes stripped, lower-cased, `_`→`-`); a small overrides
  table covers conventional names (`--help → print-help`, `--output → output-file`, `--reverse →
  reverse-order`, …); a **short-only option gets `short-<letter>`**, an explicit placeholder.
  Unique within a card (dedupe suffix `-2`).
- A rename of the map is a new mapping version: the label key changes, so operations re-derive and
  old operations are dropped in the same build. No in-place edit (protocol 23 §2.7).
- `record_id` = sha256 over the inputs of the edge (card_id, label, host, kind…). Re-running the
  build with an unchanged card produces identical ids; a changed card replaces only its edges.
- Option ids use the label, not the primary form: `bin:sort@macos-27.3/option/general-numeric-sort`.
  A host that documents `-g` only and a host that documents `-g/--general-numeric-sort` produce the
  same option id, which is what makes the operation overlay a set-operation over ids.

## 5. The operation / canonical layer (D168–D170)

### 5.1 Two layers, one vocabulary

```
        operation  op:sort/general-numeric-sort            <- behaviour, host-independent
             │ resolves_to  (host, class, forms, arity, setting, value_kind)
   ┌─────────┼──────────────┬──────────────────┐
bin:sort@macos-27.3  bin:sort@ubuntu-26.04  bin:sort@fedora-45   (option nodes, per-host spellings)
(general-numeric-sort: -g, --general-numeric-sort, --sort=general-numeric)
```

- `operation` nodes exist for every `(name, label)` held by **≥2 hosts** in the graph. A label on a
  single host stays an option only: there is no canonical claim to make.
- The overlay is **class-aware**: `resolves_to` carries the host and the host's class; an operation
  whose holders span classes (measured: 1,275 of 1,758 operations in the sample) is not authority
  for any one of them, it is the vocabulary that lets a logical call name a behaviour.
- The operation key is still `(name, label)` — not a global verb. Two different programs both
  labelling an option `verbose` produce two distinct operations; a global cross-program vocabulary
  is a later question (§11 Q2).

### 5.2 D168 — atomic records, derived grouping

`options[]` stays one record per documented spelling-group (`forms[]` with per-form attachment and
literal values). `--sort=general-numeric` is a form of the `-g` option with `literal_value`, not an
option of its own (rule: the attached value is lowercase, has no alternation, and is a substring of
another long form in the same tag — `general-numeric ⊂ general-numeric-sort`). Equivalence between
options is a derived edge (`equivalent_to`), recomputable without touching records.

### 5.3 D169 — per-snapshot card, class overlay

The per-snapshot card is authoritative; the class overlay is derived, never stored over the card.
A behaviour in class `gnu` is not evidence for class `bsd`; `2-R29` §6 measured that
consensus-adopted names are in the other host's binary 2.2 % of the time on macOS. Consequence for
the graph: **an operation may resolve on 2, 3 or 4 of the 4 classes, and the missing ones are
errors** (sample: 1,253 operations resolve on 2 hosts, 458 on 3, 47 on 4).

### 5.4 D170 — resolution is host-transparent

A logical call names a behaviour: `resolve(name="sort", label="general-numeric-sort")`. The
resolver, per installed host:

1. look up `op:<name>/<label>`; if it does not exist and the program label is single-host, treat as
   `behaviour_unavailable_on_host` on every host that does not hold the option;
2. for each requested host (`installed` = the host nodes of the graph), check the program node
   `bin:<name>@<host>`:
   - absent → `{"ok": false, "error": "program_not_installed"}`;
   - present, no `resolves_to` on that host → `{"ok": false, "error":
     "behaviour_unavailable_on_host", "class": …, "message": "… no substitution is made"}`;
3. otherwise read the option node's forms and render the **argv fragment**:
   - pick the spelling: the first long form (`--…`), else the first short form; further forms go
     out as `equivalents[]` (e.g. macOS: `-g`, `--sort=general-numeric`);
   - `arity == nullary` → the bare form (`--general-numeric-sort`);
   - `arity == one` → `--opt=V` when `setting == --arg=V`, `--opt V` (or `-o V`) when separate,
     with `value` given or the placeholder `<value-name>` from the value node;
   - `arity == optional` → `--opt[=V]` for a long form, `-o [V]` for a short form;
   - the fragment is returned with the option node id, its class, the full forms, arity and value
     kind so the caller can render a full command, not just a flag;
4. no fallback to another label, another spelling or another class. If a host has the program but
   not the label the answer is the error, even when the same option obviously exists under a
   short-only placeholder (`alpine-3.24: sort -g` is labelled `short-g`, so
   `general-numeric-sort` is unavailable there — see §10, the vocabulary gap is the first F2 fix).

### 5.5 Capability queries across installed hosts

“Capability across hosts” is the resolution matrix of one behaviour:

```
caps: tar / zstd →  macos-27.3  --zstd
                    ubuntu-26.04 --zstd
                    fedora-45   --zstd
                    alpine-3.24 ERROR behaviour_unavailable_on_host
```

The same matrix for a whole program is the per-host list of its operations; for the corpus it is
`operation × host` coverage (sample: 7,032 pairs where the program is present, 4,068 resolved,
2,964 missing — alpine 1,487, macOS 1,006, ubuntu 248, fedora 223). Every missing pair is a
vocabulary gap or a real implementation difference and is reported as one; neither is silently
filled from another class.

## 6. The `see_also` reference graph

- Source: the man page's SEE ALSO section — `.Xr name sec` macros and `name(sec)` text in the
  rendered section (help2man writes `.BR name (1)`; the renderer concatenates so the regex sees
  `name (1)`).
- `resolved: true` when `programs/<target>/` exists in the same snapshot → edge to
  `bin:<target>@<host>`; otherwise the edge goes to `ref:<name>(<sec>)` and the stub stays.
- Sample: 1,325 `sees_also` edges, 705 resolved, 620 stubs (47 % of references point outside the
  119-name sample, so they are stubs by construction, not missing data).
- The graph is *per host*: macOS sort → comm, join, uniq; fedora sort → shuf, uniq. A cross-host
  union of neighbours is a query (`seealso` over the four hosts), not an edge, so a BSD-only
  neighbour never appears as a fact about a GNU host.
- `2-R28` measured SEE ALSO on 48–98 % of pages; a page without one yields no edge (not an error).

## 7. Query surface

### 7.1 Exact queries (SQL over the node/edge tables; all under 3 ms in the sample)

| Query | Shape | Example |
|---|---|---|
| by name | program node, options, operations | `options sort --host macos-27.3` → 36 options with forms, arity, kind, score |
| by label | option nodes matching a label, grouped by program | “which programs have an option labelled `verbose`?” → 28 programs / 60 option nodes; “`output-file`” → 5 programs / 11 option nodes |
| by kind | programs that `consumes`/`provides` a kind, optionally with a label | `pattern --provides data --label output-file` → 11 cards |
| by class | programs `in_class` a class, or options of a class | `SELECT … WHERE class='busybox'` |
| operations | operations of a name with per-host resolutions | `operations sort` → 31 operations, e.g. `general-numeric-sort` → 3 hosts ok, alpine error |
| capability | resolver matrix | `caps tar zstd`, `resolve sort output-file --value out.txt` → `--output=out.txt` on macOS/fedora, `--output out.txt` on ubuntu (uutils separate attachment), alpine error |
| references | `sees_also` neighbours with resolved/stub | `seealso sort --host fedora-45` → shuf (stub), uniq (resolved) |
| ranges | the cell space of §32.4 | `bin.sort.spec.options.general-numeric-sort.value.kind` reads as `option.value.kind` on the same node |
| config path (v1.1) | programs with a `reads_config` edge to this path (exact or under it, `path/*` matches by prefix) | `config /etc/paths.d` → every card whose FILES section documents a path under `/etc/paths.d`; `config ~/.ssh/config` → the programs that document the per-user ssh config |
| env var (v1.1) | programs with a `reads_env` edge to this name (`PREFIX*` matches by prefix) | `env SSH_AUTH_SOCK` → the programs that document `SSH_AUTH_SOCK`; `env 'MAN*' --prefix` → man-db/man variables |
| operational aggregates (v1.1) | most widely used paths / variables | `top_env_vars`, `top_config_paths` → e.g. `PATH` on N program cards, `/etc/…` on M (2-R41 §4) |

The cell notation maps to nodes: `bin.<name>@<host>` → `option/<label>` → `value`; nothing in the
graph is queryable only through semantic search.

### 7.2 Semantic query

- **Unit.** Two unit kinds, both resolving to a node: `program` (1,331 chunks = 2.8 per card:
  synopsis + description + option summary, chunked at ~1,100 chars) and `option` (4,900 units =
  one per option: `label (forms): description`). 6,231 units for 476 cards.
- **Embedder.** `bge-small-en-v1.5` ONNX int8, 384-d, CLS pooling, CPU execution provider — the
  model measured in close-out probe P3 (int8 33.8 MB file → 442 MiB peak RSS, 5.4 ms per short
  doc, 88 ms per 512-token doc; CoreML rejected: 3× slower, 13× larger). The file is not in the
  repo: the build looks in `$CODEX_BGE_DIR`, `data/graph/models/bge-small-en-v1.5/`, then the
  scratch dir, and **records the sha256** (`bf64d054…c1197` here, same file as P3). Measured on
  this build: model load 0.1 s, 6,231 units embedded in 111.6 s (**17.9 ms/unit** in batches of
  16 with padding), DB 27.7 MB total.
- **No model file → TF-IDF fallback.** A pure-numpy unigram+bigram TF-IDF, l2-normalised
  (`embed.TfidfEmbedder`), same table, `embedder_kind: tfidf-fallback` recorded. Query vectors
  must match the index kind: a bge index queried without the model raises instead of mixing
  spaces.
- **Hybrid rule.** Semantic scores are a ranking prior only: callers filter by `kind`, `host`,
  `class`, label and kind *before* or *after* ranking, and every hit carries `ref` (node id) +
  `text`. Sample latencies: 2.0–3.6 ms per query (one 384-d embed ≈ 1.9 ms + 6,231 × 384 dot).
- **Known failure modes (measured, see 2-R34):** short option descriptions are lexically thin —
  “count the number of lines in a file” surfaces `head --lines`, `egrep --count`, not `wc`;
  “show hidden files” surfaces `tar --show-omitted-dirs` above `ls --all`; program chunks and
  option units compete in one ranking (an option can outrank its own program). A cross-encoder
  rerank and label-filtered reranking are F2 work; the index is small enough (all 9,503 cards
  ≈ 13 units/card ≈ 124k units ≈ 37 min single-process at 17.9 ms) that a full rebuild is a batch
  job, not an interactive cost.
- **Scale arithmetic (modelled):** 6,231 units × 384 dims × 4 bytes ≈ 9.6 MB raw vectors per 476
  cards → ≈ 190 MB for all snapshots at the same unit rate; a brute-force dot over 124k × 384 is
  ≈ 48 M multiply-adds per query, still single-digit milliseconds in numpy.

## 8. Confidence on the graph (2-R31)

- Every option node carries `confidence: {score, bucket, basis[], calibration, profile_key,
  profile{in_man, in_help, in_comp, in_mopt, parsed, has_desc, arity, cons_k, fam_n}}`.
- `score` = the 2-R31 evidence-profile lookup on the platform table (macOS / Linux), smoothed
  `(hit + 5·base)/(n + 5)`, else the published logistic weights (macOS `weights_v2`, Linux
  provisional weights), else the platform profile table again. `bucket` is **read from the score**
  (high ≥ 0.65, medium ≥ 0.40, low < 0.40); the protocol-23 enum stays in `provenance.confidence`
  as the source-derived bucket, so existing consumers are unaffected.
- `cons_k` = other sampled families whose man/help docs list the same long form for the same name
  (computed in a pre-pass over all cards); `fam_n` = sampled families that ship the program.
- Calibration names are recorded per node (`conf-v1:macos:profile`, `conf-v1:linux:logistic`, …):
  sample 4,900 options → profile 2,591, logistic 2,309; buckets high 1,485 / medium 2,760 /
  low 655. Linux weights are the provisional ones 2-R31 says not to ship; they are labelled, not
  trusted silently.
- Option-level edges (`has_option`, `takes_value`, `documented_by`) inherit the option score;
  structural edges (host, class, doc, resolves_to, equivalent_to) are 1.0; `deduced` semantic
  edges (`provides`, `consumes`) and `inferred` (`requires`, positionals) are 0.3 and say so.
- A resolver does **not** refuse a low-confidence option today. If the owner wants a floor, the
  rule belongs here: refuse below `score < 0.40` with `low_confidence_behaviour` — an open
  question (§11 Q5).

## 9. Storage, materialisation and rebuild

- **Tables.** `nodes(id, type, name, program, family, class, label, props)`,
  `edges(src, dst, type, label, method, confidence, record_id, props)`,
  `units(unit_id, kind, ref, family, program, text, vec, norm)`, `meta(key, value)`. SQLite so the
  store is one git-ignored file; indexes on `(src,type)`, `(dst,type)`, `(type, program, family,
  label)`.
- **Build order.** (0) hosts, presence and `long_docs` pre-pass; (1) nodes and card-local edges per
  card; drop placeholder program nodes that `sees_also` created for names with no card;
  (2) operation overlay + `equivalent_to`, after all cards are in, because operations are a
  set-operation over hosts; (3) semantic units. Measured: 476 cards → 9,984 nodes, 20,410 edges
  in 0.48 s; semantic index 112 s.
- **Idempotency.** Node ids are derived from card keys, edge `record_id` from the tuple that
  produced it. The prototype rebuilds the whole store (`build()` deletes the file); record-level
  incremental replacement — delete edges `WHERE record_id = ?` and re-emit — is a straight
  consequence of the ids and is **not** implemented yet (F2, §10).
- **What is a view, not a fact.** Operation nodes, `equivalent_to`, class nodes and the overlay's
  host lists are recomputable from the option nodes alone; nothing is stored only in the overlay.

## 10. What the prototype implements

| Piece | State |
|---|---|
| Card stages 0, 1, 2, 4, 5 for a card | implemented (`cardbuild.py`); 4,900 options over 476 cards; gates G1 458/476, G2/G3/G4 476/476, G8 (400–1000 words) 107/476 |
| Per-field records, `record_id` DAG, `provenance.jsonl` (23 §3.3) | **not implemented** — merged view only; card JSON carries envelopes with method/confidence but no field records |
| `description_synth`, prose residue, model fields | not run (`pending` placeholder) |
| roff reader | mdoc `.It` blocks, man(7) `.TP`/`.IP`, inline `Fl` (SYNOPSIS + DESCRIPTION), SEE ALSO `.Xr`/text; not tbl option tables, not `.so` page resolution (stubbed pages are skipped, the target page is used when the dataset has it), no general roff |
| help reader | busybox tab table, aligned columns, clap blocks, usage-line bundles; not multi-column layouts with wrapping, not subcommand help |
| completions | `harvest/census_completions.py` parsers reused; macOS completions enrich only (GNU-variant documents, 2-R28), Linux completions may add forms at low confidence |
| operation overlay, resolver, capability matrix | implemented; measured vocabulary gap 2,964 of 7,032 (operation, host) pairs (33 % of option labels are `short-<letter>` placeholders, all on busybox/macOS short-only flags) |
| confidence | implemented (2-R31 profile lookup + logistic fallback) |
| semantic index | implemented (bge-small int8 ONNX; TF-IDF fallback); no rerank, no filters beyond kind/aggregate |
| positionals, inputs, outputs, outcome.effects | deterministic, low confidence, approximate (operand parse from SYNOPSIS/`.It Ar`) — the weakest part of the card layer |
| incremental rebuild | not implemented |

## 11. Open questions for the owner

1. **Short-only labels.** 1,630 of 4,900 options (33 %) are `short-<letter>` placeholders; every
   alpine `busybox` option and most macOS short flags are among them, which is the entire cause of
   the 1,487 alpine vocabulary gaps. The fix is a curated `label-map` for short-only options (23 Q7)
   — owner-curated or model-proposed with a closed review? Until then those behaviours are
   unresolvable across classes by design.
2. **Operation granularity.** `(name, label)` keeps `sort.verbose` and `ls.verbose` as different
   operations. Should there be a third layer — a cross-program behaviour vocabulary (`verbose`,
   `recursive`, `output-file`) that operations roll up to — or is cross-program semantic search
   enough?
3. **Same label, different meaning.** `check` on sort means “test sortedness”; another program's
   `check` may mean something else. Label collisions across programs are harmless today because
   the name is part of the key. Inside one name, a label that two classes document with different
   semantics is not detected — is a manual `label → semantics` note needed, or is the class gate
   sufficient?
4. **Operation for single-host labels.** Today a label held by one host has no operation node.
   Should a “class-local operation” exist so class-local behaviours are first-class queryable?
5. **Confidence floor in the resolver.** Refuse below 0.40, or always return and let the caller
   decide?
6. **`requires` / capability vocabulary.** `outcome.effects` is `inferred` in the prototype
   (stdout + fs-read/write from inputs/outputs). Is a per-host capability vocabulary (`hostcap`
   nodes: xattrs, zstd, ACLs, …) wanted, with `2-R29`'s class evidence as its first source?
7. **Value vocabulary in the overlay.** `--check=quiet` exists on three hosts but `quiet` is a
   value of the option, not a node. Should option enum values be value nodes shared across hosts
   (so “check quietly” resolves)?
8. **Semantic units.** One unit per option + chunked program text is a starting point; the
   measured misses are lexical, not semantic. Add a reranker (P3: `bge-reranker-v2-m3` int8,
   933 ms / 10 candidates, 1.70 GB), or keep retrieval cheap and make the LLM/grammar layer do the
   disambiguation?

## 12. Files

- `probes/graph/` — `roff.py`, `helptext.py`, `labels.py`, `cardbuild.py`, `build_cards.py`,
  `graph.py`, `embed.py`, `build_graph.py`, `query.py`, `run_battery.py`, `README.md`.
- v1.1 additive (`2-R41`): `config` / `envvar` nodes and `reads_config` / `reads_env` edges in
  `graph.py` (`build()` pass 1), `Graph.programs_reading_config` / `programs_using_env` /
  `top_env_vars` / `top_config_paths`, `query.py config|env`, battery `Q13–Q17`.
- `docs/2-research/2-R34-graph-prototype.md` — the prototype report: verdict, numbers, what the
  deterministic layer reaches, what needs the model, limits, F2 needs.
- Store (git-ignored): `data/graph/cards/` (476 cards + manifest + build stats), `data/graph/graph.db`,
  `graph_build.json`, `battery.json`, `coverage.json`.

## 13. Amendment — the `doc` node (2-R45, protocol 27 §5)

The graph now carries the **documentation corpus** as first-class nodes, beside (not instead of) the
existing `doc:<sha256>` source nodes that a card's provenance points at.

- node `doc:<family>/<section>/<name>` — type **`doc`**, `label` = level, `props`: `doc_id`, `family`,
  `section`, `level`, `name`, `title_line`, `summary`, `has_options`, `n_options`, `n_files`,
  `n_env`, `words_desc`, `mentions[]`, `config_paths[]`, `knobs[]`, `card`, `sha256`, `file`,
  `compression`. The family attribute is the graph family key (`ubuntu-26.04`); `props.family` is
  the short name (`ubuntu`).
- support node types: **`level`** `level:program|system|development`; **`api`** `api:<name>` (the
  development-level page name, shared across families); **`knob`** `knob:<knob>` (2-R43 index);
  **`lingual`** `lingual:<subject-id>` (2-R44 store, when present).
- edges: **`belongs_to_level`** doc → level (46,548); **`documents`** doc → `bin:<name>@<family>`
  for a command page (man 1/1p/1m/8) whose name (or NAME alias: `bzip2, bunzip2`) is a card of
  that family, and the card node exists (6,300); **`describes_format`** doc → `config:<path>` when
  the man 4/5 page name equals the
  basename of a config path seen on cards — conservative (442 edges, 110 paths);
  **`describes_knob`** doc → knob where `LINGUAL-system.json` names the page (62 edges, 49 knobs);
  **`describes_syscall`** doc → api for every development-level page (30,952);
  **`see_also`** doc → doc, resolved refs only (95,735; 24,776 stubs are counted in `DOCS-parse.json`
  and stay out of the graph); **`is_source_of`** doc → lingual asset for the pilot store (77).
- note the spelling split: card references stay **`sees_also`** (card → program/ref); doc references
  are **`see_also`** (doc → doc, protocol 27 §5).
- build: pass 1b in `graph.build()` reads `data/docs/<family>/_manifest.jsonl`; `GRAPH_NO_DOCS=1`
  builds the same graph without the doc pass (battery A/B). Build cost: 43 s for 9,503 cards +
  46,548 docs (the doc pass adds ≈ 3 s).
- query surface (`Graph` + `query.py`): `docs [level] [--family f]` (counts + list), `doc_counts()`,
  `docs_by_level()`, `docs_not_attached()` (no `documents` edge), `docs_mentioning(term)`
  (`ssh_config`, `systemd`, `launchd`, `sysctl`, `sudoers`, …; indexed `mentions` + name/summary).
- the battery is unchanged by the doc pass: 29/29 queries identical with and without docs on the same
  cards (`DOCS-graph.json` · `battery.docs_vs_no_docs_same_cards`).
- store: `data/docs/` (git-ignored), `probes/docs/{inventory,parse,graph_docs,merge_docs}.py`,
  `DOCS-{inventory,parse,graph,missing}.json`.
