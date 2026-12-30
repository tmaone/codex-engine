---
id: "D273"
type: "dec"
title: "Session context: <state>/session.json (0700/0600, atomic), history cap 200 newest-first {path, ts, via ∈ cd|pushd|import|get}; ctx domain (cwd, loc, prev, stack, aliases with @scope session|user and @by, imports, history @count); verbs cd/pushd/popd/import/context; resolution order alias → loc-relative → unique prefix → E_AMBIGUOUS; Round-14 asserted"
status: "agreed"
defined_in: "§7.10"
reason: "M2.5-RESULTS.md (ORD-135)"
refs: ["7.10", "7.5"]
---

The session store lives under the `codex-write` state dir (`CODEX_STATE_DIR` / XDG / platform
default); 200-entry history, `ts` RFC 3339 UTC, `via` vocabulary `cd|pushd|import|get`. User
aliases are read from `<config_home>/config.toml` table `[aliases]` as `name = "<cell path>"`
strings. `codex cd` sets `loc` only for a root-domain location and `cwd`+`loc` for an fs path;
`cd -` uses `prev`; `popd` on empty is an error. `get.rs` resolves an unrooted argument in the
§7.10 order (alias; loc-relative; unique prefix; `E_AMBIGUOUS` with candidates); history never
changes a binding. Scripts (`codex run`) never see the session; unbound → `E_UNBOUND_IDENT`
(Round-14). `Host.uid` supplies `@by`.