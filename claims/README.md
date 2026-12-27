# `claims/` — the claim ledger (protocol 28, 2-R63)

The ledger is the canonical record of what the system knows: one **subject** (protocol 28 §8),
one **predicate** (ontology §4.1 + protocol 31 §2 + the 2-R63 extensions registered in
`claimlib.PREDICATES`), one typed **value**, one **source** (tier T1–T9 + a resolvable anchor).
Cards, doc records, graph edges, state observations and lingual assets are views over it.

## Store (git-ignored, under `data/claims/`)

```
data/claims/<source_id>/<release>.jsonl    append-only ledger, one claim per line
data/claims/claims.db                      SQLite index (metadata + (file, offset, length) into the JSONL)
data/claims/_aux/                          migration side files (option index for labels, parity scratch)
data/claims/_aux/cards-options-*.jsonl     (family, program, label, forms) written by migrate_cards
```

Sources migrated in 2-R63: `cards`, `cards-development`, `docs`, `docs-development`, `system`,
`packages`, `capabilities`, `labels` (release `2026-12-26`). A source is re-ingested by release
and is **idempotent on `claim_id`**: re-running `run_all.py` adds 0 claims.

Added in 2-R65a: `surface` — the system-surface probe (`harvest/vm/surface_probe.py`) outputs:
per-class census records (`system:<family>:class/<class>`, T2), raw enumerator files
(`system:<family>:surface/<class>/<E-id>`, T3, sha256 anchor on the `.out`), and negative
checks (`system:<family>:absent/<class>/<id>`, value `absent`, T2). The `system` subject class
(`system:<family>:<rest>`, protocol 33 §7) is registered in `claimlib.SUBJECT_CLASSES`.

## Claim record (§4)

```json
{"claim_version":"claim-v1","claim_id":"sha256:…","subject":"program:macos:ls","predicate":"has_option",
 "value":{…},"vtype":"record","qualifiers":{"family":"macos","snapshot":"…","frame":"baseline","index":3},
 "source":{"tier":"T1","source_id":"cards","release":"2026-12-26",
           "record":{"kind":"store-record","file":"data/cards/…/card.json","sha256":"…","pointer":"options[3]"}},
 "licence":"corpus:per-page (…)", "method":"extracted","confidence":0.4256,"status":"active",
 "retrieved_at":"2026-12-26"}
```

* `claim_id = sha256(canon([subject, predicate, value_hash, source_hash]))`, `value_hash =
  sha256(canon(value))`, `source_hash = sha256(canon({tier, record}))` — the anchor (file+pointer/
  line+sha) is part of the identity, so the same content at two places in a record stays two claims.
* `record` is always a local pointer: `file` (repo-relative) + `sha256` + optional `line`, `end_line`,
  `pointer` (JSON pointer-ish path inside the file).  Validation resolves every anchor.
* `method`: verbatim | extracted | summarised | generated | observed | mapped | inferred.
  `status`: active | superseded_by | conflict | proposed (placeholder records and unmatched label
  candidates are `proposed`).

## Predicates

Core ontology of protocol 28 §4.1 plus:

| extension | basis | used for |
|---|---|---|
| `has_field` | 2-R63 | a named field record with no dedicated predicate (`description_synth`, `inputs`, `outputs`, `coverage`, `disagreements`, `cross_links`, `service_record`, `etc_entry`, `package_record`, `manager_tool`, `capability_class`, `cap_summary`) |
| `card_meta` | 2-R63 | card envelope: `schema_version`, `card_id`, `gates`, `build_stats`, `record_ids`, the provenance envelope of every card field, unknown top-level keys |
| `see_also` | protocol 27/24 spelling | card references / doc SEE ALSO |
| `has_exec` | 2-R63 | service argv (ExecStart / ProgramArguments) |
| `has_enablement` | 2-R63 | service enumerator state (enablement, enabled_by, masked, disabled) |
| `installed` | 2-R63 | package installed state on a family |
| `has_version` | 2-R66a | package version from an external API (Homebrew `versions.stable` / cask `version`) |
| `has_licence` | 2-R66a | per-package licence string from an external API (Homebrew `license`) |
| `has_homepage` | 2-R66a | package homepage URL from an external API |
| `satisfies`, `gap`, `fills_gap`, `no_equivalent` | protocol 31 §2 | capability satisfaction per family |
| `promotes_to` | 2-R86 (protocol 28 §15.4, Q103) | a placeholder subject's promotion record — value `{target, kind, class, batch, evidence, claims, claims_n}` (+ `adjudication` for the adjudicated ambiguous class); written by `migrate_promotions.py` |

## T7 external sources (2-R66a phase 0, 2-R66b phase 1, `adapters/`)

