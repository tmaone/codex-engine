# 2-R46 — Software leverage: what already exists that we can ingest or run at build time

| Field | Value |
|---|---|
| Item | research `2-R46`, owner-directed 2026-12-25: "help2man, pod2man, asciidoctor, mdoc are generators we already saw; what else exists — ShellCheck, carapace and similar". A survey of every tool, dataset and repository that can capture, extract, parse, enrich, validate or populate CLI/system documentation at **build time** for the 9,503 cards × 8 families × 3 levels. |
| Feeds | protocols `22` (dataset), `23` (cards), `24` (graph), `25` (configuration state), `26` (lingual), `27` (documentation corpus); sits under `2-R28` (source yield), `2-R38` (label map), `2-R41` (operational surface), `2-R43` (lingual study). |
| Date | 2026-12-25 |
| Artifacts | `docs/2-research/data/program-surface/LEVERAGE-sources.json` (119 sources, one record each), `LEVERAGE-candidates.json` (79 GitHub repos with verified stars/licence/last-push/archived), `LEVERAGE-ingest-plan.json` (phases, yields, volumes, licence flags) |
| Method | 31 `web_search_plus(mode=research, count=8–10)` queries across providers (tavily/exa/brave/firecrawl), `gh api` metadata on 79 repos on 2026-12-25, `gh api` git-tree counts for 12 repositories, and **local downloads with counts**: Homebrew `formula.json`/`cask.json`, `anotherhadi/nix-json` release assets, Debian `Contents-arm64.gz` (trixie main), Arch `core.files.tar.gz`, tldr trees; plus name-overlap measurement against our own `data/programs/*/programs/*` (9,174 dirs, 4,456 unique names). |
| Not a distribution audit | nothing here is proposed for redistribution. Every entry is either a build-time source of records or a tool we run; licence flags are the ones that would bite if derived text shipped. |

## 1. Verdict

The ecosystem is **rich exactly where our corpus is thin and empty where our corpus is rich**, and no one has built the thing we actually need.

- **Program-level option metadata, outside our 8 families.** Completion specs are the largest machine-readable description of flags in existence: carapace-bin carries 1,400+ hand-written completers with a one-line description per flag and the value completions; Fig's archived repo carries 1,484 TypeScript specs with subcommand trees, arg descriptions and generators. Together they reach **543 of our 4,456 unique program names (12.2 %)** — developer and CLI tools (git, docker, kubectl, aws, apt, arch…), i.e. precisely the programs whose man pages and `--help` we already have in bulk. Useful for descriptions, not for breadth.
- **Examples and human phrasing.** tldr reaches **1,120 of our names (25 %)** with short, translated (44 languages, 35,897 pages) example-plus-gloss pairs. That is the best public source of "what a program is used for and how", and the natural seed for protocol 26 assets and a-priori eval prompts.
- **System-level configuration schemas exist, as Nix.** NixOS options JSON gives 22,628 typed options with default, example and description; home-manager 4,561; **nix-darwin 1,080 — the only typed schema of macOS `defaults`/launchd/dock behaviour that exists**. Nothing equivalent exists for the Debian/Fedora/Arch world except the man 5 pages themselves. This is the single biggest lever for protocol 25's system domain (and for the 8 undocumented knobs of 2-R43).
- **Package metadata is cheap and large.** Homebrew: 8,803 formula descriptions, 545 with caveats (caveats are free prose about config files, env vars and services). AppStream/DEP-11 gives long descriptions. Repology normalises names and licences across 120+ repositories. Nixpkgs 130k package records.
- **Corpora of man pages** are enormous (manned.org indexes 10.5M page *versions*; man.archlinux.org 85,719 pages; xcode-man-pages 14,003 pages incl. man2/3) but they are the *same* man pages we already parse from 44,791 local pages. Their value is the missing levels and versions, not new fields.
- **Intrusive observation** (strace, opensnoop, dtrace, shellcheck AST, bashlex) is the only source that can say what a program *actually reads*, and **nobody has published a dataset of it**. Every "uses" dataset in existence is natural-language-to-command (NL2Bash and successors). That pass remains ours to build; ShellCheck/shfmt/bashlex are the tools that make it cheap for script programs, strace/opensnoop for the rest.
- **Standards and new specs** (clig.dev, POSIX Utility Syntax Guidelines, GNU coding standards, man-pages(7), plus a 2025–26 wave of machine-readable CLI schemas: UAPI.18 CLI-Introspection, cli-schema, cmdspec, clispec.dev) are worth mirroring field-for-field so our cards are not missing an aspect — UAPI.18 and cli-schema both model `reads`/`writes`, `env`, `exit status` and `safety`, which is our protocol 25 direction.

### Top-10 to ingest at build time (priority order)

| # | Source | Licence | Size / counts | Feeds | First action |
|---|---|---|---|---|---|
| 1 | **tldr-pages** | CC-BY-SA-4.0 | 4,855 common / 7,597 English pages, 44 languages, 35,897 translations; 1,120 of our names | 22 examples → 26 asset seeds, 23.usage/synopsis labels, a-priori eval | `git clone --depth 1`; parse `-`/`{{}}` tokens into argv templates |
| 2 | **carapace-bin** | MIT | 1,404 completer names, 15,858 Go files; 517 of our names | 23 options[].description/forms/arity, 24 subcommand nodes | clone, build `--list`, scan `completers/*/*/*.go` for `ActionFlags{…}` descriptions |
| 3 | **withfig/autocomplete** | MIT (archived 2025-05-05) | 1,484 specs, 1,434 names; 179 of our names; 286 shared with carapace | 23 arg/subcommand descriptions, 27 | pin commit, parse `src/**/*.ts` (or the published npm build) |
| 4 | **NixOS + home-manager + nix-darwin options JSON** | MIT | 22,628 / 4,561 / 1,080 options, 99.97 % with description, 7,869 with example | 25 system + user config schema (types, defaults, precedence) | download the three JSONs; one record per option path |
| 5 | **Homebrew formula API** | data; per-formula licence | 8,803 desc, 545 caveats, 495 deprecated; 32.9 MB | 23.synopsis, 25 (caveats → config/env hints), 22 (non-OS layer) | `formula.json`; map caveat sentences to FILES/ENVIRONMENT candidates |
| 6 | **Linux man-pages upstream + `manpages-dev`/`manpages-posix`** | per page BSD/MIT/GFDL | fills man2=1 / man3=17 on Ubuntu (protocol 27 §6) | 27 development level | tarball man-pages-6.x + the doc packages already in the harvest plan |
| 7 | **xcode-man-pages** | Apple text, local-only | 14,003 HTML; Xcode 27.3 | 27 development level on macOS (absent today) | clone `docs/`, strip HTML → doc records, `redistribute:false` |
| 8 | **Kconfig DB (kconfiglib) + sysctl.guide/systeroid + udev hwdb/modinfo** | ISC / GPL-2.0 / Apache-2.0 | ~18k Kconfig symbols, ~1,500 sysctls, hwdb/alias tables | 25 system knobs and defaults | build the JSON DB from a pinned kernel; harvest `sysctl -a`, `modinfo`, hwdb dumps |
| 9 | **Ownership indexes**: Ubuntu `commands.db`, Debian Contents, Arch `.files`, nix-index | facts (no copyright) | Contents arm64: 12.6M rows / 1.8 MB gz; core.files 900 pkgs | 22 (owner, un-installed paths), 27 doc-to-package links | pull four files; one SQLite `path → package → description` |
| 10 | **NL2Bash `data/bash` + UnixMan Corpus + navi cheats** | MIT (data) / academic / CC0 | ~12k pairs, ~10k man-mined pairs, community cheats | 26 intent seeds, a-priori prompts, "how it is used" prose | `git clone`, filter to our program names, store with source spans |

