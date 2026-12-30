# ORD-126 — T126: `codex-mcp` — the stdio MCP bridge (2026-07-28) with `resolve`, `children`, `status` and pagination

status: queued for the development session · milestone: M4 · refs: M4-DoR D1/D2/D3/D7/D9; spec
§17.1 (one schema, two fronts), §17.2 (tool surface; MCP 2026-07-28: no handshake, no session,
`_meta`), §17.3 (result envelope and error codes), §17.4 (pagination, `E_STALE_CURSOR`), §17.5
(ttlMs/cacheScope), §29.1 (one binary: `codex mcp`); §21? none

## Goal
The stdio MCP bridge exists and answers the read-only tools: `codex mcp` (a subcommand of the one
`codex` binary) speaks MCP **2026-07-28** over stdio, lists its tools with the §17.2 annotations and
output schemas, and serves `resolve`, `children` (paginated per §17.4) and `status`. No grants yet
(T128), no `recall` (T127), no `mutate`/`exec` (T129/T130).

## Scope (allowed paths)
`crates/codex-mcp/**` (new: lib), `crates/codex-cli/src/{mcp_cmd.rs, cli.rs, main.rs}`,
`crates/codex-cli/tests/mcp_cli.rs` (or under `crates/codex-mcp/tests/`), root `Cargo.toml`,
`Cargo.lock`, this order file, one line in `plans/NEXT-STEPS.md`. Dependency: `rmcp = "3.17.1"`
(the official Rust SDK) if it implements the 2026-07-28 stateless revision — check first and
record; if it does not, write a thin JSON-RPC 2.0 stdio loop (`tools/list`, `tools/call`,
`resources/read`) and record the reason. No `unsafe`; no `unwrap`/`expect` in library code.

## What to build

- **Crate `codex-mcp`** (lib): a `Server` struct holding a `Session` (graph access + the codex
  binary's own `get`/`tree` machinery — reuse `codex-graph`/`codex-cli` read paths; do not shell
  out). Tool registry: name → `{description, input_schema (JSON), output_schema (JSON),
  annotations}`; a `call(name, args) -> ToolResult` returning
  `{structured: serde_json::Value, text: String, is_error: bool}` rendered as an MCP tool result
  with `structuredContent` + `content[0].text` (the text mirror — a compact human rendering of the
  same value). Errors: `isError: true`, `structuredContent` = `{code, message, hint?}` using the
  §17.3 `E_*` codes (e.g. `E_NOT_FOUND`, `E_VALIDATION`, `E_STALE_CURSOR`).
- **Protocol** — MCP 2026-07-28: no initialize/session; client capabilities per request in
  `_meta`; `tools/list`, `tools/call`; stdio framing per the spec (record what rmcp provides and
  what you shim). Handle unknown tool/method, malformed JSON, and a client disconnect without
  panics.
- **Tools (T126 set)**:
  - `resolve(path, facets? = ["@value"], depth? = 0)` → one cell; `depth > 0` expands children to
    that depth with the requested facets. Use the existing read/resolve machinery
    (`codex get`/`tree` semantics: `--json` shapes). Unknown path → `E_NOT_FOUND`.
    `facets` accepted: `@value`, `@type`, `@value_type`, `@meta`, `@origin`, `@prev`, `@history` —
    unsupported facet → `E_VALIDATION` naming it.
  - `children(path, kinds?, cursor?, limit? = 200)` → `{items, next_cursor?, truncated, total?}`);
    cursor = opaque base64 of per-directory `(path, last_key, (dev, ino, mtime, listing_hash))`;
    `E_STALE_CURSOR` when that directory changed since the cursor; `limit` capped (record, e.g.
    1000). `kinds` filters item kind (e.g. `dir`, `file`, `cell` — record the vocabulary).
  - `status()` → `{epoch, uptime_s, index: {present, schema_version, built_at, lag_s}, semantic:
    null, model: null, queue_depth: 0}` — honest fields: semantic/model are `null` until M3; lag
    from the index `meta.json` vs now.
  - The `recall`, `mutate`, `exec`, `jobs` tools are **listed** in `tools/list` with their §17.2
    schemas but return `E_UNSUPPORTED` ("recall arrives in T127" etc.) — or omit them until their
    task; choose one and record (recommended: list them so a client sees the final surface; calls
    return `E_UNSUPPORTED`).
