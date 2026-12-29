---
id: "NFR11"
type: "nfr"
title: "Bounded work"
status: "agreed"
defined_in: "§C"
target: "every enumeration has a depth and entry cap (default depth 6, 5,000 entries per directory) and reports truncation; no unbounded recursive scan of `$HOME`"
measured_at: "code review + a synthetic 1M-entry tree"
refs: ["7.4", "G.1", "M.5"]
---

Bounded work — every enumeration has a depth and entry cap (default depth 6, 5,000 entries per directory) and reports truncation; no unbounded recursive scan of `$HOME`
