---
id: "D304"
type: "dec"
title: "Convergence A (T170): zsh/bash rc and ENV surfaces as Adapter impls on a shared codex-formats write path (consent for outside roots), 10 proto intent facets (intent.<id>@goal etc.) with the value-field path kept, codex-lang intent.plan/run/verify builtins behind the host write grant, on-demand runners (nix run, uvx, npx) as the ensure-chain layer with the chain recorded, intent leases (write-set keys, TTL, fencing token) acquired in Engine::run with blocked_by"
status: "agreed"
defined_in: "convergence A"
reason: "ORD-166 (T170) delivered; tests/CONVERGENCE-A-EXIT.md"
refs: ["7.3", "8", "15.1", "15.4", "28.2"]
---

ORD-166 delivered; `tests/CONVERGENCE-A-EXIT.md`.

- **`Codex-formats` adapters** (`shell_adapter.rs`): `impl Adapter for ZshAdapter` and
  `BashAdapter` (parse the shell document into the shared `Document`, plan `set`/`+=`/`-=` as
  shell splices, validate via hash + anchor + splice + re-parse); `EnvAdapter` for
  `/etc/environment` and `environment.d/*.conf` (`NAME=VALUE`, quoted escapes, `env_encode`/
  `encode` helpers, `parse_env_entries`); new anchor kinds `ShellStatement`,
  `ShellStatementRemove`, `ShellAppendLine`, `EnvValue`, `EnvAppendLine`, `EnvLine`;
  `adapter_for_path`, `is_env_surface`; shared write path `plan_adapter_write` →
  `AdapterPlan { adapter, file, cell, base_hash, new_bytes, new_hash, patch }` →
  `commit_adapter_write(root, plan, allow_outside)` (canonical-root containment → `E_UNSAFE_PATH`
  without consent; base-hash CAS → `E_CONFLICT`; temp file + rename preserving mode);
  `render_adapter_plan` dry-run text.
- **CLI** (`addr.rs`, `write.rs`, `run.rs`, `cli.rs`, `main.rs`): `shell.zsh.config.<path>` /
  `shell.bash.config.<path>` / `shell.config.zsh.<path>` resolve to `~/.zshrc` / `~/.bashrc`
  (root = home); `set_cell` routes files named by `adapter_for_path` through the adapter write
  path (`SetOutcome::Adapter { plan, committed }`) with the ENV surfaces' root being the codex
  config home (consent needed), everything else through the gate (`PlanOptions::with_allow_outside_state`);
  `codex set … --allow-outside-state` is the outside-roots consent.
- **`Codex-proto`** (`facet.rs`): 10 intent facets — `Text`, `Actors`, `Goal`, `Objects`,
  `Constraints`, `Success`, `Plan`, `State`, `Report`, `Confidence` (`§15.1`), in `ALL` and `spec()`
  with type/meaning; completeness list updated.
- **`Codex-intent` cell** (`cell.rs`): `facet_for_field`; the intent cell carries all field facets
  (so `intent.<id>@goal` resolves) and each field cell carries its own facet; the field cells are
  unchanged (`intent.<id>.goal` still works).
- **`Codex-intent` runners** (`capability.rs`, `plan.rs`): `InstallSpec::is_on_demand`,
  `ON_DEMAND_RUNNERS = ["nix run", "uvx", "npx"]`, `on_demand_install(package, path)` (argv:
  `nix run nixpkgs#<pkg> -c`, `uvx <pkg>`, `npx --yes <pkg>`); `resolve` swaps the install spec to
  the first available runner when the tool is absent, computes the chain
  `present → on-demand → package-manager → cannot` as `Vec<ChainLink { link, available, detail }>`
  on `Capability.chain`, `why()` names the runner; `ensure_step` renders an on-demand step
  (`ensure \`tool\` on demand via <runner> (<pkg>)`, tool = the runner, compensable, no undo).
- **`Codex-intent` leases** (`lease.rs`): `LeaseInfo { token, holder, keys, ttl_secs, acquired_at,
  expires_at }`, `LeaseBlock { holder, token, keys, expires_at, lease }`, `LEASE_TTL_SECS = 120`,
  `plan_lease_keys(plan)` (`write:<destination>` + `dst`/`out`/`dir` args of write steps),
  `acquire_plan_lease(plan, holder, ttl)` (process-wide table, expired leases pruned, monotonic
  fencing token), `release_lease(token)`, `live_leases()`; `Engine::run` acquires before `execute`
  and releases after, records `lease`; on `Err(block)` saves `blocked_by` + `lease` and returns
  `E_BUSY` (`blocked_by \`holder\` holding the lease on <keys> (token …, expires at …)`);
  `Record { lease, blocked_by }` (serde-default).
- **`Codex-lang`**: `Host::{write_grant (default false), intent_call (default refusal)}`,
  `IntentCall { verb, arg }`, `IntentReply { ok, json }`; `Ctx::{intent_call, write_granted}`;
  builtins `intent.plan(s)`, `intent.run(id)`, `intent.verify(id)` (result as a JSON value;
  `intent.run` refuses without the grant: "intent.run needs the write grant: this host is
  read-only"); CliHost implements both (Engine::from_env; run/verify behind `write_grant =
  !dry_run`).
- **Tests**: `crates/codex-intent/tests/convergence_a.rs` (5), `crates/codex-lang/tests/
  intent_builtins.rs` (3), `crates/codex-cli/tests/convergence_a.rs` (5).
- **Carried**: `codex-write::select::all()` (outside this order's allowed paths) still registers
  json/toml/fish only, so zsh/bash/env writes go through the shared `codex_formats` Adapter write
  path, not the gate's registry — they carry no `.codex-state` commit history/rollback entry, and
  `fish` stays on the gate; the lease table is process-wide, not persisted across processes; the
  card/spec registry has no runner probing beyond PATH; the ENV root is the codex config home
  (a write under that home needs no consent).
