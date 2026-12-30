# OPEN-ITEMS — the consolidated open register (R2 + R3), 2026-12-28

Source: spec **v3.13**, protocols 20–38, CROSS, PLAN §§2–3, SR register, Annex F. One list to work
from before implementation. Nothing here is a blocker to R1/R2/R3 work; the GPU-lease rule stands.

## 1. Owner decisions pending (small; in-spec "open decisions")

| # | Where | Decision | Default if undecided |
|---|---|---|---|
| O1 | §31.13.8 | name of the composition table (`comp`); k for the consultation block (3); TTLs per kind; whether `pref` deltas live only in the §31.5 bandit | as written (k=3, TTLs listed, bandit only) |
| O2 | §35.11 | per-mode token budgets; `prompt.store_full` default; base preamble v0 text; whether `summary`/`consult` share a schema family; whether `extract` wraps `P-*-v3` verbatim | budgets by measurement; store_full false; wrap verbatim |
| O3 | §36.7, 38 §9 | nested/inheriting profiles (deferred: one active); `document` write-back in v1 (read-only); cross-host `needs` auto-install (stays explicit `--install`) | as written |
| O4 | SR-02 note | redirect scope for advanced cross-chain cases (future language SR) | per-step + block stands |
| O5 | §7.12 | `lib` domain still reserved; `hist` facet | reserved |

## 2. Open research questions (Annex F)

Genuinely open: **Q95** (content sniffing eager vs lazy), **Q98** (load-time ambiguity: error or defer),
**Q99** (`@clear` on pkg/job call needing PATH), **Q100** (how the runtime refuses / abstain branch),
**Q101** (resolver refusing low-confidence behaviour), **Q102** (cross-program behaviour vocabulary),
**Q107** (ledger scale).
Decided but the Annex F table still says "open" (fold debt — F-A2): Q103, Q104, Q105, Q106, Q108,
Q109, Q110 (2-R82/83/85/86).
Seed questions **Q111–Q118** (protocol 35 §11): archive/chunking/compression + size budget; signing and
key custody; partition granularity; remote-host transport; revision window; distribution channel;
native build on a new host; embed vs reference the family pack.

## 3. Cross-sprint open

- **CR-004** — G-L8 atomic-claim support checker: choice + threshold (Q110's corpus decision did not
  answer it).
- **CR-007** — seed universe format/compat study (B8, Q111–Q118).

Everything else (CR-001/002/003/005/006) is closed (definition); R2B-001/R2B-002 are drafts.

## 4. Research queue (R4) — ordered, GPU-free first

1. **Seed pack studies** (CR-007 / B8 / Q111–Q118) — desk research + measurements of compression formats
   (zstd, chunking), signing, partition; feeds protocol 35 and the seed builder (A11).
2. **Atomic-claim checker** (CR-004) — candidate checkers (MiniCheck-355M/110M, NLI), local
   threshold measurement (CPU-light), gate design (G-L8).
3. **Q107 ledger scale / B9 claim-id studies** — hashed intermediaries, sharded ingest, bucket
   balance (measure on the ledger; CPU).
4. **§35 prompt synthesis measurements** — per-mode budgets, preamble v0, format-spread robustness,
   abstain and citation checks; method + fixtures now, the 2B/4B runs after the GPU lease.
5. **B2 — 2-R72 follow-ups** (atomic-claim support check, contextual unit text ablation, synthetic
   query hallucination guard, abstention replication, 8 open questions) — experiments, after lease.
6. **B4 — ingestion leftovers** (nix-index binary format, UnixMan licence, ~108k archive commands,
   AppStream coverage, intent corpora). **Desk round done: 2-R94 §1** (nix-index facts-only; UnixMan licence unstated→review; proposed subjects via 28 §15; AppStream 2,694 Debian components GUI-only; intent coverage measure first).
