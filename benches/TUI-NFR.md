# TUI NFR measurements — real terminal session (T182 / ORD-178)

Measured on the real workspace (`codex tui`, the wired interactive default) on a PTY, not a
simulated loop. Numbers are from the runs recorded below; budget is §21 NFR frame budget 16.7 ms
(60 fps).

| Field | Value |
|---|---|
| Host | Apple M1 (arm64), macOS 27.3.1, Darwin 27.3.0 |
| Toolchain | rustc 1.101.0 (Homebrew), debug build (`target/debug/codex`) |
| Date (UTC) | 2026-12-31 |
| Commit | `786d465` (T181 sign-off; measurements taken with the T182 working tree) |
| Terminal | PTY 100×28 (input/idle), 120×40 and 100×28 (frame budget) |

## Measured numbers

**Idle CPU** (workspace open, no input, `ps -o time=` sampled over a 10.14 s window):

| Run | idle CPU |
|---|---|
| 1 | 0.59 % |
| 2 | 0.79 % |

**Input latency** (PTY write of one character → first output bytes read back; 24 samples):

| Run | median | p95 | max |
|---|---|---|---|
| 1 | 0.09 ms | 0.21 ms | 24.64 ms (first sample, process still settling) |
| 2 | 0.12 ms | 0.18 ms | 14.39 ms |

**Frame budget** (`codex tui --bench-frames 200 --snapshot WxH`, wired workspace with the graph
pane, bars and the three metric widgets):

| Size | avg | p95 | max |
|---|---|---|---|
| 120×40 (run 1) | 2.79 ms | 5.33 ms | 8.01 ms |
| 120×40 (run 2) | 3.16 ms | 5.85 ms | 11.22 ms |
| 120×40 (run 3) | 3.10 ms | 5.21 ms | 8.67 ms |
| 100×28 | 2.37 ms | 4.60 ms | 5.85 ms |

All measured frames are within the 16.7 ms budget (avg ≈ 3 ms at 120×40, debug build).

## How to reproduce

- Frame budget: `codex tui --bench-frames 200 --snapshot 120x40` (prints avg/p95/max ms).
- Idle CPU and input latency: a PTY script — spawn `codex tui` under a PTY at 100×28, wait for the
  first frame, sample `ps -o time= -p <pid>` twice 10 s apart, then write one byte at a time to the
  master and time the first read back.
- The earlier loop/simulated numbers (M5.5/M5.7 harness) are superseded by these runs for the
  interactive default; the harness tests remain the regression gate.
