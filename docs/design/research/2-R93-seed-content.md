# 2-R93 — What the seed carries: pre-built, host-captured, shared; sizes and assumptions

| Field | Value |
|---|---|
| Round | `2-R93` · 2026-12-29 · CPU only |
| Item | protocol 35 (§1–§10) content, Q111–Q118, B8, Q107 |
| Method | measured `data/` trees (per family, per store), `claims.db` by tier and source, zstd -19 ratio on samples (cards, docs, claims, programs, development), read of protocol 35 / §33 / §29 |
| GPU | none |

## 1. Verdict in six lines

1. **Three layers**: a small **common pack** (language, capability model, lexicons, routines,
   authored lingual text, universal T7 datasets), **family packs** per family×arch (cards, docs
   text, claims, graph, indexes, system surface, package manifests) built once in CI from the VM
   captures, and a **host overlay** captured on the host at first start (installed set, T2
   readings, T3 observations, probe results).
2. **Pre-build everything that is a function of the family image**, from the VM universes: cards
   (all 26,463 valid, both landscapes), docs text and spans, the derived ledger, graph sets,
   capability matrices, T6 lingual text, lexicons, indexes. **Ship derived stores, never raw
   captures** (protocol 35 §10 already says so).
3. **Capture on host only what is uniquely the host's**: which binaries/packages are installed
   (the subset), kernel/availability, observed config values, enumerator readings, drift check
   against the family pack's version.
4. **Yes, distribute the discovered cards and indexes per family as the default graph set** —
   and also per-family dev landscape; a host that is a plain baseline install simply selects a
   subset of the family pack (selection is an overlay, not a rebuild).
5. **Probes**: ship the probe *machinery* (adapters, enumerator forms, parsers, expected shapes),
   never their outputs. Outputs are host evidence (T2/T3) produced at init — stable part = method
   and shape; unstable part = values, versions, existence.
6. **Numbers**: derived per-family payload today is ~380–400 MB raw → **~40 MB zstd -19** (measured
   ratios: cards 10.0×, docs 11.7×, claims 11.5×); all nine families ≈ **345 MB compressed** before
   the common pack and vectors; the 250 MB per-scope budget is comfortably inside for one family.
   Raw `data/programs` + `data/development` (≈ 9.3 GB across families) are build inputs (they are
   gzipped/source trees, compress only 1.9–2.1×) and must not be shipped.

## 2. What the accounted universe is today (measured 2026-12-29)

**Nine families**: `macos-27.3-arm64`, `ubuntu-26.04`, `debian-13`, `fedora-45`, `arch`,
`gentoo`, `nixos-26.11`, `opensuse-tumbleweed`, `alpine-3.24` (all arm64 captures); five
landscapes: baseline, container, development, package-manager, OS-services (protocol 35 §1).

| store | all families (raw) | biggest family (ubuntu) | per-family range |
|---|---|---|---|
| cards JSONL | **2,169.8 MB** / 232,079 files (26,463 valid: 12,877 baseline + 13,586 dev) | 376.4 MB | 47–376 MB |
| docs (baseline text) | 399.9 MB / 72,757 files | 46.5 MB | 15–107 MB |
| docs-development | 583.1 MB / 102,244 files | 56.4 MB | 19–115 MB |
| system surface | 233.8 MB / 28,516 files | 14.8 MB | 3–73 MB |
| packages | 69.4 MB / 813 | 2.6 MB | 0.8–57 MB (macOS Homebrew) |
| **derived subtotal** | **3,456 MB** | **≈ 496 MB → ~50 MB compressed** | |
| raw captures (build inputs, not shipped) | programs 3,905 MB (1.15 M files, mostly `.gz`) + development 5,391 MB (1.32 M files, source/examples) | | |
| lingual | 135 MB total; releases 39.4 MB (4 releases), cases-v2 51 MB | | common |
| embeddings | `emb/idx` 444 MB (vectors for all units) + `units.jsonl.gz` 24 MB; **models 5,097 MB (never shipped)** | | shared |
| sources (T7 raw) | 692 MB (third-party datasets, texts not shipped) | | |
| VM captures | 6,108 MB (build inputs) | | |

