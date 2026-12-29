# 2-R78 — Capability census for the development and engine landscapes (protocol 34 §4–§5)

| Field | Value |
|---|---|
| **Item** | Task 2-R78 (single) — finish the protocol 34 census: the **development** landscape (dev toolchain verb×object classes from the dev card store's synopses, 5,025 dev sub-command nodes, option-action labels, curated tool inventory) and the **engine** landscape (the 9 planned engine verbs + the CLI verb the plan missed: verb, object, preconditions, effects, configuration surface, level per runtime profile, status), the all-landscape census summary table, claims, report |
| **Status** | **complete** — development: **39 classes** (2 reuse-programs, 4 reuse-89, 33 new), 151 pairs owned, **806 member tool@family cells** over **124 inventory tools / 227 program names**, 9 families; candidates 2,067 (619 inventory + 1,080 lexical + 287 sub-command tokens + 81 option actions), **lexical candidates mapped 543/1,080 = 50.3 %**, residue 537 occurrences / 89 pairs, L0 48 cells, levels L1 599 / L2 207 / L0 48 / L3 0. Engine: **10 verbs** (9 planned + `append-claim`), **5 implemented / 4 partial / 1 planned**, 30 profile cells (slim 9 L1 + 1 L0; standard 10 L1; max 10 L1, spec-tier-design). Ledger: source `capability-census`, release **`2026-12-27b`**, T5, **1,968 claims** (development 1,848 / engine 120), 0 validation errors, idempotent (second run adds 0). Ledger-wide validate: 2,614,915 claims, 0 errors, 0 missing anchors. No model, no VM (builders 22 s + 8 s; migration 8.5 s) |
| **Basis** | protocol `34` v0.1 (§1 record, §3 levels, §4 derivation, §5 census, §11 built instances), `31` (curated 89), `28` (predicates), `23` (cards, `subcommands[]`), `24` (query catalogue), `2-R73` (package matrix), `2-R75` (programs + system census, dev/engine plan), `2-R76` (capture scrub), `2-R48`/`2-R61a-c` (dev frames), `2-R74` (sub-command cards) |
| **Artifacts** | `docs/2-research/data/program-surface/CAPCENSUS-dev.json` (432 KB), `CAPCENSUS-engine.json` (20 KB), `CAPCENSUS-report-2R78.json` (12 KB); `probes/capabilities/capcensus_dev_src.py` (T5 source), `capcensus_dev.py` (builder), `capcensus_engine.py` (records + probe); `claims/migrate_capcensus2.py` |
| **Ledger** | source `capability-census`, release `2026-12-27b`, tier **T5**: 1,968 claims (dev 1,848 / engine 120), 49 subjects (39 dev classes + 10 engine verbs), 0 errors; capability subjects in the ledger 176 → **219**, capability claims 11,281 → **13,249** |
| **Date** | 2026-12-27 |

---

## 1. Verdict

**1. The development census is built on a curated toolchain inventory and closed as far as a
lexical-first pass allows.** The universe is the development frames' **toolchain** — 124 tools
(compilers, assemblers, linkers, binutils, build systems, build configuration, VCS, language
package managers, test runners, formatters, debuggers, tracers, profilers, packagers, signers,
publishers, doc generators, i18n tools) matched to the dev card store (639 tool@family records,
227 program names counting cross-toolchain aliases), their **1,831 sub-command nodes** (951 with a
short; the store holds 5,025 dev nodes in total — 2,866 with a short — the rest belong to
non-toolchain programs: busybox, lvm, udevadm, netctl …), their synopses and the 236,497 dev
option records (81 option-action candidates). **39 classes** own **151 verb×object pairs**;
**806 member tool@family cells** over 122 canonical tools and all 9 families. Every class has at
least one member (39/39). Lexical candidates: **543 of 1,080 mapped (50.3 %)**; 34.2 % of all
1,590 phrases read.

**2. The class set reuses the global ids where the intent is already defined and is additive
where it is not.** 2 ids are reused from the programs census (`capability:compile-source`,
`capability:version-control-commit`), 4 from the protocol 31 curated 89
(`capability:inspect-object-file`, `capability:symbols-list`, `capability:strip-symbols`,
`capability:strings-extract`), 33 are new — the owner's list (`link-binary`, `assemble-object`,
`archive-object`, `build-project`, `run-tests`, `lint-code`, `format-code`, `debug-program`,
`profile-program`, `package-artifact`, `sign-artifact`, `publish-artifact`, `vcs-*`,
`install-dependency`, `resolve-dependency`) plus the ones the evidence supports
(`preprocess-source`, `configure-build`, `generate-parser`, `trace-program`, `measure-coverage`,
`index-symbols`, `generate-docs`, `translate-messages`, `version-control-{stage,merge,push,fetch,clone,init,status,log,tag}`).
`capability:build-project` carries the merge note "extends curated `capability:build-make`".
Four verb×object pairs mean different things in the two tool domains and are recorded as
`cross_census_pair_collisions` (`create:archive` archive-object vs create-archive; `sign:file`
sign-artifact vs sign-file; `compare:file` version-control-diff vs compare-text; `merge:file`
version-control-merge vs sort-lines) — ids stay global, the pair tables are per landscape.

