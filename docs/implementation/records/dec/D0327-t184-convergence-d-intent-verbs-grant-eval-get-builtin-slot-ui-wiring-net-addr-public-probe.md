---
id: "D327"
type: "dec"
title: "T184 (ORD-180) Convergence D — eval grant gating for intent.run and runner steps, get(cell) graph-read builtin, graph-backed TUI slot candidates (ghost / popup / keys), net.addr.public opt-in probe cached with TTL and provenance, intent cell facets re-verified"
status: "agreed"
defined_in: "8 builtins; 14.5 the slot UI; 15 intent; 10.4 net.addr; R106, R116, R118, R181, Q89"
reason: "ORD-180 (T184) delivered; tests/CONVERGENCE-D-EXIT.md"
refs: ["8.2", "10.4", "14.5", "15.1", "15.9", "21.13", "21.20"]
---

ORD-180 delivered; `tests/CONVERGENCE-D-EXIT.md`; `docs/implementation/plans/CONVERGENCE-D-RESULTS.md`.

- **Grant.** `codex eval` / `eval -f` / stdin host is built with `grant = --grant` (default off);
  `CliHost::write_grant() = grant && !dry_run`; `intent.run` without the grant is the typed
  `E_VALIDATION` grant error; with `--grant`, `Engine::run_with` receives `allow_runners: true`
  and executes through the gate.
- **`get(cell)`.** New stdlib builtin (`Host::read_cell`, `Ctx::read_cell`,
  `CliHost::read_cell` over `Graph::resolve_str`): the cell's value as an eval value, absent cell
  → `null` (typed absence), other codes typed `E_*`.
- **Slot UI wiring.** `Live::refresh_slots` offers graph-backed candidates (command slot: `bin`
  children `installed`; path slot: directory children `from cell`), truncated to 5; one strong
  candidate is the ghost (Enter never accepts it), ≥ 2 open the popup with the `n/5` counter and
  evidence line; keys `Up`/`Down`/`Tab`/`BackTab`/`Ctrl+Space`/`Esc`/`Right`/`Ctrl+E` wired and
  the prompt-pane navigation keys take precedence over next-pane; fixed `type_char` ghost
  consumption and counter reset.
- **`net.addr.public`.** `codex-net::public`: opt-in (`net.public_probe = true` or
  `CODEX_NET_PUBLIC_PROBE=1`), plain-HTTP probe to a configurable URL, cached under
  `<state>/net/public_addr.json` for a TTL (default 300 s), provenance in `@desc_origin`
  (`generated` off / `probe` / `cached`), failure = null + reason with `@status` `probe-failed`,
  never a CLI error. `net.probe.enabled` follows the opt-in.
- **Intent facets.** Already in place from T170 (`Facet::Goal`/`Facet::Plan`, `IntentResolver`);
  re-verified via `codex graph get intent."<id>"@goal,@plan,@status --json`.
