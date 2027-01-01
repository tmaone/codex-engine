---
id: "D349"
type: "dec"
title: "The CLI verb seam lands: `codex <verb>` execs `codexd <verb>` (inherited stdio), the heavy verb modules live in `codex-daemon::verbs`, one clap tree in `codex-client::cli`, the mount adapters are `codexd` hidden subcommands, and `tools/guard/cli-deps.sh` blocks any heavy crate in `codex-cli`'s normal tree"
status: "agreed"
defined_in: "9.2 the codex / codexd split"
reason: "ORD-200 (T204) delivered; tests/CLI-VERB-SEAM-EXIT.md; results docs/implementation/plans/CLI-VERB-SEAM-RESULTS.md"
refs: ["9.2", "D0342", "D0343", "D0346", "2-R101"]
---

The implementation of the CLI verb seam (ORD-200 / T204; 2-R101 §2–§4, §5 row 195, §9.2).

1. **Hand-off = exec.** `codex <engine verb> <args…>` → `exec codexd <verb> <args…>` (inherited
   stdio): terminal, progress, signals and exit code pass through; `codexd` missing →
   `E_DAEMON_DOWN` + build hint (`$CODEXD`, sibling lookup). `codexd <verb>` also runs one-shot
   without a daemon.
2. **One clap tree.** `crates/codex-cli/src/cli.rs` → `crates/codex-client/src/cli.rs`; the front
   parses/renders help from it (help registry unchanged), `codexd` parses the same tree for a verb.
3. **Engine verbs** (`crates/codex-daemon/src/verbs/`, `verbs::dispatch`, `VERBS` = net models
   index switches embed recall job seed cron mount unmount dispatch mcp audit agents home):
   net, models (+ `models_config`: the `models.dir` edit), index, embed, recall, job, cron, mount,
   mcp, audit, the `home attach|status|detach` set, and the hidden `get|tree` for the `node` /
   `jobs` roots (the front's `host_graph` no longer mounts `JobResolver`/`NodeResolver`).
4. **Shared light glue** in `codex-client` (used by both binaries): `script` (the runner, was
   `codex-cli/run.rs`), `cli_write` (was `write.rs`), `host_graph`, `exit` (`finish`,
   `render_cli_error`); `codex_proto::addr` and `codex_proto::literal` moved out of `codex-vfs`
   (re-exported there). The front's `env`, `secret`, `contract`, `home path|size|prune|migrate`
   stayed (no forbidden crate).
5. **Dependencies.** `codex-cli` normal deps lost codex-netnode, codex-vfs, codex-cron,
   codex-index, codex-jobs, codex-models, codex-mcp (kept as dev-dependencies for the existing
   integration tests; the guard is the normal tree).
6. **Scope extension (no user available to confirm; smallest change).** `codex-graph → codex-models
   → ort` was the one forbidden edge outside the enumerated paths: the pure `domain` module was
   split into a new light crate `crates/codex-model-domain` (with `data/roster.json`);
   `codex-models` re-exports it as `domain`, `codex-graph` depends on the light crate. Files
   touched outside the listed paths: `crates/codex-graph/{Cargo.toml,src/models.rs}`,
   `crates/codex-models/{Cargo.toml,src/lib.rs}`, `crates/codex-model-domain/**`, root `Cargo.toml`.
7. **Guard + CI.** `tools/guard/cli-deps.sh` fails on any of the 13 forbidden crates in `cargo
   tree -p codex-cli -e normal` (prints the reverse path); the `rust` CI job runs it after the
   surface guard.
8. **Mount adapters.** `codex-mount-fuse`, `codex-mount-fuser`, `codex-9p` lost their `[[bin]]`
   targets (`run()` library entry); `codexd mount-fuse|mount-fuser|mount-fuser-nfs|9p` are hidden
   subcommands; the mount plan spawns `codexd <adapter>`; `codex-daemon/build.rs` adds the FUSE-T
   rpath for the engine binary. Carried: the `nfs` feature of codex-mount-fuser is unified into the
   engine, so the macfuse (non-nfs) variant is not separately buildable from `codexd`.
