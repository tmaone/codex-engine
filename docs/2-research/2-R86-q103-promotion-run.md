# 2-R86 — Q103 promotion run (protocol 28 §15 executed: P103-1 confident, P103-2 ambiguous adjudicated, closures)

| Field | Value |
|---|---|
| **Sprint / Round** | A · `2-R86` (task 2-R86; no GPU, no VM, no model call per claim — one bounded LLM adjudication of 45 items) |
| **Status** | **complete** — promotion migrator built and run; 361 claims promoted; the 59,435 proposed claims of 2-R83 all have an outcome; validation 0 errors; re-run adds 0 |
| **Basis** | protocol 28 §15 (owner-approved 2026-12-27), §12–§14; 2-R83 report + `Q103-promotion-inventory.json` + `R83-q103-inventory.py`; `DECISIONS-2R83.json`; `PLAN-two-sprints.md` A13; `CROSS.md` CR-003 / R2B-002; the ledger `data/claims/claims.db` |
| **Writes** | **new:** `claims/migrate_promotions.py`, `docs/2-research/data/R86-q103-decisions.py`, `Q103-promotion-decisions.json`, `Q103-promotion-outcomes.json`, `Q103-promotion-run.json`, this report. **modified:** `claims/claimlib.py` (predicate `promotes_to`), `claims/README.md`, protocol `28` (§15 heading, intro, **§15.12**), `PLAN-two-sprints.md` (§0, A13), `CROSS.md` (CR-003, R2B-002). **ledger:** new source `data/claims/q103-promotions/2026-12-27.jsonl` (1,066 rows), 361 placeholder claims tombstoned |
| **Date** | 2026-12-27 |

---

## 1. Verdict

**1. The promotion is executed as §15 defines it — evidence, not name, owner-approved batches only.**
`claims/migrate_promotions.py` (source `q103-promotions`, release `2026-12-27`) wrote **344
`promotes_to` claims, 361 re-anchored claims and 361 tombstones** = **361 claims promoted onto
344 pairs** (P103-1 confident 301 + P103-2 adjudicated 60). The ledger is at **2,615,620 claims,
347,069 subjects; active 2,551,727, conflict 4,458, proposed 59,074 (was 59,435), superseded_by
361**; `claims/validate.py` **0 errors** over 31 files / 2,615,981 lines; a re-run adds **0**.

