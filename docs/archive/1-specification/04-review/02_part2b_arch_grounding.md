## 12. Domains, subdomains, and development (new in v0.10, from C56–C57)

> **In brief** — *Concept:* domains, subdomains and development: the tree (domain → subdomain → toolset → extension), `dev` subdomains and cells, tiers and the first-need install, the language table, `dev.files.<type>` and the fs rule, databases, `container`, editors, the extension families · *Basis:* C56–C57; dev-domain-toolchains, dev-filetype-tooling and domain-tool-catalog annexes (measured baselines, 2026 survey shares) · *Stance:* the first query on a subdomain installs its whole default toolset; `fs` owns bytes, `dev.files` owns structure; the user's editor is not the agent's · *Implementation:* toolsets as TOML seeds; `dev.lang.<id>` rows carry compiler, build, package manager, lint, format, LSP, version manager · *Edges:* coverage is stated (≥60% default, ≥90% with optionals); `container` is a root; Q41's sibling question — the second view — is elsewhere

v0.2 reserved the name `dev` for phase 2 (§7.12). Round 9 promotes it to a working domain and
gives the program a **domain tree**: root domain → subdomain → toolset. A domain is the vocabulary
of cells; a subdomain is an area of work with its own curated toolset; an extension (§11.2) is the
switch that enables a set of subdomains. Development — languages, build tools, filetypes, linters,
formatters, language servers, database clients, notebooks, editors — is where the tree does the
most work, so it is specified in full; the other domains follow the same shape.

### 12.1 The tree: domain, subdomain, toolset, extension

```
domain      fs  env  bin  config  shell  pkg  comp  ctx  fn  jobs  dev  container        (roots)
subdomain   dev.lang.rust   dev.db   dev.web   dev.data   dev.files.md   dev.edit   …     (areas)
toolset     default (installed when the subdomain is first needed) + optional (on demand)
extension   ext[data] → dev.data + dev.db + …        ext[web] → dev.web + dev.lang.node + …
```

- **Domains are roots of cells** (§7.5); subdomains are namespaces inside them:
  `dev.lang.rust`, `dev.db`, `dev.web`, `dev.data`, `dev.docs`, `dev.shell`, `dev.build`, `dev.edit`,
  `dev.files.<type>`, `dev.lsp`, `dev.pkg`. `container` is a new **root** domain (C57).
- **A toolset is data** — a TOML seed per subdomain listing `default` and `optional` tools with
  the provider and capability each contributes; it is the same shape as an extension family (§11.2).
- **An extension enables subdomains.** `ext[data]` turns on `dev.data` + `dev.db`; `ext[web]` turns
  on `dev.web` + `dev.lang.node`; the shortlist becomes `core, data, web, cloud, system, mobile,
  dev, db, container, docs, media, archive, net, sec, ai` (Q60 revisited in §12.9).

### 12.2 `dev` subdomains and their cells

| Subdomain | What it addresses (examples) | Default toolset (first need) | Optional |
|---|---|---|---|
| `dev.lang.<id>` | `dev.lang.rust.version`, `.active`, `.pkg`, `.lsp`, `.targets` | compiler + build + package manager + linter + formatter + LSP (§12.4) | extra versions, cross targets, profilers |
| `dev.build` | `dev.build.make.targets`, `dev.build.cmake.targets`, `dev.build.ninja` | make (system), cmake/ninja where the language needs it | bazel, meson, sccache |
| `dev.db` | `dev.db.sqlite."~/app.db".tables`, `dev.db.pg.*`, `dev.db.engines` | sqlite3, postgres client tools, duckdb (§12.6) | mysql, redis, mongo clients, GUIs |
| `dev.data` | `dev.data.notebooks`, `dev.data.datasets`, `dev.data.envs` | jupyter tooling, pandas, polars, duckdb, uv | dvc, mlflow, quarto, julia, marimo |
| `dev.web` | `dev.web.nginx.sites`, `dev.web.servers`, `dev.web.assets` | html/css tooling, prettier, nginx, link checker | caddy, write-your-own dev server |
| `dev.shell` | `dev.shell.scripts`, `dev.shell.lint` | shellcheck, shfmt, bash-language-server | bats, shdoc |
| `dev.docs` | `dev.docs."README.md".headings`, `.links` | markdownlint, mdformat, glow/mdcat | pandoc, lychee, quartz |
| `dev.edit` | `dev.edit.user`, `dev.edit.agent` | see §12.8 | user editors, structural editors |
| `dev.files.<type>` | `dev.files.sql."q.sql".statements`, `dev.files.yaml."x.yml".documents` | parser + linter for that type (§12.5) | formatters, extra linters |
| `dev.lsp` | `dev.lsp.installed`, `dev.lsp.rust.command` | servers for the languages that are present | remaining servers |
| `dev.pkg` | `dev.pkg.py.manager`, `dev.pkg.js.manager` | one default manager per ecosystem (§12.4) | alternatives |

### 12.3 Defaults, tiers, and the first-need install

Two rules, and they are the heart of the round:

1. **If development is needed and the OS baseline is missing, install the OS's own development
   baseline first**, through the native package manager, with consent and a size figure. Measured
   on this host and in three container images (2026-12-21):

   | Host | Command | What it gives | Cost |
   |---|---|---|---|
   | macOS CLT | `xcode-select --install` | clang/clang++, clangd, clang-format, lldb, make, git, python3, **swift/swiftc, sourcekit-lsp**, bison, flex, m4, perl | 1.3 GB on disk; `xcode-select -p` detects it; Xcode.app 4.0 GB |
   | Debian / Ubuntu | `apt-get -y install build-essential` | gcc, g++, libc6-dev, make, dpkg-dev, binutils, cpp | 52 pkgs, 73 MB download, 323 MB installed |
   | Fedora | `dnf -y install @c-development` | gcc, gcc-c++, binutils, bison, flex, gdb, glibc-devel, libtool, make, pkgconf, strace, autoconf/automake | 163 pkgs, 175 MiB download |
   | Arch | `pacman -S --needed base-devel` | gcc, make, binutils, bison, flex, pkgconf, autoconf/automake, libtool, patch, m4 | ~26 packages |
   | Alpine | `apk add build-base` | gcc, g++, make, musl-dev, binutils, patch | 37 pkgs, 247 MiB with base |
   | openSUSE | `zypper -n install -t pattern devel_basis` | gcc, g++, make, autoconf/automake, libtool | 504 MiB (dry-run) |
   | Gentoo | `emerge @system` | gcc, binutils, portage (already in stage3) | source build |

   Two findings that changed the wording: Fedora's `@Development Tools` group **has no compiler**
   (`@c-development` is the one), and **no container base image has a toolchain** — `debian:trixie`,
   `fedora:43`, `alpine:3.23` ship neither python3, make, gcc nor git. On macOS the CLT already
   gives more than Linux's baseline: it includes Swift and a C++ toolchain.
2. **The first query against a subdomain installs that subdomain's whole default toolset** — not
   just the one tool named. A question about SQLite does not fetch only `sqlite3`: it installs the
   `dev.db` default set (sqlite3, postgres client tools, duckdb), because the toolset is the
   program's promise about that area. Optionals are never installed unprompted; they are listed,
   ranked and available on demand.

Tiers, so "default" stays defensible:

| Tier | Meaning | Who is in it |
|---|---|---|
| **core** | present on a development machine before we ask; installed by the OS baseline in one host transaction (≤ ~500 MB) | C/C++ via `cc`/`clang`, `make`, `python3`, `sh`/`bash`, `git`, `pkgconf` |
| **preferred** | default for the `dev` extension; installed on first need, rootless in `$HOME` where the language allows | Rust (rustup, 1.3 GB; cargo, clippy, rustfmt, rust-analyzer), Go (271 MB; go, gopls, golangci-lint), Node + TypeScript (234 MB; node, pnpm, tsc, eslint, typescript-language-server), SQL clients (sqlite3, psql, duckdb) |
| **optional** | catalogued, ranked, installed only on request or on a query that names it | Java/JDK (~300 MB+), C#/.NET (~400 MB), Ruby (rbenv), PHP, Swift on Linux (free on darwin via CLT), Kotlin, Dart, R, Julia, Elixir, Erlang, Haskell, Lua, Zig, Perl, Scala, Clojure, OCaml, Fortran, Solidity, Nim |

The tiers are the user's judgement (C56) written down: clang/c++ primary, Python assumed, Rust
and Node in the preferred bucket, Go preferred, SQL utilities default, Java/JDK optional. Coverage
is stated against a population, as in §11.2: the **default** sets aim at ≥ 60% of that population
and the **catalogue with optionals** at ≥ 90%; a niche (Mongo, a GUI SQL client, Julia) is an
optional, never an omission.

### 12.4 Languages: `dev.lang.<id>`

Each language subdomain carries one row of toolchain facts and the package-manager family that
belongs to it. The manager we default to is the modern one; alternatives are optionals.

| id | Tier | Compiler / runtime | Build | Package manager (default) | Lint / fmt | LSP | Version manager |
|---|---|---|---|---|---|---|---|
| `c` `cpp` | core | clang or gcc | make, cmake, ninja | — (conan/vcpkg optional) | clang-tidy, clang-format | clangd | — |
| `rust` | preferred | rustc | cargo | cargo | clippy, rustfmt | rust-analyzer | rustup |
| `python` | core | python3 | — | uv (pip optional) | ruff, mypy | pyright/basedpyright | uv, pyenv optional |
| `js` `ts` | preferred | node | (bundlers optional: esbuild, vite) | pnpm (npm, yarn, bun optional) | eslint, prettier / biome | typescript-language-server | fnm or volta |
| `go` | preferred | go | go build | go mod | golangci-lint, gofumpt | gopls | go toolchain |
| `java` | optional | javac | maven, gradle | maven or gradle | spotless, checkstyle | jdtls | sdkman |
| `csharp` | optional | dotnet | dotnet | nuget | dotnet format | roslyn (omnisharp) | — |
| `ruby` | optional | ruby | — | bundler (gem) | rubocop | ruby-lsp | rbenv or mise |
| `php` | optional | php | — | composer | phpcs, php-cs-fixer | intelephense or phpactor | — |
| `swift` | optional | swiftc | swift build | swift package | swiftlint, swift-format | sourcekit-lsp | — |
| `kotlin` | optional | kotlinc | gradle | gradle | ktlint, detekt | kotlin-language-server | sdkman |
| `dart` | optional | dart | pub | pub | dart analyze | dart analysis server | — |
| `shell` | core | sh, bash, zsh | — | — | shellcheck, shfmt | bash-language-server | — |
| `r` `julia` `elixir` `erlang` `haskell` `lua` `zig` `perl` `scala` `clojure` `ocaml` `fortran` `solidity` | optional | their own | their own | Pkg.jl, mix/hex, cabal, luarocks, cpanm, … | credo, hlint, stylua, … | elixir-ls, haskell-language-server, lua-language-server, zls, perlnavigator, metals, clojure-lsp, ocaml-lsp, fortls … | as needed |

Two facts sit under the table. **Python on a modern distribution is externally managed**: PEP 668
puts an `EXTERNALLY-MANAGED` marker next to the interpreter (probed: Debian 13's python3.13 has
it, Fedora 43 dropped it, Alpine never had it), and `pip install` refuses; the engine never
deletes the marker — `dev.lang.python.pkg` answers `uv venv`/`uv run` (rootless, `uv.lock`), with
`python3 -m venv` as the fallback. **rustup toolchains are channel + host triple** —
`stable-aarch64-apple-darwin` — pinned in `rust-toolchain.toml`, and the precedence is flag >
`RUSTUP_TOOLCHAIN` > nearest directory > default; `dev.lang.rust.active` reports it. Licences are
noted per tool (§3.3): rust-analyzer MIT/Apache-2.0, clangd Apache-2.0 with LLVM exception, gopls
BSD-3, pyright MIT, typescript-language-server Apache-2.0, jdtls EPL-2.0, ruby-lsp MIT,
sourcekit-lsp Apache-2.0, kotlin-lsp Apache-2.0; **golangci-lint and shellcheck are GPL-3.0**,
`intelephense` is proprietary (so `phpactor`, MIT, is the PHP default), and erlang_ls is archived
(so `elixir-ls`/Lexical are the BEAM defaults).

**Package-manager families** are `dev.pkg.<family>`: `js` (pnpm), `py` (uv), `rust` (cargo), `go`
(go mod), `java` (maven/gradle), `dotnet` (nuget), `ruby` (bundler), `php` (composer), `elixir`
(hex/mix), `dart` (pub), `swift` (spm), `c`/`cpp` (none by default), `haskell` (cabal), `ocaml`
(opam), `lua` (luarocks), `perl` (cpan). `dev.pkg.py.manager` answers from which of uv/pip/poetry
is installed, with uv first; on a PEP 668 system python, `uv` is the answer rather than `pip`.

### 12.5 Filetypes: `dev.files.<type>`, and the fs rule

`fs` owns **bytes**: stat, list, move, copy, hash, read a bounded prefix. `dev.files.<type>` owns
**structure**: parse, validate, query, transform a file of that type, as a *view* over the `fs`
node (the same split as `fs` vs `config`, §7.5). A file is always an `fs` node; the typed view
exists only when its extension (or the type it enables) is on.

| type | view | default tools | optional |
|---|---|---|---|
| `md` | headings, links, frontmatter, code fences | markdownlint, mdformat, glow | pandoc, lychee, marksman / markdown-oxide |
| `json` | keys, path query | jq | jaq, fx, dasel |
| `yaml` | documents, keys | yq | yamllint, yaml-language-server |
| `toml` | tables | taplo | — |
| `sql` | statements, tables referenced | sqlfluff, sql-formatter | pgFormatter, sql-language-server |
| `sqlite` / `wal` | tables, schema, pragmas | sqlite3, litecli | sqlean |
| `csv` / `tsv` | columns, types, row count | miller (`mlr`), csvkit | qsv, duckdb |
| `dockerfile` | stages, instructions | hadolint | dive, dockerfile-language-server |
| `nix` | attrs, packages | nil or nixd, alejandra | statix, deadnix (nixpkgs-fmt retired) |
| `tex` `typst` | structure | texlab, chktex (tex); tinymist, typst (typst — typst-lsp is retired) | tectonic, latexmk |
| `proto` | messages, services | buf | protoc |
| `graphql` | schema, operations | graphql-language-service (in graphiql) | — |
| `tf` / `hcl` | blocks, resources | terraform-ls, `terraform fmt` | tflint, checkov |
| `html` `css` | document tree, selectors | tidy, htmlhint; stylelint | prettier, lightningcss |
| `make` `cmake` | targets, rules | checkmake; cmake-lint (neocmakelsp for the LSP) | cmake-format is stale |
| `xml` | tree | xmllint | xsltproc |
| `parquet` | schema, columns | duckdb | pyarrow |

