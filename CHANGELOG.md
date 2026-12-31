# Changelog

All notable changes to the specification and the repository are recorded here.
Format: [Keep a Changelog](https://keepachangelog.com/en/1.1.0/). Versions are *specification*
iterations; the software version starts at M0 and the first tagged release is `0.1.0-rc.1`.

## [0.1.0-rc.1] — 2026-12-31 — first release candidate (T189, ORD-185)

The first tagged release of the `codex` CLI. Milestones closed: M0, M1, M1.5, M2, M3.5 part 1,
M4, M5, M6, M7, M8, M9 (1,263 workspace tests; records to D332).

### Added

- **Install surface** — `install.sh` (POSIX sh): macOS arm64/x86_64 and Linux x86_64/aarch64; downloads
  `codex-<tag>-<target>.tar.gz` and its `.sha256`, verifies the digest, installs to
  `${CODEX_INSTALL_DIR:-$HOME/.local/bin}`, and on Linux places the systemd **user** unit
  `codex-daemon.service` (`packaging/linux/codex-daemon.service`) in
  `${XDG_CONFIG_HOME:-$HOME/.config}/systemd/user/`; `CODEX_RELEASE_BASE`/`CODEX_SOURCE_BASE` install
  from a local directory or mirror, `CODEX_TARGET` forces a target, `CODEX_NO_UNIT=1` skips the unit.
- **Homebrew** — `packaging/homebrew/codex.rb` (tap `tmaone/homebrew-codex`): installs the prebuilt
  macOS tarball (arm or Intel), `sha256` pinned from the release build by
  `packaging/homebrew/pin-sha256.sh`, `test do` asserts `codex --version`.
- **Packaging tests** — `packaging/tests/install_local.sh` (four legs: host target, Linux via fake
  `uname`, unit-from-tarball, tampered digest refused) and `packaging/tests/audit_formula.sh`
  (`ruby -c`, `brew style`, structure, pin round trip, `test do` simulation, unit checks).
- **`packaging/README.md`** — the release assets, the tap, the unit and the checklist.

### Changed

- **Version `0.1.0-rc.1`** — root `Cargo.toml` `[workspace.package]`; every crate inherits it
  (`codex-secrets` moved from its own `0.1.0` to `version.workspace = true`); path-dependency
  versions follow; `codex --version` prints `codex 0.1.0-rc.1`.
- **README** — an Install section (Homebrew, `install.sh`, from source), the status badge and the
  status line name the release candidate; `docs/README.md` carries a release pointer.
- **`benches/RELEASE.md`** — cold start re-measured on the release-candidate binary: `codex get
  env.PATH` median 51.3 ms (was 58.7 ms; Annex I ≤ 80 ms, PASS), `--version` 12.0 ms.

## [3.8] — 2026-12-28 — learned compositions (2-R87, protocol 36)

- **`docs/2-research/2-R87-learned-compositions.md`** — 12 fan-out angles (exa/tavily/brave) + 5 primary pages:
  context-keyed cues beat flat retrieval (STITCH +35.6 %), CBR consultation peaks at one case, experience learning
  works by form (ExpeL/UCE), memory poisoning is the main risk (AgentPoison/MINJA/sleeper), approvals are not
  labels (88–92 % after 20 approvals), stale-use needs its own metric (Memora FAMA), replay misleads.
- **`docs/3-implementation/36-learned-compositions-protocol.md`** (v0.1) — the `comp` record, captured context
  signature, seven dispositions (no learned allow), labels/witnesses, formation/lifecycle, consultation block k ≤ 3,
  evaluation.
- **`docs/1-specification/codex-engine-spec-v3.8.md`** — Edition 3.8: §31.13 Compositions; §22.2 `context_sig`/
  `chosen_resolution`; §31.2 never-labels; §31.3 `comp` row. SR-01…SR-07 still pending for the next fold.

## [3.9] — 2026-12-28 — SR-01…SR-07 folded (language requests)

- **`docs/1-specification/codex-engine-spec-v3.9.md`** — Edition 3.9 (built from v3.8): §8.2 grammar + §8.3 semantics for the boolean operators
  (`&`/`|` eager; `&&`/`||` shell chains; precedence), the redirects (`>` `>>` `!>` `!>>` `:>` `:>>` `<`; per-step, block group) and the `->` alias;
  the glyph layer (ASCII canonical, display glyphs, keyword/LaTeX aliases, `copy = glyphs|typed`, `glyphs = off`); the fenced multiline string
  (``` ``` ```, dedent, interpolation, `r` raw) with REPL/CLI continuation, no heredoc/here-string; §7.6 a Str piped = its UTF-8 bytes;
  §8.3 env reads (bare `ENV_IDENT` = `env.<NAME>`, `E_ENV_UNSET`, empty is a value, secret handles, `FOO = v` → session plane); §10.1 the
  `universal` plane; §8.7/§8.14 the list vocabulary; §21.8 validation colours (five states, P1) and §21.15 the two-gutter transcript + `gutter.time`.
- **`docs/3-implementation/SR-REGISTER.md`** — SR-01…SR-07 marked folded; SR-03 section restored.

## [3.10] — 2026-12-28 — prompt synthesis (SR-08, 2-R88, protocol 37)

- **`docs/2-research/2-R88-prompt-synthesis.md`** — 13 fan-out angles (~250 results) + 3 primary pages: instruction hierarchy is a hint not a guarantee; context is a budget (lost-in-the-middle, context rot); constrained decoding leaves semantic failure (constraint tax on sub-3B: valid 100 % but accuracy 19.7 → 11.0 %); spotlighting >50 % → <2 % but the gate is the boundary; format spread up to 76 pp on small models; reasoning effort high/xhigh, ultra optional; prompt optimisers break unscored contracts (citation validity −10.7…41.6 pp).
- **`docs/3-implementation/37-prompt-synthesis-protocol.md`** (v0.1) — PromptPlan record, ten blocks, precedence, modes registry (six), sources + citation ids, budgets, contracts, security, versions, gate, ladder, user-visible, interface.
- **`docs/1-specification/codex-engine-spec-v3.10.md`** — Edition 3.10: new §35 Prompt synthesis; §32.8 optional ultra rung with reasoning high/xhigh; §22.2 prompt plan record; §31.13.6 points to the §35 hints block.

## [3.11] — 2026-12-28 — navigation: one location cursor, graph and fs (SR-09)

- **`docs/1-specification/codex-engine-spec-v3.11.md`** — Edition 3.11: §7.10 `ctx.loc` (graph dots / fs slashes), `ctx.prev`, `ctx.stack`; §8.10 the active domain of T4 = the root domain of the location and its contextual verbs; §21.4 the view pane as a tree with collapsed **shape hints** (`N kids · {grandchild sample}`), depth 2, keys; §21.7 `loc` segment; §21.13.2 glyph rows `▦` graph / `▸` fs (ascii `g`/`f`); §21.15 echo location prefix; §21.20 the cursor and the REPL multi-line prompt block.
- **`docs/3-implementation/SR-REGISTER.md`** — SR-09 folded.

## [3.12] — 2026-12-28 — the user layer: profiles, lineage, export/import (SR-10)

- **`docs/3-implementation/38-user-layer-protocol.md`** (v0.1) — the profile object, kinds, lineage, what travels and what never, export/import plan through the write gate, settings, user domains.
- **`docs/1-specification/codex-engine-spec-v3.12.md`** — Edition 3.12: new §36 (profiles; default everything, sessions/learned opt-in; `{secret: NAME}` references; deterministic export; import validate→plan→apply; nothing executes, triggers disabled; one active profile; `codex profile` verbs); §7.12 the `user` root with declarative resolvers; §6.3 profiles dir.

## [3.13] — 2026-12-28 — profile revisioning: the commit policy (SR-10 steering)

- **`docs/1-specification/codex-engine-spec-v3.13.md`** — Edition 3.13: §36.8 — revisioning when the profile dir is a git repo: intent-only content, content-based pending, commit on session close / considerable change (3 items or structural, after 120 s quiet) / explicit, never on start or from routines, annotated message, `private/` gitignored.
- **`docs/3-implementation/38-user-layer-protocol.md`** §8b.

## [unreleased] — graph protocol + deterministic prototype (step F1)

- **`docs/3-implementation/24-program-graph-protocol.md`** (v0.1) — ProgramGraph design: node types
  (host, program, option, value, positional, doc, reference, operation, class, kind, capability),
  12 edge types with derivation table, the class-aware operation overlay per D168–D170
  (`operation —resolves_to→ per-host option`, argv-fragment resolver with host-specific errors),
  exact + semantic query surface (bge-small int8 ONNX; TF-IDF fallback), 2-R31 confidence on nodes.
- **`probes/graph/`** — working prototype: deterministic cards (stages 0,1,2,4,5; no model) for
  119 names × 4 snapshots = 476 cards; SQLite graph (9,984 nodes, 20,410 edges, 1,758 operations);
  query CLI + timed battery. Store under `data/graph/` (git-ignored).
- **`docs/2-research/2-R34-graph-prototype.md`** — verdict and measured numbers (build 9.9 ms/card
  mean; exact queries < 3 ms; semantic 2–3.6 ms; 42 % of (operation, host) pairs unresolved —
  the short-only label vocabulary gap); `IR-V47`.

## [3.7.1] — 2026-12-27 — 2-R78–2-R80 folded (capability census five domains + runtime capability query; patch edition on §34)

- **`docs/1-specification/codex-engine-spec-v3.7.1.md`** — Edition 3.7.1, built from v3.7 (untouched):
  - **§34.14** — the development landscape: 39 toolchain classes (2 reuse-programs, 4 reuse-89, 33 new), 151 pairs, 806 member tool×family cells over 124 inventory tools / 227 program names, 9 families; 2,067 candidates; lexical 543/1,080 = 50.3 %; residue 537 occurrences / 89 pairs + 510 no-verb phrases; 48 L0 cells in 13 classes; levels L1 599 / L2 207 / L0 48 / L3 0; limits (no Rust/Go/Node toolchain, linters reached by option, publish macOS-only).
  - **§34.15** — the engine landscape: 10 verbs (9 planned + `append-claim`), **5 implemented / 4 partial / 1 planned**, 79 fields, profile levels slim 9 L1 + 1 L0 / standard 10 L1 / max 10 L1 (`spec-tier-design`).
  - **§34.16** — the census summary across the five domains: 166 capabilities or verbs, 6,169 cells, 13,249 capability claims on 219 subjects.
  - **§34.17** — the runtime capability query (`probes/runtime/capability.py`): `resolve` / `intent` / `how` / `levels` / `list`; 194 records, 7,473 members, 26 aliases; threshold 1.7 abstention; 76 cases — hit@1 **91.7 %**, hit@3 95.8 %, abstain 4.2 %, held-out paraphrases 76.0 %, `how` 90/91 (98.9 %), e2e 98.1 %; the 2-R80 overlays and the paraphrase lexicon (152,056 T7 `intent_example` claims → 2,121 phrasings / 153 capabilities); residue 6; the honest caveats (held-out no longer pristine, program-attributed lexicon noise).
  - **Annex V** — the record: no new ids, the amendment table and the errata list (§V.3: the planned→built rows, the ledger 2,614,915 claims, the query index 194 / 7,473 not 195 / 7,361, the post-scrub program census figures).
  - **§34.7 / §34.13 / §33.8 / chapter brief** — corrections: development and engine `planned` → `built`, the ledger total, the post-scrub program numbers; the v3.7 change table is replaced by the v3.7.1 one (the old one stays in v3.7).
- `README.md`, `docs/README.md`, `docs/1-specification/README.md` — the edition pointer moves to v3.7.1; `requirements-register.md` gets a note that these rounds minted no ids.

## [3.7] — 2026-12-27 — rounds 23–24 folded (knowledge root, T7 adapters, lingual vendor, capability accounting, system landscape)

- **`docs/1-specification/codex-engine-spec-v3.7.md`** — Edition 3.7, built from v3.6 (untouched):
  - **Annex U** — the round record and amendments: ids D197–D215, R313–R342, NFR86–NFR93,
    Q103–Q110; the measured tables; errata in v3.6 corrected here.
  - **§33** (new) — the knowledge root: subject × claim × source; six subject classes; nine source
    tiers T1–T9; the claim record (`claim_id` content-addressed, append-only); the predicate × tier
    authority matrix with conflicts kept; admission rules; the licence ledger (gates shipping,
    never evaluation); the adapter → mapper → validator → ledger contract; what the ledger holds
    (**2,612,947 claims**, 0 errors, parity 100 %); **17 T7 adapters, 797,940 claims**; the
    documentation corpus (46,548 records); capture failure as a record (`2-R76`); the views.
  - **§34** (new) — capability accounting and the system landscape: a capability is a function
    (protocol 31), the capability record and its predicates (34), the level facet L0–L3 over the
    three state planes (25), derivation and the census, the landscapes built (package-manager
    operation matrix 200 cells 129/49/22/8 · program census 53 classes, 10,135/16,881 = 60.0 % ·
    system action matrices 30 + 28 cells), the **51 classes / 452 enumerators** surface (33) and
    the nine-family probe, the VM snapshot pipeline (32), sub-command cards (schema v1.2, 8,381
    nodes / 65,371 options / 79,288 claims), routines (29) and artifacts (30).
  - **§32.12** (new) — lingual vendoring: 17 kinds, gate v1 / v1.1 / **v1.2** (short-anchor
    leniency, evidence vocabulary), the context plan `ctxplan-v1` (§4b), the mappable-field
    inventory (§4c), textual sectioning with on-demand auxiliaries (§4d), `LINGUAL-cases-v2`
    (599 cases, 420 dev / 179 holdout), the produce numbers (4B cards 60 % after the cut, knobs
    51.7 %, config 55 %, env not ready; ultra 106.4 s/card, 3,539 cards ≈ 104.6 h).
  - **§7.15** (new) — the stores and the ledger; the landscape naming
    `data/{programs,development,system,packages,container-extension}` and
    `data/{cards,cards-development,docs,docs-development}`.
  - **§25.9** (new) — unit text C0/O2/D2/E0/K0, LIGHT bge-small / STANDARD Qwen3-Embedding-0.6B,
    the adopted hooks P1–P9 (`2-R72`) and the rejections.
  - **§10, §32.4, §32.6, §32.11** — the state planes; the `subcommands[]` envelope (schema v1.2);
    the measured-by-rounds-23–24 headline.
  - `### What changed in v3.7 (rounds 23–24)` after §1.11; D197–D215, R313–R342, NFR86–NFR93,
    Q103–Q110 in Annexes B/C/E/F.
- **`docs/1-specification/01-analysis/requirements-register.md`** — rounds 23–24 block: the same ids.
- **`README.md`, `docs/README.md`, `docs/1-specification/README.md`** — point at v3.7.

## [3.6] — 2026-12-25 — rounds 18–22 folded (engine, knobs, ladder, extraction, graph, runtime, adapters)

- **`docs/1-specification/codex-engine-spec-v3.6.md`** — Edition 3.6, built from v3.5 (untouched):
  - **Annex T** — the round record and amendments: ids D189–D196, R296–R312, NFR82–NFR85,
    Q100–Q102; the measured tables; errata in v3.5 corrected here.
  - **§30.5** — the engine pair pinned: `llama-cpp-2 =0.1.161` (`common`, `metal`, `llguidance`;
    `+openmp` on Linux) + `llguidance 1.11.0`/`toktrie 1.11.0`; the JSON Schema compiled per turn;
    compile 0.27/0.68 ms, sampler tax +0.7–1.3 ms/token, +3.23 MiB, 0/248,320 token mismatches,
    40/40 byte-identical to GBNF; `mistral.rs`, `candle`, `mlx-rs`, `ort` rejected.
  - **§30.7** — the measured knob profile (n_ctx 8192/4096, 4 threads, batch 4096, flash auto, KV
    f16, mmap on, mlock off, `-ngl 99`, one context per process) and the mandatory prefix/KV state
    reuse: 5.68 s → 1.51 s per turn (−73 %), prefill 4.28 s → 0.09 s, bit-identical; `q4_0` KV
    rejected (invented 31.0 % vs 13.5 %); `kv_cache_seq_rm` fails on the hybrid.
  - **§32.7–§32.9** — protocol 23's field-record cards, stages 0–6, gates G1–G8; consensus
    annotation-only (2.2 % adoption precision); the strings probe (64.1 % documented, family-unknown
    tokens only).
  - **§32.8** — dataset bullets become the eight host families, Alpine a container extension
    (D187); the ladder closed: 2B standard, 4B thorough (2.2× latency, 3.2 GB, +2.6/+1.7 pp), no
    light tier (D171 closed, D191).
  - **§32.11** — measured-by-rounds-18–22 summary.
  - D188 superseded in part (D189/D190/D195); D171 marked closed.
- **`docs/1-specification/01-analysis/requirements-register.md`** — rounds 18–22 block: D187–D196
  (D187/D188 added retroactively), R296–R312, NFR82–NFR85, Q100–Q102.
- **`README.md`, `docs/README.md`, `docs/1-specification/README.md`** — point at v3.6.

## [3.5] — 2026-12-24 — round-20 research folded (dispatch, elevation, selectors, env, jobs)

- **`docs/1-specification/codex-engine-spec-v3.5.md`** — Edition 3.5: §8.9–§8.13 amended from
  `dispatch-and-namespace-prior-art.md` and `selectors-env-jobs-prior-art.md` (V313–V327):
  load-time ambiguity scan and immutable built-in table; six-tier elevation T0–T5; one glob
  dialect; `type` vs `mime` correction; `@unset`/`@clear`; dispatch-time env snapshot; job
  handle; builder AST key; static-kind completion. R286–R295, D182–D186, Q98–Q99.

## [3.4] — 2026-12-23 — the language blueprint (round 20, R-LANG-1…9)

- **`docs/1-specification/codex-engine-spec-v3.4.md`** — Edition 3.4:
  - **§8.9** methods and multiple dispatch (generic verbs, `@methods` rows, kind lattice, Julia
    specificity, ambiguity → pick, `E_NO_SUCH_METHOD`);
  - **§8.10** namespace elevation (prelude · contextual · capability; precedence, shadowing,
    `lang.prelude`);
  - **§8.11** canonical `Query<T>` and the convergence table (`'*.md'`, `files("md")`,
    `files.contain`, regex, `type == …`);
  - **§8.12** environment overlays (the `node` plane, `ENV=val`, `[ENV=val]`, projections,
    `job[…]`, `pkg[…]`, `@env`);
  - **§8.13** graph-mounted functions and `Builder`;
  - **§8.14** units, vector operations, the hard boundary;
  - §8.2 grammar (`mount_path`, `lambda`, `brackets`, `env_overlay`, `cmd_stmt`, `glob_lit`),
    §8.4 rule 6, §8.5 pointer, §8.6 `@methods`, §10.1 `node` plane, §11.3, §13.2, §14.3–14.5,
    §16.2 phases, §27.6, §29.1 four passes;
  - **Annex S** — grammar delta, alias table, worked examples A–E.
  - R264–R285, D172–D181, Q95–Q97; `review-round-20.md`; plan `review-round-20-plan.md`.

## [3.3] — 2026-12-23 — the 150-program measurement (round 19)

- **P2 `role+task` is the standard preamble**: 2B 100 % valid / 0 % truncated / 84.9 % long recall / 99.4 % dash / 10.2 % invented; role-only is harmful; the system sentence is dropped (D159).
- Grammar/schema by measured gain: closed-world gate (adopt), bounded whitespace `\s*` ≤ 8 (adopt), chunking over the window (adopt); enum names, two-pass, `kind` field, tighter caps rejected (D160).
- 2B host numbers: RSS 1.67 GB, ~500 prompt tok/s, ~31 gen tok/s, TTFT 5.4 s at 12k chars, 4 threads, greedy deterministic (D161).
- NixOS frame = `nixos-system` 838 programs (89 attrs), `nixos-minimal` 481 kept (D162).
- Deny list governs the unsandboxed sweep only; sandboxed denied pass 107 → 72 help-like (D163); macOS no-doc union 99 of 1,570 (D164).

## [3.2] — 2026-12-23 — model floor and no-exclusion policy (round 18)

- **2B is the standard minimum** for documentation extraction; **0.8B is the `light` tier** (summaries only, no option/subcommand typing, kept provisionally); 4B is the `thorough` tier with the closed-world gate (D153).
- **Caps derived from the schema worst case**; a truncating capture is re-run with a doubled cap (D154, NFR79).
- **No exclusion from documentation capture**: deny-listed programs keep full docs and are probed only inside a sandbox; non-runnable programs are recorded, never dropped (D155).
- NixOS frame = full `environment.systemPackages`-sized profile, the 481-program image default kept as `nixos-minimal` (D156).
- Preamble level (`none` / `role` / `role+task` / `role+task+system`) is an ablation dimension; 150-program evaluation set (D157–D158).

## [3.1] — 2026-12-22 — the program surface (round 17)

### Added

- **`docs/1-specification/codex-engine-spec-v3.1.md`** — Edition 3.1: **§32 The program surface**
  (surface classes, origin/provenance, every documentation form and the full help-form space, the
  `ProgramSpec` record, the argument model, subcommands, the harvest job, per-OS datasets and the
  model ladder, safety, Rust blueprint) and **Annex P** (D147–D152, R253–R263, NFR74–NFR78).
- **`docs/3-implementation/21-codex-engine-program-surface-research.md`** — the program-surface
  research roadmap (agenda `R-PROG-1`…`R-PROG-10`, protocol, exit criteria).
- **`docs/2-research/data/program-surface/PROG-pilot-macos27.md`** — pilot census: macOS 27.3.1
  surface counts, man coverage (pilot 75.7 %, corrected to 80.5 % by R-PROG-3), help-form union 95/120, `/usr/share/doc` and completion
  counts.
- **`docs/1-specification/01-analysis/directive-round-17.md`** — the directive record.
- **`docs/2-research/2-R15`…`2-R24`** — the ten program-surface reports (agenda `R-PROG-1`…`R-PROG-10`,
  663 fan-out calls, 9,669 results, 51 provider errors) and **`2-11-program-surface-research-report.md`**
  (consolidated; §32.11 carries the measured table); claims `IR-V36`…`IR-V46`; evidence under
  `2-research/data/program-surface/`.

## [3.0] — 2026-12-22 — implementation research folded

### Added

- **`docs/1-specification/codex-engine-spec-v3.0.md`** — Edition 3.0: Edition 2.6 plus round 16. Body
  amendments (tiers §26.8/§30.6, governor §30.6, write gate §24.5, mount-type refusal §19.3, ladder
  and bounded IntentFrame §30.5, watch §9.3) and **Annex O** (D141–D146, R247–R252, NFR70–NFR73,
  measured tiers, NL-frame evidence, engine pins, acceleration, retrieval/learning/deletion/
  corroboration, write gate and platform, corpora and licence, LoRA, v2.6 errata, what remains
  unmeasured).
- **`docs/1-specification/01-analysis/directive-round-16.md`** — the directive record for the edition.
- **Close-out probes (`docs/2-research/data/closeout/P1`…`P8`)** — P1 static `llama-cpp-2` build and
  the sampler-time grammar tax; P2 the 200-prompt census; P3 ORT embedder/reranker RSS; P4 Linux
  cells; P5 process-crash atomicity; P6 LoRA n=200 and the GGUF round-trip; P7 M1 acceleration;
  P8 the gate-chase. `IR-V18`…`IR-V35` in `2-research/verification-log.md`.

### Changed

- **`docs/2-research/2-R1`, `2-R2`, `2-R3`, `2-R4`, `2-R9`, `2-R10`, `2-R11`** — close-out update
  sections (§13/§14) recording what the probes changed; `2-10` gains §19 (the close-out record) and
  its §1.2 rows carry pointers.

## [Unreleased] — implementation research

### Added

- **`docs/2-research/`** — the implementation-research pass over the roadmap's
  research agenda: one report per item (`2-R1`…`2-R14`, `R-IMPL-1`…`R-IMPL-14`), the protocol and
  report standard (`README.md`), the report template, the fan-out progress and search-quality log
  (`PROGRESS.md`), the claim log (`verification-log.md`, `IR-V1`…`IR-V14`), and the raw evidence
  (`data/`: per-item fan-out records, host probes, the 80-sample relay corpus, the licence pulls).
- **`docs/2-research/2-10-implementation-research-report.md`** — the consolidated report:
  every roadmap item, the cross-item synthesis, the roadmap exit-criteria changes, and the
  annexes (fan-out totals, probe inventory, claim verdicts, blocked probes, the 30-row change list).

### Changed

- **`docs/` reorganised into three stage folders** — `1-specification/` (the specification and
  everything that produces it: `00-source`, `01-analysis`, `02-research` background research,
  `03-inspiration`, `04-review`, and the spec editions v0.1…v2.6 at the folder root),
  `2-research/` (the investigated research questions: `2-R1`…`2-R14`, the consolidated `2-10`,
  protocol, logs, `data/`), `3-implementation/` (the roadmap and, as they open, the round packages
  `20-11`…). Every cross-reference in the repository was rewritten to the new paths; the stage map
  is `docs/README.md`, the specification reading order is `docs/1-specification/README.md`.
  Raw evidence files under `2-research/data/` keep the paths recorded at run time.
- **Roadmap renamed** to `docs/3-implementation/20-codex-engine-implementation-research.md`
  (`codex-engine-implementation-research`).
- `docs/1-specification/02-research/learning-and-model-runtime.md` §4 — the *Forgetful but Faithful* (2512.12856)
  attribution corrected (the abstract claims MaRS, six forgetting policies and the FiFA benchmark,
  not typed stores or per-item provenance/consent/audit fields).

## [2.6] — 2026-12-22

**Round 15 — model runtime, learning, soft memory tiers** (owner directive). Research:
`docs/1-specification/02-research/learning-and-model-runtime.md` (V300–V312).

### Added

- **§30 Models and assets: the runtime we own** — content-addressed asset store under the app
  cache dirs, manifests (id/revision/sha256/quant/dims/licence/params), explicit pinned
  acquisition and verification, one `ModelRuntime` (`ort` for embed/rerank/classify, llama.cpp
  with GBNF/LLGuidance for the LLM; `mistral.rs` evaluated), parameter registry with embedding
  contract, memory governor, lifecycle verbs (`ensure/status/verify/update/gc/remove/export/import`),
  local-LLM roles including companionship, model-file and output safety, Rust blueprint.
- **§31 Learning: how the system gets better with use** — signals from the journal; four scoped
  stores (preferences, cases, recipes, calibrated statistics); case/procedural distillation;
  contextual-bandit ranking and calibration; optional offline, eval-gated LoRA; hooks across
  grounding/contracts/recall/chains/scheduler; consent, inspection, export, deletion with
  tombstones and lineage; poisoning/drift/eval gates; budgets; Rust blueprint.
- **Soft runtime memory tiers** — `slim` 400–700 MB, `standard` 2.0–2.5 GB, `max` 4–5 GB
  including a local LLM; all targets with graceful degrade, `max` may become default if NL
  fidelity warrants (§26.8, §30.6, Annex I.6, D134).
- R235–R248, D134–D140, NFR65–NFR69; Annex N (round-15 record); `docs/3-implementation/`
  (`codex-engine-implementation`) roadmap and research agenda.

## [2.5] — 2026-12-22

**Review round 14 — five-lens audit** (`google/gemini-4-neon`, `codex-spec-v2-1-round14`): all 62
lens findings and all 37 `C87-*` decisions absorbed, Option A accepted across the board. Full record
in **Annex M**; body blocks carry `(round 14, C87-n)`.

### Changed / added

- **Write gate (§24.5–§24.6):** never-unlinked sidecar lock, `O_EXCL` temp, Linux fchmod-before-ACL,
  macOS xattr skip, `F_BARRIERFSYNC` + `F_FULLFSYNC`, snapshot of post-commit bytes, three-way
  rollback through `W1–W7` and steps 1–9, no auto-restore on `E_VERIFY`.
- **Gates (§24.9):** §24A file write gate / §24B resource/API mutation gate; leases unified in one
  `ResourceCoordinator` keyed by `(st_dev, st_ino)`; `mv -n` removed from dry-run; per-item
  compensation log.
- **Contract IR (§16.2, §15.5, §27.1):** one `Contract<Skeleton|Resolved|Anchored>` ADT, four-class
  priority, one error enum, complete MCP manifest (§17.2), `PlanKey` + scoped `GraphAnchor`.
- **Platform (§18.4–§18.5, §19.3–§19.7):** launchd `kickstart -k`, `job-shim` adoption, `state.db`
  snapshot + expand-and-contract, TCC (`E_TCC_DENIED`, `doctor --tcc`), descriptor-anchored
  containment, agent exec sandboxes, `codex-elevated` without `file-replace`.
- **Retrieval (§25–§26):** one discovery chapter in two halves; calibrated `p_relevant` bands;
  K=8 rerank; NFR6 ≤ 400 MB; three-tier model stack authoritative (D27/R41/§I.5 superseded).
- **Structure:** §6.1/Annex D three concentric rings; `machine` mode collapsed (D21 amended, Q18
  closed); two binaries + one crate manifest + `config.toml`; four execution planes (§29.4).
- **Ledgers:** R213–R234; NFR3/4/6/8; D108→D133; Annex J `INV1–INV18`; Annex G.1 completed;
  patch table applied; §26.12/13 and §27.14/15 reordered; Annex L mapping fixed; Annex M added.

## [2.1] — 2026-12-22

Round-13 research folded (`deleg_c215abca`): `sys-taxonomy.md` (V293–V299), `nl-chain-core-prior-art.md`.

### Added

- **Annex L — the `sys` taxonomy leaf by leaf**: ~90 leaves / ~150 cells / ceiling 200; sources,
  fields, cost, permission; naming map to §7.14; prior art (CIM 2.56.0 1,648 classes, Redfish 331
  resource schemas, SMBIOS 47 types).
- **§26.13** — calibrated score bands; capability matching as retrieve → rerank → schema check.
- **§27.15** — twelve adopted additions from the NL→chain prior art (span-sliced `IntentFrame`,
  `slot.aliases`, NIL, `PlanKey`, cost model + critical path, ambiguity taxonomy, multi-witness
  verification, bounded diagnosed repair, PROV-O/OpenLineage export, semantic locks, option
  ladder, eval harness) and the five risks with where each is answered.
- §7.14 prior-art paragraph and the `ip -j route` correction.
- R204–R212, D129–D132; Q94 answered.

## [2.0] — 2026-12-22

**Edition 2** — review round 13: the `sys` root taxonomy and the four-part restructure.

### Structure

- **Part I Conception** (§1–§5), **Part II Architecture** (§6–§19), **Part III The system end to
  end** (§20–§23), **Part IV Implementation and algorithms** (§24–§29), **Annexes A–K**
  (glossary, requirements, NFR, milestones, decisions, questions, traceability, verification,
  budgets, testing, status). Every v1.2 chapter moved with its text; cross-references remapped;
  the old→new map is in Annex G.4.

### New

- **§7.14 The root taxonomy** — `sys` is the root domain; one tree across macOS and Linux; the
  six rules (same id/shape, nouns not tools, honest absence, extensions attach below,
  relaxed-fixed, derived cells declared); the init snapshot vs dynamic split; platform source
  table.
- **§5 The core ideas** — ten ideas with what each makes possible.
- **§20 The execution chain end to end** — twelve stages, component table, seven failure paths.
- **§23 The agent surface** — an agent turn end to end.
- **§26 Semantics, fusion and the models** — signals, RRF + rerank, query analysis, index,
  model tiers and timings, build-time classifier, evaluation, forbidden uses.
- **§27 Chains** — slot kinds and resolvers, resolution algorithm, argv synthesis, universal
  stages, postconditions, dry-run, cost, plan cache, repair, composition, one worked chain.
- **§28 Scheduling, arbitration and jobs**; **§29 Implementation notes**.
- R198–R203, D126–D128, Q94; `review-round-13.md`; research `deleg_c215abca` in flight.

## [1.2] — 2026-12-22

Round-12 research folded (deleg_5c74fba2): `nix-universal-substrate.md`, `model-pipeline.md`,
`macos-prefs-and-sys-attributes.md`; V268–V292.

### Added / changed

- **§21.8 the substrate decision (Q93 → D124)**: nixpkgs is the base catalogue and acquisition
  route (152,779 attrs / 117,241 names; x86_64-darwin 71 attrs — dropped in 26.11), native
  managers overlay for casks, unfree, kernels and firmware; Flox and mise as prior art; Repology
  as join hint (55 % Debian coverage); Docker not needed for index harvest.
- **§13.6 model pipeline**: jina-code 162 MB is the int8 file (fastembed-rs registers 641 MB);
  fastembed-rs gaps; EmbeddingGemma-2 (Apache-2.0); timings (0.6B embed = 166–187 s / 1k
  chunks); rerankers shortlist-only; zero-shot weak → fine-tune/embedding-kNN classifier;
  three stack tiers (200 MB / 700 MB / 1.5 GB).
- **§9.13 corrected**: `system_profiler -detailLevel full` is 28.77 s / 8.86 MB, no
  `SPVolumesDataType`, fonts 23.45 s; unprivileged thermals answer `unknown` (pressure level
  readable); defaults 439 domains, top-level keys only, XML export.
- R195–R197, D124–D125; Q93 answered.

## [1.1] — 2026-12-21

Review round 12: the user's answers to decisions D1–D20 (C65–C81) and the mechanisms they add.

### Added

- **§22.12 The intermediate response** — what converged, the alternatives, the open slots with
  suggestions, the partial contract and the next moves; stable per graph epoch; nothing executed.
  Dispatch without attachment: the daemon owns the job, the TUI may exit, a client resumes with
  `contract.watch(id, since)`.
- **§9.13 The `sys` domain and `config.defaults`** — machine attributes (os, hw, displays,
  storage, usb, pci, fonts, extensions, power, thermals, nvram, locale) mapped to native sources
  on both platforms; macOS preferences wrapped via `defaults` as primary.
- §12.6 three-way rollback; §14.1 no backward compatibility; §17.4 `defaults`; §19.4 index-time
  flag parsing; §21.1 build-time seeding and the Nix-substrate question (Q93, research
  deleg_5c74fba2); §25.2 persistent agent token; §25.7 elevation restated.
- R186–R194, D118–D123, Q93; D1–D20 statuses → agreed.

## [1.0] — 2026-12-21

**Edition 1 — restructured.** Content is that of v0.12 (review round 11); nothing removed,
chapters keep their numbers. Added:

- **Part 0 — The project**: the project in one paragraph; the problem and its three costs; the
  idea (cell, gate, request, ground); the functionality map; what it refuses to be; the fifteen
  **design principles** (P1–P15); the architecture at a glance; four **walks** through the system
  (a sentence→move→verify; an agent→missing capability→report; a planes read; an update during a
  job); how the parts fit and reading paths; conventions; status and the research agenda with
  forced defaults; inspirations and lineage.
- **Eight parts** with openers: Part 0 The project, I Foundations (1–5), II Requirements and
  architecture (6–10), III Engine subsystems (11–14), IV The workspace and its environment
  (15–17), V Asking, grounding, executing (18–23), VI On the machine (24–27), VII Reference
  (28–31, Appendix A).
- **Chapter briefs**: an *In brief* note (concept, basis, stance, implementation, edges) at the
  head of each of the 31 chapters.
- **Contents** list; nine new definition rows (plane, toolchain, tool card, toolset, contract,
  intent, slot, result chain, transaction).
- §2's six principles now point at Part 0.6.

## [0.12] — 2026-12-21

Twelfth synthesis: v0.11 plus review round 11 (C61–C64) — the execution contract, top-down
grounding, `net`, and the Nix stance.

### Added

- **§22 The execution contract** — who does what; the envelope; node kinds (`cell`, `tool`,
  `expr`, nested `contract`, `condition`, `iterate`, `parallel`, `sequence`, `wait`, `assert`,
  `report`, `ask`); composition; modes; arbitration with write-set leases; result chain with
  `uncertain`; error classes; what the prior art settled.
- **§23 Top-down grounding** — bottom-up vs top-down; the skeleton and slot kinds; constraints
  (specificity, deny sets, inheritance union, uniqueness); the slot UI (ghost text, popup,
  nested slots, preview, escape hatch); the candidate index; **§23.7 `net` root domain**.
- §21.8 rewritten for the upstream Nix installer and home-manager/nix-darwin option documents.
- §9.5/§9.12: `net` registered.
- R172–R185, NFR61–NFR64, D109–D117 (D108 revised), Q84–Q92, milestone M8.5.
- Annexes `execution-contract-prior-art.md`, `slot-filling-prior-art.md`,
  `network-and-macos-nix.md` (+ probes); V225–V250.

### Changed

- Inserting §22 and §23 renumbered §22–§29 of v0.11 to §24–§31.

## [0.11] — 2026-12-21

Eleventh synthesis: v0.10 plus review round 10 (C58–C60) — the file-type universe, the package
catalogues, and Nix as a declarative resource.

### Added

- **§21 Knowing what exists: the file-type universe and the package catalogues** — seven type
  sources with measured counts and licences; the merged `type.<mime>` record; recognition order
  and the gaps (Dockerfile, `.db-wal`, Parquet); type → semantics → tools; catalogue records per
  manager with measured sizes (Homebrew 8,801 formulas, nixpkgs 152,779 attrs, Debian 68,829
  packages); popularity as a dated sourced field with ranking weights; classification into the
  capability vocabulary; Nix as declarative resource (meta sweep 14.5 s, structuredAttrs,
  options as config knowledge, nix-index lazily) and the consented reversible counter-offer;
  maintenance (seeds embedded, host sources parsed at runtime).
- R161–R171, NFR57–NFR60, D101–D108, Q77–Q83, milestone M8.0.
- Annexes `filetype-universes.md`, `package-catalogues.md`, `nix-knowledge-resource.md`
  (+ probes); V197–V224.

### Changed

- Inserting §21 renumbered §21–§28 of v0.10 to §22–§29.

## [0.10] — 2026-12-21

Tenth synthesis: v0.9 plus review round 9 (C56–C57) — development as a full domain.

### Added

- **§20 Domains, subdomains, and development** — the domain tree; `dev` subdomains and cells; the
  first-need rule with measured OS baselines; core/preferred/optional tiers; the language table
  with toolchains, package managers, licences and LSPs; PEP 668 and rustup notes; `dev.files.<type>`
  views and the fs boundary rule; `dev.db` whole-set default; `container` root domain; user vs
  agent editors; fifteen extension families with default/optional toolsets; coverage numbers.
- §9.5 / §9.12 updated: `dev` and `container` are registered domains.
- R148–R160, NFR53–NFR56, D94–D100, Q70–Q76, milestone M7.5.
- Annexes `dev-domain-toolchains.md`, `dev-filetype-tooling.md`, `domain-tool-catalog.md`;
  V177–V196.

### Changed

- Inserting §20 renumbered §20–§27 of v0.9 to §21–§28.

## [0.9] — 2026-12-21

Ninth synthesis: v0.8 plus review round 8 (C53–C55) — service attachment, update handoff, the
daemon segment, and a motion system.

### Added

- **§20 Service attachment, installation and updates** — what we attach to per platform; the
  `codex service` verb set mapped to launchd, systemd and OpenRC; install scopes; supervision;
  the update protocol (prepare → drain → hand off → verify → commit/rollback) with client-state
  continuity; artifacts; fallback without a manager.
- **§15.7.2 The daemon segment** — top-bar centre, priority-ordered, own work only, rates,
  collapse rules; `daemon` segment added to §15.7.
- **§15.19 Motion** — what may animate, tokens, differential rendering and a governor, WCAG
  flash limits, reduced motion, determinism.
- R132–R147, NFR47–NFR52, D87–D93, Q63–Q69, milestone M7.0.
- Annexes `daemon-service-managers.md`, `terminal-motion-status.md` (+ probes); V167–V176.

### Changed

- Inserting §20 renumbered §20–§26 of v0.8 to §21–§27.

## [0.8] — 2026-12-21

Eighth synthesis: v0.7 plus review round 7 (C51–C52) — toolchains and the grounding layer.

### Added

- **§19 Toolchains and the grounding layer** — layers (system, package, baseline, extensions), the
  id grammar `platform[-arch][-distro]-pkgset[-ext[...]]` (arch, musl, nested containers, the
  eight distro families), capabilities/providers, the six grounding acts, tool cards with
  per-field confidence, the learning layer (seed + on-demand), artifacts/gc/lock, and the bounded
  optional model.
- R119–R131, NFR43–NFR46, D78–D86, Q57–Q62, milestone M6.7.
- Annexes `toolchain-baselines.md`, `cli-grounding-sources.md` (+ `data/cli-grounding-man-probe.json`);
  V146–V166.

### Changed

- §18.5: `find -newermt` corrected (macOS has `-newerXY`; BusyBox lacks it).
- Inserting §19 renumbered §19–§25 of v0.7 to §20–§26.

## [0.7] — 2026-12-21

Seventh synthesis: v0.6 plus review round 6 (C49–C50) — licence openness and the natural-language
intent endpoint.

### Added

- **§18 Natural language: intent, plan, capabilities** — `?` intent syntax, the pipeline,
  the selector-grounding dictionary (recent / downloaded / photos / archive / by day / chunks),
  capability resolve/ensure/learn, the typed reversible plan (argv arrays, predicates, dry-run,
  undo, compensable, anchor+CAS), verification and report, ask/assume policy, the structured
  agent surface, the transaction record, limits.
- **§4.3 Licensing policy** — the licence is a column, never a filter; a licence register decides
  packaging; unknown stays visible and optional.
- §15.18.1 / §15.18.3: licence-based exclusions replaced with licences shown and mitigations.
- R105–R118, NFR38–NFR42, D68–D77, Q49–Q56, milestone M6.5.
- Annexes `nl-intent-planning.md`, `example-intents.md`; V128–V145.

### Changed

- Inserting §18 renumbered §18–§24 of v0.6 to §19–§25.

## [0.6] — 2026-12-21

Sixth synthesis: v0.5 plus review round 5 (C42–C48) — configuration planes, the multi-context
view, a 25-theme set, glyphs everywhere.

### Added

- **§17 Configuration planes** — 9 planes (system, user-login, user-shell, program, daemon, agent,
  shell, session, bin definitions), precedence and the five provenance states, `env.*@plane`
  cells, measured write mechanisms (launchctl domain, LaunchAgent plist, rc files), per-binary
  env discovery cards with four confidence tiers, the plane view (sidebar | grouped tree | edit
  modal), secrets rules.
- §15.13.2 rebuilt on measured glyph coverage with a third `blocks` tier; **§15.13.3 glyph
  grammar** for timestamps, echo, logs, jobs, processes, session steps, git, results, trees;
  emoji bans and width rules.
- §15.18.3 rewritten: 25 curated themes (18 dark / 7 light), rubric, licences, derived `muted`.
- R91–R104, NFR34–NFR37, D59–D67, Q41–Q48, milestone M5.9.
- Annexes `configuration-planes.md`, `themes-and-glyphs.md`; palettes and probes in
  `data/theme-palettes.json`, `theme-contrast.json`, `glyph-inventory-probe.json`; V110–V127.

### Changed

- §15.16.5 views: `planes` is the fifth view; §15.11/§15.7 job glyph `⚙` → `◆` (emoji-safe).

## [0.5] — 2026-12-20

Fifth synthesis: v0.4 plus review round 4 (C33–C41) — corrections to the visual language.

### Added

- **§15.16 Depth** — layers (bars › notify › modal › popup › dock › grid), the scrim recipe, the
  foreground-job scrim, surface gradients, views and the tab strip.
- **§15.17 The pointer** — `?1000h?1002h?1006h`, click on release, z-ordered hit list, raising,
  the interaction table.
- **§15.18 Fonts and themes** — the 15-family font set + Symbols Nerd Font Mono, the install path,
  the tier cascade and `:glyphs test`; the six-family theme default set, `theme = terminal` via
  OSC 4/10/11, WCAG clamp, `theme check`.
- §15.13 rewritten around three glyph tiers (nerd → unicode → ascii), rounded default, border
  family catalogue, fine ramps; §15.11 job floating pane + attribute strip + top-left rolling
  indicator; §15.7 `fg` segment.
- R76–R90, NFR30–NFR33, D51–D58, Q34–Q40; milestone M5.5b; D48 and Q30 marked superseded.
- `docs/1-specification/01-analysis/review-round-4.md`; annexes `docs/1-specification/02-research/depth-and-mouse.md`,
  `fonts-and-themes.md`; verification rows V79–V109.

### Changed

- §15.8 themes, §15.14 histograms (braille by default), §15.11 progress indicator (eighth blocks).

## [0.4] — 2026-12-20

Fourth synthesis: v0.3 plus the review-round-3 comments (C24–C32): a session journal, and the
look of the workspace — bars, glyphs, borders, metric widgets.

### Added

- **§16 Sessions: the journal** — a session is a journal of steps (user, agent, system); the record
  kinds; the file (8 KiB card at the head, JSONL records, footer index/digest); the card's fields;
  memory/flush/crash policy; redaction and capture levels; preamble-first query; what is not
  stored; permissions; links to audit/snapshots; format version and import.
- **§15.13 glyphs, borders, and the visual language**; **§15.14 metric widgets** with the `@hist`
  ring (§15.14.1); **§15.15 the submission echo**.
- §15.7 rewritten: bottom bar = place + system (cwd after the state glyph, tree counts, size, git
  | procs, queue, fs, pkg, kernel, session, clock), top bar = session + alerts; `bar`, `zone`,
  `priority` per segment.
- §15.9 rewritten: four find sections (executables, configs, paths & files, **sessions**) and
  namespace-prefix completion (`bi`→`bin.`, `pa`→`path.`, `confi`→`config.`, `ses`→`session.`).
- R57–R75, NFR23–NFR29, D40–D50, Q25–Q33; milestone **M5.7**.
- `docs/1-specification/01-analysis/review-round-3.md`; research annexes `docs/1-specification/02-research/session-journal.md`,
  `visual-language.md`, `metric-widgets.md` (+ `data/metric-widget-probes.json`);
  `docs/1-specification/03-inspiration/plan9-rio-desktop.jpg` + notes.
- Standing instruction: fan-out research by default for every round (`§1`, `CONTRIBUTING.md`).

### Changed

- §15.7 (bars) and §15.9 (find modal) rewritten for round 3.
- §16–§22 of v0.3 renumbered §17–§23 to make room for the sessions chapter.

## [0.3] — 2026-12-20

Third synthesis: v0.2 plus the review-round-2 comments (C16–C23) on the terminal workspace.

### Added

- **§15 The terminal workspace** — new chapter, 12 subsections: commitments (§15.1), geometry and
  focus (§15.2), the prefix-free key map and terminal realities (§15.3), four pane kinds (§15.4),
  **hosting external TUIs** in relay and handover modes with the capability policy and host
  registry (§15.5), **contextual micro-panes** with 12 built-in trigger rules (§15.6), **the two
  status bars** and the segment registry (§15.7), **themes** as semantic token files (§15.8), **the
  find modal** — one query, three sections, dot narrowing, inline typed value editing (§15.9),
  physics and idle (§15.10), progress/job sheets (§15.11), discoverability (§15.12).
- §9.7 rewritten around **roles** (data / display / host) — nothing is sidelined for lacking JSON.
- §16.10 hosted programs: unmanaged by design, audited, no secrets injected.
- R44–R56, NFR17–NFR22, D31–D39, Q19–Q24; milestone **M5.5** (workspace).
- `docs/1-specification/01-analysis/review-round-2.md`; `docs/1-specification/02-research/tui-paradigms.md` (TUI research annex).

### Changed

- **D29 revised** (three roles; display and host are first-class).
- §14.7 marked superseded by §15 (commitments kept: one parser, no reedline, span errors).
- Sections §15–§21 renumbered to §16–§22 to make room for the workspace chapter.

## [0.2] — 2026-12-20

Second synthesis: v0.1 plus the review-round-1 comments on §1–§6 (C1–C15).

### Added

- **§10 Language** — first-class scripting/evaluation language: AST, `let`/`fn`/`if`/`for`/`while`/
  `match`, closures, imports; user functions as nodes (`fn.user.*`); postfix application `v.name(args)`;
  typed switch schemas (`@switches`, `@help`) with the derivation chain recipe → carapace → `--help`
  → bounded learning; shell-compatibility levels L0–L3.
- **§9.8–§9.12** — resolution layers and the layer-pair table; components (`comp.<name>`) as a
  computed view of a facet + recipe + convention + package list, with `surface_kind`; session context
  `ctx.*`; first-class math, units and regex with named captures; domain registry (`dev`, `lib` as
  phase 2).
- **§16.4 Supported configurations** — declared default target set (any OS + Nix, fallback chain),
  support matrix, CI-run.
- **§16.5 Model tiers** — `full` and `lite` (≤ 300 MB) as separate index namespaces.
- D21–D28, plus D29 (provider defaults from the CLI survey) and D30 (carapace specs as a switch
  schema source); R31–R43; NFR13–NFR16; Q15–Q18.
- `docs/1-specification/01-analysis/review-round-1.md` and `docs/1-specification/02-research/modern-cli-landscape.md`
  (five survey passes; 59 shortlisted repositories checked against the GitHub API on 2026-12-20).

### Changed

- **§5** rewritten around placement by data flow: source operations in the daemon, value and display
  operations at the endpoint; §8.2 process model rewritten as one machine daemon (broker + tier-0
  index) with per-user session workers; §15.9 session isolation.
- NG1 (non-goal for now, but extensible), NG2 (declared default target set), NG3 (language is first
  class), NG6 (one daemon per machine).
- §9.7 provider table derived from the survey; §18 milestones M1.5 and M2.5; §19/§20/§21 renumbered
  from v0.1's §18/§19/§20 (old §10–§20 → §11–§21).

### Reversed

- **D2** (no embedded language, fixed verb set) — reversed by D23.

## [0.1] — 2026-12-20

Initial synthesis of the 8-turn design conversation: goals and non-goals, R1–R30, NFR1–NFR12,
D1–D20, Q1–Q14, verification log V1–V58, first specification (20 sections).
