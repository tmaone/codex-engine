# SRV-REGISTRY-RESULTS — U2: the `srv` registry (Plan 9 `/srv`) (T208 / ORD-204)

Date: 2027-01-01 · Record: D353 · Exit: `tests/SRV-REGISTRY-EXIT.md` · Refs: 2-R102 §3.2, §3.3,
§6.3; `protocol.rs`; §37.7 (remote services).

## What the registry is

`srv` is the node capability context (Plan 9 `/srv`): one entry per service the node serves,
each the record `{ name, endpoint, idl, grants, status }` (`crates/codex-netnode/src/srv.rs`).

| entry | status | endpoint | grants |
|---|---|---|---|
| `srv/cpu` | `placeholder` (ORD-207) | `placeholder:cpu (ORD-207)` | `cpu.run` |
| `srv/models` | `live` | `local:codexd/models` | `models.caps`, `models.infer`, `models.embed`, `models.rerank` |
| `srv/jobs` | `live` | `local:codexd/job` | `jobs.start`, `jobs.status`, `jobs.cancel` |
| `srv/graph` | `live` | `local:graph` | `graph.read`, `graph.write` |
| `srv/recall` | `live` | `local:codexd/recall` | `recall.read`, `recall.write` |
| `srv/audit` | `live` | `local:codexd/audit` | `audit.read` |
| `srv/shares` | `live` | `local:netnode/share` | `share.read`, `share.write` |

An entry's **IDL** is a Varlink-shaped text document in our format, our wire (the Varlink UAPI
syntax — `interface`, `type`, `method … -> (…)`, `error` — as the model, 2-R102 §3.3): one
`interface srv.<name>` per entry, its `type`s, its `method`s with in/out field lists and its
`error`s, documenting the op-protocol ops that serve the entry (`MODEL_*`, `JOB_*`, `GET`/`SET`/
`TREE`/`STAT`, `SHARE_GET`/`SHARE_PUT`/`ATTACH`, `codex recall`, `codex audit`). `srv/cpu`'s IDL
is written and marked a placeholder — nothing serves it until ORD-207.

## The CLI domains → `srv` entries

| CLI domain | entry | notes |
|---|---|---|
| `codex models …` | `srv/models` | the `MODEL_*` ops, the roster, serving (§30) |
| `codex job …` | `srv/jobs` | `JOB_START`, `JOB_STATUS`, `JOB_CANCEL` |
| `codex get` / `set` / `tree` (the `graph` domain) | `srv/graph` | `GET`/`SET`/`TREE`/`STAT` with `domain: graph` |
| `codex recall …` | `srv/recall` | the hindsight bank |
| `codex audit …` | `srv/audit` | the audit chain (§19.6) |
| `codex net share …` | `srv/shares` | `SHARE_GET`, `SHARE_PUT`, `ATTACH` |
| — (ORD-207) | `srv/cpu` | placeholder: the compute plane |

## The surfaces (one table, four views)

1. **`codex srv list [--json]` / `codex srv describe <name> [--json]`** — the front hands `srv`
   to the engine (`codex-daemon/src/verbs/srv.rs`); text list (NAME, STATUS, ENDPOINT, GRANTS)
   or `{count, entries:[{name, endpoint, idl, grants, status}]}`; `describe` prints the status
   header and the IDL document (or the entry record with `--json`); an unknown name is
   `E_NOT_FOUND` with the entry list.
2. **The graph domain `srv`** (`codex_netnode::srv::SrvResolver`; `srv` added to
   `KNOWN_DOMAINS`, 19): `codex get srv/models` → the entry record, `codex get srv/models.idl`
   → the IDL text, `codex get srv/models.status` → `live`, `codex tree srv` → the seven entries.
   The front hands `srv…` reads to the engine (`ENGINE_ROOTS` += `srv`), which mounts the
   resolver; the front's `get` also accepts the control-FS spelling `srv/<name>`.
3. **The control filesystem** (`codex-vfs` `GraphSource`): `/srv` lists the entries as files;
   `/srv/<name>` reads the status header, endpoint, grants and the IDL document; read-only (a
   write or create under `srv` is `EROFS` even with `--rw`); the resolver is mounted on the
   source's graph so the domain resolves as cells too.
4. **RPC** (`codex-netnode`): `SRV_LIST`, `SRV_DESCRIBE` in `OPS` + `IMPLEMENTED`, gated by the
   `srv.read` capability (default deny, audited); client `srv_list()` / `srv_describe(name)`;
   remote resolution `node.<alias>.srv` and `node.<alias>.srv.<name>` in `RemoteBackend` under
   `srv.read` (the peer's `SRV_LIST` / `SRV_DESCRIBE`), `E_NOT_FOUND` for an unknown entry.

## Help

`codex help srv` (the `srv` domain: `list`, `describe`, examples) is in the help registry
(`crates/codex-cli/src/help.rs`: domain `srv` + three `Cmd` rows) and the registry/clap
agreement test stays green.

## Scope notes

- The order named `crates/codex-netnode/src/**`, `crates/codex-vfs/src/**`,
  `crates/codex-cli/src/**`, `crates/codex-client/**`, `crates/codex-cli/tests/**`, docs.
  Also touched, necessarily: `crates/codex-graph/src/graph.rs` (`KNOWN_DOMAINS` + `"srv"`),
  `crates/codex-daemon/src/verbs/{srv.rs,mod.rs,engine_read.rs}` + `codex-daemon/src/main.rs`
  (the moved verb seam: `srv` is an engine verb, like `mount`), `crates/codex-client/src/graph.rs`
  (`srv/<name>` normalization in the read path).
- `crates/codex-netnode` is the crate that owns the table: `codex-vfs` depends on it and
  `codex-graph` does not (a `srv` resolver in `codex-graph` would need a dependency edge the
  layering forbids), so `codex-graph` only learns the domain name.

## Carried

- `srv/cpu` stays a placeholder until ORD-207 (its IDL is fixed; nothing serves it).
- No per-entry access control beyond `srv.read` for the registry itself: the entry `grants` are
  the capability names the netnode gate already uses; listing the registry is one capability.
- `node.<alias>.srv.<name>` resolves the entry record (with the IDL); it does not proxy the
  entry's own methods — a remote `models` call still goes through `node.<alias>.models.*` /
  `MODEL_*`.
- The control FS `srv/<name>` files are the volume-root view only (a `graph:<domain>` volume
  rooted elsewhere does not carry them).
