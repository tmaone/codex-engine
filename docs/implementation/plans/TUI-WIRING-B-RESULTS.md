# TUI wiring B — results (T182 / ORD-178)

Short record; the acceptance table with evidence is `tests/TUI-WIRING-B-EXIT.md`, the numbers are
in `benches/TUI-NFR.md`.

**What landed.**

1. **Live lazygit run** — `codex_tui::live::Live::git_pane`: `:git` / `:lazygit` looks `lazygit`
   up on `PATH` and spawns it in the native pane through the PTY relay (`PtySession` + `Screen`);
   `pump_host` / `host_input` relay output and keys in the interactive loop and the harness; an
   exited program records its code. Absent → `lazygit not found on PATH — install lazygit to open
   the git pane` in the pane body, never a panic.
2. **Pointer completeness** — the wheel scrolls the active view body (3 lines a notch, per-view
   offset `App::view_scroll`, clamped), moves the find cursor inside the find modal and the
   selection inside the jobs sheet; the render registers per-row modal hits
   (`modal:find:<section>:<row>`, `modal:jobs:<row>`) and a click focuses the clicked section and
   row (`find.active`/`find.cursor`, `sheet_selected`, highlighted in the sheet).
3. **Gradients** — every §21.16.4 chrome spot: the top bar row (`Gradient::bar`), the modal header
   row (`Gradient::modal_header`: panel → bg; find modal, jobs sheet, glyphs modal), the focused
   pane's title tab (`Gradient::focus_tab`: accent → accent blended 15 % toward bg, ≤ 30 cells).
   Background-only painting, computed at the app's colour depth; 16-colour and flat pairs (ΔE < 8)
   paint nothing. **Nerd-font tier** — `fonts::nerd_tier_offer` (tier `nerd`, face `Symbols Nerd
   Font Mono` OFL 1.1, upstream release source, `bundled_payload: false`, `external_fetch: true`,
   `consent_required: true`); `config fonts install --nerd-tier` prints the offer; `--yes` without
   a stub root reports the external fetch (exit 1, nothing fetched — the licence/payload question
   blocks shipping a payload in-repo, recorded in D0316); the stub dry-run still works.
   `config theme check` unchanged (25 themes AA ok + 2 passthrough).
4. **The location cursor** — wired in `Live::wire`: `dir` is the `~`-abbreviated fs path, `loc` is
   `LocationCursor::loc_segment` (`▸ ~/…` or `▦ sys.…`; `f:`/`g:` in ASCII); the prompt pane draws
   the cursor prefix line (`LocationCursor::prompt_prefix`, both notations when `both` is set);
   an unwired `App::new()` keeps the bare prompt (snapshot unchanged).
5. **Real-terminal NFR measurements** — `benches/TUI-NFR.md`: idle CPU 0.59–0.79 % (10.14 s
   windows), input latency median 0.09–0.12 ms / p95 0.18–0.21 ms, frame budget avg 2.37–3.16 ms
   / p95 4.60–5.85 ms / max ≤ 11.22 ms at 120×40 (budget 16.7 ms); host Apple M1, macOS 27.3.1,
   rustc 1.101.0, commit `786d465`, 2026-12-31. New `codex tui --bench-frames N` mode reproduces the
   frame budget.
6. **Planes unset through the gate** — the edit modal's `Ctrl+U` marks `(unset)`; staging it runs
   `Op::SetRemove` through the write gate with the variable's `before` value (the word the shell
   adapters remove) and `StagedPlaneEdit` carries `before`; the fish cell is now `root.<VAR>`
   (the file's own vocabulary) so the gate accepts the edit.

**Files.** `crates/codex-tui/src/{live.rs, interactive.rs, app.rs, render.rs, depth.rs,
cursor.rs, find.rs, planview.rs, fonts.rs, lib.rs}`,
`crates/codex-cli/src/{tui_cmd.rs, fonts_cmd.rs, cli.rs, main.rs, eval_cmd.rs, env_cmd.rs}`,
tests `crates/codex-tui/tests/tui_wiring_b.rs` (4), `crates/codex-cli/tests/tui_wiring_b.rs` (4),
`crates/codex-tui/tests/tui_wiring.rs` (loc assertion updated), `crates/codex-tui/tests/m59.rs`
(`before: None`), `benches/TUI-NFR.md`.

**Carried / notes.** Fish's `-=` removes the value word through the gate but keeps the empty
declaration (`set -x PAGER`); dropping the statement is the adapter's own decision, not the plane
view's. The nerd-tier install is offered and refused cleanly without a bundled payload — a real
external fetch (with consent and licence check) stays out of this order. Intermediate frames in
the bench are in-process renders (debug build), not a screen-recorder trace.

**Sign-off (2026-12-31).** Verified by the researcher: fmt clean, clippy `-D warnings` clean,
`cargo test --workspace --no-fail-fast` **1234 passed / 0 failed** (1226 + 8 net), exit doc rows
1–7 PASS, `benches/TUI-NFR.md` present with host/commit/date. Commit `26fee1d`. Closed — the
post-172 block is complete.
