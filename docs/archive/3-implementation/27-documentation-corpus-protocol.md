# 27 — Documentation Corpus Protocol (draft v0.1)

Status: **draft v0.1 (round 22; amended 2-R82 §9)**, owner-directed 2026-12-25. Companion to protocol `22`
(dataset scope), `23` (cards), `24` (graph), `25` (configuration state), `26` (lingual
vendoring).
Basis: `2-R28` (mandoc: 44,791 pages across the 8 families, 0 parse failures), `2-R41`
(operational gap — 20 programs document no env/config), `2-R43` (system man 5 pages 197 macOS /
248–364 Linux; 8 system knobs with no documentation), owner amendment of 2026-12-25.

## 1. The amendment

**Everything that has documentation is a subject of ours.** Not only what attaches to a program
card: every manual page and documentation file present on a family — in default images and in the
doc packages fetched to complete them — is parsed, classified, described textually and entered in
the graph. A page exists in its own right even when no program card owns it (man 5
`launchd.plist`, man 8 `launchd`, man 5 `systemd.unit`, man 8 `systemctl`, man 5
`sysctl.conf`, man 2 `sysctl`, man 5 `sudoers`, man 5 `ssh_config`, …): its descriptions are what
tell us how launchd, systemd, the kernel, the daemons and the formats behave and what knobs they
have — whether or not any `--config` flag announces them.

Excluded: none. GUI app documentation is out only because GUI apps are out of the baseline
(protocol 22); development *programs* stay out of the baseline, but development *documentation*
(man 2/3, kernel/API docs) is in — classified as the **development level** below.

## 2. Levels and sections

A documentation subject carries `level` and `section`. The section → level map is the default; a
page may be re-classified when its content warrants (recorded with the reason).

| Section | Content | Default level |
|---|---|---|
| 1, 1m, 1p | user commands | **program** |
| 2, 3, 3p, 3pm, n | system calls, library functions, POSIX, Tcl | **development** |
| 4, 5 | devices, file formats and conventions | **system** |
| 6 | games (present where installed) | program (deferred, recorded) |
| 7 | overviews, misc (kernel, standards, protocols) | **system** (or as content warrants) |
| 8, 8p | administration and privileged commands | **system** |
| 9, l, n, m | kernel (BSD), local, misc | **system** / **development** by content |

Three levels the owner named: **program** (user-facing command docs), **system** (configuration
formats, administration tools, kernel and daemon behaviour, OS surfaces), **development** (API and
syscall docs). Every level is ours; the level is a facet, not a filter.

## 3. Sources (as inclusive as the families allow)

| Source | Where | Families |
|---|---|---|
| man pages | `/usr/share/man/man*` (+ locale dirs), `/Library/Developer/CommandLineTools/usr/share/man` (macOS), `/usr/share/man/man*` (NixOS: `/run/current-system/sw/share/man`), `/opt/local/share/man` (Gentoo prefix if any) | all 8 + alpine |
| man index | `whatis`/`mandoc.db`/`makewhatis` — page inventory + one-line summaries | all |
| info pages | `/usr/share/info` (texinfo) | Linux families, macOS (where shipped) |
| package docs | `/usr/share/doc/<pkg>/` (README, copyright, examples, html) | Linux families |
| tool-level docs | `man 5`, `man 8`, `man 4`, `man 7` that belong to no card (formats, daemons, kernel interfaces) | all |
| fetched-when-missing | doc packages installed to complete the image: Linux `manpages`, `manpages-dev`, `manpages-posix`, `manpages-posix-dev`, kernel/systemd docs where packaged; recorded per snapshot as `added_for_docs` as in protocol 22 | Linux families |

Fetching rule (unchanged from protocol 22, now explicit for the doc corpus): if a standard image
ships an incomplete documentation set (e.g. Ubuntu with `man2` = 1 page, `man3` = 17 pages, because
`manpages-dev` is a dev package), the doc package is installed and tagged `added_for_docs` — the
picture of what the OS documents must be complete, and where the default image alone would leave a
level nearly empty we record both numbers (as-shipped vs completed).

## 4. What a documentation record is

Per page (subject, not card):

```
doc_id        <family>/<section>/<name>
family, section, level (program|system|development), name, title_line (name -- summary from NAME)
synopsis      the SYNTAX/SYNOPSIS block (verbatim, de-roffed)
summary       1–3 sentence description (extractive from NAME/DESCRIPTION first paragraph)
description   the DESCRIPTION body text (de-roffed, normalised)
options[]     when the page is a command page (man 1/8): option records (same shape as card options,
              with provenance = the page)
files[], environment[]   from FILES / ENVIRONMENT sections (same shapes as protocol 25)
exit_status[]   from the EXIT STATUS section: {code, meaning} rows + the section span (amended 2-R82, §9)
see_also[]    page refs (resolved to doc_ids when present in the corpus, else stubs)
cross_links   doc → program card (by name/section), doc → config path, doc → env var, doc → knob
lingual       asset ids per kind (protocol 26; floors/caps/gate apply)
provenance    file path, compression (gz/zst/bz2), sha256, mtime, parse method (mandoc -T tree / roff)
```

