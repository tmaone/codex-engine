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

## RESULT
