# Changelog

All notable changes to the specification and the repository are recorded here.
Format: [Keep a Changelog](https://keepachangelog.com/en/1.1.0/). Versions are *specification*
iterations; the software version starts at M0.

## [0.2] — 2026-12-20

Second synthesis: v0.1 plus the review-round-1 comments on §1–§6 (C1–C15).

### Added

- **§10 Language** — first-class scripting/evaluation language: AST, `let`/`fn`/`if`/`for`/`while`/
  `match`, closures, imports; user functions as nodes (`fn.user.*`); postfix application `v.name(args)`;
  typed switch schemas (`@switches`, `@help`) with the derivation chain recipe → carapace → `--help`
  → bounded learning; shell-compatibility levels L0–L3.
- **§9.8–§9.12** — resolution layers and the layer-pair table; components (`comp.<name>`) as a
  computed view of a facet + recipe + convention + package list, with `surface_kind`; session context
  `ctx.*`; first-class math, units and regex with named captures; domain registry (`dev`, `lib` as
  phase 2).
- **§16.4 Supported configurations** — declared default target set (any OS + Nix, fallback chain),
  support matrix, CI-run.
- **§16.5 Model tiers** — `full` and `lite` (≤ 300 MB) as separate index namespaces.
- D21–D28, plus D29 (provider defaults from the CLI survey) and D30 (carapace specs as a switch
  schema source); R31–R43; NFR13–NFR16; Q15–Q18.
- `docs/01-analysis/review-round-1.md` and `docs/02-research/modern-cli-landscape.md`
  (five survey passes; 59 shortlisted repositories checked against the GitHub API on 2026-12-20).

### Changed

- **§5** rewritten around placement by data flow: source operations in the daemon, value and display
  operations at the endpoint; §8.2 process model rewritten as one machine daemon (broker + tier-0
  index) with per-user session workers; §15.9 session isolation.
- NG1 (non-goal for now, but extensible), NG2 (declared default target set), NG3 (language is first
  class), NG6 (one daemon per machine).
- §9.7 provider table derived from the survey; §18 milestones M1.5 and M2.5; §19/§20/§21 renumbered
  from v0.1's §18/§19/§20 (old §10–§20 → §11–§21).

### Reversed

- **D2** (no embedded language, fixed verb set) — reversed by D23.

## [0.1] — 2026-12-20

Initial synthesis of the 8-turn design conversation: goals and non-goals, R1–R30, NFR1–NFR12,
D1–D20, Q1–Q14, verification log V1–V58, first specification (20 sections).
