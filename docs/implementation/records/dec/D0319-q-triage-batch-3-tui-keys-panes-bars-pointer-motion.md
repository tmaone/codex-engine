---
id: "D319"
type: "dec"
title: "Open-question triage batch 3 (the TUI: keys, panes, bars, pointer, motion) \u2014 Q19, Q20, Q21, Q22, Q23, Q24, Q33, Q34, Q39, Q40, Q41, Q67, Q69, Q88, Q89 closed on the researcher's recommendations under the owner's delegation of 2026-12-31"
status: "agreed"
defined_in: "Annex F — Open questions"
reason: "Owner delegation 2026-12-31 (open questions decided by the researcher); Q-TRIAGE.md batch 3"
refs: ["F"]
---

Owner delegation (2026-12-31): the owner trusts the researcher's judgement for the open
questions and leaves them to be decided as they become evident; preference-based amendments
can follow later. Each answer follows the spec's stated default and the shipped
implementation; the full sheet is `docs/implementation/plans/Q-TRIAGE.md`.

- **Q19** — Which pane-focus keys can be promised across terminals? → **today: the `codex` preset (Ctrl+F find · Ctrl+Tab next · Alt+hjkl focus · Alt+Shift+hjkl resize · Alt+z zoom · Ctrl+Space recall · Ctrl+Shift+P palette · Ctrl+Shift+J jobs) + `tmux` and `zellij` presets. rec: confirm the three presets; document the per-terminal caveats.**
- **Q20** — Which tools are hosted as programs and which get native panes? → **interactive programs hosted in relay panes; graph/planes/sessions/jobs/metrics native.**
- **Q21** — Are micro-panes on by default? → **on when the pane has room; off below 80 columns.**
- **Q22** — What fits in the default bars at 80 columns? → **priority order as shipped — `state`, `loc`, `dir`, `clock`; the rest drop by priority.**
- **Q23** — How much scrollback does a relay pane keep? → **a 10,000-line ring per relay pane.**
- **Q24** — Graphics protocols (sixel, kitty, iTerm) in relay, or only in handover? → **handover only.**
- **Q33** — Is the echo on by default, and in which form? → **on, single-line.**
- **Q34** — Which glyph tier is the default on a terminal that declares nothing? → **today: `unicode` (app default). rec: confirm `unicode` (`ascii` only when the theme says so).**
- **Q39** — Is the pointer on by default? → **today: `auto`. rec: auto — on when the terminal reports mouse support.**
- **Q40** — Is `depth.edge` (the soft shadow) on in the default theme? → **on in `full` motion, off in `reduced` / `none`.**
- **Q41** — Is the second view announced in C44 the natural-language view of the next round? → **defer (not v1).**
- **Q67** — Motion default? → **today: `full`. rec: confirm `full`.**
- **Q69** — Should the status line animate when idle? → **no.**
- **Q88** — How many candidates in the popup? → **8.**
- **Q89** — Does Enter accept ghost text? → **no — Tab accepts; Enter never (R181).**

Closes Q19, Q20, Q21, Q22, Q23, Q24, Q33, Q34, Q39, Q40, Q41, Q67, Q69, Q88, Q89 (Annex F 'Decides' column updated to point here).