External sources enter as **T7** (protocol 28 §3: authority only as alternate, seed, example)
through `adapters/run.py <source>`: `tldr` (59,454 claims: `has_example`, `intent_example`,
`has_summary` on `program:<family>:<name>`; unknowns `proposed` on `program:tldr:<name>`),
`homebrew` (64,421: `pkg_desc`, `pkg_caveats`, `has_version`, `has_licence`, `has_homepage`,
`requires` on `package:brew:<name>` / `package:brew-cask:<token>`), `nix` (93,532: `has_type`,
`has_default`, `has_description`, `has_example` on `knob:nix:<option>`; module in the qualifiers)
and `ubuntu-cnf` (4,007: `owned_by_package` `{"family":"ubuntu","owner":<pkg>}` on
`program:ubuntu:<cmd>`, the value shape the T1 cards use so the conflict check compares like with
like). Phase 1 adds the completion specs as option metadata: `carapace` (42,268: `has_description`
32,149, `has_option` 6,139 spec-only records, `deviates_from` 1,848 arity conflicts,
`has_value_domain` 1,287, `has_summary` 845 proposed) and `fig` (20,161: 14,582 / 3,136 / 1,255 /
678 / 510). Both write on `option:<family>:<program>:<label>` (label from the T1 option record;
the subject is created under the declared prefix `option:` when T5 has no `has_label` claim),
`has_option` on the program subject for flags T1 lacks (`t1_missing`), and
`docs/2-research/data/program-surface/ADAPT-t7-completion-mismatch.json` holds the spec-vs-T1
flag-set comparison. Raw files + manifest live under `data/sources/<source_id>/<release>/`
(git-ignored); the committed record is `docs/2-research/data/program-surface/ADAPT-t7-*.json`
(manifest, licence ledger per source, counts, conflicts, validation, idempotence) and the reports
`2-R66a` / `2-R66b` / `2-R66c`. A T7 claim that disagrees with another tier on a single-valued predicate
(`CONFLICT_PREDICATES` in `adapters/common.py`) is written with status `conflict` and
`conflict_with`; nothing is overwritten. Completion-spec arity disagreement uses the relation
predicate `deviates_from` with status `conflict` and the T1 `has_option` claim id in
`conflict_with`.

Phase 3 (`2-R66c`) adds the package-ownership, AppStream and system-schema sources (257,743
claims, all T7, no new predicate — the records ride on `has_field` with a `field` name):
`debian-contents` (71,970: `owned_by_package` 3,219 on `program:debian:*`, `has_field`
`archive_contents` 68,751 on `package:dpkg:*`), `ubuntu-contents` (87,211: 3,630 / 83,581),
`arch-files` (16,311: 2,730 on `program:arch:*`, 13,581 on `package:pacman:*`),
`appstream-dep11` (4,284 `pkg_desc` long descriptions on `package:dpkg:*`),
`sysctl-db` (2,539: `has_description` 828, `has_default` 427, `has_field` 1,284 on
`knob:sysctl:*`), `kconfig-db` (68,297: `has_type` 17,579, `has_default` 3,956,
`has_description` 14,409, `has_summary` 14,774, `has_field` 17,579 on `knob:kconfig:*`) and
`udev-modules` (7,131 on `system:debian:module/*` and `system:debian:hwdb/*`). Two new knob
domains (`sysctl`, `kconfig`) and the `system:` class for modules/hwdb.

