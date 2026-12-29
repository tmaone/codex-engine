# 2-R74 — Sub-command cards: schema v1.2, builder, both stores, ledger (protocol 23 §2.16)

| Field | Value |
|---|---|
| **Item** | Task 2-R74 (single) — implement the protocol 23 §2.16 amendment proposed in 2-R73: `subcommands[]` in the card schema (v1.2), the builder extension (cards + cardlib), both card stores rebuilt, the ledger migrator for sub-command subjects, report |
| **Status** | **complete** — schema v1.2; builder attaches `subcommands[]` for every family (baseline + development); both stores rebuilt (`data/cards` 12,877, `data/cards-development` 13,586), `check_cards.py` 26,463/26,463 valid, 0 invalid; **8,381 sub-command nodes** on **716 cards** (baseline 3,356 / 351 cards, development 5,025 / 365 cards), **65,371 sub-command options**; ledger: `has_subcommand` in the cards sources (+8,381 claims), new source `subcommands` 79,288 claims over 5,498 subjects, 0 validation errors, idempotent, parity 100 % |
| **Basis** | protocol `23` (§2.7 options, §2.16 amendment), `28` (§8 subject ids `program:<family>:<name>#<subcmd>`), `2-R73` (amendment + measured counts; git stress case), `2-R48`/`2-R61a-c` (sub-command captures, depth 1/2), `2-R44` (`helptext.parse_header`, label map), `2-R63` (ledger, parity), `2-R51` (capability layer) |
| **Artifacts** | `schemas/program-card.schema.json` (v1.2); `docs/3-implementation/23-program-card-expression-protocol.md` §2.14–2.16 header + §2.16 built block; `docs/2-research/data/program-surface/SUBCARDS-2R74.json` (counts, per family, git case, ledger, validation, parity); `SUBCARDS-2R74-check-cards.json` / `SUBCARDS-2R74-check-development.json` (`cards/check_cards.py --json` outputs); `claims/migrate_subcommands.py` |
| **Code** | `cards/cardlib.py` (`build_subcommands` + rendered-man/help readers, `G5_subcommands` per node, `SCHEMA_VERSION` 1.2), `cards/build_cards.py` (field record `fields/subcommands.json`, merged view, stats), `cards/check_cards.py` (v1.2 field checks + sub-command stats), `claims/migrate_cards.py` (sub-command vkey/qualifiers), `claims/migrate_subcommands.py` (new), `claims/parity.py` (`parity_subcommands`), `claims/run_all.py`, `claims/README.md`; `claims/migrate_capop.py` (method fix, §5) |
| **Date** | 2026-12-27 |

---

## 1. Verdict

**1. Sub-command cards are built, in both stores, for every family.** `subcommands[]` is now an
envelope field on every card (`{"value": [...], "provenance": {...}}`, protocol 23 §2.16):
one record per **captured sub-command node** — `name`, `short`, `options[]` in the §2.7 option
shape (forms, label, setting, arity, value kind, description, provenance), `depth` (1/2),
`parent`, `source` (`subhelp`), `confirmed` (G5 per node), `has_help`, `provenance`,
`confidence`, `field_provenance`. Cards without a capture keep `subcommands: []` with a
`pending` provenance (never null, never guessed). **8,381 nodes on 716 of the 26,463 cards**
(baseline 3,356 on 351; development 5,025 on 365), **65,371 options**; 6,855 nodes have an rc-0
help capture, 4,775 a `short`, 5,113 at least one option.

**2. Schema v1.2 is additive and backward compatible.** `schema_version` may be `1.0`, `1.1`,
`1.2` (cards and every provenance record); a 1.0/1.1 card without `subcommands` validates
unchanged; the pre-amendment inline `subcommands` prop (a bare doc-shaped array, required
`name`+`provenance`, emitted by no card) is replaced by `$defs/subcommandsField` →
`$defs/subcommand` whose `options[]` items are the existing `$defs/option`.

**3. The builder is deterministic and reuses the existing option logic.** A node's best rc-0
capture is chosen (deduplicated by content sha); help-shaped text is parsed with
`helptext.parse_help_text`, `man`-rendered text (`git sub --help` prints the man page) with a
new OPTIONS reader (`_parse_rendered_man_options`: header line at indent 3–12 starting with `-`,
description on the more-indented lines); `short` is the capture's tagline/first prose line or the
rendered man page's NAME line; labels and value kinds come from `labels.label_for`/`kind_for`
(short-label map and kind map unchanged); options are scoped to the node (dedupe per node).

