---
id: "NFR82"
type: "nfr"
title: "The runtime path reuses the card-prefix state: a turn restores `state_seq` inste"
status: "agreed"
defined_in: "§T.1"
refs: ["30.7", "B.6", "T.4", "U.2"]
---

The runtime path reuses the card-prefix state: a turn restores `state_seq` instead of re-prefilling (measured 1.51 s vs 5.68 s, −73 %, prefill 0.09 s, bit-identical output)