The rule, in five lines: **bytes are `fs`, semantics are `dev.files.<type>`**; when a file could be
either, `fs` wins; an unknown type stays `fs` with no typed view; CSV/Parquet are `dev.files`
views for the format and `dev.data`/`dev.db` for the dataset or table (the same bytes, different
questions); a `.wal` file is never edited — it is read as a SQLite artefact. The view is offered
only when its toolset is enabled. Tool names in the table are current as of 2026-12-21: several
that look obvious are retired or do not exist — `mdcat` (archived), `nixpkgs-fmt`, `typst-lsp`,
`ansible-language-server`, `md-language-server`, a make language server, and any Apache-conf, INI
or `.env` language server.

### 12.6 Databases: a default set, not the named engine

`dev.db` is the case that shows the rule working. A query about SQLite installs the default set —
`sqlite3`, the PostgreSQL client (`psql`, `pg_dump`, `pg_isready`), and `duckdb` — so the next
question about Postgres needs no install; MySQL (`mysql`, `mycli`), Redis (`redis-cli`), MongoDB
(`mongosh`) and a GUI client are optionals. Cells: `dev.db.engines` (what is present),
`dev.db.sqlite."<path>".tables`, `dev.db.pg.<conn>.databases`, `dev.db.migrations.tool` (sqlx-cli,
atlas, alembic, flyway are optionals chosen by the project's stack). All three defaults are CLIs
well under 100 MB with no daemon — the default rule of §12.9 — which is why the whole set can be
promised at once; Redis and MongoDB are servers and stay optional for that reason too. The same pattern applies to
every subdomain: **the default toolset is the whole set, the optionals are the remainder.**

### 12.7 Containers: a root domain of their own

C57 introduces a root **`container`** domain, because containers are an execution environment, not
a development tool:

```
container.runtimes            docker (cli + engine), podman, nerdctl, colima/lima (macOS VM)
container.images              container.images.count, ."<name>".digest, .size
container.<runtime>.ps        container.docker.ps, .containers.<id>.state
container.compose             services, health, ports (container.docker.compose)
container.build               buildx builders, cache
container.limits              cpus, memory, disk (container.docker.info.limits)
```

Docker, buildx, compose, `dive`, `hadolint` and `trivy` are the default toolset; Podman and
nerdctl are optionals. Containers are visible to `intent` and to agents through the same
capabilities (`capability.run.container`, `capability.build.image`) and every container
operation goes through the write gate (§25.2) — creating, stopping and removing are writes.

### 12.8 Editors: the user's and the agent's are different tools

A GUI/TUI editor is for a person: `nano`, `micro`, `fresh`, `helix`, `neovim`, `emacs` — a user
may have a preference, and `dev.edit.user` records it. An agent does not open a TUI; it edits
through **transforms**: `sed`, `awk`, `perl`, `sd`, `patch`, `ast-grep`, `comby`, `tree-sitter
query`, `jq`/`yq`/`dasel`, plus the parser views of §12.5 — each with a dry-run diff and an undo
(§15.5). So `dev.edit.agent` lists the non-interactive toolbox and `dev.edit.user` the editors,
and no capability in the agent path requires an editor to be installed. An interactive editor is
an optional attachment at best (Helix can be fed from stdin with `hx -`); the defaults are
transforms and diff renderers. A "good editor" for a
human is not a "good editor" for the agent, and the domain says so.

### 12.9 Extensions and the five priority domains

The extension families (replacing the earlier shortlist) are: `core` (the baseline of §11),
`dev` (the preferred language tier), `data` (AI & data science), `web`, `cloud`, `system`,
`mobile`, `db`, `container`, `docs`, `media`, `archive`, `net`, `sec`, `ai`.

| Extension | Subdomains it enables | Default toolset (summary) | Optional |
|---|---|---|---|
| `dev` | `dev.lang.{c,cpp,rust,python,js,ts,go,shell}`, `dev.build`, `dev.edit`, `dev.lsp` | baseline compiler set, rust, go, node/ts, python/uv, rg/fd/jq/just, shellcheck | other languages |
| `data` | `dev.data`, `dev.db` | jupyter stack, pandas, polars, duckdb, uv, default db set | dvc, mlflow, quarto, julia, r, spark, kafka |
| `web` | `dev.web`, `dev.lang.node` | prettier, eslint, stylelint, tidy, nginx, lychee | caddy, playwright, bundlers |
| `cloud` | `dev.cloud` (iac), `container` | terraform/tofu, kubectl, helm, docker, buildx, compose | k9s, pulumi, aws/gcloud/az, ansible |
| `system` | `dev.lang.{c,cpp,rust,zig}`, `dev.embedded` | clang, cmake, ninja, gdb/lldb, qemu | arm-none-eabi, probe-rs, openocd, platformio |
| `mobile` | `dev.lang.{swift,kotlin,dart}` | swift, kotlin, flutter/dart, adb, simctl | fastlane, maestro, xcodebuild |
| `db` | `dev.db` | sqlite3, psql, duckdb | mysql, redis, mongo, GUIs |
| `container` | `container` | docker, buildx, compose, dive, hadolint, trivy | podman, nerdctl, colima |

The five domains the round names as priority — AI & Data Science, Web Development, Cloud &
Backend, Systems & Embedded, Mobile Apps — are `data`, `web`, `cloud`, `system`, `mobile`; each
has a default toolset sized to the ≥ 60% rule and an optional list reaching ≥ 90% (§12.3).

**What may be a default**: a CLI under ~100 MB, permissively licensed, with no daemon and no
login. SDKs, servers, copyleft-only tools and anything that needs an account stay optional
(Terraform is BUSL-1.1, so `tofu` is the default and `terraform` is the optional; bacon and k6
are AGPL-3.0; Redis is tri-licensed, MongoDB SSPL — all listed, none dropped by licence, §3.3).
Measured against the 2026 surveys: the ten-per-domain default sets proposed by the research cover
23 of the 51 Stack Overflow language options, 11 of its top 12 (PowerShell is excluded), 100% of
TIOBE's top four and Octoverse's top three — about 84% of the weighted language points
(516 of 617, computed from the eleven top languages; respondent-level share is not derivable from
multi-select data).

### 12.10 What this changes elsewhere

- **§7.5 / §7.12**: `dev` is no longer "phase 2"; it and `container` are registered domains with
  subdomains as namespaces, and the domain registry lists them alongside `fs`, `pkg` and the rest.
- **§21.7**: the bottom bar's `toolchain` segment reads `dev.lang.*` / `pkg` rather than a fixed
  string.
- **§11.1–19.2**: extension families are the list in §12.9; `toolchain.<id>-ext[...]` selects them;
  the baseline remains the modern-CLI floor and `ext[dev]` adds the language tier.
- **§15.4**: capabilities resolve through `dev.*` providers (`capability.format.markdown` →
  `markdownlint`/`mdformat`; `capability.query.json` → `jq`), and a `dev.*` capability can be
  "absent" until its subdomain is installed — which is exactly the `ensure` path of §15.4.

---


## 13. Knowing what exists: the file-type universe and the package catalogues (new in v0.11, from C58–C60)

> **In brief** — *Concept:* knowing what exists: seeds at build and refresh at runtime, the file-type universe, recognition, the type→semantics→tools join, the package catalogues, popularity and ranking, classification, Nix as a declarative resource, maintenance · *Basis:* C58–C60; filetype-universes, package-catalogues and nix-knowledge-resource annexes (IANA 2,393; smi 908 types, GPL; 2,839 UTIs; formula.json 8,801; nixpkgs sweep 14.5 s) · *Stance:* the licence decides what is embedded (mime-db, linguist) and what is read from the host (shared-mime-info, magic); popularity is dated and sourced · *Implementation:* merged type records with provenance per field; `pkg.<mgr>.catalog.<name>`; ranking 0.45/0.20/0.15/0.10/0.10 · *Edges:* Nix is offered once through the upstream installer; home-manager and nix-darwin option documents are ingested when present

Rounds 7 and 9 built the machinery to ground a tool once you know its name. Round 10 asks a
prior question: how does the program know **what can exist at all** — which file types it may meet
on this host, and which tools any package manager could deliver — before a query names them? Two
a-priori sources answer it, and both are seeded at build time and refreshed at run time:

1. the **file-type universe**: the MIME/media-type registries, shared-mime-info, the macOS UTI
   hierarchy, libmagic — merged into one type record per type, so recognition, semantics and the
   `dev.files.<type>` view hang off the same node;
2. the **package catalogues**: each manager's own index (Homebrew's formula JSON, nixpkgs'
   `meta`, Debian's `Packages`, Arch's sync db, …) with descriptions, licences, dependencies,
   main programs and — where it exists — popularity, normalised into one catalogue record.

### 13.1 Seeds at build, refresh at runtime

Both universes ship as **compiled seeds** inside the binary (small, offline, reviewed with each
release) and are **refreshed at runtime from the local OS and the manager on the host** — the
catalogues a machine actually has, not a snapshot from our build server. `seed@version`,
`seed@built`, `seed@refreshed` are cells; the refresh is a job (§22.9) with a lock entry.

**Build-time seeding is the expensive half (v1.1, from C73–C74).** The seed is produced at
build time by whatever is best on the build machine — frontier-class models on 8–12 GB of RAM are
in budget for the build job (classification of descriptions into capability categories, label
dedupe, synonym generation, man-page field extraction) — and shipped as data. Runtime then has a
pre-index and refreshes only a delta. The seed is expected to include the curated default sets and
extension families (§12) so that first run is fast. Across distributions, catalogue extraction may
also run against official container images (latest Debian, Fedora, Arch, Alpine, openSUSE) to read
each index natively and port the records out — one deterministic path beside the curated Nix
route.

**Should Nix be the substrate? (C79, Q93)** The user asked whether leaning on nixpkgs everywhere —
its store, its recipes, its meta and option documents — would be simpler and more uniform than
harvesting every distribution's catalogue. It is a fair question and the honest answer needs
research: nixpkgs is far wider than any single distribution's index and gives one acquisition
route, one licence field, one option system, and a cache of binary substitutes; what it does not
give is a distribution's own truth (the version apt will install, security-patched packages,
kernel modules, GUI casks) and it costs a store on disk and a first install. The candidate
answers — *nix-primary with native fallback*, *catalogues in parallel with nix as one of them*,
or *native-primary with nix offered* — have been researched (V268–V277, `nix-universal-substrate.md`,
2026-12-22) and the answer is in §13.8: **nix-primary, native fallback, offered once and
reversible** (D124). Nix is still never required: a host that declines it keeps the native
catalogues.

### 13.2 The file-type universe: four sources, one record

| Source | What it knows | Size (measured 2026-12-21) | Local form | Licence |
|---|---|---|---|---|
| **IANA media types** | the registered names `type/subtype` — 2,393 registrations (application 1,834, video 97, …) | per-type CSV exports; **no combined file, no extension data** | fetched at build | no licence statement (ICANN terms) |
| **shared-mime-info 2.4** | 908 types, 1,225 globs, 507 magic blocks (885 matches), 496 `sub-class-of`, 323 aliases | `mime.cache` 158 KB; 2.5.1 (not yet shipped) is 1,038 / 1,441 / 657 | `/usr/share/mime/` on Linux | **GPL-2.0-or-later** — parsed at runtime, not embedded |
| **macOS UTIs** | CoreTypes: 768 exported + 474 imported = 1,242 ids; `lsregister -dump` knows 2,839 UTIs and 5,864 `conforms-to` edges | dump 24.5 MB, 4.3 s | `mdls`, `CoreTypes.bundle`; **no list-all command** | system |
| **libmagic** (`file`) | 362 Magdir files of content rules | `magic.mgc` 7.3 MB | `/usr/share/file/magic.mgc` | BSD-2-clause-like |
| **mime.types** | Apache 783 types / 1,010 ext; nginx 80 / 108; Python 198 built-ins | small | `/etc/mime.types`, package files | permissive |
| **mime-db 1.54** | 2,522 entries, 1,291 extension→MIME pairs, no magic | ~0.3 MB | fetched at build | MIT |
| **linguist** | 869 languages: extensions, filenames, interpreters, aliases | ~0.7 MB `languages.yml` | fetched at build | MIT |

None of these is complete alone. IANA has no extensions. shared-mime-info and the UTI database are
per-OS (macOS has **no** `/usr/share/mime`, no `xdg-mime`, no `mimetype`; Linux has all three). The
union of the extension tables is **2,126 pairs over 1,835 extensions, with 236 collisions** —
`.ts` is TypeScript or MPEG transport stream (macOS `UTType(filenameExtension: "ts")` answers the
transport stream, with four candidates), `.m4` is m4 or audio, `.h` is C, C++ or Objective-C —
and mime-db and shared-mime-info disagree on 204 of their 507 shared extensions. **Dockerfile has
no MIME type anywhere** — it is a filename rule only; **`.db-wal` is in no source at all** (its
header `377f0682` is the only recognition). The merged **type record** is one row per MIME type
with the union of the facts and the **provenance per field**.

```
type.<mime>  { aliases[], extensions[], magic[], subclass_of, uti, conforms_to[],
               description, language_ids[], category, default_view, tools{default,optional},
               sources[] }
```

`type.text/markdown` → extensions `md markdown mdx?`, uti `net.daringfireball.markdown`,
language `markdown`, view `dev.files.md`, tools markdownlint/mdformat/glow (§12.5).

### 13.3 Recognition: content before name

The order is **magic → UTI → MIME by extension → unknown**; each match carries the source and a
confidence, and a disagreement (an extension saying `.png`, magic saying JPEG — measured on a real
Photos library in round 6) is reported, never silently resolved. The tools themselves disagree:
`xdg-mime` picks a backend by chain and on this host preferred `mimetype` (glob-first) over `gio`,
so the two give different answers for a `.ts` file; `file` calls a `.ts` source
`application/javascript`, and for a Parquet file reports "Apache Parquet" while `--mime-type` says
`application/octet-stream`; and libmagic has no rule for a `.db-wal`. So recognition is not a
single call: the engine takes magic from libmagic, the type from the OS (UTI / `gio`) when it
exists, the extension map when neither decides, records which answered, and treats Parquet,
Dockerfile and `.db-wal` as **known gaps with a rule of our own** (magic `PAR1`, filename
`Dockerfile`, magic `377f0682`) in the seed. `type."<path>"` is a cell:
`type."~/Downloads/x"` → `{mime, uti, language, confidence, by}`. On macOS the UTI comes from the
system (`mdls`); on Linux from `xdg-mime`/`gio`; `file --mime-type` is the fallback everywhere;
unknown stays `application/octet-stream` plus the observed magic, and is **not** forced into a
view.

### 13.4 From type to semantics to tools

`type.<mime>` is the join table the round asks for: type → language → `dev.files.<type>` view →
default and optional tools → capabilities. A type with no view is still typed (magic, extension)
and its `fs` handling works; a type with a view gains parse/validate/transform when its toolset is
enabled (§12.5). Classification is data, not code: a type record names the capability family it
serves (`text.markdown`, `data.sqlite`, `image.jpeg`).

### 13.5 The package catalogues: what every manager already knows

Each manager publishes an index with more than the install command. The catalogues are ingested
into `pkg.<manager>.catalog.<name>` records:

