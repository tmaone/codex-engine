### Mutation and history

| ID | The specification commits to | Status |
|---|---|---|
| R6 [P0] | A write resolves the specific block — a `set -gx PATH` statement, a `function` body, a TOML key, a plist key — replaces only that byte range, and leaves comments, whitespace and ordering untouched | binding T3 |
| R7 [P0] | Lazy loading of large config corpora (`/etc`, `~/.config`, `/usr/local/etc`, `/opt/homebrew/etc`) — nothing parsed before traversal | binding T3 |
| R8 [P0] | Reads are synchronous. A write is acknowledged before it is on disk (≤ 5 ms) and commits within a bounded delay (§24.7). After acknowledgement the writing client reads its own write | binding T4 |
| R9 [P1] | `@prev` returns the previous value of a cell (a ring of depth 8 in memory, spilled to the history file); `rollback` restores a value. Rollback is *re-application*, not byte reversion (D20) | binding T4 |
| R12 [P1] | Adding a binary to `$PATH` makes it addressable with no code. Adding a format means adding one adapter implementing the trait in §7.3; nothing else changes | binding T4 |
| R28 [P0] | The expression surface is the cell-path grammar plus the language of §8. (v0.1's "fixed verb set, no control flow" is superseded by R31 / D23) | binding T4, adopted shape |
