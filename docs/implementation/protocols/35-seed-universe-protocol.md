# 35 — Seed Universe Protocol (draft v0.1)

Status: **draft v0.1 (round 32, 2-R82), amended 2-R83 (round 33)** — Q105 as a build-time asset
(§2, §9, §10); owner-directed 2026-12-27 (the seed-universe distribution — a new requirement that
reframes Q105). Companion to `28` (claims), `34` (capability accounting), `26` (lingual), `29`
(routines), `31` (capabilities), `32`/`33` (surfaces), `27` (docs).
**Nothing is built yet** (§12 names the build).

Owner brief (2026-12-27, summarised): *"we distribute the seed universe — in `[all]` — everything
accounted for: all landscapes, all hosts, all families, all programs, all development, all
systems, all packages. It is a highly compressed/archived seed fetched from the git repo upon
install, extracted into a cache, highly optimised for recall/query/index/retrieval/execution/
chains/macros/language/linguistic/checks/params/envs — none excluded; immediately hookable to the
daemon, users, agents or TUIs, runnable on the spot."* Motivation: (1) a macOS user wanting to
manage, capture and administer remote Linux hosts — with codex-engine running there or with none
on the host (our harvesters/mechanics support that) → a **linux superpack** with everything, even
if unused locally; (2) a purely local universe per family — the host's own universe as a
compressed seed. Synthesised by us at build time; reproducible by anyone on a host (native macOS
or native Linux) from our build process, which needs the host mechanics available (llama.cpp, HF
tokens for model download, the fetch mechanics for the expected universe of that host) — and
reproducible here for every host's seed too.

---

## 1. Definitions — one accounted universe, platform pack scopes (2-R93 amendment 2026-12-29)

| Term | Definition |
|---|---|
| **accounted universe** | everything the system has accounted for: all landscapes (baseline, container, development, package-manager, OS-services), all hosts and families (macOS + the 8 Linux families), all programs, all development toolchains, all systems (51 classes), all packages, all capabilities, docs, claims, lingual assets, routines and mechanics. Nothing excluded (§2). |
| **seed** | the packed, content-addressed, read-only form of the accounted universe for one scope: the material a daemon, user, agent or TUI reads at runtime **without a harvest, a produce or a model**. A derived view: every seed byte traces to a claim (or to a declared recipe) — the seed is never a new truth. |
| **seed pack** | one distributable unit: `seed-<scope>-<revision>.tar.zst` + `manifest.json` + `manifest.sig` (§3). The unit of fetch, integrity, cache and mount. |
| **platform pack** | scope `darwin` or `linux` (owner, 2026-12-29, 2-R93 §11). **`darwin`** = the macOS family's universe (macos-27.3-arm64 today, amd64 after v1). **`linux`** = the union over the accounted Linux families (8 today): every program/doc stored once as the **canonical variant** plus per-family override records where it differs (measured: 4,695 distinct programs across 10,311 family instances; one-variant-only 785 MB vs 1,942 MB raw cards). The host's platform pack is fetched by default; the other platform is fetched on request (ssh / containers / cross-platform management). A Linux pack is valid for any of the accounted Linux families; the host overlay selects its family variant. |
| **host overlay** | scope `host` — this concrete host's layer over its platform pack: the installed set (selection), kernel availabilities, T2 readings, T3 observed state, probe runs, and any **local rebuild** items (tagged `host-local`). Read/write; the platform pack stays read-only. |
| **superpack** | scope `all` — darwin + linux (+ the cross-family/platform layers: equivalents, capability layer, lexicons, routines, macros, mechanics). One download for a user who manages hosts of both platforms. |
| **component / delta pack** | optional overlay: a lingual release, a new capability census, a batch of knob deltas; references its base by digest. |
| **seed revision** | `seedrev` = `seed_schema` + `revision` + `requires` (feature set, §8). The compatibility unit. |
| **seed cache** | the extracted, read-only directory `data/seed/<scope>/<revision>/`; regenerated from the pack, disposable, never the truth. |
| **mechanics** | the scripts and command templates packed into the seed (adapters, harvesters, verification, execution forms) so the same thing can be done on another host. |

