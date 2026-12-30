---
id: "Q125"
type: "q"
title: "Does a binding ever target a third-party hosted model API (out of scope per §30.12) or only local models and codex network nodes?"
status: "open"
defined_in: "§30.15"
refs: ["30.15", "30.12", "30.17"]
---

§30.12 keeps the engine off external provider dependencies; §30.15/§30.17 make local targets and
codex network nodes the only targets. The question asks whether a user-owned hosted endpoint
(their own server outside a codex network) should be a target later — recommendation: no in v1;
revisit only with a new SR.