7. **B5 — deep-research follow-ups** (2-R72 lines A/B/C). **Desk round done: 2-R94 §2** (4-aspect description rubric + RULERS-style judge calibration; knob-equivalence candidates; more sources = measure, not search).
8. **B6 — landscape gaps** (5 absent-mode classes, 48 residue, 19 negatives; dev toolchains). **Needs VM probes: 2-R94 §3** (absent-mode = expected macOS-only). **Language layer (owner 2026-12-29): frame written — `harvest/vm/devlangs.json` + `in_vm_provision_langs.sh` + `provision_langs.sh`, protocol 22 §15, §12.4 amended; run on the VMs pending.**
9. **R5 library survey (CPU)** — candidate libraries with licence, activity, fit; deliverable
   `DEPENDENCIES.md`: TUI (ratatui + ecosystem, nucleo), pty/emulator (portable-pty,
   alacritty_terminal), search (tantivy), parsing (tree-sitter, toml/serde), sqlite (rusqlite),
   async (tokio), grammar (llguidance), LLM (llama-cpp-2 0.1.161 pinned; ort), MCP (rmcp).

## 5. Gap list (R3) — named but not yet defined

| # | Item | Where | What is missing |
|---|---|---|---|
| G1 | `verbs` / `help` at a location (SR-09) | §8.10 | output shape (table? columns? grouping) not specified |
| G2 | `ls --style=table|long|tree|json` (SR-09) | §21.20 | exact preset names, columns per style, `--json` schema |
| G3 | `user` domain (SR-10) | §7.12, §36.6 | `fs-tree`/`document`/`map` edge cases (empty dirs, name clashes, symlinks, `@desc`, listing order) |
| G4 | profile merge semantics per kind (SR-10) | §36.4 | "merge into the active profile" per item kind: key-wise for env/config/alises? whole-item? — to pin |
| G5 | prompt synthesis modes (SR-08) | §35.3 | the six contracts (schemas) for `intent`, `capability`, `chain`, `summary`, `consult`; `extract` exists |
| G6 | routine triggers (watch / cron) | protocol 29 | trigger syntax, transport of a disabled trigger in a profile, arming flow |
| G7 | `lib` domain | §7.12 | reserved — decision O5 |
| G8 | Q95/Q98–Q102 | Annex F | the six open behaviour questions |
| G9 | history/memory: `ctx.loc` combined states | §21.20 | already bounded; no open gap (checked) |
| G10 | M0 fixtures | — | no fixture corpus/bench harness chosen yet (R6) |
| G11 | D170 undefined (one ref, §34 table `resolve-intent`) | §34 | define the intended decision (2-R73/78) or renumber the ref |
| G12 | R7 missing from Annex B (register: lazy loading of config corpora, T3, P0) | Annex B | restore the row |
| G13 | Q1 used twice (question table line 369 + Annex F line 10850) | Annex F | renumber one (Annex F canonical) |

## Carried from M0 implementation

- **§7.2 `?` ambiguity** — segment-optional vs expression-optional cannot be distinguished in canonical text for `foo.bar?` (T5, ORD-005 RESULT note 1); needs a record/canonical rule when §8's grammar is tightened.
- **R285 action set vs §7.2 prose** — `~refresh` appears in a §7.2 example but the closed action set is `{verify, on_fail, dry_run, undo}`; decide: illustrative example or missing action (T5 note 2).
- **VM `codex-ubuntu-26.04` toolchain** — apt cargo is 1.93.1 and refuses the workspace's `rust-version = "1.101"`; the T6 bench installed rustup + 1.101 ad hoc into the VM's `~/.cargo` (the VM has no `/Users/mds` mount; the repo was tar-copied without `data/`, `target/`, `.git`). Provision rust 1.101 in the frame / document the rustup step in the S4–S5 side sprint (T6 notes 1–2).
- **`E_CONFLICT_POST_COMMIT`** is named in §24.5 step 8 but is not in the §17.3 code table; M1 emits `E_CONFLICT` with an `overwritten_by_other:` message and the snapshot handle in the hint (spec §29.4 wording). Decide at the next spec round whether to add the code or reword §24.5. — tracked as **Q122**.
- **M1 gate time for large configs** — `benches/M1.md`: p50 for config sizes is 0.06–0.52 ms (budget 5 ms pass), but stress sizes > ~60 KB miss it (fish 89 KB 251 ms, 939 KB 2.0 s, toml 63 KB 187 ms, json 83 KB 179 ms; VM same shape): two tree-sitter passes per fish plan, no AST cache. §24.2 words the budget "for config files under 1 MB" — needs one-pass validation / cached parse or a wording decision (M1-RESULTS §2).
- **`shell.fish.config.paths` vs `PATH`** — §24.1 examples use `paths`, the adapter's cell is `PATH`; M1 CLI aliases `paths` → `PATH`; decide the canonical view naming — tracked as **Q123**.

