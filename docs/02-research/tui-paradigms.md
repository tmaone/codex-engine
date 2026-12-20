# TUI paradigms — the research behind §15

Round 2 asked for a deep look at terminal UI design (C23): how to host other people's TUIs, how to
build bars, what keys to bind, how a search modal should work, what to show when something is
happening. Four research passes ran on 2026-12-20 — hosting, bars/keys/themes, find modal,
micro-panes — with host probes on macOS 27.3 arm64 (843 processes). Everything below is sourced;
items that could not be confirmed are marked **UNVERIFIED**. Where a finding changed §15, the
subsection says so.

---

## 1. Hosting external TUIs (§15.5)

### 1.1 Spawning — pty

| Crate | Version (2026-12-20) | Licence | Note |
|---|---|---|---|
| **`portable-pty`** (wezterm) | 0.9.0 (2025-02-11) | MIT | `native_pty_system().openpty(PtySize)` → `slave.spawn_command()` → `master.try_clone_reader()/take_writer()/resize()`; Unix path is `openpty` + `setsid` + `TIOCSCTTY`; ConPTY on Windows. **Chosen** |
| `nix` | 0.32.0 | MIT | `nix::pty::{openpty,…}` + `nix::sys::termios`, you fork/exec yourself |
| `rustix` | 1.1.6 | Apache-2.0/MIT | `openpt/grantpt/unlockpt/ptsname` only; openpty lives in `rustix-openpty` |
| `pty-process` | 0.5.4 | MIT | wraps `Command` onto a pty |
| `openpty` | 0.2.0 (2021) | MIT | stale — avoid |

### 1.2 Emulation — the terminal model

| Library | Version | Supports | Lacks |
|---|---|---|---|
| **`alacritty_terminal`** | 0.26.0; 66.5k★, Apache-2.0 | scrollback, **reflow on resize**, alt screen (two grids), hyperlinks (OSC 8), `TermMode` bits (APP_CURSOR, BRACKETED_PASTE, SGR_MOUSE, FOCUS_IN_OUT, MOUSE_REPORT_*), **replies** (`Event::PtyWrite`) | sixel/kitty graphics |
| `vt100` | 0.18.1, MIT, 131★ | grid, alt screen, bracketed paste, application cursor, mouse protocol mode + encoding, truecolor, wide cells, callbacks (bell, title, OSC 52, resize request) | **no replies (DA/DSR)** — the app can hang; no OSC 8; no reflow (UNVERIFIED); no graphics |
| `wezterm-term` | 0.1.0, **not on crates.io** | full: sixel, iTerm images, kitty graphics, hyperlinks | git-only dependency, heavy |
| `libghostty-vt` (C) | C ABI "stable from 1.0"; MIT | screen, scrollback, reflow, modes, kitty graphics, mouse, focus, OSC, key encoder (`key.h`) for legacy + kitty | Rust binding third-party; C packaging UNVERIFIED; nvim `:terminal` uses it since its switch from libvterm |
| `termwiz` | 0.23.3, MIT | parser + Surface only | no emulator |
| `avt` (asciinema) | 0.21.0, Apache-2.0 | VT engine | interactive hosting UNVERIFIED |

**Decision**: `portable-pty` + `alacritty_terminal` behind our own `Widget`. `tui-term` (0.3.4, MIT,
234★) is the shortcut — `PseudoTerminal::new(screen)` — but it is vt100-only and so inherits the
missing replies and the lack of reflow; ratatui ships no embedded-terminal widget of its own.

### 1.3 Wiring

