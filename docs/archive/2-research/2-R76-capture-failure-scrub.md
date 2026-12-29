# 2-R76 — Capture-failure scrub: the `timeout … dumped core` text out of the card stores, both stores rebuilt, ledger and census refreshed

| Field | Value |
|---|---|
| **Item** | Task 2-R76 (single) — data-quality fix for 2-R75 §6 finding 1: quantify the capture-failure pollution, scrub it, re-derive from clean sources, prevent recurrence in the capture scripts, rebuild + re-migrate, report the census effect |
| **Status** | **complete** — **4,381 cards** carried the harness message (1,729 `data/cards` + 2,652 `data/cards-development`; arch 637/800, fedora 654/1,312, opensuse 438/540) in 3 fields each (synopsis, description, usage; 6 string paths); docs stores clean; **13,143 ledger claims** derived from it (5,187 + 7,956: `has_summary`, `has_description`, `has_usage`); fixed at parse level (`helptext`), flagged, both stores rebuilt (**26,463/26,463 valid**, 0 invalid, aggregate stats identical to 2-R74), capture scripts hardened; ledger reset + re-migrated (2,612,947 claims, 0 errors, 0 anchors bad, parity 100 %, idempotent); census: no-verb phrases **12,886 → 8,500 (−4,386)**, mapped **10,135 → 10,136**, residue **6,746 → 6,745** |
| **Basis** | 2-R75 §6 finding 1 (`2-R75-capability-census.md`), 2-R74 (schema v1.2, builder, both stores), protocol `22` §4 item 4 (help capture), `23` §2.2/§4.2 (synopsis sources, doc bundle), `28` (ledger), `34` (census) |
| **Artifacts** | `docs/2-research/data/program-surface/CAPSCRUB-2R76.json`; `CAPSCRUB-2R76-check-cards.json` / `CAPSCRUB-2R76-check-development.json`; `CAPCENSUS-programs.json` + `CAPCENSUS-report-2R75.json` re-run |
| **Code** | `probes/graph/helptext.py` (`capture_failure`, `failed_captures`, guard in `parse_help_text`/`load_help`, `_rc` parses `"N form"`), `probes/graph/cardbuild.py` (`build_stats.help_capture_failed`), `cards/build_cards.py` (review note / flag), `cards/cardlib.py` (subhelp guard); harvest: `in_container.sh`, `probe_subcommands.sh`, `harvest_macos.py`, `subcommands_macos.py`; protocols 22 §4, 23 §2.2/§4.2 |
| **Date** | 2026-12-27 |

---

## 1. Verdict

**1. The pollution is one signature in three fields of 4,381 cards.** The exact text is the
coreutils `timeout` diagnostic `timeout: the monitored command dumped core`. In both card stores it
appears only in `synopsis.value.text`, `synopsis.value.sentences[].text`,
`synopsis.value.sentences[].sources[].quote`, `description.value.text`,
`description.value.sentences[].text` and `usage.value.text` — three fields per card (6 string
paths). No option label/description, no sub-command `short`/option, no `inputs`/`outputs`/`outcome`
carries it. No standalone `Segmentation fault` / `Aborted` / `Killed` capture exists in the stores
("aborted", "killed", "core dumped" occur only in legitimate man prose: `mcheck`, `wait`,
`coredumpctl`, `systemd-analyze`).

**2. Cause.** In the help sweep (`harvest/in_container.sh`: `timeout -k 2 1 <prog> <form>`) the
probed program died from a core-dumping signal — rc 132 SIGILL (majority), 139 SIGSEGV, 134
SIGABRT, 153 SIGXFSZ — and `timeout(1)` wrote its message to `help/<n>.err` while `<n>.out` stayed
empty. The organiser keeps both streams, `helptext.load_help()` accepted any `.err` ≥ 20 chars,
so the message was parsed as the program's help prose. These are programs with no man page,
whatis entry or package description (`lib*.so*`, libexec helpers, binfmt/script wrappers).

