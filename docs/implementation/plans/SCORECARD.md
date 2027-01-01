# SCORECARD — measuring done

The standing guide to **whether we are achieving the idea**: the vision, the measures that show
it, the rings and milestones that carry it, the gap (the carried ledger), and what "done" means.
It is a living document: the numbers block is refreshed with `python3 tools/docs/scorecard.py`
after every sign-off; the prose is updated when a ring closes or a measure changes.

Sources of truth it points at, never duplicates: the spec (`spec/edition.md`, §1–§5 the idea,
§6.1 the rings, Annex D the milestones), `plans/NEXT-STEPS.md` (the running log),
`plans/dispatch/INDEX.md` (every order and its status), `plans/*-RESULTS.md` (sign-offs and the
carried ledger), `tests/*-EXIT.md` (the acceptance evidence).

## 1. The idea

*One typed, addressable graph of a machine's live configuration, served from one state to two
clients — a terminal workspace and MCP agents — where a change is a validated, reversible write
through a gate, not a grep and a guess.*

The principles it is measured against (spec §1–§5): cells are typed and addressable
(`env.PATH`, `config."~/.config/fish/config.fish".PATH`, `bin.eza`, `fn.user.*`); every fact
carries provenance and facets; the only writer is the gate (plan → validate → atomic commit →
snapshot → history → rollback); discovery is ranked recall when the name is unknown; the system is
local-first, one daemon per machine, no coordinator; deterministic where it can be.

## 2. The measures — seven questions

| # | question | milestones | measure | today |
|---|---|---|---|---|
| 1 | Is the graph addressable, and cold within budget? | M0 | `codex graph get env.PATH --json`; cold start ≤ 80 ms (Annex I) | **met** — 58.7 ms median on macOS arm64, CI leg on Linux |
| 2 | Is a change safe and reversible? | M1 | INV1–INV6, INV10; gate, snapshots, history, rollback | **met** |
| 3 | Is it discoverable when the name is unknown? | M2, M3 | lexical + fuzzy gates (M2); hybrid vs BM25 margin, p50 ≤ 90 ms, idle RSS ≤ 60 MB (M3) | M2 **met**; M3 **partial** — sidecar ✓ (T143), hybrid recall + router ✓ (T144), the three measured gates gated (T145) |
| 4 | Can an agent drive it? | M4 | MCP stdio bridge, grants, audit, confirm tokens | **met** |
| 5 | Does it cover the machine? | M5, M5.5–M5.9, M6, M6.5, M6.7, M7.0, M7.5, M8.0, M8.5 | shells, packages, toolchains, dev, containers, contracts | **met with carried items** (see §6) |
| 6 | Does it run as a workspace? | M5.5, M5.5b, M5.7, M5.9 | TUI: panes, bars, journal, planes, glyphs, 25 themes | **built, live wiring queued** (ORD-177/178) |
| 7 | Does it work across a network? | M9.0 A–D | `node` domain, iroh/libp2p transports, shares, dispatch, federation | **met with carried items** |

## 3. The rings (spec §6.1, Annex D)

| ring | what | milestones | state |
|---|---|---|---|
| **v1.0 — Ring 1, headless kernel** | graph, write gate, `codex-lang`, contracts/scheduler, journal, CLI/REPL, MCP | M0, M1, M1.5, M2, M2.5, M4, M8.5 | **complete** |
| **v1.1 — Ring 2, grounding & intent** | toolcards, dev/container/net resolvers, seeds/Nix, hybrid recall, NL→Contract | M5, M6.5, M6.7, M7.5, M8.0, **M3** | **complete except M3** |
| **v1.2 — Ring 3, replaceable workspace** | TUI pane tree, PTY relay, micro-panes, bars, themes/fonts/motion | M5.5, M5.5b, M5.7, M5.9 | **delivered; live wiring queued** |
| **v1.3 — Ring 4, the codex network** | `node` domain, `codex-net` (DRISL), shares, model serving | M9.0 | **delivered A–D** |

## 4. The milestone ledger (Annex D, 21 milestones)

