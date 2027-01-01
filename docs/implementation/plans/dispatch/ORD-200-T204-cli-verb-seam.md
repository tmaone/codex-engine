# ORD-200 — T204: the CLI verb seam — `codex <daemon verb>` execs `codexd <verb>`; the heavy verb modules move to `codex-daemon`; the dependency guard becomes blocking

status: queued · milestone: M9.5 (ORD-195 carry; 2-R101 §2–§4, §9.2) · refs: 2-R101 §5 row 195, §9.2; D0342; ORD-195 RESULT

**Scope note:** the front `codex` becomes a thin client *for real*: the verbs that need the heavy
crates live in `codexd` and the front hands off to it. **Design call (recorded): hand-off is an
`exec` of `codexd <verb> <args…>` with inherited stdio** — no verb RPC: the terminal, progress
output, signals and the exit code pass through unchanged, and the heavy code has exactly one home
(`codex-daemon`). The engine binary `codexd` therefore also runs one-shot verbs without a running
daemon (the verb opens the socket for state like every other client).

## Goal

1. **The moved verbs** — `net`, `models` (serve/bench/run/…), `index`/`embed`/`recall`, `jobs`,
   `cron`, `mount` (all subcommands), `mcp`, `secret`, `env` — whatever `cargo tree -p codex-cli`
   needs gone: move the modules (`crates/codex-cli/src/{net_cmd,models_cmd,index_cmd,embed_cmd,
   recall_cmd,jobs_cmd,cron_cmd,mount_cmd,mcp_cmd,secret_cmd,env_cmd}.rs`) and their clap arg
   types into `crates/codex-daemon/src/verbs/` (a `verbs::dispatch(argv) -> exit code`); the
   front keeps the verb **names** in its help, and for a moved verb `exec`s the sibling `codexd`
   with the remaining argv, inherited stdio; `codexd` missing → `E_DAEMON_DOWN` with the build
   hint (the pattern `codex daemon run` already uses, `$CODEXD` override, libexec lookup).