**Ledger today** (claims.db 1.79 GB, 2,615,620 claims): T1 1,762,525 (67.4 %) · **T7 797,949
(30.5 %)** · T5 20,431 · T3 18,987 · T4 10,992 · T2 4,736. Biggest sources: docs-dev 479,212 ·
cards-dev 467,004 · cards 372,507 · docs 348,400 · nl2bash 205,030 · nix 93,532 · ubuntu-contents
87,211 · subcommands 79,288 · debian-contents 71,970 · kconfig-db 68,297 · homebrew 64,421 ·
tldr 59,454 · carapace 42,268 · system 34,574 · unixman 29,418 · fig 20,161 · cheat-sheets
17,816 · arch-files 16,311 · packages 11,054 · capability-census 10,484.

**Reading of the tier split for seeding**:
- T1 (67 %) and T4 (0.4 %) are **family-bound** (the family's own docs and packages).
- T2/T3 are **host-bound** (observed, current).
- **T7 (30 %) splits**: the broad datasets — nl2bash, tldr, carapace, fig, cheat-sheets, unixman
  (≈ 383k claims, 48 %) — are **family-independent** → common pack; homebrew, ubuntu-contents,
  debian-contents, nix, kconfig-db, arch-files (≈ 415k) are **family-bound** → family pack.
- T5 curated (20,431) and T6 authored lingual are **common** (keyed to program/option ids).
- T9 derived: nothing to ship — recomputed.

## 3. What is common between hosts, and what is not

| class | content | common? | pack |
|---|---|---|---|
| **constructs / language** | verbs, grammar rules, error classes, chain steps, query verbs, node/edge types | universal | common |
| **capability model** | 195 records / 7,361 members · CAPOP 200 cells · CAPCENSUS programs/system/dev/engine · 89 curated equivalences | universal (per-engine), capability census per family | common + family census |
| **lexicons / enums** | verb synonyms 85, object nouns 44, cue phrases 832, program index 2,041, id aliases 26, short-label map 6,614, all enums | universal | common |
| **routines, chains, macros** | definitions + per-family binding tables (binding = family) | defs universal, bindings family | common + family |
| **mechanics** | adapters, harvesters, capture/verify scripts, seed builder, form renderers | universal | common |
| **lingual T6** | authored text of 17 kinds (descriptions, summaries) — program-keyed | universal (name-keyed; family only where a program differs) | common, delta on new release |
| **systems / packages / surface** | 51 classes, 452 enumerators, 20 ops × 10 managers forms, outcome contracts | definitions universal; **forms and paths per family** | common + family |
| **T1 docs + cards + claims** | the family's programs, pages, spans, subcommand tree, option claims | **family** (+ version) | family |
| **T2 / T3** | enumerator readings, files, env, processes | **host** | overlay |
| **vectors** | 444 MB index over the unit corpus | text common for common assets; per-family for docs | ship quantised or compute |

## 4. Pre-build vs host-capture (the allocation table)

| item | pre-build in CI / VM | host at init | why |
|---|---|---|---|
| cards (all programs, both landscapes) | ✅ per family | select installed subset; build missing (local installs, upgrades) | cards are a function of the family image; discovery is slow and repeatable |
| docs text, spans, anchors | ✅ per family | verify version; recapture a page if the package version differs | text is identical for the same family version |
| claims (T1, T4, T6, T7, T5) | ✅ derived, columnar | — | derived; carries the anchors |
| graph (nodes/edges/equivalences) | ✅ per family + cross-family | add host-only edges (installed → actual binary path) | cross-family equivalence is global | 
| capability matrices, censuses | ✅ per family census, global model | nothing | measured from the VM landscape |
| lingual T6 text (17 kinds) | ✅ common | — | authored once; release with the pack |
| lexicons, enums, short-labels | ✅ common | — | small, stable |
| routines / chains / macros | ✅ common defs + family bindings | confirm capability presence (probe) | binding can fail on a different host (missing tool) |
| package manifests (T4: files, versions) | ✅ per family | confirm installed set from the live package manager | the installed set is host state |
| T2 enumerator readings | ❌ | ✅ | "what is now" |
| T3 observed state (config hashes, env, files) | ❌ | ✅ | host-specific by definition |
| probes (availability, capability checks) | ✅ the scripts + expected shapes | ✅ the run | stable method, unstable answers |
| kernel/system features | ❌ | ✅ T2/T3 | machine state |
| vectors | ✅ build once per corpus | rebuild only if missing | 444 MB raw; ship or rebuild |
| models / tokenizers | ❌ never shipped | fetch | licence, size (5 GB) |

## 5. Sizes and budget

Measured zstd -19 ratios on our own files (sample, 60 MB each): **cards 10.0×** (one file
1.63 MB sample), **docs 11.7×**, **claims JSONL 11.5×** (subcommands sample), while raw
captures compress only 1.9× (programs, gzipped) and 2.1× (development, source).

| pack | content | estimated compressed |
|---|---|---|
| common | constructs, cap model, lexicons, routines defs, lingual 39 MB, enums, mechanics | **~10–40 MB** |
| family (baseline) e.g. ubuntu | cards 38 + docs 4 + system 1.3 + packages 0.3 + claims slice (~15) + graph + census | **~55–65 MB** |
| family (dev landscape) | docs-dev 5 + cards-dev slice + dev census | **~15–30 MB** |
| family total (both) | | **~70–95 MB** (ubuntu, the largest; alpine ~15 MB) |
| all nine families | sum | **~345 MB** derived + ~40 MB common + vectors |
| vectors (if shipped) | 444 MB float32 → int8 ≈ 110 MB or rebuild at init | optional |

So the 250 MB per-scope budget (2-R89) holds for one family with room; the superpack is
~0.4–0.55 GB compressed, a comfortable single download.

## 6. Assumptions (each with the check that would falsify it)

| # | assumption | falsified by |
|---|---|---|
| A1 | A host of family F (same distro release + arch) has the same program set/texts/versions as the family's VM image | package version query differs → invalidate the affected card, recapture the page |
| A2 | An installed program's documentation is the family pack's version unless the package was upgraded | package manager version check at init |
| A3 | The family's baseline landscape covers the default install; the development and package-manager landscapes cover the rest | host probe finds a program not in any pack → local card + optional contribution |
| A4 | A host's installed set is derivable cheaply (package DB / PATH scan) without reading every doc | install-list capture time measured (> 2 s ⇒ redesign) |
| A5 | T1/T4/T5/T6 are shared across architectures of the same distro release (text is the same) | diff of amd64 vs arm64 package text (must be measured when amd64 families are added) |
| A6 | T7 broad datasets (nl2bash, tldr, …) are family-independent | datasets containing distro-specific items (homebrew, contents) kept per family |
| A7 | The derived stores can be rebuilt deterministically on another machine (receipt check) | first differing path on rebuild (already the rule) |
| A8 | The host's own capture (T2/T3) is small and fast enough to run at first start | measured capture time budget |
| A9 | Common T6 text is valid across families | a program with divergent descriptions (e.g. GNU vs BSD `sort`) → family override record |
| A10 | We only serve the nine families today (all arm64); no amd64 image exists | first amd64 host → new family × arch packs |

## 7. Probes: what can be pre-seeded and what cannot

- **Pre-seed (stable across OS iterations)**: enumerator existence and invocation forms
  (`sysctl -a`, `defaults read`, `systemctl show`, `dpkg -query -W`, `rpm -q`, `pacman -Q`, `apk
  info`, `nix-env --json-profile`, `brew list`), file layout patterns (`/etc/paths.d`,
  `/etc/sysctl.d`, `/Library/Preferences`, `~/.config`), parser grammars, expected JSON shapes,
  capability-check templates, the reading of `--version`/`--help` shapes.
- **Never pre-seed as truth**: values, presence (a knob may not exist), versions, service states,
  device availability, kernel settings. Those are T2/T3 evidence produced at init.
- **Pre-seed as *defaults***: the enumerator's output shape keys (e.g. the set of sysctl names in
  the family baseline) — used as a candidate list, each confirmed or dropped by the host run.