**Closed and signed off (19):** M0, M1, M1.5, M2, M2.5, M4, M5, M5.5, M5.5b, M5.7, M5.9, M6,
M6.5, M6.7, M7.0, M7.5, M8.0, M8.5, M9.0 (A–D).

**Open (2):**

- **M3 — semantic tier:** T142 `codex-models` ✓ · T143 sidecar ✓ (ORD-173) · T144 hybrid recall +
  router ✓ (ORD-174) · T145 evaluation + the three measured gates (gated on extraction done and
  the GPU lease free) · T146 exit doc.
- **M3.5 — the model domain:** tasks A–H in `M3.5-DoR.md`; not ordered until M3 is in.

The per-order status lives in `dispatch/INDEX.md`; the per-milestone acceptance evidence in
`tests/*-EXIT.md`; the running narrative in `NEXT-STEPS.md`.

## 5. Measured numbers

<!-- scorecard:begin -->
*Refreshed by `python3 tools/docs/scorecard.py` on 2027-01-01 — HEAD `19ae2db fix(T202): remove --inspect/-i from the REPL root per the owner's settled direction (no Python -i; i/--interactive is the workspace front); docs, golden help, sign-off; 1401 tests` (2027-01-01, tree dirty).*

| measure | value |
|---|---|
| specification | v3.14 — consolidated from v3.14, SR-11–SR-16 and the Q triage D317–D325 — the §7.2, §17.3, §24.1 and §24.5 repairs |
| chapters · section chunks | 37 · 507 |
| records | 922 (dec 342, nfr 93, q 118, req 353, sr 16) |
| open records | ? decisions · ? questions (tracked, mostly forward-looking) |
| crates | 33 (codex-9p, codex-cli, codex-client, codex-contract, codex-cron, codex-daemon, codex-dev, codex-elevated, codex-formats, codex-fuzz, codex-graph, codex-ground, codex-index, codex-intent, codex-jobs, codex-journal, codex-lang, codex-mcp, codex-models, codex-mount-fuse, codex-mount-fuser, codex-mountd, codex-net, codex-netnode, codex-pkg, codex-proto, codex-redact, codex-secrets, codex-slots, codex-toolchain, codex-vfs, codex-workspace, codex-write) |
| Rust lines (crates/) | 216,480 |
| test functions | 1406 `#[test]`/`#[tokio::test]` attributes, 5 ignored (last verified full run: see the newest RESULTS sign-off) |
| orders | 112 delivered (RESULT present) · 3 open (179, 199, 201) |
| carried items | 86 bullets across 22 results docs (the deferred ledger) |
<!-- scorecard:end -->

## 6. The carried ledger — the gap between "milestone closed" and "spec implemented"

Every carried bullet in `plans/*-RESULTS.md` is a deferral, not a decision. The rule: each one
ends as **(a) an order**, **(b) a recorded non-goal/decision**, or **(c) a spec amendment**.
At 2026-12-31: **51 bullets across 14 results docs**.

The families, with where they are being closed:

