# 2-R39 — Curated short-label map (`R-IMPL-39`)

| Field | Value |
|---|---|
| **Item** | Phase 1.1 — the short-label map (F2's binding constraint, 2-R35 §5) |
| **Status** | done — map built, graph rebuilt with it, runtime answerability re-scored; 968 placeholders remain (2-R39 §6) |
| **Question** | Can the 33 % `short-<letter>` placeholder vocabulary of the F1 graph be replaced by curated labels from the program's own evidence, and what does that buy on the graph and on the 71-case runtime set? |
| **Basis** | F1 cards `data/graph/cards` (476 cards, 4,900 options, 4 snapshots: macOS 27.3 / Ubuntu 26.04 / Fedora 45 / Alpine 3.24), 2-R35 §5 gap numbers (1,630 placeholders, 665 proposals), `RUNTIME-set.jsonl` (71 cases), protocol 23 §2.7, protocol 24 |
| **Artifacts** | `labels/short-label-map.json` (1,358 entries), `labels/build_label_map.py`, `labels/README.md`; patched `probes/graph/labels.py` (label-map-v2, consults the map), `probes/graph/cardbuild.py` (passes the program), `probes/graph/build_cards.py` (Alpine snapshot under `data/container-extension/`); new `probes/graph/validate_label_map.py`; data `docs/2-research/data/program-surface/LABEL-validation.json`, `LABEL-summary.json` |
| **Feeds** | 2-R34 §6, 2-R35 §5/§7, protocol 23 Q7, protocol 24 §operation overlay |

## 1. Verdict

**The placeholder vocabulary is gone where the evidence exists and the map is now a repo artifact,
not a proposal list.** 943 evidence-backed program/letter entries (completion spec 16, man/help
pairing 661, same-program peer consensus 266) plus 415 low-confidence description-derived entries
form `labels/short-label-map.json`; the F2 rule's 12 conflicts are resolved by (a)/(b) evidence
(§5). Applying the evidence-backed tier to the F1 build: **placeholder labels 1,630 → 968** (661
options, 40.6 %, relabelled), **operations 1,758 → 1,594** (442 `short-*` operations → 250),
**real-label (operation, host) pairs resolved 3,007 → 3,679 (+672, +22.3 %)**, **unresolved gaps
2,964 → 2,031**, and the runtime set's case-level answerability **54/71 → 65/71 (91.5 %)** — all
11 `gap_short_form` cases resolve, the 2 `host_unsupported` and 4 `refuse` cases stay blocked. The
24-query battery shows no regression: 4 queries identical, 8 exact/resolver queries improved (more
hosts resolve, placeholder operation gone), 10 of 12 semantic queries keep the same top-1, the
other 2 change to an equal-or-better top-1 (`egrep`→`grep` same label; `ipcs human`→`du
human-readable`). Two findings bound the result: the map is **program-scoped, not global** — only
one letter (`-9` → `best`) is unanimous across every program that has it, and 52 letters collide
across programs (`-c` = changes / check / characters / context / count / read-clear); and the
description-derived tier is a **review queue, not graph input** — applying it would relabel 799
more options but created 229 operations whose only support was two hosts deriving the same string
by coincidence, so it is held back (`LABEL_MAP_APPLY_DERIVED=1` applies it).

## 2. The question

### 2.1 As posed

2-R35 §5.2: a host's `short-<letter>` option whose short form is shared with a peer host's
*labelled* option for the same program takes that label; 665 proposals (653 unanimous, 12
conflicts) unlock +674 real pairs and 65/71 answerable cases. 2-R35 §7: "curate the short-label
map from the 665 evidence-backed proposals". Protocol 23 §2.7: the label is the expanded
linguistic variable name, kebab-case, unique in the card, versioned.

### 2.2 Scope

In scope: a per-program map from letter → label with evidence and provenance; global `"*"` only
where unanimous; conflict resolution; application in the F1 label function; before/after
validation on the graph and the runtime set; macOS coverage. Out of scope: curating the 415
description-derived entries by hand; changing the operation-overlay logic; new runtime LLM runs.

## 3. Derivation rules

`labels/build_label_map.py` reads the F1 cards only (forms, label, description, per-option
provenance quotes); deterministic, no model, 0.2 s, idempotent (same sha256 on re-run).

| Tier | `evidence` | Rule | Confidence |
|---|---|---|---|
| a | `completion-spec` | the option's completions provenance quote pairs the short form with one of its long forms (zsh `_arguments` spec, fish `complete -s v -l verbose`). macOS completion files are upstream GNU documents (2-R28) and never count as (a). | high |
| b | `man-help-pairing` | the option's man/help quote names the short and a long form together (`-c bytes, --bytes=bytes`), and the quote is the option header or the record has a single short form. | high |
| c | `same-program-consensus` | a peer host's option for the same program carries the long form and the shared short form (the F2 rule), or the record pairs them without a quote. | medium |
| d | `description-derived` | nothing else: deterministic kebab label from the option description (first clause, parentheticals/quoted names/other options/paths removed, leading `if/when ...` clause dropped, leading `no/not/without` → `no-`, leading filler verbs dropped, ≤3 content words). Cross-references (`equivalent to -i`, `synonym for -y`, `same as -R`) are **not** labels and are skipped. | low, `needs_review: true` |

Rules that keep the map honest:

- **A record that bundles several short forms** (gzip `-#`, head `-n/-c` merged from a synopsis)
  only pairs a letter when a quote names that letter explicitly; otherwise the letter is dropped
  from that record. This is what removed the bogus `gzip -9 → fast` and `head -c → lines`
  candidates.
- **Conflicts**: completion-spec evidence restricts the field; otherwise one vote per host for
  the label whose long form its man/help header lists *first* after the short; a man/help vote
  outweighs a host that only had its own record label; ties break on alias mentions
  (`[alias: --utc]`), host count, then spelling.
- **`"*"`**: a letter enters `"*"` only when every program that has that letter (with evidence
  or as a placeholder) resolves to the same label. Lookup order in `labels.label_for()`:
  program entry → `"*"` entry → `short-<letter>`.
- **Application**: evidence-backed entries (a–c) are applied in `label_for()`; the basis string
  records the tier (`short-label-map:man-help-pairing`, …). Tier (d) is stored in the map for
  review but **not applied by default** (see §7).
- Case is preserved (`-R` ≠ `-r`). `label_basis` in the graph and cards distinguishes
  `form`, `override`, `short-label-map:<tier>`, `short-placeholder`.

## 4. Coverage — before / after

### 4.1 Map

| | value |
|---|---:|
| programs with entries / letters | 112 / 56 |
| evidence-backed entries (a–c) | **943** (completion-spec 16, man-help-pairing 661, same-program-consensus 266) |
| description-derived entries (d, `needs_review`) | **415** |
| confidence high / medium / low | 654 / 289 / 415 |
| conflicts resolved (program/letter) | 27 |
| global `"*"` entries | 1 (`-9` → `best`, gzip/gunzip/zcat) |
| letters whose label differs per program (`meta.collisions`) | 52 |
| placeholders with no usable description (no (d) entry) | 143 |

Collisions are the norm, not the exception: `-c` = `changes` (chgrp/chmod/chown), `check`
(cksum), `characters` (cut), `context` (diff), `count` (grep), `read-clear` (dmesg), `total`
(du); `-v` = `verbose` (cp, chgrp, …), `invert-match` (grep), `print-version` (cmp), `debug-output`
(env), `show-nonprinting` (cat); `-r` = `reverse-order` (ls), `recursive` (grep), `rename` (cpio),
`reference` (date), `relative` (ln).

### 4.2 Placeholder labels per host

| host | placeholders before | after | resolved (evidence) |
|---|---:|---:|---:|
| alpine-3.24 (busybox) | 398 | 61 | 337 (man/help 288, completion 8, consensus 41) |
| macos-27.3 (BSD) | 716 | 400 | 316 (man/help 252, completion 2, consensus 62) |
| fedora-45 (GNU) | 266 | 261 | 5 |
| ubuntu-26.04 (uutils/GNU) | 250 | 246 | 4 |
| **total** | **1,630** | **968** | **661** |

### 4.3 Graph (`data/graph/graph.db`, 476 cards)

| metric | before | after | change |
|---|---:|---:|---:|
| option labels `short-<letter>` | 1,630 | **968** | −662 (−40.6 %) |
| option labels from the map (completion / man-help / consensus) | 0 | 10 / 546 / 106 | +662 |
| operations total | 1,758 | 1,594 | −164 |
| operations with real labels / `short-*` | 1,316 / 442 | 1,344 / 250 | +28 / −192 |
| (operation, host) pairs present | 7,032 | 6,376 | −656 |
| **resolved pairs, real labels** | **3,007** | **3,679** | **+672 (+22.3 %)** |
| resolved pairs, placeholder labels | 1,061 | 666 | −395 |
| resolved pairs, total | 4,068 | 4,345 | +277 |
| **unresolved pairs (gap)** | **2,964** | **2,031** | **−933** |
| — gap on real-label operations | — | 1,697 | |
| — gap on `short-*` operations | — | 334 | |
| nodes / edges | 9,984 / 20,410 | 9,820 / 21,133 | −164 / +723 |
| `resolves_to` / `equivalent_to` edges | 4,068 / 2,310 | 4,345 / 2,751 | +277 / +441 |
| gates G1–G4, G8 | pass | pass | unchanged |

Real-label resolved pairs 3,679 vs the F2 projection 3,681 (+674): the 2-pair difference is
two proposals that were artifacts of bundled-short records (dropped by the bundling rule).
`present` falls because 192 placeholder operations collapse into real ones (e.g. `sort` 31 → 30
operations).

### 4.4 Runtime answerability (case-level check, no LLM)

The 2-R35 check: a case is answerable when its gold status is `ok`, or — for `gap_short_form`
cases — when the host's option for the case's shared short form resolves to the gold operation
label. Re-run against the rebuilt graph:

| | before | after |
|---|---:|---:|
| answerable | 54/71 (76.1 %) | **65/71 (91.5 %)** |
| `gap_short_form` blocked | 11 | **0** |
| `host_unsupported` blocked | 2 | 2 |
| `refuse` by design | 4 | 4 |

All 11 gap cases now resolve: H03 sort `-g`→general-numeric-sort, H04 ls `-a`→all, H05 tar
`-c`→create, H06 wc `-l`→lines, H07 sort `-r`→reverse-order, H08 grep `-v`→invert-match, H09 cp
`-R`→recursive, H10 tail `-n`→lines, H11 grep `-n`→line-number, H12 ls `-R`→recursive, H13 wc
`-w`→words.

### 4.5 Query battery (24 queries, `data/graph/battery.json`)

| class | n | same | changed |
|---|---:|---:|---|
| exact / resolver (Q1–Q12) | 12 | 4 (Q2, Q6, Q7, Q11) | 8 improved |
| semantic (S1–S6, aggregate + option units) | 12 | 0 | 10 top-1 unchanged; 2 top-1 changed to equal-or-better |

- Q1 `verbose` now lists alpine hosts too; Q3 `sort general-numeric-sort` resolves on alpine
  (`-g`); Q4 `sort output-file` resolves on alpine (`-o out.txt`); Q5 `sort` operations 31 → 30
  (placeholder operation gone); Q8 pattern gains `sort@alpine` and `time@macos`; Q9 `tar` on macOS
  now shows the BSD short-only options with names (`-r` append, …); Q10 `sort reverse-order`
  resolves on alpine (`-r`); Q12 `sort check` resolves on alpine (`-c`).
- Semantic: top-1 `(program, label)` unchanged on 10/12; S3 top-1 moves `egrep invert-match` →
  `grep invert-match` (same label, 5/5 top-5 overlap); S4 top-1 moves `ipcs human` → `du
  human-readable` (the better answer for "human readable file sizes"). The remaining rank churn
  is re-embedding of option-unit text (labels now appear in the unit text).

## 5. Conflicts resolved

The F2 rule's 12 host-level conflicts (665 proposals, 653 unanimous) and their resolutions
(`meta.f2_conflicts_resolved`):

| program | host | short | forms | candidates | → resolved | basis |
|---|---|---|---|---|---|---|
| date | alpine, macos | `-u` | -u | utc 1, universal 1 | **utc** | man `-u, --utc, --universal` lists utc first; Ubuntu help `[alias: --utc]` |
| cmp | alpine | `-s` | -s | quiet 2, silent 1 | **quiet** | GNU man `-s, --quiet, --silent` vs BSD `-s, --silent, --quiet`; 2 hosts to 1 |
| cp | alpine | `short-l-2` | -l, -s | link 2, symbolic-link 2 | **-l→link, -s→symbolic-link** | record bundles two shorts; split per letter (GNU `--link`, `--symbolic-link`) |
| head | alpine | `-c` | -c | bytes 3, lines 1 | **bytes** | man `-c bytes, --bytes=bytes`; the macOS `lines` candidate merged -c from the synopsis |
| grep | alpine | `short-r-2` | -R | dereference-recursive 2, recursive 1 | **dereference-recursive** | GNU man `-R, --dereference-recursive`; alpine help "Recurse and dereference symlinks" |
| tar | alpine | `-C` | -C | directory 2, cd 1 | **directory** | GNU man `-C, --directory=DIR`; alpine help "Change to DIR" |
| tar | alpine | `-m` | -m | touch 2, modification-time 1 | **touch** | GNU man `-m, --touch`; alpine help "Don't restore mtime" |
| tar | alpine | `short-z-2` | -z | gzip 2, gunzip 1 | **gzip** | GNU man `-z, --gzip, --gunzip`; alpine help "gzip" |
| tar | alpine | `-J` | -J | xz 3, gunzip 1 | **xz** | man `-J, --xz` on 3 hosts; alpine help "xz" |
| tar | alpine | `short-j-2` | -j | bzip2 2, bzip 1, gunzip 1 | **bzip2** | GNU man `-j, --bzip2`; alpine help "bzip2" |
| seq | alpine | `-w` | -w | equal-width 2, fixed-width 1 | **equal-width** | GNU man `-w, --equal-width`; BSD `--fixed-width` is the lone variant |

The map records 27 resolved program/letter conflicts in total — the 11 distinct F2 conflicts
above plus 16 more where no placeholder host was involved or F2 saw one candidate only
(`base64 -i` ignore-garbage vs input, `grep/egrep/fgrep -Z` zero-terminated vs decompress,
`grep/egrep/fgrep -R`, `md5sum/sha*sum -t` text vs time-trial, `sort -C` check vs check-silent,
`tar -B -L -P -U -b -n -p -w`, `tar -j`, `date -u`). Each records candidates, chosen label, rule
and vote counts in `meta.conflicts_resolved`.

## 6. macOS and the remaining placeholders

**The map covers the BSD short-only options that have a same-program peer with a long form, and
the labels are right where checked**: `cp -R` → recursive, `ls -R` → recursive, `ls -A` →
almost-all, `tar -c/-x/-r` → create/extract/append, `wc -l/-w/-c` → lines/words/bytes, `grep -v`
→ invert-match, `date -u` → utc, `date -r` → reference, `df -h` → human-readable, `chmod -R` /
`chown -R` / `chgrp -R` → recursive, `ls -l` → long. macOS placeholders fall **716 → 400** (316
resolved: 252 man/help, 62 consensus, 2 completion). The 62 consensus ones are the risk set
(GNU/BSD letter collisions): they are the entries to review first if a macOS-specific error shows
up (e.g. `more -h` → print-help comes from GNU peers, not the BSD man page).

What the map does **not** cover on macOS is the class of options that have **no long form on any
host** — `find -H/-L/-P`, `chgrp -H/-L/-P`, `touch -a/-m`, `sed -E/-i`, `du -k`, `df -k`,
`fsck -f/-l/-p/-q/-y/-n`, `nslookup -o/-t/-i/-n`. There is no pairing evidence for them anywhere;
they need a next-round rule (description consensus across hosts, or a curated table).

**Top remaining placeholders** (968 total: macOS 400, fedora 261, ubuntu 246, alpine 61; by
program: lsof 111, fsck 58, ls 54, od 51, test 43, `[` 42, man 35, awk 31, more 30, cp 20). The
top-30 by host coverage (exact rows in `LABEL-summary.json` → `remaining.top30`) is five
short-only-in-every-implementation groups, each present on all four hosts:

| # | program | letter | forms | hosts | description (alpine / GNU / macOS) |
|---:|---|---|---|---|---|
| 1–4 | cat | `short-e` | -e | alpine, fedora, ubuntu, macos | "…and end lines with $" / "equivalent to -vE" / "display a dollar sign at end of line" |
| 5–8 | cat | `short-t` | -t | alpine, fedora, ubuntu, macos | "…and tabs as ^I" / "equivalent to -vT" / "display tab characters as ^I" |
| 9–12 | chgrp | `short-h` | -H | alpine, fedora, ubuntu, macos | "Traverse symlinks on command line only" / "if a command line argument is a symlink to a directory, traverse it" / "symbolic links on the command line are followed" |
| 13–16 | chgrp | `short-l` | -L | alpine, fedora, ubuntu, macos | "Traverse all symlinks to directories" / "traverse every symbolic link to a directory encountered" / "all symbolic links are followed" |
| 17–20 | chgrp | `short-p` | -P | alpine, fedora, ubuntu, macos | "Don't traverse symlinks (default)" / "do not traverse any symbolic links" / "no symbolic links are followed" |
| 21–24 | comm | `short-1` | -1 | alpine, fedora, ubuntu, macos | "Suppress lines unique to FILE1" / "suppress column 1 (lines unique to FILE1)" / "Suppress printing of column 1, lines only in file1" |
| 25–28 | comm | `short-2` | -2 | alpine, fedora, ubuntu, macos | "Suppress lines unique to FILE2" / "suppress column 2 (lines unique to FILE2)" / "column 2, lines only in file2" |
| 29–30 | comm | `short-3` | -3 | alpine, fedora, ubuntu, macos | "Suppress lines common to both files" / "suppress column 3 (lines common to both)" |

The same pattern repeats below the top-30 (find/chown `-H/-L/-P`, touch `-a/-m`, test/`[`
`-r/-w/-x`, od `-a/-c/-x`, du/df `-k`, sed `-E`, ls `-1`, cat `-b/-s/-v`, wc `-m`) — short-only
in GNU and BSD alike, so there is no long-form pairing to copy anywhere. On macOS the largest
remaining groups are `nslookup -o/-t/-i/-n`, `fsck -f/-l/-r/-p/-q/-y/-n`, and the `egrep`/`fgrep`
aliases (`-I -O -p -S -u -y`).

Next round, in order: (i) a **same-letter cross-host description-consensus rule** (all four
hosts agree semantically → adopt one kebab label, e.g. chgrp/find `-H/-L/-P`, touch `-a/-m`,
comm `-1/-2/-3`, od `-a/-c/-x`, test `-r/-w/-x`) — this covers most of the top-30; (ii) an
**alias rule** for descriptions that are pure cross-references (`cat -e` "equivalent to -vE",
`grep -y` "equivalent to -i"); (iii) review the 415 description-derived entries.

## 7. Limits

- **Program-scoped, not global.** Only `-9` → `best` is unanimous across every program that has
  the letter; 52 letters differ per program. A global default map would mislabel (e.g. `-1` is
  `fast` in gzip but one-per-line in ls/comm and broadcast in kill), which is why `"*"` is
  restricted and mostly empty.
- **A per-program map cannot be right for both implementations when the same letter means
  different things across hosts** (`grep -Z` zero-terminated on GNU vs decompress on macOS,
  `tar -m` touch vs modification-time). The map records the majority/evidence label; the
  minority host keeps its own real label (it is not a placeholder), so the graph is not harmed,
  but a placeholder on a minority-implementation host would inherit the majority label.
- **Evidence coverage.** 968 placeholders (59 % of the original 1,630) have no (a)–(c) evidence:
  they are options that are short-only on every host that has them. The 415 description-derived
  entries are low-confidence guesses; they are **not** applied to the graph by default. Applying
  them (`LABEL_MAP_APPLY_DERIVED=1`) gives placeholders 170, but 229 operations would be formed
  only from description-derived labels (two hosts deriving the same string by coincidence, e.g.
  `test -r` and `[ -r` both → `exists-read-permission`) — rejected as graph input.
- **Consensus entries can import the wrong implementation's name** on BSD (62 macOS options are
  labelled from GNU peers; `more -h` → print-help is the clearest suspect). These are flagged
  `confidence: medium` and listed in the map's sources (peer host, forms, quote).