**3. Coverage, levels and negatives.** Members **806**; levels **L1 599 / L2 207 / L0 48 /
L3 0** (L3 not evaluated: no observed configuration record attributes a set value to a dev
capability). **48 L0 cells in 13 classes** — real negatives of the dev frames: `publish-artifact`
L0 on 8 families (only macOS: `altool`, `notarytool`, `stapler`, `xcodebuild --exportArchive`),
`format-code` and `index-symbols` L0 on 7 (only `clang-format` on macOS, `indent` on fedora/macOS,
`ctags` on fedora/macOS), `configure-build` / `generate-parser` L0 on 4 families (no autotools /
bison / flex in the ubuntu, debian, nixos, alpine dev frames), `package-artifact` L0 on 4 (no
rpmbuild / abuild in the captured frames), `lint-code` L0 on 3 (gentoo, alpine, macOS: no linter
binary — the class is carried by option flags, `gcc -fanalyzer` ×7 and `readelf --lint` ×8, plus
`makepkg --check`/`ctest --build-and-test` for tests).

**4. The engine landscape is a record of 10 verbs, and it corrects the plan.** The 2-R75 plan
listed 9 verbs and marked 2 implemented. Probed against the repository: `claims/cli.py` exposes
**4 verbs** (`add`, `query`, `stats`, `validate`) and `probes/graph/query.py` **11 query forms**;
so **5 verbs are implemented** (`query-graph`, `assemble-card`, `validate-ledger`, `stats-ledger`,
and `append-claim`, which the plan did not list), **4 partial** (`resolve-intent` — the option-level
D170 resolver; `explain-claim` — `query --with-value`; `trace-chain` — one-hop `pattern`/`seealso`;
`diff-snapshots` — the battery diff helper only), **1 planned** (`route-task`: the spec's tier
table and `[models.<role>]` configuration, no code). Levels per runtime profile are a
*design-level* reading of §26.8 / Annex I.6: **slim 9 L1 + 1 L0** (`route-task` is L0 at slim: one
embedder, no model choice to route), **standard 10 L1**, **max 10 L1** — labelled
`spec-tier-design`, because the engine runtime is not built.

**5. Claims: 1,968 in `capability-census/2026-12-27b` (T5), 49 subjects, 0 errors, idempotent.**
`provides_op` 815, `via_subcommand` 359, `level_of` 333, `equivalent_to` 120, `uses_option` 82,
`no_equivalent` 49, `has_label`/`has_description`/`acts_on`/`has_field` 49 each, `requires` /
`requires_privilege` / `has_effect` / `configured_by` 10 each (engine). Second run adds 0; 26
duplicate ids deduped. The full ledger validates: 2,614,915 claims, 0 schema errors, 0 missing
anchors, 0 bad sha256.

**6. The five domains now have a census each** (§5 table): packages 20 ops × 10 managers (200
cells), programs 53 classes (5,095 member cells), system 10 service actions × 3 init groups + 4
knob ops × 7 families + 30 domain candidates, development 39 classes (806 cells), engine 10
verbs; **166 designed capabilities/verbs**, 1,968 + 10,484 + 1,532 claims on capability subjects
(13,249 claims, 219 capability subjects).

---

## 2. Development landscape

### 2.1 Universe, designed, covered, residue (protocol 34 §5)

