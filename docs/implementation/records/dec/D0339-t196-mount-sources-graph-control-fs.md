---
id: "D339"
type: "dec"
title: "T196 (ORD-192) the mountable sources — the `graph` control filesystem (`<name>@value|@type|@kind|@desc`, a `--rw` write is `codex set` through the write gate and the audit), the read-only sources `sessions`/`seed`/`models`/`claims` over a `RoTree`, `MountSpec` and the spec book, the read-only conformance leg; `addr.rs`/`literal.rs` moved to `codex-vfs`"
status: "agreed"
defined_in: "37.7 remote filesystem access; 37.9 the network-resident home; 2-R100 §13.2 the unlocks (the sources), §13.5 roadmap"
reason: "ORD-192 (T196) delivered; tests/MOUNT-SOURCES-EXIT.md; results docs/implementation/plans/MOUNT-SOURCES-RESULTS.md"
refs: ["37.7", "37.9", "2-R100"]
---

ORD-192 delivered; `tests/MOUNT-SOURCES-EXIT.md` is the acceptance record, the account is
`docs/implementation/plans/MOUNT-SOURCES-RESULTS.md`.

1. **`MountSpec` is data** (`codex-vfs::spec`): `{source, alias, prefix, read_only, grant,
   mountpoint?, audit_tag}`; read-only by default, `.writable()` = grant `codex-set`; `fsname()`
   = `codex:<source>`, `volname()` = `codex <source>`; `to_json`/`from_json` round-trip; the
   spec book `<state>/mountd/specs.json` is keyed `source:alias:prefix`, sorted, replaced in
   place. `codex mount --source …` records its spec; the mount record and `mount status --json`
   carry it.
2. **The `graph` source is the control filesystem** (`codex-vfs::graph`): the host graph as a
   tree rooted at a domain (or the whole graph, whose root lists the domains). Containers are
   directories; every cell has four facet files, `<name>@value` (JSON, the §7.2 literal form),
   `@type`, `@kind`, `@desc`. Names are percent-encoded (`%`→`%25`, `/`→`%2F`, `@`→`%40`) so a
   config file segment is one directory name and the `@facet` suffix is unambiguous. Lookups go
   by name first (direct key segments — the way the graph spells a cell), then the graph's
   `children()` walk, so a level the graph does not enumerate (`config` files, `shell.fish.*`)
   still resolves on demand.
3. **The write path is the gate, not a side door** (`codex-vfs::gate::set_cell`): a `--rw`
   `@value` write buffers and on `flush` runs `plan_write` (the §24.8 refusals, W1–W7) then
   `commit_plan` (lock, snapshot, epoch, the history line with agent `codex-mountd[<audit_tag>]`,
   one re-plan on `E_CONFLICT`) — the same code `codex set` runs. Jumps: unparsable literal →
   `EINVAL`; gate refusal → `EACCES`; a non-set address, a facet other than `@value`, or a
   read-only volume → `EROFS`; a new key the gate refuses in fish → the gate's `E_NOT_FOUND`.
   The graph is read-only by default (`--ro`); only `--rw` opens the gate path.
4. **Which domain is writable is a fact of the graph, not a choice**: a `codex set` address is
   `config."<file>".<path>` (or a `shell.fish.*` view) and the graph's `config` domain carries
   exactly those cells; `shell.config.<part>` is not a set address and no domain cell is
   invented — every other domain (and `shell`) is `EROFS`.
5. **The read-only sources** are `RoTree`-backed (`codex-vfs::ro`): a metadata snapshot whose
   leaves are in-memory bytes or a backing file read on demand; every mutation is `EROFS`.
   `sessions` (one `<id>.session` per journal, the card as the first line, listed through
   `codex_journal::catalog`), `seed` (`version`, `built`, `refreshed`, `types.json`,
   `rules.json` from the embedded seed), `models` (the store's files plus a
   `<file>.provenance.json` beside each weight: name, path, store, size, mtime, sha256 from a
   sidecar when present — never hashed at mount time), `claims` (the `data/claims/<source>/<rel>
   *.jsonl` shards; the SQLite index is not presented).
6. **Capabilities**: `Capabilities::source()` (= `share()`: no xattr, symlinks, locks or
   notifications; case-sensitive; no directory renames); `run_read_only` asserts `E_UNSUPPORTED`
   for xattr and `EROFS` for every mutation.
7. **`codex-mountd`** opens the new `Source` variants (`Graph { domain, read_only, audit_tag }`,
   `Sessions { root }`, `Seed`, `Models { root }`, `Claims { root }`), roots from `--root` or
   `CODEX_SESSION_DIR` / `CODEX_MODEL_DIR` / `CODEX_CLAIMS_DIR` (sessions default
   `<state>/sessions`); the variants are serde-defaulted, old `volumes.json` still loads.
8. **`addr.rs` and `literal.rs` moved from `codex-cli` to `codex-vfs`** (the CLI keeps
   re-export shims): one address resolver and one §7.2 literal parser serve both `codex set` and
   the mount's write path — the mount cannot drift from the gate.
9. **Carried / recorded**: the `mounts.<alias>` graph domain (needs `codex-graph`, outside the
   allowed paths); the runtime dir is still `/tmp/codex-mountd-<hash>` (the spec's canonical
   runtime dir note, commit 6883986, lands with a later order); the FUSE-T NFS front-end pads
   reads to the cached size after a shorter write; fish key creation stays the gate's
   `E_NOT_FOUND` (M1).
