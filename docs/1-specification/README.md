# 1 — specification (`1-specification/`)

Everything that produces and supports the specification lives here: the verbatim source of the
design conversation, its turn-by-turn analysis and requirements register, the background research
the chapters cite, the inspiration material, the review rounds, and the specification editions
themselves (at this folder's root, newest last in the table below).

**The specification** is `codex-engine-spec-v3.13.md` (Edition 3.13). Earlier editions are kept for
diffing. Subtasks sit in numbered folders in the order they feed the spec:

| Folder | Holds | Feeds |
|---|---|---|
| `00-source/` | the original export and its turn-split transcript (verbatim) | everything — provenance |
| `01-analysis/` | turn-by-turn analysis, `requirements-register.md`, review rounds 1–14 | the chapter IDs (`R`, `NFR`, `D`, `Q`, `C`) |
| `02-research/` | **background research of the specification** — one file per research pass, the claim log `verification-log.md` (`V` rows), raw probes under `data/` | the chapters' citations and Annexes |
| `03-inspiration/` | the Plan 9 / rio visual hint and notes | §15 aesthetic |
| `04-review/` | per-round review material, lens audits, `neon-reviewer/` tooling, `out/` results | the next edition |
| *(root)* | `codex-engine-spec-v0.1.md` … `codex-engine-spec-v3.7.1.md` | the specification itself |

This is the **specification's** research. The implementation-research pass (the `R-IMPL-1…14`
questions the roadmap asks) is a separate, self-contained set at `docs/2-research/`.

## The reviewable set, in reading order