Phase 4 (`2-R66d`) adds the intent/example corpora (256,354 claims, all T7, all on `program:`
subjects, predicates `intent_example` + `has_example` — the pair tldr already used, no new
predicate, 0 conflicts: descriptive alternates): `nl2bash` (205,030: 12,607 NL↔command pairs,
11,904 mapped × families, 40 `proposed` `program:nl2bash:*`), `unixman` (29,418: UnixMan Corpus
pairs; the released commands are **tokenised** — `command_form: tokenized` on every record;
**no licence stated** upstream), `cheat-sheets` (17,816: cheat/cheatsheets, **CC0-1.0** — the
2-R46 plan's "MIT" is wrong; 108 `proposed` `program:cheat-sheets:*` sheet names) and
`navi-cheats` (4,090: denisidoro/cheats CC0-1.0; 14 proposed sheet names). Ledger after phase
4: 2,515,230 claims, 341,441 subjects, T7 797,940 (31.7 %).

## Files

| File | Role |
|---|---|
| `claimlib.py` | ontology, subject-id grammar, `claim_id`, `Writer` (append + index), `Ledger` (query/stats) |
| `cli.py` | `add` (append claims from JSONL, idempotent), `query` (subject/predicate/tier/source/status/vtype), `stats`, `validate` |
| `migrate_cards.py` | cards + cards-development → program claims (also writes the option index for labels) |
| `migrate_subcommands.py` | card `subcommands[]` → sub-command subjects `program:<family>:<name>#<subcmd>` (depth 2 `#<parent>/<child>`): `has_summary` (short), `has_option`, `has_subcommand` (depth-2 children), `has_field` (subcommand_record) — 2-R74 |
| `migrate_docs.py` | docs + docs-development → doc claims |
| `migrate_system.py` | services.jsonl + etc-tree.tsv → service / config claims |
| `migrate_surface.py` | `data/system/*/surface/` → census (T2), raw files (T3), negatives absent (T2) |
| `migrate_packages.py` | packages.jsonl + managers.json → package claims / manager-tool claims |
| `migrate_capabilities.py` | CAP-gaps / CAP-classes / curated_bridges (+ matrix presence) → capability claims |
| `migrate_labels.py` | `labels/short-label-map.json` → T5 `has_label` claims on option subjects |
| `migrate_promotions.py` | **Q103 promotion batches** (protocol 28 §15, 2-R86): the approved batch list (`Q103-promotion-inventory.json` confident class = P103-1 + `Q103-promotion-decisions.json` adjudicated promotes = P103-2) → T5 `promotes_to` claims on the placeholder subjects, re-anchored claims under the real subjects (`method: mapped`, tier/licence/anchor kept, `promoted_from`), and tombstones (`status: superseded_by(<new id>)`, same claim_id, status-change row in the promotion ledger). Source `q103-promotions`, release `2026-12-27`; idempotent on claim_id; writes the outcome ledger `Q103-promotion-outcomes.json` and the run log `Q103-promotion-run.json` |
| `parity.py` | loss parity: reconstruct every record from its claims; counts vs stores (`parity_surface` checks the surface census/file/negative claims against `SURFACE-*.json` + the raw files) |
| `validate.py` | schema, claim_id recomputation, anchor resolution (existence + sha256 + line), orphans, licence |
| `run_all.py` | migrate → re-ingest (idempotence) → parity → validate → `docs/2-research/data/claims/CLAIMS-*.json` |

## Q103 promotion source (`q103-promotions/2026-12-27`, 2-R86)

Protocol 28 §15. The only promotion ledger: `data/claims/q103-promotions/2026-12-27.jsonl`
(1,066 rows, 2.0 MB, T5 curated for the batch's own statements). Three kinds of row:

* **promotion claim** — `promotes_to` on the placeholder subject (344: P103-1 301 + P103-2 43),
  anchored on the approved batch files (`docs/2-research/data/Q103-promotion-inventory.json`
  pointer `/pairs/<i>`; `Q103-promotion-decisions.json` pointer `/decisions/<i>`), qualifiers
  `batch`, `promotion_state: promoted`, `placeholder_resolution: superseded`.
* **re-anchored claim** — 361 (301 + 60): subject = target, same predicate/value, tier unchanged
  (T1 ×352 subcommand records, T7 ×9 tldr/carapace), `method: mapped`, licence/qualifiers kept +
  `promoted_from`/`promotion_target`/`promotion_batch`, record = the placeholder's own anchor with
  `promoted_from`/`promotion_batch` added (the claim's own content address).
* **tombstone row** — 361: the placeholder claim's *same* claim_id with `status:
  superseded_by(<re-anchored id>)` + qualifiers `superseded_by`/`promotion_batch`/`promoted_to`.
  The index row of the claim (status + file/offset/length) points at this row; its `source_id`,
  `release` and `tier` stay the claim's own (the claim keeps its provenance; the status record
  lives in the promotion ledger). The placeholder's line in its source file is untouched — the
  ledger stays append-only. A rebuild must apply the rows in release order (2026-12-27 last).

Closures write no claim (2-R83 §3.5; the placeholder claims stay `proposed`): rejected 5 +
adjudicated keep-proposed 2 (`not_applicable`), orphan 12,354 subjects / 14,134 claims
(`no_real_subject`), in-place 44,933 (`pending produce`, A1/A8). The outcome of every one of the
59,435 proposed claims is in `docs/2-research/data/Q103-promotion-outcomes.json`
(`promoted_detail` maps each promoted claim to its re-anchored id, target and batch).

```bash
python3 claims/migrate_promotions.py --dry-run   # plan only
python3 claims/migrate_promotions.py             # run (idempotent on claim_id: re-run adds 0)
python3 claims/migrate_promotions.py --validate  # + claims/validate.py summary into the run log
```

## Usage

```bash
python3 claims/cli.py stats
python3 claims/cli.py query --subject program:macos:ls --predicate has_option --limit 5
python3 claims/cli.py query --predicate satisfies --source capabilities --limit 10
python3 claims/cli.py query --subject 'doc:ubuntu:5:*' --regex --predicate belongs_to_level
python3 claims/cli.py validate
python3 claims/run_all.py            # full pipeline (≈11 min), rewrites the three CLAIMS-*.json
```

`python3 claims/cli.py add --source <id> --release <rel> --tier T5 file.jsonl` appends external
claims (protocol 28 §7 ingestion contract: adapter → mapper → validator → ledger).

T7 adapters: `python3 adapters/run.py all` (or one of `tldr|homebrew|nix|ubuntu-cnf|carapace|fig|debian-contents|ubuntu-contents|arch-files|appstream-dep11|sysctl-db|kconfig-db|udev-modules|nl2bash|cheat-sheets|navi-cheats|unixman`; add
`--ledger-docs` to also refresh `CLAIMS-{stats,validation}.json`) — see `adapters/README.md`.
