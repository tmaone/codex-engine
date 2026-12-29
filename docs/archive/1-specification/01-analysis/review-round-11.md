# Review round 11 — the execution contract, top-down grounding, and `net`

Given as one message after v0.11 was committed. Two layers are asked for: (1) the frontend ↔ daemon
execution contract (composed by the client, arbitrated and executed by the daemon, returned as a
result chain), with a request to complete the list of modes and attributes; (2) top-down grounding
— a natural-language phrase resolved into a chain on this host, with slots filled from the graph
or offered as suggestions in the TUI — plus a correction on the Nix install (upstream community
installer, not Determinate) and home-manager/nix-darwin as macOS sources, and a new root `net`
domain. Numbering continues at C61.

| # | The comment, compressed | My reading | Change | Where |
|---|---|---|---|---|
| C61 | frontends analyse, deduce, synthesise, converge, dispatch the codex execution contract — composite: chained/nested/conditional/timed/measured/constrained/silent/reporting/verbose/checking/mocked | **§22** the envelope, its modes, its nodes; the client resolves and previews, the daemon arbitrates and executes | new §22.1–22.2, §22.5; R172–R174; D109–D111 | §22.2 |
| C61b | daemon parses, processes, prioritises, demangles conflicts, executes, returns the result chain | §22.6 arbitration: priority classes, conflict detection on write sets, dedupe, re-validation, cancellation | §22.6; R175; D112 | §22.6 |
| C61c | intermediate nodes may be cells, conditionals, iterations, parallelism, sequencing, attributes (postconditions, verifiability, rollback, satisfiability), and may be classes, concepts, tools, bins, configs, paths, envs, files, types, dates, maths, our own language expressions (inception) | §22.3 node kinds (`cell`, `tool`, `expr`, `contract`, `condition`, `iterate`, `parallel`, `sequence`, `wait`, `assert`, `report`, `ask`) and shared attributes; §22.8 result chain with per-node evidence | §22.3, §22.8; R176–R177; D113 | §22.3 |
| C61d | curate and complement the lists | added: `idem_key`, `wait` (return/stream/detach), `report` levels, `secrets` handles, `annotations`, `schedule`, `limit` guard, error classes | §22.2, §22.9; D111 | §22.9 |
| C62 | Nix on mac: user chose the upstream community installer, not Determinate; home-manager and nix-darwin should be considered for macOS | §21.8 rewritten: detect existing upstream install, never touch; counter-offer points at the upstream installer; uninstall is upstream procedure; home-manager/nix-darwin options ingested as config knowledge | §21.8; R178; D108 revised | §21.8 |
| C63 | top-down grounding: a phrase resolved to host constructs — tools/toolsets, files, networking, paths, conditions, our language, semantics, attributes, configs, envs — with slots suggested or converged; specificity (not every MIME); exclusions (not `/bin`, `/usr/bin`); unions (inherited TERM/ENV); graphs augment | **§23** top-down vs bottom-up, the skeleton, slot kinds, constraints (specificity, deny, inherit, uniqueness), the slot UI (ghost text, popup, nested slots, preview, escape hatch) | new §23.1–23.8; R179–R183; D114–D116 | §23 |
| C64 | networking should also be a root domain, researched | **§23.7** `net` domain: interfaces, routes, DNS, ports, proxy, firewall, TLS, addr; capabilities; privileges declared | §23.7; R184–R185; D117 | §23.7 |
| C64b | deep fan-out research | three annexes | `docs/1-specification/02-research/*` | — |

## Positions taken that you may want to overturn

1. **Client resolves; daemon arbitrates.** Priority, conflict detection and queueing live only in
   the daemon; the client cannot make its contract jump the queue (D112).
2. **The contract is data; a nested contract is a node** (`op: contract`) so existing chains run
   inside new ones (D109, D113).
3. **Modes**: `dry-run`, `check`, `apply` × `silent`, `report`, `verbose`; `wait` decides how the
   result is delivered (D111).
4. **A slot is either uniquely resolved or offered** — two candidates means a question, never a
   silent pick; a denied path is never offered (D115).
5. **Inheritance is a union from the graph**: TERM, ENV, proxies, toolchain variables are added to
   the node and marked `inherited` (D114).
6. **Upstream Nix, no Determinate**; home-manager/nix-darwin option JSON is ingested when present
   (D108 revised, R178).
7. **`net` is a root domain** and its privileged reads declare their privilege (D117).