- **`codex mcp [--read-only] [--agent <id>]`** (CLI): the subcommand runs the stdio loop until
  stdin closes; `--read-only` accepted now (it will remove `mutate`/`exec` in T128 — in T126 it is
  a recorded flag); `--agent` accepted but unused until T128 (record). Nothing is written to the
  real config in tests: temp HOME/XDG.
- **`ttlMs`/`cacheScope`** (§17.5) on `resolve`/`children` results as fields (or in the text
  mirror footer — record the place): `env.*` 0, config 1000, listings 5000; `cacheScope` `private`
  under `$HOME`.
- **Tests** (`crates/codex-mcp/tests/` in-process over the `call` seam + `crates/codex-cli/tests/
  mcp_cli.rs` spawning `codex mcp` with a temp HOME): `tools/list` shows the seven tools with the
  §17.2 annotations; `resolve` a known cell from a temp fish config (value + facets), depth 1
  children, unknown path `E_NOT_FOUND`, unknown facet `E_VALIDATION`; `children` pagination over a
  fixture dir (limit 2 → cursor → next page → `truncated`), a stale cursor after a file change →
  `E_STALE_CURSOR`; `status` shape; `recall`/`mutate` called → `E_UNSUPPORTED`; text mirror
  present; malformed request handled; stdio round-trip test (one request, one response, exit 0 on
  EOF).

## Acceptance
`cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`
green (640 prior tests unchanged); one binary only (`codex mcp`); no `unsafe`; `## ACK` /
`## RESULT` (protocol layer choice + rmcp support finding, tool list decision, facet list, kinds
vocabulary, cursor record shape, limit caps, ttlMs placement, `E_UNSUPPORTED` wording); commit +
push `main`.

Executor: the **development** session (sequential, `main`); persona per `AGENTS.md`.
Env: host macOS arm64, cargo 1.101; repo `main` at `ef406f8` — 640 tests green; crates:
codex-proto, codex-graph, codex-formats, codex-write, codex-lang, codex-redact, codex-index,
codex-cli; CI runs ubuntu + macOS + docs.

## ACK

Accepted. Scope: new `crates/codex-mcp/**` (lib), `crates/codex-cli/src/{mcp_cmd.rs, cli.rs, main.rs}`, `crates/codex-cli/tests/mcp_cli.rs`, root `Cargo.toml`, `Cargo.lock`, this order file, one line in `plans/NEXT-STEPS.md`. One necessary manifest exception: `crates/codex-cli/Cargo.toml` gained the single `codex-mcp` path dependency line so the one `codex` binary can link the new library (the manifest was not listed in the order). No `unsafe`; no `unwrap`/`expect` in library code.

## RESULT

Done 2026-12-30. `codex mcp [--read-only] [--agent <id>]` is the stdio MCP bridge; one binary only (`codex mcp`), workspace **659 passed / 0 failed** (prior 640 unchanged + 19 new: 6 codex-mcp unit + 9 in-process `tests/server.rs` + 4 `crates/codex-cli/tests/mcp_cli.rs`), fmt clean, clippy `--workspace --all-targets -D warnings` clean, docs check line `records: 813 / ids referenced without record: Q01 / duplicate record ids: none` (pre-existing Q01 baseline, exit 1).