| Manager | Index (measured 2026-12-21) | What it carries | Popularity signal |
|---|---|---|---|
| Homebrew | `formula.json` 32.9 MB, **8,801** formulas; `cask.json` 20.0 MB, 7,963 (no `license` key) | `desc`, `homepage`, `license`, `versions`, `dependencies`, `bottle`, `keg_only`, `deprecated`, `aliases` | analytics 30 d / 90 d / 365 d: 23,166 formulae, 28.1 M events in 30 d — **counts operations, not users**; opt-out exists |
| Nix | `packages.json.br` 10.6 MB → 422.8 MB; **152,779** attrs, 27,345 with `mainProgram`; nixpkgs 342 MB, 45,956 `.nix` files | `description`, `license`, `mainProgram`, `platforms`, `position`, outputs | none per package (surveys only); search.nixos.org is an OpenSearch index: 152,774 packages, 26,267 NixOS options, 5,630 home-manager, 1,165 darwin |
| Debian | trixie main: **68,829** binary / 37,652 source; `Contents` 12.7 MB | description + long description, `Depends`, `Recommends`, `Homepage`, `Section`, `Priority`; **no licence field** | popcon `by_inst`: 230,996 rows from 297,882 submissions; "vote" = used in 30 days; lagging |
| Arch | sync db: 15,811 (core 300 + extra 15,327 + multilib 184); AUR via RPC | description, deps, licence; AUR: votes, popularity | AUR votes/popularity (yay: 2,651 votes); pkgstats opt-in (ripgrep: 26,787 samples, 79.8%) |
| Alpine | `APKINDEX`: 27,587 | short fields | none |
| Fedora 43 | repodata: 77,664 rpms, 16 MB primary; comps 158 groups | description, licence, requires | none |
| openSUSE Tumbleweed | 52,968 | description, requires | none |
| Gentoo | 19,461 (git tree 2.8 GB) | description, licence, use flags | none |

A **normalised catalogue record**:

```
pkg.<mgr>.catalog.<name> { version, summary, description, homepage, licence[],
                           deps[], main_program, files?, deprecated,
                           popularity{metric,value,window,source,date},
                           categories[], tags[] }
```

### 13.6 Popularity, and ranking candidates

When several tools do the same job — the dupe finders of round 6 are the example — the user
should see which are actually used, not just which exist. Popularity is a **field with a source and
a date**, never a bare number: Homebrew analytics installs (with the caveat that it undercounts
opt-outs), Debian popcon, Arch pkgstats, npm/PyPI/crates download counts, GitHub stars. It is
normalised **within its ecosystem** (a Homebrew count is not comparable to a crates.io count) and
combined with: capability fit, maintenance (last release, archived?), licence (§3.3), size, and
probe facts from the tool card (§11.4). The default weights — **fit 0.45, popularity 0.20,
maintenance 0.15, licence 0.10, size 0.10** — are a starting point, recorded in the plan's
explanation so the user sees why one dupe finder outranked another. Caveats written into the
field: Homebrew analytics counts *operations*, so re-installs inflate it and opted-out users are
absent; popcon lags and is Debian-only; pkgstats is opt-in; Nix has no per-package popularity at
all (the score falls back to fit and maintenance). `capability.dedupe.files@candidates` returns the ranked
list with pros and cons, and the plan's dry-run says why it picked one (§15.4).

### 13.7 Classification: annotate what the catalogue says

Every catalogue description is text, and the semantic layer already exists (§11.5): summary,
keywords, BM25, embeddings, optional small-model proposals validated against ranges. The
classifier assigns each package **intent categories** from our own capability vocabulary
(`dedupe.files`, `format.json`, `serve.http`, `lint.markdown`, `convert.image`, …), with a
specialisation path where one exists (`compress.archive` → `compress.archive.zip`), and keeps the
evidence. So "something that finds duplicate files" is a query on our index that lands on
`capability.dedupe.files` candidates, whether or not the user knew the tool's name.

### 13.8 Nix as a declarative resource — and a capability we may offer

nixpkgs is the richest catalogue of the set because its definitions are **programs**: each package
is a derivation with `meta` (`description`, `longDescription`, `license.spdxId`, `mainProgram`,
`outputsToInstall`, `position` = file:line), inputs, phases and outputs, and each module is a set
of **options** whose names map to real config files and environment variables (§10). What that
yields:

- `pkg.nix.<attr>.meta`, `.outputs`, `.deps`, `.files` (via `nix-index`), `.position` — grounded
  facts with a line in nixpkgs. Measured on this host (Nix 2.36.1): `legacyPackages.aarch64-darwin`
  has 29,045 attrs / 25,653 derivations, and a **full one-platform meta sweep takes 14.5 s warm**
  for 26,467 records (9.7 MB) — cheap enough to run as a background job; `nix search nixpkgs …
  --json` is 26.5 s cold / 1.2 s warm and returns only description/pname/version, so the sweep
  uses `nix eval` instead. In Nix 2.36's `nix derivation show` (schema v4) the build metadata —
  `pname`, `version`, `buildInputs`, `configureFlags` — has moved to `structuredAttrs`, with
  `env` holding only the output name; runtime dependencies come from `references`/`closureSize`,
  not from the `.drv`. `nix-index` is a separate build (the full walk timed out at 300 s here);
  prebuilt index databases are 70–113 MB (a `-small` variant 1.2–1.8 MB) — so file paths are
  populated lazily from it, not eagerly.
- **options as config knowledge**: `programs.git.userName` → `~/.config/git/config` (an
  inference the research marks UNVERIFIED — the option docs carry a type, default, example and
  module source, not the target path); `services.nginx` → its config file; the module system's
  option JSON is a map of *where settings live* only partly — `option_source` is the module link,
  and the managed files come from parsing the module body (`environment.etc` appears 451 times in
  414 files, `systemd.services` in 1,459). So NixOS/home-manager/darwin options are a **config
  knowledge source** (§10) with a parser step, not a ready-made mapping;
- **the store as evidence**: `nix path-info --json -S` gives closure and NAR sizes,
  `nix why-depends` the dependency path, `nix store diff-closures` what an upgrade changed;
- derivation env attributes (`buildInputs`, `configureFlags`, `installPhase`) as text for the
  semantic layer — the "natural-language resource" of C60.