**2. The 45 ambiguous items are adjudicated: 43 promote, 2 keep proposed.** All 43 node
placeholders are real nodes (netctl `wait-online/*` are in the arch card, stored flat with a
`parent` field and missed by the inventory's `children[]` walk; the 26 nixos/ubuntu git nodes are
card nodes of the same programme in 2–8 other families). The two tldr name joins are rejected on
their own evidence: `git-diff → fedora:gitdiff` is patchutils' `patchview`; `ip-route →
alpine:iproute` is BusyBox's `iproute` applet, not iproute2's `ip route`.

**3. Every one of the 59,435 proposed claims carries an outcome** (`Q103-promotion-outcomes.json`,
totals sum to 59,435): **361 promoted**, **7 closed not_applicable** (5 rejected + 2 adjudicated
keep-proposed), **14,134 orphan** (`no_real_subject`), **44,933 in-place** (pending produce
A1/A8, no action). Closures write **no claim** — the approved batch plan of 2-R83 §3.5 says so —
so the closures live in the outcome ledger, and the placeholder claims stay `proposed`.

**4. What the run changed in kind**: 8 real programmes gained a T7 `has_summary` they lacked
(5 macOS tools, 3 fedora tpm2 tools; `macos:networkQuality` gains carapace and tldr), and **335
subcommand-node subjects** (292 + 43) got an active T1 `subcommand_record`; the 344 placeholder
subjects are tombstoned (claims `superseded_by`, subject row kept, `promotes_to` promotion record
active).

---

## 2. What was executed

| §15 step | This run |
|---|---|
| P1 candidate generation | 2-R83 inventory (deterministic join) — reused as approved; no re-derivation |
| P2 no-token scoring | 2-R83 evidence per pair (text containment, flag overlap, node membership) |
| P3 classification | confident 301 / ambiguous 45 → 43 promote + 2 keep / rejected 5 / orphan 12,354 |
| P4 batch acceptance | `claims/migrate_promotions.py`: promotion claim + re-anchored claim + tombstone per pair; `validate` before commit; idempotent on `claim_id` |
| P5 review | owner approved 28 §15 and all batches; the ambiguous class adjudicated once (45 items, one reasoned decision per subject) |

**Batch list (the migrator's only input, both committed and sha-anchored):**

| batch | content | pairs | claims | source of the list |
|---|---|---:|---:|---|
| **P103-1** | confident (292 node + 9 name-join) | 301 | 301 | inventory `pairs[class in confident_name, confident_node]` → pointer `/pairs/<i>` |
| **P103-2** | ambiguous → adjudicated promote (17 netctl depth-2 ×2 claims, 26 git ×1) | 43 | 60 | `Q103-promotion-decisions.json` `decisions[decision == promote]` → pointer `/decisions/<i>` |
| **P103-3** | rejected (closure, no claim) | 5 | 5 | inventory `rejected_name` + adjudicated keep-proposed 2 |
| **P103-4** | orphan (closure, no claim) | 12,354 subjects | 14,134 | inventory `orphan` |
| — | in-place (pending produce, no action) | 15,161 subjects | 44,933 | inventory `in_place` |

**Records written (source `q103-promotions`, release `2026-12-27`, 1,066 rows, 2.02 MB,
sha256 `703daffd…d94165`, T5 curated for the batch's own statements):**

| row | n | shape |
|---|---:|---|
| promotion claim | 344 | `subject` placeholder, predicate **`promotes_to`**, vtype record, T5, `method: mapped`, confidence 0.9 (P103-1) / 0.75 (P103-2). Value `{target, kind, class, batch, evidence, claims[], claims_n}` (+ `adjudication {decision, basis, reason, adjudicator}` for P103-2). Qualifiers `batch`, `promotion_state: promoted`, `placeholder_resolution: superseded`, `target`, `kind`, `class`, `claims_n`. Anchor = the approved batch file (`docs/2-research/data/Q103-promotion-inventory.json` or `Q103-promotion-decisions.json`, sha256 + pointer) |
| re-anchored claim | 361 | subject = **target**, same predicate/value/vtype, **tier unchanged** (T1 ×352 subcommand records, T7 ×9 tldr/carapace), licence kept, `method: mapped`, confidence kept, qualifiers kept (incl. `candidate_match`) + `promoted_from` (placeholder claim id), `promotion_target`, `promotion_batch`, `promotion_class`. Source record = the placeholder's own anchor (file/sha/line/pointer copied) **plus** `promoted_from` / `promotion_batch` |
| tombstone row | 361 | the placeholder claim's **same `claim_id`**, `status: superseded_by(<re-anchored id>)`, qualifiers + `superseded_by`, `promotion_batch`, `promoted_to`; the placeholder's line in its source file is untouched |

**The record addition is load-bearing, not decoration.** `claim_id = sha256(subject, predicate,
value_hash, source_hash)` and qualifiers/method/status are not hashed. A node promotion has
**target == placeholder subject**, so copying the anchor verbatim would reproduce the
placeholder's own id; adding `promoted_from`/`promotion_batch` to the record gives the re-anchored
claim its own content address while the anchor still resolves to the same card line. The tombstone
is the literal §4 rule (same claim, status changed): a new line in the promotion ledger, and the
index row (status + file/offset/length) points at it; the claim's `source_id`, `release` and
`tier` stay its own, so per-source counts and `releases` rows of the source files do not move.
A rebuild must apply rows in release order (2026-12-27 last).

---

## 3. The 45 ambiguous decisions (P103-2)

Evidence assembled deterministically per subject (`R86-q103-decisions.py`, read-only), one decision
and reason each; `Q103-promotion-decisions.json` holds all 45 entries with the evidence.

| group | subjects | claims | decision | evidence |
|---|---:|---:|---|---|
| `program:tldr:git-diff` → `program:fedora:gitdiff` | 1 | 1 | **keep proposed** | target's own text is `usage: patchview [OPTION]... [files ...]`, owner `patchutils`; the tldr page is `git diff` (shared 2 tokens, containment 0.33) |
| `program:tldr:ip-route` → `program:alpine:iproute` | 1 | 1 | **keep proposed** | target is BusyBox `v1.37` multi-call `iproute` (list\|flush\|add\|del…); the tldr page documents iproute2's `ip route` (`ip route show`); same topic, different programme and syntax (shared 2, 0.40) |
| `program:arch:netctl#wait-online/<node>` (depth 2) | 17 | 34 | **promote to the node subject** | node is in **netctl's own arch card** `subcommands[]` (element index 119…, depth 2, `parent: wait-online`, `confirmed: false`); the card stores depth-2 nodes flat with a `parent` field and the inventory walks `children[]`, so the walk missed it; parent node `…netctl#wait-online` is real (2 active claims) |
| `program:nixos:git#<node>` (13), `program:ubuntu:git#<node>` (13) | 26 | 26 | **promote to the node subject** | node is a **card node of the same programme in 2–8 other families** (alpine, arch, debian, fedora, gentoo, macos, nixos, opensuse) and in the parent's own probe list; the nixos/ubuntu git card probe captured only 8 / 6 top nodes |