Runners-up, each one step behind: **launchd.plist(5) mdoc** and **nix-darwin** for macOS system keys (already inside #4/#8), **AppStream DEP-11** long descriptions, **explainshell's** parsed man-page options (GPL-3.0, needs review), **systemd man XML** (508 pages), **cheat/cheat + cheat.sh** (MIT, 1,000+ commands).

Measured reach (computed locally against `data/programs`):

| Source | names known | of our 4,456 unique names | share |
|---|---|---|---|
| carapace-bin for 2026-12-25 | 1,404 | 517 | 11.6 % |
| withfig/autocomplete 2026-12-25 (archived) | 1,434 | 179 | 4.0 % |
| carapace ∪ fig | 2,552 | **543** | **12.2 %** |
| tldr English pages | 7,597 | **1,120** | **25.1 %** |

## 2. What is already ours, and what "mapping to our protocol" means

Read for this survey: protocols 22–27 and the 2-R28 census. Already consumed, and therefore *not* re-proposed here:

- **man pages** — 44,791 pages parsed with `mandoc -T tree`, 0 failures; sections, `Fl` counts, ENVIRONMENT/FILES presence per family (2-R28 §4).
- **completions** — 1,583 files, 1,422 programs, 23,613 names, 8,550 descriptions, 5,125 arities from zsh `_arguments`, fish `complete`, bash word-lists (2-R28 §3). R38 turns those into the label map.
- **whatis/index.db**, package `descriptions.tsv`, `/usr/share/doc`, `--help` forms (protocol 22 §4 steps 3–4), binary `strings` (2-R28 §6).
- **system level** started (2-R43: 197 macOS / 248–364 Linux man 5 pages, 82 knobs indexed).

Leverage therefore means one of four things, and the catalogue's `maps to` column names the protocol a source feeds:

| Verdict | Meaning |
|---|---|
| **INGEST** | a build-time source: pull now, derive records, keep the manifest. The body of §3 tables. |
| **USE** | a tool we run during the build (parser, linter, tracer, generator-as-oracle) rather than a corpus. |
| **REFERENCE** | a standard, an index or an upstream we consult to shape fields or to check a record; not ingested. |
| **SKIP (reason)** | dead, redundant, or a generator with no data. |

Protocol numbers in `maps to`: **22** dataset/documents level, **23** card fields, **24** graph nodes/edges, **25** configuration state (declared plane), **26** lingual assets, **27** documentation corpus.

## 3. Catalogue

One table per domain. `effort` is S (≤1 day of build work), M (2–4 days), – for reference-only. Stars and last-push are as returned by the GitHub API on 2026-12-25; counts marked in the `activity / size` column were computed locally (§4).

### A. Man/roff tooling and corpora

| # | name | URL | what it gives | licence | activity / size | maps to | verdict | effort |
|---|---|---|---|---|---|---|---|---|
| A01 | **mandoc** | https://mandoc.bsd.lv/ | man/mdoc → tree, markdown, html; -T lint style check; makewhatis/mandoc.db index | ISC (OpenBSD) | in OpenBSD base; openbsd/src ★3,985, push 2026-12-25; 44,791 pages parsed, 0 failures (2-R28) | 27, 23 | USE | S |
| A02 | **groff** | https://www.gnu.org/software/groff/ | reference renderer; groff -Thtml/utf8, -ww -z lint; groff_man_style(7) is the man(7) style guide | GPL-3.0+ | GNU release series; stable | 27, 22 | USE | S |
| A03 | **man-db (mandb, whatis, apropos, man -w)** | https://gitlab.com/cjwatson/man-db | index.db + whatis.db: page inventory with one-line summaries; man -w/-k | GPL-2.0+ | active (Debian/Debian-adjacent maintainer); already harvested: whatis/index.db per family (CENSUS-whatis) | 27, 23.synopsis | USE | S |
| A04 | **Linux man-pages (mkerrisk/man-pages)** | https://www.kernel.org/doc/man-pages/ | upstream roff source of Linux §2/§3/§5/§7/§8 pages, incl. the pages the base images lack | per-page: BSD/MIT/GFDL (man-pages(7)); check per file | man-pages 6.x; git.kernel.org; GitHub mirror ★392; ~1,000+ pages in the project; §2/§3 = the missing development level | 27 (development) | INGEST | S |
| A05 | **xcode-man-pages (keith)** | https://github.com/keith/xcode-man-pages | HTML export of every man page bundled with Xcode, incl. man2/man3/man3tcl: fills the macOS development level | Apple documentation — proprietary; local use only, no redistribution | ★76, Python/Shell, Xcode 27.3 export in tree; 14,003 HTML pages | 27 (development, macOS) | INGEST (local only) | M |
| A06 | **apple-oss-distributions/launchd** | https://github.com/apple-oss-distributions/launchd | mdoc source of launchd.plist(5)/launchctl(1); the only complete key-by-key schema for launchd jobs | APSL-2.0 (Apple open source) | ★49, last push 2021-10-06 (static, authoritative); ~1 man page, ~90 keys | 25 (system), 27 | INGEST | S |
| A07 | **Apple open-source orgs (apple-oss-distributions/*)** | https://github.com/apple-oss-distributions | mdoc sources for Darwin system components whose man pages are not on the host (launchd, xnu, sysctl-adjacent tools) | APSL-2.0 per repo | many repos, mostly idle (2021 era); dozens of man pages | 27 (system/dev), 25 | INGEST (selective) | M |
| A08 | **keith/dyld-shared-cache-extractor** | https://github.com/keith/dyld-shared-cache-extractor | extract dylibs from the macOS dyld shared cache (system libraries have no file on disk since Big Sur) | MIT | ★590, push 2023-12-11 | 27 (system docs of /System tools), 23.strings | USE | S |
| A09 | **pandoc** | https://github.com/jgm/pandoc | roff/mdoc ↔ markdown/html/docbook conversion; second opinion renderer | GPL-2.0+ | ★47,383, push 2026-12-24 | 27, 23 | USE | S |
| A10 | **ronn / ronn-ng** | https://github.com/apjanke/ronn-ng | Markdown → man(7) generator; identifies markdown-authored pages | MIT | ronn ★1,409 (stale 2022-01-29); ronn-ng ★98, push 2026-12-04 | 27 (provenance of generated pages) | USE | S |
| A11 | **scdoc** | https://git.sr.ht/~sircmpwn/scdoc | scdoc(5) markup → man(7); used by sway/wlroots/zig ecosystem; .scd sources ship in some sdists | MIT | sr.ht, actively maintained C99 | 27 (provenance) | REFERENCE | S |
| A12 | **help2man** | https://www.gnu.org/software/help2man/ | generates a man page from --help/--version; re-running it against our captured help gives a DIFF against the shipped page → drift and coverage signal | GPL-3.0+ | GNU; long-stable | 23.synopsis, 27 (man↔help disagreement) | USE | M |
| A13 | **Pod::Man (pod2man)** | https://metacpan.org/pod/Pod::Man | perl POD → man; some distros ship .pod sources alongside .1 (a second, richer source of the same text) | Perl (Artistic/GPL) | core module | 27 (source text), 23 | USE | S |
| A14 | **asciidoctor + manpage backend** | https://github.com/asciidoctor/asciidoctor | AsciiDoc → man; the NixOS module docs are generated this way (optionsAsciiDoc), so the source markup is a schema, not only prose | MIT | ★5,230, push 2026-12-24 | 27, 25 | USE | S |
| A15 | **docutils (rst2man)** | https://docutils.sourceforge.io/ | reStructuredText → man(7); python ecosystem ships .rst next to generated .1 | public domain / PSF-style | active mirror docutils/docutils ★70 (code on SourceForge) | 27 (provenance) | USE | S |
| A16 | **go-md2man** | https://github.com/cpuguy83/go-md2man | markdown → roff; ubiquitous in Go projects (docker, containerd) | MIT | ★275, push 2025-11-24 | 27 (provenance) | REFERENCE | S |
| A17 | **lowdown** | https://kristaps.bsd.lv/lowdown/ | C markdown → roff (-man/-mdoc); small, no deps | ISC/BSD | active | 27 | REFERENCE | S |
| A18 | **roff-cli (ljh-sh/roff)** | https://github.com/ljh-sh/roff | man page → JSON/markdown; a rival structured extraction to our roff.py | Apache-2.0 | ★5, created 2026-02-23 | 27, 23 | REFERENCE | S |
| A19 | **golang-gtroff (arran4)** | https://github.com/arran4/golang-gtroff | pure-Go roff parser with explicit ENVIRONMENT/FILES extraction and a query selector | GPL-3.0 | ★1, 2022→, GPL | 23 (env/config), 27 | REFERENCE | S |
| A20 | **explainshell (idank)** | https://github.com/idank/explainshell | manpage option extractor + bashlex matcher + SQLite of parsed man pages; the largest public man-page→option corpus | GPL-3.0 | ★14,401, push 2026-08-26; option records for a large slice of Linux man pages (site says "thousands") | 23 (options), 22, 27 | INGEST (parsed options as cross-check) | M |
| A21 | **tldr-pages** | https://github.com/tldr-pages/tldr | short examples with one-line descriptions per command, 44 languages; the best public command→example corpus | CC-BY-SA-4.0 | ★64,523, push 2026-12-25; 4,855 common pages; 7,597 English pages; 35,897 translated pages in 44 languages; 1,120 of our 4,456 names (25%) | 26 (examples/seeds), 22, 23.usage | INGEST | M |
| A22 | **manned.org** | https://manned.org/ | index of 10.5M man-page versions of 484,564 pages across ~all distro releases — a version-diff corpus | site data; pages carry their upstream licence | live; aggregates Debian/Fedora/Arch/Alpine/CentOS/…; 10,497,789 versions / 484,564 pages / 2.4M packages | 27, 24 (cross-version drift) | REFERENCE | - |
| A23 | **man.archlinux.org (archmanweb)** | https://man.archlinux.org/ | every man page in Arch packages, addressable, no JS | archmanweb code: check repo; pages per upstream licence | archlinux/archmanweb live; 85,719 pages + 9,132 symlinks from 3,809 packages | 27 | REFERENCE | - |
| A24 | **manpages.debian.org** | https://manpages.debian.org/ | complete Debian man-page repository, stable URL schema /<suite>/<pkg>/<page>.<sec>.<lang>.html | per-page | live; all Debian suites, all languages | 27 | REFERENCE | - |
| A25 | **man7.org** | https://man7.org/linux/man-pages/ | Linux man-pages project + curated third-party pages; per-project source index (dir_by_project.html) | per-page | live, updated with man-pages releases; ~10k curated pages (ArchWiki count) | 27 | REFERENCE | - |
| A26 | **manpages.ubuntu.com, manpagez, linux.die.net** | https://manpages.ubuntu.com/ | mirrors of Ubuntu/macOS/Linux pages | per-page | manpagez/die.net often stale | 27 | REFERENCE | - |
| A27 | **freebsd-src / openbsd src** | https://github.com/freebsd/freebsd-src | mdoc sources of BSD userland: the closest documentation to macOS BSD-derived tools | BSD-2-Clause | ★9,554, active; thousands of mdoc pages | 27 (system/dev, BSD) | INGEST (selective) | M |
| A28 | **Linux kernel Documentation (docs.kernel.org)** | https://docs.kernel.org/ | RST docs: sysctl, kconfig, module params, driver APIs — the development + system level of the kernel | GPL-2.0 (kernel docs) | kernel releases; ~3,000 RST files (kernel Documentation/) | 27 (development), 25 (knobs) | INGEST | M |
| A29 | **UnixMan Corpus (Richardson & Kuhn, LREC 2014)** | https://aclanthology.org/L14-1635/ | parallel English-description → command-example pairs mined from man pages, labelled by domain entity | academic release (cite) | 2014, static; hundreds of command/entity types | 26 (intent), 22 | REFERENCE | S |

Reading: the generators (help2man, pod2man, asciidoctor, scdoc, ronn, rst2man, go-md2man, pandoc) produce *no new information*; their value is as **oracles** — re-generating from our captured `--help` and diffing against the shipped page gives a drift signal and a disagreement record. The only corpora with content we do not have are the **development-level** sources: Linux man-pages §2/§3, the kernel's RST docs, and Apple's Xcode man pages (14,003 pages, absent from the baseline). explainshell is the one prior project that parsed man pages into option records at scale, and is worth a licence review before its SQLite store is used as a cross-check.

### B. Completion-spec ecosystems

| # | name | URL | what it gives | licence | activity / size | maps to | verdict | effort |
|---|---|---|---|---|---|---|---|---|
| B01 | **carapace-bin** | https://github.com/rsteube/carapace-bin | hand-written flag/subcommand completion metadata with one-line descriptions per flag, for every shell; Go source, machine-readable-ish | MIT | ★2,052, push 2026-12-25; 1,404 completer names (15,858 .go files); 517 of our 4,456 names (11.6%); release v1.7.3 reports 856 commands / 822 non-bridge | 23 (labels/descriptions), 22, 27 | INGEST | M |
| B02 | **carapace-spec** | https://github.com/rsteube/carapace-spec | YAML spec format with schema.json: the machine-readable form of a carapace spec; the target format for our generated specs | MIT | ★37, push 2026-12-04; schema.json committed | 23, 26 (names), 27 | USE (schema) | S |
| B03 | **carapace-bridge** | https://github.com/rsteube/carapace-bridge | bridges existing ecosystems (clap, cobra, click, argparse, urfave) into carapace specs — read their metadata without building them | MIT | ★17, push 2026-12-04 | 23 | USE | S |
| B04 | **carapace (library)** | https://github.com/rsteube/carapace | completion engine + macros/conditions; the spec language semantics | Apache-2.0 | ★1,524, push 2026-12-25 | 23 | REFERENCE | S |
| B05 | **withfig/autocomplete (Fig specs)** | https://github.com/withfig/autocomplete | TypeScript completion specs: subcommands, options with names/descriptions/args/generators — the richest arg-description corpus | MIT | ★25,205, ARCHIVED, last push 2025-05-05; 1,484 spec .ts (1,434 names); 179 of our names; 286 shared with carapace | 23 (args, descriptions), 22, 27 | INGEST | M |
| B06 | **aws/amazon-q-developer-cli** | https://github.com/aws/amazon-q-developer-cli | successor of Fig; carries the spec corpus forward | Apache-2.0 | ★1,985, push 2026-12-08 | 23 | REFERENCE | S |
| B07 | **inshellisense** | https://github.com/microsoft/inshellisense | runtime that consumes Fig-style specs; shows the spec schema is alive | MIT | ★10,826, push 2026-12-22 | 23 | REFERENCE | S |
| B08 | **bash-completion** | https://github.com/scop/bash-completion | the bash completion corpus; mostly shell code (not machine-readable) but the option word-lists and _comp_* calls are parseable | GPL-2.0 | ★3,569, push 2026-12-25; 549 completion scripts (3.x layout: completions/, completions-core/) | 22, 23 (names) | INGEST (already harvested per family) | S |
| B09 | **zsh-completions (+ zsh builtin Completion/)** | https://github.com/zsh-users/zsh-completions | zsh _arguments specs carry name:description:action triples — the single densest description source we already parse | MIT-ish (repo NOASSERTION) | ★7,940, push 2026-12-25; 191 files under src/ | 22, 23 (descriptions) | INGEST (already harvested) | S |
| B10 | **fish completions (fish-shell/share/completions)** | https://github.com/fish-shell/fish-shell | complete -l --long-option ... --description "..." : description + arity on one line | GPL-2.0 (shell); completions per upstream | ★34,731, push 2026-12-23; 1,103 completion files in-tree | 22, 23 | INGEST (already harvested) | S |
| B11 | **cobra (GenManTree, GenMarkdownTree, completions)** | https://github.com/spf13/cobra | every cobra CLI can emit man pages + completions with Short/Long text: a generator AND a source of structured metadata | Apache-2.0 | ★45,006, push 2026-12-19 | 23, 27 | USE | S |
| B12 | **clap + clap_complete + clap_mangen** | https://github.com/clap-rs/clap | clap Command metadata → help, completions, roff man page (clap_mangen); derive(ValueEnum) provides value names | MIT/Apache-2.0 | ★17,083, push 2026-12-01; clap_mangen is a workspace member of clap-rs/clap | 23, 27 | USE | S |
| B13 | **click / typer** | https://github.com/pallets/click | completion + doc strings; typer rich help model | BSD-3 / MIT | click ★17,889; typer ★20,624; both push 2026-12 | 23 | USE | S |
| B14 | **argparse / argcomplete / shtab** | https://github.com/kislyuk/argcomplete | python CLIs: completions from parser; shtab emits bash/zsh with help= descriptions | Apache-2.0 / BSD | argcomplete ★1,599 push 2026-12-19; shtab ★490 push 2026-12-10 | 23 | USE | S |
| B15 | **jdx/usage** | https://github.com/jdx/usage | KDL spec for a CLI → man pages, completions, Fig specs; used by mise; a KDL spec is a candidate target format | MIT | ★1,109, push 2026-12-25 | 23, 27 | REFERENCE (format) | S |
| B16 | **cli-schema** | https://cli-schema.github.io/cli-schema/ | JSON schema for a CLI document (commands, params, intent, auth, env, output), CC0 | CC0 | draft v1; repo cli-schema/cli-schema ★0 | 23, 25 (env), G | REFERENCE | S |
| B17 | **cmdspec (docspack)** | https://docspack.dev/cmdspec/ | draft spec: words, value sources, reads/writes, exit status, safety; text CC-BY-4.0, schema MIT | CC-BY-4.0 / MIT | draft 0.x, 2026 | 23, 25 | REFERENCE | S |
| B18 | **UAPI.18 CLI-Introspection** | https://uapi-group.org/specifications/specs/cli_introspection/ | systemd-adjacent draft schema for `cmd __schema` JSON (the machine-readable equivalent of --help) | CC-BY-SA? (UAPI specs) verify before reuse | draft 0.0, WIP | 23, 27 (generated docs) | REFERENCE | S |
| B19 | **clispec.dev** | https://clispec.dev/spec/v0.2/ | agent-facing CLI contract (schema command, output shape, error kinds); positions itself above usage/Fig/carapace | site text (check terms) | v0.2 June 2026 | 23.outcome (exit status), 25 | REFERENCE | S |
| B20 | **h2o (yamaton/h2o)** | https://github.com/yamaton/h2o | extracts options/subcommands from --help or man and emits JSON or completions — a worked example of the parse we already do | MIT | ★1, push 2026-08-26 | 23 | REFERENCE | S |
| B21 | **flycomp** | https://github.com/HalFrgrd/flycomp | help/man → structured JSON spec → completions; another implementation to compare against | MIT | ★19, created 2026-06 | 23 | REFERENCE | S |
| B22 | **goreleaser** | https://github.com/goreleaser/goreleaser | generates man pages + completions at release time; explains why Go binaries already ship both | MIT | ★16,222, push 2026-12-24 | 27 | SKIP (generator; no new data) | S |

Reading: four different formats, four different values. **carapace-spec YAML** is the closest thing to a machine-readable target format with descriptions per flag and a JSON schema (`schema.json`); **carapace-bin** is the largest corpus but it is Go code (extraction = build + `--list`, or an AST scan of `completers/*/*/*.go` — 15,858 files). **Fig specs** are TypeScript, archived but MIT and forkable (the successor, aws/amazon-q-developer-cli, is Apache-2.0). Bash/zsh/fish completions are already harvested. Framework generators (cobra, clap/clap_mangen, click, argparse) matter because they *explain* why man pages and completions agree for large classes of programs — and give a writer of new specs a source of metadata. The 2025–26 schema wave (UAPI.18, cli-schema, cmdspec, clispec.dev, usage KDL) is held as REFERENCE: they describe the same surface we do, and their field lists are the cheapest audit of ours.

### C. Prior CLI-intent and example corpora

| # | name | URL | what it gives | licence | activity / size | maps to | verdict | effort |
|---|---|---|---|---|---|---|---|---|
| C01 | **NL2Bash (TellinaTool/nl2bash)** | https://github.com/TellinaTool/nl2bash | ~12k one-line Linux commands with expert English descriptions; 102 utilities | GPL-3.0 repo; data/bash separately MIT (2020-04-24) | ★526, push 2026-09-02; 12k pairs (10,594 in the common re-export); train/dev/test 10:1:1 | 26 (intent seeds), 22 | INGEST (data/ only, MIT) | S |
| C02 | **Tellina** | https://github.com/TellinaTool/tellina | NL→bash demo system on NL2Bash; entity recogniser for utilities/flags | GPL-3.0 | ★81, push 2024-05-03 | 26 | REFERENCE | S |
| C03 | **IBM/nl2bash-eabench** | https://github.com/IBM/nl2bash-eabench | execution-based NL2Bash benchmark: bash_1/2/3, 50 tests each (basic / system / multi-line) | Apache-2.0? (repo NOASSERTION) | ★6, push 2025-09-18; 150 tests | H (eval), 26 | REFERENCE | S |
| C04 | **tldr datasets (tldr-translation-pairs-gen, OPUS, Kaggle)** | https://github.com/tldr-pages/tldr/wiki/Datasets,-Models-and-Papers | official CSV/JSON/TMX exports of tldr pairs; the multilingual command corpus | CC-BY-SA-4.0 (content), tooling MIT | generated at tldr releases; 35,897 translated pages, 44 languages | 26 (non-English), 22 | INGEST (if multilingual is in scope) | S |
| C05 | **cheat/cheat + cheat/cheatsheets** | https://github.com/cheat/cheat | community cheatsheets (command → examples + prose), file per command | MIT | ★13,539, push 2026-05-19; cheatsheets repo ~120→hundreds of commands | 26, 22 | INGEST | S |
| C06 | **cheat.sh** | https://github.com/chubin/cheat.sh | unified API over tldr/cheat/how2/own sheets; "1000 most important UNIX/Linux commands" | MIT | ★41,936, push 2026-12-14; 1000+ commands, 56 languages | 26, 22 | INGEST (via API) | S |
| C07 | **navi (denisidoro/navi + denisidoro/cheats)** | https://github.com/denisidoro/navi | cheatsheets with typed argument suggestions (a config-like surface: options, args, examples) | Apache-2.0 (tool) / CC0 (cheats) | navi ★17,953; cheats ★157 CC0; community cheatsheets; navi-tldr-pages generator | 26, 22 | INGEST (cheats, CC0) | S |
| C08 | **pet** | https://github.com/knqyf263/pet | snippet manager (snippet + description + tag) | MIT | ★5,406, push 2026-03-13 | 26 | REFERENCE | S |
| C09 | **eg (srsudar/eg)** | https://github.com/srsudar/eg | curated examples per command, written as "examples" files | MIT | ★2,058, push 2025-02-06 | 26, 22 | INGEST (small) | S |
| C10 | **bropages** | https://github.com/idank/bropages | community "bro" examples; repo no longer resolvable | - | dead (404 via API) | 26 | SKIP (dead) | - |
| C11 | **how2** | https://github.com/santinic/how2 | StackOverflow answers wrapped as `how2 <question>` — natural-language → command pairs | MIT | ★5,758, push 2023-03-15 (stale) | 26 | REFERENCE | S |
| C12 | **NL2SH-ALFA / QuoteBench / BashBench / BashArena** | https://github.com/redwoodresearch/basharena_public | 2025–26 command-generation eval sets: 600 execution-checked pairs, 952 BashBench tasks, 56 quoting tasks, BashArena side tasks | MIT (BashArena) / paper-only | BashArena ★19, created 2025-12-11; 952 (BashBench), 600 (NL2SH-ALFA), 150 (eabench) | H, 26 | REFERENCE | S |
| C13 | **HuggingFace NL→bash sets (aelhalili, emirkaanozdemr, Eccentricity/bashbench2)** | https://huggingface.co/datasets/aelhalili/bash-commands-dataset | community prompt→command datasets, 6k–12k rows, no provenance | varies (often unstated) | mixed, 2026; 6k / 12k rows | 26 | SKIP (unprovenanced duplicates of NL2Bash) | - |
| C14 | **rivoluzione-informatica/bash-datasets** | https://github.com/rivoluzione-informatica/bash-datasets | convenience merge: NL2Bash 10,594 + tldr 28,894 + GTFOBins 817 + Atomic Red Team 983 (safe/unsafe labels) | MIT (aggregate) | 2026; 41k rows | 22, 26 | REFERENCE (uses the primary sources) | S |

Reading: NL2Bash is the only large expert-described corpus and its `data/bash` is separately MIT (the repo is GPL-3.0) — take the data, not the code. tldr translations are the only multilingual command corpus that exists. cheat.sh is an aggregator: prefer the sheet repos it aggregates (cheat MIT, navi cheats CC0, tldr CC-BY-SA) so licence and provenance stay clean. bropages is gone; how2 is stale.

### D. Introspection and provenance tools

| # | name | URL | what it gives | licence | activity / size | maps to | verdict | effort |
|---|---|---|---|---|---|---|---|---|
| D01 | **strace** | https://github.com/strace/strace | syscall trace: openat/read/write, execve env — observed reads/writes/writes per invocation; -y, -f, -e trace=%file | LGPL-2.1+/GPL | ★2,748, push 2026-12-24 | 25 (observed plane), 23.config_files | USE | M |
| D02 | **ltrace** | https://gitlab.com/cespedes/ltrace | library-call trace (conf/env lookups inside libc) | GPL-2.0 | quiet upstream | 25 | USE | S |
| D03 | **bpftrace / bcc (opensnoop, execsnoop, syscount)** | https://github.com/bpftrace/bpftrace | opensnoop = one line per opened file per pid; no ptrace overhead, works on any binary, root only | Apache-2.0 | bpftrace ★10,481; bcc ★22,795; both 2026-12 | 25 (observed), 23.config_files | USE | M |
| D04 | **dtrace / fs_usage / lsof** | https://github.com/lsof-org/lsof | macOS equivalents of the above (dtrace is in the OS; fs_usage needs no build; lsof resolves fds of a running process) | CDDL / Apple / lsof licence | lsof ★580, push 2026-12-16 | 25 (macOS observed) | USE | M |
| D05 | **sysdig** | https://github.com/draios/sysdig | syscall capture with filters and chisels; heavier alternative to strace scripts | Apache-2.0 (userspace) | ★8,322, push 2026-04-13 | 25 | REFERENCE | S |
| D06 | **ShellCheck** | https://github.com/koalaman/shellcheck | `-f json` gives an AST + diagnostics of shell scripts; catches env/file references (SC2086, SC2155…) in script programs we only see as text | GPL-3.0 | ★40,580, push 2026-12-09 | 25 (script programs), 27 (script docs) | USE | S |
| D07 | **shfmt / mvdan/sh** | https://github.com/mvdan/sh | Go bash/zsh parser (AST, printer) — a library for mining scripts for env/file usage | BSD-3 | ★9,297, push 2026-12-24 | 25 | USE | S |
| D08 | **bashlex** | https://github.com/idank/bashlex | python bash parser used by explainshell to walk a command line | GPL-3.0 | ★655, push 2024-04-08 | 26 (argv parsing), 22 | USE | S |
| D09 | **binutils (nm, strings, readelf), llvm-objdump, otool** | https://sourceware.org/binutils/ | symbol and string tables: our strings census (2-R28) and the undocumented_candidates channel | GPL-3.0 / Apache-2.0 with LLVM exception | toolchain; strings precision measured in 2-R28 | 23.undocumented_candidates | USE (already) | S |
| D10 | **dyld tools (19h/dylex, jclay/dyld-tools, blacktop/ipsw)** | https://github.com/blacktop/ipsw | symbol lookups in the dyld shared cache where nm fails (system frameworks); ipsw also extracts dyld/strings from IPSW | MIT | ipsw ★4,099 2026-12-25; dylex, dyld-tools 2026 | 23 (strings for /System binaries) | USE | M |
| D11 | **syft (SBOM)** | https://github.com/anchore/syft | package ownership inferred from binaries/lockfiles without a package DB — covers the macOS case where no package DB says who owns a file | Apache-2.0 | ★10,126, push 2026-12-25 | 22 (owner), 25 | REFERENCE | S |
| D12 | **nix-index / nix-index-database** | https://github.com/nix-community/nix-index | nix-locate: file path → nix package (weekly DB) | MIT | ★1,390 (nix-index); 641 (database), 2026-12-20; whole-nixpkgs file index | 22 (owner, NixOS), 27 | INGEST (nix file index) | S |
| D13 | **Debian Contents indexes (apt-file)** | https://github.com/nthykier/apt-file | file → package map for every Debian binary package; the authority for `owner` when the binary is not installed in the snapshot | facts (no copyright); apt-file GPL | trixie main arm64: 1,826,260 bytes gz, 12,640,831 lines; Contents-all.gz 32 MB; tens of millions of file rows per arch | 22 (owner), 27 (doc ownership) | INGEST | S |
| D14 | **Arch files database (core/extra .files)** | https://geo.mirror.pkgbuild.com/ | file → package map per repo; `pkgfile` queries it | facts | core.files.tar.gz 1,541,662 bytes, 900 packages; core 900 pkgs; extra and multilib larger | 22 (owner) | INGEST | S |
| D15 | **Ubuntu command-not-found commands.db** | https://wiki.ubuntu.com/CommandNotFoundMagic | sqlite: command → packages(name, version, component, priority); ~3 MB; the cheapest command→package dictionary that exists | facts; tool GPL | ships in ubuntu images (3.1 MB in 22.04); thousands of commands | 22 (owner), 23.synopsis (package desc hop) | INGEST | S |
| D16 | **dpkg -S / rpm -qf / pacman -Qo / apk info --who-owns** | (in-container) | local ownership query against the installed package DB; already in harvest step 1 | facts | n/a | 22 (owner) | USE (already) | S |
| D17 | **Gentoo contents / portage metadata** | https://wiki.gentoo.org/wiki/Project:Portage | `equery files`, CONTENTS files in the portage DB | facts | n/a | 22 (owner) | USE | S |
| D18 | **binscope (kadohack12)** | https://github.com/kadohack12/binscope | runs a binary under strace/ltrace and reports argv/env/files/writes as JSON — a template for the "observed inputs" pass | MIT | ★small, 2026 | 25 (observed), 23.inputs | REFERENCE | S |

Reading: this is the only domain that can answer "what does this program read" without a man page saying so — the 2-R41 gap (634 cards with env vars, 601 with config paths, 20 documented-none). Nothing here is a corpus; all of it is a per-program capture pass: strace (`-f -e trace=%file,%process` with a closed stdin, 500 ms) or opensnoop on Linux, dtrace/fs_usage on macOS, ShellCheck `-f json` and bashlex for script programs. The ownership half is cheap and exact: four public indexes cover every family except Gentoo's CONTENTS.

### E. Package and formula metadata

| # | name | URL | what it gives | licence | activity / size | maps to | verdict | effort |
|---|---|---|---|---|---|---|---|---|
| E01 | **Homebrew formula API** | https://formulae.brew.sh/api/formula.json | name, desc, homepage, licence, dependencies, caveats (the operational notes: where config lives, what needs a service) | data published by Homebrew (BSD-2-Clause project); per-formula licence field | live, rebuilt continuously; 8,803 formulae — 8,803 with desc, 545 with caveats, 495 deprecated, 174 disabled; 32.9 MB | 23.synopsis, 23.description (prose), 25 (caveats→config/env) | INGEST | S |
| E02 | **Homebrew cask API** | https://formulae.brew.sh/api/cask.json | GUI app metadata (out of our baseline; kept for the later layer) | same | live; 7,967 casks; 20.0 MB | (out of scope: GUI) | REFERENCE | - |
| E03 | **AppStream (appstreamcli, metainfo XML, DEP-11 catalog)** | https://github.com/ximion/appstream | long descriptions, categories, launchables, requires/recommends, per-component URLs — the richest free-text package metadata on Linux | LGPL-2.1 (tool); metadata per package | ★286, push 2026-12-23; Debian catalog at appstream.debian.org; Debian DEP-11 catalog covers most of the archive | 23.description, 22, 27 | INGEST | M |
| E04 | **apt-cache show / descriptions.tsv (per snapshot)** | (in-container) | Package, Description incl. long description, Homepage, Section, Priority | facts | already harvested as os/descriptions.tsv; 195–378 packages/family in base images (2-R28) | 23.synopsis | USE (already) | S |
| E05 | **NixOS options JSON (nixosOptionsDoc)** | https://github.com/NixOS/nixpkgs/blob/master/nixos/lib/make-options-doc/default.nix | every NixOS module option with type, default, example, description, declarations: a typed schema of the whole system configuration | MIT | nixpkgs ★27,362, push 2026-12-25; 22,628 options: 22,622 with description, 22,628 with type, 7,869 with example (nix-json 10.2 MB snapshot) | 25 (system domain: config schema), 27, 23 | INGEST | M |
| E06 | **home-manager options JSON** | https://github.com/nix-community/home-manager | user-level (L4) config schema with types/defaults/descriptions: dotfiles as data | MIT | ★10,644, push 2026-12-24; 4,561 options (2.6 MB snapshot) | 25 (L4 user), 27 | INGEST | S |
| E07 | **nix-darwin options JSON** | https://github.com/LnL7/nix-darwin | the best known schema for macOS system defaults (defaults domains, launchd, dock, finder) — 1,080 typed options with defaults | MIT | ★6,171, push 2026-12-24; 1,080 options (0.5 MB snapshot) | 25 (macOS system), 27 | INGEST | S |
| E08 | **anotherhadi/nix-json (daily JSON dumps)** | https://github.com/anotherhadi/nix-json | pre-exported nixos/home-manager/darwin/nixpkgs/NUR JSON; the fastest way to start, but archived 2025-04-05 (a snapshot, not current) | MIT | ★1, ARCHIVED 2025-04-05; nixos 10.2 MB, home-manager 2.6 MB, darwin 0.5 MB, nixpkgs 318.8 MB, nur 18.5 MB | 25, 22 | INGEST (bootstrap snapshot) then regenerate | S |
| E09 | **nixpkgs packages JSON (130k packages)** | https://search.nixos.org/ | package name → version/description per output; 130k+ packages | MIT | live, S3 releases (packages.json.br per release); ~130k packages (nix-json 318.8 MB) | 22, 23.synopsis | INGEST (pkg desc lookup) | M |
| E10 | **Repology API + dumps** | https://repology.org/api | project → packages across 120+ repositories with summary, licence, categories, maintainer; canonicalises names across distros | service terms (1 req/s; dumps for bulk) | live; 120+ repos; e.g. curl in 65 repo families | 22 (cross-family identity), 23.licence | INGEST (dumps) | S |
| E11 | **Debian/Fedora/openSUSE per-arch metadata** | https://mdapi.fedoraproject.org/ ; https://software.opensuse.org/ | rpm/zypper description, licence, files; not needed for installed snapshots but for the un-installed universe | facts | n/a | 22 | REFERENCE | S |
| E12 | **/usr/share/doc (already harvested)** | (in-container) | READMEs, copyright, changelogs, examples per package | per-package licence | n/a; in protocol 22 layout | 27, 23 | USE (already) | - |

Reading: Homebrew's **caveats** are an under-used field — 545 free-prose paragraphs that typically say where a config file goes, what env var to export, or which service to start, i.e. exactly the `config_files[]`/`env_vars[]` content our cards miss. NixOS/home-manager/nix-darwin options are the only *typed* configuration schema in the survey (22,628 + 4,561 + 1,080). Note `anotherhadi/nix-json` is archived: use it as a bootstrap snapshot, but the current route is `nixosOptionsDoc` on a pinned nixpkgs (or the search.nixos.org index).

### F. Configuration and system metadata

| # | name | URL | what it gives | licence | activity / size | maps to | verdict | effort |
|---|---|---|---|---|---|---|---|---|
| F01 | **launchd.plist(5) (apple-oss-distributions)** | https://github.com/apple-oss-distributions/launchd/blob/main/man/launchd.plist.5 | ~90 documented keys with types and semantics: the macOS service/agent schema | APSL-2.0 | 2021 snapshot; canonical; 1 page, ~90 keys | 25 (system), 27 | INGEST | S |
| F02 | **systemd man pages + systemd.directives** | https://github.com/systemd/systemd | 508 man XML sources: unit types, options, directives; `systemd-analyze cat-config` / `systemd-analyze verify` for observed config | LGPL-2.1+ | ★17,173, push 2026-12-25; 508 man pages (.xml) | 27 (system), 25 | INGEST | M |
| F03 | **Kconfig (kernel options) via kconfiglib** | https://github.com/ulfalizer/kconfiglib | parse every Kconfig into a JSON DB: name, prompt, type, default, depends, help — the kernel option schema | ISC | ★522, stable (2023-09-22); used by Zephyr docs; ~18k symbols with prompt/type/default/depends/help (estimate); Zephyr does the same via a Sphinx extension | 25 (system/dev), 27 (kconfig-language) | INGEST (build DB) | M |
| F04 | **kconfig-hardened-check** | https://github.com/a13xp0p0v/kconfig-hardened-check | ready database of security-relevant Kconfig options with rationale and expected values | GPL-3.0 | ★2,168, push 2026-09-19; ~1k curated options | 25, 22 | INGEST (curated subset) | S |
| F05 | **sysctl.guide / systeroid / sysctl-explorer** | https://sysctl.guide/ ; https://github.com/orhun/systeroid | aggregated /proc/sys documentation with defaults and value meanings; systeroid ships a searchable database (Apache-2.0, ★1,477); sysctl-explorer GPL-2.0 (2018, stale) | docs: kernel authors (GPL-2.0); systeroid Apache-2.0 | sysctl.guide current; systeroid push 2026-12-23; ~1,500 sysctls documented | 25 (system knobs), 27 (man 5 sysctl.conf) | INGEST | S |
| F06 | **kernel proc/sys docs (docs.kernel.org/admin-guide/sysctl)** | https://docs.kernel.org/admin-guide/sysctl/ | canonical description of every /proc/sys knob by subsystem | GPL-2.0 | kernel releases; hundreds of entries | 27, 25 | INGEST | S |
| F07 | **udev hwdb + modules.alias + modinfo** | https://www.freedesktop.org/software/systemd/man/latest/hwdb.html | modalias→properties (hwdb), alias→module (modules.alias), module description/licence/params (modinfo) — device & module metadata already on the host | LGPL-2.1/gpl (systemd); kernel module licences vary | systemd repo; hwdb.d shipped by systemd; hwdb.d ~100s of files; modinfo per module | 25 (system), 22 | INGEST | S |
| F08 | **macos-defaults.com** | https://macos-defaults.com/ | community catalogue of `defaults write` keys with demos (incomplete, app-level) | MIT-ish (site repo) | community; incomplete; hundreds of keys | 25 (macOS L4), 26 | REFERENCE | S |
| F09 | **pf.conf(5) / pfctl; iptables/nftables** | (man pages, in corpus) | firewall/network config grammar — only as man pages; no machine schema exists | per-page | n/a | 27 | REFERENCE (corpus only) | - |
| F10 | **lkddb (Linux Kernel Driver DataBase)** | https://github.com/droogie/lkddb-query | driver DB built from kernel sources: hardware IDs → Kconfig symbol → module | GPL-2.0 | 2022 | 25 | REFERENCE | S |

Reading: the macOS side has **one** real schema (launchd's man page plus nix-darwin's 1,080 options, which encode `defaults` domains as typed data); `macos-defaults.com` is a community page and incomplete by its own admission. The Linux side has three: Kconfig (parseable into JSON with kconfiglib, ~18k symbols with prompt/type/default/help), sysctl (~1,500 knobs, sysctl.guide aggregated and systeroid shipping a searchable DB), and udev hwdb/modules.alias (modalias→property/module). `systemd-analyze cat-config` and `verify` belong to the observed plane, not the declared one.

### G. Standards to mirror

| # | name | URL | what it gives | licence | activity / size | maps to | verdict | effort |
|---|---|---|---|---|---|---|---|---|
| G01 | **POSIX Utility Syntax Guidelines (XBD ch.12)** | https://pubs.opengroup.org/onlinepubs/9799919799/basedefs/V1_chap12.html | the 11 rules our option model should be able to represent (single-letter, -W, --, operand ordering) | POSIX (IEEE) terms | current edition; 11 guidelines | 23 (options), REFERENCE | REFERENCE | S |
| G02 | **GNU Coding Standards — Command-Line Interfaces** | https://www.gnu.org/prep/standards/html_node/Command_002dLine-Interfaces.html | long-option rules, --help/--version/--usage conventions, error message format | GNU (verbatim allowed) | current | 23.outcome (exit status), G | REFERENCE | S |
| G03 | **clig.dev (CLI Guidelines)** | https://clig.dev/ | modern human-factors rules: help precedence, flags vs args, interactivity, exit codes, --json | CC-BY-SA-4.0? (site) check | current | 23, 26 (tone), G | REFERENCE | S |
| G04 | **man-pages(7)** | https://man7.org/linux/man-pages/man7/man-pages.7.html | what a man page must contain (sections, order, conventions) — the checklist behind the doc record | GFDL / per-page | current | 27 | REFERENCE | S |
| G05 | **getopt / getopt_long (glibc manual)** | https://www.gnu.org/software/libc/manual/html_node/Getopt.html | argument permutation, optional args, `--` termination, ambiguous prefix rules — matters for arity/setting | GFDL | current | 23 (setting/arity) | REFERENCE | S |
| G06 | **XDG Base Directory spec** | https://specifications.freedesktop.org/basedir-spec/basedir-spec-latest.html | where config/data/cache/state are expected: the default candidate paths for config_files[] when a page is silent | CC-BY-SA (spec) | current | 25 (config path defaults), 23.config_files | REFERENCE | S |
| G07 | **Filesystem Hierarchy Standard 3.0** | https://refspecs.linuxfoundation.org/FHS_3.0/fhs/index.html | /etc vs /usr/lib vs /var/lib semantics; explains where packages put config and docs | FHS licence | 3.0 (stable) | 25, 27 | REFERENCE | S |

Reading: our card fields (forms, setting, arity, outcome.exit_status, config_files, env_vars) map onto POSIX XBD ch. 12 and the GNU standards one-to-one; man-pages(7) is the checklist for the doc record; XDG gives the default candidate paths when a page is silent about where config lives (a `config_files[]` entry with provenance `default`, not `documented`). The new machine-readable CLI specs — UAPI.18 (mediaType `application/vnd.uapi-group.cli-introspection`, `commands[].options[]`), cli-schema (CC0), cmdspec (mentions reads/writes/valuesFrom) — are the field lists to diff our schema against before the next spec edition.

### H. Evaluation and dataset repositories

| # | name | URL | what it gives | licence | activity / size | maps to | verdict | effort |
|---|---|---|---|---|---|---|---|---|
| H01 | **Terminal-Bench** | https://github.com/laude-institute/terminal-bench | agentic terminal tasks with per-task tests; the reference for "task with verifiable end state" | Apache-2.0 | ★2,638, push 2026-07-11; task suite (v4 article describes 100+ tasks) | H, evaluation | REFERENCE | S |
| H02 | **CLI-Bench (chengyixu)** | https://github.com/chengyixu/CLI-Bench | 50 tasks over 8 real CLIs + 5 fictional CLIs (kforge, flowctl, meshctl, datapipe, alertmgr): the fictional-CLI design is exactly our evaluation need (no memorisation) | Apache-2.0 | ★1, push 2026-09-22; 50 tasks, 8 real + 5 fictional tools, 7 categories | H, 26 (a-priori prompts) | REFERENCE (design to copy) | S |
| H03 | **BashBench (BashCoder-R1)** | https://arxiv.org/abs/2606.27733 | 952 real-world bash tasks (773 single-line + 179 scripts) with validated test suites | paper; eval scripts not found as a stable repo | 2026; 952 tasks | H, 26 | REFERENCE | S |
| H04 | **BashArena (redwoodresearch)** | https://github.com/redwoodresearch/basharena_public | system-administration tasks in a Linux container with side tasks; generation code | MIT | ★19, created 2025-12-11; dataset generation code | H | REFERENCE | S |
| H05 | **BFCL (gorilla)** | https://github.com/ShishirPatil/gorilla | function-calling eval with JSON-schema tool descriptions; 2,138 functions; AST + abstention scoring — the tool-description side of our card options | Apache-2.0 | ★13,110, push 2026-10-17; 2,138 functions (per a 2026 survey); 213 files under the bfcl directory | H, 23 (schema shape) | REFERENCE | S |
| H06 | **ToolBench / ToolLLM** | https://github.com/OpenBMB/ToolBench | 3,451 tools / 16,464 APIs / 126,486 instances; instruction-following over a large tool registry | Apache-2.0 | ★5,784, push 2025-05-21; 16,464 APIs | H | REFERENCE | S |
| H07 | **API-Bank / MetaTool / ToolEyes** | https://arxiv.org/abs/2304.08244 | smaller tool-selection sets (3,169 / 199 / 588 tools) for tool-awareness and selection | various | n/a | H | SKIP (API tools, not CLIs) | - |

Reading: none of these are CLI-documentation datasets; they are *tool-use* benchmarks. Two designs are worth borrowing: CLI-Bench's fictional CLIs (kforge, flowctl, meshctl, datapipe, alertmgr — with YAML adapters and state-diff scoring), which is the cleanest a-priori test of "can a model read new documentation and use it", and BFCL's abstention scoring (does the model decline when no tool matches). BashBench (952 tasks) has no stable repository yet; BashArena (MIT) is the available artifact.

## 4. Numbers computed locally (not quoted from third parties)

| Artefact | Result |
|---|---|
| Homebrew `formula.json` (32.9 MB) | 8,803 formulae; 8,803 with `desc`; 545 with `caveats`; 495 deprecated; 174 disabled |
| Homebrew `cask.json` (20.0 MB) | 7,967 casks, all with `desc` |
| `nix-json` `nixos.json` (10.2 MB) | 22,628 options; 22,622 with `description`; 22,628 with `type`; 7,869 with `example` |
| `home-manager.json` (2.6 MB) | 4,561 options |
| `darwin.json` (0.5 MB) | 1,080 options (nested under `packages`) |
| `nixpkgs.json` (318.8 MB) | package metadata, ~130k packages (per nixos-search) |
| Debian trixie `Contents-arm64.gz` | 1,826,260 bytes gz, 12,640,831 lines (main) |
| Arch `core.files.tar.gz` | 1,541,662 bytes, 900 packages |
| carapace-bin git tree | 1,404 completer names; 15,858 `completers/**/*.go` files |
| withfig/autocomplete git tree | 1,484 `src/**/*.ts` specs, 1,434 names |
| tldr git tree | 4,855 `pages/common`, 7,597 English pages, 35,897 translated pages, 44 languages |
| fish-shell / zsh-completions / bash-completion | 1,103 / 191 / 549 completion files |
| keith/xcode-man-pages | 14,003 HTML pages |
| systemd `man/*.xml` | 508 |
| Our own `data/programs/*/programs/*` | 9,174 dirs, 4,456 unique names |

## 5. Licence flags for derived text

| Source | Licence | What it means for us |
|---|---|---|
| tldr-pages | CC-BY-SA-4.0 | share-alike: derived example text carries attribution; keep `source_id` + licence on every record |
| Apple man pages (host, xcode-man-pages) | proprietary | stored locally, `redistribute:false` (protocol 22 §9); never in a shipped corpus |
| Linux man-pages | per page: BSD / MIT / GFDL | GFDL pages: careful with verbatim bulk text; short derived descriptions are fine |
| NL2Bash | repo GPL-3.0, `data/bash` MIT | take `data/bash` only |
| withfig/autocomplete | MIT | clean; pin the commit (archived) |
| carapace-bin / carapace-spec | MIT | clean (library is Apache-2.0) |
| nixpkgs, home-manager, nix-darwin, nix-json | MIT | clean |
| Homebrew API | metadata; per-formula licence field | clean for metadata; caveats are Homebrew prose, attribute |
| AppStream / DEP-11 | per component | descriptions come from upstream projects: keep the component id |
| cheat.sh vs sheets | MIT tool, mixed sheets | prefer cheat (MIT), navi cheats (CC0), tldr (CC-BY-SA) |
| launchd.plist(5) | APSL-2.0 | permissive-ish; cite |
| clig.dev, UAPI specs, cli-schema | site/spec licences (CC0 for cli-schema) | verify before quoting at length |

## 6. Build-time ingestion plan

Full machine form in `LEVERAGE-ingest-plan.json`. Order, yield and volume:

| Phase | When | Pulls | Expected yield | Volume |
|---|---|---|---|---|
| 0 | first, 0.5 day | tldr clone; Homebrew `formula.json`; nix-json (nixos, home-manager, darwin); Ubuntu `commands.db` | 1,120 names with examples; 8,803 desc + 545 caveats; 28,269 typed options; command→package | ~70 MB download, ~0.5 GB disk |
| 1 | 2–3 days | carapace-bin, withfig/autocomplete, carapace-spec schema | 543 names with flag descriptions and subcommand trees; a comparison channel against man/help | ~120 MB, ~1 GB |
| 2 | parallel, 2 days | man-pages tarball; manpages-dev/posix; xcode-man-pages; systemd XML; kernel RST | development level on Linux and macOS; systemd/kernel grammar | ~400 MB, ~2 GB |
| 3 | 1 day | Debian Contents, Arch `.files`, nix-index, AppStream DEP-11, sysctl.guide/systeroid, Kconfig DB, hwdb/modinfo | owner for 12.6M paths; long descriptions; ~1,500 sysctls; ~18k kernel options | ~60 MB, ~1 GB |
| 4 | before the next lingual produce, 1 day | NL2Bash, UnixMan, navi cheats, (tldr translations if non-English is in scope) | ~22k NL↔command pairs; cheatsheets with argument suggestions | ~50 MB, ~0.3 GB |
| — | total | | | ≈700 MB download, ≈2.5 GB disk against 217 GiB free |

Not ingested, by design: strace/bpftrace/dtrace/shellcheck/shfmt/bashlex (tools for the observed plane), systemd-analyze `cat-config`/`verify` (observed), all generators (oracles only), explainshell's parsed store (pending licence review), `anotherhadi/nix-json` as a *current* source (archived — bootstrap only).

Acceptance for every phase: manifest entry with url, sha256, licence, fetched_at, size; every derived record carries `source_id` and a span or field path; a coverage delta against the 2-R28 baseline reported per protocol field; no record created without evidence (G1–G5), disagreements routed to `disagreements[]`.

## 7. What surprised me

- **The completion ecosystems reach only 12 of our 100 names.** carapace (1,404 completers) and Fig (1,434 specs) read like "everything", but they are developer-tool corpora; the system surface (man 8, `launchd`, `systemctl`, `/usr/libexec` tools, busybox applets) is untouched. 3,913 of our names have neither spec.
- **nix-darwin is the best documentation of macOS system defaults.** 1,080 options with types and defaults, more structured than Apple's own man pages, MIT.
- **Homebrew's caveats field** is a config/env corpus hiding in a package API.
- **Apple's man pages are available in full as HTML** (14,003 pages, Xcode 27.3) — the macOS development level that our baseline lacks — but under a proprietary licence, so local-only.
- **No dataset of observed program behaviour exists.** Everything labelled "CLI dataset" is NL→command. The whole "what does it read" pole has to be built: that is the leverage conclusion — the tools are free, the corpus is not.
- **A 2025–26 wave of CLI schemas** (UAPI.18, cli-schema CC0, cmdspec, clispec.dev, usage KDL) appeared, all describing our surface; UAPI.18's mediaType JSON could be emitted by our cards and by `--help` wrappers.
- **mandoc 44,791 pages, 0 parse failures** is already a larger corpus than any of these projects has; the leverage is in *fields*, not pages.

## 8. Gaps nobody fills

1. A per-program "reads these files/env vars, writes these" dataset — only runnable introspection produces it (protocol 25 observed plane; our own pass).
2. macOS `defaults` domains at key level — Apple documents none; nix-darwin and macos-defaults.com are partial; `defaults read <domain>` on a real host is the only complete source.
3. Linux system configuration beyond man 5: the per-distro `defaults`/`sysconfig`/`environment.d` conventions have no schema; NixOS's options JSON is the only formal one in existence.
4. A multilingually aligned man-page corpus: tldr translates *examples*, not man pages; man pages in non-English locales exist but no aligned dataset.
5. Evaluation sets that test *documentation reading* rather than memorised commands: CLI-Bench's fictional-CLI design and BFCL's abstention are the only precedents.
