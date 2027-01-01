# MOUNT-SOURCES-EXIT — the mountable sources: `graph`, `sessions`, `seed`, `models`, `claims`; `MountSpec` (T196 / ORD-192)

Date: 2027-01-01 · Order: ORD-192 (T196) · Record: D0339 ·
Results: `docs/implementation/plans/MOUNT-SOURCES-RESULTS.md` ·
Host: macOS 27.3.1 arm64 (Apple M1), rustc 1.101.0; FUSE-T 1.2.9 installed.

## Acceptance rows

| # | Criterion | Verdict | Evidence |
|---|---|---|---|
| 1 | `codex mount --source graph --domain <d> --mountpoint <dir>` mounts a graph view; reading a value file returns the cell's value; writing a value file changes the cell through the gate and the audit (and a refused write fails); a read-only facet write is `EROFS` | **PASS** | § Live evidence: `codex mount --source graph --domain config --rw` (record `fsname codex:graph`, `read_only false`, `options` carry `source=graph`, `rw=codex-set`); `cat …/%2F…%2Fcodex.fish/GREETING@value` → `["old"]`; writing `["new"]` rewrote the file to `set -gx GREETING new`; the history line is the gate's (`"agent":"codex-mountd[mount:graph]"`, `"op":"set"`, `"epoch":1`); read-back `["new"]`. The read-only default (`--domain env`) reads `PATH@value` (JSON), `PATH@kind` = `env`, `PATH@type`. Refusals at the volume (`tests/graph_write.rs`): a bare word → `EINVAL` (file untouched), a facet other than `@value` → `EROFS`, a non-`codex set` cell (an `env` cell) → `EROFS`, a read-only volume → `EROFS`, a new key → the gate's `E_NOT_FOUND`. |
| 2 | `sessions`, `seed`, `models`, `claims` sources mount read-only and their files match the stores (`ls`, `cat` spot-checks in the exit doc) | **PASS** | § Live evidence (the `mount_sources.rs` test, both legs green): seed → `ls`: `built refreshed rules.json types.json version`; `cat version` 64 hex + newline; `rules.json` `types > 0`. models → `cat tiny.gguf` = `GGUF\x01\x02`; `cat tiny.gguf.provenance.json` `{name: tiny.gguf, size: 6, …}`; `cat shard/part.gguf` = `part`; a write into the mount leaves the store unchanged. claims → `cat arch-files/2026-12-26.jsonl` = the shard bytes; `ls`: `arch-files` present, `claims.db` absent. sessions → `ls`: `<id>.session`; `cat`: the journal, first line the card (`{`). |
| 3 | `MountSpec` round-trips in the graph/config; `codex mount status --json` lists the source and capabilities per volume | **PASS** | `codex-vfs::spec` tests: JSON round-trip, validation, the spec book replace-by-key; live: `<state>/mountd/specs.json` carries `{"source": "graph", "prefix": "config", "grant": "codex-set", "read_only": false, "alias": "graph", "audit_tag": "mount:graph", "mountpoint": …}`. `mount status --json`: 4 volumes each with `source` (`kind`), `read_only`, `capabilities {xattr: false, symlinks: false, locks: false, notifications: false, case_sensitive: true, rename_dirs: false}` and `mounts[]` with `source`, `prefix`, `read_only`, `capabilities`. |
| 4 | The conformance suite covers the new sources (in-memory transport in CI) | **PASS** | `codex_vfs::conformance::run_read_only` (root is a dir; sample reads back: size, offset slice, EOF, lookup; its directory lists it; missing → `NotFound`, readdir of a file → `NotDir`, read of a dir → `IsDir`, escape → `Invalid`; create/write/flush/truncate/mkdir/rmdir/unlink/rename → `EROFS`; xattr → `E_UNSUPPORTED`; `statfs`). `tests/sources.rs` 6/6: over `SeedSource`, `ModelsSource` (temp store), `ClaimsSource` (temp ledger), `SessionsSource` (temp root + a real journal) and the `graph` env view; plus the shared capability declaration. |
| 5 | `cargo fmt --check`, `clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace --no-fail-fast` green; exit doc; record D0339; `## ACK` / `## RESULT`; commit + push `main` | **PASS (commit; push left to the researcher)** | § Checks and § Suite. Record D0339; `## ACK` / `## RESULT` in ORD-192; committed on `main` with explicit paths, not pushed (development-session protocol). |

## Live evidence

Probe transcript (the manual run): `/Users/mds/.hermes/cache/scratch/t196_probe.sh` (root
`/Users/mds/.hermes/cache/scratch/t196-live.8095`, since cleaned up) and the two tests of
`crates/codex-cli/tests/mount_sources.rs` (`cargo test -p codex-cli --offline --test
mount_sources -- --test-threads=1`: 2 passed).

