---
id: "D257"
type: "dec"
title: "M4 sign-off: agent surface met (R19, R21, G2); 701 tests; M4-RESULTS.md, tests/M4-EXIT.md; the M0–M4 chain of Ring 1 is complete — M8.5 (contract/top-down resolution) remains in Ring 1; carried forward: jobs run (M6), semantic recall (M3), elicitation shape, token expiry cleanup, flake watch"
status: "agreed"
defined_in: "Annex D"
reason: "M4-RESULTS.md"
refs: ["J.1", "17.2", "19.2"]
---

M4 closed 2026-12-30 (researcher sign-off `M4-RESULTS.md`; 701 tests green; records D251–D257; exit checklist `tests/M4-EXIT.md`; harness `crates/codex-cli/tests/m4_exit.rs`). Exit criteria met: (1) a Hermes-Agent-style client resolves, recalls and mutates a fish PATH end-to-end, one call each, confirm-token round trip where required; (2) a write outside the grant is refused `E_GRANT_DENIED` and changes nothing; (3) fmt/clippy/test/docs green, one binary, no `unsafe`. Requirements R19 (agent surface with structured output), R21 (per-agent identity, grants, audit; one shared graph), G2 (one deterministic step) closed. With M0, M1, M1.5, M2 and M4 the M0–M4 chain of Ring 1 (v1.0 Headless Kernel) is complete; **M8.5 (contract and top-down resolution — envelope + nodes + result chain, arbitration, slot resolver, net.* cells) is the remaining Ring 1 milestone and is not built yet** — v1.0 is not claimed here. Carried to OPEN-ITEMS: `jobs run`/scheduler (M6), semantic recall mode (M3), protocol elicitation form (structured `E_NEEDS_CONFIRM` payload is the recorded form), confirm-token files expire-only (cleanup by expiry), the codex-index flake watch, network peers as agents (M9.0).