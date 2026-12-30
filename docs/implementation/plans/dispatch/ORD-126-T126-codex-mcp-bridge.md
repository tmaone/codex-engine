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