- **Evidential framing at init**: the host overlay writes `obs/<host>/…` with timestamp, command,
  argv, stdout hash — the same shape as today's capture; the seed's claims keep tier T1/T4/T7;
  the overlay is T2/T3. A value observed at init is evidence about the host *now*, not a fact
  about the family.
- **Why this matters**: probes are the only way to know a knob exists; the seed can tell you it
  *could* exist and how to read it. The line "if not assumed to take place on the host as a
  universal aspect, maybe as an evidential aspect upon runtime initializations" — that is exactly
  the split: universal = method/shape, evidential = the run at init.

## 8. Pros, cons, blind spots

**Pre-building the family universes (recommended)**
- Pro: cold start ≤ 80 ms possible (no harvest), no compiler/toolchain on the host, deterministic
  manifests, counts verified against the census, offline/air-gap, uniform knowledge per family,
  cheap host start (select + verify).
- Con: build cost (9 families × 5 landscapes in VMs; `data/vm` 6.1 GB today), drift after OS
  updates (rebuild cadence), storage (~0.4 GB superpack), licence ledger per text, signing keys.
- Blind spot: **only arm64 today** (A10); every amd64 family doubles the packs; every new distro
  release is a new family pack; rolling distros (arch, opensuse-tumbleweed) drift weekly.