**4. The ledger holds the sub-command subjects.** `claims/migrate_cards.py` now emits
`has_subcommand` for every node on the program subject (card parity unchanged: both stores
reconstruct 100 %). The new `claims/migrate_subcommands.py` writes the protocol 28 §8 subjects
`program:<family>:<name>#<subcmd>` (depth 2 `#<parent>/<child>`): **79,288 claims on 5,498
subjects** — `has_field` (subcommand_record) 8,381, `has_option` 65,371, `has_summary` 4,775,
`has_subcommand` 761 (depth-2 children) — 0 validation errors, 0 orphans, 0 new claims on a
second run.

**5. Global validation and the ledger-wide parity are clean.** `claims/validate.py` over the
whole ledger: **2,604,431 claims, 0 schema errors**, 214,361 anchor files (`sha_ok` 214,361,
`sha_bad` 0, missing 0), 0 option orphans, `claim_id` recomputed on all. Parity:
cards 12,877/12,877 and 13,586/13,586 reconstructed with 0 mismatches and equal counts
(subcommands 3,356 / 5,025 = `has_subcommand` claims; `parity_subcommands` counts_ok true).

---

## 2. Schema delta (`schemas/program-card.schema.json`, v1.1 → v1.2)

| Where | v1.1 | v1.2 |
|---|---|---|
| `title` / `description` | ProgramCard v1.1 | ProgramCard v1.2 (additive, §2.16, 2-R74) |
| `properties.schema_version.enum` | `1.0`, `1.1` | `1.0`, `1.1`, `1.2` |
| `$defs.provenance.schema_version.enum` | `1.0`, `1.1` | `1.0`, `1.1`, `1.2` |
| `properties.subcommands` | bare array, items `{name, label?, description?, provenance}` (`required: name, provenance`) — doc-discovered placeholder, no card emitted it | `$ref: #/$defs/subcommandsField` (envelope `{value, provenance}`) |
| `$defs.subcommandsField` | — | `allOf [field, {value: [subcommand]}]` |
| `$defs.subcommand` | — | `required: [name, short, options, depth, source, provenance]`; `short` `string|null`; `options` array of `$defs.option` (exact §2.7 shape: `id, forms[], label, setting, arity, description, provenance[, value, field_provenance, …]`); `depth` enum `1,2`; `parent` `string|null`; `source` enum `subhelp, completions`; optional `aliases[]`, `arguments[]`, `confirmed`, `has_help`, `confidence`, `field_provenance`; `additionalProperties: true` (extensible) |

