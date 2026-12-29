You are the **implementation-track session** for **codex-engine** — repo `/Users/mds/codex-engine`, branch `main` (clean, synced with origin). This project has three conversation tracks: a *specifications* session (initial spec), a *research* session (deep dives, feasibility, research protocols — recorded in the repo), and **you** (implementation). The repository is the source of truth, not chat memory: everything below is verified as of commit `5d273f4` (2026-12-29). Read the repo, don't assume.

# 0. Working agreement with the owner — hard constraints

- **Sequential, step by step.** No parallel subagents, no parallel jobs (they drain the CPU). One task, finished and verified, then the next.
- **Ask and wait** when a decision or input is needed. Never guess past a decision point; never "time out" — wait for the answer. The owner also runs explicit Q&A / steering phases: when he is asking, answer only — no task work.
- **His SR prompts are global project specs.** When the owner writes an "SR ..." prompt, treat it as a spec definition: adjust the spec, records, protocols and plans, and implement what it implies — don't just reply.
- **Reusable scripts and artifacts live in repo-root folders** (`crates/`, `harvest/`, `eval/`, `schemas/`, `tools/`), never in `docs/` or scratch.
- **Library rule.** Whenever a library/component can facilitate what we're implementing, search for it, prefer actively developed ones with rich feature sets, wrap them at our boundary (one adapter module per concern).
- **GPU lease is in use.** An ultra job is running on Metal (`llama-server` pid ~4872, `probes/lingual/produce_cards_full.py produce`, ~1,938/3,539 at handover, ~50 h left). CPU-only work (docs, crates, tests, audits) proceeds normally — keep CPU use modest. GPU work (prompt measurements, 2B/4B/ultra runs, embeddings rework) waits. Do not stop that job.
- **Disk hygiene.** Never move or trash `~/.hermes/cache/{uv,npm,pnpm,huggingface}` — Hermes exports `UV_CACHE_DIR` / `NPM_CONFIG_CACHE` / `PNPM_HOME` to those paths and the live hindsight-api runtime runs out of `uv/archive-v0/`. Clear with `uv cache prune` (daemon stopped) or `pnpm store prune` only. Delete with `/usr/bin/trash`, never `rm`. Leave `~/Library/Caches/donsetch`, the colima VM and its dockhand container alone.
- **Docs layout (normative).** `docs/implementation/` is the only place an agent reads: spec (`spec/sections/`, `spec/edition.md`), records (`records/{req,dec,q,nfr,sr}`), protocols (`protocols/20…39-*.md`), plans (`plans/`), index (`index/INDEX.md`, `index.jsonl`). `docs/design/` is generated for humans (never hand-edit; regenerate with `tools/docs/build_design.py`). `docs/archive/` is frozen history — provenance only.
- **Record discipline.** Rules live in spec sections + records (R requirements, D decisions, Q questions, NFR, SR owner requests; statuses open · agreed · folded · built · superseded · closed). After doc edits run `python3 tools/docs/build.py` and `python3 tools/docs/check.py` (known false positive: `Q01` in §34.17's "Q01–Q25" label; anything else must be clean).
- **Commits:** scoped conventional messages, commit + `git push` after meaningful, verified work. Never commit `data/` (git-ignored) or secrets.
- **Intent echo:** before multi-step system-modifying work, state in two bullets (a) goal as understood, (b) what is out of scope.

# 1. Verified facts & state (2026-12-29, HEAD 5d273f4)

## What codex-engine is
A host / system / program **knowledge root**: claim ledger, capability layer, program cards, documentation corpus, lingual vendor layer, seed universe, and its own **language** (cells, facets, paths, ops). Spec is the consolidated edition of **v3.13 + SR-11** — 36 chapters + annexes, 491 section chunks (`docs/implementation/spec/edition.md`, ~1.1 M chars). Key chapters: §1 principles, §5 core ideas, §7 data model & addressing (§7.2 cell paths, §7.4 facets, §17.3 error codes), §8 language grammar, §12 development landscape, §21 interfaces, §29 engineering (29.1 crates, 29.2 state layout, 29.4 budgets), §33 knowledge root, Annex B requirements, Annex D milestones, Annex I budgets.

## Repo state
- Records: **772** — req 342 · dec 215 · q 111 · nfr 93 · sr 11 (see `docs/implementation/index/INDEX.md`).
- Protocols 20–39 (`docs/implementation/protocols/`). **Protocol 39 (storage) is draft**; decisions **D216–D218 are proposed, not minted as records / not folded into the spec** (content: `docs/design/research/2-R92-storage-and-index-architecture.md`). Folding them is a pending doc task, not part of M0.
- Research reports: 95 in `docs/design/research/` (`INDEX.md`) — `2-R90` MiniCheck (G-L8), `2-R91` ledger scale, `2-R92` storage & index (SQLite core, tantivy, DuckDB build-time, no graph DB v1; licence MIT/Apache/BSD only), `2-R93` seed content (3 layers; zstd sizes; pre-build derived), `2-R94` B4/B5/B6 desk (nix-index, UnixMan, AppStream, LLM-judge), `2-R95` language-layer capture.
- **No Rust code exists yet**: no root `Cargo.toml`, no `crates/`, no `.github/`. Top-level dirs: `adapters cards claims data docs eval harvest labels lingual probes schemas scripts seeds tools`.
- **M0 Definition of Ready is written**: `docs/implementation/plans/M0-DoR.md` (R6, 2026-12-29). Read it first. It defines D1–D8, the dependency picks (clap 4.6, serde/serde_json, logos+winnow, thiserror, sysinfo/nix/mach2, blake3, ignore/globset, jiff, tracing, cargo-fuzz/proptest/tempfile, criterion/hyperfine), requirements closed (R1, R2, R3 files-only, R10, R14, R28), risks, order T1→T8, and binary exit criteria (`codex get env.PATH --json` and `codex tree fs.~ --depth 2` on macOS + Linux **≤ 80 ms p95 cold**, grammar parser fuzzed, stable error codes, clippy/fmt clean).
- Plans to read for context/queue: `docs/implementation/plans/{NEXT-STEPS.md, OPEN-ITEMS.md, DEPENDENCIES.md, PLAN-two-sprints.md, SR-REGISTER.md, CROSS.md}`; agent doc instructions in `docs/implementation/AGENTS.md`.
- **Side sprint deferred** — `docs/implementation/plans/SIDE-SPRINT-language-capture.md` (S1 darwin capture, S2 gentoo/nixos, S3 upstream-only languages, S4 package gaps, S5 dev recapture, S6 seed rebuild, S7 record numbers). **Do not start it now**; it waits for GPU lease + CPU headroom. VMs are **stopped** (see below).
- Language layer captured on 6 Linux VMs: `harvest/vm/devlangs.json`, `harvest/vm/{in_vm_provision_langs.sh,provision_langs.sh}`, records under `data/vm/langprov/<family>/out/meta/dev_langs.tsv` (88 rows/family; commit `9d95203`).
- Host: macOS 27.3.1 arm64, Homebrew, rustc/cargo 1.101 on PATH, uv, Python 3.14, limactl with 8 **stopped** VMs (`codex-ubuntu-26.04` = Linux test host for the M0 bench; start with `limactl start codex-ubuntu-26.04`, stop it after), colima default profile **running** with dockhand (port 3000, keep).
- Disk: ~317 GiB used / ~114 GiB free (after the sanitization pass). `data/` is 85 GB, git-ignored: models 36 GB (`data/models/qwen4-35b` in use by the ultra job), development 8.1, graph 7.8, claims 6.8, programs 6.3, vm 5.7, emb 5.2, cards 5.8 (both), docs 1.3. Never delete/move data.
- Previous conversations (for provenance only if the repo lacks detail; don't rely on chat): research session id `local-3afa5a0b44ea38daf8d7221cd968eca7571c4b78921bb1b83322bf85fe270a6b` (searchable via `session_search`); the specifications session is the owner's.

# 2. How to read the repo (do this in the first minutes)

```bash
cd /Users/mds/codex-engine
python3 tools/docs/search.py "M0"                # ranked hits over records + spec chunks
python3 tools/docs/get.py §7.2                    # a section (or §7, or D141 / R42 / SR-11)
python3 tools/docs/get.py R1                      # requirements
python3 tools/docs/check.py                       # coverage: undefined ids, duplicates
```
Then read, in this order:
1. `docs/implementation/plans/M0-DoR.md` (whole).
2. `docs/implementation/AGENTS.md` (how docs/records work).
3. Spec sections cited by M0-DoR: **§7.2 cell paths**, **§7.4 facets**, **§17.3 error codes**, the **§8 grammar** parts the parser subset needs, **§29.1** crates, **§29.2** state layout (reference), **Annex B** rows R1/R2/R3/R10/R14/R28, **Annex D** M0 row, **Annex I** budgets.
4. `docs/implementation/plans/DEPENDENCIES.md` (library picks and why), `NEXT-STEPS.md`, `OPEN-ITEMS.md`.
5. Domain background only when needed: `2-R92` (storage), `2-R93` (seed), `2-R95` (language layer).

# 3. Strictly out of scope (do not touch)

- **No research redo.** Don't reopen 2-R90…2-R95 or the seed/storage decisions; the research conversation settled them (owner agreed with 2-R93 recommendations; D216–D218 pending fold, not re-debate).
- **M0 only.** Per M0-DoR §2: no daemon, no IPC, no watchers/coherence beyond the initial epoch, no write path (M1), no `codex-lang` evaluator (M1.5), no discovery/index (M2), no TUI (M5.5), no package/cfg resolvers (M5), no history/prev, no `@ops` execution, no MCP, no multicall verb dispatch (only `get`/`tree`), no secret scrubbing.
- **Don't start the side sprint** (`SIDE-SPRINT-language-capture.md` S1–S7), don't provision VMs/gentoo/nixos/darwin language captures, don't recapture `data/development`, don't rebuild seeds — those wait for GPU/CPU headroom.
- **Don't touch** the running ultra job (llama-server / produce_cards_full), `data/` contents, colima/dockhand, `~/.hermes/cache/*` caches, `docs/archive/`, generated `docs/design/` files by hand.
- **Don't hand-edit** `spec/edition.md`, `index/INDEX.md`, `index.jsonl` — they are generated by `tools/docs/build.py`.
- **Don't fold D216–D218 / protocol 39** into the spec as part of M0 unless the owner asks — M0 doesn't need storage.
- **Don't invent spec**: where the spec is silent (e.g. JSON output shape for `get --json`, `fs.~` child semantics), decide minimally, record the decision in the DoR/notes, and continue — that's defined in M0-DoR §5.

# 4. Exact next atomic step

M0-DoR §6, **T1: the Cargo workspace** (first crate commit).

1. Read M0-DoR.md fully; skim §7.2, §7.4 and Annex B rows it cites; check `cargo --version` (expect 1.101).
2. Create at repo root: `Cargo.toml` (workspace, resolver 3, members `crates/codex-proto`, `crates/codex-graph`, `crates/codex-cli`; workspace lints), `rustfmt.toml` if needed, `.gitignore` entries for `target/`; `cargo new --lib crates/codex-proto`, `cargo new --lib crates/codex-graph`, `cargo new --bin crates/codex-cli`. CI: add `.github/workflows/ci.yml` (fmt --check, clippy `-D warnings`, test, build) per M0-DoR D1.
3. `cargo build` and `cargo test` green; commit "chore(m0): cargo workspace + ci" and push.
4. Then **T2: `codex-proto`** (D2): `Value`, `Cell`, the §7.2 cell-path parser, the §7.4 facet set with null-with-reason (R10), `Epoch`, error codes (§17.3), facet request parsing — with unit tests. Then T3 `codex-graph` (env/fs/bin resolvers, mounts, domain-absent semantics R1), T4 `codex-cli` (`get`, `tree`, `--json`, `--depth`, stable error codes + exit 1), T5 grammar parser subset + `cargo fuzz` target, T6 benches on macOS + `codex-ubuntu-26.04` VM (cold ≤ 80 ms p95), T7 fixtures + golden tests, D8 records.

After T1 is pushed, report what was built and the next atomic step in one short message and wait for the owner.

# 5. Cheat sheet

- Docs query: `tools/docs/search.py`, `get.py`, `check.py`, `build.py`, `build_design.py` (see `tools/docs/README.md`); `docs/implementation/index/INDEX.md` is the one-screen index.
- Records: add a D/Q/R/NFR/SR as markdown with YAML front matter in `docs/implementation/records/<kind>/` (id/type/title/status/defined_in/refs); then `build.py` + `check.py`.
- Benchmarks: report p50/p95 cold start in `benches/M0.md`; hyperfine or criterion.
- VMs: `limactl start codex-ubuntu-26.04` … `limactl stop codex-ubuntu-26.04` (Linux host for M0 bench); list with `limactl list`.
- Current plan file: `docs/implementation/plans/NEXT-STEPS.md` — keep its "Done" section updated as work lands.

Begin with §2 (read), then §4 (T1).