**Scope lattice.** `platform ⊂ all`; `host overlay ⊂ host view`; `all = darwin + linux`.
A scope resolves its layers in order — universe → platform pack → host overlay → delta — and a later
layer never silently overrides an earlier one: a disagreement is a conflict group and follows the
conflict rule (protocol 28 §12). Default at install: the host's platform (darwin kernel → `darwin`,
linux kernel → `linux`); the other platform is requested explicitly.

---

## 2. What is in the seed — the whole accounted universe

| Content | Source today | Packed form | Serves |
|---|---|---|---|
| **cards** | `data/cards*` — 26,463 valid (12,877 baseline + 13,586 dev), schema v1.2 (`subcommands[]`, 8,381 nodes) | `store/cards/<family>/` sharded JSONL, zstd | recall, query, retrieval |
| **docs corpus** (27) | doc pages, sections, spans with anchors | `store/docs/<family>/` + spans | recall, retrieval, checks |
| **claims ledger** (28) | 2,614,915 claims, 4.92 GB JSONL + 1.72 GB SQLite; 17 T7 sources / 797,940 claims; statuses active, conflict, proposed, superseded | columnar shards per (source, subject class), dictionary-encoded, zstd; indexes (`claims.db`) rebuilt at extract or shipped | query, retrieval, checks |
| **capability layer** (34, 31) | 195 records / 7,361 members; matrices (CAPOP 200 cells, CAPCENSUS programs/system/dev/engine), levels, `how` templates, forms, equivalence (curated 89) | `store/cap/` | execution, chains, query |
| **lingual assets** (26) | accepted text of the 17 kinds, with anchor, metrics, gate result, release | `store/lingual/<release>/` | linguistics, retrieval |
| **T7 text** | **not in the pack** — a build-time asset: claims, pointers, hashes, attribution, licence ledger travel; the texts are fetched at their latest versions during the build and during a user's distributed build, cleaned, pointed to and cached for ingestion (2-R83, §9) | `store/text/` pointers + hashes only; `LICENCES.json` | retrieval, linguistics |
| **embeddings / indexes** | unit texts (C0/O2/D2/E0/K0), vectors, lexical-first intent index, capability lexicon (2,121 phrasings), idf tables, eval sets (76 capability cases; LINGUAL-cases-v2 599) | `index/` (binary vectors + tables) | index, retrieval, recall |
| **lexicons / enums** | verb synonyms 85, object nouns 44, cue phrases 832, program index 2,041, id aliases 26, short-label-map, census verb×object tables; all enums (status, vtype, tier, method, level, kind, phase, verdict) | `store/lex/`, `store/enums.json` | query, linguistics, checks |
| **graphs** (24) | program graph nodes/edges, system correspondence (8 domains), service relations, equivalence graph | `store/graph/` | query, chains |
| **routines, chains, macros** (29) | routine definitions + per-family binding tables, step capability, pre/post checks; named chains; parameterised macros | `store/routines/` | chains, macros, execution |
| **system surface** (33) | 51 classes, 452 enumerators, per-family modes and enumerator forms | `store/surface/` | execution, params, envs |
| **packages** (34) | 20 ops × 10 managers = 200 cells, forms, key options, non-interactive / dry-run, privilege, exit semantics + outcome contracts (34 §14) | `store/packages/` | execution, chains |
| **params** (25) | knob definitions (type, default, value domain, layer) 46,429; env vars; config paths; per-host observed values (overlay deltas) | `store/params/`, `store/obs/<host>/` | params, envs |
| **mechanics** | adapters, harvesters, capture + verify scripts (32 §4), seed builder, validators, rendering of command forms | `store/mechanics/` | execution, remote hosts (§6) |

**None excluded** is measured, not asserted: the census closure of protocol 33/34 §5 (universe,
designed, covered, residue, negatives, levels, field completeness) is the seed's own coverage
check — a store count below its census count fails `seed verify`.

---

## 3. The pack — format, manifest, signature, cache