**The counter-offer.** If Nix is absent and the user wants the full capability base, the program
offers — once, with consent, through the same plan/undo machinery — a **reversible** Nix
installation, and records it as an artifact (D83). Which installer, settled by the user in round
11 (C62) and verified against the host: **upstream, from NixOS** — in Dec 2026 `nixos.org/download`
offers Nix 2.36.1 through `https://nixos.org/nix/install` (the scripted installer, no receipt;
uninstall is manual: restore `/etc/*.backup-before-nix`, unload two plists, delete `/etc/nix`,
`/nix`, the `synthetic.conf` line, the 32 `_nixbld` users and the profile lines) — and the newer
upstream **`NixOS/nix-installer`** (the "official Nix installer maintained by the NixOS community
and the Nix team", LGPL-2.1) writes a receipt `/nix/receipt.json` and has `uninstall`. The host
runs the latter (`nix-installer 2.36.1`, planner `macos`, 9 actions), so the engine prefers the
receipted path when it counter-offers and treats the scripted route as manual-undo. We detect an
existing install (`nix --version`, `/nix`, `/etc/nix/nix.conf`, `~/.nix-profile`, the `_nixbld`
users, the Nix LaunchDaemons — one of them may still carry a `systems.determinate.…nix-hook` label
from the installer's history) and never touch it. Footprint: 256 MB base store, +342 MB per nixpkgs
tree; probing here grew `/nix/store` from 2,228 paths / 256 MB to 3,471 / 1.3 GB — a size the
consent screen must say. Declining leaves everything else working: the catalogue is still seeded
from the manager in use.

**On macOS also `home-manager` and `nix-darwin`** (C62). Both are option systems whose documents
are a map of *declared* configuration — `programs.*` for the user, `system.defaults`,
`environment.etc`, `launchd.*` for the machine. Their option JSON is **not published** as files
(probed: 404 on six paths); the darwin manual page (1.23 MB) carries 1,167 `opt-` ids (services
306, system 255, launchd 249, programs 106, …) and home-manager publishes per-module mdBook pages;
search.nixos.org indexes ≈ 5,630 home-manager and 1,165 darwin options. When either is on the
host, the option documents are ingested with `name`, `type`, `default`, `example`, `description`,
`declared-by` (module path) — and, because **macOS "configuration" is often a command rather than
a file**, each option record carries a `writes[]` list derived from the module body:
`{kind: file|default|command|plist, target}`. Examples verified from module sources:
`programs.git` → `~/.config/git/config` via `xdg.configFile`; `programs.ssh` → `~/.ssh/config`;
darwin `networking.dns` → `networksetup -setdnsservers` per service (not a file);
`system.defaults.*` → `defaults write` in the user's or system's preferences domain;
`launchd.daemons` → `/Library/LaunchDaemons/` + `launchctl load -w`; `launchd.user.agents` →
`~/Library/LaunchAgents/` via `launchctl asuser`. **Caution**: with `nix.enable = true`,
nix-darwin owns the Nix daemon and `nix.conf`, aborts on a custom `nix.custom.conf`, and
uninstalling Nix underneath it breaks networking — so when nix-darwin is present, the engine
treats Nix as *managed elsewhere* and does not offer its own install or uninstall.

**The substrate decision (v1.2, Q93 → D124).** The nixpkgs snapshot of 2026-12-17 holds 152,779
attributes over 117,241 unique package names — 25,247 top-level (23,639 names) and 127,532 nested
(rPackages 35k, haskell 19.6k, python 3.13 and 3.14 12k each) — against 8,801 Homebrew formulae
(+ 7,963 casks), 68,829 Debian, 15,811 Arch, 27,587 Alpine and 77,664 Fedora records. Declared
platforms: x86_64-linux 137,230, aarch64-linux 135,564, aarch64-darwin 124,893, and **x86_64-darwin
71** — nixpkgs 26.11 dropped Intel Macs. Licence metadata is present for 91.4 % (79.1 % with an
`spdxId`, 13,133 none, 8,920 unfree). Substitutes hold up: of 45 sampled top-level attributes the
binary cache answered for 43/43 on x86_64-linux, 40/40 on aarch64-linux and 37/38 evaluated on
aarch64-darwin. One full meta sweep is 14.5 s warm per platform; `nix search --json` returns only
description, pname and version (26.5 s cold), so the seed is read from `packages.json`, not from
`nix search`. Flox already builds a catalogue this way (daily evaluation of a nixpkgs fork with
narinfo checks), and mise 2026.12.15 added an experimental Nix backend; no surveyed tool pairs
nixpkgs as catalogue with a native-manager fallback, which is what we would do.

So: **nixpkgs is the base catalogue and, where the user lets us, the acquisition route**; the
host's own managers stay as an overlay for what nix does not carry — 7,963 GUI casks, proprietary
binaries (unfree only), kernel modules, firmware and systemd units, which live in NixOS modules
rather than in package meta — and as the fallback when nix is absent or declined. The seed is the
full attr table for the pinned rev, with a per-platform `meta.platforms` mask applied at load;
refresh is a re-evaluation on rev change plus the native delta. Cross-source identity is the
Repology project id where it exists (342,072 projects, 5.25 M package records — but only about
55 % of Debian's, 31 % of Fedora's and 45 % of Alpine's packages are mapped, so the join is a
hint, not a key). Docker is not needed to read the other indexes: the static index files are
published; containers are only useful for *probing* a family's live behaviour.

### 13.9 Maintenance

What is **embedded** and what is **read at runtime** follows from the licences: the seed carries
the IANA names, mime-db (MIT), the Apache/nginx/Python tables, linguist (MIT), the catalogue
schema and our own rules for the gaps — **not** shared-mime-info's XML (GPL-2.0-or-later) and not
`magic.mgc`; those are parsed from the host at runtime, as is `lsregister -dump` (4.3 s, so once at
start and on refresh, never per file). Seeds are versioned per release; the runtime refresh reads
local `shared-mime-info`, `mdls`, `magic.mgc`, the manager's index and `formula.json` on a cadence (weekly for the managers that
change daily, on toolchain change otherwise). Each record keeps `sources[]` with date and origin;
a record older than its source's mtime is re-derived, the rule of §2 (Tier 0). Disk: the compiled
seeds are a few MB; the full Homebrew formula JSON and a nixpkgs meta dump are tens of MB and live
in the cache, evictable like any other cache (§22.9).

---


## 14. Top-down grounding: from a sentence to a chain (new in v0.12, from C63–C64)

> **In brief** — *Concept:* top-down grounding: bottom-up vs top-down, the skeleton and the slots, slot kinds, constraints (specificity, deny sets, inheritance, uniqueness), the slot UI, the candidate index, the `net` domain, what it never does · *Basis:* C63–C64; slot-filling-prior-art and network-and-macos-nix annexes (fish, carapace, Fig→Amazon Q, inshellisense; CLAM, AmbigQA; lsof vs netstat) · *Stance:* a slot resolves silently only when the candidate set is a singleton with non-inferred provenance and read effect; otherwise it is shown; Enter never accepts ghost text · *Implementation:* ghost text + popup (≤5 with a counter), nested slots, `Ctrl+D` dry-run preview, `?` back to the sentence · *Edges:* `net` is a root domain with declared privilege and partial cells; public-address probes are opt-in and never cached

Rounds 7 to 10 built the **bottom-up** side: tools grounded into cards, types into records,
packages into catalogues. Round 11 asks for the other direction: a sentence, a query, a phrase —
"remove the duplicates in my big folders", "serve this directory on 8080", "the csv from
yesterday" — resolved **down** to a chain whose every part is something on this host, or is
offered back as a slot to fill. This is the layer between language and the contract of §16.

### 14.1 Two directions

| | Bottom-up (the index) | Top-down (the resolution) |
|---|---|---|
| question | what exists, what is it, what can it do | what did the request mean, here |
| built by | grounding (§11), types and catalogues (§13) | the resolver: parse → skeleton → slots → constraints → fill |
| output | `type.*`, `tool.*`, `pkg.*.catalog.*`, `capability.*` | a contract (§16) with every slot filled, or a list of candidates |

Both are needed: the bottom-up index is the vocabulary the top-down resolver fills from. The
intent endpoint of §15 is the persona of the top-down resolver for a whole sentence; §14 is the
mechanism, shared by the prompt (dotted cells, switches, arguments), by the intent endpoint, and
by an agent composing a contract directly.

### 14.2 The skeleton, then the slots

A request is parsed into a **chain skeleton**: nodes with a known `op`, and *holes* where the
request names something but does not pin it down:

```
"serve ~/site on 8080"        → tool(scoresite)  [root=~/site] [port=8080] [bind?] [server?]
"the csv from yesterday"      → iterate(filter)   [dir?] [mtime=yesterday] [pattern=*.csv]
"clean duplicates in ~/big"   → tool(dedupe)      [tool?=fdupes|jdupes|rmlint|fclones] [dir=~/big] [by=size-hash]
```

The skeleton's `op`s come from the capability vocabulary (§15.4); a phrase with no known `op`
stays text and goes to the intent compiler (§15), never to a guess.

### 14.3 Slot kinds

Every hole has a **kind**, and the kind says where candidates come from:

| Kind | Where candidates come from | Example |
|---|---|---|
| `enum` | a cell's values (domains, facets) | `--color=auto\|always\|never`; `dev.db.engines` |
| `path` | the graph: cwd, `ctx.history`, completion of `fs` children; constraining prefix | `~/Pictures/archive` |
| `glob` | `fs` pattern matches | `*.csv` |
| `type` | `type.<mime>` and `dev.files` known types | `text/markdown` |
| `date` | our date grammar (§8) resolved to a day/window | "yesterday" → `[2026-12-20T00:00, 2026-12-21T00:00)` |
| `filter` | a cell + comparator + value; regex | `mtime > 2026-12-20`, `name ~= ^trip` |
| `number` / `math` | a scalar, or an `expr` over earlier nodes | `1000` chunks, `count(n1.out) - 5` |
| `tool` | `capability.*@providers` (+ catalogue, installable) | `fclones` (present) · `rmlint` (installable) |
| `lang` | our own expression grammar, nested | `n1.out \| filter(.size > 1MB)` |
| `chain` | a nested contract or a saved plan | a pipeline saved as `plan:…` |
| `condition` | a boolean expression over cells | `dst is a directory` |
| `env` | configuration planes (§10): a variable and the plane it comes from | `TMPDIR@user-login` |
| `arg` / `switch` | the tool card's options (§11.4) | `-c 4`, `--min-size=1M` |
| `choice` | a fixed set offered by the daemon (strategy, mode) | `replace\|trash\|link` |

A kind may be **typed further** by the op that holds it (`path<dir>`, `number<int>`) and may carry
`inherit` (values the operator always needs: `TERM` and `ENV` for an interactive shell tool,
`LC_ALL` for sorted comparison) — resolved from the planes and unioned into the node, not demanded
from the user.

### 14.4 Constraints: specificity, exclusion, union

The candidates are constrained **before** they are shown:

- **Specificity.** Having a type record does not make every MIME type a candidate: a `type` slot
  is narrowed by its op (a csv transform offers csv-like types only, ranked by frequency and
  toolset support), and a `path` slot is narrowed by `path<dir>`.
- **Exclusion (deny sets).** Some fills are never offered however valid they look: `/bin`,
  `/usr/bin`, `/usr/sbin`, `/sbin`, `/etc` and other package- or system-owned locations are not
  install targets, not delete roots, not write candidates; a path the user cannot write is
  excluded for write slots; a root-level path needs an explicit confirmation even when the user
  typed it. The deny set is data (`slot.deny.read`, `slot.deny.write`) and every refusal says why.
- **Union (what the graph adds).** A slot's fill may **inherit** what the op requires even though
  the request did not say it: a shell tool gets `TERM`, `PATH`, `ENV` from the session planes; a
  build gets `CC`, `PKG_CONFIG_PATH` from the toolchain; an `http` probe gets the proxy from
  `net.proxy`. Inheritance is computed from the graph (§10 planes, §11 cards), shown in the
  preview, and marked `inherited` in the contract.
- **Uniqueness.** A slot is *resolved* only when the candidate set over **parse ∧ type ∧ safety ∧
  domain** is exactly one, its provenance is not `inferred`, and its effect is read-only. Then it
  fills silently. Zero → `unresolved`, with the closest candidates and why they were excluded;
  more than one → always shown with a counter (`2/5`), never a silent pick. (`git` does the same:
  a hex prefix shorter than four characters is ambiguous by rule, four or more resolves only if
  unique, otherwise the candidates are listed.) The daemon re-checks `satisfiable` (§16.2) so a
  stale fill cannot pass. Asking has a cost too — the clarification research (CLAM, AmbigQA)
  counts an unnecessary question as a failure — so the resolver asks only when the set is not a
  singleton, and prefers the popup (a glance) to a sentence.

### 14.5 When it is not unique: the slot UI

Only the slot being filled is asked; the rest of the chain stays visible. The interaction, in the
TUI (the same slot grammar is offered by the repl and as structured fields to an agent):

- **Ghost text** — the best candidate is shown inline, dimmed: `~/Pictures/archive──`. The
  invariant is **Enter never accepts the ghost** — Enter takes what was typed (and runs only when
  nothing is left to fill); `Tab` accepts it, `→` accepts to the next component boundary (Alt+→
  / Ctrl+→ accept one word or path component), typing narrows. Ghost text is only for slots with a
  single strong candidate; when the top two are close, the popup opens with no ghost. (`Tab` as
  accept vs open-menu is a platform split — fish opens the menu, zsh plugins accept — so ours is
  Tab = accept-or-menu with the menu shown once more than one candidate exists; `Ctrl+E` inserts
  the raw value and bypasses candidates.)
- **Popup** — a completion list anchored under the slot, at most five visible with a `2/5`
  counter: candidates with their kind, source (`installed` · `installable` · `from cell` ·
  `inherited`) and the evidence needed to believe one (`fclones — 2.5 MB, present; rmlint —
  installable via nix`). Arrows move, `Tab` cycles, `Enter` accepts, `Ctrl+Space` reopens; `Esc`
  steps back — popup → ghost → bare slot.
- **Nested slots** — accepting a candidate that itself has slots (a `chain`, a `lang` expression, a
  `filter`) opens those slots next; the chain renders as text with the filled parts in place.
- **Preview** — at any point `Ctrl+D` asks the daemon for the `dry-run` (§16.5): what the chain
  would do, counts and all, before any confirm.
- **Escape hatch** — pressing `?` at a slot returns to the sentence ("describe what you want in
  words") so the intent endpoint (§15) re-resolves it; a wrong skeleton is never a dead end.
- **Never blocking** — a slot the user leaves unresolved sends the contract with `satisfiable:
  false` only for nodes that do not need it (a `when` that is false); otherwise the contract waits.

### 14.6 The candidate index

Candidates come from the graph, not from a call to a model: `fs` and `ctx.history` for paths,
`type.*` for types, `capability.*@providers` and `pkg.*.catalog.*` for tools (present first, then
installable, ranked by §13.6), `dev.lang.*` for language expressions, the plane cells of §10 for
env values, the tool card's options for switches. The candidate set is a pure function of the
graph and cached; ranking is `match × provenance × context × capability fit` (R168), never
alphabetical-only; a model may *propose* a slot value when a phrase does not map to any cell
(§11.2's grounding rules apply: a proposal is `inferred`, and an inferred candidate may never be
the single accepted fill). No mainstream completion engine filters candidates by safety (bash,
zsh, fish, carapace, Fig/Amazon Q and inshellisense all complete syntax only — Fig was sunset in
2024-09-01 and its specs now ship inside Amazon Q Developer CLI; inshellisense is Microsoft's MIT
re-implementation with 600+ specs); the deny sets and specificity budgets of §14.4 are ours.

### 14.7 `net` — a root domain (C63)

Round 11 added the domain: the machine's network state is as much a part of "what is on this host"
as files and processes.

| Cell group | Examples | Source (macOS / Linux) | Rate | Permission |
|---|---|---|---|---|
| `net.iface.<dev>` | `addr`, `addr6`, `mac`, `mtu`, `state` | `ifconfig` / `ip -j addr` | 5 s | none |
| `net.link.<dev>` | `rx`, `tx`, `errs` | `netstat -I en0 -b` / `ip -j -s link` | 1–5 s | none |
| `net.route.default`, `net.routes` | gateway, dev | `route -n get default`, `netstat -rn -anv` / `ip route` (text — **`ip -j route` does not exist**; only `ip -j addr|link|neigh` are JSON) | 10 s | none |
| `net.dns` | `servers`, `search`, `resolver[]` | `scutil --dns` / `resolvectl status`, `/etc/resolv.conf` | 30 s | none |
| `net.port.listen` | `{proto, addr, port, pid, proc}` | `lsof -nP -iTCP -sTCP:LISTEN` / `ss -tulpn` (no JSON; `ss` text) | 10 s | **own sockets only**; root for others — the cell says `partial` |
| `net.conns` | state, local→remote | `lsof -i -F pcnPT` / `/proc/net/tcp` | 5 s | own only |
| `net.proc.<pid>` | `rx`, `tx` | `nettop -L 1 -P -J` / nethogs | 2 s | none |
| `net.proxy` | `http`, `https`, `socks`, `pac`, `exceptions` | `scutil --proxy` (SystemConfiguration only) / gsettings, `environment.d` | 60 s | none |
| `net.firewall` | state, rules | `pfctl -s info -s rules` / `nft -j list ruleset`, `iptables -S` | 60 s | **root** |
| `net.neigh`, `net.dhcp.lease` | neighbours; lease | `ndp -an`, `arp -an`, `ipconfig getpacket` / `ip -j neigh`, networkctl | 30–60 s | none |
| `net.wifi` | SSID, quality | `system_profiler SPAirPortDataType -json` (**7.5 s — never on the prompt path**) / `iw` | 60 s | SSID may need Location |
| `net.host`, `net.addr.local` | hostname, local address | `scutil --get`, `hostname` | 60 s | none |
| `net.addr.public` | v4/v6, ASN | third-party probe (five services tested; v4 and v6 differ per service) | opt-in, 5 min | **discloses the client** |
| `net.probe.{dns,http,tls,reach}` | A/TXT; timings; cert `notAfter`; open + RTT | `dig` (no `+yaml` on Apple's 9.10.6), `curl -w`, `openssl s_client`, `nc`, ping | on demand | none |
| `net.reconfig.*` (writes) | dns, proxy, hosts | plan: `networksetup -setdnsservers`, `gsettings set` | — | admin for some |

Two platform facts were measured and change the table: on macOS 27.3 **`netstat` has no TCP table**
(389 rows of unix/kernel-event/pfkey sockets only — `lsof` is the source, and it sees only your own
sockets unprivileged), and **`airport -I` no longer exists**. On Linux `ss` and `nmcli` have no JSON
mode; `nft -j list ruleset` and `networkctl --json=` do. The **Local Network privacy prompt**
(macOS 15+) exempts daemons started by launchd, root processes and command-line tools run from
Terminal or SSH — our TUI and daemon are exempt, a GUI bundle would not be — and `pfctl`/`tcpdump`
need root (`/dev/pf`, `/dev/bpf0` are 0600). Certificate facts: `/etc/ssl/cert.pem` holds 123
certs on this host; on Linux `/etc/ssl/certs/ca-certificates.crt` or `/etc/pki/tls/certs/ca-bundle.crt`,
overridable by `SSL_CERT_FILE`/`SSL_CERT_DIR`, `REQUESTS_CA_BUNDLE`, `CURL_CA_BUNDLE`.

Capabilities: `net.fetch` (curl/xh), `net.dns` (dig/dog), `net.probe` (mtr, ping), `net.listen` (nc, a local server), `net.scan` (nmap, optional, licence noted §3.3). Privilege is declared: `net.firewall`,
`net.dns.resolver`, `tcpdump`-grade reads need root or a grant; everything a normal user can see
is visible without it. `net.*` obeys the same rules as the rest: cells are read-only except through
a plan (`set-dns`, `add-proxy` are writes in the plane sense, §10), and an agent sees `net.ports`
before it binds a port.

### 14.8 What top-down grounding never does

- It never resolves a **denied** path, even to suggest it.
- It never fills a slot from a catalogue without saying that the tool would have to be installed
  (the preview shows the `ensure` step, §15.4).
- It never silently resolves an **ambiguous** slot: two candidates means a question, in the popup
  or in words.
- It never treats a phrase as a slot if it parses as §8 grammar — the grammar comes first, the
  intent endpoint is the fallback.

---


## 15. Natural language: intent, plan, capabilities (new in v0.7, from C50)

> **In brief** — *Concept:* natural-language intent: an intent as a first-class request, the pipeline, grounding the nouns, capabilities (resolve, ensure, learn), the typed plan, verification and the report, ambiguity policy, the agent surface, the transaction, the limits · *Basis:* C50; the nl-intent-planning and example-intents annexes (NL2Bash accuracy, LLMCompiler numbers, Photos library counts) · *Stance:* the nouns are enumerated before a command exists; a plan is a revisable DAG; the model states intent and reads the report · *Implementation:* `intent.<id>` cells; `intent.plan/run/verify/report`; evidence capped at 20 items / 4 KB · *Edges:* Q49–Q56 are the open details; the endpoint is optional, the prompt stays the default

The default way to use the program is the prompt — a dotted cell, a switch table, a graph
traversal — and the agent's way is the same calls with structured arguments. Round 6 names the third
entry: a person (or an agent) who can say *what they want* in a sentence the prompt cannot express,
and get the engine to work out the rest. "Move my recent photos I have downloaded to my photos
archive." "Index and organise the recently produced csv dataset in `~/data/project/dump` according
to json format, and by day."

This is not a chat. It is a **compiler**: a sentence goes in, a typed, reversible, verified
transaction comes out, and the engine is accountable for executing it. The chapter is written so the
scope stays bounded: every noun resolves to the host's own state, every verb resolves to a
capability the host can have, and everything that cannot be resolved is said plainly.

### 15.1 An intent is a first-class request

- **Syntax.** `? move my recent photos I have downloaded to my photos archive` at the prompt (the
  `?` distinguishes it from the namespace grammar of §8, which is unchanged); `:ask …`; a palette
  entry; and `intent.plan` / `intent.run` for the agent (§15.8).
- **It is an object.** `intent.<id>` is a cell with facets: `@text`, `@actors` (who asked),
  `@goal`, `@objects`, `@constraints`, `@success`, `@plan`, `@state`, `@report`, `@confidence`.
  An intent is registered before anything runs, so a session journal entry and a transaction exist
  even when the answer is "cannot, and here is why" (§15.9). `intent` is a **verb in §8**, not a
  second language: `intent.plan("…")` and `intent.run(plan)` compose with everything else, and the
  agent surface uses the same schema.
- **What it is not.** Not a conversation: no small talk, no questions answered, no code written
  for its own sake. Not a replacement for the prompt: the user's default stays the prompt with
  autocompletion, graph traversal and environment transparency; the intent endpoint is for the case
  where stating it explicitly is *harder* than saying it.
- **The contract.** Whatever the user or agent asks for is taken as something **to be made doable
  on this host by any means** — fully known, partly known, or unknown until probed — and the
  engine's first duty is to find out which.

### 15.2 The pipeline

```
  text ──▶ understand ──▶ ground ──▶ capabilities ──▶ plan ──▶ dry-run ──▶ confirm ──▶ execute ──▶ verify ──▶ report
              │             │             │            │         │                         │           │
         intent fields   enumerations  availability/  typed     expected                 jobs,       post-
         (§15.3)         as queries    install/learn   DAG       effect                   txn        conditions
```

Six ideas hold the pipeline together:

1. **The nouns are enumerated before any command is composed** (§15.3) — "recent", "downloaded",
   "photos", "archive" are selectors answered by the graph, not guesses.
2. **Every verb resolves to a capability, and a capability can be ensured** (§15.4) — if the tool
   is absent, installing it is a step in the same plan; if it is present but its usage is unknown,
   discovery fills the gap from the cards (§7.7, §10.5).
3. **The plan is typed and reversible** (§15.5) — steps with preconditions, postconditions, a
   dry-run form, an undo, a retry, a failure branch — not a shell string.
4. **Nothing is done that cannot be checked** (§15.6) — each step says how its effect will be
   verified; the report says which checks passed.
5. **Ambiguity is handled by a rule, not by nerve** (§15.7) — ask when two readings change an
   irreversible outcome; assume when the default is reversible and say so.
6. **It is registered** (§15.9) — intent, plan, jobs, commits, audit and session steps all point at
   one transaction id, so undo, replay and retrospective work.

### 15.3 Understanding, and grounding the nouns

An intent is read into six fields, each of which must resolve to something the graph can answer:

| Field | Example (C50) | Resolves to |
|---|---|---|
| goal | "move … to …" | a verb class (§15.4) |
| objects | "my recent photos I have downloaded" | an enumeration: paths + sizes + provenance |
| destination | "my photos archive" | an indexed location, or a proposed one |
| constraints | "by day", "by 1000 file chunks", "json format" | parameters of a transform/grouping step |
| success | implied: the photos are in the archive and not in Downloads | postconditions (§15.6) |
| fallback | "if that fails, do that instead" | an alternative branch (§15.5) |

**Selectors are queries, not adjectives.** The table below is the grounding dictionary; a selector
that is not in it is a question (§15.7).

| Phrase | Selector | Answered by |
|---|---|---|
| recent | mtime/creation within a window (default 7 d; "today"/"this week" narrower) | `fs.<dir>.children` with `@mtime`; macOS Spotlight `kMDItemFSCreationDate`; `find -newer` cross-check |
| downloaded | provenance: the macOS quarantine/WhereFroms xattr, or membership of `~/Downloads`, or a browser's download directory | xattr `com.apple.metadata:kMDItemWhereFroms`; Linux `recently-used.xbel`; `ctx.dirs.downloads` |
| photos | content type, not extension: UTI `public.image` / mime `image/*` / magic bytes, EXIF when present | `fs.<dir>` typed children; `file --mime-type`; exiftool where installed |
| my photos archive | an indexed location: `~/Pictures`, a registered alias (`ctx.aliases.photos`), or a declared archive root | `ctx`; `fs`; if nothing exists, the plan proposes one and says so |
| csv dataset | files with type `csv` + a parse check on the header | `fs`; `bin.<csv tool>` |
| by day | the grouping key is the file's date of record — content date if a column names it, else mtime, declared | step parameter; the plan prints which was chosen |
| by 1000 file chunks | a chunk size in files, not bytes | `split -l 1000` or the tool's equivalent |
| my two folders | **two** of possibly three duplicates | an ambiguity → ask (§15.7) |

The enumeration is the evidence the plan is built on, and it is shown in the dry-run: "14 photos
(3.2 GB) in `~/Downloads/trip-2020` with a WhereFroms xattr, newest 2026-12-18" — the user sees
what "recent" resolved to before anything moves. On macOS the same question can also go to
Spotlight (`mdfind 'kMDItemContentTypeTree == "public.image" && kMDItemFSCreationDate >= $time.today(-7)'`);
the graph's own walk is primary because it is the same answer the rest of the program sees.

**Provenance is a set of weak signals, not one field.** On the host measured for this round, 3 of
8 files in `~/Downloads` carried `com.apple.metadata:kMDItemWhereFroms`, the same 3 carried the
quarantine flag, and a Spotlight query for `kMDItemWhereFroms` returned no more than `xattr` did;
a browser's history had none. So "downloaded" is the disjunction — WhereFroms, quarantine,
downloaded date, membership of a downloads directory, a browser's own record — and the enumeration
says **which signal matched for each file**. `mv` preserves extended attributes (probed), so a
move keeps its provenance. And any grouping by day names its **date source and timezone** in the
plan: file mtime, a date column, or a filename convention — never an implicit guess.

### 15.4 Capabilities: resolve, ensure, learn

A **capability** is a verb the host can do, named independently of the tool that does it:
`capability.move.files`, `capability.import.photos`, `capability.format.json`,
`capability.group.by`, `capability.dedupe.files`, `capability.install.package`. The registry maps
each capability to candidate implementations from the class catalogue (§7.7) and the index cards,
with the facts a plan needs per candidate: present? version, switches, environment, dry-run flag,
undo method, verification method, licence.

Resolution is three-way, and each outcome is a step or a sentence:

| State | Test | What happens |
|---|---|---|
| **present** | `bin.<tool>` resolves and its card has the switches | use it |
| **present, usage unknown** | `bin.<tool>` resolves, but no card / no matching switch | learn: `--help`, man, §10.5 env cards, inference; a `document` step records what was learned |
| **absent** | `bin.<tool>` does not resolve | ensure: a package step (brew/nix/apt), or a non-installing run (`nix shell`, `pkgx`, `mise x`), or report "cannot on this host" with the nearest capability that exists |

"Ensure" is a first-class step kind (`ensure`), so an intent that needs `jq` or `mlr` or `fdupes`
carries the install in the same transaction, with the same dry-run and the same undo (uninstall).
The order of preference, from the provisioning research: a tool already present; an **on-demand
runner** that leaves no global state (`nix run nixpkgs#…`, 1.35 s cold on this host; `uvx`, 0.57 s;
`npx`, 1.40 s); a global install via the package manager; then `cannot`. Before an install the
plan simulates it (`brew install -n`, `nix build --dry-run`, `apt-get -s`) and records version,
size and reversibility; after it, re-probe and rebind the path. A capability with no provider is
reported unsupported, with what was searched — never replaced by an untyped shell string.

**When two tools do the same thing, the plan says why it chose one** — because it was present, or
because it is the only one that can do the step (e.g. only a deduper can hardlink rather than
delete), or because the user named it. It never silently picks the biggest hammer.

### 15.5 The plan: a typed, reversible transaction

A plan is a DAG of **steps**; a step is one declared operation, not a shell string.

```json
{
  "plan": "01jg…", "intent": "01jg…", "risk": "reversible",
  "steps": [
    {"id": "s1", "op": "enumerate", "selector": "recent+downloaded+image",
     "args": {"dir": "~/Downloads", "window": "7d"}, "out": "items"},
    {"id": "s2", "op": "ensure", "capability": "move.files", "tool": "mv", "if_missing": "skip"},
    {"id": "s3", "op": "move", "tool": "mv", "args": {"src": "$items", "dst": "~/Pictures/archive"},
     "pre": ["dst is a directory", "src ∩ dst = ∅"], "post": ["count(dst) += count($items)"],
     "dry_run": "mv -n", "undo": "move-back", "on_fail": "s3b"},
    {"id": "s3b", "op": "import.photos", "tool": "Photos.app", "args": {"src": "$items"},
     "on_fail": "s4"},
    {"id": "s4", "op": "trash", "tool": "trash", "args": {"src": "$items"}, "undo": "trash-restore"},
    {"id": "s5", "op": "verify", "checks": ["dst.count == before + n", "src.count == 0"]},
    {"id": "s6", "op": "report"}
  ]
}
```

Field list, fixed: `id`; `op` (`enumerate`, `ensure`, `move`, `copy`, `transform`, `import`,
`trash`, `verify`, `report`, `shell`); `tool`; `argv` — **an array, never a shell string**; `env`
(resolved from the §10 planes); `cwd`; `inputs`/`outputs`; `preconditions`/`postconditions` as
predicates on cells (`{"kind":"count","path":"…","eq":42}`, `{"kind":"absent","path":"…"}`);
`dry_run` (`{argv, expect_empty}`); `undo` (an op or `null`); `retry`; `timeout`; `on_fail`
(another step id, or `ask`/`abort`/`compensate`); `depends_on`; `idempotency_key` (`<plan>/<step>`);
`compensable` (false for an install or an emptied trash — named at confirmation). The plan itself
carries an **anchor** — the graph epoch and hash it was planned against — and `intent.run`
re-validates the preconditions against the current graph before the first step (compare-and-swap,
§9.4): a plan that no longer matches is `stale`, not executed.

- **No implicit shell.** Pipes are expressed as a chain of steps (`transform` → `transform`), not
  as `a | b`; a step that truly needs a shell says `"shell": true` and its argv is escaped by the
  engine, not by the caller. The research is blunt about why: NL→bash systems reach at best ~49%
  correct structure and ~36% fully correct commands (NL2Bash), and "commands often remain
  executable despite semantic errors" — a typed argv with postconditions is what catches that.
- **Dry-run is a property of every step, and it is two things**: the tool's own preview where it
  has one (`rsync -n`, `rmlint -n`, `fclones … --dry-run`, `czkawka -Q`, `git clean -n`,
  `brew install -n`, `mv -n` into a staging path), **and** the engine's own diff computed from the
  enumeration, which is authoritative — counts, bytes, sample paths. Where the tool has no preview
  at all the engine diff is the whole dry-run, and the plan says so. (`cp -n` is no-clobber, not a
  dry-run; BusyBox `find` lacks `-newermt` and GNU's `-printf` is GNU-only, though macOS `find`
  does have `-newerXY`; `fdupes` and `jdupes` have no dry-run and `jdupes -d` really deletes.)
- **Undo is per step and per plan.** A move is undone by moving back; a trash by restoring; an
  install by uninstalling; a transform by restoring the snapshot taken before it. The plan's undo
  is the reverse of the DAG, and the dry-run text recorded at confirmation is the undo journal's
  first line. `undo: null` forces a confirmation, and a step with no inverse is `compensable:
  false` and shown as such.
- **Risk class** is computed, not typed by the model: read-only › reversible › destructive, from
  the ops and the destination (a write under a managed root is reversible; a delete is not unless
  it goes to the trash). The write gate's rules (§24.2) apply unchanged; the MCP `ToolAnnotations`
  the agent surface publishes (`readOnlyHint`, `destructiveHint`, `idempotentHint`) are the same
  classification, so an MCP host sees the risk before it confirms.
- **Fallback is a branch, not a retry**: `on_fail` names the next step to try (the alternative
  tool, the conservative route), and a `failed` step with an `on_fail` does not fail the plan — the
  report says which path ran.

### 15.6 Verification, and the report that goes back

Every step that changes something declares a **postcondition** the engine can evaluate against the
graph: `dst.count == before + n`, `json.valid(files)`, `src.count == 0`, `file.exists(path)`,
`count(glob("*.json")) == 24`. Checks are cheap queries on the same cells the plan was built from.

- **A plan is verified when its postconditions pass**; the report gives per-step outcomes, the
  counts, the duration, and the verification result — "moved 14 photos (3.2 GB) to
  `~/Pictures/archive`; 14 present, 0 left in Downloads; checks passed" — not a wall of tool output.
- **What was discovered is part of the report**: tools installed, capabilities learned, assumptions
  made ("treated 'by day' as mtime — no date column"), and what was *not* done.
- **Failure reports what state things are in**, and what the undo would do: a partially applied
  plan is `partially-applied`, not `failed`, and the undo runs from the steps that completed.
- **Counts come from the authority, not from a directory listing.** A macOS Photos library on this
  host held 96,008 items in `Photos.sqlite` (`ZASSET`) against 21,759 files under `originals/` — a
  `find … | wc -l` postcondition would certify the wrong number; an import verifies against the
  library's own count (`Photos.sqlite`, or `osascript … count media items`). A CSV transform is
  verified by `jq -e` on every output plus equal row totals; a dedupe by "reference unchanged,
  redundant count 0, survivor re-hashes". And `du` is not a savings metric for clone files: an
  APFS `cp -c` clone is counted in each file's size (19.5 MB each, 39 MB for the pair), so "space
  saved" is reported as bytes not deleted, not as `du`.
- The report is one cell (`intent.<id>.report`), one prompt block, and one session step; the full
  step-by-step log is in the transaction (§15.9).

### 15.7 Ambiguity, questions, and the cost of assuming

The rule, in one table:

| Situation | Action |
|---|---|
| two readings change an **irreversible** outcome ("my two folders", "delete duplicates") | **ask** — a one-line question, the candidates listed, no plan yet |
| two readings but the default is reversible and likely ("recent" = 7 d; "downloaded" = in `~/Downloads`) | **assume**, and print the assumption in the dry-run with one key to change it |
| the capability is missing and installing is required | **plan the install** and mark it; consent at confirmation |
| the capability cannot exist on this host (no Photos.app on Linux) | **say so**, name what exists instead, offer the nearest intent |

The intent itself may carry the answer — "if that fails, do that instead, and report what was
done" is a fallback branch plus a report, and needs no question at all.

The fuller rule, from the planning research: **ask** when the target set is empty or two anchors
tie, when a destructive step has `undo: null`, for a root or global install, when two candidate
roots tie ("photos archive"), when a budget is exceeded, when a postcondition cannot be measured,
or when a flag has no schema to validate it; **assume** when the step is read-only or inside a
declared root with snapshot undo, on one exact name match, or on a re-run of an approved plan with
the same anchor — and print "assumed X" either way.

### 15.8 The agent surface: structured, so the model does not have to explore

This is the second reason the endpoint exists. An agent's LLM that is asked to "deduplicate my two
folders" today walks the filesystem, builds lists, checksums in its own reasoning, uploads file
names as tokens, and still can pick the wrong folders when the evidence is thin — and every step
of that loop is paid for in tokens. The engine should not make the model do the enumeration.

- **`intent.plan({text, constraints?, dry_run: true})`** returns the plan, the enumerated evidence
  (paths, sizes, counts — structured, capped), the capabilities found or missing, and the
  questions; no filesystem output text, only the facts the plan rests on.
- **`intent.run({plan_id, confirm})`** executes under the agent's grants: a grant for `pkg.install`
  decides whether the `ensure` step may run, a grant for writes decides the rest. Without grants
  the agent gets the plan back and the user confirms.
- **`intent.verify({plan_id})`** re-evaluates postconditions; **`intent.report({plan_id})`** returns
  the report object.
- **Evidence is bounded**: an enumeration is a summary (n, bytes, a sample), not the list, unless
  the agent asks for pages of it; the token cost is a handful of structured facts instead of a
  dozen tool outputs. When the agent does need the list, it is a page of `intent.<id>.items`.
- **The engine's deduper example**: the capability `dedupe.files` resolves to an installed or
  installable deduper (fdupes / jdupes / rmlint / fclones — chosen by what exists and what can
  hardlink), the enumeration is by size then partial hash then full hash (so the model never sees
  file contents), the action is hardlink-or-trash with an undo, and the report is "duplicated 3
  of the 3 folders; 12 files hardlinked; 0 deleted; verified". The LLM's job is to state the
  intent and read the report — which is what it is good at.
- **Why this is worth doing, in numbers** from the field: an agentic loop that interleaves thought
  and action re-sends its reasoning on every step (ReAct); a DAG planner that dispatches ready
  nodes in parallel reports up to 3.7× speedup and 6.7× cost saving at comparable or better
  accuracy (LLMCompiler); SWE-agent's interface work alone took results from 3.8% to 12.47% with
  exploration dominating the traces. The endpoint removes that exploration: the model states the
  intent, the engine enumerates and plans.

### 15.9 Registered: one transaction, every record

`txn.<id>` is the transaction — the intent, the plan, the jobs it spawned, the commits it made, the
files it touched, the audit entries it wrote, and the session step — and it is the object undo,
replay and retrospective work on (§22.10). States: `understood` → `planned` → `dry-run` →
`confirmed` → `running` → `verified` | `partially-applied` | `failed` | `cancelled` | `undone`.
The plan is a cell too (`intent.<id>.plan`), so an agent or a person can inspect a plan it did not
create, and an undo is `txn.<id>~undo`.

### 15.10 Limits (kept deliberately)

- **Grounded.** Every noun resolves to the host's own state; the intent endpoint does not answer
  questions, write software, or reach the network except through the package manager or a tool
  the user already has. It is open-ended in verbs, not in subject matter.
- **Bounded evidence.** Enumeration samples the graph; it never loads file contents to reason
  over. If a check needs the content, a tool checks it and reports a boolean.
- **No silent capability.** An install is a step, a consent, and a report line.
- **The prompt is still the default.** A sentence that is a dotted path, a switch table or a
  boolean is not sent to the planner — the parser recognises the grammar first, and `?` is the
  escape into intent.

---


## 16. The execution contract: frontend → daemon → result chain (new in v0.12, from C61)

> **In brief** — *Concept:* the execution contract: who does what, the envelope, the node kinds, composition, modes, arbitration, the job mapping, the result chain, error classes, what the prior art settled · *Basis:* C61; the execution-contract-prior-art annex (ASL, Temporal, Argo, WDL 1.4, systemd, etcd, k8s) · *Stance:* the client resolves, the daemon arbitrates; a nested contract is a node; a result chain mirrors the contract and may say `uncertain` · *Implementation:* write-set leases with a TTL; blocked jobs report holder and lease; streaming progress events at ≤10 Hz · *Edges:* the envelope is the wire format of §15's plan; `satisfiable` is our field, re-checked by the daemon

The TUI, the repl and agents do not run commands; they **compose a contract** and send it to the
daemon. Round 11 asks for that wire to be a specified thing: what the client sends, what the
daemon may do with it (parse, prioritise, resolve conflicts, execute), and what comes back. The
intent endpoint of §15 is one producer of contracts; the prompt, a staged plan, a scheduled job or
an agent are others — they all speak this one envelope.

### 16.1 Who does what

```
 frontend (TUI · repl · agent · MCP)                       daemon
 ───────────────────────────────────────────               ───────────────────────────────────
 analyse, deduce, synthesise, converge   ── contract ──▶   parse · validate · arbitrate · queue
 fill slots, dry-run preview (§14)                          prioritise · dedupe · resolve conflicts
                                                           execute nodes as jobs · register txn
 render result chain, evidence, diffs    ◀─ result ────   verify postconditions · verdict
```

The client is responsible for **what** is asked (resolution, slots, previews); the daemon is
responsible for **how and when** it runs — ordering, concurrency, conflicts with other clients,
persistence, undo. Everything in a contract is data; nothing in it is a shell string (a node that
must invoke a shell says so, §15.5).

### 16.2 The envelope

One JSON object, fixed fields, each optional unless marked:

| Field | Meaning |
|---|---|
| `id` | contract id (uuidv7); `idem_key` — the client's idempotency key, so a resend never doubles a write |
| `from` | sender: `user:<uid>`, `agent:<id>`, `session:<id>`, `cron:<job>`, `tui:<client>` |
| `on_behalf_of` | the human the work is for (agents act for a user) |
| `session` | session id for journal and replay (§22) |
| `mode` | `dry-run` · `check` · `apply` (default); plus verbosity `silent` · `report` (default) · `verbose` |
| `priority` | `interactive` (default) · `foreground` · `background` · `idle`; a lower class shares the queue fairly |
| `deadline` | absolute time or duration after which the contract is cancelled |
| `wait` | `return` (default) · `stream` · `detach` — how the client wants the result |
| `nodes` | the body: an ordered / keyed list of nodes (§16.3) |
| `postconditions` | checks that must hold after the whole contract for it to be `verified` |
| `rollback` | `auto` on failure · `manual` · `never` — and the undo strategy (`reverse`, `snapshot`, `none`) |
| `satisfiable` | the client's claim, from §14, that every slot was resolved; the daemon re-checks |
| `report` | what the result must include: `summary` (default), `evidence`, `diffs`, `full` |
| `secrets` | handles only (`@secret:name` resolvers), never values (§10, §19) |
| `annotations` | free labels: cause, capability, plan id, intent id (§15) |

### 16.3 Nodes: what a contract can carry

A node is one addressable thing to do; its `op` names the kind, the rest are its parameters.

| Node kind | What it does | Example |
|---|---|---|
| `cell` | read a cell path | `fs."~/Downloads".files`, `dev.lang.rust.version` |
| `tool` | run a grounded binary with argv (from its card, §11.4) | `{"op":"tool","bin":"rg","argv":["pattern","~/src"]}` |
| `expr` | evaluate our language (§8): arithmetic, regex, string, date, comparison | `count(nodes.n1.out) - count(nodes.n2.out)` |
| `contract` | a **nested contract** — an existing chain run as a node (inception) | `{"op":"contract","ref":"plan:01jg…"}` |
| `condition` | branch on a cell or expression | `{"if":"dev.db.engines.sqlite","then":[…],"else":[…]}` |
| `iterate` | map over a set; sequential or parallel with a concurrency cap | `{"over":"$items","as":"f","parallel":4,"do":[…]}` |
| `parallel` | run branches concurrently, join when all finish or at first failure | `{"branches":[…],"join":"all"}` |
| `sequence` | ordered nodes; a failure follows the node's `on_fail` | |
| `wait` | time or event (a watcher cell) | `{"until":"fs.\"~/Downloads\".count > 0","max":"10m"}` |
| `assert` | evaluate a postcondition; fail if false | `{"check":"count(dst) == 42"}` |
| `report` | emit a result node (a summary, a table, a diff) | `{"format":"table"}` |
| `ask` | ask the user a question (§14.5) — only in interactive mode | `{"slots":["<install dir>"]}` |

Every node shares attributes: `id`, `when` (a condition), `timeout`, `retries` (+ `backoff`),
`on_fail` (`next` · `stop` · `rollback` · `ask`), `depends_on`, `evidence` (what to record),
`postcondition`, `undo`, `silent`/`verbose` override, `label`.

### 16.4 Composition rules

- **Chain** — `depends_on` makes a DAG; a node with no dependency runs when ready. Sequential is
  written by depending on the previous node; the daemon is free to run independent nodes in
  parallel.
- **Nesting** — a `contract` node carries its own nodes; the parent sees one result with a child
  chain attached. A nested contract is validated and arbitrated like any other.
- **Conditionals** — `if` is an expression over cells or earlier results; `then`/`else` hold node
  lists. A false `when` makes the node `skipped`, which is a result, not an error.
- **Iteration** — `iterate` over a set (cells list, glob, result list) with `as`, `parallel` (0 =
  sequential), `join` (`all` | `first_failure`), and a `limit` guard (a high count asks before
  fanning out).
- **Parallel** — explicit `branches`, with a `join` policy; the daemon bounds fan-out by the
  scheduler's slots.
- **Timed** — `wait` on a duration or a watcher cell; `deadline` on the envelope; `timeout` per
  node; `schedule` for "run this later" (emits a `cron`-like job).

### 16.5 Modes, verbosity, and what a result must carry

`dry-run` executes only the nodes marked `pure` (reads, enumerations), evaluates conditions and
postconditions symbolically, and returns the planned effect (counts, diffs, installs) — this is
the preview §14.6 shows. `check` runs reads and predicate checks and reports pass/fail without
writes. `apply` executes. Verbosity (`silent` / `report` / `verbose`) controls how much of the
result chain the client receives, not what the daemon records: the daemon always records the full
chain in the transaction (`txn.<id>`, §15.9).

### 16.6 Arbitration: priority, conflicts, queueing

The daemon is the only place that sees every client's work at once, so it — not the client —
decides the order:

1. **Priority classes** — `interactive` first (the user is waiting), then `foreground`, then
   `background`, then `idle`; within a class, FIFO by arrival, with fairness across sessions
   (no session may hold all slots).
2. **Conflict detection** — before a node runs, its write set (paths, cells, packages, containers)
   is compared with the write sets of nodes currently running and queued. Two writers on the same
   path do not run concurrently: the later contract gets `queued (blocked by <id>)`; a
   higher-priority contract may preempt a queued lower one, never a running one (a running node is
   drained, not killed, the §18.5 update handshake as precedent). A **lease** per write set
   (token + TTL, renewed while the node runs, released on end or expiry) is the mechanism — the
   lock pattern of etcd leases and the optimistic `resourceVersion` check of Kubernetes (a stale
   version is a 409, re-read and re-validate), and systemd's own job-conflict rule (when two units
   conflict and neither is required, the conflicting job wins the transaction). A blocked contract
   reports its **presentation fields**: `blocking_key`, `holder` (contract id + label),
   `lease_remaining`, `queue_position` — the daemon segment (§21.7.2) shows them as
   `queued 1 · blocked by #ab12 · ~6s`.
3. **Deduplication** — the same `idem_key` from the same sender within a window returns the
   existing contract, not a new one.
4. **Optimistic re-validation** — a queued dry-run is stale if the graph epoch moved (§15.5): it
   is reported `stale` and not applied.
5. **Cancellation** — `cancel` cancels queued nodes immediately and sends the running node's
   cancellation token; anything with an `undo` is rolled back if the contract was mid-write.

### 16.7 From contract to jobs

Each runnable node becomes a job row (§22.9) with `contract`, `node`, `started`, `ended`, `exit`,
`cpu`, `output`; children of a node's process become its tree for the `procs` segment. A contract is
`accepted` when validated and queued, `running` while any node runs, and ends `verified` (all
postconditions pass) · `succeeded` (no postconditions) · `partially-applied` · `failed` ·
`cancelled` · `rolled-back` · `deferred` (blocked, retry later).

### 16.8 The result chain

The result is a tree with the same shape as the contract, never flatter:

```json
{ "contract": "01jg…", "state": "verified", "started": "…", "ended": "…",
  "nodes": { "n1": {"state": "ok", "out": {"count": 14},
                    "evidence": {"sample": ["…"], "by": "fs.walk"},
                    "duration_ms": 41, "attempts": 1},
             "n2": {"state": "failed", "error": "ENOTDIR", "on_fail": "asked"},
             "n3": {"state": "skipped", "because": "n2"} },
  "postconditions": [{"check": "dst.count == before + 14", "ok": true}],
  "undo": {"available": true, "handle": "txn:01jg…:undo"},
  "summary": "moved 14 photos (3.2 GB) to ~/Pictures/archive; 0 left in Downloads",
  "child_chains": {"n4": {"contract": "…"}} }
```

Fields per node: `state` (`ok` · `failed` · `skipped` · `cancelled` · `deferred` · **`uncertain`** —
the node ran but its postcondition could not be evaluated, which is a result distinct from
`failed` and never retried blindly), `out` (typed
values, referenced by later nodes as `nodes.n1.out`), `evidence` (bounded: counts, bytes, a
sample), `attempts`, `duration_ms`, `started`/`ended`, `error` (message + kind), `postcondition`
results, `undo` handle, `exit`, and `stdout/stderr` only when `verbose` or asked. Results are
streamed when `wait: stream` (progress events keyed by node id — the daemon status segment,
§21.7.2, is the same event stream).

### 16.9 Errors are classified, not stringified

`invalid` (schema) · `unresolved` (a slot the client left open) · `missing` (binary/capability, with
the `ensure` option) · `denied` (grant or scope) · `blocked` (conflict) · `stale` (graph moved) ·
`failed` (the tool returned non-zero; exit and first lines of stderr) · `timeout` · `cancelled`.
The class decides the retry and the message the client shows.

### 16.10 What the prior art settled

The research (2026-12-21) checked eight workflow schemas and their result formats; four findings
went into the design:

- **Postconditions have a precedent, but a weak one**: WDL 1.4.0 (announced 2026-12-09) added
  `validation` blocks on inputs and outputs, and an output-validation failure retries unless
  `retry_on_validation_failure: false`. Nothing surveyed makes *satisfiability* a first-class,
  machine-checkable field — ours (`satisfiable`, §16.2) is new, and the daemon re-checks it.
- **Idempotency keys are a draft, not an RFC**: the IETF `Idempotency-Key` document (Nov 2026)
  carries a fingerprint and an expiry. Our `idem_key` is scoped to sender + window and also
  fingerprinted (the same key with a different body is an error, not a second contract).
- **History sizes are bounded in the big systems** (Step Functions Standard: 25,000 events,
  90 days; Temporal: 51,200 events / 50 MB) — so the result chain is summarized, with `evidence`
  capped (§15.6) and the full record in the transaction, not in the reply.
- **Retry action that doesn't burn a retry**: Airflow 3.4.1 (2026) added `RESCHEDULE`;
  `deferred` in our state set is the same idea.
- **Report shapes worth copying**: Terraform's plan JSON `applyable` / `complete` / `errored`
  and detailed exit codes; GitHub check-run annotations capped at 50 per request (so evidence is
  paginated); Kubernetes `status.conditions` as the canonical pass/fail list; Ansible's recap
  (one line per host, counts by outcome) as the shape of our summary line.

### 16.11 Where this sits

- The **intent** endpoint (§15) compiles a sentence into a contract (§15.5) — the contract is the
  wire format of §15's plan.
- **Top-down grounding** (§14) is how a client fills a contract's slots before it is sent.
- **Toolsets and grounding** (§11–§13) supply what a `tool` node's argv may contain and what
  candidates a slot may show.
- The **transaction** (§15.9) is the record the daemon writes for every accepted contract.

### 16.12 The intermediate response (v1.1, from C65–C66)

A client may send what it has and receive back what the daemon *could* resolve — not a refusal
and not a guess. D1's confirmation carried the use case: the TUI may be opened to dispatch a
sentence, a job or a contract and then closed; the daemon converges on its own; the agent is not
blocked if it moves to something else in between (C65). Two pieces make that work.

**Dispatch without attachment.** `wait: detach` returns at once with `contract_id` and the state
`queued`; the job belongs to the daemon, not the connection. A client that comes back asks
`contract.watch(contract_id, since=<cursor>)` and receives the nodes it missed; the TUI's exit
terminates nothing but its own subscriptions. A client that *is* attached and dies is the same
case (§18.5's client retry: reconnect, resume, no re-send).

**The intermediate response** — returned by `intent.plan`, by a contract in `mode: dry-run`, or
on request (`contract.resolve`) — has four lists and one rule:

| Field | Content |
|---|---|
| `resolved[]` | what converged, with the value, provenance and the constraint that let it through (`~/.Pictures/archive` from `fs.alias`, `renamed-from`? no — `source: alias`) |
| `alternatives[]` | for each resolved slot that had runners-up, the candidates considered with rank and the reason they lost; never empty when the winner was not unique |
| `open_slots[]` | what did not resolve: the slot id, the question it answers, the candidates with their evidence, and what the daemon would pick if the caller says "your choice" |
| `partial` | the contract as far as it is built: nodes whose all slots are filled, ready to run; nodes held back behind an open slot |
| `next[]` | the moves open to the caller: `accept(choice)`, `edit(slot, value)`, `ask(more)`, `run(partial)` |

The **rule**: the response is stable — the same contract resolved against the same graph epoch
gives byte-identical lists, so an agent may diff two responses to see what changed. The response
is for **observation and selection** by an LLM, an agent or the person alike (§14.5's UI is the
TUI's presentation of exactly these lists: resolved → ghost text, alternatives → popup,
open slots → the second-tier question). An agent that wants to select programmatically sends the
chosen values back as a new contract with those slots pinned; a person picks them in the popup.
Nothing in the intermediate response is executed, and no open slot is filled by the daemon on its
own (D115).

---


## 17. Interfaces

> **In brief** — *Concept:* the interface: one schema with two front ends, the MCP tool surface, the result envelope and error taxonomy, pagination, resources and subscriptions, the CLI, and the TUI/REPL bindings · *Basis:* T5; the MCP specification; C11 · *Stance:* parity: every action a person can take is a tool an agent can call, with the same envelope · *Implementation:* JSON-RPC over stdio and the unix socket; stream handles for large sets · *Edges:* the error taxonomy is shared with the contract's error classes (§16.9)

### 17.1 One schema, two front ends

`codex-proto` defines the request/response types once. The MCP bridge serialises them to MCP tool
results; the CLI to JSON on stdout; the TUI to widgets. Any field added there appears everywhere.
This is what keeps R17 and R19 from drifting apart over time.

**Versioning (v1.1, from C80).** The daemon and its clients live on the same machine and ship
together: there is no backward compatibility to keep and none is promised (D118). The protocol
carries `protocol: 1`; a client that finds a different major at the handshake refuses to attach
and prints the one-line fix (restart the client after the daemon updated). The MCP surface is
renegotiated per connection (its revision is negotiated by the handshake itself). A remote daemon
is out of scope for the first release; when it arrives it brings its own version rule (fail the
handshake, do not half-speak). Two interfaces (agent, user) could have been two binaries; they
are two front ends of one client build because they share the schema.


### 17.2 MCP tool surface

Targets MCP **2026-07-28** (V40): no handshake, no session, client capabilities in `_meta`. Tool
names are unprefixed; the transcript's `sys_resolve`/`sys_search`/`sys_mutate`/`sys_exec` map 1:1 to
`resolve`/`recall`/`mutate`/`exec` (D12 merges the two discovery names into one).

| Tool | Arguments | Annotations | Behaviour |
|---|---|---|---|
| `resolve` | `path`, `facets?=["@value"]`, `depth?=0` | readOnly, idempotent | one cell; `depth>0` expands children to that depth with their requested facets |
| `children` | `path`, `kinds?`, `cursor?`, `limit?=200` | readOnly, idempotent | paginated listing; reports `truncated` and `total?` |
| `recall` | `intent`, `scope?`, `limit?=8`, `mode?="auto"` | readOnly, idempotent | cards (§25.1); never a bare string |
| `mutate` | `path`, `op` ∈ {set, append, remove, rollback}, `value?`, `expect_hash?`, `dry_run?=false`, `confirm_token?` | destructiveHint true, idempotentHint false | dry run returns the diff and a token; otherwise commits per §24 |
| `exec` | `binary`, `argv?=[]`, `stdin_path?`, `timeout_ms?=10000` | destructiveHint true, openWorldHint true | argv only, allowlisted binary, captured stdout as value |
| `status` | — | readOnly | epoch, uptime, index lag, semantic coverage, model state, queue depth |
| `jobs` | `op` ∈ {list, run}, `name?` | readOnly for list | job nodes and their schedule (P2) |

Every tool returns structured content (`outputSchema` + `structuredContent`) with a text mirror
for older clients, per the 2026-07-28 tool guidance. Nothing returns only prose.

**`mutate` confirmation.** Grants decide whether a write is allowed at all (§19.2). When a write
is allowed but flagged `needs_confirm` (a cross-grant path, a `--detach` write, or a first write
from an agent to a path outside its configured roots), the tool returns `input_required` with an
elicitation form (never a secret field) and a `confirm_token` bound to
`(agent_id, path, base_hash, patch_hash, expiry≤10min)`, one-shot, consumed on use (V43, V57). The
client retries the same call with the token and a **different JSON-RPC id**, which is the
stateless-retry pattern the 2026-07-28 revision prescribes. A client that cannot be asked cannot
perform a confirm-required write: the "cannot be asked" path returns `E_NEEDS_CONFIRM` and changes
nothing.

**The read-only mode.** `--read-only` (or a grant with `write = false`) removes `mutate` and `exec`
from `tools/list` entirely rather than answering them with errors — the pattern the reference
filesystem server uses with `readOnlyHint` (V45, V57).

### 17.3 Result envelope and error taxonomy

Success: `{ok: true, data: …, epoch, warnings: []}`. Failure: `{ok: false, error: {code, message,
path?, span?, hint?, candidates?}}` — a typed payload, also rendered as text. Tool-level errors are
returned *inside* the result with `isError: true` so the model can correct itself; protocol errors
(bad JSON-RPC) stay protocol errors.

| Code | When | Carries |
|---|---|---|
| `E_NOT_FOUND` | no such cell | nearest siblings (edit distance ≤ 2) |
| `E_AMBIGUOUS` | several cells match a name | up to 5 candidates |
| `E_PARSE` | file does not parse (pre-existing) | adapter, byte span, line:col |
| `E_UNSUPPORTED_FORMAT` | no adapter / not writable | format id |
| `E_NOT_WRITABLE` | kind or ownership forbids it | `@writable` value |
| `E_MANAGED` | owned by home-manager/brew/cfprefsd/… | owner + the route that does own it |
| `E_FORBIDDEN` | SIP, root-owned, device | reason |
| `E_NEEDS_ELEVATION` | under a root we do not own | the exact `sudo` command |
| `E_GRANT_DENIED` | outside the agent's grant | the grant id and the missing capability |
| `E_NEEDS_CONFIRM` | confirm-required write, client cannot ask | the token request |
| `E_CONFLICT` | base hash mismatch | both hashes, diff if available |
| `E_VALIDATION` | value/type/untouched-region failure | failing check W1–W7 |
| `E_SECRET_MASKED` | read of a secret without `--reveal` | the mask |
| `E_UNSAFE_PATH` | escapes root, symlink, hardlink, non-regular | resolved target and rule |
| `E_TOO_LARGE` / `E_BUSY` / `E_TIMEOUT` / `E_VERIFY` | caps and transient failures | the limit |
| `E_INDEX_VERSION` | query model ≠ index model | both ids |
| `E_STALE_CURSOR` | epoch moved past the cursor | the client restarts the listing |

### 17.4 Pagination

`children` returns `{items, next_cursor?, truncated}`. A cursor is an opaque base64 of
`(path, last_key, epoch)`; if the epoch has moved, the cursor is refused with `E_STALE_CURSOR` and
the client re-lists. Rationale: a paginated listing over live state that silently resumes on a
shifted ordering is a data-loss bug waiting to happen.

### 17.5 Resources and subscriptions

- `codex://node/<percent-encoded cell path>` → the node as JSON; `codex://node/<path>@<facet>` for
  a facet. Reading a resource is equivalent to `resolve` with text output.
- Change notification over the 2026-07-28 `subscriptions/listen` stream with `resourceSubscriptions`
  (V42); the TUI's inspector and an agent that wants to watch a file both use it.
- Every read result carries `ttlMs` and `cacheScope`: `env.*` 0 (never cache), config 1000,
  file listings 5000, search results 5000, package metadata 3 600 000. `cacheScope` is `private`
  for anything under `$HOME` and `public` for package metadata. This forces the freshness contract
  the live graph needs anyway (V42).

### 17.6 CLI

`codex get <path> [--facet f]… [--json]` · `codex tree <path> --depth n` ·
`codex recall "<intent>" [--limit n] [--json]` · `codex set <path> (=|+=|-=) <value> [--dry-run]` ·
`codex rollback <path> [-n k]` · `codex plan …` (alias for `--dry-run`) · `codex exec <bin> -- <argv…>` ·
`codex pkg search|describe|installed` · `codex jobs list|run|logs` · `codex index rebuild|status` ·
`codex audit [--since]` · `codex daemon [--detach]` · `codex mcp` (stdio bridge) · `codex tui`.

Exit codes: `0` ok, `1` generic error, `2` usage, `3` not found, `4` refused (`E_NOT_WRITABLE`,
`E_MANAGED`, `E_FORBIDDEN`, `E_GRANT_DENIED`), `5` conflict, `6` validation, `7` needs elevation,
`8` daemon unreachable. A script can branch on refusal versus failure without parsing text.

### 17.7 TUI and REPL

> **Superseded in v0.3 by §21.** What follows is the v0.2 baseline (three panes, one status bar).
> §21 keeps these commitments — one parser, no reedline, a ratatui-owned `TextArea`, span-rendered
> errors — and replaces the layout, key model, hosting, bars, find modal and progress model with
> the workspace chapter.

- Three panes: **viewport** (tree, or recall results as cards), **inspector** (the facets of the
  path in the prompt, live), **jobs/IO** (running jobs, pending commits, last N errors).
- Status bar: host, active shell, current cell path, running command, queue depth, index lag,
  system load (R24's list, plus the two the design needs).
- Prompt: the same grammar as the CLI; ghost completion from `codex-index::paths.dict` and facet
  names; `Ctrl+Space` opens the recall palette (candidates left, the card's fields right).
- No reedline: a ratatui-owned `TextArea` wired to the same `codex-proto` parser and completer,
  because reedline and ratatui cannot share the terminal (V26). `rat-widget` or `tui-textarea-2`
  (maintained; the original `tui-textarea` is not, V26).
- Errors render with the source span underlined and the "did you mean" list from
  `E_NOT_FOUND`/`E_AMBIGUOUS` (the suggestion generator is ours — ariadne renders, it does not
  suggest, V10).


## 18. Service attachment, installation and updates (new in v0.9, from C53)

> **In brief** — *Concept:* service attachment: what we attach to on each OS, the verb set mapped per manager, install scopes and default locations, stability, updates without interruption, status, and the no-manager fallback · *Basis:* C53; the daemon-service-managers annex (launchd bootstrap/bootout, systemd notify-reloads, OpenRC, ETXTBSY, drain bounds) · *Stance:* the user scope is the default and only the unit is written outside user dirs; the package manager owns what it installed; updates drain and defer rather than kill · *Implementation:* one binary (`codex daemon run`); templates printed by `codex service unit --print`; client state lives in client and journal · *Edges:* the update protocol's drain budget is 60 s; two generations are kept

One daemon per machine (§2 NG6), and it should live where the operating system expects a
daemon to live. Round 8 asks for the whole cycle — attach, detach, re-attach, install, update —
to be native and uneventful: the same binary that speaks to a user's terminal must be a unit
launchd, systemd or OpenRC can start, supervise and stop; installing it should be a system-level
act the user authorises; updating it should refresh the process without killing sessions.

### 18.1 What we attach to

| Platform | Service manager | Supervisor | Scope we use by default |
|---|---|---|---|
| macOS (25+) | **launchd** | `launchctl` | Per-user **LaunchAgent** in `~/Library/LaunchAgents`; a LaunchDaemon in `/Library/LaunchDaemons` only when installed system-wide |
| Linux with systemd (Debian, Fedora, Arch, openSUSE, NixOS, …) | **systemd** | `systemctl` | **user unit** in `~/.config/systemd/user` with linger; system unit only for a system install |
| Alpine, Gentoo | **OpenRC** | `rc-service` / `rc-update` | system service in `/etc/init.d` (OpenRC has no user manager) — or the user-space fallback below |
| Anything else (containers, CI, no init) | **none** | `codex daemon run` | foreground process, or `--supervised` under whatever runs the container |

The daemon and the CLI are one binary: `codex daemon run` is what the unit executes, `codex
service …` installs and controls the unit, `codex ui` / `codex` is the client. There is no separate
"service binary" to keep in step with the client.

### 18.2 The operations — one verb set, mapped per manager

`codex service install [--system]` · `load` · `start` · `status` · `stop` · `unload` ·
`uninstall` · `restart` · `upgrade` — each maps to the manager's own verb, and `--print` shows the
exact commands before anything runs (the same plan/dry-run discipline as §15.5).

| Operation | launchd (user) | systemd (`--user`) | OpenRC |
|---|---|---|---|
| install | write `~/Library/LaunchAgents/dev.codex.engine.agent.plist`, `launchctl bootstrap gui/$UID <plist>` | write `~/.config/systemd/user/codex.service`, `systemctl --user daemon-reload`, `enable --now` | write `/etc/init.d/codex` + `/etc/conf.d/codex`, `rc-update add codex default` |
| start | `launchctl kickstart gui/$UID/dev.codex.engine.agent` | `systemctl --user start codex` | `rc-service codex start` |
| status | `launchctl print gui/$UID/dev.codex.engine.agent` | `systemctl --user status codex` (`show -p` for fields) | `rc-service codex status` |
| stop | `launchctl kill SIGTERM gui/$UID/dev.codex.engine.agent` (parks, because `KeepAlive.SuccessfulExit=false`) | `systemctl --user stop codex` | `rc-service codex stop` |
| unload | `launchctl bootout gui/$UID/dev.codex.engine.agent` | `systemctl --user disable` | `rc-update del codex` |
| uninstall | `bootout` + remove plist | `disable --now` + remove unit | stop + remove script |
| restart | `kickstart -k` | `systemctl --user restart codex` | `rc-service codex restart` |
| upgrade | §18.5 handoff, then `kickstart` | §18.5 handoff | §18.5 handoff |

`load`/`unload` for launchd uses `bootstrap`/`bootout` — the legacy `launchctl load`/`unload` are
not used. `stop` is a signal, not an unload: `bootout` removes the job, `kill SIGTERM` ends the
process and the `KeepAlive.SuccessfulExit=false` rule keeps it parked. **Changing a plist needs
`bootout` then `bootstrap`** — `kickstart -k` restarts the running job but does not re-read a
changed plist; `bootstrap` on an already-loaded job fails. Unit templates are shipped by the binary
(`codex service unit --print`) so a unit is never hand-written; the same templates are what the
packages install.

### 18.3 Installation: default locations, and nothing outside them

Two scopes, both user-initiated:

- **User install (default).** The binary goes where the installation method puts it — the Homebrew
  prefix, a Nix profile, `~/.local/bin`, or the distribution's `/usr/bin` for a package. The unit
  is installed by `codex service install` and is the only system-visible file we write: one plist /
  one unit / one init script. State, journal, index, sockets stay in the user's own directories
  (`~/.local/state/codex`, `$XDG_RUNTIME_DIR/codex/daemon.sock`; on macOS
  `~/Library/Application Support/codex/`). A socket path stays under the `sun_path` limit (104 B on
  macOS, 108 B on Linux) — `$TMPDIR` on macOS is long, so the runtime socket lives under the
  user's Library/Runtime path, never in a build directory. Nothing is written to `/etc`, `/usr` or `/Library`
  unless the user asks for `--system`.
- **System install.** A LaunchDaemon / system unit / OpenRC service, a dedicated `_codex` service
  user, a root-owned state directory. Used when the machine daemon serves several users; still
  installed by the user, never silently.
- **Distribution methods** are respected, not replaced (§2 NG1's boundary, §11): if the package
  manager owns the binary, the package owns the update; we contribute the unit through the
  package's own mechanism (`brew services` / formula `service` block, `home-manager` / `nix-darwin`
  options, `dh_installsystemd`, a `PKGBUILD` install script) and `codex service install` only
  installs a unit that points at the installed binary. We do not vendor a second copy of a
  package-managed binary, and we do not edit the package manager's files.

### 18.4 Stability: the daemon is long-lived

The unit is configured to be *supervised, restarted on failure, and left alone otherwise*:
`KeepAlive` with `SuccessfulExit=false` and `ThrottleInterval` ≥ 10 on launchd (the throttle
defaults to 10 s, so a crash loop is slow by design — `KeepAlive` also implies `RunAtLoad`, and an
explicit stop stays parked), `Restart=on-failure` with `RestartSec` and `WatchdogSec` +
`sd_notify(WATCHDOG=1)` on systemd (a missed watchdog raises SIGABRT), `supervise-daemon` on
OpenRC. `RuntimeDirectory` is removed at stop while `StateDirectory` is kept — sockets and
runtime files live in the former, the store in the latter. A LaunchAgent does not run before the
user logs in and cannot see the user's keychain from a system context; that is why user scope is
the default and system scope is the multi-user case. Configuration, toolchain and index changes
never require a restart: config and toolchain are data the daemon reads on change (watch + §10
planes), so `reload` is rarely needed and the client asking "please re-read" is a message, not a
signal. Where a reload *is* wanted, systemd's `Type=notify-reload` sends SIGHUP and the daemon
answers `RELOADING=1` then `READY=1`; `FileDescriptorStoreMax` + `FDSTORE=1` lets descriptors
survive a restart when the manager owns the socket.

### 18.5 Updates without interruption

An update is a small protocol with a bounded wait, not a kill:

1. **Prepare** — the new binary is already on disk (the package manager placed it, or `codex
   self-update` fetched it into a new generation directory `…/generations/<version>/` with
   `current` a symlink). Verify its signature/digest; start it once as `codex daemon check` to
   confirm it can open the store and migrate the schema.
2. **Drain** — new write jobs get `RETRY` + `Retry-After: 1`; stop accepting, keep serving reads,
   wait for the job ledger to empty for up to the drain budget (default **60 s**, configurable;
   each job's remaining time is known from the job table); at the budget, checkpoint the running
   job. If it cannot converge the update is **deferred** until the queue is idle rather than
   interrupting anything. A foreground job the user is watching is never cut.
3. **Hand off** — `sd_notify(STOPPING=1)` where systemd is listening, flush the journal, stop
   accepting. **If the supervisor owns the socket** (systemd `.socket`, launchd `Sockets`) there is
   nothing to pass: the daemon exits 0, the manager respawns into `current`, and the new process
   re-retrieves the descriptor (`LISTEN_FDS` / `launch_activate_socket`). **If the daemon owns the
   socket** it sends the listening descriptor and the state (`{generation, cursors}`) over a
   control channel with `SCM_RIGHTS`, waits for the new process's `ack`, then exits 0 — this is
   also the macOS path, where `SO_REUSEPORT` semantics are not relied on. Under systemd
   `Type=notify-reload` the manager sends SIGHUP and waits for `READY=1`; under launchd the
   default is exit-and-respawn (or `kickstart -k`).
   The new daemon adopts live jobs by pid + `txn` id (their output goes to journal files, not to
   a pipe that would break with the parent). The binary is always replaced by
   **write-through-rename**: Linux fails an in-place write over a running executable with
   `ETXTBSY`, and although macOS happens to allow it (probed: the old process survives an
   in-place overwrite), the convention is uniform and the old inode stays valid for the running
   process either way.
4. **Verify** — the new process reports `READY=1` (systemd) or connects back, the peer is checked
   (`SO_PEERCRED` / `getpeereid`), the journal replays, `/health` answers with the expected version
   and a schema epoch not lower than the old one. Bounds: 10 s to ready, 5 s to health; a failure
   rolls back to the previous generation and re-execs it.
5. **Commit** — `current` was flipped at handoff; two generations are kept for rollback (a
   rollback flips `current` back and replays the same journal); the third is removed by `codex
   self-update --gc`. Clients ride the restart out on their retry loop (≤ 30 s) with the
   `session.resume(id, since)` cursor.

**Client state is never in the daemon's memory.** The TUI's prompt buffer, scroll positions, open
panes, staged plans and the session's `since` cursor live in the client and in the journal (§22);
on reconnect the client sends `session.resume(id, since=last_seq)` and the daemon replays the gap.
A staged confirmation is re-validated against the plan anchor (§15.5) before it is accepted, so an
update cannot turn a stale plan into an action. Clients show one line — "daemon updated to 0.8.2 ·
session resumed" — and nothing else changes.

The update channel is the installation method: package-managed installs update through the package
manager (we surface "update available: 0.8.2 — `brew upgrade codex-engine`" and never shadow it);
self-installed binaries use `codex self-update` in the generation layout above. Every fetched
artifact is recorded (§11.6), including old generations, units and caches, so `codex uninstall`
lists exactly what it will remove and `--purge` removes state too.

### 18.6 Status and inspection

`codex service status` reports the unit state, pid, uptime, version, socket path, worker count,
queue depth and last restart; `--json` is the same object an agent reads. The user-facing view is
the **daemon segment** in the top bar (§21.7.2) — what the daemon is doing *for this client* right
now.

### 18.7 When there is no service manager

Containers, CI and stripped systems have no init to attach to: `codex daemon run --foreground`
is the same daemon without supervision; `codex daemon run --supervised` (default when spawned by
the CLI inside a container) starts it once and keeps the socket; the client finds the socket by
path or `CODEX_DAEMON_SOCKET`. Nothing in the protocol depends on the supervisor.

---


## 19. Security and privacy

> **In brief** — *Concept:* who may do what: the trust boundary, agent identity and grants, path containment, execution, secrets, audit and reversibility, elevation, out-of-scope, multi-user sessions, hosted programs · *Basis:* C4; the source's security constraints; the environment variable visibility probes · *Stance:* least privilege per agent; path containment by root; secrets are handles; every change audited and reversible · *Implementation:* grants as records (roots, operations, exec, network); 10-second audited reveal for a secret in the UI · *Edges:* not yet reviewed; the trust model of hosted TUIs is the newest subsection

### 19.1 Trust boundary

The daemon is a same-user process. That is a *convenience* boundary, not a security one: any process
running as the user can read the files directly. The boundary that matters is between the **agent**
(an untrusted client by default, because its instructions come from a model and from content it
reads) and the **user's files**. Everything below is about that boundary.

| Asset | Threat | Control |
|---|---|---|
| Config files | an over-eager agent edits the wrong key, or clobbers the file | grants, dry-run, anchored patches, CAS, snapshots, undo, audit (V56 is the failure record: a 1.9 KB settings file replaced by `{"env":{}}`, 15 bytes, valid JSON, silent) |
| Secrets in configs | leaked into the index, a preview, a log, or an embedding | `@secret` classification before indexing (§19.5) |
| The machine's execution surface | `exec` used as a shell | argv-only, allowlist, no interpolation, timeout, cap (§19.4) |
| Path containment | `..`, absolute paths, symlinks out of a root | canonicalise then prefix-check, directory-anchored open (V45), `E_UNSAFE_PATH` |
| The user's attention | confirmation fatigue | confirm only where a grant requires it; everything else is audited and reversible |
| Untrusted file content | prompt injection via file text | content is data: returned masked or as strings, never executed, never interpreted as an instruction (§19.3) |

### 19.2 Agent identity and grants

```toml
# ~/.config/codex/agents/hermes.toml
id = "hermes"
token_file = "~/.config/codex/agents/hermes.token"    # 0600, one random 32-byte token
roots = ["~/.config/fish", "~/.config/zsh", "~/Library/Application Support/Codex"]
write = true
exec = { allow = ["git", "jq"], max_output = "1MB", timeout_ms = 10000 }
network = false
confirm = "outside_roots"      # never | outside_roots | always
```

- Identity is *(uid, token)*: the uid the kernel reports for the socket peer, plus the token
  presented by the bridge — never `clientInfo.name`, which any client can claim. One bridge process
  per agent config, launched with that config. In `machine` mode the token file lives in the user's
  own `~/.config/codex/agents/`, so a token can only ever name an agent *of that user* (§19.9).
- Defaults for an unknown agent: `write = false, exec = false, network = false`, roots = none
  (nothing readable outside `fn.*`). A first-time client gets a refusal naming the file to create.
- `write = true` grants writes **inside** the roots only; a write outside is `E_GRANT_DENIED`, and
  `confirm = "outside_roots"` is what turns a refusal into a confirmation request for a specific
  path instead.
- The user's own TUI/CLI is not grant-limited (it is the user), but still goes through validation
  and snapshotting — the safety is in the write path, not in the caller.

**The handshake is cheap and durable (v1.1, from C77).** One token in a per-agent file, obtained
once, is what keeps arbitrary processes out of the daemon; it is *preserved* across a daemon
restart, an upgrade, a dropped connection and a client restart — the token, the agent name and
the session survive, so a killed client comes back and asks for its jobs (`contract.watch`,
§16.12) without a fresh handshake. Re-authentication is not requested on reconnect; it is
requested when the token is unknown, expired or revoked (D15's grant model, unchanged). The grants
that go with the token persist the same way.

### 19.3 Path containment

```
1 reject if the path is not under one of the granted roots, lexically.
2 canonicalise: resolve every symlink component (realpath).
3 reject if the canonical path is not under canonical(root).  (V45: escapes via symlink are refused)
4 open the parent directory, then the final component with O_NOFOLLOW | O_CLOEXEC (no TOCTOU).
5 fstat: reject non-regular files, nlink > 1 without --break-link, size over cap.
6 classify the target against the managed rules (§24.8) before touching it.
```

The ordering matters: canonicalising after opening is a TOCTOU hole, lexically checking before
canonicalising lets `~/link → /nix/store` through. Both mistakes are common; both are in the tests.

### 19.4 Execution

- `exec` and `bin.*` take argv, never a shell string. There is no `sh -c`, no `eval`, no globbing by
  us.
- The child gets an environment built from a fixed list (`PATH` from the daemon's own, `HOME`,
  `LANG`, `TERM` when a TTY is requested) — not the caller's, not the graph's.
- Binary allowlist per grant; `max_output` (default 256 KB) truncates with a marker; timeout kills
  the process group.
- Output that is returned to the model is labelled as untrusted text in the card (`@desc_origin =
  "tool_output"`), because a tool's stdout is a classic injection vector.

### 19.5 Secrets

- Classification at parse time, per key name (`*_KEY`, `*_TOKEN`, `*_SECRET`, `PASSWORD`,
  `PRIVATE_KEY`, `AUTH`) and per value shape (PEM blocks, `sk-…`, `ghp_…`, `AKIA…`, long
  base64/hex runs). The node gets `@secret = true`.
- Effects: `@value` previews are masked (`sk-…` → `••••••`), the value is excluded from tantivy
  text and from vectors — *before* embedding, not after, because a secret's embedding is a
  fingerprint that survives redaction — audit lines record a hash, never the value, and `resolve`
  returns the mask unless the caller is the user's own CLI with `--reveal`.
- No secret is ever requested through elicitation form mode; that is forbidden by the current MCP
  revision (V43) and the rule is the same.
- `recall` must not be a oracle for secret values: a query that matches a masked node returns the
  card with a mask and `@secret`.

### 19.6 Audit and reversibility

Append-only JSONL at `state/audit.jsonl`, one line per attempt (allowed or refused):
`{ts, agent, op, path, base_hash, new_hash, result, code, duration_ms, warnings}`. Rotated at 16 MB,
five kept. `codex audit --since 1h --path config` reads it. Combined with snapshots (§24.6), every
successful write is undoable and every refused one is explainable after the fact. This is the
answer to "why did my config change at 3am" — a question the source never asks but which the
agent-facing design makes inevitable.

### 19.7 Elevation

Never a root daemon (D17), and in the default case nothing is elevated at all: the daemon runs in
user space, the agent never holds root, and the one place `sudo` is expected is the one-time
installation the user runs (the Nix installer) — after which package management works rootless;
the second is a deliberate choice to install as a system service (§18.3). At most one elevation,
at most once (C78). `codex-elevated` is a separate small binary invoked through `sudo` with
an argv allowlist (a fixed set of subcommands: `set`, `append`, `remove`, `file-replace`), no shell,
no path wildcards, every argument validated by the same `codex-write` gate. It writes the audit
line through the user's daemon when it can (identifying itself as `agent="elevated"`). This gives
`/etc` writes a path that is auditable and still refuses blindly following symlinks.

### 19.8 Out of scope

No network listener in v1 (stdio + UDS only, V44). No sandboxing of the daemon itself. No protection
against a same-user process that reads the files directly — it does not need us for that.

### 19.9 Multi-user sessions (C4)

The isolation rule for the machine daemon, stated so that the `machine` mode of §6.2 is not a hole:

| Between | Rule |
|---|---|
| a worker and its user | the worker runs as that uid, socket `0600` in a `0700` dir; nothing else can connect to it |
| a worker and `codexd` | `codexd` accepts only peers whose uid is not root and matches the worker's declared uid; the check is on every request, from the kernel, not from a header |
| user A's session and user B's files | `E_FORBIDDEN`: a session's roots are its own uid's home plus T0. Another home is outside roots even when the mode bits would allow reading it (§19.3 rule 1) |
| user A's session and user B's index | T2 entries never leave the worker that built them; `codexd` indexes T0 only and holds no user text |
| an agent and its user | grants are stored under that user's config, keyed `(uid, agent_id)`, and cannot be copied to another uid |
| the audit log | per user, in that user's state dir; `codexd`'s own log holds only machine-level events |

The T0 index is shared because it is identical for everyone — and because it contains only system
content, sharing it reveals nothing about any user. That is the whole reason the split is by tier.

No cross-user queries, no "list all users", no shared aliases, no shared history. If a later version
wants a shared component view it is an explicit, opt-in export, not a default.

### 19.10 Hosted programs (C17)

A host pane (§21.5) runs a third-party program as the user — `lazygit` on the user's repo, `fresh`
on a file, `htop` on the machine. That program is **outside the write gate**: its edits are not
planned, snapshotted or reversible by §24, and the pane says so (`unmanaged` badge on its header).
Four rules keep that honest and bounded:

1. **Launch is audited.** `(tool, argv, cwd, start, exit, duration)` is one audit record, even
   though the file effects are the tool's own.
2. **No secret passes through by default.** A `@secret` value is not injected into a host pane's
   environment; the tool resolves its own credentials from the same files it would read anyway.
3. **The relay is a terminal, not an interpreter.** Keystrokes go to the child's pty verbatim
   (subject only to the global key map, §21.3); nothing typed into a host pane is evaluated by the
   graph or by `codex-lang`.
4. **The host registry may opt a tool back in.** A recipe can declare `tools.<x>.wrap = true` and
   route the tool's writes through the gate only when the tool has a hook that allows it — off by
   default, per tool, recorded.


---

