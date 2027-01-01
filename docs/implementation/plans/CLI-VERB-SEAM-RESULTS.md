# The CLI verb seam — results (T204, ORD-200)

Date: 2027-01-01 · Order: ORD-200 · Record: D0349 · Exit: `tests/CLI-VERB-SEAM-EXIT.md` ·
Refs: 2-R101 §2–§4, §5 row 195, §9.2; D0342; ORD-195 RESULT.

## What landed

**The hand-off is `exec`** — `codex <engine verb> <args…>` becomes `codexd <verb> <args…>` with
inherited stdio (`std::os::unix::process::CommandExt::exec` in
`crates/codex-cli/src/main.rs::hand_off`). The terminal, progress output, signals and the exit
code pass through unchanged; the heavy code has one home (`codex-daemon`). `codexd <verb>` also
runs one-shot without a running daemon (the verb opens the socket for state like any client).
`codexd` missing → `E_DAEMON_DOWN` with the build hint (`cargo build -p codex-daemon`, `$CODEXD`
override, the sibling lookup `daemon_cmd::codexd_path`).

**One clap tree, two binaries.** The clap definitions moved from `codex-cli` to
`codex-client::cli` (`crates/codex-client/src/cli.rs`); the front still parses/renders help from
it (`help.rs`, the help registry tests still compare against it), and `codexd` parses the same
tree for a verb (`verbs::dispatch`). No argument type is duplicated.

**Moved to `crates/codex-daemon/src/verbs/`** (module files git-mv'd, their `crate::cli` →
`codex_client::cli`):

| front module | engine module | dispatched as |
|---|---|---|
| `net_cmd.rs` | `verbs/net.rs` | `codex net …`, `codex dispatch …` |
| `models_cmd.rs` | `verbs/models.rs` (+ `models_config.rs`: the `models.dir` config edit) | `codex models …` |
| `index_cmd.rs` | `verbs/index.rs` | `codex index …`, `codex switches …` |
| `embed_cmd.rs` | `verbs/embed.rs` | `codex embed …` |
| `recall_cmd.rs` | `verbs/recall.rs` | `codex recall …` |
| `job_cmd.rs` | `verbs/job.rs` | `codex job …`, `codex seed …` |
| `cron_cmd.rs` | `verbs/cron.rs` | `codex cron …` |
| `mount_cmd.rs` | `verbs/mount.rs` | `codex mount …`, `codex unmount …` |
| `mcp_cmd.rs` | `verbs/mcp.rs` | `codex mcp …` |
| `audit_cmd.rs` | `verbs/audit.rs` | `codex audit …`, `codex agents …` |
| `home_cmd.rs` (attach/status/detach half) | `verbs/home.rs` | `codex home attach\|status\|detach …` |
| — (engine-side read) | `verbs/engine_read.rs` | `codex get|tree node.*\|jobs.*` → `codexd get\|tree` |

`verbs::VERBS` (16: net models index switches embed recall job seed cron mount unmount dispatch mcp
audit agents home) is the engine's verb list; `mod.rs` prints through the shared
`codex_client::exit::finish`/`render_cli_error` so errors and exit codes read identically.

**Kept in the front** (light, no forbidden crate): the REPL/eval/script surfaces (`repl_cmd`,
`eval_cmd`, `codex run`), `session`, `context`/`cd`/`import`, `set`/`rollback`, `config`, `help`,
`version`, `home path|size|prune|migrate`, `env`, `secret`, `contract`, `theme`, `fonts`, `fn`,
`pkg`, `type`, `slot`/`plan`, `intent`, `provider`, `toolchain`, `dev`/`container`, `elevated`,
`daemon`/`service` control clients, the local reads `get`/`tree`/`graph ls`, and `codex i`
(the workspace front).

**Shared light glue relocated so both binaries use one copy** (all inside allowed paths):

- `codex-client::script` — the script/eval runner (was `codex-cli/src/run.rs`; `run_verbs` is what
  the engine's `job run` calls, and the front's `eval`/`repl`/`run` use it);
- `codex-client::cli_write` — the `set`/`rollback` glue (was `codex-cli/src/write.rs`); the front's
  `set`/`rollback`/`env` (`env set|unset` uses `unset_file_cell`, `env_surface_root`,
  `render_outcome`) and the script host call it;
- `codex-client::host_graph` — the host graph both build (the front's local reads and the engine's
  `get`/`tree`); the front's graph no longer mounts `JobResolver`/`NodeResolver` (codex-jobs,
  codex-netnode) — those cells are resolved by `codexd get|tree`, which mounts them;
- `codex-client::exit` — `finish` and `render_cli_error` (including the `E_UNBOUND_IDENT`
  rendering), shared by both binaries;
- `codex-proto::addr` and `codex-proto::literal` — the address resolver and the literal parser,
  moved out of `codex-vfs` (which now re-exports them) so the front no longer links codex-vfs.

