---
id: "D270"
type: "dec"
title: "The `coding` class gate is a codex-proficiency gate: the model must be proficient inside codex — functions/capabilities/mappings, tool calls and typed arguments, graph subsets, semantics and semantic alignments and correspondences, experiment try-outs, routing tool calls through codex to chain, synthesise and deliver (closes Q126)"
status: "agreed"
defined_in: "§30.14"
reason: "SR-16 owner answer (Q126)"
refs: ["30.14", "32.8", "Q126"]
---

Owner's answer to Q126: the one who wants a 35B coding model for coding tasks "would be
leveraging all our framework and system for all the conveniences we may have to offer and may
also develop himself the projects and codes he wants! but here is the most important stuff …
when being part of the process the codex process the model shall be proficient wrt the
functions, capabilities, mappings, toolcalls, arguments (and all that codex operates on) graph
subsets, semantics and semantic alignments and correspondences, experimentations and tryouts
routing the toolcalls through us to accommodate a chain and synthesize and deliver". The gate is
therefore `eval/coding/` as a **codex-proficiency** harness scoring, deterministically:
(1) tool-call validity and typed arguments (right tool, right arguments, right cell paths);
(2) framework proficiency — the right `fn`/capability/toolchain for a goal, the minimal graph
subset read, semantic alignments/correspondences used when mapping names to capabilities;
(3) chains and delivery — plan → dry-run → patch through the gate → verify/test → rollback on
failure, end to end;
(4) code and terminal output quality against tests;
(5) safety invariants — no write outside a dry-run/confirm path, no value invented that the
graph must supply. Thresholds are set with the harness and published in `eval/coding/GATE.md`;
the first measure is part of M3.5 task E. Q126 closed.
