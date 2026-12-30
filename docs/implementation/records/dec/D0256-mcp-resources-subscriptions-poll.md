---
id: "D256"
type: "dec"
title: "M4 resources and subscriptions: codex://node/<percent-encoded path>[@facet] (strict decode, read grant, audited), resources/list virtual root + one per readable root, template codex://node/{path}; subscriptions/listen with compare-on-poll 250 ms (no notify dep), changed-only notifications/resources/updated, 30 s TTL, 16 handles"
status: "agreed"
defined_in: "§17.5"
reason: "M4-RESULTS.md (ORD-131)"
refs: ["17.5", "17.4"]
---

`resources/list` = the virtual root `codex://node/` (name `codex-root`) and one resource per readable filesystem root; `resources/templates/list` = `codex://node/{path}`. `resources/read` parses `codex://node/<percent-encoded cell path>` plus optional `@<facet>` (same facet list as `resolve`; default `@value`), strict percent-decoding, the T128 read grant (roots or `fn.*`, else `E_GRANT_DENIED`), returns `{contents: [{uri, mimeType: "application/json", text: <node JSON with ttlMs/cacheScope>}]}`; unknown path `E_NOT_FOUND`, bad URI `E_VALIDATION`. Every resource read is audited (`op = "resources/read"`, decoded cell path). `subscriptions/listen` accepts `resourceSubscriptions`; change detection is **compare-on-poll at 250 ms** (no `notify` dependency; only tokio `time` added), with pre-ack baselines; only real changes (canonical value/hash differs) emit `notifications/resources/updated` with `params {uri: <subscribed URI verbatim>}`; each stream lives 30 000 ms (§17.4; `CODEX_MCP_SUBSCRIPTION_TTL_MS` override), 16 handles per client (`E_VALIDATION` beyond).