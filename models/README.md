# models/

**Start here: [models.md](models.md)** — the single page that describes the model domain in
practice (SR-16 → §30.13–§30.18): classes, the adopted roster, your machine's fit, what to run
for what, and the commands.

- [models.md](models.md) — the one-page SR in practice (mocked at the post-M3.5 state; verified as
  the milestones land)
- [findings.md](findings.md) — what we searched, considered, measured and rejected, including
  the counter-examples
- [benchmarks.md](benchmarks.md) — the measured numbers and matrices

This folder is the human front of the `models` domain: amend and re-tune it as findings land
(SR-16; D268).

`roster_table.py` regenerates the generated roster table in `models.md` from `codex models list --json` (M3.5 part 1).
