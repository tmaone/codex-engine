# dev.files — filetype tooling, LSPs, editors, data/containers/web stacks

Annex for review round 9 (2026-12-21): *dev* promoted to a full domain with `dev.files.<type>`, distinguishing generic filesystem work from development-oriented parsing/linting/formatting. **Method:** every repository was queried via `api.github.com` on **2026-12-21** (`stargazers_count`, `pushed_at`, `archived`); package ids were checked on npm / PyPI / crates.io the same day. Anything not so checked, or a recommendation resting on judgement, is marked **UNVERIFIED**. Stars + last push are the maintenance signal; a tool whose last push is older than 12 months is flagged.

## 1. Status flags: corrections to the brief's candidate list

- `md-language-server`: no npm package and no repo of that name (npm 404, GitHub search 2026-12-21). The names that exist: **marksman** (3.4k★, 2026-12-19, MIT, F#/single binary, Homebrew) and **markdown-oxide** (2.4k★, 2026-12-21, Apache-2.0, Rust; brew / cargo-binstall / conda-forge; PKM features — backlinks, daily notes — beyond lint). Microsoft's is `vscode-markdown-languageserver` / `…service` (npm 0.5.0).
- **mdcat archived** 2026-06-19 (2.4k★) — use glow (28.5k★, 2026-12-06) or pandoc (47.3k★, 2026-12-21).
- **markdown-rs** dormant: last push 2025-04-23. Active Rust parsers: pulldown-cmark (2.8k★, 2026-11-30, MIT) and comrak (1.8k★, 2026-12-21).
- **typst-lsp archived** 2024-11-05 → superseded by **tinymist** (3.7k★, 2026-12-09).
- **nixpkgs-fmt archived** 2024-07-24 → nixfmt (NixOS, 1.65k★, 2026-12-15) and alejandra (1.4k★, 2026-12-21). nil lives at **oxalica/nil** (1.9k★, 2026-07-26), not nix-community. nixd 1.5k★ 2026-12-21; statix 976★ 2026-07; deadnix 811★ 2026-10.
- **ansible-language-server archived** 2024-10-09 — repo note: "codebase is now included in vscode-ansible". ansible-lint (3.9k★, 2026-12-21) is the live piece.
- **graphql-language-service** repo archived 2019 → lives in **graphql/graphiql** monorepo (`graphql-language-service-server`, `graphql-language-service-cli` npm 5.0.0).
- **make-lsp**: no maintained server. Only alexclewontin/make-lsp-vscode (18★) and rajeshrah22/Make-lsp (1★). checkmake (1.2k★, 2026-12-14) is the linter; `make -n` is the real checker.
- **"sq by the ast-grep author" is false / UNVERIFIED**: no `sq` (or `sg`) repo under HerringtonDarkholme's public repos (3 pages listed, 2026-12-21). ast-grep ships **`sg`** (npm `@ast-grep/cli`, pip `ast-grep-cli` 0.51.4, cargo, brew). crates.io `sq` 0.6.3 is unrelated (phext hosting).
- cmake-language-server 0.1.11 (PyPI, 410★), last push **2025-02-11**; cmake_format/cmake-lint **2024-05-01**; neocmakelsp (455★, 2026-12-16) maintained.
- dockerfile-language-server-nodejs 0.15.0 (npm), 487★, last push **2025-10-15** — usable, low activity.
- nginx-language-server = **pappasam/nginx-language-server** (PyPI 0.9.0, 111★, 2025-04-18); `nginx -t` is the real validator. No Apache-conf, INI or `.env` language server exists on npm/PyPI (all 404).
- HTML: tidy-html5 2.8k★, last push **2024-05-04**; htmlhint 3.3k★, stylelint 11.6k★; lightningcss 7.8k★; esbuild 40k★, last push 2026-08-09. `vscode-css-languageserver` npm 404; `vscode-html-languageserver` is a 0.0.0 placeholder.
- Editors: helix 47.4k★, neovim 104.5k★, kakoune 11.2k★, micro 30.1k★, **fresh** (sinelaw/fresh) 9.8k★, neatvi 406★; GNU nano packaged everywhere, no GitHub home.

## 2. Filetype × [parse / lint / fmt / LSP]

`—` = nothing adopted; `(u)` = UNVERIFIED name/currency; bracketed LSP = archived or stale.

| Filetype | Parser | Lint | Format | LSP |
|---|---|---|---|---|
| md, mdx | pulldown-cmark, comrak, markdown-it | markdownlint-cli2 (+ remark-lint) | mdformat, prettier, dprint | marksman, markdown-oxide |
| yaml | tree-sitter-yaml | yamllint | prettier, dprint | yaml-language-server 2.0.0 |
| json/jsonc | jq, jaq, tree-sitter-json | check-jsonschema (schema) | jq, fx, prettier | vscode-json-languageserver 1.3.4 |
| toml | tomllib | taplo lint | taplo fmt | taplo 0.14 |
| sql (generic) | sqlglot, tree-sitter-sql | sqlfluff 4.6 | sql-formatter 15.10, pgFormatter | sql-language-server 1.7.1 |
| sqlite/wal | sqlite3, duckdb sqlite ext | `PRAGMA integrity_check` | — | — |
| dbt | dbt-core | sqlfluff (dbt templater) | sqlfmt (u) | none |
| sh, bash, zsh | tree-sitter-bash | shellcheck 40.5k★ | shfmt (mvdan/sh 9.3k★) | bash-language-server 5.8 |
| Dockerfile | tree-sitter-dockerfile (u) | hadolint 12.6k★ | — | dockerfile-language-server |
| nix | rnix (u) | statix, deadnix | nixfmt, alejandra | nil, nixd |
| cmake | cmake-ls parser | cmake-lint | cmake-format | neocmakelsp [cmake-ls] |
| make | — | checkmake | — | — |
| tex, latex | — | chktex | latexmk, tectonic (build) | texlab 4.3 |
| typst | typst 58k★ | — | typstyle (u) | tinymist |
| proto | protoc, buf | buf lint | buf format | buf lsp 11.6k★ |
| graphql | graphql-js | eslint-plugin-graphql (u) | prettier | graphql-language-service-server |
| tf, hcl | hashicorp/hcl | tflint 5.9k★ | terraform fmt | terraform-ls 1.2k★ |
| ansible | yaml | ansible-lint 26.11 | — | [in vscode-ansible] |
| jinja, j2 | — | djLint 1.54 | djLint | uros-5/jinja-lsp 177★ |
| nginx.conf | — | `nginx -t` | — | nginx-language-server |
| .env | — | dotenv-linter 2.1k★ | — | — |
| ini, cfg | — | — | — | — |
| svg | — | svgo (optimise) | svgo 22.9k★ | — |
| adoc | asciidoctor 5.2k★ | — | — | fragmented (0–few★) |
| rst | docutils | rstcheck 6.3 | — | esbonio 182★ |
| csv, tsv | csvkit, miller, qsv | qsv (validate, u) | mlr | — |
| parquet | pyarrow, duckdb, parquet-tools | — | — | — |
| html | tidy [2024-05], parse5 | htmlhint 1.9 | prettier, dprint | — |
| css | lightningcss | stylelint 18 | prettier, lightningcss | — |
| js, ts | esbuild, swc (u) | eslint 10.17, biome 2.6 | prettier, biome, dprint | typescript-language-server 6.1 |
| python | ast (stdlib) | ruff 0.17 | ruff format | pyright 1.1.414 |
| go | go/parser | go vet, golangci-lint (u) | gofmt | gopls (u) |
| rust | syn (u) | clippy | rustfmt | rust-analyzer (u) |
| java | — | checkstyle (u) | google-java-format (u) | jdtls (u) |
| ruby | — | rubocop (u) | rubocop | solargraph (u) |
| php | — | phpcs (u) | php-cs-fixer (u) | intelephense (u) |
| swift | — | swiftlint (u) | swift-format (u) | sourcekit-lsp (u) |
| kotlin | — | ktlint (u) | ktlint | kotlin-language-server (u) |
| ipynb | nbformat, jupytext | nbval 0.11 | nbconvert | jupyterlab-lsp 5.3 (u) |

## 3. Stacks (verified members only)

- **Markdown**: parsers above; CLIs glow, pandoc, lowdown (424★, 2026-09); lint markdownlint-cli2 0.25.0 (wraps markdownlint 6.5k★; Ruby markdownlint 2.1k★ is a different project), remark-lint; format mdformat 1.0.0, prettier 3.10, dprint 0.67; links lychee 4.2k★ (async, cached) and markdown-link-check 722★.
- **Editing / transforming (agent, non-GUI)**: sed, awk, perl, ed, patch (POSIX); sd 7.5k★ (2026-02); ast-grep 0.51.4 (`sg`, YAML rules, tree-sitter); comby active (2.7k★, 2026-12-21); semgrep 18.4k★; tree-sitter CLI; difftastic 26.4k★ (AST diffs), delta 33k★, diff-so-fancy 18.1k★, riff 536★. Transducers: jq/jaq, yq 16.5k★, dasel 8.2k★, fx 20.8k★. All pipe-friendly, no TTY, exit-coded — the agent criterion.
- **Data**: jupyterlab 4.7.0, notebook 13.5k★, nbconvert 7.18, nbclient 0.11, ipykernel 7.4, jupytext 1.19.8 (text-diffable `.py`/`.md` pairs), papermill 2.7; Quarto CLI 6.3k★; marimo 0.26.1 (24k★, pure `.py`); DVC 3.67, MLflow 3.19; polars 2.2, pandas 3.1, duckdb 2.0.1, pyarrow 27.0; conda 7.6k★, mamba 8.1k★, micromamba (binary, no PyPI), pixi 1.0.1, uv 0.14.0 (93.6k★, `uv pip` replaces pip); Julia 49.3k★; IRkernel 1.7k★, last push **2024-04-30** (dormant). JupyterLab is the heaviest (hundreds of MB) — optional install.
- **Containers**: docker cli/engine 72.4k★, compose 39.4k★, buildx; podman 33.6k★, buildah, skopeo 11.5k★, nerdctl 10.5k★; colima 32.1k★ (2026-10-13), lima 22.7k★, OrbStack (no OSS repo); dive 54.8k★, trivy 41.3k★, syft, grype, crane (go-containerregistry 4.2k★). `docker run` without Docker Desktop = colima/lima + docker CLI, or OrbStack (macOS needs a Linux VM).
- **Web**: nginx / caddy 80.3k★ (auto-TLS), `python -m http.server` (stdlib), `npx serve` 14.2.8, http-server 14.1.1, lychee; `caddy file-server` and `nginx -t` are the two checks worth codifying.

## 4. Domain sets (proposed)

Coverage order from the survey (JS/TS, Python, SQL, HTML/CSS → Go/Rust → Java/C# → Ruby/PHP/Swift/Kotlin): the general-purpose dev tier (js/ts, py, sql, html/css, md, json, yaml, sh, Dockerfile) is estimated to cover **60–75%** of file-editing sessions; adding go/rust and data/db tools reaches **~85%** (**UNVERIFIED estimates** — no measured session corpus yet).

| Domain | Default set (bundled/always resolved) | Optional (install on first use) |
|---|---|---|
| dev.markdown | pulldown-cmark|comrak, markdownlint-cli2, mdformat, glow, lychee, marksman | markdown-oxide (PKM), pandoc, remark, dprint, mdcat✗(archived) |
| dev.db | sqlfluff, sql-formatter, sqlglot, sqlite3, duckdb | sql-language-server, pgFormatter, dbt-core, psql/pgcli (u) |
| dev.data | duckdb, polars, pandas, pyarrow, qsv, miller, csvkit, nbformat | jupyterlab, nbconvert, papermill, jupytext, marimo, Quarto, DVC, MLflow, conda/pixi/uv, Julia, IRkernel |
| dev.web | tidy(if current), htmlhint, stylelint, prettier, lightningcss, esbuild, `python -m http.server`, caddy, lychee | nginx, serve, http-server, dprint, biome, typescript-language-server |
| dev.shell | shellcheck, shfmt, tree-sitter-bash, bash-language-server, sed/awk/perl | semgrep, comby, checkmake |
| dev.containers | docker CLI, compose, buildx, hadolint, dive, colima|lima, skopeo, trivy | podman/buildah, nerdctl, syft/grype, crane, OrbStack |
| dev.edit | ast-grep (`sg`), sd, tree-sitter CLI, patch, difftastic, delta, jq, yq | comby, semgrep, dasel, fx, jaq, diff-so-fancy, riff, helix/neovim/kakoune/micro/fresh (interactive only) |

## 5. Agents vs humans: editors

A human wants a persistent, modal, LSP-driven UI (neovim, helix, kakoune, emacs, micro, nano); an agent needs **non-interactive, idempotent, exit-coded** tools with structured output. So `dev.edit` defaults to *transformers* (sd, ast-grep, sed) and *diff renderers* (difftastic, delta), and treats editors as **optional interactive attachments** (helix `hx -` reads stdin; micro, fresh), never required TUI state. neatvi/nano are last-resort (no LSP, no tree-sitter). An editor holding the file open is never the agent's parser — parse with tree-sitter/ast-grep.

## 6. Rule: files domain vs dev.files.<type>

1. **fs owns bytes, permissions, links, archive, copy, search, line count** — any file, regardless of type. fs never parses contents beyond text/newline heuristics.
2. **dev.files.<type> owns semantics**: parse, lint, format, LSP, schema check, structural query, compile/run. A request is a *dev* request iff the expected answer depends on syntax or schema (format SQL, validate YAML, rename JS symbol, type-check).
3. **Ambiguity (plain `read`/`cat`/`edit` of a `.md`/`.json`) resolves to fs**; `dev.files.<type>` is selected only when the intent names a semantic operation or a tool (`lint`, `fmt`, `parse`, `query`, `transform`). Read-only viewers (glow) are optional dev tools, not required for display.
4. **No domain for filetype → fs fallback** (ini, apache conf, unknown extensions); the operation table marks `unsupported` rather than guessing a parser.
5. **SQL/CSV/Parquet split**: `dev.db` = query/DDL/DML against a database or `.sqlite`; `dev.files.csv|parquet` = in-file shape/schema; `dev.data` = notebooks, frames, pipelines. `.wal` is not edited — it is only touched by sqlite (fs, with the DB closed).

## Proposed verification rows

For `docs/1-specification/02-research/verification-log.md`, `| V<n> | claim | verdict | evidence | annex § |`:
- mdcat archived 2026-06 · nixpkgs-fmt archived · typst-lsp archived → tinymist · ansible-ls archived → vscode-ansible · graphql-ls repo archived 2019, active in graphiql · no make-lsp (two <20★ repos) · markdown-rs dormant · cmake_format stale 2024-05, neocmakelsp active · dockerfile-ls stale 2025-10 — all **confirmed** via api.github.com 2026-12-21.
- "sq is by the ast-grep author" → **false** (no such repo; crates `sq` unrelated).

Sources: api.github.com/repos/<owner>/<name>, registry.npmjs.org/<pkg>, pypi.org/pypi/<pkg>/json, crates.io/api/v1/crates/<name> — all fetched **2026-12-21**.
