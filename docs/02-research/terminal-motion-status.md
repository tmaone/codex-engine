# Terminal motion and the daemon status segment — round 8 research

Read 2026-12-21; host macOS 27.3/tmux 3.8a. **UNVERIFIED** = not primary-confirmed. Probe: `data/motion-probe.json`.

## 1 Perceived performance

Nielsen's limits (Usability Engineering 1993; NN/g rev. 2024-01-31): **0.1 s** feels instantaneous; **1.0 s** keeps the flow of thought (0.2–1.0 s is noticed as "working"); **10 s** keeps attention, beyond which a percent-done indicator *and* an interrupt are required. Nielsen cites Miller 1968 and Card et al. 1991. Card's Table 3 gives perceptual processing **0.1 s**, immediate response **1 s**, unit task **10 s**; the screen must be "repainted at least every .1 sec" for animation, and a governor *degrades render quality* if the cycle slips. Miller's 2 s target is a guideline.

| Wait | Feedback |
|---|---|
| < 0.1 s | result only |
| 0.1–1 s | none; start at 250 ms |
| 1–2 s | label + spinner |
| 2–10 s | looped + label + cancel (NN/g: 2–9 s) |
| > 10 s | percent/step + cancel + resume |

NN/g: percent-done ≥10 s; steps ("3 of 50") suit series; never stall, lie or reset. Material 3: indeterminate for unknown duration, determinate only for true totals. Skeletons suit content areas with known shape, not a status line (ECEC 2018: mixed, weak). Calm technology (Weiser & Brown, 1996-10-05): status is *periphery*; motion is the "unusual noise" that recruits attention — idle has none.

## 2 Terminal mechanics

