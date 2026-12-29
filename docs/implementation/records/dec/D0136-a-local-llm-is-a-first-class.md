---
id: "D136"
type: "dec"
title: "A local LLM is a first-class optional component; its output is constrained (grammar/JSON S"
status: "agreed"
defined_in: "§E.1"
status_cell: "agreed (r15)"
reason: "round 15"
reversal: "If constrained decoding proves too weak for 0.8B, the max default moves to 2B or grammar-only"
refs: ["B.6", "N.2"]
---

A local LLM is a first-class optional component; its output is constrained (grammar/JSON Schema) to typed contracts, never argv; every use degrades to grammar/lexical without it
