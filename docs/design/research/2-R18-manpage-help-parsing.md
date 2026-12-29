# 2-R18 — Parsing man pages and help text into structure (`R-PROG-4`)

| Field | Value |
|---|---|
| Item | `R-PROG-4` → `2-R18` |
| Roadmap § | `docs/3-implementation/21-codex-engine-program-surface-research.md` §3 row R-PROG-4, §4 protocol |
| Feeds | spec §32.4 (`args[]`, `docs[]`), §32.5 (structured source first), D149 (deterministic parse first), R-PROG-5 (argument model), R-PROG-7 (LLM residue) |
| Date | 2026-12-23 |
| Status | complete (one prior-art claim unread: callpact tier 3) |
| Evidence grade | strong — the corpus statistics are a full census of `/usr/share/man` (3,008 pages) plus a working tree-parse try-out; the parser comparison rests on 8 primary project pages |
| Fan-out | providers: research-fused, brave, exa, parallel, keenable, tavily (firecrawl returned 0 on all 8 calls) + donsetch · queries: 8 · results: 936 · unique URLs: 597 · pages read: 8 |
| Host probes | 5 run: macOS 27.3.1 — 1 script with 5 stages (census, tree parse, lint, rendering, man resolution); `ubuntu:26.04` — 1 container run |

## 1. Verdict

A man page is **not** structured like the manual says it is. On macOS 27.3.1's 3,008 pages,
`SYNOPSIS` appears on 70.7 % and `DESCRIPTION` on 89.6 %, but **`OPTIONS` on only 13.6 %** — the
option list lives in mdoc `.Bl/.It` lists (19,739 items on 775 pages) or man(7) `.TP` paragraphs
(863 pages) *inside* DESCRIPTION. So the extraction unit is the **syntax tree, then the list item**
— never the `OPTIONS` heading. `mandoc -T tree` is the deterministic basis on macOS (it gives the
prologue metadata `title/name/sec/vol/os/date`, a `tok (type) flags` node per line with `line:col`,
and macro names `.Fl/.Ar/.Op/.Cm/.Ev/.Pa/.Xr` that encode arity and kind); it has **no JSON mode**
(`-T json` → `BADARG`), its manual says the text format is "subject to change, so don't write
parsers for it", and 239 of 3,008 pages (8 %) are `.so` stubs that render 251 bytes of "See the
file…". A try-out parser on 12 pages recovered sections for 7 and `.It` option items for **2** —
one of the five misses is mdoc `Sh` vs man(7) `SH` (the tree spells them differently) — which is
the quantitative case for the pipeline in §5.7: resolve
aliases, locate the prologue (863 pages hide it at line ≥100 under a licence comment), parse the
tree, slice `Sh` blocks, and read every list item with `.Ns`-aware label assembly (a naive
concatenation produced `dpiHeightfloat` and `read\x1conly`, the second containing mandoc's
non-breaking-space marker `0x1c`). **Subcommand help and man-page-shaped `--help`** (npm's
`help install` = 48,916 B of overstrijfed `NPM-INSTALL(1)`) must be routed to the same parser, not
to a flag table. Confidence: **high** on the corpus statistics and the tree mechanics, moderate on
the prior-art comparison (projects described from their docs, not benchmarked here).

## 2. The research question

### 2.1 As posed by the roadmap

> **How can man pages and help text be parsed into structure?** — Section model (SYNOPSIS,
> DESCRIPTION, OPTIONS, ENVIRONMENT, FILES, EXIT STATUS, EXAMPLES, SEE ALSO); `mandoc -T tree`
> AST; `man-db`/groff paths; existing parsers (tldr, explainshell, manpage-to-JSON projects);
> failure modes (macros, tables, nested lists, locale); what is parseable deterministically and
> what needs a model.

### 2.2 What the question involves