## Carried from M1.5 implementation (M1.5-RESULTS.md)

- **`parse_lang` clean 1-hour run not achieved** — 3 attempts (42 s, 73 s, 1 825 s; cumulative 1 940 s), each found one defect (block-wrapped redirect; lambda shorthand annotation; unclosed-annotation Eof loop), all fixed + seeded (seed-36…38) + regression-tested; coverage 4 407, corpus 4 905 units. Rerun in the M2 fuzz pass and at M2 close. `parse` 600 s clean (8.8 M runs).
- **`codex get fn.user.<name>` and recall indexing of `fn.user.*`** — M2 hand-off (registry API, `export fn`, `codex fn list [--json]` exist in M1.5; the `get` view and the recall index are the M2 index work).
- **`each` (gated list verb)** — unimplemented (T116/T117).
- **`--dry-run` external placeholder** — dry-run external calls return an empty `List`/`true`, so a dry-run script that consumes `bin.*` output cannot complete (the exit-script `--dry-run` row is unusable, T118); consider a placeholder-value policy.
- **`E_SHAPE` (Q124)** — §8.14/§8.7 name `E_SHAPE` but §17.3 has no such code; M1.5 keeps `EvalErrorCode::Shape` and maps to `ErrorCode::Validation` with an `E_SHAPE:` prefix at the proto boundary.
- **M1.5 exit criteria partials** — criterion 2 (`codex get fn.user.*`) and criterion 3 (1 h fuzz clean) recorded in `M1.5-RESULTS.md` §2.

## Network (SR-14, SR-15 — §37)

- **Attenuable capability chains** (Meadowcap-inspired; item 5 of 2-R97): deep research before any adoption — encoding, subset rule over path areas, revocation, standard profile (own DRISL chain vs UCAN). Not a v1 mechanism.
- **MLS** (RFC 9420) for group-encrypted shares and untrusted storage nodes.
- **Namespace overlays** in dispatch (the Plan 9 `cpu` inversion).
- **Content-defined chunking** for share blocks (fixed 128 KiB blocks now; extension field).
- **Workspace-set policies**: quotas, retention history, per-set scheduling beyond `require_replicas`.
- **Self-hosted relay default**; per-file selective sync patterns beyond `.ignore[]`.
- **Declined (SR-15), recorded, not deferred**: DASL/IPFS CID export (no second hash), Blossom-style HTTP mirror, public swarm / DHT / delegated indexers, x402-style settlement hooks. Revisiting any needs a new SR.

## Carried from M2 implementation (M2-RESULTS.md)

- **Semantic tier** — embeddings, vector store, RRF fusion, rerank (§25.2 dense stage) are M3; the 70 semantic queries are already in `eval/recall/queries.jsonl`.
- **R18 `pkg.search`** — M5 (package catalogues; `package_desc` field exists, empty in M2).
- **`epoch` / `stale`** — 0 / false on every indexed doc and card in M2; graph-epoch threading later.
- **Short-query fuzzy fallback** — 1–2 char queries full-scan (~19 ms p50 at 300k, `min_query_chars = 3`); a small-query index is the follow-up.
- **Lexical scale** — lexical p95 measured on the 807-doc fixture only; a larger corpus bench is open.
- **`codex get fn.user.<name>`** and recall indexing beyond the registry nodes — still open from the M1.5 hand-off (`FnSource` indexes the `fn.user.*` nodes; the `get` surface is not a CLI verb).
- **`FlagLookup` / `PackageIntent`** shapes fall through to lexical (flag seed M6, pkg M5).

