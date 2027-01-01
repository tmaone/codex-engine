# MOUNT-SOURCES-RESULTS — the mountable sources: `graph` (the control filesystem), `sessions`, `seed`, `models`, `claims`; `MountSpec` (T196 / ORD-192)

Date: 2027-01-01 · Order: ORD-192 (T196) · Record: D339 · Exit: `tests/MOUNT-SOURCES-EXIT.md`
Host: macOS 27.3.1 arm64 (Apple M1), rustc 1.101.0; FUSE-T 1.2.9 installed.

## What landed

1. **`MountSpec`** (`crates/codex-vfs/src/spec.rs`) — a mount declared as data:
   `{source, alias, prefix, read_only, grant, mountpoint?, audit_tag}`. `MountSpec::new(source,
   alias)` (read-only, grant `read`), `.writable()` (grant `codex-set`), `validate()` (known
   source, alias without `/`, a read-only source never writable), `fsname()` → `codex:<source>`,
   `volname()` → `codex <source>`, `to_json()` / `from_json()` (sorted keys, the round-trip
   record). The spec book is `<state>/mountd/specs.json` (`specs_path`, `load_specs`,
   `save_spec` — replaced by `source:alias:prefix` key, sorted). Every `codex mount --source …`
   records its spec there; the mount record and `mount status --json` carry it.
2. **The `graph` source — the control filesystem** (`crates/codex-vfs/src/graph.rs`,
   `GraphSource`): the machine graph (`codex_graph::Graph::host()`) as a directory tree. The
   volume is rooted at a domain (`--domain env`) or at the whole graph (the root lists the
   domains). A container cell is a directory; **every** cell carries four facet files —
   `<name>@value` (the value as JSON: a string quoted, a list/map its JSON form — the §7.2
   literal `codex set` reads), `<name>@type`, `<name>@kind`, `<name>@desc`. Names are the cell
   segments with `%`, `/`, `@` percent-encoded (`%25`, `%2F`, `%40`).