| Sub-question | What answers it | Decision it moves |
|---|---|---|
| `Q4.a` Which sections exist, in what proportion, and where is the option list really? | full census of `/usr/share/man` source | §32.5 structured-source rule; R-PROG-5 arity source |
| `Q4.b` What does `mandoc -T tree` actually give, and what does a parse yield? | tree dump inspection + a 12-page parse try-out | parser choice (tree vs markdown vs html vs libmandoc) |
| `Q4.c` What do `man-db`/groff do on Linux, and what other doc formats must be handled? | container probe; docbook2man, texinfo, help2man, click-man, sphinx-click | harvest portability; generated-man handling |
| `Q4.d` What structures do help texts have, per framework? | measured outputs of 20 programs (R-PROG-3 data) + framework docs | help parser set; detection signature table |
| `Q4.e` What prior art exists and what does it converge on? | explainshell, h2o/d2o, roff, callpact, clinspector, docopt, argbash | build-vs-adopt; tiering |
| `Q4.f` What fails, and what can only be modelled? | lint census, macro-abuse cases in real pages | validation rules; LLM boundary (R-PROG-7) |
| `Q4.g` What pipeline follows? | synthesis of `Q4.a`–`Q4.f` | §32.4 record production; R-PROG-9 budget |

### 2.3 Scope

In scope: the man corpus on macOS 27.3.1 and one Ubuntu 26.04 container, mdoc and man(7), help
text shapes, the prior art. Out of scope: LLM accuracy (R-PROG-7), the kind taxonomy (R-PROG-5),
licensing (R-PROG-8).

## 3. Background

### 3.1 What the specification commits to

`§32.5` fixes the order: (a) **structured source** — "mdoc macros (`.Fl`, `.Ar`, `.Op`), completion
specs, `argparse`/`clap`/`cobra` metadata when introspectable"; (b) the prose of the man page or
help text, by LLM; (c) inference. `§32.4` requires per-field `source` and `confidence`
(`parsed`/`extracted`/`inferred`/`reported`). **D149** makes deterministic parse first a standing
decision. `§11.4` already records that a 300-page probe found `OPTIONS` in 57 pages, that `mandoc
-T` has "no JSON", and that `-T tree` is "subject to change"; it routes the parse through
`mandoc -T markdown`/`-T html` or `libmandoc`. `§32.3` item 1 prescribes `mandoc -T utf8`/`-T
tree` — and that "never rendered through overstrike" claim is contradicted by the measurement in
R-PROG-3 §5.5.

### 3.2 State of the field

- **mdoc(7)** (man.openbsd.org, read 2026-12-23): `.Fl` "Command-line flag or option … prints a
  hyphen-minus", `.Op` "Optional part of a command line … prints the argument(s) in brackets",
  `.Sh` begins a section, and a canonical section order (NAME, SYNOPSIS, DESCRIPTION,
  IMPLEMENTATION NOTES, CONTEXT, ENVIRONMENT, FILES, EXIT STATUS, EXAMPLES, DIAGNOSTICS, ERRORS,
  SEE ALSO, STANDARDS, HISTORY, AUTHORS, CAVEATS, BUGS, SECURITY CONSIDERATIONS). The macro set is
  semantic — this is why mdoc is parseable and troff-in-man is not.
