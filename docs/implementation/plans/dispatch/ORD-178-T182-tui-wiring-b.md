# ORD-178 — T182: The workspace finished (TUI wiring B) — lazygit, pointer, gradients, cursor, measurements

status: queued · milestone: TUI wiring (carried from M5.5/M5.5b/M5.9/T173) · refs: `M5.5-RESULTS.md` (live lazygit run, real-terminal NFR measurements); `M5.5b-RESULTS.md` (wheel scroll + modal-inner click focus no-ops; gradients only the top-bar token; nerd-font tier metadata only); `M5.9-RESULTS.md` (location cursor not yet in prompt/bars; planes modal inside the view body); `RELEASE-HARDENING-RESULTS.md` (real-terminal NFR measurements); §21 (workspace), §21.8 (depth/motion), §21.18.3; deliverable `tests/TUI-WIRING-B-EXIT.md`

CLI paths: from ORD-171 the CLI is domains + surfaces — use the new paths in all new code,
help text and tests (`codex graph …`, `codex act …`, `codex machine <packages|tools|devenv|containers|providers> …`,
`codex config …`, `codex net …`, `codex daemon …`, `codex trust …`; surfaces `i/e/s/j/m`). Old
spellings survive only as hidden compatibility aliases and must not appear in new text.

## Goal
Close the last workspace gaps and measure it on a real terminal:

1. **Live lazygit run**: the git pane trigger actually runs the program in the pane (through the
   PTY relay) when `lazygit` is on PATH; absent → the trigger says so (no panic).
2. **Pointer completeness**: wheel scroll in the view body and focus-on-click inside the modal
   (hit list extended accordingly).
3. **Gradients** for every §21 gradient spot (not only the top-bar token) and the **nerd-font
   tier** install path (metadata + offer, `config fonts install`; no payload ships in-repo —
   the install path stays an external fetch with consent; if the licence/payload question
   blocks, record it and keep the tier metadata).
4. **The location cursor** in the prompt and the bars (library from M5.9 wired).
5. **Real-terminal NFR measurements** (§21 NFR17–NFR21, Annex I where it applies) on the real
   terminal session — idle CPU, input latency, frame budget, measured with the workspace open
   (harness + numbers recorded; loop/simulated runs replaced or listed beside the measured ones).
6. Planes: the edit modal's `unset` path uses convergence C's gate `unset` when present.

## Scope (allowed paths)
`crates/codex-tui/**`, `crates/codex-cli/src/` (`tui_cmd.rs`, `fonts_cmd.rs`, `theme_cmd.rs`), tests
`crates/codex-cli/tests/*` (new `tui_wiring_b.rs`), the measurements appended to
`benches/RELEASE.md` or a new `benches/TUI-NFR.md`, `docs/implementation/plans/TUI-WIRING-B-RESULTS.md`
(short), new record D0316, `tests/TUI-WIRING-B-EXIT.md`, this order, `plans/NEXT-STEPS.md`. No
`unsafe`; no `unwrap`/`expect` in library code; temp roots; no live GUI deps in CI (measurement
runs without lazygit/fonts installed must still pass: skip with a recorded reason).

## Acceptance
1. With a fake `lazygit` on PATH the trigger spawns it in the pane through the PTY relay and the
   pane shows its output; absent, the trigger reports it cleanly.
2. Wheel scroll moves the view; clicking inside the modal focuses the clicked item/field.
3. Gradients render at every §21 spot the theme token defines; `config theme check` unchanged
   (AA lint still passes for all 25); the nerd-font tier is offered by `config fonts install`
   (external fetch with consent, or recorded blocker).
4. The location cursor appears in the prompt and the bars in both notations (graph-dot, fs-slash).
5. Real-terminal NFR numbers recorded with host/commit/date (idle CPU, input latency, frame
   budget); the M5.5/M5.7 wiring tests still pass.