| Path | What it is | Start here if… |
|---|---|---|
| `1-specification/00-source/codex-ai-specification.rtf` | The original export, byte-for-byte | you want provenance |
| `1-specification/00-source/codex-ai-specification.transcript.md` | The same text split into 8 numbered turns, verbatim | you want to check what was actually said |
| `1-specification/01-analysis/requirements-register.md` | Goals, non-goals, R / NFR requirements, decisions D, open questions Q — with source turn, status, priority (living document; now through R185, NFR64, D117, Q92) | you want to review requirements by ID |
| `1-specification/01-analysis/review-round-1.md` | The round-1 comments C1–C15, where each landed, and the positions that can be overturned | you made the comments and want to check they were heard |
| `1-specification/01-analysis/review-round-10.md` | The round-10 comments C58–C60 (file-type universe, package catalogues, Nix as resource) | same, for the knowledge round |
| `1-specification/01-analysis/review-round-11.md` | The round-11 comments C61–C64 (execution contract, top-down grounding, `net`) | same, for the contract round |
| `1-specification/01-analysis/review-round-12.md` | The round-12 answers C65–C81 to D1–D20 (intermediate response, `sys`, defaults, seeding, Nix substrate) | same, for the decisions round |
| `1-specification/01-analysis/review-round-2.md` | The round-2 comments C16–C23 (the terminal workspace) | same, for the workspace round |
| `1-specification/01-analysis/review-round-3.md` | The round-3 comments C24–C32 (sessions, bars, glyphs, borders, metric widgets) | same, for memory and the look |
| `1-specification/01-analysis/review-round-4.md` | The round-4 comments C33–C41 (depth, pointer, glyph tiers, fonts, themes) | same, for the visual corrections |
| `1-specification/01-analysis/review-round-5.md` | The round-5 comments C42–C48 (configuration planes, 25 themes, glyph grammar) | same, for the planes round |
| `1-specification/01-analysis/review-round-6.md` | The round-6 comments C49–C50 (licence policy; natural-language intent) | same, for the intent round |
| `1-specification/01-analysis/review-round-7.md` | The round-7 comments C51–C52 (toolchains; the grounding layer) | same, for the grounding round |
| `1-specification/01-analysis/review-round-8.md` | The round-8 comments C53–C55 (service attachment, updates, daemon segment, motion) | same, for the service round |
| `1-specification/01-analysis/review-round-9.md` | The round-9 comments C56–C57 (dev domain, toolsets, container, filetype views) | same, for the dev round |
| `1-specification/01-analysis/turn-by-turn-analysis.md` | Per turn: what the user asked, what was replied, what became **binding**, what stayed **open** | you want the reasoning trail |
| `1-specification/02-research/cli-grounding-sources.md` | The round-7 research: man parsing, `--help`/completions/carapace/tldr, tool-card schema, small-model probes | you want the grounding for §19.4–19.5 |
| `1-specification/02-research/configuration-planes.md` | The round-5 research: env planes measured on macOS/Linux, prior art, secrets, edit safety | you want the grounding for §17 |
| `1-specification/02-research/daemon-service-managers.md` | The round-8 research: launchd/systemd/OpenRC/runit/s6 lifecycle, socket activation and fd handoff, binary replacement, client-state continuity, packaging, capability matrix, upgrade protocol | you want the grounding for service install/upgrade |
| `1-specification/02-research/depth-and-mouse.md` | The round-4 research: terminal dim/palette queries, how apps dim a background, gradient arithmetic, tab indicators, mouse protocols and a depth model + mouse table for §15 | you want the grounding for depth, gradients, tabs and the mouse |
| `1-specification/02-research/dev-domain-toolchains.md` | The round-9 research: language toolchains, LSP licences, OS dev baselines with measured sizes | you want the grounding for §20.3–20.4 |
| `1-specification/02-research/dev-filetype-tooling.md` | The round-9 research: filetype × parse/lint/fmt/LSP, default/optional sets, fs-vs-dev.files rules | you want the grounding for §20.5 |
| `1-specification/02-research/domain-tool-catalog.md` | The round-9 research: seven domains × default tools, licences, coverage estimate, survey shares | you want the grounding for §20.9 |
| `1-specification/02-research/example-intents.md` | The round-6 research: photos, download provenance, dedupe tools, csv→json — measured | you want the example intents grounded for §18.3–18.6 |
| `1-specification/02-research/execution-contract-prior-art.md` | The round-11 research: workflow schemas, envelopes, result formats, locks and queues | you want the grounding for §22 |
| `1-specification/02-research/filetype-universes.md` | The round-10 research: IANA, shared-mime-info, UTIs, libmagic, mime-db, linguist — counts, licences, collisions | you want the grounding for §21.2–21.3 |
| `1-specification/02-research/fonts-and-themes.md` | The round-4 research: Nerd Fonts, font shortlist with licences/sizes, theme adoption, OSC palette queries | you want the grounding for §15.18 |
| `1-specification/02-research/macos-prefs-and-sys-attributes.md` | The round-12 research: `defaults` domains and cfprefsd, `system_profiler` timings, thermals, Linux equivalents | you want the grounding for §9.13 |
| `1-specification/02-research/metric-widgets.md` | The round-3 research: metric sources, measured costs (macOS/Linux), crates, ring buffers; raw probes in `data/metric-widget-probes.json` | you want the grounding for §15.14 |
| `1-specification/02-research/model-pipeline.md` | The round-12 research: embedders, rerankers, small models, fine-tuning, measured latencies, three stack tiers | you want the grounding for §13.6 |
| `1-specification/02-research/modern-cli-landscape.md` | The "modern CLI class" survey (C15): catalog by cluster, class rubric, provider defaults | you want to see what the research says belongs in the tool |
| `1-specification/02-research/network-and-macos-nix.md` | The round-11 research: `net.*` cells, permissions, the macOS Nix stack and option documents | you want the grounding for §23.7 and §21.8 |
| `1-specification/02-research/nix-knowledge-resource.md` | The round-10 research: derivation structure, nixpkgs sweep cost, options as config knowledge, install/uninstall | you want the grounding for §21.8 |
| `1-specification/02-research/nix-universal-substrate.md` | The round-12 research: nixpkgs vs distro catalogues, coverage, cost, prior art, Repology, the recommendation (D124) | you want the grounding for §21.8 |
| `1-specification/02-research/nl-intent-planning.md` | The round-6 research: NL→ops prior art, DAG plans, dry-run/rollback, provisioning, token cost | you want the grounding for §18 |
| `1-specification/02-research/package-catalogues.md` | The round-10 research: manager endpoints, sizes, fields, popularity signals, ranking formula | you want the grounding for §21.5–21.6 |
| `1-specification/02-research/session-journal.md` | The round-3 research: how harnesses store transcripts, file-format engineering, crash safety | you want the grounding for §16 |
| `1-specification/02-research/slot-filling-prior-art.md` | The round-11 research: completion engines, ghost text, clarification policy, slot grammar, safety | you want the grounding for §23.2–23.6 |
| `1-specification/02-research/terminal-motion-status.md` | The round-8 research: perceived-performance thresholds, terminal motion mechanics, effect vocabulary, daemon segment spec | you want the grounding for §15.7.2 and §15.19 |
| `1-specification/02-research/themes-and-glyphs.md` | the round-5 research: the ranked 25-theme default set with licences and measured WCAG contrast; the Unicode glyph inventory with EAW classes and measured font coverage; raw data in `data/theme-*.json`, `data/glyph-inventory-probe.json`, `data/ucd-*.txt` | you want the grounding for §15.13.3 and §15.18.3 |
| `1-specification/02-research/toolchain-baselines.md` | The round-7 research: BSD/GNU/BusyBox divergence (14 probes), musl vs glibc, distro families and share, naming precedents, PATH, dry-run, nix latency; id grammar + capability matrix | you want the grounding for §19 |
| `1-specification/02-research/tui-paradigms.md` | The TUI research (C23): hosting embeds, bars, keys, find modal, micro-panes, themes | you want the grounding for §15 |
| `1-specification/02-research/verification-log.md` | External claims checked against primary sources, verdict per claim | you want to know which numbers are true |
| `1-specification/02-research/visual-language.md` | The round-3 research: Plan 9/rio, border systems, glyph vocabulary, prompt echo, focus without hue | you want the grounding for §15.13 and §15.15 |
| `1-specification/03-inspiration/plan9-rio-desktop.jpg` | A Plan 9 (rio) desktop screenshot, kept as a visual hint, with notes | you want to see what C31 referred to |
| `1-specification/codex-engine-spec-v0.1.md` | The first synthesis, kept for diffing | you want to see what changed |
| `1-specification/codex-engine-spec-v0.2.md` | Second iteration: round 1 (new §10 language; §9.8–§9.12) | you want the previous iteration |
| `1-specification/codex-engine-spec-v0.3.md` | Third iteration: round 2 (new §15 terminal workspace) | you want the previous iteration |
| `1-specification/codex-engine-spec-v0.4.md` | Fourth iteration: round 3 (new §16 sessions; §15.13–15.15) | you want the previous iteration |
| `1-specification/codex-engine-spec-v0.5.md` | Fifth iteration: round 4 (§15.16–15.18 depth, pointer, fonts, themes) | you want the previous iteration |
| `1-specification/codex-engine-spec-v0.6.md` | Sixth iteration: round 5 (§17 configuration planes; §15.13.3 glyph grammar; 25 themes) | you want the previous iteration |
| `1-specification/codex-engine-spec-v0.7.md` | Seventh iteration: round 6 (§4.3 licence policy; §18 natural-language intent) | you want the previous iteration |
| `1-specification/codex-engine-spec-v0.8.md` | Eighth iteration: round 7 (§19 toolchains and the grounding layer) | you want the previous iteration |
| `1-specification/codex-engine-spec-v0.9.md` | Ninth iteration: round 8 (service attachment, daemon segment, motion) | you want the previous iteration |
| `1-specification/codex-engine-spec-v0.10.md` | Tenth iteration: round 9 (§20 domains and development) | you want the previous iteration |
| `1-specification/codex-engine-spec-v0.11.md` | Eleventh iteration: round 10 (§21 file-type universe and package catalogues) | you want the previous iteration |
| `1-specification/codex-engine-spec-v0.12.md` | Twelfth iteration: round 11 (§22 execution contract; §23 top-down grounding; §23.7 `net`) | you want the last numbered iteration |
| `1-specification/codex-engine-spec-v1.0.md` | Edition 1: v0.12 content reorganised — Part 0, seven parts, chapter briefs | you want the first edition |
| `1-specification/codex-engine-spec-v1.1.md` | Edition 1.1: v1.0 + round 12 answers (D1–D20) | you want the answers before the research |
| `1-specification/codex-engine-spec-v1.2.md` | Edition 1.2: v1.1 + round-12 research folded | you want the last pre-restructure iteration |
| `1-specification/codex-engine-spec-v2.0.md` | Edition 2: four parts + Annexes A–K; new §7.14, §5, §20, §23, §26–§29 | you want the first edition-2 cut |
| `1-specification/codex-engine-spec-v2.1.md` | the previous iteration (Edition 2.1, round-13 research) | you want to diff against the prior review |
| `1-specification/codex-engine-spec-v2.5.md` | the previous iteration (Edition 2.5, round-14 review absorbed) | you want to diff against the prior review |
| `1-specification/codex-engine-spec-v2.6.md` | the previous iteration (Edition 2.6, round-15 model runtime, learning and soft memory tiers) | you want to diff against the prior edition |
| `1-specification/codex-engine-spec-v3.0.md` | the previous iteration (Edition 3.0, implementation research folded) | you want to diff against the prior edition |
| `1-specification/codex-engine-spec-v3.1.md` | the previous iteration (Edition 3.1, round 17 program surface: §32, Annex P) | you want to diff against an older review |
| `1-specification/codex-engine-spec-v3.13.md` | **The specification, Edition 3.13, for review** — Edition 3.12 + §36.8 profile revisioning: content-based pending, commit at session close / considerable change / explicit, annotated message, no start-up or routine commits, `private/` gitignored | you want the current design |
| `1-specification/codex-engine-spec-v3.12.md` | the previous iteration (Edition 3.12, SR-10 user layer) — Edition 3.11 + SR-10: §36 the user layer — profiles, lineage, export/import through the write gate, secrets as references, triggers disabled, one active profile, `user` root domain (fs-tree/document/map) | you want the current design |
| `1-specification/codex-engine-spec-v3.11.md` | the previous iteration (Edition 3.11, SR-09 navigation) — Edition 3.10 + SR-09 navigation: `ctx.loc` cursor + graph/fs notations, active domain + contextual verbs, view-pane tree with shape hints (depth 2), glyphs ▦/▸, REPL multi-line prompt block, `loc` bottom-bar segment | you want the current design |
| `1-specification/codex-engine-spec-v3.10.md` | the previous iteration (Edition 3.10, prompt synthesis §35) — Edition 3.9 + SR-08 / 2-R88: §35 prompt synthesis (six modes, ten ordered budgeted blocks, plans hashed & journaled, per-mode gates, user-visible); §32.8 ladder + optional ultra + reasoning high/xhigh | you want the current design |
| `1-specification/codex-engine-spec-v3.9.md` | the previous iteration (Edition 3.9, SR-01…SR-07 folded) — Edition 3.8 + SR-01…SR-07 (language requests folded): boolean chains, flow/redirects, glyph layer, fenced multiline string, live validation colouring + transcript gutters, capitalised env literals + universal plane, list vocabulary | you want the current design |
| `1-specification/codex-engine-spec-v3.8.md` | the previous iteration (Edition 3.8, learned compositions §31.13) — Edition 3.7.1 + CN-01 / 2-R87 (learned compositions, protocol 36): §31.13 compositions — context-keyed, evidence-backed bindings (lexicon, pref, default, hint, filter, deny/confirm guard, workflow), captured context signature, no learned allow, consultation k ≤ 3; §22.2 fields | you want the current design |
| `1-specification/codex-engine-spec-v3.7.1.md` | the previous iteration (Edition 3.7.1, 2-R78–2-R80 capability censuses) — Edition 3.7 + 2-R78–2-R80 (Annex V: the development and engine capability censuses and the five-domain summary in §34.14–§34.16, the runtime capability query `probes/runtime/capability.py` with its 76-case eval and paraphrase lexicon in §34.17; errata list at §V.3) | you are reviewing the design |
| `1-specification/codex-engine-spec-v3.7.md` | the previous iteration (Edition 3.7, rounds 23–24: §33 the knowledge root with the claim ledger and 17 T7 adapters, §34 capability accounting with levels L0–L3 and the 51-class system landscape, §32.12 the lingual vendor, the VM snapshot pipeline, sub-command cards) | you want to diff against the prior edition |
| `1-specification/codex-engine-spec-v3.6.md` | the previous iteration (Edition 3.6, rounds 18–22: engine pin and knob profile, ladder closed, extraction pipeline 23, graph 24, both adapters closed no-go) | you want to diff against the prior edition |