**Capturing on the host only (fallback / complement)**
- Pro: exact by construction; no packaging; covers local installs (`~/.local/bin`, pipx, cargo,
  brew casks).
- Con: needs tools, minutes per host, nondeterministic, licence texts of things we do not vet.
- Use: always at init for the overlay; fully for unknown families.

**Blind spots overall**
- **Seed trust**: the seed is a cache, never the truth over the host — if the host's own capture
  contradicts the pack, the host wins and the receipt records the invalidation.
- **Conflicts between families**: same id, different value (GNU/BSD flags) — the family layer is
  the default; cross-family claims stay as `alternate`.
- **Licences**: T7 texts not shipped (Q105); T1 texts follow their doc licences — the licence
  ledger per pack must be enforced at build; macOS man pages differ in licence from Linux.
- **Upgrade/ownership**: a host-side built card (program not in the pack) must be marked as
  host-local, not silently promoted into the family set.
- **Storage of vectors**: 444 MB float index is the largest single derived artefact — quantise or
  rebuild; decide whether it is a pack or a cache.
- **The ledger's proposed subjects** (Q103) and conflict views — carried flagged, out of default
  views; no extra work.

## 9. Recommendations (to fold after the owner reads)

- **R1**: three layers (common / family / host overlay) with the content split in §3–§4; common
  pack carries constructs, capability model, lexicons, routine defs, T6 lingual, universal T7;
  family pack carries cards, docs, claims slice, graph, surface, packages, family T7; overlay
  carries selected set + T2/T3 + probe runs.
- **R2**: pre-build all family-derived stores in CI from the VM universes; ship derived only;
  `seed verify` checks counts against the census per store (already rule).
- **R3**: host init = verify family → capture installed set → select family pack subset → run
  probes → write overlay → rebuild only what is missing (local programs). Target: seconds.
- **R4**: probes: ship mechanics and shapes, never outputs; init writes evidence rows (T2/T3).
- **R5**: vectors: decide by measurement — ship int8 (~110 MB) or rebuild at init; recommend
  rebuild as a cache until the model is needed at install (the model is a separate fetch).
- **R6**: family-match policy: exact family (distro release + arch) → use pack; nearest minor
  (same distro, next patch release) → use with a per-rule version check; else capture on host.
- **Fix**: protocol 35 §3 and §7 still mention content-defined chunking (mean 1–4 MB) although
  Q111 was answered "no CDC in v1; deterministic tar.zst" — align §3/§7 with §11 (patch below).

## 10. Open questions for the owner

1. AMD64: build the second arch for all nine families now, or when the first amd64 host appears?
2. Superpack: include all nine families (~0.45 GB) by default or as an option at install?
3. Vectors: ship int8 index or rebuild at init (model download needed)?
4. Deterministic SQLite `ledger.db` in the pack (fast start) or rebuild from JSONL at install?
   (the rule D217 says rebuildable; the number "cold rebuild time" is not measured yet)
5. Rolling distros: pin to a dated snapshot ("arch 2026-12-26") and refresh weekly, or treat as
   nearest-family?

## 11. Addendum — owner input 2026-12-29 and the measurements it prompted

### 11.1 Owner decisions

