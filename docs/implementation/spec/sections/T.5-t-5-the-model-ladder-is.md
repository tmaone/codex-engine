### T.5 The model ladder is closed (`2-R36`)

14 candidates verified against Hugging Face, `config.json` and licences; 12 loaded in both engines
and were measured on the same 150-doc harness (matched 50 for all, 100 for 2B and LFM2.5-1.2B, 12
for Qwen3-1.7B, 6 for Nemotron — the last two loop to the cap). **Two dropped on facts**: the
Nanbeige4.3-3B is 4.17 B parameters (over the 4B ceiling; it loads) and the K2-Horizon-3.7B
`k2-horizon` architecture does not load in the pinned crate (and is 5.06 B). Licence is a column,
not a filter: qwen-research, lfm1.0 and the NVIDIA open model licence are measured with the
obligation recorded.

| Model (matched 50) | recall all / long % | invented % | median s | RSS MB |
|---|---:|---:|---:|---:|
| **Qwen3.5-2B** (standard) | **80.4 / 87.0** | 17.8 | 9.94 | 1,642 |
| **Qwen3.5-4B** (thorough) | **83.0 / 88.7** | 5.2 | 21.70 | 3,212 |
| Qwen2.5-Coder-3B | 75.7 / 75.9 | 22.6 | 11.16 | 2,492 |
| Qwen3-4B-Instruct-2507 | 75.5 / 77.3 | 3.1 | 12.32 | 3,730 |
| Ministral-3-3B | 74.5 / 77.3 | 8.3 | 11.93 | 3,078 |
| SmolLM3-3B | 71.1 / 73.7 | 1.0 | 8.59 | 2,603 |
| granite-4.0-h-micro | 70.5 / 74.3 | 8.8 | 18.23 | 2,163 |
| Phi-4-mini | 68.7 / 77.5 | 2.8 | 12.61 | 3,622 |
| LFM2.5-1.2B | 58.6 / 54.7 | 12.1 | 4.75 | 943 |
| granite-4.2-3b | 30.1 / 39.5 | 6.7 | 9.73 | 2,947 |

**Nothing reaches the 2B**; the 4B is the only model above it (+2.6 / +1.7 pp at the matched 50)
for **2.2× the latency and 3.2 GB RSS**. **D171 closed** on 100 docs: LFM2.5-1.2B is valid 100 %,
dash 99.3 %, invented-after-gate 0 and 2.0× faster (4.65 vs 9.28 s, 943 MB) but recall
**58.5 / 57.0 against 76.3 / 80.9 — −17.8 / −23.9 pp**; Qwen3-1.7B is valid 33.3 %, truncates
66.7 % at the cap, returns placeholders only (0 % recall) and takes 111 s/doc. The closed-world
gate still does the work: post-gate invented names are **0.0 % for every model** at ≤ 0.3 points
of recall. A future 1.2–1.7B candidate must reach valid 100 %, dash ≥ 99.3 %, invented-after-gate
0, recall ≥ 76 / 81 and ≤ 9.3 s median.
