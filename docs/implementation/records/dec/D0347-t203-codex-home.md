---
id: "D347"
type: "dec"
title: "The codex home lands: `codex_proto::home` is the one resolver (`CODEX_HOME` → `~/.codex`, the §6.3 subtrees, root 0700), every reader's default moves off the XDG/Library trees (legacy variables honoured with a one-time warning), `codex home path|size|prune|migrate` added, the runtime dir is the canonical per-user/system rule (never /tmp, sun_path-checked)"
status: "agreed"
defined_in: "6.3 where state lives"
reason: "ORD-199 (T203) delivered; tests/CODEX-HOME-EXIT.md; results docs/implementation/plans/CODEX-HOME-RESULTS.md"
refs: ["6.3", "6.2", "D346", "2-R101"]
---

The implementation of D346 (§6.3 rewritten). Delivered in ORD-199 (T203); the account is
`docs/implementation/plans/CODEX-HOME-RESULTS.md`, the acceptance record `tests/CODEX-HOME-EXIT.md`.

1. **One resolver** — `crates/codex-proto/src/home.rs`: root `CODEX_HOME` → `$HOME/.codex`
   (`0700`); the subtrees of §6.3 (`agents fn prompts routines domains profiles seeds models
   embeddings index graph claims captures shares state cache logs` + the netnode's `net`);
   retention classes (authored · rebuildable · expensive · irreplaceable · prunable);
   `prune_set` = cache + logs (+ index with `--deep`); the legacy trees (`legacy`) and the legacy
   variable window; the runtime rule (`runtime_dir`: `$XDG_RUNTIME_DIR/codex` → `$TMPDIR/codex` →
   `/run/codex` · `/var/run/codex` → `<home>/state/run`, `/tmp` rejected, `sun_path` checked);
   `warn_once` (one message per process, keyed) and `warn_resolved`.
2. **Rules decided here**:
   - `CODEX_STATE_DIR` is the alias of the **state root** (its pre-existing meaning:
     `CODEX_STATE_DIR=/s` ⇒ sessions in `/s/sessions`), not of the whole home. `CODEX_HOME=/x`
     moves everything (`/x/state`, `/x/index`, `/x/models`, …).
   - Legacy variables remain honoured during the deprecation window (`CODEX_CONFIG_HOME`,
     `CODEX_STATE_DIR`, `CODEX_CACHE_DIR`, `XDG_*`) with a one-time warning naming
     `codex home migrate`; a legacy *tree* is read only where the new path is absent
     (`Source::LegacyTree`). Explicit overrides are not defaults — the defaults moved.
   - The netnode keeps its `net/` namespace under its state dir (`<home>/net/**` by default,
     `net/shares` for share manifests); the top-level `shares/` subtree is the migration target
     for the legacy data root.
   - Logs follow the state root: `<home>/logs/daemon.log` for the home's own `state/`.
3. **Verbs** (`codex home`): `path [--json]` (root, source, mode, config/state root with their
   sources), `size [--json]` (per subtree with retention, root files, totals), `prune [--deep]
   [--dry-run] [--json]`, `migrate [--prune] [--json]` (copy → BLAKE3-verify → leave the old tree;
   conflicts fail the run and nothing is pruned; `--prune` removes the legacy trees only after
   everything verified). `attach|status|detach` keep their place.
4. **Every reader moved**: codex-cli (config, write surface root, run state, repl history, audit,
   sessions, service state + socket, fn), codex-index (`IndexLayout` → `<home>/index`),
   codex-models (`<home>/models`), codex-graph (session root, providers.toml, comp recipes,
   switch cache), codex-jobs, codex-daemon, codex-netnode, and — for acceptance 1 (no legacy
   default remains) — the resolver lines of codex-client, codex-write, codex-lang, codex-intent,
   codex-mcp, codex-pkg, codex-toolchain (codex-dev follows it) and codex-workspace. Full table in
   the results doc.
5. **Carried**: `codex-graph::layers` (the XDG source-layer table) is unchanged — it is overlay
   source discovery, not the state roots; the mountd/vfs volume runtime dir
   (`codex-vfs::control::runtime_dir`) is unchanged; `codex-mcp::Session::for_home` keeps its
   isolated test subpaths while `Session::from_env` uses the home.
6. **Tests**: `codex-proto` unit tests (home: roots, subtrees, legacy flags, legacy-tree read,
   runtime dir never `/tmp`, sun_path, prune set, 0700); `crates/codex-cli/tests/codex_home.rs`
   (fresh HOME → `~/.codex` + 0700 + no legacy dir created; `CODEX_HOME` moves the root and a
   `config set` write lands there; `CODEX_STATE_DIR` alias warns once; `size`; `prune` shallow vs
   `--deep` never models/graph; `migrate` copies/verifies/leaves/`--prune`; conflict fails).
   Adjusted for the new defaults: `models_root.rs` fixture (default `<home>/models`),
   `codex-models` root/dir unit tests, `service_cli` socket path, `surfaces` stderr (deprecation
   warning line), `cli_help` root page (home verbs).
