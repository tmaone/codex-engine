# 2-R80 — Capability query gap fixes + evidence-derived paraphrase lexicon

| Field | Value |
|---|---|
| **Item** | Task 2-R80 (single) — fix the gaps 2-R79 §5 exposed (duplicate ids, missing members, macOS digest, alpine curated column, system candidate forms) and derive a paraphrase lexicon from the T7 `intent_example` claims; re-measure the 76-case eval |
| **Status** | **complete** — 2-R79 residue **9 → 6** capabilities; held-out paraphrases **64.0 % → 76.0 % hit@1**, **72 % → 88 % hit@3**, **20 % → 12 % abstain**; all answerable **87.5 % → 91.7 % hit@1**, **90.3 % → 95.8 % hit@3**, **6.9 % → 4.2 % abstain**; authored NL 22/22, program 25/25, controls 4/4; `how` 86/91 → **90/91 (98.9 %)**; e2e 92.5 % → 98.1 %; index build 37 → ~70 ms, query median 1.7–2.5 ms (no model, no embeddings) |
| **Basis** | 2-R79 §5 residue list; protocol 34 (§1 one id/one meaning, §13 runtime query); protocol 33 enumerator census (`SYSTEM-enumerators.json`, 452 enumerators); protocol 31 curated 89 (`curated_bridges.json`, `CAP-gaps.json`); T7 claims ledger `data/claims/claims.db` (2,614,915 claims; `intent_example` 152,056 over nl2bash, tldr, cheat-sheets, navi-cheats, unixman) + the claim JSONL payloads; `data/cards/<family>` snapshots (program names per family) |
| **Artifacts** | **new:** `probes/runtime/capability_lexicon.py`, `probes/runtime/capability_lexicon.json` (552 KB, 153 capabilities / 2,121 phrasings), this report. **modified:** `probes/runtime/capability.py` (overlay tables, lexicon scoring, candidate `how`, `_impl_key` class ordering, `summary()`), `probes/runtime/capability_eval.py` (round tag), `probes/runtime/README.md`, `docs/3-implementation/34-capability-accounting-protocol.md` (§13 addendum), `docs/2-research/data/program-surface/RUNTIME-capability-{results.jsonl,summary.json}` |
| **Ledger** | unchanged — no new claims. The lexicon is a **derived artifact** over the T7 `intent_example` claims; its provenance is the claim source ids recorded per phrasing (`source`, `program`, `command`) |
| **Date** | 2026-12-27 |

---

## 1. Verdict

**1. The 2-R79 residue was vocabulary and missing pairs, not structure — every item is now a table
in the query layer.** The census stores (2-R73/2-R75/2-R78 JSONs) are **not** rewritten; the probe
carries labelled overlays (`DEDUPE_NOTES`, `VERB_OBJECT`, `MEMBER_OVERLAY`, `CURATED_FAMILY_FIX`,
alpine derivation, candidate-form join) so each edit has a source and can be reverted. Six of the
nine residue capabilities now resolve; the three that do not are two near-threshold abstains and
one broad-class tie (§4).

**2. The paraphrase lexicon is evidence, not authored cues.** 152,056 T7 `intent_example` pairs
reduce to **2,121 kept phrasings over 153 capabilities** by a deterministic builder (program →
capability, subcommand token, curated bridge, NL-document overlap; a phrasing is kept only when
≥ 2 of its content tokens name the capability). It is scored as a second idf-weighted document per
capability, next to the definition overlap.

**3. Measured on the unchanged 76-case set** (`RUNTIME-capability-summary.json`):

| slice | n | hit@1 | hit@3 | abstain |
|---|---|---|---|---|
| NL (authored) | 22 | 100.0 % (100.0) | 100.0 % (100.0) | 0 % (0) |
| program-shaped | 25 | 100.0 % (100.0) | 100.0 % (100.0) | 0 % (0) |
| paraphrase (held-out Q01–Q25) | 25 | **76.0 %** (64.0) | **88.0 %** (72.0) | **12.0 %** (20.0) |
| controls (must abstain) | 4 | 4/4 abstain (4/4) | | |
| **all answerable** | **72** | **91.7 %** (87.5) | **95.8 %** (90.3) | **4.2 %** (6.9) |

`how` 90/91 = 98.9 % (was 86/91 = 94.5 %; macOS 19/19, ubuntu 48/49); e2e 52/53 = 98.1 % (92.5 %);
latency median 1.7–2.5 ms, p90 2.3–4.1 ms; index build 69–122 ms.

**4. Ablation (same 76 cases, lexicon off vs on).** Overlays alone: hit@1 90.3 % / hit@3 94.4 %,
paraphrase 72.0 % / 84.0 % / 16.0 % abstain, `how` 89/91. Adding the lexicon: 91.7 % / 95.8 %,
paraphrase 76.0 % / 88.0 % / 12.0 %, `how` 90/91. The lexicon is worth +4 points hit@1 and +4
points hit@3 on the held-out slice over the overlays; the overlays carry the rest (the `how` fixes
are overlays only).