**3. Docs and ledger.** `data/docs` (72,742 records) and `data/docs-development` (102,223) contain
**0** records with the signature; the `docs` / `docs-development` ledger sources **0** claims. The
ledger had **13,143 claims** derived from the values: `cards` 5,187 and `cards-development` 7,956
(1,729 × 3 and 2,652 × 3: `has_summary`, `has_description`, `has_usage`). `subcommands` (79,288)
and `capability-census` (8,514) hold **0** claims carrying the text (the census listed the phrase
only as its top `unparsed` entry, 4,381 occurrences).

**4. Fix is at parse level, not in the card files.** `helptext.capture_failure()` rejects a
1–3-line capture that is only the failure message; `load_help()` and `parse_help_text()` skip it
(and a stderr capture from a timed-out probe, rc 124). The builder then derives from the clean
channels only (whatis / package summary / man NAME + DESCRIPTION): **51 cards** (34 baseline, 17
development) gained a clean man/whatis synopsis; the 4,381 target cards have no clean channel and
stay **empty `pending`** with `build_stats.help_capture_failed` (count of failed forms) and a
review note on `synopsis`, `description`, `usage`. Never again the message as description.

**5. Prevention is in every capture script.** The failure signatures and rc 124 are detected at
capture time; the capture is stored empty with a `<n>.failed` marker (`in_container.sh`,
`probe_subcommands.sh`, `harvest_macos.py`, `subcommands_macos.py`; the VM sweep runs
`in_container.sh`). Raw snapshots are untouched (no re-harvest).

**6. Rebuild, ledger, census.** Both stores rebuilt from the same raw data: **12,877 + 13,586
cards, 26,463/26,463 valid, 0 invalid**; per-family option/env/config/sub-command/G8 counts are
identical to the 2-R74 build (only the failed-capture cards changed). Ledger sources reset and
re-migrated (`cards`, `cards-development`, `subcommands`, then `capability-census`); whole-ledger
validation 2,612,947 claims, 0 errors, 214,363 anchors sha-ok, 0 orphans; parity 100 %. Census
re-run: 29,767 → **25,381** phrases, no-verb 12,886 → **8,500**, mapped 10,135 → **10,136**
(`xcdiagnose` macos → `create-file`), residue 6,746 → **6,745**, 382 pairs unchanged.

---

## 2. Pollution quantified (before)

| store | cards | polluted cards | arch | fedora | opensuse | fields per card |
|---|---|---|---|---|---|---|
| `data/cards` | 12,877 | **1,729** (13.4 %) | 637 | 654 | 438 | 3 (6 string paths) |
| `data/cards-development` | 13,586 | **2,652** (19.5 %) | 800 | 1,312 | 540 | 3 (6 string paths) |
| **total** | 26,463 | **4,381** | 1,437 | 1,966 | 978 | 26,286 strings / 13,143 ledger claims |

| field path | `data/cards` | `data/cards-development` |
|---|---|---|
| `synopsis.value.text` | 1,729 | 2,652 |
| `synopsis.value.sentences[].text` | 1,729 | 2,652 |
| `synopsis.value.sentences[].sources[].quote` | 1,729 | 2,652 |
| `description.value.text` | 1,729 | 2,652 |
| `description.value.sentences[].text` | 1,729 | 2,652 |
| `usage.value.text` | 1,729 | 2,652 |

Capture source (raw snapshots, `.err` only, the message text): `data/programs` — arch 649 programs
/ 6,430 files, fedora 665 / 6,575, opensuse 447 / 4,438, nixos 7 / 30; `data/development` — arch
813 / 8,061, fedora 1,327 / 13,169, opensuse 550 / 5,468, nixos 7 / 31. rc: 132 dominates
(arch 6,410, fedora 6,360, opensuse 4,400 in baseline), then 139, 153, 134, 124. The excess over
the polluted-card count are programs whose *other* form gave real help (only the count is flagged)
or that have a man page.

Other signatures checked and absent as captures: `Segmentation fault`, `Aborted`, `Killed`,
`Illegal instruction`, `Floating point exception` as whole help texts (0 cards, 0 captures beyond
the `dumped core` message); `timed out` only in man prose (systemd-analyze, timeout options).

## 3. The fix

