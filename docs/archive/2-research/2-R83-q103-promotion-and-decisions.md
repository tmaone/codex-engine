# 2-R83 — Q103 promotion plan and the owner decisions (Q103, Q105, Q106, Q108, Q110)

| Field | Value |
|---|---|
| **Item** | Task 2-R83 (document/design + deterministic measurement) — record the owner's decisions on Q103/Q105/Q106/Q108/Q110 in protocols 28/35/26 and in PLAN/CROSS; draft the Q103 promotion procedure (28 §15); compute the deterministic candidate-join inventory of the 59,435 proposed claims (no ledger write, no promotion) |
| **Status** | **complete** — 28 §15 (promotion procedure, draft for approval) + §15.9 Q106 + §15.10 Q108 + §15.11 Q110; 35 §2, §9.1, §10 (Q105 build-time texts); 26 §18 (doc-page kind + evidence pack), §19 (distillation corpus rows); PLAN A6, A13–A15, B1, B9, §0, §5; CROSS CR-003/CR-004/CR-005, R2B-002, review note; inventory JSON + script; DECISIONS-2R83.json |
| **Basis** | spec v3.7.1 Annex F (Q103–Q110); protocol 28 (root, §4.1, §6, §11–§14); 35 (seed universe, §2, §9, §10); 26 (§3 kinds, §4b context plans, §13 doc pages, §17); 27; 34 §14; `PLAN-two-sprints.md`, `CROSS.md` (501ac25); 2-R82 report/`DECISIONS-2R82.json`; 2-R66a–d (T7 adapters, `candidate_match`, proposed subjects); 2-R71 (context plans); 2-R72 (P7 distillation); the ledger `data/claims/claims.db` (2,614,915 claims; 59,435 proposed) |
| **Artifacts** | **new:** `docs/2-research/data/Q103-promotion-inventory.json` (3.15 MB), `docs/2-research/data/R83-q103-inventory.py`, `docs/2-research/data/DECISIONS-2R83.json`, this report. **modified:** `28`, `35`, `26` protocols; `PLAN-two-sprints.md`; `CROSS.md` |
| **Ledger** | **unchanged** — read-only (`mode=ro`), no migrator, no claim, no subject state changed. Nothing promoted |
| **Date** | 2026-12-27 |

---

## 1. Verdict

**1. Five questions are closed, one stays open.** Q103 → the owner's rule is recorded and the
promotion procedure is drafted in **28 §15** (five steps, never automatic, batch approval). Q105 →
confirmed and written as a build-time asset rule (**35 §9.1**, §2, §10): the seed carries claims,
pointers, hashes, attribution and the licence ledger; the texts are fetched during the build and
during a user's distributed build. Q106 → content-addressed ids stay, a short display id is added,
hashed intermediaries documented as an option (**28 §15.9**). Q108 → doc pages get an evidence pack
(**26 §18**), ablation + full run queued on the GPU lease (A14). Q110 → accepted rows first,
style-failed (G-L1/G-L2) a separate hard set, invention-failed (G-L3/G-L5) excluded (**26 §19**).
**Q107** (ledger scale) is the only open question of Q103–Q110; B9 feeds it.

**2. The promotion plan has numbers, and they are small.** The 59,435 proposed claims sit on
27,866 subjects: **44,933 (75.6 %) are in-place** — the subject is already real and the claim is a
pending field (the empty card field / the unfilled synopsis, description, usage; 419 unmatched
labels; 352 unconfirmed subcommand nodes) that the produce closes, not a promotion. **14,502
(24.4 %) are placeholder claims** on 12,705 subjects. The deterministic name join produces
**352 candidate pairs** (17 name pairs over 16 subjects + 335 subcommand-node pairs), covering 368
claims; evidence scoring classifies **301 confident (301 claims), 45 ambiguous (62 claims),
5 rejected (5 claims), 12,354 orphan (14,134 claims)**. **Promotion-cleared: 301 claims = 0.51 %
of the proposed set** (2.08 % of the placeholder claims). LLM adjudication would touch **45 items
in 2 batches ≈ 1.5k tokens**, or the owner can decide them directly.

**3. What awaits the owner.** Approve **28 §15** and the first batch (the 301 confident claims —
292 node re-anchors on existing program cards + 9 T7 re-anchors); decide or delegate the 45
ambiguous items; accept that 14,134 orphan claims stay `proposed` in the source namespace (4,230
of their 8,983 names are known to the universe as a doc or package subject — a harvest queue).

---

## 2. Decisions recorded (owner, 2026-12-27)

