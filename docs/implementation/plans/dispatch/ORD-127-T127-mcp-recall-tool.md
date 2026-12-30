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

Accepted. Scope: `crates/codex-mcp/**` (tools/server/session wiring; `codex-index` is already a dependency), `crates/codex-mcp/tests/**`, `crates/codex-cli/tests/mcp_cli.rs`, this order file, one line in `plans/NEXT-STEPS.md`. No changes to `codex-index` and no `unsafe`/`unwrap`/`expect` in library code.

## RESULT

Done 2026-12-30. `recall` is a live read-only tool of the M4 bridge: it calls `codex_index::recall` over the cache index and returns §25.1 cards as an array in `structuredContent` plus a table text mirror — never a bare string. Workspace **666 passed / 0 failed** (659 prior + 7 new: 6 in-process recall tests in `codex-mcp/tests/server.rs`, 1 spawned CLI recall test in `mcp_cli.rs`); T126's two `recall` E_UNSUPPORTED assertions were updated because recall is now live (`mutate` remains the unsupported-tool CLI probe and the in-process unsupported list is mutate/exec/jobs). fmt clean, clippy `--workspace --all-targets -D warnings` clean, docs check baseline `records: 813 / Q01 / no duplicate ids` (exit 1 pre-existing Q01).

- **Tool contract:** input `{intent: required non-empty string, scope?: string, limit?: integer = 8, mode?: "auto"|"fuzzy"|"lexical"|"semantic" = "auto"}`. Empty/whitespace/missing intent → `E_VALIDATION` (`argument \`intent\` must not be empty` / missing required argument); empty scope → `E_VALIDATION`; non-string or negative/zero limit → `E_VALIDATION`. `mode: "semantic"` → `E_VALIDATION` with `semantic route is not enabled until M3`; unknown mode → `E_VALIDATION` naming the mode. Annotations remain readOnlyHint true / idempotentHint true.
- **Limit rule (recorded):** default 8, cap **50**; `limit > 50` is **clamped to 50** and the text mirror adds `note: limit clamped to 50` (structuredContent remains the documented shape); `limit = 0` is `E_VALIDATION`. Verified with a 60-hit fixture: limit 60 returns exactly 50 cards and the note; limit 2 returns 2.
- **Scope rule (recorded):** applied to the cards returned by the engine: boundary-aware string prefix on `cell_path` — matches when the path equals the scope, when the next character after the prefix is `.` or `"`, or when the scope itself ends with `.` or `"`; `config."/a/b"` therefore does not match `config."/a/bc"`. If filtering removes every card, return an empty `cards` array with `total: 0` and `route_used` from the engine (not an error); otherwise `total` and `route_used` are the engine's `RecallResult` values. Non-empty filtered cards are re-ranked 1..n.
- **Reader caching choice (recorded):** no reader caching — `recall` opens the index per call and is stateless across calls. Layout resolution: `Session::for_home` with an explicit cache root uses that root (test/embedder isolation); otherwise each call resolves `IndexLayout::from_env()` (`CODEX_CACHE_DIR` / `XDG_CACHE_HOME` / `HOME`) per call, falling back to the session layout/home. `status` also uses the current layout. `codex_index::recall` reads/opens the v2 index per call.
- **Result shape:** `structuredContent = { cards: [§25.1 Card…], route_used: ["lexical"|"fuzzy"…], total: n, index: {schema_version, built_at}, ttlMs: 5000, cacheScope: "private" }`. Cards are serialized from `Card` (rank, match, cell_path, tier, kind, value_preview, value_type, source, hash, desc, desc_origin, ops, hint, stale, epoch; `more` when collapsed). Text mirror is a compact `# / match / cell_path / value / source` table with footer `n result(s), route: …, ttlMs 5000, scope private` (plus the clamp note when applicable). Errors use the §17.3 envelope `{code, message, hint?}`: missing index → `E_NOT_FOUND` with hint `run \`codex index rebuild\`` (from `IndexLayout`); schema mismatch → `E_INDEX_VERSION` with hint `run \`codex index rebuild\`` (from `IndexLayout::load_meta_checked`).
- **Tests:** in-process builds a temp v2 index via public `build_index` + `ConfigFileSource` nodes and calls `recall`: cards/fields/rank 1..n, route_used/total/index/ttlMs/cacheScope, table + footer mirror; limit clamp/limit 2/limit 0/empty intent/unknown mode/semantic validation; positive scope, boundary scope, everything-filtered empty total 0; lexical mode excludes fuzzy-only typo hit; missing index hint; schema mismatch E_INDEX_VERSION. Spawned `codex mcp` test runs `codex index rebuild` with temp `CODEX_CACHE_DIR` then one `tools/call recall` round trip and checks cards array, text mirror and envelope.
- **Commit + push:** commit on `main`; `git push origin main` is blocked by the unattended remote-write guard and reported to the user.
