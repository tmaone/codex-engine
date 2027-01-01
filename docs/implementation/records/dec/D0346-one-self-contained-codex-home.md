---
id: "D346"
type: "dec"
title: "One self-contained codex home (`~/.codex`, `CODEX_HOME`) replaces the per-kind XDG/Library directories; the runtime (sockets, locks) lives in the canonical runtime dir (`/run/codex`, `/var/run/codex`; per-user `$XDG_RUNTIME_DIR/codex`, `$TMPDIR/codex` — not `/tmp`) and the machine cache is a separate read-only root"
status: "agreed"
defined_in: "6.3 where state lives"
reason: "Owner direction 2026-12-31: state scattered across ~/.config, ~/.local/state, ~/.local/share and ~/Library/Caches is awkward to back up, clean and reason about; one home makes backup one rsync and reset one rm -rf; the machine cache stays explicit and the runtime socket stays in the OS temp dir"
refs: ["6.3", "6.2", "18.2", "2-R101"]
---

The owner's direction (2026-12-31): codex keeps a user's state in **one self-contained directory**
— `~/.codex` by default, `CODEX_HOME` to move it — instead of the per-kind convention
(`~/.config/codex`, `~/.local/state/codex`, `~/.local/share/codex`, `~/Library/Caches/codex`,
`$XDG_*`). Reasons: a backup is one directory; a clean-up is one directory; caches the OS may
purge (`~/Library/Caches`) must not hold the expensive rebuildable data (models, embeddings) nor
the irreplaceable (graph, claims, captures); and the tree is the app's own store — it matches the
"one thing, all its surfaces" principle.

Two stated exceptions (not accidents): the runtime directory (daemon/mount socket, locks) is the
**canonical** one — `/run/codex/` on Linux, `/var/run/codex/` on macOS for the system scope;
`$XDG_RUNTIME_DIR/codex/` / `$TMPDIR/codex/` per user — chosen short because `sun_path` is capped
at 104 bytes; the read-only **machine cache**
shared across users' daemons is a separate system path (populated by install / `codex seed-sync`),
and a project's `.codex/` (`.secrets` vault, project config) stays project-local.

The legacy XDG trees are read for migration only (`codex home migrate` copies and verifies, then
optionally prunes; never a silent move). `CODEX_STATE_DIR` stays an alias of `CODEX_HOME` for a
deprecation window.

§6.3 is rewritten to this tree; the code paths follow in ORD-199 (T203).