| census item | count | note |
|---|---|---|
| inventory tools | 124 | curated T5 `DEV_TOOLS` (name → role, primary capability), `capcensus_dev_src.py` |
| tool@family records | 639 | 124 canonical tools; 227 distinct program names incl. cross-toolchain aliases (`aarch64-linux-gnu-gcc-14`, `gcc-ar`, `llvm-nm` …) |
| dev sub-command nodes in the store | 5,025 | 2,866 with a short (2-R74 dev nodes) |
| … of the inventory tools | 1,831 | 951 with a short (git 1,598 nodes, pip/pip3 34, ctags 0 …) |
| dev option records | 236,497 | 81 option-action candidates matched (curated `(tool, label) → class`) |
| phrases read | 1,590 | 639 synopses + 951 sub-command shorts |
| inventory candidates | 619 | the tool's primary class, confirmed by its card record (kind `inventory`) |
| lexical candidates | 1,080 | 445 synopsis + 635 sub-command shorts (kind `synopsis` / `subcommand`) |
| sub-command-token candidates | 287 | curated per-tool token map (kind `subcommand-token`): git `commit`/`diff`/`branch`/`merge`/`push`/`fetch`/`clone`/`init-db`/`status`/`log`/`tag`/`add`/`stage`, pip `install`/`download`/`wheel`/`lock`/`freeze` |
| option-action candidates | 81 | kind `option`: `gcc --fanalyzer`, `gcc --test-coverage`, `cmake --build`, `ctest --build-and-test`, `readelf --lint`, `gpg --detach-sign`, `rpmsign --addsign`, `dpkg-buildpackage --sign-keyid`, `xcodebuild --test/--exportarchive` … |
| candidates total | 2,067 | 619 + 1,080 + 287 + 81 |
| **designed classes** | **39** | 2 reuse-programs, 4 reuse-89, 33 new; 151 pairs owned; 41 verbs, 27 objects in the lexicon |
| classes covered | 39 (100 %) | classes were designed from the candidate distribution; every class has ≥ 1 member |
| member cells | **806** | over 122 canonical tools, 227 program names, 9 families |
| lexical candidates mapped | **543 (50.3 %)** | 34.2 % of phrases read |
| residue | **537 occurrences (49.7 %)**, 89 pairs | top: `show:unspecified` 61, `generate:archive` 31, `create:unspecified` 18, `show:file` 17, `compile:project` 17, `profile:coverage` 15, `run:file` 13, `run:unspecified` 13 |
| no-verb phrases | 510 | 32 % of phrases: "a wrapper around ar …" (gcc-ar/nm/ranlib), "Usage: …" captures, git helper shorts |
| negatives (L0 cells) | 48 | 13 classes; enumerated in `CAPCENSUS-dev.json negatives_list` |
| levels | L1 599 · L2 207 · L0 48 · **L3 0** | L2 = the member carries sub-node options or an option/env/config record |

### 2.2 The classes (members; tools; families)

| capability | origin | members | tools | families |
|---|---|---|---|---|
| `capability:compile-source` | reuse-programs | 77 | 11 | 9 |
| `capability:archive-object` | new | 75 | 8 | 9 |
| `capability:measure-coverage` | new | 48 | 4 | 8 |
| `capability:inspect-object-file` | reuse-89 | 42 | 7 | 9 |
| `capability:symbols-list` | reuse-89 | 42 | 6 | 9 |
| `capability:build-project` | new (extends build-make) | 39 | 11 | 9 |
| `capability:debug-program` | new | 37 | 12 | 9 |
| `capability:configure-build` | new | 36 | 7 | 5 |
| `capability:translate-messages` | new | 33 | 8 | 6 |
| `capability:link-binary` | new | 29 | 6 | 9 |
| `capability:sign-artifact` | new | 27 | 7 | 7 |
| `capability:resolve-dependency` | new | 26 | 6 | 9 |
| `capability:install-dependency` | new | 17 | 6 | 7 |
| `capability:generate-parser` | new | 20 | 4 | 5 |
| `capability:preprocess-source` | new | 18 | 2 | 9 |
| `capability:run-tests` | new | 18 | 6 | 9 |
| `capability:lint-code` | new | 17 | 2 | 6 |
| `capability:profile-program` | new | 16 | 5 | 9 |
| `capability:strip-symbols` | reuse-89 | 16 | 2 | 9 |
| `capability:generate-docs` | new | 13 | 5 | 7 |
| `capability:assemble-object` | new | 12 | 1 | 9 |
| `capability:trace-program` | new | 10 | 4 | 8 |
| `capability:package-artifact` | new | 10 | 7 | 5 |
| `capability:version-control-{commit,stage,diff,branch,merge,push,fetch,clone,init,status,log,tag}` (12 classes) | 1 reuse-programs (commit) + 11 new | 9–10 each | 1–2 (git; clone +scalar, log +gitk) | 9 |
| `capability:strings-extract` | reuse-89 | 9 | 1 | 9 |
| `capability:publish-artifact` | new | 4 | 4 | 1 (macos) |
| `capability:format-code` | new | 3 | 2 | 2 (fedora, macos) |
| `capability:index-symbols` | new | 2 | 1 | 2 (fedora, macos) |

