# ORD-210 — T214: E1 — M3.5 part 2, the measured runs

status: queued · milestone: M3.5 part 2 (the gated remainder) · refs: `M3.5-DoR.md`, ORD-186/189 (harnesses), `eval/coding/GATE.md`

**Goal** — the measured part 2 the harnesses were built for: run the coding gate on a real model
from `/Volumes/ext/models` (`codex models run <id> --task <t>` → transcripts → the scorer → the
gate verdict with the frozen thresholds), the characterisation bench (`codex models bench`), and
the tuner `--measure` run; record every number with host, model hash, engine version; docs:
`docs/implementation/plans/M3.5-PART2-RESULTS.md`, record `D0359`, `tests/M35-PART2-EXIT.md`,
`benches/M3.5.md`; NEXT-STEPS.

**Scope**: `eval/coding/**`, `crates/codex-cli/tests/**` (only if a harness fix is needed),
docs above, `benches/M3.5.md`.

**Acceptance**: the gate verdict recorded against `GATE.md` (pass/fail per threshold, no threshold
moved); the characterisation table; the tuner measurements; fmt/clippy/tests green; exit doc;
record D0359; ACK/RESULT; commit + push `main`.

## ACK

## RESULT