## 2. Gap fixes (what changed, with evidence)

| gap (2-R79 §5) | fix | evidence |
|---|---|---|
| duplicate ids `socket-list` / `net-socket-list` | `net-socket-list → socket-list`; `DEDUPE_NOTES` on the record, alias listed; 26 aliases in the map | curated 89 name vs system candidate id |
| duplicate id `disk-free-space` (curated + candidate) | one record, `dedupe` note; same for `block-device-list`, `current-user`, `date-time`, `env-vars` (shared id across layers) | `string in caps` merge + note |
| second duplicate found while comparing layers: curated `extended-attrs` vs candidate `file-xattr` | `extended-attrs → file-xattr` (same intent, get/set extended file attributes) — 195 → **194 records** | class `storage.attributes`, curated name |
| `print-file` had no `cat` member (top `df`) | member overlay: canonical `cat`, family `cat/tac/more/less/head/tail` where the snapshot ships the program (`macOS` has no `tac`) → 53 member records | `data/cards/<family>/<prog>` presence |
| curated 89 is an 8-family baseline (no alpine) | alpine column derived from **curated member names ∩ alpine snapshot names** (594 alpine cards): 59 capabilities get an alpine member (`as_shipped` if canonical, else `by_equivalent`), 23 have no alpine name; levels + `level_census` updated, `levels` now show alpine | curated bridge `canonical` + `members[]`; alpine card dirs |
| curated says `sha256sum` on macOS | curated member `hash-sha256` macOS corrected to `shasum` (partial, `-a 256`); `N19` how now returns `shasum` | `curated_bridges` member list (shasum, sha256), census reads `shasum` 6 families |
| system candidates had no forms | candidate class → protocol 33 enumerator census (`SYSTEM-enumerators.json`, 452 enumerators): forms per family from `cmd`, ranked enumerable → attributable → observable → derived, non-root, class-known tool, single command, catalogue order; a family without an enumerator is an explicit `unknown` row. 26 candidate records, all with forms (`mount-list` ubuntu `findmnt --real --raw …`, macOS `mount; cat /etc/fstab; …`; `route-list` `ip -j route show table all`; `socket-list` `ss -tulpnH; ss -s`) | `SYSTEM-enumerators.json` id per form (`enumerator`) |
| curated-only / candidate records had no `verb × object` (lost −1.8 in the scorer) | `VERB_OBJECT` overlay: 63 records named with an existing canonical verb and object (new objects `disk-space`, `memory`, `permission`, `xattr`, `env`, `locale`, `dns`, `lines`, `clipboard`, `connectivity`, …). Umbrellas (`service-control`, `kernel-parameter`, `manage-package`) stay unlabelled — they cover several ops; labelling them cost a false hit (`stop the nginx service` → `service-control`) | record definition / curated name / candidate class axis |
| `how` ordering across layers | `_impl_key` now leads with the implementation class (matrix or canonical-curated 0, census canonical 1, census member 2, curated record 3, candidate enumerator 4) so mixed per-family lists rank deterministically; curated members are always added (not only when no other impl exists) | code + `how` eval 90/91 |

Vocabulary additions (general, not per-case): `compare` verb forms `difference(s), differ`; `text`
object gains `word(s)`; `commit` object drops the bare `log` synonym (git log keeps its cue);
`VERB_SYN` gains `change, encode, connect, open, speak, store, sleep, page`.

## 3. The lexicon (`capability_lexicon.py` → `capability_lexicon.json`)

Builder, deterministic, no model; reads the five claim JSONL payloads in fixed source order:

1. **claims** — active T7 `intent_example`: **152,056** (nl2bash 102,495 · tldr 24,071 · unixman
   14,709 · cheat-sheets 8,743 · navi-cheats 2,038). Each carries `value` (NL) and
   `qualifiers.command` + `qualifiers.program`.
2. **program** — `qualifiers.program` else the command head after env assignments / `sudo`-family
   wrappers, basename of the token (`/bin/grep → grep`); 1,119 examples have no usable head.
3. **candidates** — the index's program map (census members, package managers, system tools,
   curated canonicals), 2,041 names; 17,170 examples name a program no capability lists.
4. **capability** — (a) the subcommand token narrows candidates when a member record for that
   program carries it (2,198); (b) one candidate (31,773); (c) the curated bridge canonical/member
   names exactly one capability (75,590); (d) otherwise idf overlap of the NL phrase with the
   record document, 1.5× margin else drop (6,957; 6,749 dropped as ambiguous — `git` 1,629,
   `mount` 920, `cat` 615). **NL override**: when a phrase clearly names another candidate
   (1.25× and a margin) that candidate wins — this moves `tar` extraction phrasings to
   `extract-archive` and `apt-get update` phrasings to `refresh-package-index` (10,180 curated and
   320 subcommand resolutions corrected).
5. **curation** — the phrasing must name the capability: ≥ 2 of its content tokens in the record's
   naming set (definition, id, curated names, cue phrases, verb/object synonyms) — 24,181 dropped; malformed (placeholders, code chars, < 3 words, > 140 chars) 27,342.