**The dependency surgery.** `codex-cli`'s normal dependencies lost `codex-netnode`, `codex-vfs`,
`codex-cron`, `codex-index`, `codex-jobs`, `codex-models`, `codex-mcp` (they moved to
`[dev-dependencies]`: the existing integration tests still drive those libraries directly; the
guard checks the normal tree, `cargo tree -p codex-cli -e normal`). `contract_cmd`'s
`codex_jobs::config_home()` became the shared home resolver (`codex_proto::home::config_root`).

**One forbidden edge outside the order's paths, resolved by a minimal scope extension.**
`codex-graph` depends on `codex-models` for its `ModelsResolver` (crates/codex-graph/src/models.rs
uses `codex_models::domain`), and `codex-models` links ONNX Runtime (`ort`); `codex-graph` is in
the front's tree (codex-client, codex-slots). No user was available to confirm, so the smallest
change that satisfies acceptance 1 was taken (recorded in D0349): the pure `domain` module
(roster tables, binding cells, coverage, tuning; no ORT) was split into a new light crate
`crates/codex-model-domain` (its `data/roster.json` with it); `codex-models` re-exports it as
`codex_models::domain` (unchanged API), `codex-graph` depends on the light crate directly. Files
touched outside the enumerated paths: `crates/codex-graph/{Cargo.toml,src/models.rs}`,
`crates/codex-models/{Cargo.toml,src/lib.rs}`, `crates/codex-model-domain/**` (new),
`Cargo.toml` (workspace member). No behaviour changed; `codex get models.*` stays local.

**The guard** — `tools/guard/cli-deps.sh` (the sentence of acceptance 1: `cargo tree -p codex-cli
-e normal --prefix none` must contain none of `iroh libp2p ort tantivy ratatui codex-netnode
codex-models codex-index codex-tui codex-mcp codex-vfs codex-jobs codex-cron`; exit 1 on a hit,
printing each offending crate and the reverse path; prints the tree line count on success). CI:
`.github/workflows/ci.yml` runs it in the `rust` job after the surface guard, every push/PR.
Run on this tree: `cli-deps guard: ok — codex-cli normal tree: 521 crates, none of …`, exit 0.

**The mount adapters absorbed** (goal 3, ORD-195 carry):

- `codex-mount-fuse`, `codex-mount-fuser`, `codex-9p`: the `[[bin]]` targets are gone; their
  `main`s became `pub fn run()` library entries (`codex-mount-fuse/src/lib.rs`,
  `codex-mount-fuser/src/lib.rs`, `codex-9p/src/run.rs`), each dropping a leading adapter verb
  token when invoked from the engine;
- `codexd mount-fuse | mount-fuser | mount-fuser-nfs | 9p` are hidden subcommands
  (crates/codex-daemon/src/main.rs); no `codex-mount-*` / `codex-9p` binary is built or installed;
  `codex-elevated` stays a separate binary, untouched;
- the mount plan (`verbs/mount.rs`) now names `codexd <adapter>` (`argv[0]` = the `codexd`
  sibling, `argv[1]` = `mount-fuse` | `mount-fuser` | `mount-fuser-nfs`); the driver probes check
  the `codexd` sibling instead of the old helper binaries;
- `crates/codex-daemon/build.rs` adds the FUSE-T rpath (`-Wl,-rpath,<lib dir>`) to the engine
  binary — the adapter crate's own `rustc-link-arg` reaches only its own targets, and `codexd` now
  links the adapter (dyld could not find `libfuse-t.dylib` without it).

Carried: `codex-mount-fuser`'s `nfs` feature is unified into the engine (`features = ["nfs"]`), so
the `macfuse` (non-nfs) variant of that crate is not separately buildable from `codexd`; a runtime
backend switch (or a second crate) is the follow-up. The `mount` verb therefore lives in the
engine (it needs codex-vfs), not in the front's mount-control client.

## Numbers

Release sizes (bytes) and the cold-start bench (`benches/startup_bench.py --bin
target/release/codex --runs 20`): `codex` 80,252,672 → 19,957,680 B, `codexd` 3,567,456 → 78,072,640 B, `codex get fs.cwd` p95 43.9 ms (median 41.8 ms), worst single-cell get median 41.2 ms (budget PASS) (full table in `benches/RELEASE.md` § T204).

## Limits / carried

- `codex-cli`'s integration tests (`crates/codex-cli/tests/**`) keep their dev-dependency on the
  moved crates and invoke moved verbs through the `codex` binary → the hand-off needs
  `target/debug/codexd`: `cargo test --workspace` builds it; a bare `cargo test -p codex-cli`
  must be preceded by `cargo build -p codex-daemon` (the earlier mount-helper precondition, same
  shape).
- The engine's `get`/`tree` is a hidden verb, not clap-parsed (the argument surface is three
  flags); a cell rooted at anything except `node`/`jobs` never reaches it.
- `codex-graph::layers` and the mountd/vfs volume runtime dir are unchanged (T203 carries).
- The framework binaries (`codex-mount-fuse` etc.) still exist as stale files in a build dir that
  predates this order; `cargo build` no longer produces them.