## 5. Graph additions (on protocol 24)

Node type **`doc`** (doc_id; attributes: level, section, family, name, summary, has_options…).
Edges: `documents` (doc → program card, by name and content), `belongs_to_level` (doc → level),
`describes_format` (doc → config path/format, e.g. `ssh_config(5)` → `~/.ssh/config`),
`describes_knob` (doc → system knob), `describes_syscall` (doc → dev API), `see_also` (doc → doc),
`is_source_of` (doc → lingual asset). A page that belongs to no program still enters the graph,
and a level's coverage is a query (`docs of level=system in family=ubuntu → 248 + …`).

## 6. Coverage and the missing level

`2-R28` counted 44,791 pages across the corpus; the per-level counts and the as-shipped vs
completed numbers are the baseline of this protocol. Known gaps to close and measure:
- Linux default images: man 2 and man 3 are nearly empty (Ubuntu `man2`=1, `man3`=17) → fetch
  `manpages-dev` / `manpages-posix(-dev)`, re-snapshot the doc corpus, record `added_for_docs`.
- macOS: no man 2/3 in the base system (Command Line Tools carry some) → record as
  `development: not shipped` (the dev landscape will supply it).
- `info` pages and `/usr/share/doc` are present on Linux but not yet parsed — bring them in as
  secondary subjects (same record shape, `source: info|pkgdoc`).
- The 8 undocumented system knobs (`2-R43`: `kern.maxfiles`, `iogpu.wired_limit_mb`,
  `/etc/profile.d`, `DYLD_*`, `defaults` domains, …) stay `curated`; the corpus cannot document
  what was never written down — but the corpus is now searched for a statement before anything is
  called undocumented.

## 7. Lingual treatment

The documentation corpus is the primary evidence source for protocol 26: every doc page gets a
`summary` and (for command pages) `options[]`, `files[]`, `environment[]`; the lingual assets for
the system and development levels are produced **from these pages** under the same floors, caps
and gate (support ≥0.80, 0 invented, literal support against the page). A system knob that a page
documents gets an asset anchored to that page; the curated tier remains for the rest.

## 8. Execution plan (after `2-R44`)

1. **Inventory (2-R45)** — per family and section: page counts (as-shipped and completed), the
   full list of system-level pages and development pages, info/doc-tree counts; fetch and
   re-snapshot where the doc packages are missing; a `DOCS-inventory.json`.
2. **Parse** — extend `probes/graph/roff.py` / `harvest/mandoc` pipeline to produce doc records
   for every page of every family (the 2-R28 mandoc pass is the base); classify levels; store
   `data/docs/<family>/<section>/<name>.json` + manifest.
3. **Graph** — add `doc` nodes and the edges of §5; re-run the battery; new queries: `docs of
   level=system about knobs`, `docs not attached to a card`, `pages that document ssh_config`,
   `docs of level=development per family`.
4. **Lingual** — vendor summaries/descriptions from the ultra tier for the system + development
   pages first (those are the "no card" surface), then program pages; measure with protocol 26
   floors.
5. **Amend** protocol 22 (scope: documentation sections 2/3/4/7/8 included even without a card),
   protocol 24 (doc node), protocol 26 (subjects), and fold in the next spec edition (v3.7).

---

## 9. Amendment (2-R82) — the EXIT STATUS section (Q109)

Owner decision, 2026-12-27 (protocol 34 §14): exit-status semantics are **curated and parsed**.
The doc record of a command page (man 1/2/3/8) gains:

```
exit_status[]  [{code: 0, meaning: "success"}, {code: 1, meaning: "…"}, …]
exit_status_span  [section start line, section end line]   (the anchor; method extracted)
exit_status_basis  "table | prose | none"                    (measured: most pages have none)
```

Rule: the section is cut at the `EXIT STATUS` heading and parsed as a table or as `N` / `N:`
rows; a prose mention (no rows) is recorded as `basis: prose` and a `card.outcome` lingual anchor,
not as codes; a page with no EXIT STATUS section is recorded `basis: none` (a negative, not a
gap). The `library:` convention (man-pages(7)) — "0 success, >0 failure; <0 negative errno" — is
recorded as the conventional reading where the page states none.

Consumers: the capability member-op cell `exit_semantics.parsed` (34 §14.1); `error_class` unit
texts (26 §3); a disagreement with a curated (T5) semantics is a conflict group (28 §12).
This is a parser addition to the docs pipeline; no schema break (the field is additive).