- **The map's conflict rule is deterministic but heuristic** (first long form in the man header).
  It reproduces the F2 conflicts correctly, but a man page that lists the options in a different
  order would flip a tie.
- **Battery semantic queries were re-embedded** (option-unit text changed); 2 of 12 top-1s moved,
  both to equal-or-better answers, but this is a retrieval re-rank, not a controlled comparison.
- **Runtime answerability is the case-level check only** (no LLM re-run): the 65/71 says the
  label now resolves; it does not re-measure the 2B's end-to-end rate.

## 8. Files

| File | Change |
|---|---|
| `labels/short-label-map.json` | new — the map (1,358 entries + `meta`) |
| `labels/build_label_map.py` | new — deterministic builder |
| `labels/README.md` | new — entry shape, evidence order, rebuild/validate commands |
| `probes/graph/labels.py` | label-map-v2: loads the map, `label_for(forms, program)` consults program → `"*"` → placeholder; tier (d) off by default |
| `probes/graph/cardbuild.py` | passes `program=name` to `labels.label_for` |
| `probes/graph/build_cards.py` | snapshot discovery also scans `data/container-extension/` (Alpine snapshot) |
| `probes/graph/validate_label_map.py` | new — before/after graph, runtime check, battery diff, remaining top-30 → `LABEL-validation.json`, `LABEL-summary.json` |
| `docs/2-research/data/program-surface/LABEL-validation.json` | new — full validation record |
| `docs/2-research/data/program-surface/LABEL-summary.json` | new — map summary, conflicts, collisions, remaining top-30 |
| `docs/2-research/2-R39-label-map.md` | this report |