Totals: **43 promote (60 claims), 2 keep proposed (2 claims)**. The two keep-proposed items join
the rejected class as closure `not_applicable` (no real subject for that page: the `ip route`
subcommand of iproute2 and `git diff` are not card subjects today — a harvest note, not a
promotion).

---

## 4. Ledger before / after

| measure | before | after | Δ |
|---|---:|---:|---:|
| claims | 2,614,915 | **2,615,620** | +705 (344 `promotes_to` + 361 re-anchored) |
| subjects | 347,069 | 347,069 | 0 (nothing created, nothing deleted) |
| status active | 2,551,022 | **2,551,727** | +705 |
| status conflict | 4,458 | 4,458 | 0 |
| status proposed | 59,435 | **59,074** | −361 |
| status superseded_by | 0 | **361** | +361 |
| tier T1 / T5 / T7 | 1,762,173 / 20,087 / 797,940 | 1,762,525 / 20,431 / 797,949 | +352 / +344 / +9 |
| ledger lines (validate) | 2,614,915 | 2,615,981 | +1,066 (the 361 tombstone rows are extra lines for the same claim ids) |
| files | 30 | 31 | + `q103-promotions/2026-12-27.jsonl` |

- **`claims/validate.py`**: **0 schema errors**, 2,615,981 lines validated, `claim_id` recomputed
  on every line (2,615,981/2,615,981), 214,367 anchors resolved (0 missing, 0 sha_bad, 0
  line_bad), 0 option orphans, 0 licences missing, 0 bad subject classes. Summary in
  `Q103-promotion-run.json` → `validation`. Before the run: 2,614,915 lines, 30 files, 0 errors.
- **Idempotence**: runs 2–4 add **0** (344 promotions, 361 re-anchored, 361 tombstones skipped,
  `already_superseded: 361`); ledger file bytes and sha256 unchanged. Log in
  `Q103-promotion-run.json` → `runs` (4 entries; `idempotent: true`).
- **Parity**: unchanged (the store parity reads the source ledger files, which were not
  rewritten): 0 mismatches on every store; `subcommands` 79,288 claims / 5,498 subjects / 8,381
  nodes unchanged; `surface` counts_ok false is pre-existing. See §7.
