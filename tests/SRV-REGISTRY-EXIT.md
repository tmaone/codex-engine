# SRV-REGISTRY-EXIT — T208 (ORD-204) U2: the `srv` registry — exit

Date: 2027-01-01 · Order: ORD-204 · Record: D353 · Results:
`docs/implementation/plans/SRV-REGISTRY-RESULTS.md`.

## Acceptance (ORD-204) — Table A

| # | Criterion | Verdict | Evidence |
|---|---|---|---|
| 1 | `codex srv list` shows the entries; IDL text for each entry | **PASS** | `codex srv list` prints NAME/STATUS/ENDPOINT/GRANTS for `cpu, models, jobs, graph, recall, audit, shares`; `codex srv list --json` → `{count: 7, entries: [{name, endpoint, idl, grants, status}]}`; `codex srv describe models` prints the status header + the IDL (`interface srv.models`, `method ModelInfer(`, `error Quota`); every entry's IDL names its `interface srv.<name>` and lists methods (`crates/codex-cli/tests/srv_registry.rs::srv_list_shows_the_seven_entries_and_srv_describe_prints_the_idl`). |
| 2 | `srv/<name>` readable in the control FS; `codex get srv/models` works | **PASS** | `GraphSource` (codex-vfs): `/srv` lists the seven entries as files; `/srv/models` reads `srv/models — live` + endpoint + grants + the IDL; `getattr` is a file of that size; writes/creates under `srv` are `ReadOnly` even with `--rw`; `readdir("/srv/models")` is `NotDir`; `/srv/nope` is `NotFound` (`the_control_filesystem_reads_srv_entries_as_idl_plus_status_files`). `codex get srv/models` → the entry record JSON, `codex get srv/models.idl` → the IDL text, `codex get srv/models.status` → `live`, `codex tree srv --depth 1` lists the seven (`codex_get_reads_srv_through_the_graph_read_path`); the resolver is mounted by the engine read path (`codex-daemon/src/verbs/engine_read.rs`). |
| 3 | RPC `SRV_LIST`, `SRV_DESCRIBE`; remote `node.<alias>.srv.<name>` resolves with a grant; CLI domains mapped | **PASS** | `protocol.rs` `OPS` + `IMPLEMENTED` carry both ops; `server.rs` answers them under `srv.read` (default deny, audited; `E_NOT_FOUND` for an unknown entry); `client.rs` `srv_list()` / `srv_describe(name)`; `backend.rs` `node.<alias>.srv[.<name>]` under `srv.read`. Two-node test `crates/codex-cli/tests/m91a.rs::a_remote_node_serves_its_srv_registry_under_a_grant`: denied without the grant (`E_GRANT_DENIED`), then `node.a.srv.models` arrives with `interface srv.models` and `local:codexd/models`, `node.a.srv` lists the seven entries, `node.a.srv.nope` is `E_NOT_FOUND`, and the outbound audit records `srv.read`. The domain → entry table is in the results doc. |
| 4 | `codex srv list [--json] | describe <name> [--json]`; help page; `codex srv` domain listed | **PASS** | `crates/codex-client/src/cli.rs` (`Srv` + `SrvCommand`), `crates/codex-daemon/src/verbs/srv.rs`, `codex-cli/src/main.rs` (`srv` in `ENGINE_VERBS`), `codex-cli/src/help.rs` (domain `srv`, rows `srv`, `srv list`, `srv describe`); `codex help srv` prints the domain page; the registry/clap agreement test stays green. |
| 5 | fmt / clippy `-D warnings` / `cargo test --workspace --no-fail-fast` green; exit doc; record D0353; ACK/RESULT; commit + push `main` | **PASS** | `cargo fmt --all -- --check` exit 0; `cargo clippy --workspace --all-targets -- -D warnings` exit 0; `cargo test --workspace --no-fail-fast` green: 245 rows, 1456 passed / 0 failed / 3 ignored; `python3 tools/docs/build.py` 929 records, only the pre-existing `Q01`; this doc; D0353; ACK/RESULT in `dispatch/ORD-204-T208-srv-registry.md`; commit on `main`, pushed. |

## Table B — carried

| item | state | reason |
|---|---|---|
| `srv/cpu` | placeholder (ORD-207) | the IDL and the entry exist; nothing serves the compute plane yet. |
| per-entry grant on listing | not split | listing the registry is one capability `srv.read`; the entry `grants` name the existing capabilities of its ops. |
| remote method proxying via `srv` | not built | `node.<alias>.srv.<name>` resolves the entry record; the ops stay `node.<alias>.models.*`, `MODEL_*`, … |
| `srv/<name>` in a `graph:<domain>` volume | not carried | the control-FS files live at the volume root (`domain: None`). |
