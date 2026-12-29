---
id: "D159"
type: "dec"
title: "D159 — the standard preamble is P2 (role+task). Measured on 2B, 150 docs: | Level | valid "
status: "agreed"
defined_in: "§R"
status_cell: "agreed"
refs: ["Q"]
---

**D159 — the standard preamble is P2 (`role+task`).** Measured on 2B, 150 docs:

| Level | valid % | trunc % | recall long % | dash % | invented % | median s |
|---|---|---|---|---|---|---|
| P0 none | 98.7 | 1.3 | 48.5 | 97.3 | 22.9 | 8.91 |
| P1 role | 90.0 | 10.0 | 39.3 | 96.0 | 23.5 | 10.48 |
| **P2 role+task** | **100.0** | **0.0** | **84.9** | **99.4** | **10.2** | **8.14** |
| P3 role+task+system | 100.0 | 0.0 | 85.3 | 99.7 | 16.9 | 7.42 |

The task description is the whole effect (P2−P0 = +36.4 long recall, −12.7 invented). A role
sentence *alone* is worse than nothing (P1: −8.7 valid, −9.2 recall). The system-context sentence
adds +0.5 recall and +6.7 invented → **ship P2, drop P3**. Cross-model at P2 (matched 50 docs):
0.8B 50.6 % recall / 83.6 % dash; 2B 80.4 % / 99.9 % / 17.7 % invented / 9.95 s; 4B 83.0 % / 100 % /
5.2 % invented / 18.2 s (3.15 GB RSS).