```
$ codex mount --source graph --domain config --rw --mountpoint …/mp-graph --json      (config: set -gx GREETING old)
{ "alias": "graph", "prefix": "config", "mountpoint": "…/mp-graph", "platform": "macos", "driver": "fuse-t",
  "socket": "/tmp/codex-mountd-3cc2f176fcb422c8/v1.sock", "fsname": "codex:graph", "volname": "codex graph",
  "read_only": false,
  "argv": ["codex-mount-fuse", "--driver", "fuse-t", "--alias", "graph", "--share", "graph", "--prefix", "config",
           "--socket", "/tmp/codex-mountd-3cc2f176fcb422c8/v1.sock", "--mountpoint", "…/mp-graph"],
  "options": ["fsname=codex:graph", "volname=codex graph", "subtype=codex-fuse-t", "default_permissions",
              "source=graph", "rw=codex-set"],
  "write": "gate-gated (a write is a `codex set` through the write gate and audit)",
  "source": "graph", "address_layer": "graph.config", "share": "graph", "mounted": true, "pid": …, "volume": "v1",
  "volume_name": "graph:config", "volume_kind": "graph",
  "capabilities": {"xattr": false, "symlinks": false, "locks": false, "notifications": false,
                   "case_sensitive": true, "rename_dirs": false},
  "spec": {"alias": "graph", "audit_tag": "mount:graph", "grant": "codex-set", "mountpoint": "…/mp-graph",
           "prefix": "config", "read_only": false, "source": "graph"} }
$ /sbin/mount | grep codex
fuse-t:/codex graph on …/t196-live.8095/mp-graph (nfs, nodev, nosuid, mounted by mds)
$ ls -la mp-graph | mp-graph/%2F…%2Fcodex.fish
total 0            (the volume root lists nothing: the graph enumerates no config files)
total 0            (the file segment resolves as a directory on demand)
$ cat mp-graph/%2F…%2Fcodex.fish/GREETING@value
["old"]
$ printf '["new"]' > mp-graph/%2F…%2Fcodex.fish/GREETING@value ; cat codex.fish
set -gx GREETING new
$ cat mp-graph/%2F…%2Fcodex.fish/GREETING@value
["new"]
$ head -c 400 state/history/<file>.jsonl
{"agent":"codex-mountd[mount:graph]","canonical_path":"…/codex.fish","epoch":1,"new_hash":"…","old_hash":"…",
 "op":"set","snapshot_new":"…","snapshot_old":"…","ts":…}
$ codex unmount …/mp-graph --json
{"unmounted":"…/mp-graph","was_mounted":true,"alias":"graph","still_mounted":false}
```

The read-only sources, mounted in one run (`mount_sources.rs`): seed (record `fsname codex:seed`,
`capabilities.xattr false`, `case_sensitive true`), models (`--root <fixture>`, `fsname
codex:models`), claims (`--root <fixture>`, `fsname codex:claims`), sessions (`fsname
codex:sessions`, `CODEX_SESSION_DIR` → `<state>/sessions`). After the four mounts:
`mount status --json` → `mountd.volumes` 4 entries, each `kind` ∈ {seed, models, claims,
sessions}, `read_only: true`, `capabilities` as above; after the four `codex unmount`s →
`volumes: []`, `mount` shows 0 codex mounts, the mountd stops, no runtime dir remains.

## Checks

- `cargo fmt --all -- --check` → clean.
- `cargo clippy --workspace --all-targets --offline -- -D warnings` → clean (exit 0; only the
  pre-existing future-incompat note for `nom`/`proc-macro-error2`).
- `python3 tools/docs/build.py` → see § Suite.

## Suite

- `cargo test --workspace --no-fail-fast --offline` → **1342 passed, 0 failed, 2 ignored**, exit 0
  (216 test binaries; log `/Users/mds/.hermes/cache/scratch/t196-suite2.log`). Ignored
  (pre-existing measurements): `m9_bench`, `audit_append_cost`.
- After the suite: 0 `fuse-t` mounts, 0 `codex-mountd` / `codex-mount-fuse` processes, no
  `/tmp/codex-mountd-*` directory.
- New tests: `codex-vfs` +13 in-crate (spec 3, graph 2, ro 1, models 1, claims 1, seed 1,
  sessions 1, gate 1; the `addr` and `literal` suites moved with their modules) and +7
  integration (`tests/sources.rs` 6, `tests/graph_write.rs` 1); `codex-cli` +2
  (`tests/mount_sources.rs`).

## Recorded, not fixed

- The `mounts.<alias>` graph domain (`MountSpec` in the graph itself) — `codex-graph` is outside
  the order's allowed paths; the spec book `<state>/mountd/specs.json` is the record for now.
- The runtime dir stays `/tmp/codex-mountd-<hash>`; the spec's canonical runtime dir (commit
  6883986) is a later order.
- The FUSE-T NFS front-end pads reads to the previously cached size after a shorter write (a
  trailing NUL on read-back; the committed bytes are correct).
- Fish key creation is the gate's `E_NOT_FOUND` (M1, prefetched with the gate — no bypass).
- In a parallel `cargo test --workspace` the T195 mount tests (`mount_live`, `mount_conformance`)
  can leave a `codex-mountd` daemon behind (two seen after the suite; none from standalone
  runs): a cleanup race in their `stop_mountd`, pre-dating T196 — the daemons were stopped by
  hand and the host left with 0 mounts, 0 daemons, no `/tmp/codex-mountd-*`.