| family | disposition |
|---|---|
| zsh/bash/env adapters through the gate registry, on-demand runners executed, `@chain/@doc/@values`, `unset`, `@providers`, dash | **done** — ORD-175 `46a05f5` |
| cross-process leases (the daemon arbiter) | **done** — ORD-176 `f3b2de1` |
| TUI live wiring: graph-backed sessions, journal recording, session store, sampling loop (ORD-177 **done** `2595026`); lazygit, pointer, gradients, nerd-font tier, location cursor, real-terminal NFR (ORD-178 **done** `26fee1d`) | **done** |
| semantic tier: hybrid recall (ORD-174 **done** `06c0781`), evaluation + exit | **ORD-179 (T145) / T146** — gated on the extraction |
| man `.TP`/`.IP` macros, per-manager ensure argv (apt/dnf/pacman), completions probed | **done** — convergence B (T171, D305) |
| Linux Secret Service keyring, SOPS export interop, `daemon upgrade --system`, `codex-elevated` install, lease renewal heartbeat, audit fsync RTT | **done** — ORD-187 `7cc8207` (RTT unchanged; audit append O(records)→O(1)) |
| `intent.*` builtins in `codex-lang`, ghost/popup in the TUI, `net.addr.public`, `intent.<id>` facets | **done** — ORD-180 `783f0d4` |
| `dev.files` root, `dev.lsp.installed`, `os_dev_baseline`, `pkg.search.<term>`, `@resolved` providers, env-card probing, `bin.<cmd>.env` cells | **done** — ORD-181 `8c02dbf` |
| release packaging: version + CHANGELOG, Homebrew formula, Linux bundle + systemd unit, install.sh, release dry-run | **ORD-185** — running |
| M3.5 part 2a: the eval harnesses (`eval/coding/` D270 gate, `eval/models/` characterisation pipeline, `models bench`) | **done** — ORD-186 `c5f4a4d` |
| hardening: fuzz the network parsers (DRISL, tickets, share manifest, dispatch), the DRISL float decision, the pty flake | **done** — ORD-188 `9bbe4da` |
| M3.5 part 2b (measured): coding-gate run, characterisation bench, tuner `--measure`, real `MODEL_INFER` | gated on the models/GPU after T145 (the CPU half — runner, pipeline, 16 tasks — **done** ORD-189 `0c6bab0`) |
| CLI help accent amber → lavender | **done** (2026-12-31, brand pass) |

## 6b. The question ledger (Q records)

**As of 2026-12-31 all 118 Q records are closed** — the last 106 under the owner's delegation
(researcher triage, records D317–D325, `Q-TRIAGE.md`); 12 were closed earlier by a decision record (Q2/Q11/Q30 → D23/D55, Q103–Q110 → the owner's research answers 2-R82/2-R83,
Q125/Q126 → D269/D270). **None of them gates an order** — the implementation proceeds on the
spec's stated default for each, and the Q stays as a tracking record until the owner answers.

How an answer lands: the owner's word becomes a **decision record D** (`status: agreed`), the Q is
closed pointing at it (`decides: "closed — D270 (owner answer)"`), and the spec section is folded
in the same change. Where no answer has come, the shipped default stands and can be flipped later
without rework.

**The 97 `open` D records (D9–D117, the design round) were dispositioned on 2026-12-31** — the
design record the spec v3.14 consolidation was built from: flipped to `status: agreed`
(`status_cell: "agreed (design round)"`), no content changed. Where a later decision changed a
detail the later record governs (D21's `codexd` name → T176's `dev.codex.engine.daemon`). The
ledger now reads 328 agreed, 0 open, 2 superseded, 1 reversed, 1 explained.

