---
id: "D255"
type: "dec"
title: "M4 exec (allowlist literal, PATH-resolved, argv-only never a shell, stdin_path in roots, timeout = min(arg, grant), E_TIMEOUT / E_TOO_LARGE / E_EXEC_FAILED, result {status, stdout, stderr_tail, duration_ms}) ; jobs list reads jobs.* children (empty), jobs run E_UNSUPPORTED (M6); status fields final"
status: "agreed"
defined_in: "§17.2"
reason: "M4-RESULTS.md (ORD-130)"
refs: ["17.2", "19.2", "8.7"]
---

`exec` is listed only when not `--read-only`, `write = true` and a non-empty `exec.allow`. Allowlist entries are compared as literal strings: a bare name resolves on `PATH` (first executable), absolute entries allowed as written, `../` and other traversal refused; not listed → `E_GRANT_DENIED` naming the binary and the grant file. Run: `Command::new(resolved).args(argv)` — argv vector only, never a shell, no glob or `$()` expansion; env inherited; stdin `Stdio::null()` unless `stdin_path` (absolute, `~/` expanded, inside roots by the §19.3 containment else `E_GRANT_DENIED`; missing `E_NOT_FOUND`). `timeout_ms` default = grant's (10 000), effective `min(argument, grant)`; on timeout kill and `E_TIMEOUT {timed_out: true, status: null, stdout partial, stderr_tail}`; stdout cap = grant `max_output` (default 1 MiB) → `E_TOO_LARGE`; non-zero exit → custom code `E_EXEC_FAILED` (string in the MCP structured error, not added to `codex-proto`) with `{status, stdout, stderr_tail}`; stderr tail kept (recorded size). Result: `{status, stdout, stderr_tail, binary, argv, duration_ms, ttlMs: 0, cacheScope: "private"}` + text mirror; audit line `op = "exec"`, `path = binary`. `jobs` `list` maps `graph.children(jobs)` to `{name, schedule: null, last_run: null}` (`[]` when empty); `jobs run` → `E_UNSUPPORTED` ("M6"). `status` keeps T126's shape; `epoch` is the recorded state epoch; `lag_s` from the index `meta.json` built_at.