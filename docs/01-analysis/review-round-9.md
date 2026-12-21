# Review round 9 — development as a full domain

Given as one message with an attached AI-consultation text on the language landscape. It asks to
elevate `dev` from a reserved name to a fully fledged domain, because development constructs are
needed by default in what becomes available to the agent; to organise languages, filetypes,
frameworks and tools into domains, subdomains and extensions; to distinguish default from
optional sets; to add `container` as a root domain; to separate `fs` bytes from `dev.files`
parsing; to distinguish the user's editor from the agent's; and to research the whole space,
targeting five priority domains. Numbering continues at C56.

| # | The comment, compressed | My reading | Change | Where |
|---|---|---|---|---|
| C56 | `dev` to a full domain; OS dev baselines are optional but wrapped when present (man/`--help` acquisition as usual); when dev is needed and missing, install the native default (apt dev family; macOS CLT/Xcode); tier languages: clang/c++, python, rust, node, sql, go preferred; java optional; ruby a `dev.lang` | The domain tree and the first-need rule: OS baseline first, then the subdomain's whole default set; tiers core/preferred/optional | **new §20.1–20.4**; R148–R153; D94–D96 | §20.1–20.3 |
| C56b | extensions: `dev.web` (html/css parse, nginx as the de-facto http server), `dev.shell` (shellcheck, daemon/workspace utils), data-science (jupyter, julia optional), database utilities, markdown as its own domain, python tooling, docker/dockerfiles "included somehow" | Subdomain toolsets as TOML data; markdown = `dev.docs`; data = `dev.data`; db = `dev.db`; docker → the `container` root | §20.2, §20.6–20.7, §20.9; R154–R156 | §20.9 |
| C56c | organise into classes vs domains vs extensions; what is default-enabled vs optional; concrete, professional default sets resolved through the package manager; as many optionals as foreseeable; seed with releases as toolsets per domain/subdomain | Default = the whole subdomain set installed on first need; optional = catalogued, ranked, on demand; coverage ≥ 60% default and ≥ 90% with optionals | §20.3, §20.9; R157; D97 | §20.3 |
| C57 | `fs.files` holds bytes; development filetypes are `dev.files` and each extension contributes its filetypes (`.sql`, `.sqlite`, `.wal`; `.md`; README/licence types) | Rule: `fs` owns bytes, `dev.files.<type>` owns structure as a view, offered when its toolset is enabled | §20.5; R158; D98 | §20.5 |
| C57b | containers: introduce a root-level domain for everything around container operations | `container` domain: runtimes, images, ps, compose, build, limits | §20.7; R159; D99 | §20.7 |
| C57c | a GUI/TUI editor is right for the user (nano, fresh) but the agent edits with tools; revise the spec and architecture across the board | `dev.edit.user` vs `dev.edit.agent` (sed/awk/sd/ast-grep/tree-sitter, dry-run + undo); no agent capability needs an editor | §20.8; R160; D100 | §20.8 |
| C57d | databases: the default set should install the whole subdomain (psql too, not only sqlite), optionals for the rest (mongo) | §20.6: first query on `dev.db` installs sqlite3 + postgres client + duckdb; mysql/redis/mongo are optionals | §20.6; D96 | §20.6 |
| C57e | language servers for core languages; a long keyword list of languages to consider; the five priority domains | `dev.lsp` in the subdomain; the language table covers the list in tiers; extensions `data`, `web`, `cloud`, `system`, `mobile` as the five priority domains | §20.4, §20.9 | §20.4 |

## Positions taken that you may want to overturn

1. **A toolset is installed whole on first need** (consent + size shown); the optionals are never
   pulled unprompted (D96).
2. **C/C++, Python, shell and make are the core tier** because the OS baseline gives them; Rust,
   Go, Node/TypeScript, and the SQL tools are the preferred tier installed by `ext[dev]`; Java,
   C#, Ruby, PHP, Swift, Kotlin and everything else are optionals (D95).
3. **The user's editor and the agent's are two different toolboxes** (D100) — no capability in
   the agent path opens an editor.
4. **`fs` vs `dev.files`** is bytes vs structure; the typed view never hides the `fs` node (D98).
5. **`container` is a root domain**, not a subdomain of `dev`, because it is an execution
   environment (D99).
6. **The extension shortlist grows to fifteen** (§20.9) and replaces the earlier one.