- **`probes/graph/helptext.py`** — `FAILURE_LINE` / `capture_failure(text)`: true when a capture
  is 1–3 lines consisting only of the harness message (case-insensitive; includes
  `(core dumped)`). `parse_help_text()` returns an empty parse with `capture_failed: True`;
  `load_help()` skips such files and a `.err` capture from a timed-out probe (rc 124);
  `failed_captures(prog_dir)` lists the failed forms for the flag; `_rc()` now parses the
  organiser's `"132 --help"` rc file (it returned `None` before, so rc was never read).
  **rc ≥ 125 is deliberately not a criterion**: iproute2 tools print usage to stderr and exit 255;
  a first draft using rc ≥ 124 wrongly dropped ~1,000 legitimate usage captures (macOS net tools,
  bridge/rtmon/nstat) and was narrowed before the rebuild — verified by comparing the 2-R74 and
  new build lines (identical option counts).
- **`probes/graph/cardbuild.py`** — sets `build_stats.help_capture_failed = <failed forms>` when
  any capture failed (0 omitted); `cards/build_cards.py` appends the review note
  `help capture failed (timeout/core-dump signature, 2-R76): no usable help text; field left at its
  clean-source value only` to `synopsis`, `description`, `usage` when no usable help remains.
- **`cards/cardlib.py`** — `build_subcommands` skips a `subhelp` capture that is a failure message
  (defence in depth; today no sub-command capture carries it and node selection already requires
  rc 0).
- **Re-derivation order** is unchanged and clean-only: whatis / own-package summary → man NAME +
  first DESCRIPTION sentence → clean help prose (another form, 380 + 849 cards keep help this way)
  → empty `pending` + flag. 51 cards (34 + 17) now take man/whatis synopses; the rest are empty.

## 4. Prevention (capture level, for future harvests)

| script | guard |
|---|---|
| `harvest/in_container.sh` (`help_loop`) | after the probe: `rc == 124` or `.out`/`.err` matches the failure text → both streams emptied, `<i>.failed` marker, `rc` kept |
| `harvest/vm/in_vm_capture.sh` | no own capture loop — runs `in_container.sh` (guard applies unchanged) |
| `harvest/probe_subcommands.sh` (`run_task`) | same guard for sub-command captures (`<fid>.failed`) |
| `harvest/harvest_macos.py` (`probe_program`) | `capture_failed(rc, out, err)` → empty capture + `<i>.failed` |
| `harvest/subcommands_macos.py` (`probe_argv_set`) | same guard |

Signatures: `timeout: the monitored command dumped core`, `Segmentation fault`, `Aborted`,
`Killed`, `Illegal instruction`, `Floating point exception` (line start, ≤ 3 lines) and
`dumped core`; rc 124 only. Tested in `sh` (rc 132, text, `(core dumped)`, clean) and Python.
VM snapshots are already captured — nothing re-harvested; the stores were repaired by rebuilding
from the same raw data.

## 5. Rebuild + verification

| check | result |
|---|---|
| `cards/build_cards.py --snapshots all --out data/cards` | 12,877 valid / 0 invalid, 630 s; per-family lines identical to 2-R74 |
| `cards/build_cards.py --snapshots all --include-dev --out data/cards-development` | 13,586 valid / 0 invalid, 798 s; identical to 2-R74 |
| `cards/check_cards.py` both stores | 12,877/12,877 and 13,586/13,586 valid, invalid 0, G7 failures `{}`, schema valid |
| signature scan after | 0 cards, 0 strings in both stores (5 cards mention "core dumped" in clean man text: wait, coredumpctl …) |
| flagged | 2,165 baseline + 3,533 development = 5,698 cards with ≥1 failed form; 1,229 keep help from another form; 4,469 have no usable help: 51 clean-source synopsis, **4,418 empty pending** (`synopsis.provenance.method = pending`, `build_stats.help_capture_failed`, review note on the 3 fields) |
| empty synopsis | 2,494 + 3,363 (was 1,471 total) → the 4,386-phrase drop seen in the census |

## 6. Ledger

Card anchors changed (card.json sha256), so the card-anchored sources were reset and re-migrated
(`claimlib` content-addressed ids; no supersede path). Re-migration of the two card sources is
byte-count-stable: 372,507 and 467,004 claims (3 per card; the scrubbed fields are `proposed`
claims with empty values, as for every pending placeholder).

