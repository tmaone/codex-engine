---
id: "D265"
type: "dec"
title: "Qwen4-35B-A3B with Unsloth Dynamic v3.5 variants (UD-Q3_K_XL/UD-Q4_K_XL) is a candidate, not adopted: measure against the adopted 35B variant under the GPU lease (2-R98)"
status: "agreed"
defined_in: "§30.14"
reason: "SR-16"
refs: ['30.14', '30.16']
---

Recorded candidate: Unsloth Dynamic v3.5 (2026-12-28) dynamic quants of Qwen4-35B-A3B; 3-bit with the 11.5 GB engram on SSD is reported to run on 18 GB RAM. Test plan (after the GPU lease): extraction ladder + semantic subset + coding/terminal gate, tok/s, RSS, SSD behaviour, thinking length; adoption only after the numbers.
