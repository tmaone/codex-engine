# Convergence C — results (T179 / ORD-175)

Short record; the acceptance table with evidence is `tests/CONVERGENCE-C-EXIT.md`.

**What landed.** The six carried seams closed:

1. **Gate adapter registry** — `crates/codex-write/src/select.rs` registers `ZshAdapter`,
   `BashAdapter` and `EnvAdapter` in `all()` (six adapters: json, toml, fish, zsh, bash, env) and
   `adapter_for` resolves a shell rc / ENV surface by its file-name hint (`adapter_for_path`).
   `crates/codex-cli/src/write.rs::adapter_set_cell` now plans and commits through the gate
   (`plan_write` + `commit_plan`, one CAS re-plan), keeping the adapter text/JSON rendering, so a
   `graph set` on a zsh / bash rc file or an ENV surface records a `.codex-state` history entry
   and `graph rollback` restores it byte-exact. Gate changes that made it work: a root that does
   not exist yet canonicalises through its existing ancestor (`canonicalize_root`); the request W2
   accepts a `SetRemove` whose read-back is absent; `SetAppend` accepts the shell string append
   (`old:addition`); the outside-root refusal names `--allow-outside-state` on the adapter path.
   The shell adapter's `shell_plan` computed `result_hash` over the *old* bytes for `SetRemove`
   (latent until the gate validated it) — fixed and pinned.
2. **On-demand runners executed** — `codex-intent`: `Goal::Install` (verb `install`,
   `Fields.package`), `Registry::resolve_package` (present → on-demand runner → cannot),
   `plan::build_install`, `run::{RunOptions, execute_with, is_runner_step, run_on_demand}`,
   `engine::run_with`. `codex act run "<sentence>" [--yes] [--dry-run] [--json]`: without `--yes`
   an on-demand runner step is refused with `E_GRANT_DENIED` before anything runs; `--dry-run`
   shows the step (`deferred`); `--yes` spawns the runner argv and records `runner`, `argv`,
   `exit` on the step outcome; a failing runner is a typed `E_EXEC` step failure, never a panic.
   Runner steps are no longer compiled into contract tool nodes.
3. **`@chain`, `@doc`, `@values` (plus `@capabilities`, `@providers`) in `codex-proto`** — the
   facet set gains five documented section facets (§10.2–§10.3, §10.5, §11.1, §11.3);
   `Graph::facets` fills any wanted-but-missing facet as null with a reason (R10);
   `EnvResolver` computes `@chain` (the plane chain over the process snapshot) and `@doc` /
   `@values` from the curated discovery cards when one documents the variable. The text form of
   `get env.X@chain` stays on the env renderer; `--json` (and every other facet) reads the graph.
4. **`unset` through the gate** — `codex config env unset NAME --file <surface> --root <root>
   [--dry-run] [--yes] [--allow-outside]` (`EnvCommand::Unset`, `env_cmd::run_unset`,
   `write::unset_file_cell`): removes the whole line through the bash / zsh / env adapter with
   history and rollback; an absent name is `E_NOT_FOUND`; an ENV surface is judged against the
   config home and needs `--allow-outside`.
5. **`@providers` and dash** — `ToolchainResolver::facets` exposes `@capabilities` and
   `@providers` (every provider carries the toolchain id); `ShellResolver` resolves
   `shell.installed.<name>` with `adapter: "bash"` for `dash` and the POSIX shells.

**Tests.** `crates/codex-cli/tests/convergence_c.rs` (5), `crates/codex-formats/tests/shell.rs`
(+1 remove result-hash test), `crates/codex-proto` facet tests (section facets named and checked),
and the suite figures in the exit doc.

**Carried items closed.** Convergence A's "`select::all()` registers json/toml/fish only;
zsh/bash/env bypass the gate (no history entry)"; M5.9's "`@chain`/`@doc`/`@values` not in the
codex-proto facet vocabulary" and "unset via the write gate not wired"; M6.7's "`@providers` on
`toolchain.<id>@capabilities`"; M5's "`shell.installed.dash` through the bash adapter";
"on-demand runners planned, not executed".

**Not in this order (still carried).** The env discovery cards' man / `--help` / runtime probing;
`@doc`/`@values` on `bin.<cmd>.env` cells in the graph (the card store is reached through
`codex env`; the graph `env` resolver only reads the curated seed); the lease table is process-wide.

**Sign-off (2026-12-31).** Verified by the researcher after the dev's second pass (the first hit
the 150-turn budget): fmt clean, clippy `-D warnings` clean, `cargo test --workspace --no-fail-fast`
**1218 passed / 0 failed** (1212 + 6 net), exit doc rows 1–8 PASS. Commit `46a05f5`. Closed; next is
ORD-176 (T180 — the daemon arbiter leases).
