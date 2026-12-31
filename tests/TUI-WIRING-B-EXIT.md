# TUI wiring B — exit (T182 / ORD-178)

The workspace finished: the live lazygit pane, pointer completeness, gradients at every spot, the
nerd-font tier offer, the location cursor, and real-terminal NFR measurements.

## What was built

| # | Piece | Where |
|---|---|---|
| 1 | **Live lazygit run** — `:git` / `:lazygit` spawns `lazygit` on PATH in the native pane through the PTY relay; input/output relayed; exit code recorded; absent → message, no panic. | `crates/codex-tui/src/{live.rs, interactive.rs, app.rs}` |
| 2 | **Pointer completeness** — wheel scroll in the view body (per-view offset), find cursor and jobs selection; per-row modal hits (`modal:find:<section>:<row>`, `modal:jobs:<row>`); click focuses the clicked row (`find.active`/`find.cursor`, `sheet_selected`). | `crates/codex-tui/src/{app.rs, render.rs, find.rs}` |
| 3 | **Gradients** — top bar, modal header row (find, jobs, glyphs), focused pane title tab (§21.16.4), background-only, depth-aware, flat pairs and 16-colour paint nothing. **Nerd tier** — `nerd_tier_offer` metadata + `config fonts install --nerd-tier` offer (external fetch with consent, no payload bundled). | `crates/codex-tui/src/{depth.rs, render.rs, fonts.rs}`, `crates/codex-cli/src/{fonts_cmd.rs, cli.rs, main.rs}` |
| 4 | **Location cursor** — `dir` abbreviated, `loc` from `loc_segment` (both notations), prompt prefix line when wired; snapshot/unwired unchanged. | `crates/codex-tui/src/{live.rs, render.rs, cursor.rs, app.rs}` |
| 5 | **Real-terminal NFR** — `benches/TUI-NFR.md` (idle CPU, input latency, frame budget, host/commit/date); `codex tui --bench-frames N`. | `benches/TUI-NFR.md`, `crates/codex-cli/src/tui_cmd.rs` |
| 6 | **Planes unset** — Ctrl+U stages `(unset)` → `Op::SetRemove` with the `before` word; fish cell `root.<VAR>`. | `crates/codex-tui/src/planview.rs`, `crates/codex-cli/src/env_cmd.rs` |
| 7 | **Docs** — `plans/TUI-WIRING-B-RESULTS.md`, record D316, this doc, NEXT-STEPS, order ACK/RESULT. | `docs/implementation/…` |

## Acceptance