| source | before | after | note |
|---|---|---|---|
| `cards` | 372,507 | 372,507 | 5,187 polluted claims gone (anchors/sha changed) |
| `cards-development` | 467,004 | 467,004 | 7,956 polluted claims gone |
| `subcommands` | 79,288 | 79,288 | card anchors refreshed; counts identical (8,381 nodes / 65,371 options / 4,775 shorts) |
| `capability-census` | 8,514 | **8,516** | re-run of the census + `migrate_capcensus --reset` (+2 claims: new member) |
| **ledger total** | 2,612,945 | **2,612,947** | status: active 2,549,054, proposed 59,435, conflict 4,458 |

- Idempotence: second run of `migrate_cards` (both) and `migrate_subcommands` adds **0**
  (duplicates 372,507 / 467,004 / 79,288).
- `migrate_subcommands.validate_new`: 0 errors, 0 orphans. Parity: cards 12,877/12,877 and
  13,586/13,586 reconstructed, mismatch 0, counts_ok true; subcommands counts_ok **true**.
- `claims/validate.py` (whole ledger): **2,612,947 claims, 0 errors, claim_id recomputed on all,
  214,363 anchor files sha-ok (0 bad, 0 missing), 0 option orphans**.
- Polluted claim scan after: 0 in `cards`, `cards-development`, `subcommands`, `docs`,
  `docs-development`, `capability-census`.

## 7. Census effect (2-R75 numbers, re-computed)

`probes/capabilities/capcensus_programs.py` over the re-migrated ledger (14 s):

| census item | 2-R75 | 2-R76 | delta |
|---|---|---|---|
| phrases read | 29,767 | **25,381** | −4,386 |
| sub-command shorts / synopsis lines | 4,775 / 24,992 | 4,775 / 20,606 | −4,386 |
| candidates extracted (distinct pairs) | 16,881 (471) | 16,881 (471) | 0 |
| **no-verb phrases** | 12,886 | **8,500** | **−4,386** |
| designed classes / pairs owned | 53 / 89 | 53 / 89 | 0 |
| **mapped candidates** | 10,135 (60.0 %) | **10,136** (60.0 %) | +1 |
| **residue occurrences / pairs** | 6,746 (40.0 %) / 382 | **6,745** (40.0 %) / 382 | −1 |
| member program@family / programs | 5,094 / 1,792 | **5,095 / 1,793** | +1 / +1 |
| phrase coverage | 34.0 % | **39.9 %** | +5.9 pp |
| levels | L1 4,020 · L2 1,074 · L0 19 | L1 4,021 · L2 1,074 · L0 19 | +1 |
| top unparsed phrase | `timeout: the monitored command dumped core.` 4,381 | gone (next: loginctl tagline 180) | — |

The 4,381 polluted phrases were all unparsed (no verb) → they inflate only the universe and the
no-verb count. The single new mapped candidate is `xcdiagnose` (macos → `capability:create-file`)
from a man-derived synopsis (one of the 51 re-derived cards). Top residue pairs are unchanged
(`list:unspecified` 374, `check:file` 306, `create:unspecified` 233 …). `CAPCENSUS-system.json`
and `CAPCENSUS-plan-2R75.json` are untouched (system landscape independent; plan reads subject
names, which are unchanged). `CAPCENSUS-programs.json` keeps its `capcensus-programs/1` schema and
`round` label; its `generated_at` (`2026-12-27T02:50:59Z`) marks the 2-R76 re-run.
`xcdiagnose`'s class counts and `CAPCENSUS-report-2R75.json` were rewritten by the migrator.

## 8. Notes / limits

- Out of scope, left as-is (pre-existing, reported in 2-R75 as residue): 10 cards whose synopsis is
  busybox's `No help available.`, 227 baseline / 169 development descriptions that are busybox
  multi-call header text, and the ~1,000 cards whose "help" is ordinary stderr noise from a
  non-failing probe (`shopt: not found`, `This binary is not designed for running in this way` …).
  The rc-124 stderr skip drops ~37 of those junk synopses (part of the 4,386 phrase delta).
- `_rc()` now parses `"132 --help"`; `helptext` `rec["rc"]` is a real int again (was `None`).
- `data/*` stores and `data/claims/*` are git-ignored: the committed artifacts are the code,
  protocols, report and the JSONs under `docs/2-research/data/program-surface/`.
