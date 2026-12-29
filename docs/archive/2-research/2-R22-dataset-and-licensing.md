# 2-R22 — The per-OS program-surface dataset: shape, size, licensing, harvesting (`R-PROG-8`)

| Field | Value |
|---|---|
| Item | `R-PROG-8` → `2-R22` |
| Roadmap § | `docs/3-implementation/21-codex-engine-program-surface-research.md` §3 row R-PROG-8; §5 exit criteria |
| Feeds | round 17 consolidated report `2-11`; spec v3.1 §32.8 (datasets + model ladder); §32.2/§32.4 (attribution, licence) |
| Date | 2026-12-23 |
| Status | complete (Arch Linux arm64 unmeasured — no arm64 official image; §6 T6) |
| Evidence grade | strong for frame and counts (5 images + native host, probes recorded); moderate for licensing (primary licence texts + measured per-page census, not legal advice); moderate for tokens (bytes measured, tokens modeled at 4 chars/token ±20 %) |
| Fan-out | providers: auto, brave, exa, parallel, keenable, tavily, firecrawl, donsetch · angles 9 · calls 72 · results 1,189 · unique URLs 748 · pages read 17 |
| Host probes | 8 run, 1 blocked (`R-PROG-8-probe-*.txt`): 4 images pulled + 1 failed; 6 container probe runs; macOS doc byte census; licence-signal census (macOS, Debian); privacy census |

## 1. Verdict

