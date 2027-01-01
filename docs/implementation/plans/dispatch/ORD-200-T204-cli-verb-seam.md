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

## RESULT