1. **amd64**: after the first version implementation.
2. **Two platform packs, not nine**: **darwin** (macOS) and **linux** (the union over the accounted
   Linux families). Default at install = the host's platform (darwin kernel → darwin pack, linux
   kernel → linux pack); the other platform on request (ssh/container management); superpack = both.
   "Similar or alike utilities and kernels are expected in the linux family" — the Linux pack
   presupposes any of the accounted families, with per-family variants inside.
3. **Vectors**: open — options below.
4. **Prebuilt deterministic ledger**: leaning yes if measured — pros and cons below.
5. **Cadence and local rebuild**: we cannot track every Linux family release. Seed rebuilt at
   intervals; a host ahead of the seed (after an OS upgrade) can run a **local rebuild** on its
   own and stay functional; when a new seed arrives it is transparently absorbed; invalidation goes
   through the same capture logic.

### 11.2 Measurements (2026-12-29)

**Cross-family overlap.** Linux card sets: 10,311 program instances across 8 families → **4,695
distinct programs**; in all 8 families **234**; union ∩ macOS **368**; macOS alone 1,566. Card
contents are family-specific (same program, different sha: `sort` ubuntu 148,393 vs fedora 133,295
vs macOS 253,056 bytes) → the Linux pack is a **variant store** (canonical variant + per-family
overrides), not a byte-dedupe: exact file dedupe across families is 0 % on docs (399.9 MB /
72,757 files, all unique), docs-dev (583.1 MB / 102,243, all unique) and cards (2,159 MB unique).
Keeping one canonical variant per program: cards 1,941.6 MB → **784.7 MB** (largest-variant) —
a 2.5× saving over the 8-family sum. Linux derived payload estimate: 3,067 MB raw → **~210 MB
compressed**; darwin ≈ 389 MB raw → **~40 MB compressed**. The 250 MB per-scope budget holds
for the Linux pack.

**Ledger rebuild cost** (measured): 59,454 claims (tldr) → **1.0 s** end-to-end (parse 0.47 s,
insert 0.34 s, 6 indexes 0.19 s), 31 MB db; linear extrapolation to 2.6 M claims **≈ 45 s
single-core** (10–15 s if partitioned). **Byte-identical rebuilds** confirmed (two builds → same
sha256 with the same SQLite version and insertion order). zstd -19 ratio of the db: **6.5×**
(31 MB → 4.8 MB).

**Vectors**: `emb/idx` holds *candidate* model npz files (bge-small 62 MB, granite-97m 62 MB,
jina-v5-nano 47 MB, qwen3 51 MB, gte-modernbert 39 MB, harrier-270m 32 MB, embeddinggemma 150 MB)
plus per-model slice files; the chosen model's vector set is 30–60 MB, not 444 MB (that is all
candidates together). `units.jsonl.gz` 24 MB; models 5.1 GB (never shipped).

### 11.3 Vectors — the options (item 3)

| option | cost | pros | cons |
|---|---|---|---|
| **A** ship chosen model's float32 npz (40–60 MB) | ~5 % of pack | instant; no model at install | larger; float32; one model pinned |
| **B** ship **int8-quantised** vectors (~10–15 MB) | tiny | instant, deterministic, no model; quality loss ~1–2 % recall (measure) | needs a calibration pass; re-quantise per model change |
| **C** rebuild at init from `units.jsonl.gz` + model fetch | 0 in pack | smallest pack; follows the model the user chose | model download (~100–300 MB), CPU compute minutes, needs network/GPU not required but slow first start |
| **D** build at CI, ship both vectors and index | ~+15–25 MB | fastest start | pinned to one model until rebuild |

**Suggestion**: **B** (int8 vectors of the chosen model in the platform pack's `index/`, with the
model id + quantisation parameters recorded in the manifest) — it keeps the ≤ 80 ms cold start,
needs no model at install, and stays tiny; keep **C** as the fallback for a user who wants a
different embedding model. Decision still needs one measurement (recall after int8).

### 11.4 Prebuilt ledger.db vs rebuild at install (item 4)