Per-class `members[]` carry program, family, canonical tool, kinds (inventory / synopsis /
subcommand / subcommand-token / option), sub-command option count, level, tokens; each class
carries an `evidence_sample` (≤ 30 phrase records) and `by_family` levels.

### 2.3 Mapping to the existing ids and cross-census collisions

- reused from the programs census (2-R75): `capability:compile-source` (77 dev members; 24 in
  programs), `capability:version-control-commit` (9; 11 in programs).
- reused from the curated 89: `inspect-object-file`, `symbols-list`, `strip-symbols`,
  `strings-extract` (the binutils tools are the dev members of these curated classes).
- `capability:build-project` extends `capability:build-make`; `capability:sign-artifact` is
  adjacent to `capability:sign-file` and `capability:code-sign` (macOS `codesign` is not in the
  dev frames); `capability:archive-object` subsumes the static-library sense of archive creation.
- **4 pair collisions** with the programs pair table are recorded (see §1.2): the same English
  phrase reconciles to a different intent in the toolchain domain.

### 2.4 Method notes

- **Candidate sources** (all confirmed against the dev card store in the ledger):
  (a) inventory — the tool's primary capability, confirmed by the `has_summary` card record;
  (b) lexical — `extract(phrase) → (verb, object)` over synopses and sub-command shorts with the
  dev verb (41) / object (27) lexicons, first-verb-by-position, object-by-order;
  (c) token — a curated per-tool sub-command token map, confirmed by the captured sub-command node
  (used where the node has no short — pip, git init-db, swift-package);
  (d) option — a curated `(tool, option label) → class` map, confirmed by the `has_option` record.
- **Tool identity**: a program name is canonicalised by stripping a version suffix and a
  cross-toolchain target prefix (`aarch64-linux-gnu-gcc-14` → `gcc`); only real target prefixes
  (arch + linux/none/apple/darwin) are stripped, so `glib-compile-schemas` and
  `debugedit-classify-ar` are not mistaken for `as` / `ar`.
- **Member level**: L2 when the member's sub-command node carries ≥ 1 option or the program has an
  `has_option`/`has_env`/`has_config` record; else L1. L0 = the class has no member tool in that
  family's dev card store (an evidence-negative, recorded with reason).
- **Equivalence**: the first member's canonical tool is canonical; every other tool of the class
  gets `equivalent_to {equivalence: full}` (120 claims).

---

## 3. Engine landscape

The engine's own verbs, probed against the repository (`claims/cli.py --help`, `probes/graph/query.py`,
file existence, ledger counts) and the specification (§6.3, §26.8, Annex I.6, §33, §34; protocols
24, 28, 31 §7).

