# 21 — Program-surface research roadmap (the host's programs, their documentation, and what can be extracted)

**Status:** open (round 17). **Depends on:** `20-codex-engine-implementation-research.md` (concluded,
v3.0), spec v3.1 §32 and Annex P. **Produces:** `docs/2-research/2-R15` … `2-R24` (one per item),
`docs/2-research/2-11-program-surface-research-report.md` (consolidated), evidence under
`docs/2-research/data/program-surface/`.

## 1. What this research decides

The specification assumes (v3.1, §32) that a host's **program surface** — every program the engine
may drive, and everything that can be learned about it — is discoverable, attributable, documented
(`--help` and/or a man page), and convertible into typed cells (name, origin, version, usage,
arguments with arity and kind, options, environment variables, files, sockets, effects) by a local
LLM, on the host, as a one-off background job. This roadmap tests that assumption and sizes it.

## 2. Definitions used throughout

- **Program** — an executable file in a standard system directory (a binary, a script with a
  shebang, or a shim), user-facing or system-internal.
- **Surface** — the set of programs a host exposes: system-OS (`/sbin`, `/usr/sbin`, `/usr/libexec`),
  system-OS user-facing (`/bin`, `/usr/bin`), and package-manager/user-installed (prefixes, e.g.
  `/opt/homebrew/bin`, `/usr/local/bin`, `/nix/store/…`).
- **Documentation** — **every help form a program honours**, not only `--help`: the probe set is
  `--help`, `-h`, `-help`, `-?`, `--usage`, `-H`, `help`, `h`, `?`, `usage`, `help <subcommand>`
  and `<program> help <subcommand>`, plus `--manual`/`-m` where a program documents one, man pages
  (sections 1–9, `mandoc`/`man-db`, compressed or not), **and every other documentation source
  the host carries**: GNU info/texinfo pages (`/usr/share/info`), the documentation trees
  (`/usr/share/doc`, `/usr/share/help`, `/usr/share/doc/HTML`), package metadata descriptions
  (brew formula `desc`, `apt show`, `rpm -qi`, `pacman -Si`, `apk info`), completion specs
  (`bash-completion`, `zsh`, `fish`, `carapace`), `whatis`/`apropos` databases, `--version`,
  language tool docs (`perldoc`, `pydoc`, `ri`, `go doc`), vendor doc trees under install prefixes
  (`/opt/homebrew/share/doc`, `/usr/local/share/man`), READMEs and changelogs shipped with
  packages. A program may honour only one of these (e.g. `git help`, `busybox --help`, `cargo help
  build`); the research must enumerate the space, measure which forms each program honours, and
  record the detection rule (output shape and exit code, not just the flag).
- **Spec** — the extracted record: description, usage, arguments (`arity` ∈ {nullary, 1, n};
  `kind` ∈ path, file, dir, url, device, pattern, enum, number, duration, config, other), options,
  environment variables, files read/written, sockets/ports, defaults, effects, subcommands.
- **Origin** — where the program came from: OS component, OS user-facing tool, package manager
  (brew, apt, dnf, pacman, apk), language package manager (pip, npm, cargo, gem), or manual.

## 3. Research agenda

