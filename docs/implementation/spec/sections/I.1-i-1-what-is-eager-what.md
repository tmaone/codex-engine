### I.1 What is eager, what is lazy, what is background

| Phase | Work | Budget |
|---|---|---|
| **Boot (eager)** | read env, `$PATH` entries, directory listings of mount roots, `/etc/shells`, `$SHELL` | ≤ 50 ms; never parse a file, never spawn a manager |
| **On touch (lazy)** | adapter parse of one file; a facet that needs the parse; `--help`/man one-liner for one binary | single-digit ms to ~50 ms |
| **Background** | package metadata scan; index build; embedding of the priority queue; stat-cache refresh | must not block a read; yields to foreground |

The transcript's shortest summary of this is "lazy load lots of things … captured by default upon
program initiation" (T3/T5) — the resolution is: the *skeleton* is default and eager, the *content*
is not.