Reader thread → `parser.process(&buf)` → shared `Term`/`Parser` → for each frame, copy the visible
grid into a ratatui buffer (style mapping is the only place the child's colours meet our theme).
`ratatui` has no terminal widget in `examples/apps` (only inline, inline-resizable, popup, hyperlink).
Key encoding: `terminput` 0.5.16 (MIT/Apache-2.0) encodes `Event` → bytes for the Xterm or Kitty
protocol, but is stateless — the flags must come from the child's negotiated mode bits. crossterm has
no encoder; `PushKeyboardEnhancementFlags` changes *our* encoding, so translate rather than forward.

### 1.4 Protocol that must be handled (both directions)

- **`TIOCSWINSZ` + `SIGWINCH`** — the kernel winsize is what the app reads; repainting without
  `master.resize` leaves it at the old size.
- **DECCKM (DECSET 1)** — arrows become `SS3 O A` vs `CSI A`; the encoder must branch on it.
- **Alt screen 1049** — two grids; needs save/restore of the cursor.
- **Mouse 1000/1002/1003 + SGR 1006** — track so we know when the child wants the mouse; translate
  coordinates to the pane; release on exit.
- **Bracketed paste 2004**; **focus in/out 1004**; **synchronized output 2026** (tmux supports it —
  without it, multi-line updates tear); **DECSCUSR** cursor shape.
- **Replies**: DA1, DSR/CPR, XTGETTCAP — the emulator must answer, or apps block. (vt100 does not;
  alacritty and libghostty-vt do.)
- **OSC 8** hyperlinks, **OSC 52** clipboard, **OSC 133** shell integration (prompt marks),
  **OSC 0/2** title, **OSC 9/777/99** notifications, **OSC 9;4** taskbar progress.

### 1.5 Handover mechanics (§15.5.2)

Restore termios with `TCSADRAIN`/`TCSANOW` (`TCSAFLUSH` discards unread input), pop the modes our UI
installed (mouse, bracketed paste, focus, kitty flags), leave the alt screen (`ratatui::restore()`
does exactly disable-raw + leave-alt), then **spawn and wait — never `exec`** (a successful `exec`
makes restore impossible). Put the child in its own process group and `tcsetpgrp` it to the
terminal so `^C`/`^Z` and `fg` work. The guard is an RAII `Drop` plus a panic hook and a `SIGTERM`
handler; always re-issue `LeaveAlternateScreen` on return even if the tool died mid-alt-screen.
tmux's "popup" is *not* handover: it is a floating pane with its own pty and emulator.

### 1.6 Prior art

| Project | Mechanism | Take |
|---|---|---|
| tmux | server/client, pty + screen model per pane; `-CC` control mode is a text protocol; OSC 8, 2026, kitty graphics; popups are floating panes | per-pane pty + emulator; no special-casing popups |
| zellij | server/client, own grid incl. sixel/kitty graphics/hyperlinks; UI itself is WASM plugins | per-pane capability tracking |
| wezterm | mux server/client, `wezterm-term` per pane | own the pty+emulator end to end |
| abduco/dvtm, shpool | detach/attach; shpool "does not render" until reattach (`shpool_vt100`) | passthrough first, emulate when needed |
| nvim `:terminal` | libghostty-vt; buffers mirror screen + scrollback | model → grid render |
| VS Code | node-pty + xterm.js addons | addon separation (clipboard, unicode, serialize) |
| Emacs `term` | pty, `TERM=eterm-color`, built-in termcap | advertise a truthful `TERM` |
| helix | no embedded terminal | kitty keyboard protocol support |

### 1.7 What breaks, and the eight pitfalls

- **`TERM` must be truthful.** Advertise `xterm-256color` + `COLORTERM=truecolor` and honour it;
  advertising `xterm-kitty` while dropping kitty keys breaks `yazi`/`nvim`/`fish`.
- **Graphics** (sixel, kitty, iTerm) are not renderable by the chosen model → handover.
- **Clipboard** OSC 52 needs a callback — a naive relay swallows it.
- **Device queries** unanswered = apps hang (vt100's gap).
- Pitfalls, each with its mitigation: (1) leaving *our* raw mode on for the child → restore termios
  first; (2) never resizing the pty → hook layout to `master.resize`; (3) not answering DA/DSR →
  use an emulator that does; (4) untruthful caps → handover instead; (5) child modes left set after
  exit → snapshot per pane, reset on exit; (6) forwarding `^C`/`^Z` as signals in relay (the pty
  line discipline already makes `SIGINT` from the byte) — send bytes; (7) panic or `exec` on the
  handover path → guard + hook + spawn/wait; (8) no scrollback/reflow → treat scrollback as
  main-screen-only.

**Chrome**: border 1 column each side + a one-row title bar; inner grid `cols = max(2, w−2)`,
`rows = max(1, h−2)`; never draw our cursor into a pane that lacks focus.

---

## 2. Status bars (§15.7)

### 2.1 References

- **starship**: ~100 modules in one format string — os, hostname, username, shlvl, shell, sudo,
  env_var, direnv, mise, package, status, character, jobs, memory_usage, battery, directory;
  git_branch/commit/state/metrics/status (ahead/behind/conflicted/staged/modified/untracked/
  stashed); vcs; ~55 language/toolchain modules; cloud (aws, gcloud, kube, docker_context,
  terraform…); time, command_duration; `right_format`, `palettes`. **It does not cache across
  prompts**: it runs modules in parallel (rayon) under `scan_timeout` 30 ms / `command_timeout`
  500 ms — the parallelism and time-boxing are the trick, not a cache.
- **tmux**: `status-left`/`status-right` from format variables (`#S #W #I #P #F #T`), flags
  `* - # ! ~ M Z`, conditionals `#{?…}`, `#(cmd)`; `status-interval` 15 s; `client_theme` light/dark.
- **zellij**: the UI is plugins (tab-bar, status-bar, compact-bar, mode_hints); keys are modes with
  presets (`default`, `unlock-first`), `Ctrl g` locks.
- **lualine/airline**: sections A B C | X Y Z; defaults mode | branch, diff, diagnostics | filename |
  encoding, fileformat, filetype | progress | location; refresh 1000 ms + 16 ms throttle + events.
- **helix**: `[editor.statusline]` left/center/right lists.
- **btop** `update_ms = 2000` (docs: "recommended 2000 ms or above"); **bottom**: CPU, memory,
  network, temperature, disk, battery, process, GPU.
- **oh-my-posh / powerlevel10k**: 123 segments; worth stealing — last-command duration, transient
  prompt, prompt hidden while a command runs, an execution-time segment.

### 2.2 Cost classes used in §15.7

`µ` graph read < 0.05 ms · `s` stat/syscall < 0.2 ms · `p` spawn or `/proc` read 1–20 ms ·
`X` > 50 ms (worker only). Measured anchors: `lsof` filtered LISTEN 40 ms, bare `lsof` 302 ms
(§5.1); `iostat -d -w 1` ~1 s per sample; git status walks index + worktree and wants a lock unless
`--no-optional-locks` (and benefits from `core.fsmonitor`, `core.untrackedCache`).

### 2.3 Scheduler rules (§15.7.1)

1. One scheduler thread, monotonic deadlines, 2–4 bounded workers; rendering reads cache only.
2. Each segment declares class, max-age, timeout, priority, idle tier.
3. Events first: watch `.git/HEAD`, `refs`, rc/config files; the epoch pushes; polling is fallback.
4. Coalesce 1 s segments into one wake-up; jitter 5–10 %.
5. p95 > 4× budget → double the interval (≤ 5×) and mark the segment stale.
6. Focus-out (DEC 1004) → idle tier; hidden bars cost nothing.
7. Timeouts 50/250/700 ms; keep the last value on timeout.
8. Idle tier: clock, 1 s load/mem, 30 s battery, nothing else until an event.

---

## 3. Keys (§15.3)

### 3.1 What terminals send

xterm modifier parameter: 2 Shift, 3 Alt, 5 Control, 6 Shift+Control → Ctrl-arrows `CSI 1;5A/B/C/D`,
Alt-Right `CSI 1;3C`, Ctrl+Shift+Right `CSI 1;6C`. Legacy encoding conflates `Ctrl+I`/Tab,
`Ctrl+M`/Enter, `Ctrl+[`/Esc. The **kitty keyboard protocol** (`CSI > 1 u`, "disambiguate") fixes the
conflations and is implemented by kitty, WezTerm, Alacritty, foot, Ghostty, iTerm2, Windows Terminal,
Warp, xterm.js, and crossterm.

### 3.2 What the terminal takes away

- **macOS Mission Control owns Ctrl+arrows** — they never reach Terminal.app or iTerm2 unless the
  system shortcut is disabled.
- **Terminal.app** sends `CSI A` for Ctrl+Up and needs a manual keyboard mapping to send
  `\033[1;5D`; Option is **not** Meta by default there.
- **kitty** defaults `macos_option_as_alt = no` ("will break any Alt+Key shortcuts"); users enable it.
- **VS Code** forwards Ctrl+Left/Right but catches Ctrl+F/P/T unless configured.

### 3.3 Recommendation → what §15.3 says

Alt-direct, zellij-shaped: `Alt+hjkl`/arrows focus, `Alt+Shift+hjkl` resize, `Alt+z` zoom,
`Alt+Space` palette, **`Ctrl+g` locks** (everything passes through), `Ctrl+C` → pane always. If the
startup probe finds Alt undelivered, the `Ctrl+b` **prefix preset** is offered (same second keys).
`Tab` cycles sections only when a bar has focus; otherwise it goes to the pty.
R47/D33 were amended accordingly: *no prefix by default, prefix fallback when the terminal steals
Alt or Ctrl+arrows, and the probe tells us which.*

---

## 4. Themes (§15.8)

- **Standards**: base16 (16 slots: base00–07 ramp, 08–0F accents), Base24 (adds base10–17),
  tinted-theming (230+ schemes, 70+ apps); Catppuccin (4 flavours × 26 named colours); Tokyo Night,
  Rosé Pine, Nord, Gruvbox, Solarized, Everforest all publish terminal palettes → import hexes.
- **base16 → roles**: bg = base00, elevated = base01, border = base02, muted = base03, fg = base05,
  accent = base0D, ok = base0B, warn = base0A, err = base08, info = base0C.
- **Detection**: truecolor iff `COLORTERM` is `truecolor` or `24bit` (case-sensitive); else 256 if
  `TERM` contains `256color`; else 16. `NO_COLOR` (present, non-empty) → no colour, attributes kept.
  `TERM=dumb` → plain text.
- **Accessibility**: WCAG 2.1 AA 4.5:1 body text, 3:1 large/UI; check every role on bg and elevated;
  never hue alone (`● ok`, `▲ warn`); keep the dim token above the floor.
- **File**: `~/.config/codex/themes/<name>.toml`, `inherits` merges; `codex tui --theme-preview`
  or `:theme <name>` swaps in memory and the watcher reloads on save.

---

## 5. The find modal (§15.9)

- **Multi-source pickers**: fzf is one flat stream; switching sources = replacing the candidate list
  (`reload`); **fzf-tab** is the precedent for groups with `<`/`>` switching while the query
  survives. **television** channels are TOML recipes (source, preview, ui, keybindings, actions) —
  scope first, then query. **VS Code** prefixes are *modes* (`>` commands, `@` symbols, `#` files) —
  one list at a time, not sections. **telescope**: finder → sorter (numeric distance) → previewer.
  **skim** is the only library-first one.
- **Ranking**: fzf v2 is a modified Smith–Waterman with boundary/camel/consecutive bonuses; nucleo
  uses "the exact same scoring system" but a faithful SW (finds the optimal alignment more often),
  grapheme-aware, aggressive ASCII prefilter — its published benchmark: 9.53 ms vs skim 35.46 ms
  over the Linux kernel tree (~6×; the author calls it unscientific; no head-to-head with fzf).
  Budget: re-rank 100k candidates ≤ 16 ms p95; ranking is per section; no cross-section score mixing.
- **Sections**: render all three stacked with headers and counts; one active; switching sections
  never edits the query; each section keeps its own selected index.
- **State**: keep the free-text query **Q** and the dotted path **P** as separate state. `Enter` on
  a row with a dotted node pushes a segment onto P and moves to the config section *without clearing
  Q*; `Esc` pops a segment. (This is why §15.9 says Tab never edits the query.)
- **Ghost text**: fish suggests in `fish_color_autosuggestion`, from history + completions, accepts
  the whole line with `→`/`Ctrl-F` and the first word with `Alt+→`; zsh-autosuggestions the same in
  grey. Ghosting needs SGR 2 (faint) — a real capability, not guaranteed; fall back to a dark colour.
- **Inline editing**: nobody in this class edits a typed config value from a result pane — lazygit
  and k9s open `$EDITOR`, nushell has `explore config`, htop has F2 forms. The schema-driven
  precedent is VS Code's JSON language service (value sets, defaults, descriptions from a schema).
  Sources of options: JSON Schema `enum`/`minimum`/`maximum`/`description` when present; otherwise
  parse the adjacent comment (`# one of: a|b|c`, `# default: …`); otherwise free text.
- **Staging**: buffer edits, mark the row `*`, footer `1 change pending`, `Ctrl+S` shows a unified
  diff and asks `Apply? y/n`; `Esc` cancels the field, twice discards; `E` opens `$EDITOR +line`.
  → adopted in §15.9 (staging badge + diff confirm).

---

## 6. Micro-panes: sources, costs, triggers (§15.6)

### 6.1 Probes and facts (macOS 27.3 arm64, 843 processes)

| Fact | Value |
|---|---|
| `lsof -nP -iTCP -sTCP:LISTEN -FpcPnT` | 40 ms |
| `lsof -nP -i` | 23 ms |
| bare `lsof -nP` | 302 ms (1 Hz full lsof ≈ 0.3 core) |
| `nettop -m tcp -L 1 -n -x` | 19 ms, no root; `-L 0` continuous, `-p pid`, `-J` columns |
| `lsof -p <other uid's pid>` as non-root | prints nothing (own processes only) |
| `proc_pid_rusage(pid, RUSAGE_INFO_V4)` | ~2 µs/PID, readable for 542 of 842 PIDs (the rest need root/platform), gives `ri_diskio_bytesread/written` — no device, no path |
| `fs_usage` | requires root |
| `iostat -d -w 1 -c N` | per-device KB/t, tps, MB/s |
| `/usr/bin/rsync` on this macOS | **openrsync** (protocol 29) — no `--info=progress2`; detect the flavour |
| Linux | `/proc/diskstats` (sectors read/written fields 6/10, 512 B), `/proc/PID/io` (own processes; others need CAP_SYS_PTRACE), `ss -ltnp` over `NETLINK_SOCK_DIAG`, `/proc/net/tcp` inode ↔ `/proc/PID/fd` |

**Trigger detection**: there is no FSEvents/kqueue/inotify event for `listen()` — the listener table
is polled and diffed on `(proto, addr, port)`; a restarted listener on the same port looks unchanged
unless the pid is diffed too. Git: watch `.git/{HEAD,index,refs}` plus top worktree dirs (FSEvents on
macOS; inotify per dir on Linux with `max_user_watches` in mind), 200–600 ms debounce, 30–60 s safety
poll.

### 6.2 Progress

indicatif 0.18 (`MultiProgress`, templates `{bytes_per_sec}` `{eta_precise}`, draws ≤ 20 Hz, auto-hides
off a TTY); cargo/curl behave the same; `progress` (coreutils viewer) reads `/proc/PID/fdinfo` `pos:`
and is blind to reflink/copy_file_range (UNVERIFIED). Totals: stat for a file, a walk-count for a
tree under ~50k entries, discover-as-you-go otherwise — **no percentage without a total, no ETA until
the total has been stable for a second**.

### 6.3 Prior art: transient UI without focus theft

VS Code: one status-bar item counting tasks, spinner only while ≥ 1, OS toast only on completion
while unfocused. Xcode Activity Viewer: toolbar status, click → issues. IntelliJ: "show only
operations > 1 s", and users complain when popups cover the editor — **quiet by default**. tmux:
`monitor-activity` (off) marks windows `#`, `display-message -d ms` is transient. lazygit: command
log plus a 2 s poll for external changes. yazi: a durable Tasks window and a status-bar gauge.

### 6.4 Trigger rules proposed → the 12 in §15.6

Classes **E** (event/poll ≤ 2 s), **S** (5 s poll), **O** (owned task only). Lifecycle: three tiers —
*chip* (task strip), *toast-pane* (auto-triggered, never focused), *pinned pane*. One visible pane
at a time, the rest queue as chips; budget ≤ 1 pane per 10 s, ≤ 6 per 5 min; never spawn while an
input has focus, while a fullscreen TUI is focused, or in the first 30 s; every trigger goes into a
silent history ring (last 100) the user can browse and promote. Custom triggers are declared
(`id`, `on` predicate, `source`, `pane`, `dismiss`, `cooldown`, budget class) and compile into the
same table.

---

## 7. What §15 took from this

| §15 | Borrowed |
|---|---|
| 15.3 | Alt-direct map, `Ctrl+g` lock, prefix fallback on probe failure, `Ctrl+C` bytes not signal |
| 15.5 | portable-pty + alacritty_terminal behind our widget; DA/DSR replies; mode snapshot/reset; chrome arithmetic; handover = spawn+wait + RAII guard, no `exec`; the 8 pitfalls |
| 15.6 | probe timings, poll-and-diff for listeners, no `/proc` on macOS, budget classes, chips/toast-pane/pinned tiers |
| 15.7 | µ/s/p/X cost classes, the 8 scheduler rules, "starship parallelises rather than caches" |
| 15.8 | base16 role mapping, COLORTERM/NO_COLOR detection, WCAG thresholds, `inherits` |
| 15.9 | per-section ranking, Q/P separation, staging + diff confirm, SGR 2 ghost fallback, schema/comment-driven options |

## 8. Caveats

- Probe numbers are one machine, one run: treat as orders of magnitude, not guarantees.
- **UNVERIFIED**: vt100 reflow; `avt` interactive readiness; libghostty-vt crate packaging; herdr
  emulator internals; macOS buffered-write attribution to kernel workers; `progress(1)` blind spots;
  `ss -p` privilege wording; k9s.
- Two claims contradict common belief and are carried deliberately: starship does not cache module
  results across prompts; a zero-config Alt-based key map is not universally deliverable on macOS
  (Mission Control owns Ctrl+arrows; Terminal.app's Option is not Meta) — hence the probe and the
  prefix fallback.