- **Not run**: `run_all.py` (it re-runs the ten store migrators, 11 min, and rewrites the
  `CLAIMS-*.json` snapshots — a fold-time task; the two snapshots that matter here are the run
  log and the validation summary above).

---

## 5. Outcomes: what happened to all 59,435

`docs/2-research/data/Q103-promotion-outcomes.json` (4.8 MB): one outcome per proposed claim;
`totals.sum == 59,435` is asserted by the migrator.

| outcome | claims | subjects | how recorded |
|---|---:|---:|---|
| **promoted** | **361** | 344 | placeholder claim `superseded_by(<new id>)`; `promotes_to` active on the placeholder; re-anchored claim active on the target (`promoted_detail`: claim → new id, target, batch) |
| closure `not_applicable` | 7 | 7 | rejected 5 + adjudicated keep-proposed 2; **no claim written**; placeholder claims stay `proposed` |
| closure `no_real_subject` | 14,134 | 12,354 | orphan class; **no claim written**; placeholder claims stay `proposed` |
| **in-place — pending produce** | **44,933** | 15,161 | no action: the subject is already real and the claim is a pending field (empty card text `eligible:false`, `has_subcommand confirmed:false`, 419 labels) closed by produce (A1 card descriptions, A8 the rest) |
| **sum** | **59,435** | 27,866 | |

**Residual proposed set after the run**: 59,074 claims on 27,522 subjects — 44,933 in-place (15,161
real subjects), 14,134 orphan (12,354 placeholders) and the 7 closures. By source the only
movements are tldr 5,905 → 5,897, carapace 845 → 844, subcommands 386 → 34.

**On the closure marker (§15.3 P5.4 vs 2-R83 §3.5).** §15.3 P5.4 allows a closure decision to be
recorded as a `promotes_to` claim on the placeholder with `promotion_state:
no_real_subject|not_applicable`; the approved batch plan (2-R83 §3.5) says the close batch
**"no claim is written"**. This run follows the approved plan: the closures are recorded in the
outcome ledger with the `promotion_state` vocabulary, and no 12,361st claims were added to the
ledger. Writing the markers is a one-batch follow-up if the owner prefers them in the ledger —
the migrator's outcome writer already carries the two state names.

**A definitional note for the next inventory.** A promoted placeholder subject now carries an
active `promotes_to` claim, so "carries ≥ 1 non-proposed claim" would call it real. 28 §15.12
records the rule: a **real subject** for promotion purposes is one carrying a non-proposed claim
other than `promotes_to` (the migrator and the outcome writer already count it that way).

---

## 6. The migrator (`claims/migrate_promotions.py`)

```
python3 claims/migrate_promotions.py --dry-run    # plan only, no write
python3 claims/migrate_promotions.py              # run; idempotent on claim_id
python3 claims/migrate_promotions.py --validate   # + validate summary recorded in the run log
```

- Reads `Q103-promotion-inventory.json` (P103-1) and `Q103-promotion-decisions.json` (P103-2) —
  no batch list is hard-coded except the classes; asserts the placeholder claim count per pair
  against the batch list and asserts every computed id against the ledger before writing.
- Order of work: plan (ids, records, qualifiers) → `Writer` adds the 344 + 361 new claims (dedupe
  on `claim_id`) → tombstone rows appended to the same file, index rows updated → release row
  re-hashed → outcomes file → run log.
- Refuses to tombstone a claim that is not `proposed` / already superseded; refuses an id
  mismatch; the anchor of a promotion claim is the batch file's sha256, so
  `R86-q103-decisions.py` **keeps the existing `generated_at`** on regeneration (re-running it
  reproduces the file byte-for-byte, sha `20b01ac4…13c3d7`, and the 344 anchors stay valid).