```
seed-<scope>-<revision>.tar.zst
  manifest.json          profile, layers, files[], chunks[], counts, licences, requires
  manifest.sig           detached ed25519 signature (release key pinned in the daemon)
  LICENCES.json          the licence ledger (§9)
  BUILD-RECEIPT.json     inputs, tools, output digest (§7)
  index/                 claims.db, capability index, lexicon tables, vectors
  store/                 cards docs claims cap lingual text graph routines surface packages params obs mechanics
```

**Manifest** (schema `seed-manifest/0.1`): `seed_schema`, `scope` (`darwin|linux|host|all|delta`),
`family`, `host`, `revision`, `built_at`, `builder` {version, commit}, `layers[]` {scope, revision,
sha256}, `files[]` {path, sha256, bytes}, `chunks[]` {sha256, bytes, refs}, `counts` per store,
`licence_expression` + `licence_summary` (text claims by licence and mode), `requires[]` (features,
§8), `sha256` of the archive.

**Packing.** q111 answered (2-R89): **one deterministic `tar.zst` per scope** — sorted entries,
zeroed mtime/uid/gid, fixed modes, zstd level ≥ 19 (level calibrated in B8). **No content-defined
chunking in v1** (casync/nix-casync are archived; the 10.4× compression already beats a chunked
store); an optional TOC-in-skippable-frame is a later addition for big doc packs. Packs are per
scope (`capability`, `lingual`, `docs`, `graph`; family packs per family); an amendment is a new
revision = a new pack (current + previous kept), not a delta of chunks. The manifest lists
`files[]` {path, sha256, bytes}; the optional `chunks[]`/dedupe table is deferred with CDC. On
extract a missing file is an error, never a silent gap.

**Fetch and cache.**

```
codex-engine seed list
codex-engine seed fetch <scope> [--rev R]     download → verify archive sha256 → verify signature
                                              → extract to tmp → per-file sha256 → atomic rename
codex-engine seed mount <scope>               resolve layers (all → family → host → delta)
codex-engine seed verify <scope>              counts vs census, licences, round-trip queries
```

- **Where it comes from**: the git repo release (release assets attached to a tag) plus
  `seed/index.json` in the repo listing every published scope: revision, history, sha256, bytes,
  `requires`. At install the installer fetches the scope that matches the host (host pack) and
  offers the superpack; a missing network leaves the scope absent and says so — the system then
  runs from the stores (the ledger is rebuilt by migration, as today).
- **Integrity is all-or-nothing** (protocol 32 §5 style): archive sha, signature, every file sha;
  any failure rejects the pack and extracts nothing into place.
- **Cache**: read-only, digest-named, N-1 revisions kept, disposable (re-extract). The pointer
  `data/seed/current` → `<scope>/<revision>` is swapped atomically.

---

## 4. Optimisation targets — what the seed is packed *for*

