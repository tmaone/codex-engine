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

Mode: **Principal Rust Architect / Principal AI Developer**. Scope: `crates/codex-mcp/**` (`resources.rs`, `protocol.rs`, `server.rs`, `lib.rs`, `Cargo.toml`, tests), `crates/codex-cli/tests/mcp_cli.rs`, this order file, `plans/NEXT-STEPS.md`. Decision recorded below: compare-on-poll (250 ms default), no `notify` dependency; rmcp 3.17.1 `subscriptions/listen` with `accepted_subscription_filter` + `listen` and `SubscriptionSink::notify_resource_updated`. No `unsafe`, no literal secret-shaped strings, no `unwrap`/`expect` in new library code.

## RESULT

- **Watcher vs poll**: compare-on-poll, **no watcher dependency** (no `notify`/`notify-debouncer-full` added; only `tokio`'s `time` feature added for the async listen loop). Default poll interval **250 ms** (clamped env override `CODEX_MCP_SUBSCRIPTION_POLL_MS` 10–5000 ms; builder `Server::with_subscription_poll_ms`). There is no debounce beyond one comparison per poll tick: each tick recomputes a cell's change signature and emits only when it differs from the stored signature. Signature = the cell's `@hash` facet when present (config leaves carry the 64-hex canonical value hash; `fs` file cells use `codex-graph`'s content hash), else `codex-mcp`'s canonical `value_hash`; a missing cell is `missing:<code>`. A no-op rewrite with the same value produces the same hash and emits nothing. Baselines are captured in `accepted_subscription_filter` **before** the acknowledgement is sent, so a client that writes the file immediately after the ack cannot race the baseline. `mutate` in this bridge is picked up by the next poll (≤250 ms), not by an immediate hook; the order's poll fallback is the chosen mechanism.
- **Notification shape**: rmcp `SubscriptionSink::notify_resource_updated` emits **`notifications/resources/updated`** with `params: {"uri": <the subscribed URI verbatim>}` and the protocol's subscription `_meta` (`io.modelcontextprotocol/subscriptionId`); the acknowledgement is **`notifications/subscriptions/acknowledged`** with the accepted filter. `resources/read`, `resources/list`, `resources/templates/list`, and `subscriptions/listen` are advertised by `get_info` (`resources: {subscribe: true}`, `tools` still enabled).
- **TTL rule**: each listen stream lives for **30 000 ms** (§17.4, `SUBSCRIPTION_TTL_MS`; env override `CODEX_MCP_SUBSCRIPTION_TTL_MS` and builder `Server::with_subscription_ttl_ms` for tests). On TTL expiry the loop breaks and returns `Ok(())`, which makes rmcp send the schema's final `SubscriptionsListenResult` (stream ends). Client cancellation (`notifications/cancelled`) ends the same loop; rmcp suppresses the response for a cancelled request, as observed in the stdio test. Closing stdin ends the transport/process; active subscriptions drop their guards. The 16-handle cap is counted as **active subscribed URIs across open listen streams of the one stdio server/client**: a request with >16 URIs, or an additional stream whose URIs would pass 16 active, is refused with **`E_VALIDATION`**. Because rmcp's `accepted_subscription_filter` hook can only filter or return `None` (method-not-found), the acknowledgement precedes the validation error response on the 17th stream; the error response carries `E_VALIDATION` in `error.message` and `error.data.code` and the guard is not acquired. The 16-handle and TTL tests cover this.
- **Resources list / templates**: `resources/list` returns the virtual root **`codex://node/`** (`name: codex-root`, description names the agent's readable roots), one resource per readable filesystem root (`codex://node/fs.<percent-encoded quoted root>`, name `fs:<root>`), and `codex://node/fn`; result carries `ttlMs: 5000`, `cacheScope: "private"`. Reading `codex://node/` returns JSON `{roots: [...], fn: true, ttlMs: 5000, cacheScope: "private"}` (agent roots from the grant; operator seam lists `/`; unknown agent lists none). `resources/templates/list` returns one template **`codex://node/{path}`** (`name: codex-node`, description lists `@value|@type|@value_type|@meta|@origin|@prev|@history`); §17.5's facet suffix is `@<facet>`, not a query parameter, so the RFC 6570 template is recorded as `codex://node/{path}` rather than `{?facet}`. List/templates results also carry `ttlMs: 5000`, `cacheScope: "private"`.
- **`resources/read`**: parses `codex://node/<percent-encoded cell path>` and optional `@<facet>` (facet validated against the T126 `RESOLVE_FACETS` list; default `@value`); percent-decoding is strict (bad `%` escape, non-UTF-8, NUL, unknown facet, wrong scheme → `E_VALIDATION`). Grant check is the T128 symlink-safe `ensure_read` (inside roots or `fn.*`; else `E_GRANT_DENIED`), then graph resolve (`E_NOT_FOUND` for unknown paths). Replies `{contents: [{uri: <requested URI>, mimeType: "application/json", text: <resolve object JSON>}]}`; the JSON body is the same object `resolve` returns with `facets` for the requested facet and its `ttlMs`/`cacheScope`. The MCP read result itself also has top-level `ttlMs` (env 0, config/shell 1000, fs/listing 5000) and `cacheScope` (`private` under `$HOME`; public only for fs outside home per T126). Errors are JSON-RPC errors with the §17.3 code in `error.message` (prefix `E_*:`) and `error.data.{code,message,hint}`; not-found uses the resource-not-found code (rmcp remaps to invalid params for 2026-07-28, data keeps `E_NOT_FOUND`).
- **Audit**: resource reads **are audited** (consistent with `resolve`): every `read_resource_identity` attempt appends the T128 line with `op = "resources/read"`, `agent`, `path = <decoded cell path>` (`null` for root or unparseable URI), `result = ok|error`, `code`, `duration_ms`; `resources/list`, `templates/list` and `subscriptions/listen` are not audited (reads of metadata; no graph/fs node read). The public `Server::read_resource_as(uri, token)` seam mirrors `call_as` for in-process use and returns the read-result shape or the error envelope.
- **Tests**: 7 new tests — 2 unit tests in `resources.rs` (percent round-trip with spaces/quotes/`@`, malformed URIs), 2 in `crates/codex-mcp/tests/resources.rs` (value/meta/root JSON + audit verify; grant/outside/unknown/missing/bad-URI/facet/non-UTF-8 + audit error codes), 3 in `crates/codex-cli/tests/mcp_cli.rs` (stdio resources/list + templates + read + `@meta` + `codex audit --verify`; subscription ack → file mutation → `notifications/resources/updated` within 2 s, no-op rewrite emits nothing, cancellation ends cleanly, TTL expiry ends with final result; 17th handle refused `E_VALIDATION`). `cargo fmt --all -- --check` clean, `cargo clippy --workspace --all-targets -- -D warnings` clean, `cargo test --workspace` **700 passed / 0 failed** (693 prior unchanged + 7 new). The one-off `codex-index::planted_secret_is_not_searchable_or_stored` failure did **not** recur in this run. No `unsafe`, no literal secret-shaped strings, no `unwrap`/`expect` in new library code. Docs `build.py`/`check.py` results recorded in the commit log / below (no spec or record files edited; baseline `Q01` remains).
- **Commit**: `feat(mcp): add node resources and subscriptions (T131)`; push `origin main` remains blocked by the unattended remote-write guard and is reported to the user.