| capability | status | built evidence (probed) | slim | standard | max |
|---|---|---|---|---|---|
| `capability:query-graph` | **implemented** | `claims/cli.py query` (4 filters + `--with-value`); `probes/graph/query.py` 11 forms (label, options, operations, resolve, caps, seealso, pattern, config, env, semantic, stats) | L1 | L1 | L1 |
| `capability:resolve-intent` | partial | `probes/graph/query.py resolve <name> <label> --hosts` (D170 option resolver); intent → routine (31 §7) designed only | L1 | L1 | L1 |
| `capability:route-task` | planned | spec §26.8 tier table, Annex I.6, D134/R235/NFR65; `[models.<role>]` + tier in `config.toml`; no code | **L0** | L1 | L1 |
| `capability:explain-claim` | partial | `claims/cli.py query --with-value` returns value + anchor (file, sha256, pointer); no explain verb | L1 | L1 | L1 |
| `capability:trace-chain` | partial | `query.py pattern --consumes/--provides` (one hop), `seealso`; no transitive tracer | L1 | L1 | L1 |
| `capability:diff-snapshots` | partial | `probes/graph/validate_label_map.py battery_diff(before, after)`; no general snapshot diff | L1 | L1 | L1 |
| `capability:assemble-card` | **implemented** | `cards/build_cards.py` (cards + `subcommands[]`), `probes/capabilities/*` census builders | L1 | L1 | L1 |
| `capability:validate-ledger` | **implemented** | `claims/cli.py validate`, `claims/validate.py`, `claims/parity.py`, `claims/run_all.py` | L1 | L1 | L1 |
| `capability:stats-ledger` | **implemented** | `claims/cli.py stats` | L1 | L1 | L1 |
| `capability:append-claim` | **implemented** (not in the plan) | `claims/cli.py add`, `claims/claimlib.py Writer` (idempotent on claim_id) | L1 | L1 | L1 |

**Field completeness** (protocol 34 §1 fields): preconditions 10/10, effects 10/10,
configuration surface 10/10, profile levels 30/30, evidence 10/10, implemented_in 9/10
(`route-task`: none). Status: **implemented 5, partial 4, planned 1**.

Honesty notes:
- **level per runtime profile is design-level** (`confirm: spec-tier-design`). The tier
  composition is §26.8 / Annex I.6: slim = small int8 embedder + optional slim LLM; standard =
  code embedder + lazy reranker + 0.8B/2B LLM; max = EmbeddingGemma-2 Q8 + bge-reranker-v2-m3 +
  2B/4B LLM. No runtime probe exists, so the only L0 is structural: `route-task` has nothing to
  choose at slim.
- **configuration surface**: as built, no engine key governs a verb — the CLIs take arguments and
  read `data/claims/claims.db` / `data/graph/graph.db`; the only keys the spec names for a verb are
  route-task's `[models.<role>]` and the tier (§26.8, I.6) in `~/.config/codex/config.toml` (§6.3).
  Preconditions are all `privilege: user`, `network: false`; `config: true` only for route-task.
- **`append-claim`** is recorded although the 2-R75 plan listed 9 verbs: the census measures the
  CLI, and the CLI has 4 verbs (`add`, `query`, `stats`, `validate`).

---

## 4. Residue (enumerated, not dropped)

- **Development lexical residue: 537 occurrences (49.7 %), 89 distinct pairs** — top:
  `show:unspecified` 61, `generate:archive` 31, `create:unspecified` 18, `show:file` 17,
  `compile:project` 17, `profile:coverage` 15, `run:file` 13, `run:unspecified` 13,
  `create:file` 12, `search:commit` 12, `compare:working-tree` 12, `run:repo` 12. Next class
  candidates: `generate:archive` (repository/archive helpers), `show:file`, `create:file`.
- **No-verb phrases: 510** (32 %): `a wrapper around ar｜nm｜ranlib adding the --plugin option`
  (gcc-ar/gcc-nm/gcc-ranlib, 8 each), `Usage: c++/cc [options] file...` (6 each), `Offline tool to
  handle gcda counts.`, `Scalar is a repository management tool …`, git helper shorts.
- **Sub-command nodes without a short**: 2,159 of the 5,025 dev nodes (and 880 of the inventory's
  1,831) — no candidate by protocol §4.2 unless a curated token map applies (287 tokens);
- **Phrases of non-inventory programs** (the rest of the dev card store: busybox 517 nodes, lvm
  176, netctl 136, udevadm 128 …) are the programs landscape's evidence and are not part of this
  census;
- **Engine**: no unconfirmed cells, no unresolved options (the records are curated + probed);
  1 L0 cell (`route-task` at slim); `route-task` has no implementation.
- **L3 not evaluated** for the development landscape (no observed configuration record attributes
  a set value to a dev capability).

---

## 5. The census summary across the five domains