- **mandoc(3)** (Debian manpages, snippet 2026-12-23): "The mandoc library parses a UNIX manual
  into an abstract syntax tree"; nodes are `roff_node` with element/root/text types, `block/head/
  body/tail`, the generating macro in `tok`; text nodes carry non-printing markers `ASCII_NBRSP`,
  `ASCII_HYPH`, `ASCII_BREAK` and raw roff escapes that must be resolved with `mandoc_escape(3)`.
- **mandoc(1)**: `-T tree` prints "meta data found in the mdoc prologue, on the man(7) TH line, or
  the fallbacks"; flags `BROKEN`, `NOSRC`, `NOPRT`; "The exact format is subject to change, so
  don't write parsers for it". `-T` supports ascii, html, locale, man, markdown, pdf, ps, tree,
  utf8, lint; no JSON.
- **man-db/groff**: man-db 2.13.1 + groff 1.23.0 on Ubuntu 26.04 (measured); the roff pipeline is
  nroff + tbl/eqn preprocessors and terminal output, i.e. a *renderer*, not a structural parser;
  man(7) pages carry `.TP` tagged paragraphs instead of an AST.
- **Prior art** (read 2026-12-23, §5.5 for the table): explainshell stores pages as
  `mandoc -T markdown`; h2o/d2o parse `--help` first with man fallback; ljh-sh/roff and callpact
  parse the source (callpact's tier 1 is per family: Man, BSD Usage, GNU, Click, Cobra, Clap);
  clinspector prefers introspection over text; help2man/click-man generate man pages; docopt and
  argbash treat usage text as the parser spec.

## 4. Fan-out method and yield

| Provider | Calls | Results | Zero-result calls | Failures | Median latency |
|---|---|---|---|---|---|
| research (fused) | 8 | 160 | 0 | 0 | 1,608 ms |
| brave | 8 | 159 | 0 | 0 | 879 ms |
| exa | 8 | 159 | 0 | 0 | 666 ms |
| parallel | 8 | 158 | 0 | 0 | 751 ms |
| keenable | 8 | 80 | 0 | 0 | 724 ms |
| tavily | 8 | 160 | 0 | 0 | 391 ms |
| firecrawl | 8 | 0 | 8 | 8 (`empty stdout`) | 543 ms |
| donsetch (intent=code) | 8 | 84 | 0 | 0 | 20 ms |

64 calls, 936 results, **597 unique URLs**, 8 primary pages read. Angles: B1 section conventions ·
B2 mandoc tree/mdoc macros · B3 prior art · B4 groff/man-db rendering · B5 help-text parsing ·
B6 failure modes · B7 DocBook/texinfo generation · B8 LLM extraction. Raw:
`data/program-surface/R-PROG-4-fanout.jsonl`, `-summary.json`.

## 5. Findings

### 5.1 `Q4.a` — the section model, measured over 3,008 pages

`PROG-r4-manstructure.py` → `PROG-r4-manstructure.json` (`/usr/share/man`, macOS 27.3.1, 2026-12-23):

| Section | pages | % | | Section | pages | % |
|---|---|---|---|---|---|---|
| NAME | 2,767 | 92.0 | | SEE ALSO | 1,505 | 50.0 |
| DESCRIPTION | 2,695 | 89.6 | | EXAMPLES | 531 | 17.7 |
| SYNOPSIS | 2,127 | 70.7 | | HISTORY | 441 | 14.7 |
| OPTIONS | 410 | **13.6** | | FILES | 355 | 11.8 |
| COMMANDS | 104 | 3.5 | | EXIT STATUS | 183 | 6.1 |
| DIAGNOSTICS | 135 | 4.5 | | ENVIRONMENT | 166 | 5.5 |
| AUTHORS | 140 | 4.7 | | BUGS | 200 | 6.6 |
| STANDARDS | 123 | 4.1 | | NOTES / ERRORS | 106 / 14 | 3.5 / 0.5 |

Structural facts behind those percentages:

| Property | Count | Consequence for a parser |
|---|---|---|
| prologue `.Dd` (mdoc) | 1,343 | mdoc tree gives semantic macros |
| prologue `.TH` (man) | 1,374 | man(7): `.TP` paragraphs, no AST |
| **no prologue at all** | 291 | mandoc falls back; meta empty or comment-derived |
| prologue at line ≥100 (licence preamble first) | **863** | never read "the first lines" to find the header |
| `.so` alias stubs at line 1 | **239 (8 %)** | resolve the target outside the section dir |
| `.It` list items | 19,739 on 775 pages | the real option table |
| `.TP` tagged paragraphs | on 863 pages | the man(7) option table |
| `.Fl` / `.Ar` / `.Op` / `.Cm` | 4,836 / 5,629 / 5,281 / 2,142 | arity and kind live here |
| `.Ev` / `.Pa` / `.Xr` | 471 / 1,389 / 6,741 | environment, files, see-also, without prose |
| `.TS` tables / non-ASCII in first 4 KB | 29 pages / 84 pages | `(tbl)` nodes; not pure ASCII |

### 5.2 `Q4.b` — `mandoc -T tree`: shape and yield

A tree dump opens with six meta lines (`title`, `name`, `sec`, `vol`, `os`, `date`), then one node
per line — `Sh (block) *32:2` → indented `Sh (head)`/`Sh (body)`, `It (block)` with head/body, text
leaves `NAME (text) 29:5`, flags `*` (new input line), `NOSRC` (synthesised), `BROKEN`, `NOPRT`,
`ID=HREF`, and `(comment)` nodes (licence blocks appear as 20+ comment nodes). `tar.1` shows the
semantics directly: `Op (block)` → `Fl (elem) c` → `Ar (elem) bundled-flags`, i.e. `[-c arg]`.

The try-out parser (slice `Sh` blocks by node indentation; inside `OPTIONS`, read `It` blocks):

| page | sections found | option items extracted |
|---|---|---|
| sips.1 | 6 (`NAME SYNOPSIS DESCRIPTION FUNCTIONS JAVASCRIPT OPTIONS`) | **39** — but labels came out as `dpiHeightfloat`, `read\x1conly` |
| shazam-custom-catalog-create.1 | 6 | 3 (`-m,--media-items…`, `-o,--output…`, `-s,--signature-asset…`) |
| zfgrep.1, jot.1, ipcs.1, tsort.1 | 8–10 each | 0 (options are `.TP`-style prose or absent) |
| snquota.1, trap.1, cvmkdir.1 | 0 — these are `.so` stubs (one an out-of-tree acfs path, one `man1/builtin.1`) | 0 |
| streamzip.1 (Pod::Man), ippfind.1 | 0 — **man(7) pages: the tree spells their sections `SH`, not `Sh`** | 0 |
| siriactionsd.1 | 3 | 0 |

**2 of 12 pages yielded option items** — precisely the 13.6 % `OPTIONS` class. The lessons are
that the tree is fine (sections recovered for 7/12, the 5 misses being 3 `.so` stubs and 2 man(7)
pages), that a parser must accept **`Sh` and `SH`** (1,374 of 3,008 pages are man(7); matching
`Sh` alone drops 46 % of the corpus), and that **the slice must be "every `It`/`TP` item anywhere",
with `Sh` as context**, not "the `OPTIONS` section".

### 5.3 `Q4.c` — renderers and other formats

- macOS: `man` is a mandoc renderer — `man -P cat` and `mandoc -T utf8` are byte-identical on the
  pages tested (18,618 B for zfgrep, 1,630 backspaces each); `-T ascii` also overstrikes;
  `col -b` removes them (14,187 B); `mandoc -T markdown` is clean and human-readable
  (`# NAME`, `**tar** - manipulate tape archives`); `-T html` 74,747 B for `tar.1`; `-T json`
  `BADARG`.