## Flake watch — resolved (ORD-149 root cause)

- **`codex-index` `tests/index.rs::planted_secret_is_not_searchable_or_stored`** — the earlier cleanup retry (tantivy teardown `DirectoryNotEmpty`) was not the remaining cause. The residual "flake" was the secret scrubber's long-base64 shape `\b[A-Za-z0-9+/]{32,}={0,2}` accepting `/` in path runs: on the GitHub macOS runner `$TMPDIR=/var/folders/td/609dj45d7gl546wl1mn7dsbh0000gn/T/` (no `_`, ≥32 chars, digits + letters) every fixture cell path was replaced with `<REDACTED:secret>`, while the dev Mac's `/var/folders/.../35fpsmnj09s92bfn_1rpjn1h0000gn/T/` broke the run below 32 at `_` and stayed green. Fixed in ORD-149: `accept_long_base64` rejects a candidate containing `/` unless it also contains `+` or `=` padding (path runs have neither; padded/`+`-bearing blobs still match). A runner-shaped `TMPDIR` reproduction failed 13 tests before and passed 276/0 after; closed — this is not a flake. Tradeoff (unpadded slash-only base64 blob not flagged; `/` is overwhelmingly a path) recorded for the M8.0 sign-off D.

## Carried from M2.5 (M2.5-RESULTS.md)

- **zsh/bash shell adapters** — M5 (the shell domain is fish-only today).
- **Layer vocabulary breadth** — the implementation adds `base_file`, `xdg_config`, `system_config`, `flag`, `computed`, `convention` beyond §7.8's six (D271); the six stay the normative minimum.
- **`ctx.loc` prompt state / TUI prompt wiring** — M5.5+; `codex context` is the CLI view.
- **Switch tables** — top 30 binaries only; `rg`'s table is an authored seed help (no capture in the snapshot); a binary with no table keeps the untyped call path.
- **`@help`** — first captured line only, not the full help body.

## Carried from M7.0 (M7.0-RESULTS.md)

- **M6 job ledger** replaces the `work`/session journal scaffolding seam (protocol stays).
- **Supervisor-owned socket + SCM_RIGHTS handoff** (R137) — direct spawn today.
- **`WatchdogSec` / `sd_notify`** (R135) absent.
- **`--system` elevation** — `E_GRANT_DENIED` until M6.
- **R139 self-update / package-manager shadowing** policy only; **`uninstall --purge`**; log rotation.
- **R146/R147 TUI** — differential rendering, automatic reduced from `TERM=dumb`/`NO_COLOR`; `hold` token unused.
- **OpenRC** print-only.

## Carried from M8.0 (M8.0-RESULTS.md)

- Debian/Arch/Alpine/Nix catalogues are seed-only on macOS (absent managers → recorded
  reasons; queries return seed + reason).
- Casks optional; brew analytics 0 in seed; the within-ecosystem normalisation formula
  recorded.
- Counter-offer evidence recorded; Nix has no popularity (score falls back to fit/maintenance).
- Specialisation propagation is parent→child only; STOP_WORDS recorded.
- Analytics absent on CI runner (fixture tests cover present/absent).
- Nix sweep uses `nix search` (tradeoff: count 114k vs research 26k; sweep time 2.8 s vs
  14.5 s warm; fields from `nix search` only, meta fields missing recorded).
- M6 job ledger replaces the T139 scaffolding journal.
- M8.5 contract resolution, M6.5 intent compiler, M6.7 toolchains, M7.5 dev domain, M5
  (zsh/bash adapters, `pkg` without TUI pane), M9.0 network.

## Side sprint (deferred)

- **Language-layer convergence** — see `SIDE-SPRINT-language-capture.md` (S1–S7: darwin capture, gentoo/nixos, upstream-only languages, package gaps, dev recapture, seed rebuild). Pending GPU/CPU headroom; VMs stopped.