## How to review

The spec is written so that comments attach to IDs. The most useful feedback:

- against a requirement (`R6`, `NFR13`) — "this is wrong / missing / should be narrower";
- against a decision (`D21`, `D23`) — "reject, I want X instead", the `Reversal` column says when it
  would change anyway;
- against an open question (`Q1`–`Q92`) — close it with a default now so the next iteration can
  cite a decision rather than a question;
- against a gap — the spec-originated sections (§23.3 of v0.4 lists them) are the parts the
  conversation never touched; they are the likeliest to be wrong about your intent.

Every review round is answered with a fan-out research pass and independent verification — not
on request. It is the default, and it is why each round has an annex.

## v3.4 — round 20 (the language)

`codex-engine-spec-v3.4.md` — Edition 3.4: §8.9–§8.14 and Annex S (methods and dispatch, namespace elevation, Query IR, env overlays, mounted functions, units/broadcast), R264–R285, D172–D181, Q95–Q97; see `01-analysis/review-round-20-plan.md` and `review-round-20.md`.

## v3.5 — round-20 research

`codex-engine-spec-v3.5.md` — Edition 3.5: §8.9–§8.13 amended from the dispatch/selector research, R286–R295, D182–D186, Q98–Q99.

## v3.6 — rounds 18–22 (the program-surface fold)