- Ubuntu 26.04 container: `man-db` 2.13.1, `groff` 1.23.0, GNU `info` 7.2, `mandoc` packaged (tree
  works, 78,177 B for `printf.3`; `-T markdown` returned 0 B in that build). Pages are `.gz`, 3,585
  entries with 1,686 symlinks, 17 locale dirs. man-db is a renderer + `whatis` index; it offers no
  structural AST, so the Linux path is `mandoc` (or `libmandoc`) for structure and man-db only for
  resolution/`man -w`.
- Other documentation formats: DocBook `refentry` → man (`db2x_docbook2man`); texinfo → `info`
  (10 files in the container); help2man/click-man/sphinx-click generate man from `--help` or a
  click app; docopt/argbash invert the direction (usage text is the parser spec).

### 5.4 `Q4.d` — help-text structure, measured signatures

First lines of real help on this host (2026-12-23) show the families a help parser must separate:

| Family | Signature (measured) | Example |
|---|---|---|
| BSD getopt | lowercase `usage:` + bracket grammar, usually stderr | `usage: git [-v \| --version] [-h \| --help] [-C <path>] …` |
| GNU (argparse/getopt_long) | `usage: prog [-h] …` then `positional arguments:` / `options:` | `usage: python3 [option] ... [-c cmd \| -m mod \| file \| -] [arg] ...` + `Options (and corresponding environment variables):` with `-b     : …` |
| clap | capitalized `Usage:`, multi-line continuations aligned, `Options:` / `Commands:` | `Rust's package manager` / `Usage: cargo [OPTIONS] [COMMAND]` / `       cargo [OPTIONS] -Zscript <MANIFEST_RS> [ARGS]...` |
| cobra/docker | `Usage:  docker [OPTIONS] COMMAND` (double space), `Common Commands:` | plus `A self-sufficient runtime for containers` |
| Go `flag` | prose line, then `Usage:` and **tab-indented** lines; flags → stderr, rc 2 | `go <command> [arguments]`, `Use "go help <command>" …` |
| npm | `npm <command>` then an inline subcommand table with two-column descriptions | `npm install        install all the dependencies …` |
| jq / custom | `Usage:\tjq [options] <jq filter> [file...]` (tab) | |
| man-page-shaped help | troff/mdoc text emitted by `--help` | `npm help install` → 48,916 B starting `NPM-INSTALL(1)` |

