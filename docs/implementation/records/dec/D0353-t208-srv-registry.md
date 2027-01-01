---
id: "D353"
type: "dec"
title: "T208 (ORD-204) U2 — the srv registry: seven entries { name, endpoint, idl, grants, status } with a Varlink-shaped IDL, as a graph domain (srv.models / the control FS srv/<name> files), the SRV_LIST / SRV_DESCRIBE ops under srv.read, and node.<alias>.srv.<name>"
status: "agreed"
defined_in: "37.7 remote services; 2-R102 §3.2 the 2026 revival, §3.3 service protocols, §6.3 the control filesystem; 2-R100 §13.2 the graph"
reason: "ORD-204 (T208) delivered; tests/SRV-REGISTRY-EXIT.md; results docs/implementation/plans/SRV-REGISTRY-RESULTS.md"
refs: ["37.7", "2-R102", "2-R100"]
---

The implementation of ORD-204 / T208 (U2).

1. **The table** (`crates/codex-netnode/src/srv.rs`): `cpu` (placeholder, ORD-207), `models`,
   `jobs`, `graph`, `recall`, `audit`, `shares`; each `{ name, endpoint, idl, grants, status }`.
   The IDL is a Varlink-shaped text document in our format (interface `srv.<name>`, types,
   methods with in/out field lists, errors), documenting the ops that serve the entry.
2. **One table, four views**: the graph domain `srv` (`SrvResolver`; `srv` added to
   `KNOWN_DOMAINS` — 19 — and mounted by the engine read path, the mount daemon's graph source
   and the netnode server's graph read); the control filesystem's `srv` directory and
   `srv/<name>` files (IDL + status, read-only even with `--rw`); the RPC ops `SRV_LIST` /
   `SRV_DESCRIBE` under the `srv.read` capability; and `node.<alias>.srv[.<name>]` in the remote
   backend under `srv.read`.
3. **CLI**: `codex srv list [--json]`, `codex srv describe <name> [--json]`, the `srv` help
   domain; `srv` is an engine verb (the front hands it to `codexd`), and `codex get srv/models`
   (or `srv.models`) is handed to the engine read path. The front's `get` accepts the control-FS
   spelling `srv/<name>`.
4. **Capability**: reading the registry is one capability, `srv.read`, default deny and audited;
   the per-entry `grants` list the capability names the gate already uses for that entry's ops.
5. **Touched beyond the order's list (necessary)**: `crates/codex-graph/src/graph.rs`
   (`KNOWN_DOMAINS`), `crates/codex-daemon/**` (the engine verb seam and the read path),
   `crates/codex-client/src/graph.rs` (`srv/<name>`).
6. **Carried**: `srv/cpu` stays a placeholder until ORD-207; no per-entry grant on listing;
   `node.<alias>.srv.<name>` resolves the entry record, not the entry's methods.