`codex-engine-spec-v3.6.md` — Edition 3.6: §30.5 the pinned engine pair (`llama-cpp-2 =0.1.161` + `llguidance 1.11.0`), §30.7 the measured runtime profile and the mandatory prefix/KV state reuse, §32.7–§32.9 the extraction pipeline (`docs/3-implementation/23`) and the program graph (`24`), §32.8 the eight host families with Alpine as a container extension (D187) and the ladder closed at 2B standard / 4B thorough with no light tier, and **Annex T** — R296–R312, D189–D196, NFR82–NFR85, Q100–Q102. Evidence: `docs/2-research/2-R25`…`2-R38`.

## v3.7 — rounds 23–24 (the knowledge root and capability fold)

`codex-engine-spec-v3.7.md` — Edition 3.7: §33 the knowledge root (subject × claim × source, six subject classes, tiers T1–T9, the predicate × tier authority matrix, the licence ledger, 17 T7 adapters with 797,940 claims, the documentation corpus, the ledger at 2,612,947 claims), §34 capability accounting and the system landscape (the capability record, levels L0–L3, the operation matrix, the program census at 60.0 %, the 51-class surface with 452 enumerators, the VM snapshot pipeline, sub-command cards, routines and artifacts), §32.12 the lingual vendor (gate v1.2, `ctxplan-v1`, the holdout suite, the produce numbers), §7.15 the stores, §25.9 unit text and the retrieval hooks; **Annex U** — D197–D215, R313–R342, NFR86–NFR93, Q103–Q110.


