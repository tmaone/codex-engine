# ORD-131 — T131: MCP resources (`codex://node/<path>`) and `subscriptions/listen`

status: queued for the development session · milestone: M4 · refs: M4-DoR D9; spec §17.5 (resources
and subscriptions: `codex://node/<percent-encoded cell path>`, `…@<facet>`; change notification over
the 2026-07-28 `subscriptions/listen` stream with `resourceSubscriptions`; `ttlMs`/`cacheScope`),
§17.3, §17.4 (handles: 16/client, 30 s TTL); ORD-126 (bridge), ORD-128 (identity/grants/audit)

## Goal
The bridge exposes the graph as MCP resources and lets a client watch a cell: `resources/read`
on `codex://node/<percent-encoded cell path>` (and `…@facet`) returns the node as JSON under the
agent's read grant; `subscriptions/listen` accepts `resourceSubscriptions` and pushes a change
notification when the cell's value (or its file) changes; the read carries `ttlMs`/`cacheScope`
(§17.5).

## Scope (allowed paths)
`crates/codex-mcp/**` (`resources.rs`, `server.rs`, `session.rs`, `config.rs` for the notify
dependency if used), `crates/codex-mcp/tests/**`, `crates/codex-mcp/Cargo.toml`,
`crates/codex-cli/tests/mcp_cli.rs`, `Cargo.lock`, this order file, one line in
`plans/NEXT-STEPS.md`. Dependency: `notify = "9"` (+ `notify-debouncer-full` 0.8) if a watcher is
used; a compare-on-poll fallback is acceptable if the watcher is not; record which. No `unsafe`;
no `unwrap`/`expect` in library code.

## What to build

- **`resources/list`** (static/known set or a dynamic root listing — record): at minimum the root
  `codex://node/` listing the agent's readable roots and `fn` (or nothing beyond a capability
  `resources` declaration — record what the protocol revision expects for a resource template).
  `resources/templates/list` with a template `codex://node/{path}{?facet}` if the revision has
  templates — record.
- **`resources/read(uri)`**: parse `codex://node/<percent-encoded cell path>` and the optional
  `@<facet>`; percent-decode; subject to the T128 read grant (inside roots or `fn.*`, else
  `E_GRANT_DENIED`); returns `{contents: [{uri, mimeType: "application/json", text: <the node
  JSON>}]}` — the same value `resolve` returns (facets as in T126); unknown path → `E_NOT_FOUND`;
  facet `@value`, `@type`, `@value_type`, `@meta`, `@origin`, `@prev`, `@history` (same list).
- **`subscriptions/listen`**: accepts the 2026-07-28 subscription shape with
  `resourceSubscriptions: [uri…]`; for each subscribed cell, detect change and emit a
  notification (`notifications/resources/updated` or the revision's shape — record) with the
  uri; the stream stays open until the client closes it or the 30 s TTL expires (record the TTL
  rule); cap 16 handles per client (`E_VALIDATION` beyond). Change detection: a `notify` watcher
  on the parent directories of the subscribed cells' source files (config files) + the graph's
  own write path (when `mutate` commits in this bridge, notify immediately) — or a 250–500 ms
  compare-on-poll of the cell's canonical value hash when no watcher; record the mechanism and
  the debounce. Only changes (a different canonical value/hash) emit; unchanged re-reads do not.
- **ttlMs / cacheScope** (§17.5): `resources/read` result (or its JSON body) carries `ttlMs`
  (`env.*` 0, config 1000, listings 5000) and `cacheScope` (`private` under `$HOME`) as T126 does
  for `resolve`.
- **Audit**: resource reads are reads — add the T128 audit line with `op = "resources/read"`,
  path = the decoded cell path (record if reads of resources are audited; consistent with
  `resolve` which is).
- **Tests** (temp HOME/state; a fixture fish config): `resources/read` a cell (JSON value, facet
  `@meta`, percent-encoded characters in the path e.g. a quoted path with spaces); outside roots
  → `E_GRANT_DENIED`; unknown path `E_NOT_FOUND`; bad URI `E_VALIDATION`;
  `subscriptions/listen`: subscribe to a config cell, mutate its file on disk (write the temp
  file) → an update notification with the uri arrives within a bounded wait (≤ 2 s; if the
  watcher is unavailable on the CI filesystem, the poll fallback covers it — record); a no-op
  rewrite (same value) → no event; closing the stream ends it; the 16-handle cap refuses the
  17th; the TTL expiry ends the stream; a spawned `codex mcp` stdio round trip for one
  `resources/read`.

## Acceptance
`cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`
green (693 prior tests unchanged); no `unsafe`; no literal secret-shaped strings; `## ACK` /
`## RESULT` (watcher vs poll choice, notification shape, TTL rule, templates, audit of resource
reads); commit + push `main`.

Executor: the **development** session (sequential, `main`); persona per `AGENTS.md`.
Env: host macOS arm64, cargo 1.101; repo `main` at `4a10375` (T130) — 693 tests green (note: one
unexplained failure of `codex-index` `planted_secret_is_not_searchable_or_stored` was seen once in
the researcher's first verification run, not reproduced in 8 runs since — if it recurs, capture
the panic message and report it in `## RESULT`); `codex-mcp` has identity/grants/audit/recall/
mutate/exec/jobs/status; CI runs ubuntu + macOS + docs.

## ACK