Numbers are read from the stores and the ledger by `claims/migrate_capcensus2.py` (written to
`CAPCENSUS-report-2R78.json` `summary[]`), never retyped.

| landscape | round | capabilities | cells | present | partial | absent | residue | coverage | levels | claims |
|---|---|---|---|---|---|---|---|---|---|---|
| packages | 2-R73 | 20 ops | 200 | 129 | 49 | 22 | 8 unconfirmed | 89.0 % (cells) | L0–L3 per family | 1,532 (`capability-ops`) |
| programs | 2-R75 (+2-R76 scrub) | 53 classes | 5,095 member cells | 5,095 | 0 | 19 L0 cells | 6,745 occurrences / 382 pairs | 60.0 % (lexical candidates 10,136/16,881) | L1 4,021 / L2 1,074 / L0 19 | 8,231 in `2026-12-27` |
| system | 2-R75 | 44 (10 service + 4 knob + 30 domain candidates) | 58 (30 + 28) | 47 | 4 | 6 | 1 unconfirmed cell; 20 partial + 1 unknown domain candidate | 87.9 % (cells) | service L1 30; knob L2 23 / L1 3 / L0 2 | 283 in `2026-12-27` |
| **development** | **2-R78** | **39 classes** | **806 member cells** | 806 | 0 | 48 L0 cells | **537 occurrences / 89 pairs**; 510 no-verb phrases | **50.3 %** (lexical candidates 543/1,080) | **L1 599 / L2 207 / L0 48 / L3 0** | **1,848** (`2026-12-27b`) |
| **engine** | **2-R78** | **10 verbs** | **79 fields** (10 preconditions + 10 effects + 10 config surfaces + 30 profile levels + 10 evidence + 9 implemented_in) | 5 implemented | 4 partial | 1 planned | 1 L0 profile cell | **90.0 %** (verbs implemented+partial) | slim 9 L1 + 1 L0; standard 10 L1; max 10 L1 (spec-tier-design) | **120** (`2026-12-27b`) |
| **total** | | **166 capabilities/verbs** | 200 + 5,095 + 58 + 806 + 10 | | | | | | | **13,249 capability claims, 219 subjects** |

---

## 6. Findings while building

1. **The dev frames hold no Rust, Go or Node toolchain.** `rustc`, `cargo`, `go`, `node`, `npm`,
   `pytest`, `eslint`, `clang-tidy`, `shellcheck`, `cppcheck` are absent from both card stores
   (queried by name: 0 `has_summary` records). The language package managers of the dev landscape
   are therefore **pip/pip3** (ubuntu, debian, fedora, macos; 17 sub-command tokens each, mostly
   without shorts), **cpan** (5 families), **nix-env** (nixos), **swift-package** (macos) — the
   owner's list named npm/cargo/go, which the 2-R48 frames never installed (the frames are the
   distro C/C++ development baselines). A language-toolchain frame is a capture task, not a census
   result.
2. **Linters are reached by option, not by program.** No linter binary is in the dev frames;
   `capability:lint-code` is carried by `gcc -fanalyzer` (7 families) and `readelf --lint`
   (8 families), `capability:measure-coverage` by `gcov*` (8) and `gcc -ftest-coverage` (option).
3. **`publish-artifact` is a macOS-only capability in this evidence** (`altool`, `notarytool`,
   `stapler`, `xcodebuild --exportArchive`); on Linux the dev frames hold no upload/publish tool
   (no `dput`, `twine`, `gem`, `npm`).
4. **Autotools and parser generators are absent from four dev frames** (ubuntu, debian, nixos,
   alpine) — L0 cells for `configure-build` and `generate-parser`.
5. **git dominates the sub-command evidence**: 1,598 of the 5,025 dev nodes are git (1 per
   sub-command × 9 families); the 12 VCS classes have git as the only tool (9 classes) or git plus
   one member (`scalar` in clone, `gitk` in log); `svn` contributes no sub-command node.
6. **Two false canonicalisations were caught and fixed by the prefix guard** (`glib-compile-schemas`
   → `as`, `debugedit-classify-ar` → `ar`): a cross-toolchain prefix must start with an
   architecture token and contain linux/none/apple/darwin.
