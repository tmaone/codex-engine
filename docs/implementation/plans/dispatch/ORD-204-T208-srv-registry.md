# ORD-204 — T208: U2 — the `srv` registry (Plan 9 `/srv`)

status: queued · milestone: M10.2 (2-R102 §3.2, 2-R101 §11) · refs: 2-R102 §3.2, `protocol.rs` (net ops), §6.3 (control FS)

**Goal**
1. **`srv` as the node capability context**: entries `srv/cpu` (placeholder until ORD-207), `srv/models`,
   `srv/jobs`, `srv/graph`, `srv/recall`, `srv/audit`, `srv/shares` — each `{ name, endpoint, idl,
   grants, status }`. An entry's **IDL** is a Varlink-shaped text document (name, description,
   methods with in/out field lists, errors) — our format, our wire.
2. **Control FS view**: `srv/<name>` under the graph control filesystem — read returns the IDL +
   status (read-only); `codex get srv/models` works through the existing control FS path.
3. **RPC**: `SRV_LIST`, `SRV_DESCRIBE` (and remote resolution `node.<alias>.srv.<name>`); the CLI
   domains map to `srv` entries (a table in the results: `codex models …` → `srv/models`, etc.).
4. **`codex srv list [--json] | describe <name> [--json]`**; help page; `codex srv` domain listed.
5. Docs: `docs/implementation/plans/SRV-REGISTRY-RESULTS.md`, record `D0353`, `tests/SRV-REGISTRY-EXIT.md`.

**Scope**: `crates/codex-netnode/src/**`, `crates/codex-vfs/src/**` (control FS), `crates/codex-cli/src/**`,
`crates/codex-client/**`, `crates/codex-cli/tests/**`, docs above.

**Acceptance**: `codex srv list` shows the entries; `srv/<name>` readable in the control FS; IDL text
for each entry; remote `node.<alias>.srv.<name>` resolves with a grant; fmt/clippy/tests green;
exit doc; record D0353; ACK/RESULT; commit + push `main`.

## ACK

Executor: development session (sequential, `main`), 2027-01-01. Goal: U2 — the `srv` registry as
the node capability context (`srv/cpu` placeholder, `srv/models`, `srv/jobs`, `srv/graph`,
`srv/recall`, `srv/audit`, `srv/shares`; each `{ name, endpoint, idl, grants, status }` with a
Varlink-shaped IDL); the control FS view `srv/<name>` (IDL + status, read-only) and
`codex get srv/models`; the RPC `SRV_LIST` / `SRV_DESCRIBE` and remote `node.<alias>.srv.<name>`;
`codex srv list|describe [--json]`, the help page and the domain listing; docs
`SRV-REGISTRY-RESULTS.md`, D0353, `tests/SRV-REGISTRY-EXIT.md`. Out of scope: `data/`, secrets,
the GPU job, other orders' files.

## RESULT

Delivered; D0353; results `docs/implementation/plans/SRV-REGISTRY-RESULTS.md`; exit
`tests/SRV-REGISTRY-EXIT.md`.

1. **The registry** (`crates/codex-netnode/src/srv.rs`): seven entries — `cpu` (status
   `placeholder`, ORD-207), `models`, `jobs`, `graph`, `recall`, `audit`, `shares` — each
   `{ name, endpoint, idl, grants, status }`; the IDL is a Varlink-shaped text document
   (`interface srv.<name>`, `type`s, `method`s with in/out fields, `error`s) documenting the ops
   that serve the entry; `describe_text` renders the status header + the IDL (shared by the CLI
   and the control FS).
2. **Views of one table**: graph domain `srv` (`SrvResolver`, `srv` added to `KNOWN_DOMAINS`,
   19, mounted by the engine read path, the mount daemon's graph source and the netnode
   server's graph read) → `codex get srv/models`, `codex get srv/models.idl`,
   `codex tree srv`; control FS `GraphSource`: `/srv` lists the entries as files, `/srv/<name>`
   reads the IDL + status, read-only even with `--rw`; `codex get` accepts `srv/<name>` as well
   as `srv.<name>`.
3. **RPC**: `SRV_LIST`, `SRV_DESCRIBE` in `OPS` + `IMPLEMENTED`, gated by `srv.read` (default
   deny, audited; `E_NOT_FOUND` for an unknown entry); client `srv_list()` /
   `srv_describe(name)`; `node.<alias>.srv` and `node.<alias>.srv.<name>` in the remote backend
   under `srv.read` (two-node test: denied without the grant, then the entry and the list arrive,
   audit records `srv.read`).
4. **CLI**: `codex srv list [--json]` and `codex srv describe <name> [--json]` (engine verb,
   `codex-daemon/src/verbs/srv.rs`; the front hands `srv` off); help domain `srv` (`list`,
   `describe`, examples); the domain → entry table is in the results doc.
5. **Touched beyond the order's list (necessary)**: `crates/codex-graph/src/graph.rs`
   (`KNOWN_DOMAINS`), `crates/codex-daemon/**` (verb seam and the engine read path),
   `crates/codex-client/src/graph.rs` (`srv/<name>`).
6. **Carried**: `srv/cpu` placeholder until ORD-207; the registry is one capability (`srv.read`);
   `node.<alias>.srv.<name>` resolves the entry record, not the entry's methods.
7. **Gates**: fmt exit 0; clippy exit 0; `cargo test --workspace --no-fail-fast` green: 245 rows, 1456 passed / 0 failed / 3 ignored;
   `python3 tools/docs/build.py` 929 records, only the pre-existing `Q01`. Commit on `main`, pushed.