| # | Acceptance | Verdict | Evidence |
|---|---|---|---|
| 1 | With a fake `lazygit` on PATH the trigger spawns it in the pane through the PTY relay and the pane shows its output; absent, the trigger reports it cleanly | **PASS** | `crates/codex-cli/tests/tui_wiring_b.rs::lazygit_runs_in_the_pane_through_the_pty_relay_and_absent_reports_cleanly`: a fake `lazygit` script printing `lazygit fake ready`/`lazygit fake done` is spawned via `cmd:git` in the harness and its output is on the rendered pane; with no lazygit on PATH the screen shows `lazygit not found on PATH` and the harness exits 0 (no panic). |
| 2 | Wheel scroll moves the view; clicking inside the modal focuses the clicked item/field | **PASS** | `crates/codex-tui/tests/tui_wiring_b.rs::wheel_scrolls_the_view_body_and_a_click_in_a_modal_focuses_the_clicked_row`: WheelDown moves the sessions body to `session-row-03`, WheelUp returns; a click on the `modal:find:configs:<row>` hit sets `find.active = Configs` and `find.cursor = row`; a click on `modal:jobs:2` sets `sheet_selected = Some(2)`. |
| 3 | Gradients render at every §21 spot the theme token defines; `config theme check` unchanged (AA lint still passes for all 25); the nerd-font tier is offered by `config fonts install` (external fetch with consent, or recorded blocker) | **PASS** | `crates/codex-tui/tests/tui_wiring_b.rs::gradients_render_at_the_three_chrome_spots_and_degrade_by_depth`: a high-contrast test theme ramps at the top bar row, the find modal header row and the focused pane title tab; at 16 colours the top bar is flat; a ΔE < 8 pair is flat by rule. `crates/codex-cli/tests/tui_wiring_b.rs::config_fonts_install_offers_the_nerd_tier_with_an_external_fetch`: `config fonts install --family "JetBrains Mono" --nerd-tier` prints the offer (tier `nerd`, nerd-fonts releases source, `payload bundled in this build: false`, `consent: required`); `--yes` exits 1 with the external-fetch message (blocker recorded in D316); the stub dry-run installs and echoes the offer; `config theme check` prints 25 `AA ok` lines + 2 passthrough. |
| 4 | The location cursor appears in the prompt and the bars in both notations (graph-dot, fs-slash) | **PASS** | `crates/codex-tui/tests/tui_wiring_b.rs::the_location_cursor_appears_in_the_prompt_and_the_bars_in_both_notations`: `LocationCursor::both("sys.devices", cwd)` renders `▦ sys.devices` and `▸ ~/codex-engine` in the prompt prefix, `loc_segment` returns `▦ sys.devices` (graph) and `▸ ~/codex-engine` / `f:~/codex-engine` (fs, ASCII); the rendered workspace shows both in the prompt; an unwired `App::new()` has no prefix. `crates/codex-cli/tests/tui_wiring_b.rs::the_location_cursor_shows_in_the_harness_prompt_and_bars`: the live harness screen shows `▸ ~/work` in the prompt and `~/work` + `entries` in the bars; snapshot keeps `/Users/mds/codex-engine`. |
| 5 | Real-terminal NFR numbers recorded with host/commit/date (idle CPU, input latency, frame budget); the M5.5/M5.7 wiring tests still pass | **PASS** | `benches/TUI-NFR.md`: host Apple M1 arm64, macOS 27.3.1, rustc 1.101.0, commit `786d465`, 2026-12-31; idle CPU 0.59 % / 0.79 % over 10.14 s PTY windows; input latency median 0.09/0.12 ms, p95 0.21/0.18 ms (24 samples each); frame budget avg 2.79–3.16 ms, p95 5.21–5.85 ms, max ≤ 11.22 ms at 120×40, avg 2.37 ms at 100×28 (budget 16.7 ms). `tui_wiring.rs` (T181 wiring) and the M5.5/M5.7 suites pass; `crates/codex-cli/tests/tui_wiring_b.rs::the_frame_budget_bench_renders_the_wired_workspace_and_reports_milliseconds` pins the bench output. |
| 6 | `cargo fmt --check`, `clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace --no-fail-fast` green; exit doc; record D0316; `## ACK` / `## RESULT`; commit + push `main` | **PASS** | `cargo fmt --all -- --check` clean; `cargo clippy --workspace --all-targets -- -D warnings` clean; `cargo test --workspace --no-fail-fast` **1234 passed, 0 failed** (prior 1226 + 4 `codex-tui/tests/tui_wiring_b.rs` + 4 `codex-cli/tests/tui_wiring_b.rs`); this doc; D316; `## RESULT`; commit on `main` (push left to the researcher). |

## Notes

- The nerd-tier install blocker is recorded: no font payload ships in-repo; the install path is an
  external fetch with consent and a licence check, offered as metadata by `config fonts install
  --nerd-tier` and refused cleanly when `--yes` is given without a bundled payload.
- Fish `-=` removes the value word through the gate but keeps `set -x PAGER` (empty declaration);
  the plane view stages `Op::SetRemove` with the variable's `before` word, and fish cells are
  `root.<VAR>`.
- Still carried: an actual external font fetch with consent/licence gate; lazygit optional on
  PATH (absent is reported, never required).