3. **The write path is the gate** (`crates/codex-vfs/src/gate.rs` + the source's rw mode):
   read-only by default (`--ro`); `--rw` opts into the gate-written path. A write to a
   `<name>@value` file is buffered and, on `flush`, runs **`codex set <cell> = <value>`** —
   `codex_write::plan_write` (the §24.8 refusals, W1–W7) then `codex_write::commit_plan` (the
   lock, the snapshot, the epoch, the history line whose agent is `codex-mountd[<audit_tag>]`,
   one re-plan on the §9.4 `E_CONFLICT`). Nothing writes a file directly. Error mapping: a
   value that does not parse → `EINVAL`; a gate refusal (`E_GRANT_DENIED`, `E_NOT_WRITABLE`,
   `E_MANAGED`, `E_FORBIDDEN`, `E_NEEDS_ELEVATION`, …) → `EACCES`; a cell that is not a
   `codex set` address, a facet other than `@value`, or any write on a read-only volume →
   `EROFS`; a new key the gate will not create → the gate's own `E_NOT_FOUND`.
4. **The four read-only sources** — each a `codex-vfs` source over the existing store, served
   from a `RoTree` (`crates/codex-vfs/src/ro.rs`: a snapshot tree whose leaves are in-memory
   bytes or a backing file read on demand — a 36 GB model store is never loaded; every mutation
   is `EROFS`):
   - `sessions` (`src/sessions.rs`) — the session root's journals, one file per session
     (`<id>.session`, the card as the first line), listed through `codex_journal::catalog`;
   - `seed` (`src/seed.rs`) — the embedded seed pack: `version` (SHA-256), `built`, `refreshed`,
     `types.json` (the merged records by MIME), `rules.json` (magic rules + counts);
   - `models` (`src/models.rs`) — a model store with a provenance JSON beside each weight
     (`<file>.provenance.json`: `{name, path, store, size, mtime, sha256}`, `sha256` from a
     `<file>.sha256` sidecar when the store ships one — the mount never hashes a weight);
     hidden files and `.sha256` sidecars are not listed as weights;
   - `claims` (`src/claims.rs`) — the claim ledger's JSONL shards (`<source_id>/<release>.jsonl`)
     mirrored read-only; the SQLite index (`claims.db*`) is not presented.
5. **The capability model** — `Capabilities::source()` (= `share()`): no xattr, no symlinks, no
   locks, no notifications, case-sensitive, no directory renames; `RoTree` and `GraphSource`
   report it through `Volume::capabilities()`, and an absent xattr answers `E_UNSUPPORTED`.
6. **`codex-mountd`** opens the new sources (`open_source_default`): `Source::{Graph { domain,
   read_only, audit_tag }, Sessions { root }, Seed, Models { root }, Claims { root }}` (serde
   defaulted, so an old `volumes.json` still loads); roots: an explicit `--root`, else
   `CODEX_SESSION_DIR` / `CODEX_MODEL_DIR` / `CODEX_CLAIMS_DIR`; sessions default to
   `<state>/sessions`.
7. **The conformance suite grew the read-only leg** (`codex_vfs::conformance::run_read_only`):
   root is a directory; a named file reads back its bytes (getattr size, read, offset slice, EOF,
   lookup); its directory lists it; the error taxonomy (missing → `NotFound`, readdir of a file →
   `NotDir`, read of a directory → `IsDir`, path escape → `Invalid`); **every** mutation
   (`create`, `write`, `flush`, `truncate`, `mkdir`, `rmdir`, `unlink`, `rename`) is `EROFS`;
   xattr is `E_UNSUPPORTED`; `statfs` returns positive counts. Run green against `seed`,
   `models`, `claims`, `sessions` and the read-only `graph` view.
8. **`codex mount --source <name>`** (`crates/codex-cli/src/mount_cmd.rs::run_mount_source`):
   `--source graph|sessions|seed|models|claims`, `--domain <d>` (graph), `--root <dir>`
   (models/claims/sessions), `--rw` (graph only; `--rw` and `--ro` are exclusive). The volume
   name, `fsname` and `volname` carry the source (`codex:graph`, `codex:sessions`, …); the
   plan carries no `--node`/`--addr` for a local source (`MountPlan.source`, `fsname`, `volname`,
   `read_only`); the mount record and `mount status --json` list `source`, `prefix`, `read_only`
   and the capability set per volume and per mount.
9. **`addr.rs` and `literal.rs` moved from `codex-cli` to `codex-vfs`** — the `codex set`
   address resolver and the §7.2 literal parser are one implementation now: the mount's write
   path and the CLI's `codex set` parse and resolve identically. `crates/codex-cli/src/addr.rs`
   and `literal.rs` are re-export shims (`pub(crate) use codex_vfs::addr::…`, `…::literal::
   parse_value`); `write.rs` is unchanged.

## Honest notes

- **The writable view is the `config` domain.** A `codex set` address is
  `config."<file>".<path>` (or a `shell.fish.*` view); of the graph's domains, only `config`
  carries cells of that form — `config."<file>".<path>` *is* the address, so a `graph --domain
  config --rw` mount writes exactly what `codex set` writes. The graph's `shell` domain has
  cells `shell.config.<part>` (not `shell.fish.config.<path>`), which is not a set address, so a
  write there is `EROFS` as it is on every other domain (`env`, `sys`, `fs`, …): the mount
  never invents an address.
- **`readdir` lists only what the graph's `children()` enumerates.** `env`, `fs`, `sys`, `bin`,
  `ctx`, `comp` list; the `config` domain enumerates no files and `shell.fish.*` resolves on
  demand but lists nothing. The source therefore resolves by name directly (the names as key
  segments) before falling back to the listing walk, and a one-segment directory under the
  `config` domain is treated as the file segment directory (so `/…%2Fconfig.fish/GREETING@value`
  is reachable, though `ls` of the volume root is empty).
- **Fish key creation is the gate's own refusal** (`E_NOT_FOUND: creation is not supported in
  M1`): the mount surfaces it unchanged; nothing bypasses the gate.
- **The FUSE-T NFS front-end pads reads to the previously cached size**, so reading a value file
  back after a shorter write can carry a trailing NUL. The bytes the gate committed are right
  (the file on disk and the graph's value are right); the padding is the NFS front-end's.
- **`MountSpec` lives in the mount config** (`<state>/mountd/specs.json`) — a `mounts.<alias>`
  graph domain was not added: `codex-graph` is outside this order's allowed paths.
- **The runtime dir is still `/tmp/codex-mountd-<hash>`** (T195); the spec's "runtime dir
  canonical, not `/tmp`" note (commit 6883986) lands with a later order.

## Tests

- `codex-vfs` unit: `spec` (3: round-trip + fsname/volname, validation, the spec book),
  `graph` (2: segment encode/decode, the env view read-only + the domain list), `ro` (1: the
  tree reads, lists, refuses every mutation), `models` (1), `claims` (1), `seed` (1), `sessions`
  (1), `gate` (1: only shell/config addresses are set addresses), plus the `addr` and `literal`
  suites that moved with their modules.
- `codex-vfs` integration: `tests/sources.rs` (6: the read-only conformance suite over seed,
  models, claims, sessions and the graph view; the shared capability declaration),
  `tests/graph_write.rs` (1: a graph write is `codex set` + the audit tag in the history line,
  `EINVAL` on a bare word, `EROFS` on a facet / a non-set cell / a read-only volume, a new key
  is the gate's `E_NOT_FOUND`), `tests/conformance.rs` (5, unchanged).
- `codex-cli` integration: `tests/mount_sources.rs` (2: the read-only sources mounted live and
  `ls`/`cat`-checked against their stores, status lists 4 volumes with source + capabilities and
  a clean unmount; the graph mount reads `PATH@value`/`PATH@kind`, the `config --rw` mount
  writes `GREETING@value` through the gate into the fish file, the history carries
  `codex-mountd[mount:graph]`, the spec book round-trips). Skips on a host without FUSE-T.
- `codex-mountd`: 3 (unchanged; the new sources are opened through `open_source_default`).

**Sign-off (2026-12-31).** Verified by the researcher after the continuation: fmt clean, clippy
`-D warnings` clean, `cargo test --workspace --no-fail-fast` **1342 passed / 0 failed** (1322 +
20 net), no mount left behind, `tests/MOUNT-SOURCES-EXIT.md` rows 1–5 PASS. A small nit recorded
for a later pass: one live test leaves its `codex-mountd serve` running after the suite (the
researcher killed pid 24160, temp state dir `…/T/.tmpJkQsCZ/bob/state`) — the test cleanup should
stop the daemon. Commit `4e9babf` (edition rebuilt in the follow-up commit). Closed; next is
ORD-193 (the macOS adapter bake-off).