## v3.7.1 — 2-R78–2-R80 (capability census five domains + runtime capability query)

`codex-engine-spec-v3.7.1.md` — Edition 3.7.1 (patch, built from v3.7 untouched): §34.14 the development landscape's toolchain census (39 classes, 151 pairs, 806 member cells over 124 tools / 227 program names, lexical 543/1,080 = 50.3 %, residue 537 / 89 pairs, levels L1 599 / L2 207 / L0 48 / L3 0, 1,848 claims), §34.15 the engine landscape (10 verbs: 5 implemented / 4 partial / 1 planned, 79 fields, profile levels `spec-tier-design`, 120 claims), §34.16 the five-domain census summary (166 capabilities or verbs, 6,169 cells, 13,249 capability claims on 219 subjects), §34.17 the deterministic runtime capability query (`resolve` / `intent` / `how` / `levels` / `list` at `probes/runtime/capability.py`: 194 records, 7,473 members, 26 aliases; 76 cases, hit@1 91.7 %, hit@3 95.8 %, abstain 4.2 %, held-out paraphrases 76.0 %, `how` 90/91, e2e 98.1 %; the lexicon builder over 152,056 T7 `intent_example` claims → 2,121 phrasings / 153 capabilities; residue 6); **Annex V** — no new ids, the errata list (§V.3) and the amendments. A patch edition: nothing removed, no chapter renumbered.