- Run note: a first invocation wrote its plan because the dry-run flag was evaluated after the
  `Writer` was opened, and it passed the unmodified placeholder record to `writer.add` (leaving
  352 re-anchored node claims id-less). The promotion ledger and the 361 affected index rows
  were restored to the pre-run state from the source ledger files and the migrator re-run
  clean; both defects are fixed (dry-run returns before any write; the record carries
  `promoted_from`/`promotion_batch`; id assertions added). The committed ledger is the clean run
  (1,066 rows, sha256 `703daffd…d94165`).

---

## 7. Verification

| check | result |
|---|---|
| `python3 claims/validate.py` | 2,615,981 lines, 31 files, **0 errors**, ids recomputed 2,615,981, anchors 214,367/214,367 sha_ok, orphans 0, licence missing 0 |
| idempotence | runs 2–4: added 0, duplicates 344 (promotion claims) + 361 (re-anchored) + 361 skipped tombstones; file sha unchanged |
| outcome coverage | `totals.sum == 59,435`, asserted; 4 buckets disjoint; every promoted claim has a `promoted_detail` entry with its re-anchored id |
| parity (`claims/parity.py`, all stores) | **0 mismatches** everywhere; counts_ok true for cards (12,877 + 13,586), docs (72,739 + 102,222), system, packages, capabilities, subcommands (79,288 claims, 5,498 subjects, 8,381 nodes — unchanged); labels 6,195 active / 419 proposed (unchanged); `surface` counts_ok false is pre-existing (census 510 claims vs 459 store classes, file untouched by this run) |
| spot checks | `program:tldr:getfileinfo` → `superseded_by` + `promotes_to`; `program:macos:GetFileInfo` T7 `has_summary` active (T1 summary stays current by §5 authority); `program:alpine:git#annotate` node subject carries the active T1 `subcommand_record` re-anchored from `subcommands` |

---

## 8. Files

- **new**: `claims/migrate_promotions.py`; `docs/2-research/data/R86-q103-decisions.py`;
  `docs/2-research/data/Q103-promotion-decisions.json` (79 KB, 45 decisions + 5 rejected +
  batches); `docs/2-research/data/Q103-promotion-outcomes.json` (4.8 MB);
  `docs/2-research/data/Q103-promotion-run.json` (run log + validation + summary);
  this report.
- **modified**: `claims/claimlib.py` (predicate `promotes_to`, group relation, vtype record);
  `claims/README.md` (predicate row, file row, promotion-source section);
  `docs/3-implementation/28-knowledge-root-protocol.md` (§15 heading, intro, §15.12);
  `docs/3-implementation/PLAN-two-sprints.md` (§0 rows, A13 done);
  `docs/3-implementation/CROSS.md` (CR-003 closed-executed, R2B-002 done).
- **ledger (git-ignored)**: `data/claims/q103-promotions/2026-12-27.jsonl` (1,066 rows);
  `claims.db` index rows for 705 new claims + 361 tombstoned claims; `releases` row
  `q103-promotions/2026-12-27`.
- Reproduce: `python3 docs/2-research/data/R86-q103-decisions.py` (read-only, ~20 s) →
  `python3 claims/migrate_promotions.py --dry-run` → `python3 claims/migrate_promotions.py
  --validate` (~1 min + 5 min).

## 9. Next

1. A1 (ultra produce) closes the 44,933 in-place pending fields; nothing in this run touches them.
2. Optional follow-up batch: ledger-side closure markers (`promotes_to` with `promotion_state`)
   for the 12,361 placeholder subjects, if the owner wants the closure in the ledger rather than
   the outcome file.
3. Harvest queue unchanged: 4,230 of the 8,983 orphan names exist as a doc or package subject
   (2-R83 §3.6); neither the 2 adjudicated rejects nor the 5 rejected have a real subject today.
4. Fold: mint the promotion rows (`promotes_to` as an admitted predicate, `promoted_from`,
   `promotion_state`, the tombstone rule) — 28 §15.4 names them "proposed names — mint at the
   fold".
