---
id: "D316"
type: "dec"
title: "T182 (ORD-178) TUI wiring B — lazygit run in the pane through the PTY relay, wheel scroll and modal click focus, gradients at the three §21.16.4 chrome spots, nerd tier offered (external fetch with consent, no payload), location cursor in prompt and bars, real-terminal NFR numbers, plane unset through the gate's remove op"
status: "agreed"
defined_in: "21.16.4 gradients; 21.13.2 glyph tiers; 21.18.1-21.18.3 fonts; 21.20 location cursor; 21.13 pointer; 21.8 depth; 21 NFR budget"
reason: "ORD-178 (T182) delivered; tests/TUI-WIRING-B-EXIT.md"
refs: ["21.8", "21.13", "21.13.2", "21.16.4", "21.18.1", "21.18.3", "21.20", "21.14", "22.1"]
---

ORD-178 delivered; `tests/TUI-WIRING-B-EXIT.md`; `benches/TUI-NFR.md`;
`docs/implementation/plans/TUI-WIRING-B-RESULTS.md`.

- **Lazygit pane.** `Live::git_pane` (`:git` / `:lazygit`): looks `lazygit` up on PATH and spawns
  it in the native pane through `PtySession`/`Screen`; the interactive loop and the harness relay
  input and pump output; an exited program records its code; absent → a recorded message, no
  panic.
- **Pointer.** Wheel scrolls the active view body (3 lines a notch, per-view offset), the find
  cursor and the jobs selection; per-row modal hits (`modal:find:<section>:<row>`,
  `modal:jobs:<row>`) focus the clicked item.
- **Gradients.** Top bar, modal header (find, jobs, glyphs) and focused pane title tab painted
  from the §21.16.4 gradients (background only; computed at the app's colour depth; flat pairs
  and 16-colour depth paint nothing).
- **Nerd tier.** `fonts::nerd_tier_offer` metadata (tier `nerd`, Symbols Nerd Font Mono, OFL 1.1,
  upstream release source); `config fonts install --nerd-tier` offers it and, with `--yes` and no
  bundled payload, reports the external fetch instead of installing. Blocker recorded: no font
  payload ships in-repo; an external fetch with licence check stays out of scope.
- **Location cursor.** `Live::wire` sets `dir` (abbreviated fs path) and `loc`
  (`LocationCursor::loc_segment`, both notations); the prompt shows `prompt_prefix` when a cursor
  is wired; the unwired default prompt and the snapshot stay unchanged.
- **Measurements.** `benches/TUI-NFR.md`: idle CPU 0.59–0.79 %, input latency median
  0.09–0.12 ms, frame budget avg 2.37–3.16 ms / p95 4.60–5.85 ms / max ≤ 11.22 ms at 120×40; host
  Apple M1 macOS 27.3.1, rustc 1.101.0, commit 786d465, 2026-12-31. `codex tui --bench-frames N`
  reproduces the frame budget.
- **Planes unset.** The edit modal's Ctrl+U marks `(unset)`; Enter stages `Op::SetRemove` with the
  variable's `before` value through the write gate; `StagedPlaneEdit.before`; fish cell addresses
  are `root.<VAR>`.