Disposition rule (the convergence pass): (a) default confirmed → close with a D; (b) owner answer
needed → the question sheet `Q-TRIAGE.md` (all 106 open Qs, one recommendation each, in
9 batches); (c) spec-text repair →
amend the section (Q120–Q124: `E_CONFLICT_POST_COMMIT`, `E_SHAPE` in the §17.3 table,
`shell.fish.config.paths` vs `PATH`, the `?` grammar, R285's action set); (d) already decided in
practice → close.

## 7. What "done" means

1. **Per order:** fmt + clippy + the full workspace suite green; exit doc with PASS rows; a record;
   `RESULT`; the researcher's sign-off; commit on `main`.
2. **Per milestone:** the Annex D exit criteria with measured evidence (exit doc Table A + the
   requirement rows), not a plan.
3. **Per ring (a release):** every milestone exit in the ring, plus the release gates — cold start
   ≤ 80 ms on both OS legs, `install.sh`, the release build, fuzzers, packaging.
4. **The convergence audit (after M3.5):** walk the spec sections; each section resolves to code +
   tests, or a recorded non-goal/decision, or an order. The scorecard's carried ledger reaches zero
   unexplained bullets. That is the measurement of "the idea and the specification materialized".

## 8. The remaining path

| step | what | gate |
|---|---|---|
| ORD-174 | M3 T144 hybrid recall + router | **done** `06c0781` |
| ORD-175 | convergence C | **done** `46a05f5` |
| ORD-176 | the daemon arbiter (leases, fencing token) | **done** `f3b2de1` |
| ORD-177 | TUI wiring A (live sessions, journal recording, session store, sampling loop) | **done** `2595026` |
| ORD-178 | TUI wiring B (lazygit, pointer, gradients, nerd-font tier, location cursor, NFR) | **done** `26fee1d` — post-172 block closed |
| ORD-180 | convergence D: `codex-lang` intent verbs + graph-read builtin, slot UI (ghost/popup, Enter-never), `net.addr.public` probe, `intent.<id>` facets | **done** `783f0d4` |
| ORD-181 | convergence E: `dev.files` root, `dev.lsp.installed`, `os_dev_baseline`, `pkg.search.<term>`, `@resolved` providers, env-card probing, `bin.<cmd>.env` cells | **done** `8c02dbf` |
| ORD-182 | M3.5 part 1 — the model domain, CPU half (roster, profiles, bindings, tuner, folder) | **done** `1cc143c` |
| ORD-183 | M9.1 part A — iroh relayed path + join across hosts, libp2p federation, roster gossip, node key, `node.<alias>` domains | **done** `fee0c40` |
| ORD-184 | M9.1 part B — workspace shares + mirrors, live mounts, model serving + quotas, M9 exit + benches | **done** `a1a6c03` |
| ORD-185 | release packaging — version + CHANGELOG, Homebrew formula, Linux bundle, install.sh, release dry-run | **done** `c857ea2` |
| ORD-186 | M3.5 part 2a — the eval harnesses (`eval/coding/` D270 gate, `eval/models/` pipeline, `models bench`) | **done** `c5f4a4d` |
| ORD-187 | convergence F — lease renewal heartbeat, `daemon upgrade --system`, `codex-elevated` install, SOPS interop, Linux Secret Service, audit fsync batching | **done** `7cc8207` |
| ORD-188 | hardening — fuzz the network parsers, the DRISL float decision, the pty flake | **done** `9bbe4da` |
| ORD-189 | M3.5 part 2b prep — transcript runner, runner→scorer pipeline, task set ≥16 | **done** `0c6bab0` |
| ORD-190 | T194 mount — `codex-vfs` core + thin FUSE-T adapter, the live mount on this host | **done** `83cc062` |
| ORD-191 | T195 mount — `codex-mountd`, RPC, capability model, conformance suite | **done** `6f191dc` |
| ORD-192 | T196 mount — the sources: graph control FS, sessions/seed/models/claims, `MountSpec` | **done** `4e9babf` |
| ORD-193 | T197 mount — the macOS adapter bake-off | **done** `759e60a` (macFUSE row blocked: extension not enabled) |
| ORD-194 | T198 mount — the 9P2000.L adapter | **done** `f44481f` |
| ORD-195 | T199 engine split, part 1 — `codex-daemon`/`codexd` + `codex-client`, versioned handshake | **part 1 done** `75e2d99` (guard → ORD-200) |
| ORD-196 | T200 surfaces on `codex-client` + `codex-workspace` (`codex i`) | **done** `7207cd6` |
| ORD-197 | T201 engine autonomy — system-scope default, locked-keychain boot, SIGHUP reload, idle policy | **done** `443b436` |
| ORD-198 | T202 REPL ergonomics — flags, env, `init.codex`, REPL commands, args, exit codes | **done** `f55f5e5` (fix `19ae2db`) |
| ORD-179 (T145) | M3 evaluation + the three measured gates | **gated** — extraction `cards-full` 3,141 / 3,539 (398 left) + GPU lease free; order written |
| T146 | M3 exit doc | after T145 |
| M3.5 part 2 | the coding gate run, characterisation bench, tuner `--measure` | after T145 + models/GPU |
| release tag | the first tagged release (`v0.1.0-rc.1`) via the release workflow | after ORD-185 |

## 9. Cadence

- **Each sign-off:** the sign-off doc + `NEXT-STEPS.md` entry (existing convention).
- **Each milestone close:** run `python3 tools/docs/scorecard.py`; update §4 and §6 here.
- **After M3.5:** the convergence audit of §7.4; this file becomes the release evidence index.