| Q | Decision (owner's stance) | Written at | Proposed row |
|---|---|---|---|
| **Q103** | Proposed subjects are **existent placeholders**; promotion is **never automatic**; the rule is **applicability** (the claim applies to an existent real subject) and converging the 59,435 proposed claims; an automatic path only where it does not burn tokens for every independent claim; semi-automated allowed; a plan to agree on | `28` §15 (15.1–15.8) | **D220** |
| **Q105** | Confirmed: we capture information from all ingested text; the texts are not needed for distribution — **build-time assets**, fetched at latest versions during the build and during a user's distributed build, cleaned, pointed to and cached for ingestion, reproducibly; the seed carries claims/pointers/hashes/attribution/licence ledger, not the verbatim texts | `35` §9.1 (+ §2 T7 row, §10), `28` §13 unchanged | extends **D218** |
| **Q106** | Keep content-addressed ids; add a **short display id** (base32 prefix of the hash, collision-checked); document **hashed intermediaries** (deterministic intermediate keys derived from the hash → local key batching / sharded ingest, still content-addressed) — option documented, nothing to build now | `28` §15.9 | **D221** |
| **Q108** | **AGREE** — doc pages get an **evidence pack** and all it implies (context plan for the doc-page kind, prompt variant, gate pass); ablation + full run when the GPU lease frees | `26` §18, `28` §15.10, PLAN A14 | **D222** |
| **Q110** | **AGREE** — distillation corpus: accepted rows first; **style-failed (G-L1/G-L2) kept as a separate hard set**; **invention-failed (G-L3/G-L5) excluded** | `26` §19, `28` §15.11, PLAN A6 | **D223** |

Q103/Q105 rows D216/D218 of 2-R82 stand; Q106–Q110 had no row before. Rows are proposed, minted at
the next fold (plan §4.1).

---

## 3. The Q103 promotion plan

### 3.1 What the ledger holds (measured, `mode=ro`)

Ledger 2,614,915 claims / 347,069 subjects (the index; 5.40 GB JSONL, 1.79 GB SQLite). **Proposed:
59,435 claims on 27,866 subjects.**

| Source | proposed claims | subjects | what it is |
|---|---:|---:|---|
| cards-development | 24,062 | 13,586 | dev-frame card fields (pending produce) |
| cards | 20,418 | 12,877 | baseline card fields (pending produce) |
| tldr | 5,905 | 5,905 | family-agnostic page summaries, no family holds the name |
| debian-contents | 2,116 | 2,061 | commands of another family (archive Contents) |
| ubuntu-cnf | 1,706 | 1,476 | same (command-not-found) |
| ubuntu-contents | 1,490 | 1,423 | same (Contents) |
| arch-files | 1,416 | 1,397 | same (`.files`) |
| carapace / fig | 845 / 510 | 845 / 510 | completion-spec descriptions, family-agnostic |
| labels | 419 | 79 | label candidates `needs_review` |
| subcommands | 386 | 336 | subcommand-node records (`has_field`, `has_subcommand`) |
| cheat-sheets / nl2bash / navi-cheats | 108 / 40 / 14 | same | family-agnostic examples |

By predicate: `has_field` 26,815 · `has_summary` 13,117 · `owned_by_package` 6,728 ·
`has_description` 5,951 · `has_usage` 5,857 · `has_label` 419 · `has_subcommand` 386 ·
`has_example` 162.

**Split** (the first thing the procedure does):

| Class | subjects | claims | share | what it means |
|---|---:|---:|---:|---|
| **in-place** — subject already real | 15,161 | **44,933** | 75.6 % | pending field, not a promotion: card `has_field` 26,463 (empty text, gate `eligible:false`); card `has_summary`/`has_description`/`has_usage` 17,665 (text `""`); card `has_subcommand` 352 (`confirmed:false`); labels `has_label` 419; subcommands `has_subcommand` 34 |
| **placeholder** — subject carries only proposed claims | 12,705 | **14,502** | 24.4 % | the promotion universe |

Placeholder namespaces: family-agnostic **7,422** (tldr 5,905; carapace 845; fig 510;
cheat-sheets 108; nl2bash 40; navi-cheats 14) · Contents **4,948** (debian 2,061; ubuntu 1,490;
arch 1,397) · subcommand nodes **335** (`program:<fam>:<prog>#<node>`).

### 3.2 The procedure in one page (28 §15)

| step | rule |
|---|---|
| **P1 candidate generation** (0 tokens) | join to real base program subjects (20,324 real program subjects, 15,161 base) by normalised name: `exact` (lowercase) and `separator` (lowercase, `[-_.]` removed). Family-scoped placeholders join **within their own family only** (a `family: debian` claim never applies to a fedora program); family-agnostic namespaces **expand over every family**, one pair per (proposed → target); subcommand-node placeholders resolve against the parent card's `subcommands[]` tree (read-only) |
| **P2 applicability scoring** (0 tokens) | three deterministic tests: **text** — content-token containment between the proposed claim's text and the real subject's card text (agree: ≥ 2 shared and containment ≥ 0.5; contradict: both have text and ≤ 1 shared); **option/subcommand overlap** — the claim's own flags vs the candidate's option labels; **package/owner** — an `owned_by_package` claim must name a package of the same family. No test ⇒ *thin* |
| **P3 classification** | **confident** (name candidate + ≥ 1 agree, none contradict; node in card tree) · **ambiguous** (thin, multi-candidate, or node absent from the card tree) · **rejected** (evidence contradicts) · **orphan** (no candidate in the applicable family) |
| **P4 batch acceptance** | one `promotes_to` claim per (proposed → target) pair; the content re-anchored as a new claim under the real subject (tier unchanged: T7 for the agnostic sources, T1 for card/subcommand records; `method: mapped`; qualifiers `promoted_from`, `candidate_match`, licence kept); placeholder claim `superseded_by`; placeholder subject tombstoned (`resolution: superseded`), never deleted; migrator `source: promotion`, idempotent, `claims/validate.py` before commit |
| **P5 review** | never automatic; the owner approves the batch; a model only on the ambiguous class (≤ 30 items/prompt, 700 in / 60 out ≈ 35–40 tokens/item, declared ceiling); rejected/orphan closed as decisions too |

### 3.3 The numbers

| Measure | Value |
|---|---:|
| proposed claims / subjects | 59,435 / 27,866 |
| in-place claims (pending produce) | 44,933 (75.6 %) |
| placeholder claims / subjects | 14,502 / 12,705 |
| **candidate pairs** from the deterministic join | **352** (17 name pairs over 16 subjects + 335 node pairs) |
| claims covered by candidate pairs | 368 |
| **confident** | 301 subjects / **301 claims** (9 name-join + 292 node) |
| **ambiguous** | 45 subjects / 62 claims (2 name-join + 43 node) |
| **rejected** | 5 subjects / 5 claims (6 pairs — `fd-format` has two candidates) |
| **orphan** | 12,354 subjects / **14,134 claims** |
| LLM adjudication | 45 items → 2 batches ≈ **1.5k tokens** (or owner-decided) |
| **promotion-cleared** | **301 claims = 0.51 %** of the proposed set; 2.08 % of the placeholder claims |
| convergence | **100 %** of the 59,435 have an outcome: 44,933 by produce, 301 promoted, 62 pending adjudication, 5 rejected, 14,134 orphan |

**The confident set (9 name joins)** — every one is a case/separator difference the mapper could
not fold:

| placeholder | target | name tier | text evidence (shared · containment) |
|---|---|---|---|
| `program:carapace:networkquality` | `program:macos:networkQuality` | exact | 10 · 0.71 |
| `program:tldr:networkquality` | `program:macos:networkQuality` | exact | 4 · 0.67 |
| `program:tldr:getfileinfo` | `program:macos:GetFileInfo` | exact | 5 · 0.71 |
| `program:tldr:setfile` | `program:macos:SetFile` | exact | 7 · 0.64 |
| `program:tldr:internetsharing` | `program:macos:InternetSharing` | exact | 3 · 0.75 |
| `program:tldr:safeejectgpu` | `program:macos:SafeEjectGPU` | exact | 3 · 0.75 |
| `program:tldr:tpm2-pcrextend` | `program:fedora:tpm2_pcrextend` | separator | 5 · 0.83 |
| `program:tldr:tpm2-pcrread` | `program:fedora:tpm2_pcrread` | separator | 5 · 0.83 |
| `program:tldr:tpm2-pcrreset` | `program:fedora:tpm2_pcrreset` | separator | 6 · 1.00 |

Plus **292 subcommand-node re-anchors**: `program:<fam>:<prog>#<node>` placeholders (335 in all)
whose node is present in the parent programme's card `subcommands[]` tree (292 yes, 43 no) — the
node is real, the subject record was a placeholder; the children records (`has_field
subcommand_record`, 352 claims) re-anchor under it.

**Ambiguous (45)**: `program:tldr:git-diff → program:fedora:gitdiff` (2 shared tokens, 0.33) and
`program:tldr:ip-route → program:alpine:iproute` (2 shared, 0.40) — thin; and 43 node placeholders
whose node is *not* in the card tree (e.g. `program:arch:netctl#wait-online/cancel` and 42 more
`…/cancel`, `…/daemon-reload`, …): the parent node exists, the children do not — the claim's own
anchor (`field: subcommands.children`) does not re-resolve. Both sets are decided by the owner or
by one small adjudication batch.

**Rejected (5)**: `fd-format → fdformat` (fedora, opensuse), `git-show → gitshow`,
`ip-link → iplink`, `ip-rule → iprule`, `netserver → net-server` — the name matches, the text
contradicts (fd's formatter vs a floppy formatter; `git -C` pages vs patchview; iproute2
subcommands vs BusyBox applets; netperf's netserver vs macOS net-server). These are exactly the
wrong merges the rule "applicability, not name" prevents.

**Orphan (12,354 subjects / 14,134 claims)**: 4,948 Contents placeholders (every one has a
same-name programme in another family — `candidate_match` already said so at ingest; it is not
applicability, the package is another family's) and 7,406 family-agnostic placeholders (tools the
snapshots do not hold: `docker`, `node`, `php`, `sshpass`, `vagrant`, `cowsay`, …). 4,230 of the
8,983 distinct orphan names **do** exist as a doc or package subject (`doc:ubuntu:8:NetworkManager`,
`package:brew:ack`, `package:dpkg:aapt`) — a **harvest queue** (a card or a harvest refreshes the
name), not a promotion queue. 4,887 placeholder names appear in more than one namespace (e.g.
`arch+debian+ubuntu` 450; `carapace+tldr` 315) — a batching lever for any later harvest.

### 3.4 Reading it — why the promotion number is this small

- **The name join was already done at ingest.** Every proposed claim carries `candidate_match`
  and a `reason` (`no family holds a program of this name`; `command of another family`). What is
  left is the residue a *score*, not a name, can resolve — which is what §15 adds.
- **The 59,435 are three different things**: 44,933 pending fields on real subjects (the produce
  fills them — A1 for the card descriptions, A8 for the rest), 14,502 placeholder claims (of which
  301 can be promoted now, 45 need one decision, 14,134 have no real subject), and that is all
  of them.
- **Applicability is not a formality.** Five of sixteen name-join candidates were contradicted by
  their own text; two were thin. A purely automatic name rule would have mis-merged 5–7 claims
  into the wrong programmes — small in count, costly in kind (a tldr page teaching the wrong
  command).
- **Where the convergence pays**: (i) the in-place set stops being "proposed" noise — it is a
  produce backlog with owners (A1/A8); (ii) 301 re-anchored claims the T7 sources should have
  had (5 macOS tools + 3 tpm2 tools get their tldr/carapace description on the real programme,
  292 subcommand records get a real node); (iii) 5 rejections recorded so nobody re-merges them;
  (iv) a decided orphan list (12,354) that doubles as the harvest queue.

### 3.5 Batch and review proposal

| batch | content | claims | who decides |
|---|---|---:|---|
| **P103-1** (recommended first) | the 301 confident claims: 292 node re-anchors + 9 T7 re-anchors | 301 | owner approves the batch; migrator run (A13) |
| **P103-2** | the 45 ambiguous items | 62 | owner, or one adjudication batch (≤ 2 prompts, ~1.5k tokens, verdicts recorded) |
| **close** | 5 rejected (not applicable) + 14,134 orphan (no real subject) | 14,139 | owner acknowledges the closure; no claim is written |
| not a batch | 44,933 in-place | 44,933 | produce (A1, A8) — no promotion |

No promotion is executed in this round. The inventory is the approval artifact
(`docs/2-research/data/Q103-promotion-inventory.json`, per-pair records with the evidence).

---

## 4. Amendments at a glance

| Protocol | Section | Change |
|---|---|---|
| 28 | header, §4.1, §11, **§15** | predicate `promotes_to`; open-question list; §15: Q103 decision, terms, P1–P5, records, limits, numbers, batch discipline, Q103 in one sentence; §15.9 Q106 (content-addressed ids + display id + hashed intermediaries); §15.10 Q108; §15.11 Q110 |
| 35 | header, §2, **§9.1**, §10 | T7 text row: not in the pack, build-time asset; §9.1 Q105 confirmed (what travels / what does not; fetch at latest version, clean, point, hash, cache; receipt); §10 adds the texts and points to 28 §15 for the placeholder status |
| 26 | header, **§18**, **§19** | §18 doc-page kind `doc.page` + `ctxplan-v1/doc.page` evidence pack + `P-doc-v1` + `ling-gate-v1.1` + the ablation-before-full-run rule; §19 distillation corpus rows (accepted first; G-L1/G-L2 separate hard set; G-L3/G-L5 excluded) |
| PLAN | §0, A6, **A13–A15**, B1, **B9**, §5 | state of play; A6 per Q110; A13 Q103 promotion build (after approval); A14 doc-page kind + ablation (queued on the lease); A15 display id; B1 all answered but Q107; B9 claim-id studies (hashed intermediaries, display-id collisions); next actions |
| CROSS | CR-003, CR-004, CR-005, **R2B-002**, review note | CR-003 closed (28 §15; build on approval); CR-005 closed (26 §18; A14 queued); CR-004 still open (G-L8 checker not chosen); R2B-002 new; review note |

No change to protocol 27 or 34 (they stand as 2-R82 left them). `claims/cli.py` and the stores are
untouched; the display id (A15) and the promotion migrator (A13) are code, not this round.

---

## 5. What the owner must approve

1. **28 §15 as the promotion rule** — the five steps, the four classes, "never automatic",
   `promotes_to`/`promoted_from`/tombstone, one promotion claim per (proposed → target) pair.
2. **Batch P103-1**: 301 confident claims (292 node re-anchors + 9 T7 re-anchors) — the list is in
   the inventory JSON (`confident_list` for the 9; `pairs` for the nodes).
3. **The 45 ambiguous items**: decide them, or authorise the single adjudication batch (≈ 1.5k
   tokens, 2 prompts, verdicts recorded on the claim).
4. **The closure of the 5 rejected and 14,134 orphan claims** as decided non-promotions (no
   claim written; placeholders keep their claims in the source namespace).
5. Confirm **Q105** wording in 35 §9.1 (build-time assets) and **Q106** display-id proposal
   (base32, 8 chars / 40 bits, collision-checked) — or name a different length.
6. Confirm the doc-page kind name `doc.page` and its proposed floors (26 §18) before A14 runs.

---

## 6. What stays open

| Item | State | Next |
|---|---|---|
| Q107 ledger scale | open — 2.6M claims, 5.40 GB JSONL, 1.79 GB index | partitioning study; **B9** (hashed intermediaries, bucket balance) feeds it |
| CR-001 L3 configured-state semantics | open | B3 |
| CR-002 routine binding | partial (outcome contract 34 §14) | B3 |
| CR-004 G-L8 atomic-claim checker choice/threshold | open — Q110 fixed the corpus rows, not the checker | B2 |
| CR-006 equivalence deltas | open | B3 |
| CR-007 seed format/compat (Q111–Q118) | open | B8 |
| A13 / A14 / A15 | queued (A13 on approval; A14 on the GPU lease) | A |

---

## 7. Files

- **new**: `docs/2-research/data/Q103-promotion-inventory.json`,
  `docs/2-research/data/R83-q103-inventory.py`, `docs/2-research/data/DECISIONS-2R83.json`,
  `docs/2-research/2-R83-q103-promotion-and-decisions.md`.
- **modified**: `docs/3-implementation/28-knowledge-root-protocol.md` (§4.1, header, §11, §15);
  `docs/3-implementation/35-seed-universe-protocol.md` (header, §2, §9.1, §10);
  `docs/3-implementation/26-lingual-vendor-protocol.md` (header, §18, §19);
  `docs/3-implementation/PLAN-two-sprints.md` (§0, A6, A13–A15, B1, B9, §5);
  `docs/3-implementation/CROSS.md` (CR-003, CR-004, CR-005, R2B-002, review note).

The inventory is reproducible: `python3 docs/2-research/data/R83-q103-inventory.py`
(~3.5 min, CPU only, `mode=ro`, no network, no model; the only inputs are `claims.db`, the JSONL
rows it points at, the card store and `data/claims/subjects`).

## 8. Next

1. Owner: approve 28 §15 + P103-1; decide the 45 ambiguous; confirm the display-id length and the
   doc-page kind name/floors.
2. A13 on approval (migrator, ~0.5–1 day); A15 display id (~2–4 h); A14 after the lease.
3. B9 (hashed intermediaries + display-id collisions) and B8 (seed studies) — CPU only, alongside.
4. Fold: mint D220–D223; fold 28 §15, 35 §9.1, 26 §18–§19 into spec v3.8.
