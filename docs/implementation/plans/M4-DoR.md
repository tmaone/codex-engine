# M4 — Agent surface: Definition of Ready

**Milestone:** M4 (Annex D, Ring 1 — closes the M0–M4 chain; M8.5 remains) · **Weeks:** 2 · **Closes:** R19, R21, G2 · **Depends on:** M0, M1, M1.5, M2 (all closed) · **Spec:** §17.1–17.5 (MCP surface, envelope, pagination, resources/subscriptions), §19.2 (agent identity and grants), §19.6 (audit, hash chain), §24 (write gate), §25.1 (cards), §29.1 (one binary: `codex mcp`) · **Orders:** ORD-126 … ORD-132 (T126–T132)

## 1. Outcome

`codex mcp` is a stdio MCP bridge (no new binary — a subcommand of the one `codex`, §29.1) speaking
MCP **2026-07-28** (no handshake, no session, client capabilities in `_meta`): tools `resolve`,
`children`, `recall`, `mutate`, `exec`, `status`, `jobs`; every result is `structuredContent` with
an `outputSchema` and a text mirror; errors carry the §17.3 envelope. Identity is `(uid, token)`
from `~/.config/codex/agents/<id>.toml` (default deny; a first-time client is refused naming the
file to create); writes pass the M1/M1.5 gate and need a one-shot **confirm token** when
`confirm = outside_roots|always`; every attempt lands in the hash-chained `state/audit.jsonl`
(`codex audit --since --path`, `--verify`). `--read-only` (or `write = false`) removes `mutate`
and `exec`. Subscriptions stream `codex://node/<path>` changes.

## 2. Decisions fixed before the build

- **D1 crate** — `codex-mcp` (lib: tool handlers, grants, confirm tokens, audit, subscriptions);
  `codex-cli` gains the `codex mcp [--read-only] [--agent <id>]` subcommand. Protocol layer:
  `rmcp = 3.17.1` if it implements the 2026-07-28 stateless revision, else a thin JSON-RPC stdio
  loop over `tools/list`, `tools/call`, `resources/read`, `subscriptions/listen` — record the
  choice in the RESULT with the rmcp version/support check.
- **D2 protocol** — 2026-07-28: no initialize handshake, no session id, capabilities per request
  in `_meta`; `outputSchema` + `structuredContent` + `content[0].text` mirror on every tool;
  error results `isError: true` with `{code, message, hint?}` (the §17.3 codes, `E_*`).
- **D3 tools** — exactly §17.2: `resolve(path, facets?=["@value"], depth?=0)`, `children(path,
  kinds?, cursor?, limit?=200)`, `recall(intent, scope?, limit?=8, mode?="auto")`, `mutate(path,
  op∈{set,append,remove,rollback}, value?, expect_hash?, dry_run?=false, confirm_token?)`,
  `exec(binary, argv?=[], stdin_path?, timeout_ms?=10000)`, `status()`, `jobs(op∈{list,run},
  name?)` — `jobs run` is M6 (returns `E_UNSUPPORTED` until then), `jobs list` reads job nodes if
  any exist (empty in M4). Annotations per §17.2 (readOnly/idempotent vs destructiveHint true).
- **D4 agent identity & grants** — `~/.config/codex/agents/<id>.toml`: `id`, `token_file` (0600,
  32-byte token), `roots = [...]`, `write`, `exec = { allow = [...], max_output, timeout_ms }`,
  `network = false`, `confirm = never|outside_roots|always`. Identity = `(kernel uid of the peer,
  token)` — never `clientInfo.name`. Unknown agent: `write=false, exec=false, network=false`,
  roots none → refusal naming the file to create. Write inside roots allowed; outside →
  `E_GRANT_DENIED` (or a confirmation request when `confirm = outside_roots|always`).
- **D5 confirm tokens** — `mutate` dry-run returns the diff and a `confirm_token` bound to
  `(agent_id, path, base_hash, patch_hash, expiry ≤ 10 min)`, one-shot, consumed on use; the
  client retries with the token and a different JSON-RPC id (stateless retry); a client that
  cannot be asked gets `E_NEEDS_CONFIRM` and nothing changes. `confirm_token` is never accepted
  without `dry_run` having produced it.