| Id | Question | Must answer |
|---|---|---|
| **R-PROG-1** | What is the host program surface, per OS and architecture? | Standard directories and what lives in them on macOS 27 (arm64) and the three Linux families (Debian/Ubuntu, Fedora/RHEL, Arch or Alpine); counts; symlinks and shims; system-only locations (`/usr/libexec`, cryptexes, `/System/...`); how to enumerate executables reliably (mode, shebang, arch, signature, inode) |
| **R-PROG-2** | How is a program attributed to its origin, version and date? | Per platform: receipts (`pkgutil`), package databases (`dpkg -S`, `rpm -qf`, `pacman -Qo`, `apk info`), brew (`brew list --versions`), language managers, manual installs; what is inferable when no database knows the file; SIP/cryptex/signed-binary evidence; hashes; confidence levels |
| **R-PROG-3** | Which documentation sources exist, in what form, and how complete is the coverage? | **The full help-form space and how to probe it**: `--help`, `-h`, `-help`, `-?`, `--usage`, `-H`, `help`, `h`, `?`, `usage`, `help <subcommand>`, `--manual`; which forms each program honours and how to detect that a form produced help (output shape, exit code, "usage"/"options" vocabulary) rather than an error. **All other documentation the host carries**: man pages (all sections, paths, compressed vs plain, `mandoc` vs `man-db`, roff), GNU info/texinfo, `/usr/share/doc` and `/usr/share/help` trees, package metadata descriptions, completion specs, `whatis`/`apropos` databases, `--version`, language-tool docs, vendor doc trees under install prefixes; measured coverage on macOS and Linux; locale; rendering without overstrike (`mandoc -T utf8`, `man -P cat | col -b`) |
| **R-PROG-4** | How can man pages and help text be parsed into structure? | Section model (SYNOPSIS, DESCRIPTION, OPTIONS, ENVIRONMENT, FILES, EXIT STATUS, EXAMPLES, SEE ALSO); `mandoc -T tree` AST; `man-db`/groff paths; existing parsers (tldr, explainshell, manpage-to-JSON projects); failure modes (macros, tables, nested lists, locale); what is parseable deterministically and what needs a model |
| **R-PROG-5** | What is the argument and option model the engine needs? | Arity (nullary/1-ary/n-ary); semantic kinds (path, file, dir, url, device, pattern, enum, number, duration, config file, list of paths…); acceptance criteria; defaults; `--` and option syntax variants (short/long, `=` vs space, combined shorts); environment variables, files, sockets and ports as inputs; effects and outputs; existing schema formats (carapace-spec, fish/zsh/bash completion specs, docopt, OpenAPI-for-CLI, MCP tool schemas, JSON Schema) |
| **R-PROG-6** | How do subcommand surfaces work and how deep do they go? | Programs with subcommands (git, brew, docker, systemctl, kubectl, npm…); how they list subcommands; recursion depth and cost; commands with no help (TUI, daemons, filters); wrappers and multi-call binaries (busybox, coreutils multi-call) |
| **R-PROG-7** | Can a local LLM extract the spec from documentation, and how well? | Prior art (doc → tool schema, NL2Bash, function-calling from docs); prompting and grammar-constrained output; validation and faithfulness checks; hallucination rates; model-size effects (0.8B/2B/4B); cost per program; when a deterministic parser must come first |
| **R-PROG-8** | What is the per-OS dataset and how big is it? | Sampling frame (macOS arm64 + three Linux families); counts and token volumes; licence and redistribution of man pages and help text (copyright); container harvesting; snapshot, versioning, refresh |
| **R-PROG-9** | Can the extraction run on a host as a one-off background job? | Budget: tokens × ms/token (P7: 0.8B Metal 19–36 ms/token); batching; memory; wall-clock for a full surface; incremental refresh when versions change; storage and query path (cells/graph); the no-LLM degradation path |
| **R-PROG-10** | What is safe and trustworthy about harvesting? | Running `--help` executes untrusted binaries; prompt injection through man/help text; sanitisation; timeouts and sandboxing (seatbelt, bubblewrap); programs never to invoke; reconciling help vs man contradictions; trust levels per field |

## 4. Protocol

Same fan-out as the implementation-research round (`docs/2-research/README.md`): 4–8 query angles
per item × (`web_search_plus(mode="research", count=20)` + per-provider loops over brave, exa,
parallel, keenable, tavily, firecrawl + `donsetch_search`), primary pages read, every claim with
its basis, `UNVERIFIED` marked, no invented numbers. Host probes are run on this macOS 27.3.1
(arm64) host; Linux facts come from the container/VM guests already available (Ubuntu 26.04,
Ubuntu 24.04, Alpine 3.24) and from documented sources otherwise.

**Report standard** — `2-research/_TEMPLATE.md` (§1 Verdict first, then question, background,
fan-out method, findings, try-outs, observations, suggestions, conclusion, sources). Evidence per
call in `data/program-surface/R-PROG-<n>-fanout.jsonl`.

## 5. Exit criteria

- Each of R-PROG-1…10 has a report with a verdict and its evidence.
- The macOS surface census (counts, man coverage, help coverage) is measured, not estimated; the
  Linux counts are measured in at least three family guests or explicitly marked unmeasured.
- The argument model (R-PROG-5) is expressed as a concrete record schema with kinds and arity.
- The LLM-extraction question (R-PROG-7) has measured or documented accuracy evidence and a stated
  model-size floor.
- A consolidated report (`2-11`) states the per-host budget, the dataset shape and what remains
  open, and the findings are folded into spec v3.1 (§32, Annex P).