6. **output** — normalised, deduped on the sorted token key, capped at 40 per capability, sorted
   by count/source/text → **2,121 phrasings over 153 capabilities** (kept before the cap: 7,844).
7. **scoring** — per capability a token bag (`tokens`), idf over the 153 paraphrase documents, and
   a cosine-like overlap against the query tokens, weight **+1.4 max**, added beside the definition
   overlap (+1.2). Threshold unchanged (1.7).

Examples kept (tldr unless marked): `show last 5 lines in file` → `tail-lines`; `list all listening
ports` → `socket-list`; `make file.sh executable` (nl2bash) → `change-mode`; `compare files,
ignoring white spaces` → `compare-text`; `print free disk space in a human-readable format` →
`disk-free-space`; `search for a pattern within files` → `regex-search-text`; `print the last 10
lines of great-big-file.log` (nl2bash) → `tail-lines`.

## 4. Remaining residue and limits

- **Residue (6)**: `change-mode` (`make the wrapper script executable`, abstain 1.34 — the
  lexicon has `make … executable` phrasings but the query's `wrapper/script` tokens dilute the
  cosine), `socket-list` (`what is listening on port 8080`, abstain 1.53, top-1 is right),
  `memory-usage` (`how much memory is free`, abstain 1.63, top-1 is right), `compare-text`
  (`show the differences between two files` → `print-file`, now top-3; `print-file` collects the
  generic `show` + `file` points), `regex-search-text` (`find the word TODO inside the source
  tree` → `find-files`, top-3), `tail-lines` (`look at the end of a log file` → `service-logs`,
  top-3). All six are within 0.4 of the threshold or a broad-class tie; no structural change is
  implied.
- **The held-out set is no longer pristine.** Q01–Q25 has now been looked at twice (2-R79 wrote
  it after the cue table was frozen; 2-R80 measures on it after the lexicon). The 76.0 % is an
  honest *before/after* figure but not an unbiased generalisation estimate — a fresh paraphrase
  set is needed for that.
- **Lexicon noise.** Attribution is by program, so a program mapped to several classes can donate
  a phrasing to the wrong one (e.g. a `knob-list` phrasing that reads like an `ls` description);
  the 40-per-capability cap bounds the damage, and noise is visible in `--stats`. Top ambiguous
  programs (`git`, `mount`, `cat`) lose their phrasings entirely.
- **Store-side gaps left alone** (not query-layer): `kernel-parameter` stays an umbrella over the
  four knob ops (aliasing it would misname `set` as `knob-get`); `service-control` likewise;
  `print-file`'s 890-member census is still noisy (the overlay only adds the canonical family);
  the curated 89's alpine column is derived, not a `CAP-gaps` column.
- Candidate forms are enumerators, not per-capability invocations: `schedule-list --family ubuntu`
  tops at `cat /etc/at.allow …` (catalogue's first single-command enumerator); the list
  enumerators (`atq; at -l`, `crontab -l …`) are the alternatives in `by_family`.

## 5. Verification

- Determinism: two `capability_eval.run()` summaries are byte-identical except latency and build
  seconds; the lexicon builder re-run gives the same counts (7,844 kept / 2,121 capped / 153 caps).
- Sweep: 194 ids `record()`, `levels()`, `how()` for 9 families, 0 exceptions; alias checks
  (`extended-attrs → file-xattr`, `net-socket-list → socket-list`, `hash-md5 → hash-file`);
  `how` for 26 candidate records returns forms or an explicit unknown row.
- CLI: `resolve capability:extended-attrs` (alias of `file-xattr`), `how capability:print-file --family ubuntu`
  (`cat`), `how capability:schedule-list --family ubuntu` (candidate form), `levels
  capability:create-archive` (alpine L1), `list --landscape system`.
- `capability.py eval --write` rewrote `RUNTIME-capability-results.jsonl` (76 rows) and
  `RUNTIME-capability-summary.json` (round tag `2-R80`, index summary with overlays + lexicon).

## 6. Files

- **new:** `probes/runtime/capability_lexicon.py`, `probes/runtime/capability_lexicon.json`,
  `docs/2-research/2-R80-capability-lexicon.md`.
- **modified:** `probes/runtime/capability.py`, `probes/runtime/capability_eval.py`,
  `probes/runtime/README.md`, `docs/3-implementation/34-capability-accounting-protocol.md` (§13),
  `docs/2-research/data/program-surface/RUNTIME-capability-{results.jsonl,summary.json}`.

## 7. What next

1. Fresh paraphrase set (25 new phrasings, vocabulary not in the lexicon) for an unbiased number.
2. Lexicon v2: phrase-level retrieval (best-phrase coverage instead of bag-of-words) and a
   subcommand-aware attribution for `git`/`mount`/`cat`.
3. Promote the overlays that are store facts (alpine curated column, macOS `shasum`, print-file
   canonical family) into the 2-R51 curated layer / 2-R75 programs census so the next census
   rebuild does not need the probe-side tables.
