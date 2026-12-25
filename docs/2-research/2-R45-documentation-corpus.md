# 2-R45 — The documentation corpus: inventory, fetch, parse, doc nodes

> **Erratum (2-R49).** The 46,548 pages below are the count **before** the 2-R48 `organize.py`
> symlink fix was applied to the baseline. Re-organized from `raw/tar` and re-parsed in 2-R49:
> **63,216 doc records** (46,548 → 63,216, **+16,668**; arch +6,868, gentoo +6,723, fedora +1,295,
> opensuse +1,202, debian +304, ubuntu +276; macos/nixos/alpine unchanged), 0 errors, 103,015 options
> (was 94,029), levels program 6,954 / system 10,268 / development 45,994. The `added_for_docs` /
> `docs_as_shipped` / `docs_completed` records of this round are kept unchanged (pre-fix as-shipped
> counts); each affected snapshot's `_snapshot.json` now carries `r49_correction` with the before/after
> numbers. Details and the per-family table: `2-R49-os-services-landscape.md` §2, `OS-fix.json`.

| Field | Value |
|---|---|
| **Item** | Phase 1.x — protocol 27 implementation steps 1–3: inventory the man corpus per family/section (as-shipped vs completed), fetch the missing doc packages, parse every page into doc records with levels, add `doc` nodes + edges to the graph, amend protocols 22/24/26 |
| **Status** | complete — **46,548 pages parsed, 0 errors**; **7,643 pages fetched** to complete 3 families; **46,548 `doc` nodes** and **180,116 doc edges** in the graph; battery unchanged (29/29 queries identical with and without the doc pass) |
| **Basis** | protocol `27` (v0.1) §1–§8, protocols 22/24/26; `2-R28` (44,791 pages, mandoc 0 failures), `2-R41` (config/env), `2-R43` (`LINGUAL-system.json`), `2-R44` (lingual store) |
| **Host** | macOS 27.3.1 arm64; colima/docker running (`ubuntu:26.04`, `debian:13`, `fedora:45`, `opensuse/tumbleweed` pulled; the 8 family harvest images are gone); `mandoc` 1.14.6 at `/usr/bin/mandoc` |
| **Artifacts** | `docs/2-research/data/program-surface/DOCS-{inventory,parse,graph,missing}.json`; code `probes/docs/{inventory,merge_docs,parse,graph_docs}.py`, `probes/graph/{graph.py,query.py,roff.py}`; store `data/docs/<family>/<section>/<name>.json` + `_manifest.jsonl` (git-ignored, `data/.gitignore`); amendments 22 §13, 24 §13, 26 §13; README row for 27 |

---

## 1. Verdict

**1. The corpus is 46,548 English pages in 9 families; before the fetch it was 38,905.** The
as-shipped doc sets miss the **development** level on 4 of the 9 families: Ubuntu (`man2` = 1,
`man3` = 17), Debian 13 (1 / 27), macOS (0 / 0 — no man 2/3 in the base system) and the POSIX
sections everywhere. Three families were completed by installing the doc packages in a temp
container of the same distro (**7,643 pages added**, recorded in each `_snapshot.json` as
`added_for_docs`, with `docs_as_shipped` kept):

| Family | as-shipped | added | completed | program | system | development | locales (dirs/pages) |
|---|---|---|---|---|---|---|---|
| macOS 27.3 | 3,012 | 0 | 3,012 | 1,181 | 1,145 | 686 | 0 / 0 |
| Ubuntu 26.04 | 1,190 | **3,889** | 5,079 | 669 | 835 | 3,575 | 26 / 919 |
| Debian 13 | 1,554 | **2,615** | 4,169 | 534 | 1,099 | 2,536 | 24 / 963 |
| Fedora 45 | 3,240 | 0 | 3,240 | 488 | 1,171 | 1,581 | 0 / 0 |
| openSUSE TW | 2,908 | **1,139** | 4,047 | 517 | 813 | 2,717 | 20 / 237 |
| Arch | 11,663 | 0 | 11,663 | 1,061 | 1,528 | 9,074 | 25 / 1,832 |
| Gentoo | 6,757 | 0 | 6,757 | 880 | 1,018 | 4,859 | 37 / 1,043 |
| NixOS 26.11 | 7,100 | 0 | 7,100 | 1,038 | 1,298 | 4,764 | 37 / 890 |
| Alpine 3.24 | 1,481 | 0 | 1,481 | 19 | 302 | 1,160 | 0 / 0 |
| **total** | **38,905** | **7,643** | **46,548** | **6,387** | **9,209** | **30,952** | **169 / 5,884** |