Every target names the artifacts that serve it and the measure that keeps it honest (numbers are
produced by code; the ones in brackets are today's measurements, not seed numbers yet — B8).

| Target | Artifacts in the seed | Measure |
|---|---|---|
| **recall** | the whole accounted universe in the pack (§2); nothing excluded | coverage counts equal the census closure (cards 26,463; 5,094 program cells; 195 capability records; 46,429 knobs) |
| **query** | capability layer, forms, aliases, levels, lexical tables | the 76-case capability eval from the seed: hit@1 91.7 %, hit@3 95.8 %, abstain 4.2 %, median ~2 ms (2-R79/80) |
| **index** | prebuilt `claims.db`, capability/lexicon tables, vectors | extract → ready seconds, index bytes, rebuild time |
| **retrieval** | unit texts + vectors + lexical-first intent index + rerank inputs (2-R47/2-R72) | runtime eval (71 cases), retrieval bench after the A4 rework |
| **execution** | `how` templates per family (forms, flags, privilege, preconditions), outcome contracts (34 §14) | `how` 90/91, e2e 98.1 % |
| **chains** | routines (29) + per-family binding tables + check steps | routine resolve rate; chain dry-run coverage per family |
| **macros** | named, parameterised chains with an input schema | count; substitution tests; runs without edit |
| **language / linguistic** | lingual texts (17 kinds), gate results, lexicons, enums | gate pass rates; lexicon hit rates (2-R80) |
| **checks** | validators (claim schema, anchors, licences), gate, sanity checks (32 §5), pre/post-checks, drift checks (declared vs observed) | validator pass; false-pass rate on a seeded-error set |
| **params** | knobs (type, default, domain, layer), env/config definitions, per-host values | knob coverage 46,429; delta count per host |
| **envs** | environment descriptors: family/host identity, kernel, availability (which program where), managers, shells, runtime profile (slim/standard/max) | env lookup completeness; profile resolution |

The seed is "highly compressed" in the sense of both the archive (bytes) and the routing surface
(one fetch, no harvest, no model for the deterministic layer). A size budget per scope is set only
when measured (Q111, §11).

---

## 5. Hookable on the spot

- After extraction the seed root is a read path for every consumer: the daemon mounts it at
  start; the CLI, the agents' tools and the TUIs read the same root.
- **Interfaces** (proposed names, the query layer of 2-R79 is the shape): `capability.resolve |
  intent | how | levels | list`, `claims.query`, `docs.page`, `routine.resolve | render | run`,
  `seed.info`. None of these needs a model; the model-backed steps (embedding, rerank, ultra text)
  are declared optional and the seed carries their *inputs* and vectors, not weights (§10).
- **Runnable on the spot**: `routine render --host <family>` returns the concrete command for the
  family (or host overlay); `routine run --target local|ssh:<ctx>` states its needs (privilege,
  network, package present) before running; a dry-run form is rendered where the capability
  declares one.
- **Defaults follow the conflict view** (28 §12): the current resolution is assumed; conflicts are
  hinted, not shown; TUIs ghost them; `show all` shows them.
- **`seed info`** reports scope, revision, schema, layers, counts, licence expression and what is
  missing since the last harvest (the delta list).

---

## 6. Remote hosts — with and without codex-engine

| Mode | Where the engine is | What runs where | Needs on the remote host |
|---|---|---|---|
| **M1 — engine on the host** | daemon on the remote host, host pack installed | local harvest → host overlay → (optionally) a delta pack back | codex-engine installed |
| **M2 — no engine on the host** | daemon on the user's machine; the remote family's pack from the superpack | resolve locally → render the family's form → execute over the transport → parse exit + intermediates → claim into the host overlay | `sh` + the family's own tools only |
| **M3 — offline / plan** | engine local, no connection | `routine render --shell` emits a script for a human to paste; the result can be recorded later | nothing |

**M2 is the owner's case**: a macOS user manages Linux hosts with no codex-engine there. The
superpack gives every Linux family's forms, levels, enumerators and mechanics; the engine resolves
the intent locally against the remote family and the remote host overlay, and an **execution
chain** does transport (`ssh`, or the user's own session) → run → observe. Mechanics cross the wire
as scripts in the pack (piped inline or copied to a temp dir), never as an install. Harvesters are
the protocol 33 enumerators (read-only, enumerable → attributable → observable preference, non-root
first) run over the same transport; a `--dry-run` form comes first where one exists.

**The remote host record** is claims on `ctx:host:<name>`: family, arch, kernel availabilities,
observed knobs/config (deltas), installed packages, last seen. Its pack view = family pack + host
overlay; the overlay is a delta pack that can be re-synthesised locally — the superpack never has
to be shipped to the remote host. What crosses the wire is commands and bounded, redacted output;
no credential is in the seed (keys stay in the user's agent).

---

## 7. Build-time synthesis and reproducible builds

```
stores (data/*, claims/, lingual releases, capability JSONs, graphs, routines, mechanics)
  → seed/build.py --scope family|host|all [--family F] [--host H] [--source snapshot|host|vm]
      collect → normalise → partition → chunk → compress → index → manifest → licence ledger → receipt
  → seed/verify.py   counts vs census, sha, licence validation, round-trip queries
  → seed/publish.py  release asset + seed/index.json entry
```

**Prerequisites** (owner's list). Python 3. *llama.cpp* — the lingual/ultra produce, needed only
when a build re-runs a produce (re-packing an accepted release does not need it). *HF tokens* — to
download a model (produce, embeddings) where a build regenerates them. *The fetch mechanics for the
expected universe of that host* — T7 adapters, the host's own docs/man pages, the package manager
metadata, and the VM pipeline pins (32 §2) to build another family's pack from this machine.
*Native builds*: macOS uses the existing capture scripts; Linux needs a native harvester (the VM
capture scripts are its template) — `--source host` reads the machine it runs on,
`--source snapshot` reads a stored capture, both produce the same manifest shape.

**Reproducibility rules.** Pinned inputs (source release + sha, model id + sha, prompt/recipe ids,
seeds); deterministic ordering (sorted keys, stable JSON); archive written with fixed mtime, uid,
gid, mode and sorted entries; one archive per scope (no CDC in v1, Q111); a `BUILD-RECEIPT.json` recording tools and
versions, input digests, output digest, scope, date and builder commit. Two builds on the same
inputs yield the same archive digest; a rebuild on another machine checks the receipt and reports
the first differing path. **"Reproduce all hosts here"**: one command per family from the pinned
snapshots (or a VM re-capture) plus one for `all`; the index lists every published scope.

---

## 8. Compatibility and revisioning

Manifest identity: `{seed_schema: "0.1", revision: "2026-12-27.0", requires: ["claims-v1",
"lingual-kinds-17", "capability-layer-v2", "outcome-v1", "routine-v1"]}`.

1. **`seed_schema` is semver.** Minor = additive: readers ignore unknown fields, predicates and
   enum members (an unknown value reads as `unknown`, never as an error). Major = a feature set
   that invalidates previous seeds (claim identity, subject grammar, a redefined predicate).
2. **A seed declares what it requires; the daemon advertises its feature set.** Compatible iff
   `seed_schema.major == daemon.major` and `requires ⊆ daemon.features`. Unknown *optional*
   features are ignored; an unknown *required* feature means the seed is not mounted, the daemon
   names the missing feature and offers the update path.
3. **Old seed, current daemon**: the daemon compares its revision with `seed/index.json`; a newer
   revision with a matching schema is fetched, verified, cached and swapped atomically (N-1 kept).
   No network → it runs on the old seed if compatible, else reports.
4. **Daemon older than the seed's `requires`**: does not mount; tells the user to update.
5. **Seeds are immutable.** Once captured, a revision is never repacked under the same id; a
   change is a new revision; a delta pack references its base. The **main amendment stream** is
   kernel availabilities (kconfig, sysctl, udev/module facts) and knob/config deltas (defaults,
   new knobs, changed value domains); then lingual releases, new capability records, new
   descriptions, grounding, capabilities and aspects — each a schema extension plus a seed.
6. **Forward-compatible extension is preferred**: add fields and records; never narrow an enum,
   never change the meaning of an id or a predicate; a new predicate or type enters the ontology
   with an origin (28 §4.1, 34 §2); readers preserve unknown data on write and ignore it on read.
7. The manifest also names the grammar revision (28 §8 subject grammar, §4 claim shape); a
   mismatch is a major.
8. `seed/index.json` is the revision index: per scope the latest revision, history, sha256, bytes
   and `requires`.

---

## 9. Licence posture (Q105 in the seed)

- **Rule (Q105, 28 §13): pointer + cache for restricted text; verbatim only where the licence
  permits and attribution travels; one source with no licence stated → pointer only.**
- In the pack every text claim carries `licence`, `attribution`, `text_mode: verbatim | pointer`
  and its anchor. Verbatim today: CC0 (cheat-sheets, navi-cheats), MIT (nl2bash `data/bash`,
  carapace, fig, nix), CC-BY-SA-4.0 with attribution and share-alike (tldr), our own T6/T5 text,
  facts (file lists, Contents rows). Pointer-only: unixman (licence unstated), GPL-3.0 database
  rows already ingested as pointers, and any source whose licence row does not permit
  redistribution.
- **The licence ledger travels in the seed**: `LICENCES.json` (licence, claim_licence,
  attribution, redistribution, text_fields, counts, release sha per source — 17 rows today);
  `manifest.licence_summary` sums text claims by licence and mode. `seed verify` fails a pack that
  carries a verbatim text claim whose licence does not permit redistribution or whose attribution
  is empty.
- **Attribution travels**: any rendered text carries its attribution string; a view never strips
  it.
- **Cache**: for pointer text the local cache may be filled by the user's own fetch from the
  source (`data/sources/<sid>/…`, not in the pack, not redistributed by us) — licence gates
  shipping, never evaluation (28 §6.3).
- The pack's own licence is per-part, enumerated in the manifest: authored text, facts,
  third-party text; one `licence_expression` where every part allows it, else `per-part` +
  `LICENCES.json`.
- **Q105 in one sentence**: the storage rule did not change; the seed adds that *distribution* is
  the pack, and that pointer text is no reason to leave a source out — the claims travel, the text
  is fetched.

### 9.1 Amendment (2-R83) — the texts are build-time assets (Q105 confirmed)

Owner decision, 2026-12-27 (Q105, understanding confirmed): *we capture information from all
ingested text; the texts themselves are not needed for distribution — they are **build-time
assets**: fetched at the latest versions during the build and during a user's distributed build,
cleaned, pointed to and cached for ingestion, reproducibly.*

| What travels in the pack | What does not |
|---|---|
| claims (all tiers, incl. T7) with `text_mode: pointer` | the verbatim T7 corpus texts |
| pointers: path/URL + line + **sha256** + date | the source trees and caches (`data/sources/…`) |
| attribution strings and the licence ledger `LICENCES.json` | model weights (§10) |
| the text hashes that let a fetch be verified | — |

- **Build-time asset**: a text is fetched when the build (ours, or a user's distributed build)
  ingests it — at the source's **latest version** — then cleaned, pointed to, hashed and cached
  for ingestion. The pointer (`locator` + `sha256`) is the reproducible handle: a rebuild fetches
  the same locator, and a digest mismatch is reported, not silently accepted; `BUILD-RECEIPT.json`
  records the locator/digest of every fetched text (protocol 35 §7).
- **Consequence for the pack**: `store/text/` holds pointers + hashes and, only where the licence
  permits and attribution travels (28 §13), our own authored (T6/T5) text. No third-party verbatim
  text is required for distribution, and `seed verify` checks the pointer claims' hashes and the
  licence rows instead of a shipped text.
- **Consequence for a user's build**: the fetch mechanics for the universe of that host are
  already a prerequisite (§7); the T7 fetches join them, per source and release, and are optional
  for a query-only mount (the claims answer without the text; the text is for retrieval/lingual).
- **Consequence for ingestion**: a re-ingest fetches, cleans and points again — the same adapter
  contract (28 §7), the same anchors; nothing in the ledger changes shape.
- **Q105 closed** by 28 §13 and this section.

---

## 10. What is not in the seed

- **Model weights and tokenizers** (embedding, rerank, 4B, ultra) — referenced by id and digest
  and fetched separately (HF token, licence); vectors travel, weights do not.
- **Raw captures**: `data/programs`, VM disks and images, man source trees, source tarballs, logs,
  build intermediates, rejected or gate-failed lingual text, pending produce.
- **The T7 corpus texts themselves** — build-time assets (§2, §9.1, 2-R83): the pack carries the
  claims, the pointers, the hashes, the attribution and the licence ledger; the texts are fetched
  at their latest versions during the build and during a user's distributed build.
- **Credentials and private state**: keys, tokens, shadow hashes (protocol 32 stores them hash-only
  and marked — they stay out), host-private values, user identities, personal configs.
- **Unaccounted data**: claims not validated, claims without an anchor or a licence row, anything
  the census does not account for. (Proposed-status claims and subjects are in the ledger and
  therefore in the seed, flagged and out of the default views; the promotion procedure is 28 §15,
  2-R83 — placeholders stay flagged until an owner-approved batch promotes them.)
- Per-user session state, history and caches; indexes beyond the declared ones (rebuildable).

---

## 11. Open questions — answered (2-R89, 2026-12-28)

- **Q111** — archive: **deterministic `tar.zst`** (sorted entries, zeroed mtime/uid/gid, fixed modes, pinned zstd version+level ≥ 19); one stream per pack; the manifest lists packs + digests; **size budget ≤ ~250 MB compressed per host scope**; no content-defined chunking in v1 (casava/nix-casync are archived; the 10.4× of seed v0 already beats a chunked store); optional TOC-in-skippable-frame later for big doc packs.
- **Q112** — signing: detached **Ed25519 (minisign)** over the manifest bytes; SHA-256 per pack; **rollback floor** (highest verified revision per scope kept in state) + optional `expires`; key list signed by the previous key for rotation; key offline. A single signature is not TUF; floor + expiry cover rollback/freeze.
- **Q113** — one manifest pack + packs per scope (`capability`, `lingual`, `docs`, `graph`), family split only if a scope exceeds the budget; each digest in the manifest.
- **Q114** — transport: `ssh` + POSIX `sh` + `tar` (+ `uname`, `mktemp`) only; the engine binary goes first (`sh` stages it), then the engine verifies signature/digest and extracts; nothing else runs remotely.
- **Q115** — retention: current + previous per scope (N = 2), drop older than 90 days; `revision` monotonic; the floor refuses a lower one.
- **Q116** — GitHub Releases primary (assets + SHA256SUMS + `.minisig` + provenance); offline install = the same files; OCI via ORAS optional later.
- **Q117** — consuming needs no model; produce needs a host-supplied model (llama.cpp); the pack records `model.ref` (digest), never the weights.
- **Q118** — reference the family pack by digest in the host manifest (`requires`), never embed; the seed builder may bundle them in one download.

Evidence: `docs/design/research/2-R89-seed-universe-study.md` (13 research angles; zstd determinism, TUF/rollback, minisign practice, ORAS/OCI, air-gap practice).

---

## 12. What is built / next (not built)

Proposed, none written yet: `seed/build.py`, `seed/pack.py`, `seed/verify.py`, `seed/publish.py`,
`seed/index.json`, `seed/README.md`. First scopes: `macos-27.3-arm64`, `ubuntu-26.04-arm64`,
`all`. First measures: pack size and extract time; round-trip fidelity (the 76-case capability eval
and the lingual holdout answered from the seed equal the answers from the stores); a Linux native
build reproducing a macOS-built family pack's digest. Workstream in the plan: Sprint A (builder,
pack format, publishing: A11–A12), Sprint B (format/compat studies: B8; CR-007, R2B-001).


## 13. Local rebuild and seed absorption (owner, 2026-12-29)

The seed is a base, never a gate: a host must stay current after an OS upgrade even when no new
seed revision has been published yet.

**Local rebuild.** `codex-engine seed refresh` (or the daemon on drift) detects what the platform
pack does not cover or no longer matches — package versions changed, new binaries on PATH, a page
whose version differs — and runs the **same capture/produce logic** the seed builder uses, on the
host: capture (`--help`, man, completions), build cards, extract claims, update the graph edges
for the installed set. Items are written to the host overlay, tagged `host-local`, with evidence
(package version, command, argv, stdout hash, timestamp). The read-only platform pack is never
modified. Queries see `ledger.db` (base, read-only) ATTACHed with `overlay.db` (writable), unioned.

**Absorption of a new seed revision.** When a new platform pack revision is mounted:
1. items equal by content hash → drop the host-local duplicate, keep provenance;
2. items now covered by the base → mark `absorbed` (host-local retired, base wins);
3. items that disagree (base value ≠ host observation) → keep the host observation as the newer
evidence in the overlay, record the conflict group (protocol 28 §12), never silently discard;
4. base revisions: current + previous kept; a failed verify rolls back.

**Invalidation.** A claim invalidated by host evidence enters the same capture logic as any other
capture: it is recorded as `superseded` with evidence, not deleted. Precedence: T2/T3 host
observations outrank family T1 for observed state; a newer package version's T1 outranks an older
one; family T7 stays `alternate`.

**Cadence.** We do not follow every Linux family release: packs are rebuilt at intervals (and on
the first point release / rolling snapshot of a family); core system components are assumed stable
(they enable, rarely invalidate); a host ahead of the pack runs local rebuild until the next seed
absorbs it.
