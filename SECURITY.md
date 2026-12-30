# Security policy

## Reporting a vulnerability

Please do not open a public issue for a security problem. Use GitHub's **private vulnerability
reporting**: the repository's **Security** tab → *Report a vulnerability* (this opens a private
advisory visible only to the maintainer and you). We aim to acknowledge within a few days and to
publish an advisory once a fix is released.

## Scope notes

Codex Engine is pre-alpha and the code that touches a machine's files lives in `crates/codex-write`
(the write gate and committer) and `crates/codex-formats` (the file adapters). Anything that lets a
write escape the resolved path, bypass the §24.2 gate, corrupt a file outside the planned range, or
leave a lock/temp file behind is in scope.

`data/` and local state directories (`~/.local/state/codex`, `CODEX_STATE_DIR`) are never part of a
report sample — snapshots can contain file contents.