(levels by section directory; the parser classifies by the section **printed in the file name**,
`foo.3p` → 3p: program 6,382 / system 9,214 / development 30,952 — 5 pages differ between the two
views, e.g. arch's `man3` holding `3perl` pages.)

**2. What was fetched.** `ubuntu:26.04`: `manpages 6.17-1`, `manpages-dev 6.17-1`,
`manpages-posix 2017a-2build1`, `manpages-posix-dev 2017a-2build1` (man2 1→860, man3 17→2715; the
POSIX pages arrive as `*.1posix`/`*.3posix` inside man1/man3 — Ubuntu's layout). `debian:13`:
`manpages 6.9.1-1`, `manpages-dev 6.9.1-1` (man2 1→712, man3 27→1824); **`manpages-posix(-dev)` is
not in the trixie archive** (removed), recorded as `fetched-partial`. `opensuse/tumbleweed`:
`man-pages-posix 2017a-2.3` (man0p 82 / man1p 175 / man3p 882 = 1,139 pages; the container sets
`rpm.install.excludedocs`, the rpm payload was extracted). **Not fetched, recorded**: Fedora 45 has
no `man-pages-posix` package (`man-pages 6.13` is already shipped, man2 410 / man3 947); Gentoo
(sys-apps/man-pages-posix) and NixOS (`nixpkgs.man-pages-posix`) have complete man2/3 but no POSIX
pages and no harvest image left (a stage3/nixpkgs build is out of proportion for 1,139 shared
pages); **macOS ships no man 2/3** (development empty by design); **Alpine ships no man pages for
the busybox applets** (man1 = 18 pages; `man-pages` supplies man 2/3/5/7). Ubuntu's frame in
`data/programs` contains no `ssh`/`sudo` at all, so `ssh_config(5)`/`sudoers(5)` have no Ubuntu
page — a frame fact, not a parse gap.

**3. Parse: 46,548 records, 0 failures, 17 s wall (8 workers), 2.5 ms/page CPU.** The reader is
`probes/graph/roff.py` (`ManPage`), the card builder's option parser
(`helptext.parse_header` + `cardbuild.norm_forms/literalize/split_arg` + `labels.label_for`), and
`mandoc -T tree` as a 400-page cross-check (400/400 exit 0, 0 failures). Records carry `doc_id`,
`family`, `section`, `level`, `name`, `title_line` (NAME), `summary` (1–3 extractive sentences),
`synopsis`, `description`, `options[]` (94,029 options on 6,141 command pages), `files[]` (2,436
pages), `environment[]` (759 pages), `see_also[]`, `cross_links`, `provenance` (sha256, mtime,
compression, parse method, source lines). `see_also`: 95,735 resolved, 24,776 stubs. A page is a
command page when it is man 1/1p/1m or **man 8** — `apt(8)`, `adduser(8)`, `iptables(8)` carry
options too (protocol 27 §4 says man 1/8).

*A parser bug found on the way:* `roff.render()` scanned `chars[idx+1:]` for every space, which is
quadratic; `perldiag(1perl)` (444 KB) hung the pass for minutes and was the reason the first full
run took 382 s and stalled two worker pools. Fixed with a precomputed next-non-space array
(`probes/graph/roff.py`) — the same corpus now parses in 17 s.

**4. Graph: 46,548 `doc` nodes, 170,116 doc edges, battery unchanged.** Added pass 1b to
`graph.build()` (reads `data/docs/<family>/_manifest.jsonl`), new node types `doc` (corpus pages),
`level` (3), `api` (10,029), `knob` (49), `lingual` (77; the 2-R44 pilot store), and edges:

| edge | count | rule |
|---|---|---|
| `belongs_to_level` | 46,548 | every doc → `level:program|system|development` |
| `documents` | 6,300 | command page (man 1/1p/1m/8) whose name or NAME alias (`bzip2, bunzip2`) is a card of that family, card node present |
| `describes_format` | 442 (110 paths) | man 4/5 page name == basename of a config path seen on cards — conservative |
| `describes_knob` | 62 (49 knobs) | `LINGUAL-system.json` already names the page for the knob |
| `describes_syscall` | 30,952 | every development-level page → `api:<name>` (shared across families) |
| `see_also` | 95,735 | resolved doc → doc in the same family (card references keep `sees_also`, 17,483) |
| `is_source_of` | 77 | doc → pilot lingual asset anchored on the page |

**40,248 pages are attached to no card** (development 30,952 · system 7,242 · program 2,054):
that is the no-card surface protocol 27 §1 opened. **Battery: 29/29 queries byte-identical with
and without the doc pass on the same card set** (`GRAPH_NO_DOCS=1` A/B, `DOCS-graph.json` ·
`battery.docs_vs_no_docs_same_cards`, 0 differing results, latency within noise). Against the
`battery.json` recorded at 10:25, 15 of 29 results differ — the **card set** changed between the
two runs (commit `d74911d`: 94,569 → 106,501 options), not the docs; the new `battery.json` is the
current record.

**5. Still missing / limits.** (a) No info pages (`/usr/share/info`) or `/usr/share/doc` parsed —
counted in the inventory only (protocol 27 §6 defers them). (b) 5,884 translated pages counted,
not parsed. (c) POSIX man 1p/3p absent for Fedora, Gentoo, NixOS; Debian lost them with
`manpages-posix`. (d) macOS development level empty (686 pages are man 9 / man n only). (e) Alpine
busybox applets undocumented as pages. (f) 8 system knobs stay curated with no page (2-R43 list:
`iogpu.wired_limit_mb`, `/etc/vconsole.conf`, `/etc/profile.d`, `/etc/ld.so.conf.d`,
`DYLD_LIBRARY_PATH`, `DYLD_INSERT_LIBRARIES`, `com.apple.dock`, `com.apple.finder`) — 49 of the 82
knobs now have a `describes_knob` edge. (g) `describes_format` matches basename only: 110 config
paths. (h) options in DESCRIPTION prose without an own `.It/.TP` block are not extracted (2-R44
DEF-2 class); (i) `see_also` stubs are counted but not graphed; (j) `is_source_of` covers only the
143-subject pilot store. Cards whose command name has **no page** in its family (NAME-alias match):
alpine 318/329 (busybox), arch 773/1600, debian 55/733, fedora 672/1437, gentoo 647/1476,
macos 287/1566, nixos 75/838, opensuse 372/829, ubuntu 60/695 — mostly multicall alias cards and
packages whose docs were never installed.

---

## 2. Sample doc record (`data/docs/ubuntu/5/systemd.unit.json`, trimmed)

```json
{
 "doc_id": "ubuntu/5/systemd.unit", "family": "ubuntu", "section": "5", "level": "system",
 "name": "systemd.unit", "title_line": "systemd.unit - Unit configuration",
 "summary": "A unit file is a plain text ini-style file that encodes information about a service, a socket, ...",
 "synopsis": "service.service, socket.socket, device.device, mount.mount, ...",
 "description": "A unit file is a plain text ini-style file ... (932 words)",
 "options": [], "files": [], "environment": [],
 "see_also": [{"ref": "systemd(1)", "name": "systemd", "section": "1", "doc_id": "ubuntu/1/systemd", "resolved": true},
              {"ref": "systemctl(1)", ..., "doc_id": "ubuntu/1/systemctl", "resolved": true}, ... 20 total],
 "cross_links": {"card": null, "card_id": null, "config_paths": [],
                 "knobs": ["/etc/systemd/system/*.conf"], "mentions": ["systemd", "systemd.unit"],
                 "name_aliases": ["systemd.unit"]},
 "provenance": {"file": "data/programs/ubuntu-26.04-arm64-2026-12-23/os/man/man5/systemd.unit.5.gz",
                "compression": "gz", "sha256": "…", "mtime": 1766050000,
                "parse_method": "roff", "lines": 1064},
 "stats": {"words_desc": 932, "n_options": 0, "n_files": 0, "n_env": 0, "n_see_also": 20,
           "n_see_also_resolved": 20}
}
```

A command page adds `options[]` in the card shape (`label`, `forms[{form,style,attachment}]`,
`setting`, `arity`, `value{name,kind,enum_values}`, `description`, `block_section`, `span`,
`body_span`, `provenance`), e.g. `doc:ubuntu/1/systemctl` (65 options), `doc:arch/1/curl` (278).

## 3. Queries (protocol 27 §8.3)

`python3 probes/graph/query.py docs [level] [--family f] | docs-unattached [--family] [--level] |
docs-mention <term> [--family]` (`GRAPH_DB=data/graph/cards-full.db` for the full store):

- docs of level=system in family=ubuntu → **835** (system across all families 9,214);
- docs not attached to any card → **40,248** (program 2,054 / system 7,242 / development 30,952);
- docs mentioning **ssh_config** → 43 (macos 10, debian 9, gentoo 9, opensuse 9, fedora 2, nixos 2,
  arch 1, ubuntu 1); **systemd** → 2,103 (arch 620, nixos 617, fedora 324, debian 181, ubuntu 173,
  opensuse 157, gentoo 23, alpine 4, macos 4); **launchd** → 84 (all macOS: `launchd.plist(5)`,
  `launchctl(1)`, `launchd(8)` plus the pages that name it — `crontab(5)`, `ttys(5)`, …); **sysctl** → 188; **sudoers** → 37;
  **launchd.plist** → 3; **pf.conf** → 4; **fstab** → 172; **resolv.conf** → 86; **crontab** → 32.

## 4. What changed in the repo

- `probes/docs/inventory.py` — per-family/section counts (dir + file sections), levels, locales,
  as-shipped vs completed, missing-level cases → `DOCS-inventory.json`.
- `probes/docs/merge_docs.py` — adds only files a family lacks (by section+page name), records
  `added_for_docs` + `docs_as_shipped` + `docs_completed` in `_snapshot.json`.
- `probes/docs/parse.py` — doc records (§4), manifests, `DOCS-parse.json`; `--family` merges into
  the shared summary; 400-page `mandoc -T tree` cross-check.
- `probes/docs/graph_docs.py` — doc queries, battery A/B, `DOCS-graph.json`, `DOCS-missing.json`.
- `probes/graph/graph.py` — pass 1b (`add_doc_nodes`), `GRAPH_NO_DOCS`, `doc_counts`,
  `docs_by_level`, `docs_not_attached`, `docs_mentioning`.
- `probes/graph/query.py` — `docs`, `docs-unattached`, `docs-mention`.
- `probes/graph/roff.py` — `render()` next-non-space precompute (quadratic → linear).
- `data/.gitignore` — `docs/`.
- protocols 22 §13, 24 §13, 26 §13; `docs/3-implementation/README.md` row for 27.
- snapshots: `_snapshot.json` of ubuntu-26.04 / debian-13 / opensuse-tumbleweed carry
  `added_for_docs`, ubuntu / debian / opensuse `docs_as_shipped`/`docs_completed`; the new man files
  are inside the git-ignored `data/programs`.

## 5. Determinism

Inventory and parse are deterministic over the on-disk corpus (`sha256` per page in the record).
The fetch step is reproducible: `docker run ubuntu:26.04` + `manpages-dev manpages-posix(-dev)`
(after dropping `/etc/dpkg/dpkg.cfg.d/excludes`), `debian:13` + `manpages-dev`, `opensuse/tumbleweed`
+ `man-pages-posix` (rpm extracted); packages and versions are in `added_for_docs`. The graph build
is deterministic except for the semantic unit embedding (TF-IDF fallback, same as the last
recorded battery — `--embedder tfidf` was used so the battery stays comparable; the ONNX model that
appeared in `data/graph/models` is ~10× slower and would change `semantic_meta`).