| Implementation | Cadence |
|---|---|
| indicatif | ≤ **20 Hz** to stderr; steady tick caller-supplied |
| Bubble Tea `Dot`/`MiniDot` | **10**/**12 fps**; clack **80 ms** |
| lazygit spinner | **180 ms** (5.6 fps) |
| bubbles `progress` | **60 fps** spring — bars, not status |

Use **10 Hz** (braille 10 frames; blocks 8 at 120 ms; ASCII 4 at 100 ms); 60 fps suits springs, not status. ratatui flushes a diff, changed cells only. Probe: 160×50 truecolor frame = **296,341 B** (17.4 MB/s at 60 fps); 61 B one-cell diff (0.6 kB/s at 10 Hz) — **4,858×** smaller per frame. Bracket redraws in synchronized output (`CSI ? 2026 h/l`) where supported (Ghostty 1.0+, kitty, WezTerm, foot, iTerm2; tmux PR open, 3.8a **UNVERIFIED**). tmux `status-interval` (**15 s**) refreshes only tmux's status; tmux/screen re-parse every byte; screen support UNVERIFIED — keep 10 Hz, no whole-screen fades under `TMUX`/`STY`.

Reduced motion has **no terminal standard**. `NO_COLOR` (2017; rev. 2026-12-10) is colour only. `TERM=dumb` has no cursor addressing (host `infocmp`: no `cup`). VS Code has `terminal.integrated.tabs.enableAnimation`; no OS reduce-motion signal reaches terminal children (**UNVERIFIED**). WCAG 2.3.1 allows **≤3 general flashes/s**; a flash is opposing luminance changes ≥10 % (darker <0.80), area exception 0.006 sr (25 % of a 10° field). A 10 Hz braille cell passes; a full-bar inverse pulse does not.

## 3 Status-bar practice and prior art

One segment: **lead** phase, optional detail/count, queue; fixed numeric slots; abbreviate before ellipsis, never cut a number. Roles: `accent` active, `muted` waiting/ready, `success` done, `danger` failed; never colour alone. No text cross-fade: dim the changed span 80 ms, or reverse a changed count one frame. Percent **4 Hz**, spinner **10 Hz**, wait **1 Hz**, counts event + 250 ms debounce.

| Prior art | Behaviour |
|---|---|
| VS Code | status-bar/tab spinners; background-task mark; animation toggle |
| lualine | timers, default **1000 ms**, min 100 ms; unchanged values skipped |
| Emacs `mode-line-process` | process-status string ("Compiling"); text only |
| tmux | `status-interval` 15 s; no animation |
| lazygit / k9s | 180 ms spinner / header status, `refreshRate` **2 s** min |
| btop / htop | **2000 ms** / 0.1–10 s (`-d`; 1.5 s reported) |
| apt / dpkg | percent lines; `Dpkg::Progress-Fancy` optional bar |
| starship | prompt-time only; 30 ms scan, 500 ms command timeout |

Libraries: ratatui widgets do not animate; tachyonfx adds fades/sweeps; indicatif has multi-progress; lipgloss has none.

## 4 Effect vocabulary

| Effect | Verdict |
|---|---|
| SGR 2 dim, dim→normal | professional: change without movement |
| truecolor interpolation | sparingly; quantises in 256/16; never text |
| block wipe / sweep | overlay or new row, ≤120 ms |
| glyph cycling in a fixed cell | the spinner; the only loop |
| braille matrix | default; blocks/ASCII fallback |
| background pulse, reverse video | one frame on a count or selection; never a loop |
| typewriter, scramble, rainbow, bouncing bar, emoji, springs | cheesy; no state meaning or false progress |

Fluent (functional, natural, consistent, appealing) and Apple HIG ("make motion optional; be cautious … blinking") reduce to: motion must encode **state, position or causality**; >300 ms, bounce, overshoot, loops without work are out.

## 5 Motion system

A **20 Hz (50 ms)** transition tick runs only while live; spinner tick 10 Hz; **no timer at idle** (battery).

| Token | ms | Use | Easing |
|---|---|---|---|
| `t0 instant` | 0 | focus, theme, value ticks, reduced | — |
| `t1 tap` | 80 | key echo, selection, count pulse, dock | out |
| `t2 swap` | 120 | overlay, dim→normal, phase swap, toast | in-out |
| `t3 settle` | 200 | job start, sheet hide | out |
| `t4 slow` | 300 | ceiling; nothing in the bars | in-out |
| `t5 linger` | 600 | hold a completion glyph | — |

Enter: Material decelerate `cubic-bezier(0,0,0,1)` (Fluent `0.1,0.9,0.2,1`); exit: `cubic-bezier(0.3,0,1,1)`; move: standard `(0.2,0,0,1)`. At 20 Hz, 120 ms is two steps; easing only matters on position/surface; no springs.

Rules: user-caused starts same frame (≤16 ms p95), never delays it; background changes never move layout, animate once, coalesce >1 Hz; animate only while work runs; never animate characters. Reduced: `t0`, static `⠿`, numbers on change; `TERM=dumb`/non-TTY forces it; `NO_COLOR` drops colour only. Tests inject the clock: no tick at idle; golden frames at `motion=none`.

## 6 The daemon status segment

Top bar, **centre zone** (left: session/project/shell/toolchain/host; right: alerts). Alerts win; the centre abbreviates then drops detail. Click opens jobs sheet. ≤56 cells at ≥160 cols, e.g. `⠋ indexing 42% · fetching 3 · q 2 (1 other) · 4s`:

`<glyph> <lead> [· <detail>] [· q <n> [(<k> other)]] [· <wait>]`

Lead priority: **P0** own blocking query (`serving · 0.4s`, else `queued 2 · 4s`) → **P1** own running job → **P2** machine work (lead, then `+2`) → **P3** own queue when alone → **P4** `● ready`. Queue token rides with any lead. P0 preempts instantly; lower preemption needs 500 ms stability. `q n` counts jobs ahead of the asking user's next job; `(k other)` only when some are another user's — never a name. Wait needs ≥3 stable samples. Agents read `daemon.status`.

| State | Glyph | Text (full) | Motion |
|---|---|---|---|
| ready | `●` | `● ready` | event |
| indexing | spinner | `⠋ indexing 42%` | glyph 10 Hz; % 4 Hz |
| fetch/install/update/acquire | spinner | `⠋ fetching 3 · 1.2 MB/s` | event/1 Hz |
| parse/analyse/compute/synthesise | spinner | `⠋ synthesising 3` | 1 Hz |
| serving (own, blocking) | spinner | `⠋ serving · 0.4s` | elapsed 4 Hz |
| queued (own) | `◌` | `◌ queued 2 (1 other) · 4s` | wait 1 Hz |
| done | `✓` | `✓ indexed 42 files` | hold 600 ms |
| attention/failed | `!` / `✕` | `! index stale 3m` / `✕ indexing failed` | static |

No spinner <250 ms; shown spinner lives ≥500 ms; phase text dwells ≥500 ms except P0. Short forms at 80–119 cols: `index, update, fetch, install, acquire, serve, parse, analyse, compute, synth`; below 80: glyph + one token. Reduced motion: static `⠿`; `NO_COLOR`: glyph and word carry it.

## 7 Transitions (before → after)

| # | Type | Frames | Rule |
|---|---|---|---|
| 1 | idle → work | `● ready` → `⠋ indexing 0%` | after 250 ms |
| 2 | progress tick | `⠋ indexing 41%` → `⠋ indexing 42%` | 0 ms; whole number; 4 Hz |
| 3 | phase swap | `⠋ indexing 42%` → dim `⠋ fetching 3` → normal | 120 ms |
| 4 | queue count | `q 2 · 4s` → `q 1 · 2s` | one-frame reverse on `q 1` |
| 5 | blocked by other | `◌ queued 2 · 4s` → `◌ queued 2 (1 other) · 4s` | 120 ms; no name |
| 6 | blocking preempts | `⠋ indexing 42%` → `⠋ serving · 0.4s` | 0 ms; resume 120 ms after |
| 7 | completion | `⠋ indexing 42%` → `✓ indexed 42 files` → `● ready` | 600 ms hold + 120 ms |
| 8 | selection | `a.rs [b.rs]` → `[a.rs] b.rs` | 80 ms dim→normal |
| 9 | overlay open | workspace `─` → dimmed + `╭─ find ─╮` | 120 ms; bars stay |

## Sources

Nielsen, nngroup.com/articles/response-times-3-important-limits/ (rev. 2024-01-31) · nn/g progress-indicators (2020-02-17) · Miller 1968, doi.org/10.1145/1476589.1476628 · Card et al. 1991, courses.ischool.berkeley.edu/i213/s99/Readings/p181-card.pdf · Weiser & Brown 1996-10-05, calmtech.com/papers/coming-age-calm-technology · m3.material.io/styles/motion/easing-and-duration/tokens-specs · m3.material.io/components/progress-indicators/guidelines · Fluent durations, github.com/microsoft/fluentui/blob/master/packages/tokens/src/global/durations.ts · fluent2.microsoft.design/motion · learn.microsoft.com/windows/apps/design/motion/timing-and-easing · w3.org/WAI/WCAG22/Understanding/three-flashes-or-below-threshold · no-color.org (rev. 2026-12-10) · developer.apple.com/design/human-interface-guidelines/accessibility · code.visualstudio.com/docs/terminal/basics; /api/ux-guidelines/status-bar · gnu.org/software/emacs/manual/html_node/elisp/Mode-Line-Variables.html · github.com/nvim-lualine/lualine.nvim · tmux(1) `status-interval` · lazygit docs/Config.md · k9scli.io/topics/config · btop.conf `update_ms` · htop(1) `-d` · starship.rs/config/ · docs.rs/indicatif · github.com/charmbracelet/bubbles spinner.go, progress/progress.go · github.com/bombshell-dev/clack PR #646 · github.com/ratatui/tachyonfx · docs.rs/ratatui `Terminal::flush`, `Gauge` · gist.github.com/christianparpart/d8a62cc1ab659194337d73e399004036 · github.com/tmux/tmux/pull/4744 · ECEC 2018 skeleton study, doi.org/10.1145/3232078.3232086.