Backward compatibility: 1.0 and 1.1 cards (no `subcommands` key) validate unchanged; every
pre-existing field definition is untouched. One deliberate break: a card that carried the old
bare-array `subcommands` would no longer validate — none did (2-R63: "subcommands 0 in both
stores"), and the new shape is the §2.16 one.

## 3. Builder (`cards/cardlib.py`, `cards/build_cards.py`)

- `cardlib.SCHEMA_VERSION = "1.2"`; `PARSERS["subcommands"] = "subcmd-card-v1"`;
  `GATE_FIELDS` gains `subcommands`; G7 checks each node's provenance too.
- `build_subcommands(card, ctx, name, snap_dir)` (called from `transform()` after
  `build_operating_surface`, before the gates):
  - nodes come from `<snap>/subcommands/subcommands.jsonl` (VM snapshots) or
    `<snap>/subcommands.jsonl` (macOS), grouped by `(program, path)` and loaded once per snapshot;
  - per node: the best rc-0 capture (file present, ≥ 20 chars, deduplicated by sha256, scored by
    parsed options then `short` then size); parsed by `_parse_sub_capture` —
    `helptext.parse_help_text` for help text, `_parse_rendered_man_options` + `_man_short` for a
    rendered man page (detected by the `NAME(1)` title line or `NAME`+`SYNOPSIS` headings);
  - `short`: tagline (unless a usage synopsis) → first prose line → NAME line for man text;
    `_usable_short` rejects usage fragments and bracket placeholders, `_strip_short_label` drops a
    leading `OVERVIEW:` label;
  - options: `_sub_option_item` → `{id, forms[], label, setting, arity, description[, value],
    provenance, field_provenance, label_basis, origin: "subhelp"}`; labels from
    `labels.label_for` (deduped per node), kinds from `labels.kind_for`; sources are the capture
    (`kind: "subhelp"`, file, sha256, line span);
  - `confirmed`: the node name occurs in the program's doc blob **plus every captured help form**
    of the program (the candidate list may come from a form other than `load_help()`'s pick); for
    depth 2 also in the depth-1 node's capture; `has_help` = an rc-0 capture with text existed;
  - nodes with no rc-0 help stay in the card as residue (`has_help: false`, `short: null`,
    `options: []`, confidence low, method `deduced` from the parent capture when confirmed, else
    `pending`);
  - `coverage.subhelp` becomes `{present, count, nodes: {depth1, depth2, with_help, with_short,
    with_options, options}}`; `build_stats` gets `n_subcommands*` and `n_subcommand_options`.
- `compute_gates`: `G5_subcommands = all(node.confirmed)` (was a constant `True`).
- `write_card`: `fields/subcommands.json` record + `card.json` key (`merged` view); `check_cards.py`
  requires the record from a v1.2 card and reports the sub-command counts per family.
- Top-level `options[]`, `positionals[]` and every other field are unchanged: baseline options
  152,036 and development 236,497 are the 2-R63/2-R68 numbers exactly.

## 4. Measured counts (both stores rebuilt with `--out`, validated with `cards/check_cards.py`)

| store | cards | valid | invalid | cards with subcommands | nodes | depth 1 | depth 2 | with rc-0 help | with short | with options | options | confirmed | unconfirmed | G5 pass cards |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| `data/cards` | 12,877 | 12,877 | 0 | 351 | 3,356 | 3,053 | 303 | 2,804 | 1,909 | 1,935 | 22,479 | 3,335 | 21 | 12,872 |
| `data/cards-development` | 13,586 | 13,586 | 0 | 365 | 5,025 | 4,567 | 458 | 4,051 | 2,866 | 3,178 | 42,892 | 3,928 | 1,097 | 13,571 |
| **total** | **26,463** | **26,463** | **0** | **716** | **8,381** | **7,620** | **761** | **6,855** | **4,775** | **5,113** | **65,371** | **7,263** | **1,118** | **26,443** |

Per family (nodes / options / cards with subcommands; sweep, in `SUBCARDS-2R74.json`):

| snapshot | baseline nodes (d1/d2) | baseline options | baseline cards | dev nodes (d1/d2) | dev options | dev cards |
|---|---|---|---|---|---|---|
| alpine-3.24 | 311 (300/11) | 1,204 | 10 | 476 (465/11) | 1,204 | 11 |
| arch | 349 (207/142) | 3,537 | 35 | 578 (410/168) | 6,210 | 39 |
| debian-13 | 190 (182/8) | 2,122 | 33 | 399 (391/8) | 5,453 | 39 |
| fedora-45 | 439 (362/77) | 4,136 | 39 | 706 (614/92) | 8,510 | 53 |
| gentoo | 118 (118/0) | 823 | 25 | 327 (312/15) | 3,384 | 28 |
| macos-27.3 | 462 (454/8) | 1,256 | 59 | 438 (386/52) | 1,263 | 39 |
| nixos-26.11 | 200 (185/15) | 2,849 | 23 | 370 (355/15) | 3,671 | 23 |
| opensuse-tumbleweed | 268 (245/23) | 1,484 | 35 | 445 (422/23) | 3,906 | 38 |
| ubuntu-26.04 | 1,019 (1,000/19) | 5,068 | 92 | 1,286 (1,212/74) | 9,291 | 95 |
| **sum** | **3,356 (3,053/303)** | **22,479** | **351** | **5,025 (4,567/458)** | **42,892** | **365** |

Node counts reproduce 2-R73 exactly for the baseline (3,356 = 3,053 + 303). For development 2-R73
quoted 4,587 nodes; the store holds **5,025** because the macOS development snapshot keeps its
captures at `<snap>/subcommands.jsonl` (root, not `subcommands/`) and was not in that count: 4,587
+ 438 macOS dev nodes. The builder reads both layouts, so the macOS dev cards carry subcommands
too (`macos-27.3` dev: 438 nodes, 39 cards).

**Captures vs cards.** 8,381 captured nodes (VM `subcommands.jsonl` + macOS root file) → 8,381
card nodes: nothing dropped, nothing invented. 1,526 nodes have no rc-0 capture text (552
baseline / 974 dev) and are kept as `has_help: false` residue; 3,606 nodes carry no `short`
(1,447 / 2,159) and 3,268 no options (1,421 / 1,847).

### 4.1 The `git` case (the stress case)

| family (development store) | nodes | d1 | d2 | options | short | with help | confirmed | G5 |
|---|---|---|---|---|---|---|---|---|
| alpine-3.24 | 165 | 165 | 0 | 0 | 2 | 8 | 29 | fail |
| arch | 208 | 182 | 26 | 2,633 | 156 | 180 | 79 | fail |
| debian-13 | 163 | 163 | 0 | 2,123 | 148 | 150 | 50 | fail |
| fedora-45 | 184 | 169 | 15 | 2,441 | 146 | 166 | 68 | fail |
| gentoo | 194 | 179 | 15 | 2,559 | 151 | 172 | 68 | fail |
| macos-27.3 | 172 | 172 | 0 | 0 | 0 | 0 | 43 | fail |
| nixos-26.11 | 178 | 178 | 0 | 860 | 5 | 159 | 85 | fail |
| opensuse-tumbleweed | 167 | 167 | 0 | 2,420 | 143 | 163 | 53 | fail |
| ubuntu-26.04 | 167 | 167 | 0 | 2,308 | 152 | 154 | 51 | fail |
| **sum** | **1,598** | **1,542** | **56** | **15,344** | **903** | **1,152** | **526** | 9/9 fail |

(baseline: only ubuntu 6 nodes / 86 options and nixos 8 / 38 — git is a development tool.)

- **The rendered-man reader carries the git load.** In debian/ubuntu/opensuse/arch/fedora/gentoo
  `git sub --help` prints the rendered man page: `git commit` on ubuntu dev gets 41 options with
  descriptions from `OPTIONS` (`-a, --all` "Automatically stage files…", `-p, --patch`, `-m,
  --message`, `-C, --reuse-message`, `-S, --gpg-sign`, …) and its `short` from the NAME line
  ("Record changes to the repository"). Per-family option maxima land on the plumbing commands
  (`diff-tree` / `rev-list` / `format-patch`, 95–105 options).
- **Three capture regimes produce very different cards, faithfully.** opensuse/ubuntu/debian/
  fedora/gentoo/arch → man pages (2,100–2,600 options, 143–156 shorts per family); nixos → `-h`
  usage lists (860 options, 5 shorts: usage lines are not descriptions, so `short` stays null);
  alpine (`git` shim: only 8 rc-0 captures, all usage-only) and macOS (`rc 128`, "not a git
  repository" for every form) → 0 options, 0 shorts, names only. No model, no guessing: the card
  reports what the capture gave.
- **G5 fails on the eight VM git cards because of the `git --list-cmds` seed.** 113–136 of
  163–208 names per family are plumbing/internal commands (`annotate`, `bugreport`,
  `check-ref-format`, `checkout--worker`, `credential-cache`, `merge-recursive-ours`, …) that
  appear neither in `git --help` nor in `git(1)` — the capture probed them from the seed list,
  and each confirmed name is in the parent capture. The nodes stay in the card with
  `confirmed: false` (1,072 unconfirmed git nodes) and G5 reports the failure; whether the seed
  list itself counts as confirmation is a protocol decision (see §7).
- Depth-2 git nodes (56) are few: only `git gui`-style captures expose a sub-sub-command list,
  and those candidates are noisy (`New`, `Start`, `Control` on arch) — kept as residue
  (`has_help: false`, `confirmed: false`).

### 4.2 Other G5 failures (every card with an unconfirmed node)

baseline: `arch netctl` (17 unconfirmed of 136), `udevadm` (`tpm2_id`, 4 families) — 5 cards.
development: the 9 git cards, `arch netctl` (17), `udevadm` (`tpm2_id`, 4 families), `macos
ssu-cli` (4 of 8) — 15 cards. Total 20 cards of 716 with subcommands fail G5; 26,443 of 26,463
cards pass.

## 5. Ledger (protocol 28 §8 subjects)

The cards changed (new field, `schema_version` 1.2 → new `card.json` sha), so the cards sources
were re-migrated against the rebuilt stores (old `cards` / `cards-development` sources dropped and
rewritten; `migrate_cards.py` unchanged in mapping):

| source | claims before | claims now | delta |
|---|---|---|---|
| `cards` | 369,151 | **372,507** | +3,356 `has_subcommand` (one per node, value = node record verbatim, qualifiers `name`/`depth`/`parent`, `vkey` = name) |
| `cards-development` | 461,979 | **467,004** | +5,025 `has_subcommand` |
| `subcommands` (new) | 0 | **79,288** | sub-command subjects, see below |

`claims/migrate_subcommands.py` (release 2026-12-26, T1, source `subcommands`, both stores,
qualifiers `store/frame/family/snapshot/tool/subcommand/depth/path`, anchor = the `card.json`
record + sha256 + pointer `subcommands.value[i]`):

| predicate | claims | subject | value |
|---|---|---|---|
| `has_field` (field `subcommand_record`) | 8,381 | `program:<family>:<name>#<subcmd>` | the node record minus `options` (name, short, depth, parent, source, confirmed, has_help, confidence, provenance) |
| `has_option` | 65,371 | same | the §2.7 option record verbatim (qualifiers label, forms, index) |
| `has_summary` | 4,775 | same | `short` (text), only where the capture gave one |
| `has_subcommand` | 761 | depth-1 node `#<parent>` | each depth-2 child node record verbatim |

- **5,498 distinct sub-command subjects** from 8,381 nodes: a subject is `(family, program, path)`
  and exists in both stores (baseline + development), each with its own anchored claims
  (qualifiers `store`/`frame`), the documented two-records-one-subject pattern.
- Subjects validate against the §8 grammar (`program:<family>:<name>#<subcmd>`, depth 2
  `#<parent>/<child>`; capture names contain no `:` or `/`, checked over all 1,649 distinct node
  tokens), subject class `program`.
- Idempotent: `migrate_subcommands.run("all")` and both `migrate_cards.run` re-runs add **0**
  claims (duplicates 79,288 / 372,507 / 467,004).
- `validate_new()` on the 79,288 claims: schema, predicate/vtype, subject grammar, anchor
  file+sha, `claim_id` recompute, duplicate ids, **0 errors**, **0 orphans** (every subject's leaf
  name is witnessed by a program-level `has_subcommand` claim).
- Queries now work: `python3 claims/cli.py query --subject program:debian:git#commit` → 1
  `has_summary` ("Record changes to the repository") + 39 `has_option` + 1 `has_field`
  (`subcommand_record`); `--predicate has_subcommand` on a depth-1 subject lists its depth-2
  children. (The family token is the card's short family — `program:debian:git`, not
  `debian-13`, same as every existing program subject.)

One adjacent defect surfaced by the ledger-wide validation and fixed here: 198 claims in
`capability-ops` (2-R73) used method `derived`, which is not in `claimlib.METHODS`; the two
`"derived"` literals in `claims/migrate_capop.py` are now `"mapped"` and the source was reset and
re-migrated (1,532 claims, 0 errors). `claims/run_all.py` now runs `migrate_subcommands` and
`parity_subcommands`.

## 6. Verification (commands run)

| check | result |
|---|---|
| `build_cards.py --snapshots all --out <staging>` (baseline) | 12,877 cards, 12,877 valid, 0 invalid, wall 617.7 s; log: every family `sub=` = capture nodes |
| `build_cards.py --include-dev --snapshots all --out <staging>` (dev) | 13,586 cards, 13,586 valid, 0 invalid, wall 804.6 s |
| `check_cards.py --root data/cards --json …` | 12,877/12,877 valid, options 152,036, `fields/subcommands.json` 12,877, G7 failures 0, `subcommands:` totals in §4 |
| `check_cards.py --root data/cards-development --json …` | 13,586/13,586 valid, options 236,497, `fields/subcommands.json` 13,586, G7 failures 0 |
| staged → live | built into a staging dir, verified, then swapped into `data/cards` and `data/cards-development` (the ultra card produce marathon was reading the old store; a directory rename keeps the read window to milliseconds instead of a 10-minute rewrite) |
| `claims/migrate_cards.py` + `migrate_subcommands.py` (via `ledger_r74.py`) | see §5; idempotence re-run adds 0 |
| `claims/validate.py` (whole ledger) | 2,604,431 claims, 0 schema errors, 214,361 anchor files sha-ok (0 bad, 0 missing), claim_id recomputed 2,604,431, 0 option orphans, no missing licence |
| `claims/parity.py --stores subcommands` | subjects 5,498 = 5,498, has_summary 4,775, has_option 65,371, has_subcommand (depth 2) 761, has_field 8,381, counts_ok true |
| `claims/parity.py` cards / cards-development | 12,877/12,877 and 13,586/13,586 reconstructed, 0 mismatch, counts_ok true (subcommands 3,356 / 5,025 = claims) |
| schema compat probe (v1.2 schema vs v1.1-shaped card, old bare-array shape, v1.2 card) | v1.1-shaped card valid (no `subcommands`), old bare-array rejected (as designed), v1.2 card valid |

No model, no VM, no container: Python + SQLite + JSON only; the llama-server of the produce
marathon was left running (the builds ran single-process alongside it).

## 7. What remains

1. **`short` is missing for 3,606 of 8,381 nodes** (1,447 baseline / 2,159 dev): usage-only
   captures (nixos git `-h`), dnf5-style `--help` without prose, and the no-help residue. The
   parent's command list (`harvest/subcmd_parse.extract_candidates` descriptions from
   `tool --help`) and the T7 carapace/fig completion descriptions (§2.16 "needs" item 4) are the
   two deterministic/ledger sources that could fill them; neither is used yet (the spec says
   `short` is the capture's own line).
2. **Options are missing for 3,268 nodes** (1,421 / 1,847), of which 1,526 have no rc-0 help at
   all (alpine git, macOS git, udevadm subcommands, depth-2 noise). Their cards are honest
   `[]` records. Improving them means a capture change (probe more forms or `help <sub>`), not a
   builder change.
3. **G5 is strict against the parent capture**: 1,118 unconfirmed nodes on 20 cards — 1,072 of
   them git plumbing names probed from `git --list-cmds`, the rest `udevadm tpm2_id`, `netctl`
   dbus/unit names, `ssu-cli`. Decision for the owner: does the capture's candidate list (the
   seed) confirm a name, or must the parent help/man text? Today the gate reports the failure and
   the node keeps `confirmed: false`.
4. **`aliases[]` and `arguments[]` are not emitted** (optional in §2.16): aliases are available
   from the parent help list ("install, in"), operands from the node's own SYNOPSIS — a small
   follow-up in `build_subcommands`.
5. **`helptext.parse_header` quirk (pre-existing, affects top-level options too)**: a single-dash
   attached form such as `-U<n>`, `-S[<key>]` is classified `style: "long"`, so the label falls on
   the letter (`u`, `s`) instead of the long form (`--unified`, `--gpg-sign`). Not fixed here;
   the fix belongs in `probes/graph/helptext.py` and would re-label both stores.
6. **Depth-2 candidate noise** (`git gui`-style captures yield names like `New`, `Start`,
   `Control`, `mat`): kept as residue nodes. A shape filter belongs in the capture's candidate
   extraction (`organize_subcommands.py`), not in the card builder.
7. **Not in this round**: lingual descriptions for sub-commands (protocol 26; the card-level
   produce is running on the 3,539 eligible program cards, unaffected), the capability link
   `via_subcommand → program:<fam>:<prog>#<sub>` (protocol 34), the schema example
   (`schemas/examples/`) for a card with subcommands, and a G5 report per family in the
   capability census.
8. **2-R73's development count (4,587 nodes) excludes the macOS dev snapshot** (438 nodes at the
   snapshot root); the corrected figure is 5,025 in `cards-development`.

## 8. Sources

- Protocol 23 §2.7, §2.16, §4.6 (gates); protocol 28 §8 (subject ids); protocol 34 §4.2
  (confirmation).
- `data/programs/*/subcommands/subcommands.jsonl`, `data/development/*/subcommands/subcommands.jsonl`,
  `data/{programs,development}/macos-27.3-*/subcommands.jsonl`; capture text under
  `programs/<name>/sub/<path>/<form>.{out,err,rc,txt}`.
- `schemas/program-card.schema.json` (v1.2); `cards/cardlib.py`, `cards/build_cards.py`,
  `cards/check_cards.py`; `probes/graph/{helptext,labels,roff}.py`.
- `claims/{migrate_cards,migrate_subcommands,parity,validate,run_all,claimlib}.py`.
- `docs/2-research/data/program-surface/SUBCARDS-2R74.json` (this round's numbers),
  `CAPOP-report-2R73.json`, `docs/2-research/2-R73-capability-accounting.md` §5.
