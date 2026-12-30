---
id: "D288"
type: "dec"
title: "`env.*` excludes OS/framework runtime-internal variables (`__CF*` on macOS) via `codex_proto::is_runtime_env_key` so the env domain stays a function of what the user set; `codex-pkg` default-manager tests are platform-aware instead of assuming macOS/Brew"
status: "agreed"
defined_in: "7.5"
reason: "CI red after M8.0 (chrono pulled CoreFoundation in, adding __CF_USER_TEXT_ENCODING)"
refs: ["7.5", "13.9", "14.7"]
---

CoreFoundation injects `__CF_USER_TEXT_ENCODING` into a process environment when any CF call
runs (chrono's timezone lookup does on macOS), which made the exact-env golden tests and the
index fixture tests host-dependent. The env snapshot filters `__CF*` at the boundary in
`codex-graph::host`, `codex-index::simple` and `codex-cli::index_cmd`; the predicate lives in
`codex-proto::is_runtime_env_key`. The pkg `pkg.default` tests now assert the platform's own
manager instead of macOS/brew.