- **D6 audit** — append-only `state/audit.jsonl` (0700 dir, 0600 file), one line per attempt:
  `{ts, agent, op, path, base_hash, new_hash, result, code, duration_ms, warnings, prev_hash}`;
  `prev_hash` = BLAKE3 chain (genesis `null`); rotate at 16 MB keep 5; `codex audit [--since] [--path]
  [--json] [--verify]`. Every MCP call that touches the graph or the filesystem writes a line.
- **D7 pagination** — `children` returns `{items, next_cursor?, truncated, total?}`; cursor =
  opaque base64 of per-directory `(path, last_key, (dev, ino, mtime, listing_hash))`;
  `E_STALE_CURSOR` only when that directory changed (not the global epoch).
- **D8 exec** — argv only, binary from the grant allowlist (`E_GRANT_DENIED` otherwise), never a
  shell; `timeout_ms` default 10 000, capped by the grant; stdout capped (grant `max_output`,
  default 1 MiB) → `E_TOO_LARGE`; non-zero exit → error value with status + stderr tail;
  `stdin_path` read from disk (within roots) if given.
- **D9 reads** — `resolve`/`children`/`recall`/`status` return `ttlMs` and `cacheScope` per §17.5
  (`env.*` 0, config 1000, listings 5000, search 5000, package metadata 3 600 000; `private` under
  `$HOME`, `public` for package metadata). Subscriptions: `subscriptions/listen` with
  `resourceSubscriptions` on `codex://node/<percent-encoded path>`; change events from a watcher
  (or a compare-on-poll fallback — record which); 16 handles/client, 30 s TTL.
- **D10 exit harness** — a scripted MCP client test (in-process or spawned stdio) driving the
  Annex D exit: `resolve`, `recall`, `mutate` (dry-run → confirm → commit) on a fish PATH in a
  temp HOME; a write outside the grant → `E_GRANT_DENIED`; audit verify passes.

## 3. Tasks (kanban `codex-engine`, ORD-126 … ORD-132)

| task | order | scope |
|---|---|---|
| T126 | ORD-126 | `codex-mcp` crate + `codex mcp` stdio bridge (2026-07-28); tool registry + `resolve`, `children`, `status`; `--read-only`; error envelope; pagination (§17.4) |
| T127 | ORD-127 | `recall` tool over `codex-index` (cards, never a bare string; `intent/scope/limit/mode`; semantic mode refused until M3) |
| T128 | ORD-128 | agent identity + grants file (`~/.config/codex/agents/*.toml`), evaluation, default deny, `E_GRANT_DENIED`, `--read-only` removal of `mutate`/`exec`, audit JSONL + `codex audit` |
| T129 | ORD-129 | `mutate` through the gate (`set/append/remove/rollback`), dry-run diff + `confirm_token`, one-shot + stateless retry, `E_NEEDS_CONFIRM`, `expect_hash` → `E_CONFLICT` |
| T130 | ORD-130 | `exec` (allowlist, argv, timeout, caps) + `jobs list` + `status` fields (epoch, uptime, index lag, semantic coverage null, model state none, queue depth) |
| T131 | ORD-131 | resources `codex://node/<path>` + `subscriptions/listen`; `ttlMs`/`cacheScope` |
| T132 | ORD-132 | end-to-end harness (D10) + `tests/M4-EXIT.md` |

## 4. Exit criteria (Annex D M4, binary)

1. A Hermes-Agent-style client can `resolve`, `recall` and `mutate` a fish path end-to-end with
   one call each (the mutate with the confirm-token round trip when required).
2. A write outside the grant is refused with `E_GRANT_DENIED` (and changed nothing).
3. `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test
   --workspace` green; docs check; `tests/M4-EXIT.md`; one binary (`codex mcp`, no new binary);
   no `unsafe`; no literal secret-shaped strings.

## 5. Out of scope (M4)

`jobs run`/schedules (M6), semantic recall (M3), the TUI, `codex-elevated`/sudo path (§19.7, M6),
network peers as agents (§37.4, M9.0), `/logs`, multi-user sessions (§19.9).