Common invariants: a usage line that repeats the program name; option blocks indented ≥2 columns
with a leading `-`; a blank line before each block; section words from a small vocabulary
(`Usage`, `Options`, `Commands`, `Arguments`, `Flags`, `Examples`, `Environment`). This matches
callpact's tier-1 list (Man, BSD Usage, GNU, Click, Cobra, Clap) and clinspector's list.

### 5.5 `Q4.e` — what prior art converges on

| Project | Input | Output | Notable |
|---|---|---|---|
| explainshell | bash query + stored man pages | per-argument explanation | stores `mandoc -T markdown` output; bashlex for the query; mixed-licence corpus |
| h2o / d2o | `--help` (default) or man (`--use-man`) | bash/zsh/fish/JSON | `--depth` default 4; admits non-standard help fails |
| roff (ljh-sh) | mdoc / man source | JSON, Markdown, HTML | "most common macros"; schema stable; handles `.Sh .Ss .Nm .Nd .It .Bl .El .Xr .Ev` |
| callpact | `--help`, man | structured metadata | three-tier deterministic; per-family tier-1 parsers |
| clinspector | Python CLI objects, else `--help` | `CommandInfo` dataclasses | introspection preferred over text parsing |
| help2man / click-man | `--help`, click app | roff | generation, the inverse path |
| docopt / argbash | usage text / template | parser (code) | proves usage text is formal enough to be a spec |

Convergence: **format-specific parsers for help, semantic macros for mdoc, man(7) treated as
prose, prose fields to a model** — the ordering §32.5 already states.

### 5.6 `Q4.f` — failure modes, with evidence

| Failure | Evidence | Mitigation |
|---|---|---|
| Licence preamble pushes the prologue down | 863 pages have `.Dd`/`.TH` at line ≥100; 291 have none | locate prologue by scan; never parse "first 10 lines" |
| `.so` alias stubs | 239 pages; `mandoc -T utf8` on `snquota.1` = 251 B of "See the file ../../…" | resolve target, store `docs.kind=alias` |
| Macro concatenation without spaces | `sips.1` labels `dpiHeightfloat`, `-m,--media-itemsmedia-items…` | render labels with mandoc spacing rules; treat `Ns` explicitly |
| Non-printing markers in text nodes | `read\x1conly` (`0x1c` = `ASCII_NBRSP`) | resolve with `mandoc_escape`-equivalent; strip before matching |
| Nested/column lists | `Bl -column` introduces multiple bodies; `BROKEN`/`ENDBODY` nodes exist for badly-nested blocks | follow `mdoc(3)` tree normal form; never assume flat lists |
| Lint noise | **382 of 400 pages** emit ≥1 message: "new sentence, new line" 1,182, "whitespace at end of input line" 1,132, "PP empty" 111, "Os Darwin (NetBSD)" 81, "missing manual title" 64 | parse tolerantly; lint is a QC signal, not a gate |
| Overstrike / unicode | 1,630 backspaces in `zfgrep(1)`; non-ASCII in 84 pages | `col -b` or `-T markdown`; never `-T utf8` raw (see R-PROG-3 §5.5) |
| Wrong form → truncated help | `git commit -h` 3,551 B rc 129 vs `git commit --help` 39,006 B; `go build --help` rc 2 while `go help build` works; npm `--help` 1,314 B vs `help install` 48,916 B | multi-form probing (R-PROG-3 §5.3); pick the longest valid output |
| Help is a man page | `npm help install`, `git help commit` | detect roff header, route to the man parser |

### 5.7 `Q4.g` — the extraction pipeline (proposed)

```
man source --resolve .so, find prologue--> mandoc -T tree --Sh/SH slices--> list items --> label assembly
help forms --shape class + family signature--> option blocks --------------------------------> (Fl/Ar/Op/Ns aware)
                            merge --> validate (name in source, cross-source) --> provenance --> LLM for prose only
```

Concretely, in the order the evidence supports:

1. **Static first.** Enumerate page by basename (`man -w`, not path guessing), resolve `.so`,
   `LC_ALL=C`, locate the prologue, and record the source sha256.
2. **Parse with a real parser.** `mandoc -T tree` on macOS/Linux when `mandoc` exists, else
   `libmandoc`; accept lint noise; keep `line:col` per node for provenance back to the source.