The per-OS dataset is **three Linux family snapshots plus the native macOS host, and its frame must be a
defined package set with documentation reinstalled — not a stock container image**, because every
official base image measured strips man pages and `/usr/share/doc` (`dpkg path-exclude`, `dnf
tsflags=nodocs`): `ubuntu:26.04` as pulled yields **0 man pages**. With documentation enabled the same
image gives 1,094 man files / 9.4 MB and 493 program names; Debian 13.8 (which ships them) 828 files /
337 names; Fedora 45 3,134 files / 379 names once `man-pages` and `man-db` are added; Alpine 3.24 is a
busybox image (16 packages, 316 names) with **no man pages for its own programs** (3 % coverage).
macOS 27.3.1 is the largest corpus by bytes (2,985 man files, 36.6 MB; 8.6 MB `/usr/share/doc`; 4.7 MB
zsh completions) and the only proprietary one (**584 pages carry an Apple copyright notice, 1,183 of
2,985 carry no licence signal at all**). Licence position: **facts extracted from a page may be stored
and shipped; the man text is a per-page copyrighted work** with varied permission (BSD-2/3/4 and GPL-2+
per page in Linux man-pages, per-package in Debian `copyright` files, "all rights reserved" on macOS),
which the precedent sites confirm (tldr CC-BY-4.0 for its own summaries; explainshell: "permission has
to come from the licenses of the individual man pages"). Decision: **ship the schema, the harvest tooling
and a facts-only seed; harvest full text on the host at runtime into an engine-owned, non-redistributed
store; record a per-item licence id and text hash; never redistribute Apple man pages.** Confidence high
on frame and counts; high that no blanket licence exists; moderate on "store facts only" (engineering
policy, not legal advice).

## 2. The research question

### 2.1 As posed by the roadmap

> **R-PROG-8** — What is the per-OS dataset and how big is it? Sampling frame (macOS arm64 + three Linux
> families); counts and token volumes; licence and redistribution of man pages and help text (copyright);
> container harvesting; snapshot, versioning, refresh.

### 2.2 What the question involves

| Sub-question | What answers it | Decision it moves |
|---|---|---|
| `Q8.a` frame per family + deterministic harvest | digest + package list + docs-enabled recipe, measured | §32.8 dataset definition; harvest inputs |
| `Q8.b` what is in each tree, how big | measured counts + uncompressed bytes; tokens modeled | dataset size, model-ladder eval set |
| `Q8.c` licence of man page, help, completion, `copyright` | primary licence texts, Debian Policy, per-page census | seed vs runtime harvest |
| `Q8.d` may facts be stored when text may not | precedent (tldr, explainshell, mandible), short-phrases rule | `ProgramSpec` storage rule |
| `Q8.e` Apple specifically | Apple notices on host, no public man-page site, SLA | macOS harvest path, no redistribution |
| `Q8.f` snapshot, version, refresh | digest, package versions, Debian snapshot archive, upstream status | snapshot schema; refresh policy |
| `Q8.g` privacy exposure | measured email/path census | redaction rule |
| `Q8.h` how it feeds the 0.8B/2B/4B evaluation | slices + measured volumes | model ladder (§32.8) |

### 2.3 Scope

In scope: the five measured frames, their program/documentation trees, licences, snapshot/refresh, and
the dataset's role in the model ladder. Out of scope: extraction accuracy (R-PROG-7), job budget
(R-PROG-9), safety of running `--help` (R-PROG-10), legal advice.

## 3. Background

### 3.1 What the specification commits to

- **§32.8** defines three container-harvested Linux datasets plus the native macOS host, each a
  **snapshot** (image digest, package versions, documentation corpus, extracted specs) whose purpose is
  to run the same records through 0.8B/2B/4B and measure wall-clock, schema validity, completeness and
  factual accuracy **against the source**; the result picks `harvest.model` per host.
- **§32.2/§32.4** need origin, version, date and a licence field per program; **§32.9** forbids executing
  a binary when a static form answers. **§3.3/D68**: licence is a column, never an exclusion reason; only
  *bundled* distribution compatibility is hard. **2-R14** made the manifest the trust root for models
  (licence id + text hash + signature) — the same pattern applies to this corpus.
- **2-R12** measured that only 32.5 % of a 40-tool sample has two independent option sources and that
  "the man page supplies prose/synopsis/env/files, the flags come from `--help` and completions" — so the
  dataset needs both the man corpus and a help-text corpus.

### 3.2 State of the field

- **Per-page licensing.** man7.org's `man-pages.7` licence page (read 2026-12-23) grants verbatim copies
  "provided the copyright notice and this permission notice are preserved" and modified versions under
  the same terms. Fedora's `man-pages` metadata declares a compound SPDX expression (`BSD-2-Clause AND
  BSD-3-Clause AND BSD-4.3TAHOE AND BSD-4-Clause-UC AND GPL-1.0-or-later AND GPL-2.0-only AND
  GPL-2.0-or-later AND LicenseRef-Fedora-Public-Domain AND …`); Debian's `manpages_6.9.1-1_copyright`
  still assigns `Files: * → GPL-2+` with per-file exceptions (`BSD-2-clause`, `BSD-3-clause`,
  `BSD-4-clause`, `Linux-man-pages-copyleft`, "may be freely modified and distributed") — **two
  distributors describe the same upstream differently**. Upstream maintenance was suspended in 2024-09
  for lack of funding (LWN Articles/989215) and funded for 2025 (comment 2025-02-28).
- **GNU policy** (§6.9): "Be sure that man pages include a copyright statement and free license" —
  permissive but per-page.
- **Precedent.** tldr pages are CC-BY-4.0, MIT for scripts (LICENSE.md) — and are *new summaries*, not
  copies. explainshell's README: code GPLv3, and for the database "the permission has to come from the
  licenses of the individual man pages — do your own compliance review". manpages.debian.org serves
  Debian `main` (redistributable by policy). HF precedent is weak: `dougiefresh/manpages` ("Manpages
  from MacOS", 59.7 MB JSONL, 10K<n<100K rows) is tagged **`license: mit`**; `tmskss/linux-man-pages-
  tldr-summarized` has **no licence field**.
- **Help text** is short functional text: the U.S. Copyright Office FAQ says names, titles and short
  phrases are not protected; *Google v. Oracle* (2021) is about 11,500 lines of code, not one help
  screen. No decision on `--help` output was found (UNVERIFIED as law; low risk, not zero).
- **Images strip docs** (measured): Ubuntu's `/etc/dpkg/dpkg.cfg.d/excludes` drops `/usr/share/man/*` and
  `/usr/share/doc/*`; Fedora's `/etc/dnf/dnf.conf` sets `tsflags=nodocs`. **Snapshot practice**: the
  digest pins the rootfs, Debian's snapshot archive gives time travel, package versions must be recorded
  because tags move.

## 4. Fan-out method and yield

Run 2026-12-23 via the web-search-plus plugin CLI (keys from `~/.hermes/.env`), one call per angle ×
route, `--max-results 20`, recorded in `R-PROG-8-fanout.jsonl` (shape as `R2-fanout.jsonl`). A first
background run used `/usr/bin/python3` 3.9 (`str | None` TypeError → 72 empty records) and was voided;
those records remain as `R-PROG-8-fanout.failed-zz.jsonl`.

| Provider | Calls | Results | Unique URLs | Failures | Median latency |
|---|---|---|---|---|---|
| auto-routing | 9 | 180 | — | 0 | 689 ms |
| brave | 9 | 175 | — | 0 | 1,267 ms |
| exa | 9 | 180 | — | 0 | 179 ms |
| parallel | 9 | 180 | — | 0 | 709 ms |
| keenable | 9 | 90 | — | 0 | 661 ms |
| tavily | 9 | 180 | — | 0 | 946 ms |
| firecrawl | 9 | 96 | — | 4 zero-result | 6,487 ms |
| donsetch | 9 | 108 | — | 0 | 1,221 ms |
| **Total** | **72** | **1,189** | **748** | 4 | — |

Angles: A1 default package sets · A2 distro man coverage · A3 man-page licences · A4 Apple man pages ·
A5 tldr/explainshell/manpages.debian.org · A6 `/usr/share/doc` copyright · A7 copyright in help text ·
A8 man corpora on HF · A9 snapshot pinning. Pages read: man-pages licence page, GNU §6.9, Debian
`manpages_6.9.1-1_copyright`, tldr LICENSE, explainshell README, Debian Policy §12.5, copyright.gov FAQ,
snapshot.debian.org, LWN 989215, Fedora package metadata, HF API ×2. Fallback: the Apple SLA PDF
(`macOS27.pdf`) failed extraction ("PDF input: Broken pipe") — SLA wording **UNVERIFIED**.

## 5. Findings

### 5.1 `Q8.a` — the frame, measured

Counts measured 2026-12-23 in throw-away containers (`docker run --rm`, `probe-linux-surface.sh`) and on
the host (pilot). *Stock* = as pulled; *docs-enabled* = excludes removed and every package reinstalled.

| Frame | Digest (arm64) | Packages | Names | Man files | Man bytes |
|---|---|---|---|---|---|
| macOS 27.3.1 native | n/a | n/a | 1,265 (+886 brew) | 2,985 | 36.6 MB |
| Ubuntu 26.04.1 **stock** | `sha256:a8417def…` | 87 | 493 | **0** | 0 |
| Ubuntu 26.04.1 docs-enabled | same | 87 | 493 | 1,094 | 9.40 MB |
| Debian 13.8 trixie (ships pages) | `sha256:db311a28…` | 78 | 337 | 828 | 6.98 MB |
| Fedora 45 **stock** | `sha256:a7d72ba2…` | 149 | 327 | **0** | 0 |
| Fedora 45 docs-enabled + `man-pages` `man-db` | same | 163 | 379 | 3,134 | 9.52 MB |
| Alpine 3.24.4 **stock** | `sha256:f59abe65…` | 16 | 316 | 0 | 0 |
| Alpine 3.24.4 + `man-pages` `mandoc` | same | 18 | 327 | 1,481 | 7.71 MB |
| Arch Linux | pull failed: `no matching manifest for linux/arm64/v8.4` | — | — | — | — |

**The tag is not the frame.** Usable *program-documentation* baselines are Ubuntu docs-enabled, Debian,
Fedora docs-enabled, macOS; Alpine's `man-pages` adds 1,481 pages but only 18 `man1` (3 % of its names
covered) — it is a `--help`-only baseline. Recipe, each step recorded in the snapshot manifest:

1. **Pin** digest; record `os-release`, package list with versions (`dpkg-query -W`, `rpm -qa --qf`,
   `apk info -vv`), `docs_enabled`, `docs_recipe`.
2. **Enable docs**: delete the dpkg excludes file, set dnf `tsflags=`, `apk add man-pages mandoc`, add
   `man-db`/`man-pages` where absent — measured effect on Fedora: 161 → 3,134 man files, +52 names.
3. **Enumerate** names but record `provider_package` and `multicall` — Alpine's 316 names come from 16
   packages (busybox applets); name count ≠ program count.
4. **Collect** static docs: man (all sections), info, `*/copyright`, READMEs, bash/zsh/fish completions,
   `whatis`/`apropos`, package descriptions, `--version`.
5. **Probe `--help`** only where no static source exists, under the §32.9/R222 sandbox (R-PROG-10 §5).

### 5.2 `Q8.b` — trees and volume

| Tree | macOS | Ubuntu de | Debian 13.8 | Fedora de | Alpine +man-pages |
|---|---|---|---|---|---|
| `/usr/share/man` files | 2,985 | 1,094 | 828 | 3,134 | 1,481 |
| — `man1` / `man8` | 1,180 / 853 | 336 / 141 | 212 / 127 | 175 / 25 | 18 / 6 |
| — compressed? | **no** (4 of 2,985) | yes | yes | yes | yes |
| man text bytes | 36.6 MB | 9.40 MB | 6.98 MB | 9.52 MB | 7.71 MB |
| `/usr/share/info` files | absent | 8 (543 KB) | 8 | 9 | 0 |
| `/usr/share/doc` files / bytes | 283 / 8.6 MB | 341 / 2.88 MB | 403 / 7.17 MB | 150 / 2.69 MB | 0 |
| bash-completion | absent | 170 (413 KB) | 74 | 34 | 0 |
| zsh / fish functions | 1,293 / — | 109 / 109 | 1 / 0 | 4 / 0 | 0 |
| names with `man1`/`man8` | 957 (75.7 %) | 454/492 (92 %) | 320/336 (95 %) | 200/379 (53 %) | 11/327 (3 %) |

**Volume: ≈ 84 MB of text, ≈ 21 M tokens modeled** (macOS 49.9 MB; Ubuntu 13.7; Fedora 12.4; Alpine 7.7):
man 70.2 MB (17.6 M tokens), doc trees 21.3 MB (5.3 M), completions 5.5 MB (1.4 M), info 0.5 MB. The
**help surface is negligible**: macOS sample median 406 chars × 82.5 % yield × 1,265 names ≈ 0.42 MB
(≈ 0.11 M tokens) — **0.2 % of the corpus**. Per program that is 8–40 KB of text: a 0.8B model at
19–36 ms/token (P7) spends 2–8 s per man page, so the ladder eval set is best **stratified**: 60
programs per family × 4 frames × 3 models = 720 records covering the four documentation shapes measured
in 2-R12 (structured `--help`, man-only, completion-only, none).

### 5.3 `Q8.c` — licence census, measured per page

Keyword census over raw roff (`R-PROG-8-probe-licence-signals.txt`, `…-privacy.txt`):

| Signal | macOS 27.3.1 (2,985 files) | Debian 13.8 (828 files, line matches) |
|---|---|---|
| `Copyright` | 1,581 (53.0 %) | 409 |
| `Apple` | 584 (19.6 %) | 1 |
| `BSD` | 549 | 204 |
| `GNU General Public License` | 9 | 74 |
| `Apache License` | 50 | 0 |
| `SPDX` | 13 | 96 |
| `permission is hereby granted` | 0 | 16 |
| `public domain` | 34 | 0 |
| **no copyright/licence/permission word** | **1,183 (39.6 %)** | — |

macOS is file counts, Debian is matching lines (not comparable column-for-column); both say the same:
**a third to a half of the corpus has no licence stanza**, the rest is a mix of BSD-2/3/4, GPL-1/2+,
Apache-2.0, ISC-style and Apple "all rights reserved". There is no collection-level licence.

| Text kind | Licence status | In a seed? | Local store? |
|---|---|---|---|
| Linux man-pages (man2/3/5/7) | per-page BSD-3/4, GPL-2+, `Linux-man-pages-copyleft`; Fedora compound SPDX | **no** | yes, licence id + notice preserved |
| Package man1/8 pages | the upstream project's licence | only where the package `copyright` says so | yes, record package licence |
| Debian `copyright` files | verbatim licence text, required by Policy §12.5 | yes (they *are* the licence record) | yes |
| `.info` pages | FDL or package licence | no | yes, record |
| completion files | project licence (they are code) | no blanket | yes |
| `--help` output | short functional text | **yes, as facts** | yes |
| macOS man pages | Apple copyright; 39.6 % no signal | **no** | host-local only |
| Homebrew `desc` metadata | Apache-2.0 (Homebrew) | yes | yes |

### 5.4 `Q8.d` — facts vs text

The precedents agree: tldr carries CC-BY-4.0 *because its pages are newly written summaries*;
explainshell stores the text and tells redistributors to clear it page by page; mandible (2-R12) degrades
to "verbatim, never fabricate". The legal floor for a *fact* (option `--verbose`, arity 1, "described in
OPTIONS") is the short-phrases rule and the idea/expression line; the risk is in copying a description
sentence verbatim. Policy adopted here: three layers per record — (a) the facts, (b) `source_quote` ≤200
chars with `source_path` + `sha256`, (c) the full text blob content-addressed and marked
`redistribute: false`; `licence` is required with `{expr, evidence ∈ {page-header, package-copyright,
none-seen}, text_sha256}` where `none-seen` is a first-class value; a shipped seed contains the schema,
the harvest scripts, the frame manifests (digests, package lists), the licence index, and our own
summaries and `--help` facts — never man text.

### 5.5 `Q8.e` — macOS

No public Apple man-page site exists (apple.stackexchange 239484: use `man` locally); 584 pages carry
Apple notices (sample `."Copyright (c) 2011 Apple Computer, Inc. All Rights Reserved.`); 0 of Apple's own
pages carry a permissive header; the SLA governs and could not be read here (PDF failure, UNVERIFIED).
Consequence: **read locally, never redistribute**. Countervailing fact: a HF dataset "Manpages from
MacOS" is tagged MIT — a label on a dataset card, not a licence from Apple, and not precedent.

### 5.6 `Q8.f` — snapshot, versioning, refresh

Snapshot = `{family, release, image_digest, os_release, package_list[], docs_enabled, harvest_ts,
harvester_version, corpus_sha256, licence_index_sha256}`. Record tag **and** digest: `ubuntu:26.04`
moved during the round and its `Created` field is `1970-01-01` (rebuilt image), so the digest is the only
reliable pin. Refresh: **on package install** (daemon event, seconds — §11.4 already says re-index the
new binaries); **90-day expiry or release change** (one container run, minutes, keep the old snapshot for
comparability); **no timer for upstream stalls** (Linux man-pages suspended 2024-09, funded 2025-02 —
the per-host harvest is the ground truth). Debian can be re-fetched by date from snapshot.debian.org;
Ubuntu/Fedora digests expire, hence the package list must be stored.

### 5.7 `Q8.g` — privacy

Measured on macOS: **693 of 2,985 man pages (23.2 %) contain an email address**, 54 contain `/Users/` or
`/home/` paths, 853 contain "all rights reserved"; 55 of 1,293 zsh completion files contain an email.
Rules: redact emails/home paths in quotes; full text local only; no changelogs (`changelog.*` carry
maintainer emails and host names) in any seed; no telemetry, no upload — the harvest is local by
construction.

### 5.8 `Q8.h` — the "baseline systemic OS-oriented default dataset"

For each family: the documentation of the programs a **default install** carries, no curated picks, so
quality is measured on a distribution rather than a fixture. It supplies (a) the **eval set** for the
0.8B/2B/4B ladder (same records, three models, scored against the source: schema validity, field
completeness, option-name grounding), (b) the **denominator** for coverage claims ("92 % of Ubuntu's
default names have a man page"), (c) the **seed manifest** so a new host knows what a default install
looks like. It is not a training corpus: §32.8 uses it to *measure* and picks the ladder from the
measurement.

## 6. Try-outs and evaluation

| # | Try-out | Method | Result | Verdict | Artifact |
|---|---|---|---|---|---|
| T1 | Ubuntu 26.04 stock | `docker run --rm` + probe | 87 pkgs, 493 names, **0 man files**, 8 info, 159 doc | stock image is not a doc frame | `R-PROG-8-probe-linux.txt` |
| T2 | excludes removed + reinstall all | `apt-get install --reinstall $(dpkg-query -W)` | 1,094 man files, 9.40 MB, 454/492 names | recipe works | same |
| T3 | Debian 13.8 stock | same | 828 man files, 6.98 MB, 320/336 (95 %) | cheapest complete frame | same |
| T4 | Fedora 45 stock → docs-enabled | `tsflags=` + batched `dnf reinstall`, `dnf install man-pages man-db` | 0 → 161 → **3,134**; 200/379 names | API-heavy, program-poor | same |
| T5 | Alpine 3.24 → +man-pages | `apk add man-pages mandoc` | 1,481 man files, man1 18, **11/327 names** | `--help`-only baseline | same |
| T6 | Arch Linux arm64 | `docker pull archlinux:latest` | `no matching manifest for linux/arm64/v8.4` | **blocked** | — |
| T7 | macOS doc byte census | `os.walk` | man 36.6 MB, doc 8.6 MB, zsh 4.7 MB, no info | biggest corpus | `R-PROG-8-probe-*.txt` |
| T8 | licence census | `grep -rl` (macOS) / `gzip -dc \| grep -c` (Debian) | 1,581 copyright, 584 Apple, 1,183 none; Debian 409/204/74/96 | no blanket licence | `…-licence-signals.txt` |
| T9 | privacy census | regex over man/zsh | 693 with email, 54 with home path | redaction rule | `…-privacy.txt` |
| T10 | HF precedent | HF API ×2 | macOS manpages tagged `mit`; man7+tldr with no licence | tags ≠ licences | fetch 2026-12-23 |

## 7. Observations

- **The excludes file is the whole story**: a plan that harvests `ubuntu:26.04` without deleting it
  measures zero man pages and would conclude Linux is undocumented. Put a `man_files == 0` check in the
  harness.
- **Name counts mislead on Alpine**: 316 names are busybox symlinks from 16 packages; `multicall` is a
  field, and a busybox applet's doc is `busybox --help <applet>`, not a man page.
- **macOS is 2.6× Ubuntu by bytes** (36.6 vs 9.4 MB; 63 % of the total) — mann (Tcl, 659 pages) and man8
  (853) dominate; the "program documentation" subset (man1) is 1,180 pages, not 2,985.
- Fedora's 3,134 pages are mostly `man-pages` (man2/3/5/7, the C library), so "man files" overstates
  program coverage by ~10× on Fedora (3,134 files vs 200 covered names); Debian's 7.17 MB of
  `/usr/share/doc` is a licence-record corpus — include `copyright`, skip `changelog.*`.
- 84 MB is small enough to ship — which is exactly why the licence question matters: convenience is not
  permission.

## 8. Suggestions

1. **S1 — frame is a manifest, not a tag** (<1 h): `{image_digest, os_release, package_list[],
   docs_enabled, docs_recipe}`; refuse a harvest with `man_files == 0 && !docs_enabled`. → §32.8 + test.
2. **S2 — adopt the docs-enabled recipe as the only sanctioned harvest** (days): excludes removal,
   `tsflags=`, `apk add man-pages mandoc`, `man-db`/`man-pages` add-ons; fail a build with 0 man pages.
   → roadmap deliverable for R-PROG-9.
3. **S3 — three-layer storage with `redistribute`** (days): facts / bounded quote with sha256 / full text
   blob; `redistribute` defaults false; seed ships facts + our summaries. → §32.4, §30-style store rules.
4. **S4 — per-item licence record** (<1 h schema, days to fill): `{expr, evidence, text_sha256}` with
   `none-seen` valid and counted; no engine-wide assumption about man pages. → §32.2/§32.4.
5. **S5 — macOS local-only** (<1 h): `redistribute: false` unconditionally, whatever the page says. →
   §32.8 macOS paragraph.
6. **S6 — redact personal data in quotes** (days): email/home-path regex; full text local. → §32.9.
7. **S7 — stratified eval slice** (days): 60 programs/family, 720 records × 3 models; publish slice ids,
   not the Apple text. → §32.8 procedure; hands data to R-PROG-7/9.
8. **S8 — record Arch as blocked** (<1 h): amd64 emulation (slow, owner-permitted) or Arch Linux ARM out
   of band; until then three measured families and say so. → roadmap §5 wording.
9. **S9 — refresh on install, not on a timer** (days): re-index on package install; full refresh at
   90 days or release change; keep the previous snapshot. → R-PROG-9 design.

## 9. Summary

- Frame: macOS 27.3.1 + Ubuntu 26.04, Debian 13.8, Fedora 45, Alpine 3.24.4; **stock images strip docs
  (0 man pages for Ubuntu/Fedora)**; docs-enabled yields 1,094 / 828 / 3,134 / 1,481 man files.
- Names: 1,265 macOS (+886 brew), 493 Ubuntu, 337 Debian, 379 Fedora, 327 Alpine (busybox applets).
- Volume: **≈ 84 MB text, ≈ 21 M tokens modeled**; man 70 MB, doc 21 MB, completions 5.5 MB; help text
  ~0.2 %.
- Coverage of names by a `man1`/`man8` page: macOS 76 %, Ubuntu 92 %, Debian 95 %, Fedora 53 %, Alpine
  3 %.
- Licences: per-page, mixed; **39.6 % of macOS man pages have no licence signal**, 19.6 % an Apple
  notice; Linux man-pages is BSD-3/4 + GPL-2+ per page (Fedora SPDX) vs Debian `Files: * GPL-2+`.
- Precedent: tldr CC-BY-4.0 (own summaries); explainshell "clear it page by page"; an HF "Manpages from
  MacOS" dataset tagged MIT (a label).
- Decision: ship schema + tooling + facts-only seed; harvest text locally content-addressed with
  `redistribute: false`; macOS never redistributed; licence per item with `none-seen`; redact personal
  data; digest + package versions; refresh on install + 90 days.
- Arch Linux arm64 unmeasured (no arm64 manifest).

## 10. Conclusion

The dataset is buildable and small (84 MB), and its frame is not what the tag suggests: documentation
must be rebuilt inside a pinned image, and Alpine is a `--help`-only baseline. The load-bearing finding
is licensing: man pages are a per-page copyrighted corpus with no blanket licence, a large unlicensed
minority and a fully proprietary macOS variant — so the engine stores facts and bounded quotes with
provenance, keeps full text local, and ships no man text except under a specific licence. Confidence
high on the measurements; moderate on the legal reading (policy, not advice; Apple's SLA text unread).
What would change it: a corpus-level licence from an upstream or distributor; Apple publishing
redistribution terms; a decision on CLI help text. Keep this in `2-11`; do not spend a round on a
full-corpus licensing audit.

## 11. Sources

**Primary (read 2026-12-23):** man7.org `man-pages.7.license.html`; GNU Coding Standards §6.9; Debian
`manpages_6.9.1-1_copyright`; packages.fedoraproject.org `man-pages`; tldr LICENSE.md; explainshell
README; Debian Policy §12.5; copyright.gov FAQ; snapshot.debian.org; lwn.net/Articles/989215; HF API
`dougiefresh/manpages` (tag `license: mit`, created 2025-05-24) and `tmskss/…-tldr-summarized` (no
licence, 2023-08-29); apple.stackexchange 239484; container files `/etc/dpkg/dpkg.cfg.d/excludes`,
`/etc/dnf/dnf.conf` (measured). **Measured:** `R-PROG-8-probe-linux.txt`,
`R-PROG-8-probe-licence-signals.txt`, `R-PROG-8-probe-macos-apple-notice.txt`,
`R-PROG-8-probe-privacy.txt`, `PROG-pilot-macos27.md`. **Secondary:** pinning blog posts (used only to
locate practice). **Failed:** `apple.com/legal/sla/docs/macOS27.pdf` — SLA wording UNVERIFIED.

## 12. Proposed change list

| Target | Change |
|---|---|
| spec §32.8 | dataset = per-family **manifest** `{image_digest, os_release, package_list[], docs_enabled, docs_recipe}`; stock images strip docs; Alpine is `--help`-only; Arch unmeasured |
| spec §32.8 | model-ladder eval set = stratified 60-per-family slice (720 records × 3 models), scored on schema validity, completeness, option grounding |
| spec §32.2 / §32.4 | `licence = {expr, evidence ∈ {page-header, package-copyright, none-seen}, text_sha256}`; `none-seen` first-class |
| spec §32.4 / §32.9 | three-layer storage: facts / `source_quote` (≤200 chars, sha256, redacted) / full text blob, `redistribute: false` default; macOS always false |
| spec §32.9 | privacy: redact emails and home paths in quotes; never export changelogs |
| roadmap §5 | exit criterion: Alpine + Fedora + Debian/Ubuntu measured, Arch blocked (no arm64 image) |
| roadmap (R-PROG-9 input) | refresh: re-index on install; 90-day expiry or release change; keep previous snapshot |