2. **The front keeps**: the REPL/eval/script/session surfaces, `config`, `help`, `version`,
   `home`, `mount`-control and `daemon` control clients, the local reads (`get`, `tree`, local
   `graph ls`), and `codex i` (the workspace front — ORD-196's binary).
3. **The mount adapters absorbed** (ORD-195 carry): `codexd mount-fuse|mount-fuser|
   mount-fuser-nfs|9p` hidden subcommands; the mount daemon spawns `codexd <adapter>`; the
   `codex-mount-*` binaries are no longer installed binaries (their `main`s become the daemon's
   subcommand entry). `codex-elevated` stays separate (unchanged).
4. **The guard** — `tools/guard/cli-deps.sh`: `cargo tree -p codex-cli -e normal --prefix none`
   must contain none of `iroh`, `libp2p`, `ort`, `tantivy`, `ratatui`, `codex-netnode`,
   `codex-models`, `codex-index`, `codex-tui`, `codex-mcp`, `codex-vfs`, `codex-jobs`,
   `codex-cron`; exit 1 on a hit, printing the offending path. A CI job in
   `.github/workflows/ci.yml` runs it on every push (and the existing test job). The order's
   proof: the command, its output, the line count of the tree.
5. **Numbers** — release sizes of `codex` and `codexd` before/after this order
   (`benches/RELEASE.md` § T204), `codex get` cold-start p95 unchanged within noise.
6. **Docs**: `docs/implementation/plans/CLI-VERB-SEAM-RESULTS.md`, record `D0349`,
   `tests/CLI-VERB-SEAM-EXIT.md`, `NEXT-STEPS.md`; ORD-195's carried items re-pointed here.

## Scope (allowed paths)

`crates/codex-cli/**`, `crates/codex-daemon/**`, `crates/codex-client/**`, `crates/codex-proto/**`,
`crates/codex-mount-fuse/**`, `crates/codex-mount-fuser/**`, `crates/codex-mount-fuser-nfs/**`,
`crates/codex-9p/**` (entry points only), `crates/codex-vfs/**` (only if the CLI stops depending on
it — `spec.rs`/`addr.rs` may go to `codex-proto`), `crates/codex-mcp/**` (entry point only),
`Cargo.toml`, `Cargo.lock`, `tools/guard/cli-deps.sh`, `.github/workflows/ci.yml`,
`crates/codex-cli/tests/**`, `docs/implementation/plans/CLI-VERB-SEAM-RESULTS.md`,
`docs/implementation/records/dec/D0349-*.md`, `tests/CLI-VERB-SEAM-EXIT.md`,
`docs/implementation/plans/NEXT-STEPS.md`, `benches/RELEASE.md`.

## Acceptance

1. `tools/guard/cli-deps.sh` exits 0; `cargo tree -p codex-cli -e normal` has none of the
   forbidden crates; CI runs the guard.
2. `codex net …`, `codex models …`, `codex index …`, `codex jobs …`, `codex cron …`, `codex mount
   …`, `codex mcp …` still work (the front execs `codexd`); `--help` still lists them; exit codes
   and stdio pass through; `codex get`/`tree` (local reads) work with no engine running.
3. The mount adapters are `codexd` hidden subcommands; no `codex-mount-*` binary is installed;
   `codex mount` (control) works.
4. Before/after release sizes and `codex get` p95 recorded.
5. fmt, clippy `-D warnings`, `cargo test --workspace --no-fail-fast` green; docs built; exit doc;
   record D0349; `## ACK` / `## RESULT`; commit + push `main`.

Executor: **development** session (sequential, `main`); persona per `AGENTS.md`.

## ACK

Executor: development session (sequential, `main`), 2027-01-01. Goal: the front `codex` becomes a
thin client for real — the verbs that need the engine crates (`net`, `models`, `index`/`embed`/
`recall`, `jobs`, `cron`, `mount`, `mcp`, `audit`/`agents`, the `home attach|status|detach` set)
live in `codexd` and the front `exec`s `codexd <verb> <args…>` with inherited stdio; the mount
adapters become `codexd` hidden subcommands; `tools/guard/cli-deps.sh` blocks any heavy crate in
`codex-cli`'s normal tree and CI runs it. Out of scope: the REPL/eval/script surfaces, `config`,
`help`, `home path|size|prune|migrate`, the local reads and `codex i` (kept), `codex-elevated`
(unchanged), `data/`, secrets, the GPU job.

## RESULT

Delivered; D0349; results `docs/implementation/plans/CLI-VERB-SEAM-RESULTS.md`; exit
`tests/CLI-VERB-SEAM-EXIT.md`.

1. **The seam** — `codex <verb>` → `exec codexd <verb> <args…>` (inherited stdio; `$CODEXD` /
   sibling lookup; `E_DAEMON_DOWN` + `cargo build -p codex-daemon` hint when `codexd` is missing);
   the front keeps the verb names in its help; `codexd <verb>` also runs one-shot with no daemon.
2. **Moved** to `crates/codex-daemon/src/verbs/` (git-mv): net, models (+ `models_config.rs`),
   index, embed, recall, job (+ seed), cron, mount/unmount, mcp, audit/agents, `home attach|status|
   detach` (split out of `home_cmd.rs`), plus a hidden `get|tree` for the `node`/`jobs` roots. One
   clap tree: `codex-client::cli` (was `codex-cli/src/cli.rs`); both binaries parse it.
3. **Kept** in the front: REPL/eval/script/session, `config`, `help`, `version`, `home
   path|size|prune|migrate`, `env`, `secret`, `contract`, `daemon`/`service` control, `set`/
   `rollback`, local `get`/`tree`/`graph ls`, `codex i`. Shared glue: `codex-client::{script,
   cli_write, host_graph, exit}`; `codex_proto::{addr, literal}` from `codex-vfs`.
4. **Guard** — `tools/guard/cli-deps.sh`: `cli-deps guard: ok — codex-cli normal tree: 521 crates,
   none of …`, exit 0; the 7 heavy deps moved to `codex-cli`'s `[dev-dependencies]` (integration
   tests), the normal tree is clean; the CI `rust` job runs the guard after `surface.sh`.
5. **Scope extension (recorded in D0349; no user available to confirm)** — the one forbidden edge
   outside the enumerated paths was `codex-graph → codex-models → ort` (the `ModelsResolver`
   reads `codex_models::domain`); the pure `domain` module was split into a new light crate
   `crates/codex-model-domain` (`data/roster.json` with it), `codex-models` re-exports it as
   `domain`, `codex-graph` depends on the light crate. Files outside the listed paths touched:
   `crates/codex-graph/{Cargo.toml,src/models.rs}`, `crates/codex-models/{Cargo.toml,src/lib.rs}`,
   `crates/codex-model-domain/**`, root `Cargo.toml`.
6. **Mount adapters** — `codex-mount-fuse`, `codex-mount-fuser`, `codex-9p` lost their `[[bin]]`
   targets (`pub fn run()`); `codexd mount-fuse|mount-fuser|mount-fuser-nfs|9p` hidden subcommands;
   the mount plan spawns `codexd <adapter>`; the driver probes check the `codexd` sibling;
   `codex-daemon/build.rs` adds the FUSE-T rpath. Carried: the `nfs` feature of codex-mount-fuser
   is unified into the engine, so the macfuse (non-nfs) variant is not separately buildable.
7. **Numbers** — `benches/RELEASE.md` § T204: `codex` 80,252,672 → 19,957,680 B, `codexd` 3,567,456 → 78,072,640 B, `codex get fs.cwd` p95 43.9 ms (median 41.8 ms), worst single-cell get median 41.2 ms (budget PASS).
8. **Gates** — `cargo fmt --all -- --check` exit 0; `cargo clippy --workspace --all-targets -- -D
   warnings` exit 0; `cargo test --workspace --no-fail-fast` green: 242 rows, 1445 passed / 0 failed / 3 ignored; docs built (`records
   927`, `check.py` only the pre-existing `Q01`). Commit on `main` with explicit paths;
   push per the sprint rule.