3. **Slice on `Sh`/`SS` blocks by canonical name**, but take **list items from every section**;
   `DESCRIPTION` is the default container for `.It`/`.TP` lists.
4. **Normalise the section tokens** — mdoc `Sh` and man(7) `SH` are different tokens in the tree.
5. **Build the label** from `Fl`/`Ar`/`Op`/`Cm`/`Brq`/`Ns` with mandoc's spacing semantics; derive
   arity from `.Op` nesting and the presence of `.Ar`; derive kind from `.Ar` name and `.Pa`/`.Dv`
   usage; take env from `.Ev`, files from `.Pa`, see-also from `.Xr`, exit status from `.Ex`/the
   EXIT STATUS body. These are the `parsed` fields.
6. **Same for help text**, but with a family classifier first (BSD / GNU / clap / cobra / Go /
   npm-style / man-shaped); on recognition failure, fall through to the model.
7. **Merge and validate**: option names must appear in the source text; arity conflicts between
   help and man are recorded, not resolved silently; every field carries its provenance.
8. **Residue only**: summary, effects, "what it is for", acceptance constraints, example meaning —
   the fields no macro encodes.

## 6. Try-outs and evaluation

| # | Try-out | Method | Result | Verdict | Artifact |
|---|---|---|---|---|---|
| 1 | Section census | direct read of 3,008 pages | §5.1 table | **accept** | `PROG-r4-manstructure.json` partA |
| 2 | Tree parse of 12 pages | `mandoc -T tree`, indentation-stack parser | sections 9/12, option items 2/12 | **accept the tree; reject heading-slicing** | partB |
| 3 | Lint census | `mandoc -T lint` on 400 pages | 382 with messages, top 5 counted | **accept**: tolerant parsing | partC |
| 4 | Rendering comparison | `man -P cat`, `col -b`, `mandoc -T utf8/ascii/markdown/html/json` | identity with man, backspaces, markdown clean, json absent | **accept**; contradicts §32.3 wording | partD |
| 5 | `man` resolution | `man -w`, `-M`, `-S`, `man -w 1 X` | section-qualified lookup picks the Xcode SDK page | **accept** | partE |
| 6 | Linux renderer stack | `ubuntu:26.04` container | man-db 2.13.1, groff 1.23.0, info 7.2, mandoc present | **accept**, with R-PROG-3's trap notes | `PROG-r3-linux-ubuntu2604d.txt` |

## 7. Observations

- The tree dump is cheap (a few KB per page) and its node grammar (`tok (type) flags`, indentation)
  is documented in mandoc(1), despite the manual's "don't write parsers for it".
- `mandoc -T markdown` is the pragmatic text path (clean, `# NAME` headings, what explainshell
  stores) but it flattens mdoc semantics into `**tar** …`, so it cannot give arity.
- The `OPTIONS` heading's rarity (13.6 %) is not a macOS quirk: the spec's own earlier probe found
  57 of 300. It also means most *model* extraction targets "the options" out of prose, which is
  where hallucinations will come from — hence D149's validation rule.
- `.Xr` (6,741 links → a see-also graph) and `.Ev` (471 env vars) are free `parsed` data with no
  model in the loop.
- macOS ships `mandoc` as the `man` renderer (no install needed); Linux needs the `mandoc` package.
- man(7) pages (1,374 with `.TH`) have no semantic structure; `.TP` paragraphs need the "next line
  is the description" heuristic → `inferred` unless the head text is a `-flag`.

## 8. Suggestions

1. **S1 — Make "list item, not heading" the extraction rule** (days) — slice `Sh` blocks but read
   every `It`/`TP` item; expect `OPTIONS` on ~14 % of pages only. Implies: §32.5 (a) and the
   harvest pipeline.
2. **S2 — Use the tree, not the heading index** (days) — `mandoc -T tree` (or libmandoc) as the
   primary structural source on both OS families, with `-T markdown` as the prose fallback and
   `-T html` only for rendering. Implies: §32.3 item 1 / §32.5 correction of "markdown/html or
   libmandoc".
3. **S3 — Add the alias/prelude/prologue normaliser** (days) — resolve `.so` (8 % of pages), find
   the prologue past licence comments (29 % of pages), strip non-printing markers before matching.
   Implies: new §32.3.2 "man source normalisation"; R-PROG-8 dataset quality.