- **Protocol layer choice + rmcp support finding:** checked `rmcp 3.17.1` source before choosing: it implements MCP 2026-07-28 stateless revision — `ProtocolVersion::V_2026_07_28`, no initialize/session via `service::serve_directly`, `RequestMetaObject` required `_meta` keys `io.modelcontextprotocol/protocolVersion` + `io.modelcontextprotocol/clientCapabilities`, `resultType: "complete"`, cache hints, tool `outputSchema`/`structuredContent`. Used `rmcp = "3.17.1"` (`default-features = false`, features `base64`, `macros`, `server`, `transport-io`) over `rmcp::transport::stdio()`; no thin JSON-RPC loop. rmcp provides newline-delimited JSON-RPC transport/framing, request parsing, unknown-method handling, and clean EOF; this crate shims the `ServerHandler` (`list_tools`, `call_tool`, `get_tool`), the tool registry, session/resolvers, the `ToolResult` → `structuredContent` + `content[0].text` mirror, and §17.3 error mapping. Invalid JSON is dropped by the SDK transport without a panic (CLI test exits cleanly); client disconnect/EOF exits 0.
- **Tool list decision:** all seven §17.2 tools are listed with descriptions, input/output schemas and annotations: `resolve`, `children`, `recall`, `mutate`, `exec`, `status`, `jobs`. `recall`/`mutate`/`exec`/`jobs` calls return `E_UNSUPPORTED` with exact wording `recall arrives in T127`, `mutate arrives in T129`, `exec arrives in T130`, `jobs arrives in T130` (hint `not enabled in this milestone (T126)`). `jobs` annotation is readOnly/idempotent (list-only surface in T126; `jobs run` is M6). Unknown tool → `E_UNSUPPORTED` `unknown tool \`<name>\``. `mutate` schema has `dry_run` default `false`; `exec` schema has `argv` default `[]`.
- **Facets:** accepted exactly `@value`, `@type`, `@value_type`, `@meta`, `@origin`, `@prev`, `@history`; unsupported facet → `E_VALIDATION` naming it. Response `facets` uses bare keys (`value`, `type`, `value_type`, `meta`, `origin`, `prev`, `history`) matching `codex get --json`; top-level `cell`, `epoch`, `kind`, `type`, `value`, `facets` are always present, plus `ttlMs`/`cacheScope`; `depth > 0` adds `children` (recursive, same requested facets), max depth 8, 256 children per level with `truncated: true` if capped. Config cells come from a `ConfigResolver` over `$HOME/.config/fish` using the M2 `ConfigFileSource` paths and `codex-formats` values; `shell.fish.config.*`, `shell.fish.confd.*`, `shell.fish.functions.*` aliases map to canonical config paths; no shell-out.
- **Kinds vocabulary:** item `kind` is `dir` (filesystem directories), `file` (files), `cell` (all other cells: env/binary/config/etc); `kinds` filter accepts `dir`, `directory`, `file`, `cell`, and raw cell-kind names `env`, `binary`, `configuration`, `block`, `routine`; unknown kind → `E_VALIDATION` naming it. Each item is `{cell, kind, type, value_preview}`.
- **Cursor record shape:** opaque standard base64 of compact JSON `{version:1, path, last_key, dev, ino, mtime_ns, listing_hash}`. `path` is the canonical cell path; `last_key` is the last returned item's cell path; `(dev, ino, mtime_ns)` are from directory `lstat` (Unix; zeros on non-Unix); `listing_hash` is blake3 over sorted child paths/kinds/size/mtime and per-entry lstat dev/ino/mtime_ns/len, so add/remove and content/size/mtime changes invalidate. Any mismatch → `E_STALE_CURSOR` (hint restart without cursor); malformed/cross-path cursor → `E_VALIDATION`. `children` returns `{items, next_cursor?, truncated, total, ttlMs, cacheScope}`; default limit 200, **cap 1000** (larger requests capped), limit 0 → `E_VALIDATION`.
- **ttlMs placement:** top-level fields in `structuredContent` and repeated in the text-mirror footer: `env.*` 0, config 1000, fs listings 5000, status 5000; `cacheScope` is `private` under `$HOME` (config/shell/status always private; fs private when target starts with the session home, else public).
- **CLI flags:** `--read-only` and `--agent <id>` are accepted and stored in `ServerOptions` (`Server::read_only`, `Server::agent`); per the T126 order they are recorded flags only (mutate/exec removal and grant effects arrive in T128).
- **Status:** `{epoch, uptime_s, index:{present, schema_version, built_at, lag_s}, semantic:null, model:null, queue_depth:0, ttlMs:5000, cacheScope:"private"}`; index fields read from the layout `meta.json`; `lag_s` computed against UTC now (null when absent/unparseable).
- **Tests:** in-process `crates/codex-mcp/tests/server.rs` covers seven tools+annotations+outputSchemas, fish resolve value/facets/metadata, depth-1 children, unknown path/facet, children pagination/kind filter/stale cursor/malformed cursor, status shape with meta, E_UNSUPPORTED wording, text mirror; CLI `mcp_cli.rs` covers stdio round-trip one request/one response/exit 0 on EOF, resolve structured+text mirror, status via `--read-only --agent`, malformed JSON no panic, unsupported tool result. Existing 640 tests unchanged.
- **Commit + push:** commit on `main`; `git push origin main` is blocked by the unattended remote-write guard and reported to the user.