7. **The programs-census pair table and the dev pair table disagree on 4 pairs** (§1.2) — English
   "merge files" is `sort-lines` in programs (sort -m) and `version-control-merge` in dev (git
   merge-file); pair tables are per landscape, ids stay global.
8. **The 2-R75 engine plan under-counted the built surface**: it marked 2 of 9 verbs implemented;
   the repository has 4 `claims/cli.py` verbs and 11 graph-query forms — 5 implemented, 4 partial,
   1 planned, plus one verb (`append-claim`) the plan did not list.

---

## 7. Verification

- Builders deterministic: re-run produces the same JSON (counts identical; only `generated_at` /
  `seconds` change). `capcensus_dev.py` 22 s, `capcensus_engine.py` 8 s (subprocess probe + file
  existence + ledger counts), no model, no VM.
- `claims/migrate_capcensus2.py`: 1,968 claims in 8.5 s, `validate_new`: 1,968 scanned, 0 errors
  (predicate/vtype, subject grammar, claim_id recompute, anchor file exists); second run adds 0
  (26 duplicate ids deduped).
- Ledger-wide `python3 claims/validate.py`: **2,614,915 claims, 30 files, 0 schema errors, 0
  errors, claim_id recomputed ok 2,614,915, anchors 214,365 unique files, 0 missing, 0 bad
  sha256**.
- Queries: `python3 claims/cli.py query --subject capability:build-project --predicate provides_op`
  returns the dev members; `--predicate no_equivalent --source capability-census` returns the dev
  + engine negatives; `--subject capability:route-task --predicate level_of` returns the three
  profile cells.

## 8. Limits

- The development classification is **lexical-first** (curated tool inventory + verb/object
  lexicons + token/option maps): it is a census device, not a semantic classifier; 49.7 % of
  lexical candidates and 32 % of phrases stay residue and are enumerated. Sub-command shorts are
  noisy for helper sub-commands (e.g. `git mktree` → `build:project`, `git hook` → `run:test`
  before the `run:unspecified` pair was dropped) — the member records carry the evidence tokens
  and kinds so a later pass can prune.
- The dev universe is the **toolchain inventory**, not the whole dev card store (the rest is the
  programs landscape's evidence); an inventory tool absent from `DEV_TOOLS` (e.g. `objcopy`,
  `elfedit`, `dwp`, `groff`, `xsltproc`) is outside the inventory.
- Levels are L1/L2 from card records; **L3 is not evaluated**; the dev census is per family (the
  9 dev snapshots), not per host-at-a-moment.
- The engine levels are **design-level** from the tier table, not measured runtime facts; the
  engine runtime is not built.
- Frame capture gap: no Rust/Go/Node toolchain, no linter, no Linux publish tool (finding 1–3).

## 9. What next

1. A language-toolchain dev frame (Rust, Go, Node, Python test stack, linters) — a capture task
   (2-R48-style frame) to close the `lint-code`, `format-code`, `run-tests` families and give
   `install-dependency` its npm/cargo/go members.
2. Prune the sub-command short noise (helper sub-commands) and the option-action map (more
   `(tool, label)` rows: `ctest --test-dir`, `meson test`, `dpkg-buildpackage --check-command`).
3. Engine: build `route-task` (tier selection, `[models.<role>]`) and the intent → routine
   resolver (31 §7); promote `explain-claim` / `trace-chain` / `diff-snapshots` from partial.
4. Routine binding (protocol 34 §8): `capability has_routine routine:<rid>` for the dev classes
   that have a routine; L3 evaluation on the dev VM snapshots.

## 10. Files

- **New:** `probes/capabilities/capcensus_dev_src.py`; `probes/capabilities/capcensus_dev.py`;
  `probes/capabilities/capcensus_engine.py`; `claims/migrate_capcensus2.py`;
  `docs/2-research/data/program-surface/CAPCENSUS-dev.json`; `CAPCENSUS-engine.json`;
  `CAPCENSUS-report-2R78.json`; `docs/2-research/2-R78-capability-census-dev-engine.md`.
- **Modified:** `docs/3-implementation/34-capability-accounting-protocol.md` (§6 statuses + §12
  built-instance note).
- **Ledger (git-ignored):** `data/claims/capability-census/2026-12-27b.jsonl` (1,968 claims),
  `data/claims/claims.db`.
