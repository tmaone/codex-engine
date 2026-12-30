# ORD-127 — T127: the MCP `recall` tool over `codex-index` (cards, never a bare string)

status: queued for the development session · milestone: M4 · refs: M4-DoR D3/D9; spec §17.2
(`recall` tool: `intent`, `scope?`, `limit?=8`, `mode?="auto"`; readOnly, idempotent; cards §25.1,
never a bare string), §25.1, §17.3 (errors), §17.5 (`ttlMs`/`cacheScope`); ORD-126 (bridge),
ORD-123/124b (recall engine, index v2)

## Goal
`recall` becomes a real read-only tool of the M4 bridge: `recall(intent, scope?, limit? = 8,
mode? = "auto")` runs the M2 engine (`codex-index::recall`) over the cache index and returns
§25.1 cards as `structuredContent` (array) with a text mirror — never a bare string.

## Scope (allowed paths)
`crates/codex-mcp/**` (tools/server/session wiring; `codex-index` dependency in its
`Cargo.toml`), `crates/codex-mcp/tests/**`, `crates/codex-cli/tests/mcp_cli.rs` (if needed),
this order file, one line in `plans/NEXT-STEPS.md`. No changes to `codex-index`'s public
behaviour (a tiny helper is fine if truly needed — record).

## What to build

- **Tool `recall`**: input `{intent: string (required, non-empty), scope?: string,
  limit?: integer (default 8, cap 50), mode?: "auto" | "fuzzy" | "lexical" | "semantic"}`;
  `intent` empty/missing → `E_VALIDATION`; `mode = "semantic"` → `E_VALIDATION` ("semantic route
  is not enabled until M3", as the CLI); unknown mode / limit > cap → `E_VALIDATION` naming the
  limit (or clamp and record — choose and record; recommended: clamp to 50, note it in the
  result text).
- **Index access**: `IndexLayout::from_env()` → if no index (meta missing) return
  `E_NOT_FOUND` with the hint "run `codex index rebuild`"; schema mismatch → `E_INDEX_VERSION`
  (the engine already does this; surface the code/message/hint through the §17.3 error shape).
  The `CODEX_CACHE_DIR` / `XDG_CACHE_HOME` resolution comes from the layout (temp dirs in tests).
- **`scope`**: a cell-path prefix filter applied to the cards (string prefix on `cell_path`,
  boundary-aware at a `.` or `"` boundary so `config."/a/b"` does not match `config."/a/bc"`);
  when a scope filters every hit, return an empty list with `total: 0` (not an error) — record
  the rule; the `route_used`/`total` fields come from the engine (`RecallResult`).
- **Result**: `structuredContent = { cards: [<§25.1 Card>…], route_used: ["literal"|"fuzzy"|
  "lexical"…], total: n, index: {schema_version, built_at}, ttlMs: 5000, cacheScope: "private" }`
  — `ttlMs`, per §17.5 (search results 5000); the text mirror = a compact table like
  `codex recall` (rank, match, cell_path, preview, source) with the footer
  `n result(s), route: …, ttlMs 5000, scope private`. Annotations: `readOnlyHint: true`,
  `idempotentHint: true` (already declared in T126's registry — keep consistent).
- **Session**: the bridge opens the index per call (or caches the reader — record the choice;
  keep it stateless across calls).
- **Tests**: in-process — build an index into a temp cache dir (reuse the T121/T123 fixture nodes
  via `codex-index`'s public `build_index`), set `CODEX_CACHE_DIR`, call `recall`:
  - a name query returns cards with the §25.1 fields, `rank` 1..n, `match` fuzzy/lexical;
  - `limit` honoured, `limit` > cap clamped/refused per the recorded rule;
  - `scope` filters (positive + boundary case + everything-filtered → empty, `total: 0`);
  - `mode: "lexical"` excludes fuzzy-only hits; `mode: "semantic"` → `E_VALIDATION`;
  - missing index → `E_NOT_FOUND` with the rebuild hint; `intent: ""` → `E_VALIDATION`;
  - the result is not a bare string: `structuredContent.cards` is an array and the text mirror
    exists; `ttlMs: 5000`, `cacheScope: "private"`.
  - spawned `codex mcp` stdio: one `tools/call recall` round trip with a temp `CODEX_CACHE_DIR`.

## Acceptance
`cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`
green (659 prior tests unchanged); no `unsafe`; no literal secret-shaped strings; `## ACK` /
`## RESULT` (limit rule, scope rule, reader caching choice, result shape); commit + push `main`
(note: the unattended push guard is on; the researcher pushes if the session's push is blocked).

Executor: the **development** session (sequential, `main`); persona per `AGENTS.md`.
Env: host macOS arm64, cargo 1.101; repo `main` at `7e33b32` (T126) — 659 tests green;
`codex-mcp` exists (rmcp 3.17.1, protocol 2026-07-28), `recall` currently returns
`E_UNSUPPORTED`; `codex-index` has recall/index v2; CI runs ubuntu + macOS + docs.

## ACK