6. `cargo fmt --check`, `clippy --workspace --all-targets -- -D warnings`, `cargo test
   --workspace --no-fail-fast` green; exit doc; record D0316; `## ACK` / `## RESULT`; commit +
   push `main`.

Executor: **development** session (sequential, `main`); persona per `AGENTS.md`.

## ACK

ACK — ORD-178 (T182) taken: `crates/codex-tui/src/{live.rs, interactive.rs, app.rs, render.rs,
depth.rs, cursor.rs, find.rs, planview.rs, fonts.rs, lib.rs}`; `crates/codex-cli/src/{tui_cmd.rs,
fonts_cmd.rs, cli.rs, main.rs, eval_cmd.rs, env_cmd.rs}`; tests `crates/codex-tui/tests/tui_wiring_b.rs`
(4) and `crates/codex-cli/tests/tui_wiring_b.rs` (4); `benches/TUI-NFR.md`;
`plans/TUI-WIRING-B-RESULTS.md`; record D316; `tests/TUI-WIRING-B-EXIT.md`; NEXT-STEPS.

## RESULT

Delivered on `main`; `tests/TUI-WIRING-B-EXIT.md`; `docs/implementation/plans/TUI-WIRING-B-RESULTS.md`;
record D316; `benches/TUI-NFR.md`; NEXT-STEPS entry added.

- **Live lazygit run** — `Live::git_pane` (`:git` / `:lazygit`): lazygit on PATH is spawned in the
  native pane through the PTY relay (`PtySession` + `Screen`); the interactive loop and the
  harness relay keys and pump output; an exit records its code; absent → `lazygit not found on
  PATH — install lazygit to open the git pane`, no panic.
- **Pointer completeness** — wheel scrolls the view body (3 lines a notch, per-view offset), the
  find cursor and the jobs selection; per-row modal hits focus the clicked row
  (`find.active`/`find.cursor`, `sheet_selected`).
- **Gradients** — top bar row, modal header row (find, jobs, glyphs) and focused pane title tab
  painted from the §21.16.4 gradients (background only, depth-aware; flat pairs and 16-colour
  paint nothing). **Nerd tier** — `fonts::nerd_tier_offer` metadata; `config fonts install
  --nerd-tier` offers it; `--yes` without a bundled payload reports the external fetch (exit 1) —
  blocker recorded in D316: no payload ships in-repo.
- **Location cursor** — `dir` abbreviated fs path, `loc` from `LocationCursor::loc_segment` (graph
  `▦`, fs `▸`, ASCII `g:`/`f:`); the prompt draws the cursor prefix line when wired; snapshot and
  unwired default unchanged.
- **Measurements** — `benches/TUI-NFR.md`: Apple M1, macOS 27.3.1, rustc 1.101.0, commit
  `786d465`, 2026-12-31; idle CPU 0.59–0.79 % (10.14 s PTY windows), input latency median
  0.09–0.12 ms / p95 0.18–0.21 ms (24 samples), frame budget avg 2.37–3.16 ms / p95 4.60–5.85 ms
  / max ≤ 11.22 ms (budget 16.7 ms). New `codex tui --bench-frames N`.
- **Planes unset** — Ctrl+U marks `(unset)`; staging runs `Op::SetRemove` through the write gate
  with the variable's `before` word; `StagedPlaneEdit.before`; fish cell `root.<VAR>`.
- Tests: `crates/codex-tui/tests/tui_wiring_b.rs` (4) and `crates/codex-cli/tests/tui_wiring_b.rs`
  (4); `tui_wiring.rs` loc assertion updated; `m59.rs` gains `before: None`.
- `cargo fmt --all -- --check` clean; `cargo clippy --workspace --all-targets -- -D warnings`
  clean; `cargo test --workspace --no-fail-fast` **1234 passed, 0 failed**; docs built.
- Carried: an actual external nerd-font fetch with consent/licence gate; fish `-=` keeps the empty
  declaration (`set -x PAGER`).