4. **S4 — Adopt a help-family classifier table** (days) — BSD/GNU/clap/cobra/Go/npm/man-shaped
   signatures as in §5.4, plus the man-shaped-help detector. Implies: §32.5 (b) front matter;
   R-PROG-5.
5. **S5 — Route man-shaped help and subcommand help to the same parser** (days) — npm/git
   subcommand help is a man page; emit one `ProgramSpec` per subcommand from it. Implies: R-PROG-6
   recursion, §32.6.
6. **S6 — Treat lint as telemetry** (effort: <1 h) — record lint counts per page, never fail the
   parse; 96 % of pages produce at least one message. Implies: R-PROG-8 quality metrics.

## 9. Summary

- Sections, over 3,008 pages: NAME 92.0 %, DESCRIPTION 89.6 %, SYNOPSIS 70.7 %, **OPTIONS 13.6 %**,
  SEE ALSO 50.0 %, EXAMPLES 17.7 %, ENVIRONMENT 5.5 %, EXIT STATUS 6.1 %, FILES 11.8 %.
- The option table is `.It` (19,739 items / 775 pages) and `.TP` (863 pages); `.Fl/.Ar/.Op` encode
  arity and kind; `.Ev/.Pa/.Xr` give env, files, see-also. Prologues: 1,343 mdoc / 1,374 man(7) /
  291 none; 239 `.so` aliases; 863 at line ≥100.
- `mandoc -T tree`: meta + node-per-line AST (`Sh` ≠ `SH`); sections 7/12 (misses: 3 `.so`, 2
  man(7) `SH`); `-T json` absent; heading-slicing yielded options for 2/12; `-T utf8` overstrikes.
- Lint: 382/400 pages noisy — parse tolerantly. Prior art converges on per-family help parsers,
  mdoc macros, man(7) as prose, model for residue.
- Pipeline: resolve → parse tree → `Sh`/`SH` slices → every list item → label assembly → validate
  → model for prose only.

## 10. Conclusion

Adopt a **tree-first, item-centric** parser: `mandoc -T tree` (or libmandoc) for structure, list
items from any section as the option source, `.Ns`-aware label assembly for arity/kind, a family
classifier for help text, and the LLM restricted to prose. §32.5/D149 have the order right; what
changes is the **slicing unit** (item, not `OPTIONS`), the **renderer** (tree, not `-T utf8`), and
a mandatory **normaliser** for aliases and prologues. What would change this: a 200-page benchmark
against a `libmandoc` consumer, and reading callpact's tier 3.

## 11. Sources

Primary (read 2026-12-23): mandoc(1) manpages.debian.org/trixie/mandoc/mandoc.1.en.html ·
mandoc(3) manpages.debian.org/testing/libmandoc-dev/mandoc.3.en.html · mdoc(7)
man.openbsd.org/mdoc.7 · man-pages(7) man7.org/linux/man-pages/man7/man-pages.7.html ·
explainshell, h2o, d2o, roff (ljh-sh) READMEs · callpact (docs.rs/callpact) · clinspector ·
help2man · click-man / sphinx-click · docbook2man · argbash. Secondary: HN/dev.to threads on
man-page parsers (listed, not relied on).
Measured: `data/program-surface/PROG-r4-manstructure.{py,json}`,
`PROG-r3-linux-ubuntu2604d.txt`, `PROG-r3-helpforms-programs.json`. UNVERIFIED: callpact tier 3.

## 12. Proposed change list

| Target | Change |
|---|---|
| spec §32.5 (a) | state that list items (`.It`/`.TP`) in **any** section are the option source; `OPTIONS` heading appears on 13.6 % of pages |
| spec §32.3 item 1 / §32.5 | primary structural source = `mandoc -T tree` or `libmandoc`; `-T markdown` prose fallback; drop `-T utf8`; note `-T json` does not exist |
| spec §32.3 (new §32.3.2) | man-source normalisation: `.so` resolution (8 %), prologue location past licence comments (29 %), non-printing marker stripping |
| spec §32.6 | subcommand help that is a man page (`npm help install`, `git help commit`) goes to the same parser |
| roadmap R-PROG-5 | take arity/kind from `.Op` nesting + `.Ar`, not from prose |
| roadmap R-PROG-7 | the model's residue is summary/effects/acceptance; names must be source-validated (D149) |