| | ship prebuilt `ledger.db` | rebuild at install from JSONL |
|---|---|---|
| start | instant (index ready) | ~45 s single-core (10–15 s partitioned), once |
| pack size | db compresses 6.5× (1.79 GB → ~275 MB for all; per platform smaller) + JSONL text (needed for values, ~11×) | only JSONL (~450 MB all families, ~10×) |
| determinism | byte-identical across rebuilds (measured) with the same SQLite version | same — rebuild with the same version gives the same bytes |
| risk | two representations to keep in sync; schema version bump = rebuild | sqlite version at install differs → different bytes but same queries (sha not comparable) |
| fit to rule D217 | the db is a **cache**: verified against manifest sha, rebuildable | pure rebuildable |

**Recommendation**: **ship prebuilt deterministic `ledger.db` in the platform pack as a verified
cache** (sha in manifest; `seed verify` checks it; a mismatch → rebuild from JSONL), keep the JSONL
record layer in the pack, and the rebuild path as first-class. On host, queries ATTACH the
read-only base with the writable `overlay.db`.

### 11.5 Local rebuild, absorption and invalidation (item 5)

Rules (also in protocol 35 §13):

- **`seed refresh`** — detect drift (package versions changed, unknown binaries, page version
  differ) → run the same capture/produce logic on the host → write items to `overlay/` tagged
  `host-local` with evidence (package version, command, argv, stdout hash, timestamp). The pack
  is never modified. Queries: base `ledger.db` ATTACH `overlay.db` (UNION).
- **Absorption** of a new pack revision: equal by hash → drop duplicate (keep provenance); now
  covered by base → mark `absorbed`; disagree → keep host observation as newer evidence + record
  a conflict group; base revisions current+previous kept; verify failure → rollback.
- **Invalidation** goes through the same capture logic: recorded as `superseded` with evidence,
  never deleted. Precedence: T2/T3 host observations over family T1 for observed state; newer
  package version's T1 over older; family T7 stays `alternate`.
- **Cadence**: seed rebuilt at intervals; core system components assumed stable; a host ahead of
  the seed is functional through local rebuild until the next seed absorbs it.

## 12. Measurements (2026-12-29, CPU)

### 12.1 int8 vector quantisation (bge-small-en-v1.5, 384-d, 53,811 unit vectors, 1,437 queries)

| metric | value |
|---|---|
| top-1 agreement fp32 vs int8 (per-vector scale) | **97.7 %** |
| top-5 / top-10 / top-20 / top-50 agreement | 93.5 % / **96.1 %** / 97.6 % / 98.3 % |
| top-10 agreement, one global scale | 95.6 % |
| index size | fp32 **82.65 MB** → int8 **20.66 MB** |

Verdict: option **B** (int8 in the platform pack's `index/`) costs ~4 % of top-10 agreement for a
4× smaller index; record the per-vector scale in the manifest.

### 12.2 DuckDB 2.0.1 vs SQLite 3 on the claims table (2,615,620 rows)

Parquet export from `claims.db`: 170 MB in 11.9 s (10.5× smaller on disk than SQLite 1.79 GB).

| query | SQLite | DuckDB 2.0.1 (8 threads) |
|---|---|---|
| count(*) | 1,299 ms | **3.3 ms** |
| tier GROUP BY | 154 ms | **9.5 ms** |
| predicate GROUP BY | 2,108 ms | **9.2 ms** |
| conflict groups (subject,predicate HAVING count>1) | 4,010 ms | **95.4 ms** (42×) |
| point lookup subject | **0.5 ms** | 18.0 ms |
| subject + predicate | **0.4 ms** | 13.0 ms |
| prefix range | **13.0 ms** | 15.3 ms |

Confirms the split: SQLite for point/prefix/adjacency (hot path), DuckDB for every group-by/diff.

### 12.3 Full ledger rebuild from all JSONL (31 files, ~5.4 GB)

**214.7 s** end-to-end single core: parse + insert 2,615,620 rows in 182.0 s, six indexes 29.1 s;
resulting db 1,495 MB (the 16-column schema used here; claims.db 1,794 MB carries extra aux).
That is ~25 MB/s parse+insert — **not** the 45 s linear extrapolation from the small file (long
values in docs/cards dominate). So: rebuilding at install costs ~3.5 min single-core (parallel
by file ≈ 4–8× faster, unmeasured); **shipping the prebuilt deterministic `ledger.db` is the
right default**, the rebuild is the fallback. 2-R94 §4 carries the summary.
