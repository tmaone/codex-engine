# ORD-162 — T166: M5.5 — The terminal workspace (pane tree, PTY relay, micro-panes, bars, find, themes)

status: queued · milestone: M5.5 (v0.3, TUI family — re-ratified 2026-12-30: the family starts
now; `@desc`-dependent surfaces fall back until M3) · refs: Annex D M5.5 row; R44–R56; spec
§21.0–§21.9 (workspace §21.1, geometry/layers/focus §21.2, keys §21.3, four pane kinds §21.4,
hosting external TUIs §21.5, micro-panes §21.6, the two bars §21.7, themes §21.8, find modal
§21.9), §21.10 (idle), §21.13 (glyph/border tokens); `DEPENDENCIES.md` rows (ratatui 0.30.2 +
crossterm 0.29, portable-pty 0.9, vt100 0.18 or alacritty_terminal 0.26, nucleo/frizbee);
deliverable `tests/M5.5-EXIT.md`

## Goal
The **workspace**: a ratatui/crossterm TUI over the graph — pane tree + layers + key map +
focus/resize; **host pane relay** (`portable-pty` + VT emulator rendered in a pane) with the
handover fallback; **micro-pane engine** + 5 built-in triggers; the **two bars** from the segment
registry; the **find modal** (3 sections, dot narrowing, preview); theme tokens + 2 built-ins;
job rows + sheet. Includes the deferred M8.5 slice: the **ghost/popup** at the prompt with
**"Enter never accepts ghost"**, and the ambiguity counter from the slot resolver.

## Scope (allowed paths)
New `crates/codex-tui/**` (render model: panes, layout, keymap, bars, find, themes; ratatui
TestBackend-testable), `crates/codex-pty/**` (or inside codex-tui: PTY spawn, vt100 screen,
resize, handover), `crates/codex-cli/src/{tui_cmd.rs?, cli.rs, main.rs}` (a `codex tui` entry,
feature-gated if needed), `Cargo.toml` (`ratatui = "0.30"`, `crossterm = "0.29"`,
`portable-pty = "0.9"`, `vt100 = "0.18"`), `crates/codex-cli/tests/*` (headless render tests via
ratatui `TestBackend`; a PTY relay integration test with a tiny program, e.g. `sh -c 'printf …'`),
`README.md`, this order, `plans/NEXT-STEPS.md`, `tests/M5.5-EXIT.md`. No `unsafe` unless argued
FFI; no `unwrap`/`expect` in library code; no literal secret-shaped strings; tests never open a
real interactive TTY or the user's shell config.

## What to build (Annex D M5.5 row, in order)
1. **Pane tree + layers + key map + focus/resize** (§21.2–§21.3): layout tree (splits, sizes,
   tabs); layers; focus ring; the key map (Ctrl-b style prefix or the consecutive keys layer as
   §21.3 says); resize/aspect ratio handling.
2. **Host pane relay** (§21.5): spawn a program in a PTY (`portable-pty`), render it with the
   emulator model (`vt100` first; record if fidelity needs `alacritty_terminal`); forward keys
   when the pane is focused; clean exit/restore; **handover fallback** when the emulator cannot
   represent a feature (suspend and hand the terminal over, resume on exit).
3. **Micro-pane engine + 5 built-in triggers** (§21.6): a spec-driven small pane bound to a
   graph query, refreshed on a trigger (e.g. new listener → `net.port.listen`, job change, file
   event, …; the five names from the spec); the engine takes the query and render template from
   data.
4. **Two bars** (§21.7): built from the segment registry (top status, bottom prompt/key hints);
   segments are data (cwd, git, jobs, net, mem, time … from existing graph cells).
5. **Find modal** (§21.9): 3 sections (graph/commands/files as the spec names them), dot
   narrowing, preview; fuzzy matcher (nucleo-matcher; note the spike alternative frizbee in
   DEPENDENCIES — pick one and record); selecting a node can take an inline edit through the
   write gate (the dot-edit path).
6. **Prompt + ghost/popup** (M8.5 slice, R181): typed input with slot completion; the ambiguity
   counter `2/5` shown; ghost text is never accepted by Enter — only an explicit accept key does
   (test it headlessly: Enter inserts nothing, Tab/Right-as-configured accepts).
7. **Theme tokens + 2 built-ins** (§21.8): token set (colours, borders) with two built-in themes
   plus `theme = terminal`-style plain; glyph/border tokens per §21.13 (ASCII-safe defaults).
8. **Job rows + sheet** (§21.11): jobs from the M6 job store as rows; a sheet with status,
   last run, next run.
9. **Idle budget** (§21.10): idle event loop ≤ 1 % CPU (poll with a timeout; no busy redraws).

## Acceptance (Annex D M5.5)
1. `lazygit` (or the shipped test program in CI — never require lazygit on the runner) runs in
   a pane, resizes, exits clean, restores;
2. `Ctrl+F` finds `rg` → dots → edits `[ripgrep]` config inline and commits through the gate;
3. a new listener spawns its ports micro-pane within 1 s (fixture trigger);
4. idle ≤ 1 % CPU (as measured by the render loop test / documented bench);
5. Enter never accepts a ghost suggestion;
6. NFR17–NFR21 checked and recorded in the exit doc;
7. `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
   `cargo test --workspace --no-fail-fast` green (prior suite unchanged); `tests/M5.5-EXIT.md`;
   `## ACK` / `## RESULT`; commit + push `main`.

Executor: **development** session (sequential, `main`); persona per `AGENTS.md`.

## ACK

## ACK
ORD-162 (T166) acknowledged — development session, sequential, `main`.

## RESULT
T166 landed, commit recorded in `git log` (the session committed `feat(tui): M5.5 terminal
workspace`); `tests/M5.5-EXIT.md`; record **D0300**.

- New crate `codex-tui` (`ratatui 0.30`, `crossterm 0.29`, `portable-pty 0.9`, `vt100 0.18`,
  `nucleo-matcher 0.3.1`): `layout` (split tree, 20×4 min, adjacency focus, zoom, tabs),
  `keys` (codex/tmux/zellij presets, lock, Ctrl+\ quote, host-pane passthrough), `bars`
  (segment registry §21.7 + width classes), `micro` (data-driven engine; five built-in rules
  wired: ports.new_listener, proc.exit, search.progress, git.state, diff.pending; seven
  carried), `find` (four sections per §21.9, nucleo, dots, inline edit through the write gate),
  `prompt` (ghost/popup, ambiguity counter, Enter never accepts a ghost), `theme` (13 roles,
  glyph tiers, catppuccin-mocha + gruvbox-dark + terminal + mono, depth degradation, WCAG
  lint), `jobs` (rows + sheet from the job store), `pty` (relay + handover detection),
  `app`/`render`/`interactive` (state, TestBackend drawing, deadline loop).
- CLI: `codex tui [--triggers] [--keys] [--theme-lint] [--snapshot WxH] [--theme] [--preset]`.
- Tests: `codex-tui/tests/workspace.rs` (12), `codex-tui/tests/pty.rs` (5),
  `codex-cli/tests/m55_tui.rs` (5); workspace **1062 passed, 0 failed** (1040 + 22);
  fmt + clippy `-D warnings` clean.
- Deviations: find modal is four sections (§21.9 v0.3) not three; five of §21.6's twelve
  micro-pane rules wired; four palette chrome/error tokens lifted to pass the AA/3:1 lint.
- Carried: live graph loaders for find sections and bar segments; PTY wired into the App's
  interactive pass-through; lazygit not installed on this host (test program used); NFR17–NFR20
  p95 measurements; frizbee alternative.
